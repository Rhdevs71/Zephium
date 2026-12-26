//! Native new-window adoption. Construct once with the original opener's native
//! request/configuration; shell owns the logical tab and never replays its URL.
use super::{construction::NativeViewPurpose, permits::EventPermit, EngineHost};
use crate::navigation_epoch::NavigationActivity;
use basunanda_core::geometry::Rect;
use basunanda_core::ids::ItemId;
use basunanda_core::ports::engine::EngineEvent;
#[cfg(target_os = "macos")]
use objc2::DefinedClass as _;
#[cfg(target_os = "macos")]
use objc2::MainThreadOnly as _;
#[cfg(target_os = "macos")]
use objc2_foundation::NSObjectProtocol;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use wry::{NewWindowFeatures, NewWindowResponse};

#[cfg(target_os = "windows")]
mod windows_save;
#[cfg(target_os = "windows")]
pub(super) use windows_save::ResourceSave;

impl EngineHost {
    #[cfg(target_os = "windows")]
    pub(super) fn finish_windows_native_tab(&mut self, id: ItemId, attached: bool) {
        let result = (|| {
            if !attached {
                return false;
            }
            let Some(profile) = self.partitions.get(&id).copied() else {
                return false;
            };
            let Some(policy) = self.applied_content_policy(profile.profile()) else {
                return false;
            };
            let Some(view) = self.views.get_mut(&id) else {
                return false;
            };
            let Ok(next) = crate::platform::imp::install_scoped_content_policy_on_view(
                &view.view,
                &policy,
                &view.site_scope.pause,
                &view.site_scope.protection,
                &view.site_scope.top_document,
            ) else {
                return false;
            };
            let previous = view.content_policy_registration.replace(next);
            if previous.is_some_and(|previous| previous.retire().is_err()) {
                self.fail_content_policy_retirement();
                return false;
            }
            true
        })();
        if !result {
            let token = self
                .views
                .get(&id)
                .and_then(|view| view.event_permit.active_token());
            self.close(id);
            if let Some(token) = token {
                self.sink
                    .emit_for(token, EngineEvent::ViewCreationFailed { id });
            }
        }
    }

    pub(crate) fn finish_native_tab_adoption(
        &mut self,
        id: ItemId,
        token: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) {
        if !self
            .views
            .get(&id)
            .is_some_and(|view| view.event_permit.matches_token(token))
        {
            return;
        }
        self.finish_new_view_insertion(id, token);
        let facts = self.views.get(&id).and_then(|view| {
            view.navigation.current_committed().map(|epoch| {
                (
                    view.event_permit.clone(),
                    view.navigation.clone(),
                    epoch,
                    view.title_ready == Some(epoch),
                )
            })
        });
        if let Some((permit, navigation, epoch, finished)) = facts {
            if self.emit_navigation_observation(id, &permit, &navigation, epoch) {
                if finished {
                    self.complete_title_attribution(id, &permit, &navigation, epoch);
                }
                self.emit_navigation_ready(id, &permit, &navigation, epoch);
            }
        }
    }

    pub(super) fn open_native_tab(
        &mut self,
        source: ItemId,
        permit: &EventPermit,
        activity: NavigationActivity,
        url: &str,
        features: NewWindowFeatures,
        clicked: bool,
    ) -> NewWindowResponse {
        if !features.user_initiated || !permit.allows_target(url) {
            return NewWindowResponse::Deny;
        }
        let Some(view) = self.views.get(&source) else {
            return NewWindowResponse::Deny;
        };
        if !view.event_permit.same_generation(permit)
            || !view.navigation.matches_activity(activity)
            || !view.presentation_permit.load(Ordering::Acquire)
            || !view.download_surface_intent.load(Ordering::Acquire)
        {
            return NewWindowResponse::Deny;
        }
        if permit.active_token().is_none() {
            return NewWindowResponse::Deny;
        }
        let Some(partition) = self.partitions.get(&source).copied() else {
            return NewWindowResponse::Deny;
        };
        if self.erasure_tombstones.contains(&partition.profile()) {
            return NewWindowResponse::Deny;
        }
        #[cfg(target_os = "macos")]
        {
            use objc2::rc::Retained;
            use wry::WebViewExtMacOS;
            let observed = view.view.webview();
            if Retained::as_ptr(&observed).cast::<()>()
                != Retained::as_ptr(&features.opener.webview).cast::<()>()
                || !crate::platform::imp::home_window(&observed)
                    .is_some_and(|window| window.isVisible() && window.isKeyWindow())
            {
                return NewWindowResponse::Deny;
            }
        }
        #[cfg(target_os = "windows")]
        {
            use windows::core::Interface;
            use windows::Win32::Foundation::HWND;
            use windows::Win32::UI::WindowsAndMessaging::{
                GetAncestor, GetForegroundWindow, GA_ROOT,
            };
            use wry::WebViewExtWindows;
            if view.view.webview().as_raw() != features.opener.webview.as_raw() {
                return NewWindowResponse::Deny;
            }
            let mut parent = HWND::default();
            if unsafe { view.view.controller().ParentWindow(&mut parent) }.is_err()
                || unsafe { GetAncestor(parent, GA_ROOT) != GetForegroundWindow() }
            {
                return NewWindowResponse::Deny;
            }
        }
        self.adopt_native_tab(source, permit, activity, url, features, clicked, || true)
    }

    /// Both callers authenticate their native opener first. Preserve WebView2's
    /// original request (including OAuth state); never replay just its URL.
    /// `clicked` is the person's click, not an allowed site's own opening.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn adopt_native_tab(
        &mut self,
        source: ItemId,
        permit: &EventPermit,
        activity: NavigationActivity,
        url: &str,
        features: NewWindowFeatures,
        clicked: bool,
        opener_current: impl Fn() -> bool,
    ) -> NewWindowResponse {
        let Some(token) = permit.active_token() else {
            return NewWindowResponse::Deny;
        };
        let Some(partition) = self.partitions.get(&source).copied() else {
            return NewWindowResponse::Deny;
        };
        let child = ItemId::generate();
        let Some(active) =
            self.native_open_authority
                .reserve(source, &token, child, partition.profile())
        else {
            return NewWindowResponse::Deny;
        };
        let adoption = self.native_open_authority.adoption(child, active.clone());
        let foreground = features.foreground;
        self.native_tab_download_ask =
            self.views
                .get(&source)
                .map(|view| super::downloads::SiteAsk {
                    item: Rc::new(Cell::new(source)),
                    permit: view.event_permit.clone(),
                    sink: self.sink.clone(),
                    site: super::construction::committed_origin(&view.navigation),
                    opened_by_click: clicked,
                });
        // Every native popup child carries its chain: a clean first target
        // or redirector must not launder the hops that follow. A popup from
        // a tainted child inherits the original opener.
        self.native_tab_popup_opener = self.views.get(&source).and_then(|view| {
            view.site_scope.popup_chain_opener().or_else(|| {
                view.navigation
                    .committed_snapshot()
                    .map(|(_, committed)| committed)
            })
        });
        let built = self.build_view(
            Rc::new(Cell::new(child)),
            partition,
            url,
            Rect::default(),
            EventPermit::bound(&active),
            NativeViewPurpose::NativeTab(features.opener),
        );
        self.native_tab_download_ask = None;
        self.native_tab_popup_opener = None;
        let Some(view) = built else {
            self.native_open_authority.release_failed(child, &active);
            return NewWindowResponse::Deny;
        };
        if !opener_current()
            || !token.load(Ordering::Acquire)
            || !active.load(Ordering::Acquire)
            || !self.views.get(&source).is_some_and(|view| {
                view.event_permit.same_generation(permit)
                    && view.navigation.matches_activity(activity)
            })
        {
            drop(view);
            self.native_open_authority.release_failed(child, &active);
            return NewWindowResponse::Deny;
        }
        #[cfg(target_os = "macos")]
        let native = {
            use objc2::rc::Retained;
            use wry::WebViewExtMacOS;
            let value = view.view.webview();
            Retained::clone(&value).into_super()
        };
        #[cfg(target_os = "windows")]
        let native = {
            use wry::WebViewExtWindows;
            view.view.webview()
        };
        #[cfg(target_os = "windows")]
        let guarded_controller = {
            use wry::WebViewExtWindows;
            view.view.controller()
        };
        #[cfg(target_os = "windows")]
        let guarded_permit = view.event_permit.clone();
        #[cfg(target_os = "windows")]
        let guarded_failure = self.native_terminal_failure.clone();
        #[cfg(target_os = "macos")]
        crate::platform::imp::set_background_suspension(&view.view, false);
        self.partitions.insert(child, partition);
        self.views.insert(child, view);
        permit.emit(
            &self.sink,
            EngineEvent::NativeTabOpened {
                id: source,
                child,
                foreground,
                adoption,
            },
        );
        #[cfg(target_os = "macos")]
        {
            NewWindowResponse::Create { webview: native }
        }
        #[cfg(target_os = "windows")]
        {
            NewWindowResponse::CreateGuarded {
                webview: native,
                attached: Box::new(move |success| {
                    if !super::dispatch::finish_windows_native_tab(child, success) {
                        // Never complete a new-window deferral with an
                        // unattested controller when host ownership reenters.
                        guarded_permit.revoke();
                        unsafe {
                            let _ = guarded_controller.Close();
                        }
                        guarded_failure("native popup post-attachment ownership was unavailable");
                    }
                }),
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub(super) fn windows_context_foreground(
    permit: &EventPermit,
    presented: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
) -> bool {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{GetAncestor, GetForegroundWindow, GA_ROOT},
    };
    let mut parent = HWND::default();
    permit.active_token().is_some()
        && presented.load(Ordering::Acquire)
        && unsafe { controller.ParentWindow(&mut parent) }.is_ok()
        && unsafe { GetAncestor(parent, GA_ROOT) == GetForegroundWindow() }
}

/// What choosing the browser's own context-menu entry runs, bound to the
/// document activity the menu was admitted for.
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub(super) type BlockElementMenuAction = Rc<dyn Fn(NavigationActivity)>;

/// What choosing "Open link in new tab" or its background twin runs: the
/// address the native menu target named, and whether it stays behind.
#[cfg(target_os = "windows")]
pub(super) type OpenLinkMenuAction = Rc<dyn Fn(NavigationActivity, String, bool)>;

#[cfg(target_os = "windows")]
pub(super) fn filter_windows_context_menu(
    permit: &EventPermit,
    navigation: &crate::navigation_epoch::NavigationEpochTracker,
    presented: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    args:&webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ContextMenuRequestedEventArgs,
    block_element: &BlockElementMenuAction,
    open_link: &OpenLinkMenuAction,
) -> bool {
    use windows::{core::PWSTR, Win32::System::Com::CoTaskMemFree};
    let Some(activity) = navigation.activity_snapshot() else {
        return false;
    };
    if !windows_context_foreground(permit, presented, controller) {
        return false;
    }
    let Ok(items) = (unsafe { args.MenuItems() }) else {
        return false;
    };
    let mut count = 0;
    if unsafe { items.Count(&mut count) }.is_err() || count > 64 {
        return false;
    }
    for index in (0..count).rev() {
        let Ok(item) = (unsafe { items.GetValueAtIndex(index) }) else {
            return false;
        };
        let mut name = PWSTR::null();
        if unsafe { item.Name(&mut name) }.is_err() {
            unsafe { CoTaskMemFree(Some(name.0.cast())) };
            return false;
        }
        let text = if name.is_null() {
            None
        } else {
            (0..=128)
                .find(|offset| unsafe { *name.0.add(*offset) } == 0)
                .and_then(|len| {
                    String::from_utf16(unsafe { std::slice::from_raw_parts(name.0, len) }).ok()
                })
        };
        unsafe { CoTaskMemFree(Some(name.0.cast())) };
        if !text.as_deref().is_some_and(windows_menu_item_allowed)
            && unsafe { items.RemoveValueAtIndex(index) }.is_err()
        {
            return false;
        }
    }
    if !navigation.matches_activity(activity)
        || !windows_context_foreground(permit, presented, controller)
    {
        return false;
    }
    // The browser's own entry joins only a menu already admitted for this
    // exact document in the foreground. Failing to add it never widens the
    // menu: the filtered native items still show without it.
    if navigation.activity_is_committed_web_page(activity) {
        let _ = prepend_open_link_items(
            permit, navigation, presented, controller, args, activity, open_link,
        );
        let _ = append_block_element_item(
            permit,
            navigation,
            presented,
            controller,
            args,
            activity,
            block_element,
        );
    }
    navigation.matches_activity(activity)
        && windows_context_foreground(permit, presented, controller)
}

/// The address a menu target would open, and whether it is an image: the
/// link's own address when it has one, else an image's source. Only an
/// ordinary web address is offered; anything else gets no entry.
#[cfg(target_os = "windows")]
fn windows_menu_target_address(
    args: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ContextMenuRequestedEventArgs,
) -> Option<(String, bool)> {
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_IMAGE;
    use windows::{core::PWSTR, Win32::System::Com::CoTaskMemFree};

    let target = unsafe { args.ContextMenuTarget() }.ok()?;
    let read = |get: &dyn Fn(&mut PWSTR) -> windows::core::Result<()>| -> Option<String> {
        let mut value = PWSTR::null();
        if get(&mut value).is_err() || value.is_null() {
            unsafe { CoTaskMemFree(Some(value.0.cast())) };
            return None;
        }
        // Bounded before it is copied: an address past the bound is refused,
        // never truncated into a different one.
        let text = (0..=8192)
            .find(|offset| unsafe { *value.0.add(*offset) } == 0)
            .and_then(|len| {
                String::from_utf16(unsafe { std::slice::from_raw_parts(value.0, len) }).ok()
            });
        unsafe { CoTaskMemFree(Some(value.0.cast())) };
        text
    };
    let mut has_link = windows::core::BOOL::default();
    if unsafe { target.HasLinkUri(&mut has_link) }.is_ok() && has_link.as_bool() {
        let url = read(&|value| unsafe { target.LinkUri(value) })?;
        return basunanda_core::navigation::is_allowed(&url::Url::parse(&url).ok()?)
            .then_some((url, false));
    }
    let mut kind = Default::default();
    if unsafe { target.Kind(&mut kind) }.is_err()
        || kind != COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_IMAGE
    {
        return None;
    }
    let mut has_source = windows::core::BOOL::default();
    if unsafe { target.HasSourceUri(&mut has_source) }.is_err() || !has_source.as_bool() {
        return None;
    }
    let url = read(&|value| unsafe { target.SourceUri(value) })?;
    basunanda_core::navigation::is_allowed(&url::Url::parse(&url).ok()?).then_some((url, true))
}

/// Puts "Open link in new tab" and "Open link in background tab" (or the
/// image wording) at the head of an admitted menu, replacing the runtime's
/// entries that promised a window. Choosing one rechecks the same
/// foreground and document activity before the host callback runs.
#[cfg(target_os = "windows")]
fn prepend_open_link_items(
    permit: &EventPermit,
    navigation: &crate::navigation_epoch::NavigationEpochTracker,
    presented: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    args: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ContextMenuRequestedEventArgs,
    activity: NavigationActivity,
    open_link: &OpenLinkMenuAction,
) -> windows::core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment9, ICoreWebView2_2, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
    };
    use windows::core::{Interface, HSTRING};

    let Some((url, image)) = windows_menu_target_address(args) else {
        return Ok(());
    };
    let environment = unsafe {
        controller
            .CoreWebView2()?
            .cast::<ICoreWebView2_2>()?
            .Environment()?
    }
    .cast::<ICoreWebView2Environment9>()?;
    let items = unsafe { args.MenuItems()? };
    let labels = if image {
        ["Open image in new tab", "Open image in background tab"]
    } else {
        ["Open link in new tab", "Open link in background tab"]
    };
    for (at, (label, background)) in labels.into_iter().zip([false, true]).enumerate() {
        let item = unsafe {
            environment.CreateContextMenuItem(
                &HSTRING::from(label),
                None,
                COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
            )?
        };
        let chosen_permit = permit.clone();
        let chosen_navigation = navigation.clone();
        let chosen_presented = presented.clone();
        let chosen_controller = controller.clone();
        let chosen = open_link.clone();
        let chosen_url = url.clone();
        let handler =
            webview2_com::CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                if chosen_navigation.activity_is_committed_web_page(activity)
                    && windows_context_foreground(
                        &chosen_permit,
                        &chosen_presented,
                        &chosen_controller,
                    )
                {
                    chosen(activity, chosen_url.clone(), background);
                }
                Ok(())
            }));
        let mut token = Default::default();
        unsafe { item.add_CustomItemSelected(&handler, &mut token)? };
        unsafe { items.InsertValueAtIndex(at as u32, &item)? };
    }
    Ok(())
}

/// Appends "Block element…" to an admitted menu. The page gains no handler,
/// message or metadata: choosing the entry rechecks the same foreground and
/// document activity before the host callback runs.
#[cfg(target_os = "windows")]
fn append_block_element_item(
    permit: &EventPermit,
    navigation: &crate::navigation_epoch::NavigationEpochTracker,
    presented: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    args: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ContextMenuRequestedEventArgs,
    activity: NavigationActivity,
    block_element: &BlockElementMenuAction,
) -> windows::core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment9, ICoreWebView2_2, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR,
    };
    use windows::core::{Interface, HSTRING};

    let environment = unsafe {
        controller
            .CoreWebView2()?
            .cast::<ICoreWebView2_2>()?
            .Environment()?
    }
    .cast::<ICoreWebView2Environment9>()?;
    let items = unsafe { args.MenuItems()? };
    let mut count = 0;
    unsafe { items.Count(&mut count)? };
    if count > 0 {
        let separator = unsafe {
            environment.CreateContextMenuItem(
                &HSTRING::new(),
                None,
                COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR,
            )?
        };
        // The collection has no append: inserting at the current count is
        // the end, keeping separator-then-item order.
        unsafe { items.InsertValueAtIndex(count, &separator)? };
        count += 1;
    }
    let item = unsafe {
        environment.CreateContextMenuItem(
            &HSTRING::from("Block element…"),
            None,
            COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
        )?
    };
    let chosen_permit = permit.clone();
    let chosen_navigation = navigation.clone();
    let chosen_presented = presented.clone();
    let chosen_controller = controller.clone();
    let chosen = block_element.clone();
    let handler = webview2_com::CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
        if chosen_navigation.activity_is_committed_web_page(activity)
            && windows_context_foreground(&chosen_permit, &chosen_presented, &chosen_controller)
        {
            chosen(activity);
        }
        Ok(())
    }));
    let mut token = Default::default();
    unsafe { item.add_CustomItemSelected(&handler, &mut token)? };
    unsafe { items.InsertValueAtIndex(count, &item) }
}

#[cfg(target_os = "macos")]
struct BlockElementMenuIvars {
    chosen: BlockElementMenuAction,
    activity: NavigationActivity,
    permit: EventPermit,
    navigation: crate::navigation_epoch::NavigationEpochTracker,
    presented: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(target_os = "macos")]
objc2::define_class!(
    #[unsafe(super(objc2::runtime::NSObject))]
    #[thread_kind = objc2::MainThreadOnly]
    #[name = "BasunandaBlockElementMenuTarget"]
    #[ivars = BlockElementMenuIvars]
    struct BlockElementMenuTarget;

    impl BlockElementMenuTarget {
        #[unsafe(method(chooseBlockElement:))]
        fn choose(&self, _item: &objc2_app_kit::NSMenuItem) {
            let ivars = self.ivars();
            if ivars.permit.active_token().is_some()
                && ivars.presented.load(Ordering::Acquire)
                && ivars
                    .navigation
                    .activity_is_committed_web_page(ivars.activity)
            {
                (ivars.chosen)(ivars.activity);
            }
        }
    }

    unsafe impl NSObjectProtocol for BlockElementMenuTarget {}
);

/// Appends "Block element…" to WebKit's own menu for a presented page. The
/// page gains no handler, message or metadata; choosing the entry rechecks
/// the document activity the menu was admitted for.
#[cfg(target_os = "macos")]
pub(super) fn append_macos_block_element_item(
    menu: &objc2_app_kit::NSMenu,
    permit: &EventPermit,
    navigation: &crate::navigation_epoch::NavigationEpochTracker,
    presented: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    activity: NavigationActivity,
    block_element: &BlockElementMenuAction,
) {
    use objc2::rc::Retained;
    use objc2_foundation::{MainThreadMarker, NSString};

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if menu.numberOfItems() > 0 {
        menu.addItem(&objc2_app_kit::NSMenuItem::separatorItem(mtm));
    }
    let target = BlockElementMenuTarget::alloc(mtm).set_ivars(BlockElementMenuIvars {
        chosen: block_element.clone(),
        activity,
        permit: permit.clone(),
        navigation: navigation.clone(),
        presented: presented.clone(),
    });
    // SAFETY: allocated on the main thread with ivars set before init.
    let target: Retained<BlockElementMenuTarget> = unsafe { objc2::msg_send![super(target), init] };
    // SAFETY: the selector takes the NSMenuItem sender. The item retains the
    // target as its represented object, so it lives while the menu tracks.
    let item = unsafe {
        let item = objc2_app_kit::NSMenuItem::initWithTitle_action_keyEquivalent(
            objc2_app_kit::NSMenuItem::alloc(mtm),
            &NSString::from_str("Block element…"),
            Some(objc2::sel!(chooseBlockElement:)),
            objc2_foundation::ns_string!(""),
        );
        item.setTarget(Some(&target));
        let _: () = objc2::msg_send![&*item, setRepresentedObject: &*target];
        item
    };
    menu.addItem(&item);
}

#[cfg(any(target_os = "windows", test))]
pub(super) fn windows_menu_item_allowed(name: &str) -> bool {
    matches!(
        name,
        "back"
            | "forward"
            | "reload"
            | "undo"
            | "redo"
            | "cut"
            | "copy"
            | "paste"
            | "pasteAndMatchStyle"
            | "selectAll"
            | "copyLinkLocation"
            | "copyImage"
            | "copyImageLocation"
            | "saveImageAs"
            | "saveLinkAs"
            | "saveVideoAs"
            | "saveAudioAs"
            | "saveMediaAs"
            | "copyLink"
            | "loop"
            | "showAllControls"
            // This is the runtime's unlocalized command name, including its typo.
            | "pictureInPciture"
            | "pictureInPicture"
            // The runtime's open entries promise a window and open a tab,
            // and lose the background choice; the host's own honest entries
            // replace them after this filter.
            | "inspectElement"
            // WebView2 owns the installed extension's submenu and dispatch.
            // Keep it intact after the same foreground/document checks above.
            | "extension"
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_windows_context_menu_keeps_file_actions_but_denies_unbrokered_surfaces() {
        assert!(windows_menu_item_allowed("saveImageAs"));
        assert!(windows_menu_item_allowed("copyLinkLocation"));
        assert!(windows_menu_item_allowed("extension"));
        assert!(windows_menu_item_allowed("inspectElement"));
        assert!(windows_menu_item_allowed("pictureInPciture"));
        assert!(windows_menu_item_allowed("saveMediaAs"));
        for name in [
            "print",
            "savePageAs",
            "share",
            "unknownFutureCommand",
            // Entries that promise a window and open a tab are replaced by
            // the host's own, never admitted through the filter.
            "openLinkInNewWindow",
            "openLinkInNewTab",
            "openImageInNewWindow",
            "openImageInNewTab",
            // A custom item the runtime or an extension planted is denied;
            // the browser's own entry is appended by the host after this
            // filter, never admitted through it.
            "custom",
        ] {
            assert!(!windows_menu_item_allowed(name));
        }
    }

    #[test]
    fn open_link_entries_are_honest_and_rechecked() {
        let source = include_str!("page_open.rs");
        let entry = source
            .split("fn prepend_open_link_items(")
            .nth(1)
            .expect("windows open link entries")
            .split("fn append_block_element_item(")
            .next()
            .expect("bounded open link entries");
        for label in [
            "Open link in new tab",
            "Open link in background tab",
            "Open image in new tab",
            "Open image in background tab",
        ] {
            assert!(entry.contains(label), "{label}");
        }
        assert!(entry.contains("activity_is_committed_web_page(activity)"));
        assert!(entry.contains("windows_context_foreground"));
        assert!(!entry.contains("ExecuteScript"));
        assert!(!entry.contains("postMessage"));
    }

    #[test]
    fn block_element_menu_entry_is_host_appended_and_rechecked() {
        let source = include_str!("page_open.rs");
        let windows = source
            .split("fn append_block_element_item(")
            .nth(1)
            .expect("windows block element entry")
            .split("struct BlockElementMenuIvars")
            .next()
            .expect("bounded windows entry");
        assert!(windows.contains("\"Block element…\""));
        assert!(windows.contains("activity_is_committed_web_page(activity)"));
        assert!(windows.contains("windows_context_foreground"));
        let macos = source
            .split("fn append_macos_block_element_item(")
            .nth(1)
            .expect("macos block element entry")
            .split("fn windows_menu_item_allowed")
            .next()
            .expect("bounded macos entry");
        assert!(macos.contains("\"Block element…\""));
        assert!(source.contains("activity_is_committed_web_page(ivars.activity)"));
        // Neither entry hands the page a handler or a message channel.
        for entry in [windows, macos] {
            assert!(!entry.contains("ExecuteScript"));
            assert!(!entry.contains("postMessage"));
            assert!(!entry.contains("with_ipc_handler"));
        }
    }
}
