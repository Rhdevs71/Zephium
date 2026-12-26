//! Document-scoped, bounded style delivery. No page-to-native bridge.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use basunanda_core::blocker::{
    BlockerMode, BlockerSite, ContentRuleDigest, NetworkDecision, NetworkRequest,
    NetworkRequestPolicy, NetworkRequestSourceKind, NetworkResourceType,
};
use basunanda_core::ids::{ItemId, ProfileId};
use basunanda_core::ports::engine::NavigationBlockReason;
use sha2::{Digest, Sha256};

use super::dispatch::with_document_style;
use super::permits::EventPermit;
use super::EngineHost;

pub(super) type SitePreferencesSlot =
    Rc<RefCell<Option<Arc<basunanda_core::blocker::PreparedBlockerSites>>>>;

/// What judges a profile's pages and frames before they load.
pub(super) type NavigationSlot = Rc<RefCell<NavigationGuard>>;
/// Whether a view refuses a page, or a frame (`true`), before it loads.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) type NavigationJudge = dyn Fn(&str, bool, bool) -> bool;
type Policy = Arc<dyn NetworkRequestPolicy>;

#[derive(Default)]
pub(super) struct NavigationGuard {
    /// uBlock Origin's badware list.
    pub(super) badware: Option<Policy>,
    /// The lists' own `$document` rules, where the engine does not apply
    /// them itself (WebView2; WebKit's content rules do).
    pub(super) lists: Option<Policy>,
    /// The aggressive-only layer's `$document`/`$popup` rules, judged only
    /// when the source's effective mode is Aggressive.
    pub(super) aggressive: Option<Policy>,
    /// Hosts the person opened anyway, until the app quits.
    pub(super) allowed: std::collections::HashSet<String>,
}

/// Where a new view first goes: the address it was opened for or, when the
/// lists refuse that, a blank page under the explanation, with the reason.
/// The view is then never built on a navigation it must cancel.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(super) fn first_navigation(
    preferences: SitePreferencesSlot,
    navigation: NavigationSlot,
    url: &str,
) -> (&str, Option<NavigationBlockReason>) {
    match ViewSiteScope::new(preferences, navigation, url).blocks_navigation(url, false) {
        Some(reason) => ("about:blank", Some(reason)),
        None => (url, None),
    }
}

struct PopupChain {
    opener: String,
    /// A real (non-blank) document has committed in the child.
    committed: bool,
    hops: u8,
}

/// Redirect chains longer than this are judged as ordinary documents again;
/// no legitimate popup redirect chain needs more hops, and an unbounded
/// chain would judge a long-lived tab against its opener forever.
const MAX_POPUP_CHAIN_HOPS: u8 = 16;

pub(super) struct ViewSiteScope {
    preferences: SitePreferencesSlot,
    navigation: NavigationSlot,
    target: RefCell<String>,
    /// A popup child's chain back to its opener. Every top-level hop is
    /// judged against the opener until the person takes the tab over
    /// (host navigation, or a link click after a real document committed),
    /// so `about:blank -> clean redirector -> ads` cannot launder itself
    /// through the first clean hop. This is Standard behavior, not only
    /// Aggressive.
    popup_chain: RefCell<Option<PopupChain>>,
    pub(super) pause: crate::platform::content_pause::ContentPause,
    pub(super) protection: crate::platform::content_protection::ViewProtection,
    pub(super) top_document: crate::platform::top_document::TopDocument,
}

impl ViewSiteScope {
    pub(super) fn new(
        preferences: SitePreferencesSlot,
        navigation: NavigationSlot,
        url: &str,
    ) -> Rc<Self> {
        let scope = Rc::new(Self {
            preferences,
            navigation,
            target: RefCell::new(url.to_owned()),
            popup_chain: RefCell::new(None),
            pause: Default::default(),
            protection: Default::default(),
            top_document: Default::default(),
        });
        scope.refresh();
        scope
    }
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    pub(super) fn set_popup_opener(&self, opener: String) {
        self.popup_chain.replace(Some(PopupChain {
            opener,
            committed: false,
            hops: 0,
        }));
    }
    /// The opener a nested popup inherits: a popup opened from a tainted
    /// child is judged against the original opener, not the redirector.
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    pub(super) fn popup_chain_opener(&self) -> Option<String> {
        self.popup_chain
            .borrow()
            .as_ref()
            .map(|chain| chain.opener.clone())
    }
    /// The person chose this tab's next document themselves (address bar,
    /// bookmark, Continue anyway): the popup chain ends.
    pub(super) fn clear_popup_chain(&self) {
        self.popup_chain.replace(None);
    }
    pub(super) fn navigating(&self, url: &str) {
        self.target.replace(url.to_owned());
        self.refresh();
    }
    /// Only Windows judges requests against the main document; WebKit names
    /// each request's own frame.
    pub(super) fn committed(&self, url: &str) {
        if url != "about:blank" {
            if let Some(chain) = self.popup_chain.borrow_mut().as_mut() {
                chain.committed = true;
            }
        }
        #[cfg(target_os = "windows")]
        self.top_document.committed(url);
        #[cfg(not(target_os = "windows"))]
        let _ = url;
    }
    pub(super) fn refresh(&self) {
        let mode = self.mode_at(&self.target.borrow());
        self.pause
            .set_mode(mode == BlockerMode::Off, mode == BlockerMode::Aggressive);
    }
    /// The effective mode for a document URL. Preferences that have not
    /// loaded yet pause network blocking (Off) but navigation judging
    /// treats the site as Standard, so a scam page is refused even before
    /// the person's choices arrive.
    pub(super) fn mode_at(&self, url: &str) -> BlockerMode {
        match self.preferences.borrow().as_ref() {
            None => BlockerMode::Off,
            Some(preferences) => BlockerSite::from_url(url)
                .map(|site| preferences.effective_mode(&site))
                .unwrap_or_else(|| preferences.global_mode()),
        }
    }
    fn judge_mode_at(&self, url: &str) -> BlockerMode {
        match self.preferences.borrow().as_ref() {
            None => BlockerMode::Standard,
            Some(_) => self.mode_at(url),
        }
    }
    /// Why the lists refuse a page, or a frame of the view's page, before it
    /// loads. A site with protection paused is not judged, nor a host the
    /// person opened anyway.
    pub(super) fn blocks_navigation(
        &self,
        url: &str,
        frame: bool,
    ) -> Option<NavigationBlockReason> {
        self.blocks_navigation_with_gesture(url, frame, false)
    }

    /// `user_gesture` is a platform-proven link activation, never a value
    /// the page can report. It only ends a popup chain after a real
    /// document committed in the child, and that navigation is still
    /// judged against the opener first.
    pub(super) fn blocks_navigation_with_gesture(
        &self,
        url: &str,
        frame: bool,
        user_gesture: bool,
    ) -> Option<NavigationBlockReason> {
        if !frame && url == "about:blank" {
            // The blank itself is not a target and is never judged; a popup
            // child keeps its chain for the real navigation that follows.
            return None;
        }
        if !frame {
            let chain = {
                let mut slot = self.popup_chain.borrow_mut();
                match slot.as_mut() {
                    Some(chain) if chain.hops < MAX_POPUP_CHAIN_HOPS => {
                        chain.hops += 1;
                        Some((chain.opener.clone(), chain.committed))
                    }
                    Some(_) => {
                        *slot = None;
                        None
                    }
                    None => None,
                }
            };
            if let Some((opener, committed)) = chain {
                let refused = self
                    .judge(url, &opener, NetworkResourceType::Popup, true)
                    .or_else(|| self.judge(url, &opener, NetworkResourceType::Document, true))
                    .or_else(|| self.judge(url, url, NetworkResourceType::Document, false));
                if refused.is_none()
                    && user_gesture
                    && committed
                    && self.judge_mode_at(&opener) != BlockerMode::Aggressive
                {
                    self.clear_popup_chain();
                }
                return refused;
            }
        }
        let page = self.target.borrow().clone();
        let (source, kind) = if frame {
            (page.as_str(), NetworkResourceType::Subdocument)
        } else {
            (url, NetworkResourceType::Document)
        };
        self.judge(url, source, kind, frame)
    }
    /// Why the lists refuse a new tab `url` opened from the document
    /// committed at `opener`. Judged as a popup, so `$popup` rules apply
    /// even when a click elsewhere on the page lent the request its
    /// gesture (the popunder pattern); a paused opener is not judged.
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    pub(super) fn blocks_popup(
        &self,
        url: &str,
        opener: Option<&str>,
    ) -> Option<NavigationBlockReason> {
        let page = self.target.borrow().clone();
        let source = opener.unwrap_or(page.as_str());
        // Popup or Document: $popup and $document rules both name targets
        // a new tab must not reach from this opener.
        self.judge(url, source, NetworkResourceType::Popup, true)
            .or_else(|| self.judge(url, source, NetworkResourceType::Document, true))
    }
    fn judge(
        &self,
        url: &str,
        source: &str,
        kind: NetworkResourceType,
        approximate: bool,
    ) -> Option<NavigationBlockReason> {
        let (badware, lists, aggressive) = {
            let guard = self.navigation.borrow();
            if url::Url::parse(url)
                .ok()
                .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
                .is_some_and(|host| guard.allowed.contains(&host))
            {
                return None;
            }
            (
                guard.badware.clone(),
                guard.lists.clone(),
                guard.aggressive.clone(),
            )
        };
        if badware.is_none() && lists.is_none() && aggressive.is_none() {
            return None;
        }
        // Off turns ad blocking off for the site; it does not turn off
        // scam/malware navigation protection, which is a separate safety
        // layer with its own Continue-anyway escape.
        let mode = self.judge_mode_at(source);
        // A frame or popup is judged against the top page, which need not be
        // the document that asked: that is an approximation, never exact.
        let request = if approximate {
            NetworkRequest::top_level_approximation(
                url,
                source,
                "GET",
                kind,
                NetworkRequestSourceKind::Document,
            )?
        } else {
            NetworkRequest::exact(url, source, "GET", kind, NetworkRequestSourceKind::Document)?
        };
        let refuses = |policy: &Option<Policy>| {
            policy
                .as_ref()
                .is_some_and(|policy| policy.decide(&request) == NetworkDecision::Block)
        };
        if refuses(&badware) {
            Some(NavigationBlockReason::Badware)
        } else if (mode != BlockerMode::Off && refuses(&lists))
            || (mode == BlockerMode::Aggressive && refuses(&aggressive))
        {
            Some(NavigationBlockReason::FilterLists)
        } else {
            None
        }
    }
    /// Opens the host of `url` in this view's profile until the app quits.
    pub(super) fn allow_navigation(&self, url: &str) {
        if let Some(host) = url::Url::parse(url)
            .ok()
            .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
        {
            self.navigation.borrow_mut().allowed.insert(host);
        }
    }
}
use crate::navigation_epoch::{NavigationEpoch, NavigationEpochTracker};

const INSPECT: &str = "(()=>{const a=globalThis.__basunanda_content_style_v1__;return a&&a.version===1?a.inspectEncoded():null})()";
const MAX_DELIVERY_BYTES: usize = 64 * 1024 * 1024;
static DELIVERY_BYTES: AtomicUsize = AtomicUsize::new(0);

// Both initial sheets and incremental replies share one retained-script budget.
pub(super) fn charge_script(bytes: usize) -> Option<usize> {
    let charge = bytes.checked_mul(3)?;
    DELIVERY_BYTES
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current
                .checked_add(charge)
                .filter(|total| *total <= MAX_DELIVERY_BYTES)
        })
        .ok()?;
    Some(charge)
}
pub(super) fn release_script(charge: usize) {
    DELIVERY_BYTES.fetch_sub(charge, Ordering::Relaxed);
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct StyleKey {
    pub(super) epoch: NavigationEpoch,
    pub(super) url: String,
    pub(super) subscription: Option<ContentRuleDigest>,
    personal: Option<ContentRuleDigest>,
    page_style: Option<String>,
    cursor: Option<String>,
    paused: bool,
}

#[derive(Default)]
pub(super) struct DocumentStyleState(Mutex<StyleState>);

#[derive(Default)]
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
struct StyleState {
    sequence: u64,
    active: Option<u64>,
    pending_key: Option<StyleKey>,
    applied_key: Option<StyleKey>,
    dirty: bool,
    force_full: bool,
    in_flight: usize,
    generic_active: bool,
    generic_visible: bool,
    generic_visibility_revision: u64,
    generic_enabled: bool,
    generic_fingerprint: String,
    document_token: String,
}

impl DocumentStyleState {
    fn lock(&self) -> MutexGuard<'_, StyleState> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(super) fn begin_generic(&self) -> Option<(StyleKey, String, String, u64)> {
        let mut state = self.lock();
        let key = state.applied_key.clone()?;
        if state.generic_active || !state.generic_enabled || key.paused {
            return None;
        }
        state.generic_active = true;
        Some((
            key,
            state.generic_fingerprint.clone(),
            state.document_token.clone(),
            state.generic_visibility_revision,
        ))
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(super) fn generic_visibility(&self, visible: bool) -> u64 {
        let mut state = self.lock();
        if state.generic_visible != visible {
            state.generic_visible = visible;
            state.generic_visibility_revision = state.generic_visibility_revision.saturating_add(1);
        }
        state.generic_visibility_revision
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(super) fn end_generic(&self) {
        self.lock().generic_active = false;
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(super) fn generic_current(&self, key: &StyleKey, fingerprint: &str) -> bool {
        let state = self.lock();
        state.generic_enabled
            && state.applied_key.as_ref() == Some(key)
            && state.generic_fingerprint == fingerprint
    }

    /// Ends one delivery; true when a newer change waited on it (a URL change
    /// in place, say), which nothing else would ever deliver.
    fn settle(&self, sequence: u64) -> bool {
        let mut state = self.lock();
        state.in_flight -= 1;
        if state.active != Some(sequence) {
            return false;
        }
        state.active = None;
        state.pending_key = None;
        std::mem::take(&mut state.dirty)
    }
}

struct Delivery {
    id: ItemId,
    dispatch: crate::MainThreadDispatch,
    state: Arc<DocumentStyleState>,
    sequence: u64,
    charged_bytes: usize,
    reuse: bool,
    force_full: bool,
    generic_enabled: bool,
    generic_fingerprint: String,
    document_token: String,
    key: StyleKey,
    navigation: NavigationEpochTracker,
    permit: EventPermit,
    provider: Option<Arc<dyn basunanda_core::blocker::DocumentStyleProvider>>,
    personal: Arc<str>,
    page_style: Arc<str>,
    cursor: Arc<str>,
}

impl Drop for Delivery {
    fn drop(&mut self) {
        release_script(self.charged_bytes);
        // The dispatch runs inline on the main thread, where the refresh takes
        // this lock again: `settle` returns with it released.
        if self.state.settle(self.sequence) {
            let id = self.id;
            let _ = (self.dispatch)(Box::new(move || {
                let _ = with_document_style(id, move |host| host.refresh_document_styles(id));
            }));
        }
    }
}

struct DocumentIdentity {
    token: String,
    url: String,
    subscription: Option<String>,
}

impl EngineHost {
    /// Replaces the Ask panel style of one registrable site; empty removes it.
    /// The CSS was validated and re-serialized by the page-assist core.
    pub(crate) fn set_page_style(&mut self, profile: ProfileId, site: String, css: Arc<str>) {
        if self.erasure_tombstones.contains(&profile) || site.is_empty() || css.len() > 16 * 1024 {
            return;
        }
        let styles = self.page_styles.entry(profile).or_default();
        if css.is_empty() {
            styles.remove(&site);
        } else if styles.len() < 4096 || styles.contains_key(&site) {
            styles.insert(site, css);
        }
        self.refresh_profile_document_styles(profile);
    }

    /// Replaces the custom-cursor sheet on every content document; empty
    /// restores the system cursor. Constant CSS from the preference table.
    pub(crate) fn set_cursor_style(&mut self, css: Arc<str>) {
        if css.len() > 4096 || self.cursor_style == css {
            return;
        }
        self.cursor_style = css;
        let ids: Vec<_> = self.partitions.keys().copied().collect();
        for id in ids {
            self.refresh_document_styles(id);
        }
    }

    /// The page style for `url`: the stored site its host is, or ends in.
    fn page_style_for(&self, profile: ProfileId, url: &str) -> Arc<str> {
        let styles = self.page_styles.get(&profile);
        let host = url::Url::parse(url).ok().and_then(|url| {
            url.host_str()
                .map(|host| host.trim_end_matches('.').to_ascii_lowercase())
        });
        styles
            .zip(host)
            .and_then(|(styles, host)| style_for_host(styles, &host).cloned())
            .unwrap_or_else(|| Arc::from(""))
    }

    pub(crate) fn set_blocker_site_preferences(
        &mut self,
        profile: ProfileId,
        preferences: Arc<basunanda_core::blocker::PreparedBlockerSites>,
    ) -> bool {
        if self.erasure_tombstones.contains(&profile)
            || (!self.blocker_sites.contains_key(&profile)
                && self.blocker_sites.len() >= basunanda_core::session::MAX_SESSION_PROFILES)
        {
            return false;
        }
        let slot = self.blocker_sites.entry(profile).or_default();
        if slot.borrow().as_ref().is_some_and(|current| {
            current.revision() > preferences.revision()
                || (current.revision() == preferences.revision()
                    && !current.same_content(&preferences))
        }) {
            return false;
        }
        slot.replace(Some(preferences));
        for (id, view) in &self.views {
            if self
                .partitions
                .get(id)
                .is_some_and(|partition| partition.profile() == profile)
            {
                view.site_scope.refresh();
            }
        }
        if let Some(spare) = self
            .spare
            .as_ref()
            .filter(|spare| spare.partition.profile() == profile)
        {
            spare.view.site_scope.refresh();
        }
        self.refresh_profile_document_styles(profile);
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        self.refresh_profile_scriptlets(profile);
        true
    }
    pub(crate) fn set_blocker_global_mode(
        &mut self,
        profile: ProfileId,
        mode: BlockerMode,
    ) -> bool {
        if self.erasure_tombstones.contains(&profile) {
            return false;
        }
        let Some(slot) = self.blocker_sites.get(&profile) else {
            // Site preferences have not loaded; their publish carries the
            // current global mode, and views stay paused until then.
            return true;
        };
        let Some(current) = slot.borrow().clone() else {
            return true;
        };
        if current.global_mode() == mode {
            return true;
        }
        slot.replace(Some(current.with_global(mode)));
        for (id, view) in &self.views {
            if self
                .partitions
                .get(id)
                .is_some_and(|partition| partition.profile() == profile)
            {
                view.site_scope.refresh();
            }
        }
        if let Some(spare) = self
            .spare
            .as_ref()
            .filter(|spare| spare.partition.profile() == profile)
        {
            spare.view.site_scope.refresh();
        }
        self.refresh_profile_document_styles(profile);
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        self.refresh_profile_scriptlets(profile);
        true
    }
    pub(super) fn refresh_profile_document_styles(&mut self, profile: ProfileId) {
        let ids: Vec<_> = self
            .partitions
            .iter()
            .filter_map(|(id, p)| (p.profile() == profile).then_some(*id))
            .collect();
        for id in ids {
            self.refresh_document_styles(id);
        }
    }

    /// Delivers the refresh a dormant view skipped, once it is awake again.
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    pub(super) fn refresh_missed_styles(&mut self, id: ItemId) {
        #[cfg(target_os = "windows")]
        let suspending = self.suspending.contains(&id);
        #[cfg(target_os = "macos")]
        let suspending = false;
        if !self.dormant.contains(&id) && !suspending && self.styles_missed.remove(&id) {
            self.refresh_document_styles(id);
        }
    }

    pub(super) fn refresh_document_styles(&mut self, id: ItemId) {
        #[cfg(not(target_os = "windows"))]
        if self.shutdown_completion.is_some() {
            return;
        }
        // A sleeping page is not woken to restyle; it is owed the refresh.
        #[cfg(target_os = "windows")]
        if self.dormant.contains(&id) || self.suspending.contains(&id) {
            self.styles_missed.insert(id);
            return;
        }
        #[cfg(target_os = "macos")]
        if self.dormant.contains(&id) {
            self.styles_missed.insert(id);
            return;
        }
        let Some(profile) = self.partitions.get(&id).map(|p| p.profile()) else {
            return;
        };
        let Some(sites) = self
            .blocker_sites
            .get(&profile)
            .and_then(|slot| slot.borrow().clone())
        else {
            return;
        };
        let Some(view) = self.views.get(&id) else {
            return;
        };
        let Some((epoch, url)) = view.navigation.committed_snapshot() else {
            return;
        };
        let Some(site) = BlockerSite::from_url(&url) else {
            return;
        };
        let site_policy = sites.get(&site);
        // Off silences subscription cosmetics and personal hides alike.
        let paused = sites.effective_mode(&site) == BlockerMode::Off;
        let provider = self
            .content_policies
            .get(&profile)
            .and_then(|p| p.applied.as_ref())
            .and_then(|p| p.cosmetics.clone());
        let page_style = self.page_style_for(profile, &url);
        let key = StyleKey {
            epoch,
            url: url.clone(),
            subscription: provider.as_ref().map(|p| p.fingerprint()),
            personal: site_policy.map(|p| p.fingerprint),
            page_style: (!page_style.is_empty()).then(|| css_digest(&page_style)),
            cursor: (!self.cursor_style.is_empty()).then(|| css_digest(&self.cursor_style)),
            paused,
        };
        let state = view.content_styles.clone();
        {
            let mut status = state.lock();
            if status.applied_key.as_ref() == Some(&key) {
                drop(status);
                self.refresh_generic_styles(id);
                return;
            }
            if status.active.is_some() {
                let replaced_document = status
                    .pending_key
                    .as_ref()
                    .is_some_and(|pending| pending.epoch != epoch);
                if !replaced_document || status.in_flight >= 2 {
                    if status.pending_key.as_ref() != Some(&key) {
                        status.dirty = true;
                    }
                    return;
                }
            }
        }
        let personal = if paused {
            Arc::from("")
        } else {
            site_policy
                .map(|p| p.css.clone())
                .unwrap_or_else(|| Arc::from(""))
        };
        let sequence = {
            let status = state.lock();
            if (paused || provider.is_none())
                && personal.is_empty()
                && page_style.is_empty()
                && self.cursor_style.is_empty()
                && status.applied_key.is_none()
            {
                return;
            }
            let Some(sequence) = status.sequence.checked_add(1) else {
                return;
            };
            sequence
        };
        // Heavy policy lookup, hashing and JSON construction run on one worker.
        if self.style_worker.is_none() {
            self.style_worker =
                super::style_worker::StyleWorker::new(self.main_dispatch.clone()).ok();
        }
        if self.style_worker.is_none() {
            return;
        }
        {
            let mut status = state.lock();
            status.sequence = sequence;
            status.active = Some(sequence);
            status.pending_key = Some(key.clone());
            status.dirty = false;
            status.in_flight += 1;
        }
        let force_full = state.lock().force_full;
        let delivery = Delivery {
            id,
            dispatch: self.main_dispatch.clone(),
            state,
            reuse: false,
            force_full,
            generic_enabled: false,
            generic_fingerprint: String::new(),
            document_token: String::new(),
            sequence,
            charged_bytes: 0,
            key,
            provider: if paused { None } else { provider },
            personal,
            page_style,
            cursor: self.cursor_style.clone(),
            navigation: view.navigation.clone(),
            permit: view.event_permit.clone(),
        };
        // Wry's callback is Send + Fn, not FnOnce. Contain duplicate callbacks
        // and retain exactly one owner without holding a lock across native work.
        let completion = Mutex::new(Some(delivery));
        let _ = view.evaluate_script_with_callback(INSPECT, move |result| {
            let Some(delivery) = completion.lock().unwrap_or_else(|p| p.into_inner()).take() else {
                return;
            };
            if result.len() > 72 * 1024
                || !delivery
                    .navigation
                    .matches_committed_snapshot(delivery.key.epoch, &delivery.key.url)
            {
                return;
            }
            let Some(identity) = serde_json::from_str::<Option<String>>(&result)
                .ok()
                .flatten()
                .filter(|s| s.len() <= 36 * 1024)
                .and_then(|s| decode_identity(&s))
            else {
                return;
            };
            if identity.url != delivery.key.url
                || identity.token.len() != 32
                || !identity.token.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return;
            }
            let _ = with_document_style(id, move |host| {
                host.prepare_document_styles(id, delivery, identity)
            });
        });
    }

    fn prepare_document_styles(
        &mut self,
        id: ItemId,
        mut delivery: Delivery,
        identity: DocumentIdentity,
    ) {
        let Some(worker) = &self.style_worker else {
            return;
        };
        worker.submit(move || {
            if !delivery
                .navigation
                .matches_committed_snapshot(delivery.key.epoch, &delivery.key.url)
            {
                return None;
            }
            let plan = match delivery
                .provider
                .as_ref()
                .map(|p| p.document_plan(&delivery.key.url))
                .transpose()
            {
                Ok(Some(plan)) => plan,
                Ok(None) => basunanda_core::blocker::DocumentStylePlan::empty(),
                Err(_) => return None,
            };
            let fingerprint = plan.fingerprint().as_bytes().iter().fold(
                String::with_capacity(64),
                |mut output, byte| {
                    use std::fmt::Write;
                    let _ = write!(output, "{byte:02x}");
                    output
                },
            );
            // The renderer reports only an identity. Native still computes the
            // exact URL-dependent plan, including generichide exceptions. A
            // same-document navigation or personal edit can then reuse the
            // installed subscription without encoding/copying its whole index.
            delivery.generic_enabled = plan.generic_index.as_ref() != "[]";
            delivery.generic_fingerprint = fingerprint.clone();
            delivery.document_token = identity.token.clone();
            delivery.reuse =
                !delivery.force_full && identity.subscription.as_ref() == Some(&fingerprint);
            let script = document_style_script(
                &identity,
                delivery.sequence,
                &fingerprint,
                &plan,
                DocumentStyleSheets {
                    personal: &delivery.personal,
                    page_style: &delivery.page_style,
                    cursor: &delivery.cursor,
                },
                delivery.reuse,
            );
            if script.len() > 4 * 1024 * 1024 {
                return None;
            }
            delivery.charged_bytes = charge_script(script.len())?;
            Some(Box::new(move || {
                let _ = with_document_style(id, move |host| {
                    host.deliver_document_styles(id, delivery, script)
                });
            }))
        });
    }

    fn deliver_document_styles(&mut self, id: ItemId, delivery: Delivery, script: String) {
        let restart = {
            let mut state = delivery.state.lock();
            if state.active != Some(delivery.sequence) {
                return;
            }
            std::mem::take(&mut state.dirty)
        };
        if restart {
            drop(delivery);
            self.refresh_document_styles(id);
            return;
        }
        let Some(view) = self.views.get(&id) else {
            return;
        };
        if !super::permits::navigation_callback_matches(
            &view.event_permit,
            &view.navigation,
            &delivery.permit,
            &delivery.navigation,
            delivery.key.epoch,
        ) || !delivery
            .navigation
            .matches_committed_snapshot(delivery.key.epoch, &delivery.key.url)
        {
            return;
        }
        let completion = Mutex::new(Some(delivery));
        let _ = view.evaluate_script_with_callback(&script, move |result| {
            let Some(delivery) = completion.lock().unwrap_or_else(|p| p.into_inner()).take() else {
                return;
            };
            let dirty = {
                let mut state = delivery.state.lock();
                if state.active != Some(delivery.sequence) {
                    return;
                }
                if result == "true"
                    && delivery
                        .navigation
                        .matches_committed_snapshot(delivery.key.epoch, &delivery.key.url)
                {
                    state.applied_key = Some(delivery.key.clone());
                    state.generic_enabled = delivery.generic_enabled;
                    state.generic_fingerprint = delivery.generic_fingerprint.clone();
                    state.document_token = delivery.document_token.clone();
                    state.force_full = false;
                }
                if result != "true" && delivery.reuse {
                    // The page may have removed the sheet between inspection
                    // and delivery. Retry once with bytes, never a reuse loop.
                    state.force_full = true;
                    state.applied_key = None;
                    state.dirty = true;
                }
                std::mem::take(&mut state.dirty)
            };
            drop(delivery);
            if dirty {
                let _ = with_document_style(id, move |host| host.refresh_document_styles(id));
            } else if result == "true" {
                let _ = super::dispatch::with_generic_style(id, move |host| {
                    host.refresh_generic_styles(id)
                });
            }
        });
    }
}

struct DocumentStyleSheets<'a> {
    personal: &'a str,
    page_style: &'a str,
    cursor: &'a str,
}

fn document_style_script(
    identity: &DocumentIdentity,
    sequence: u64,
    fingerprint: &str,
    plan: &basunanda_core::blocker::DocumentStylePlan,
    sheets: DocumentStyleSheets<'_>,
    reuse: bool,
) -> String {
    let DocumentStyleSheets {
        personal,
        page_style,
        cursor,
    } = sheets;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let index = serde_json::json!(!reuse && plan.generic_index.as_ref() != "[]");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let index = serde_json::json!(if reuse {
        ""
    } else {
        plan.generic_index.as_ref()
    });
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let exceptions = "";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let exceptions = if reuse { "" } else { plan.exceptions.as_ref() };
    let arguments = serde_json::json!([
        identity.token,
        identity.url,
        format!("{sequence:016x}"),
        fingerprint,
        if reuse { "" } else { plan.css.as_ref() },
        index,
        exceptions,
        css_digest(personal),
        personal,
        css_digest(page_style),
        page_style,
        css_digest(cursor),
        cursor,
    ]);
    let subscription = if reuse {
        "a.reuseSubscription(p[0],p[1],p[2],p[3])"
    } else {
        "a.subscription(p[0],p[1],p[2],p[3],p[4],p[5],p[6])"
    };
    format!(
        "((p)=>{{const a=globalThis.__basunanda_content_style_v1__;if(!a)return false;const s={subscription};const u=a.apply('personal',p[0],p[1],p[2],p[7],p[8]);const v=a.apply('page-style',p[0],p[1],p[2],p[9],p[10]);const w=a.apply('cursor',p[0],p[1],p[2],p[11],p[12]);return s===true&&u===true&&v===true&&w===true;}})({arguments})"
    )
}

/// The style stored for `host` itself or the nearest site it belongs to;
/// never a bare top-level domain.
fn style_for_host<'a>(
    styles: &'a std::collections::HashMap<String, Arc<str>>,
    host: &str,
) -> Option<&'a Arc<str>> {
    let mut candidate = host;
    loop {
        if let Some(css) = styles.get(candidate) {
            return Some(css);
        }
        match candidate.split_once('.') {
            Some((_, rest)) if rest.contains('.') => candidate = rest,
            _ => return None,
        }
    }
}

fn css_digest(css: &str) -> String {
    use std::fmt::Write;
    let mut output = String::with_capacity(64);
    for byte in Sha256::digest(css.as_bytes()) {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn decode_identity(text: &str) -> Option<DocumentIdentity> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let object = value.as_object()?;
    if object.len() != 3 {
        return None;
    }
    Some(DocumentIdentity {
        token: object.get("token")?.as_str()?.to_owned(),
        url: object.get("url")?.as_str()?.to_owned(),
        subscription: match object.get("subscription")? {
            serde_json::Value::Null => None,
            serde_json::Value::String(value)
                if value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()) =>
            {
                Some(value.clone())
            }
            _ => return None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type Judged = (
        String,
        Option<String>,
        NetworkResourceType,
        basunanda_core::blocker::NetworkAttribution,
    );
    struct Refuses(Mutex<Vec<Judged>>);

    impl NetworkRequestPolicy for Refuses {
        fn decide(&self, request: &NetworkRequest<'_>) -> NetworkDecision {
            self.0.lock().unwrap().push((
                request.url().to_owned(),
                request.source_url().map(str::to_owned),
                request.resource_type(),
                request.attribution(),
            ));
            if request.url().contains("scam") {
                NetworkDecision::Block
            } else {
                NetworkDecision::Allow
            }
        }
    }

    #[test]
    fn navigations_are_judged_by_the_profile_policy_except_on_a_paused_site() {
        let paused = BlockerSite::from_url("https://paused.example/").unwrap();
        let preferences: SitePreferencesSlot = Rc::new(RefCell::new(
            basunanda_core::blocker::PreparedBlockerSites::new(1, [(paused, true, Arc::from(""))]),
        ));
        let navigation: NavigationSlot = Rc::default();
        let scope = ViewSiteScope::new(preferences, navigation.clone(), "https://news.example/");
        assert_eq!(
            scope.blocks_navigation("https://scam.example/", false),
            None
        );
        let policy = Arc::new(Refuses(Mutex::default()));
        navigation.borrow_mut().badware = Some(policy.clone());
        let badware = Some(NavigationBlockReason::Badware);
        assert_eq!(
            scope.blocks_navigation("https://scam.example/", false),
            badware
        );
        assert_eq!(
            scope.blocks_navigation("https://scam.example/ad", true),
            badware
        );
        assert_eq!(
            scope.blocks_navigation("https://fine.example/", false),
            None
        );
        assert_eq!(
            policy.0.lock().unwrap()[..2],
            [
                (
                    "https://scam.example/".to_owned(),
                    Some("https://scam.example/".to_owned()),
                    NetworkResourceType::Document,
                    basunanda_core::blocker::NetworkAttribution::Exact,
                ),
                (
                    "https://scam.example/ad".to_owned(),
                    Some("https://news.example/".to_owned()),
                    NetworkResourceType::Subdocument,
                    basunanda_core::blocker::NetworkAttribution::TopLevelApproximation,
                ),
            ]
        );
        scope.navigating("https://paused.example/");
        // Off is an ad-blocking choice, not a safety opt-out: the badware
        // list still judges frames and documents from a paused site.
        assert_eq!(
            scope.blocks_navigation("https://scam.example/ad", true),
            badware
        );
        assert_eq!(
            scope.blocks_navigation("https://scam.example/", false),
            badware
        );
        assert_eq!(
            scope.blocks_navigation("https://paused.example/scam", false),
            badware
        );
        scope.allow_navigation("https://SCAM.example/elsewhere");
        assert_eq!(
            scope.blocks_navigation("https://scam.example/", false),
            None
        );
    }

    #[test]
    fn popups_are_judged_against_the_opener_as_popups() {
        let paused = BlockerSite::from_url("https://paused.example/").unwrap();
        let preferences: SitePreferencesSlot = Rc::new(RefCell::new(
            basunanda_core::blocker::PreparedBlockerSites::new(1, [(paused, true, Arc::from(""))]),
        ));
        let navigation: NavigationSlot = Rc::default();
        let scope = ViewSiteScope::new(preferences, navigation.clone(), "https://news.example/");
        let policy = Arc::new(Refuses(Mutex::default()));
        navigation.borrow_mut().lists = Some(policy.clone());
        assert_eq!(
            scope.blocks_popup(
                "https://scam.example/landing",
                Some("https://news.example/story")
            ),
            Some(NavigationBlockReason::FilterLists)
        );
        assert_eq!(
            scope.blocks_popup("https://fine.example/", Some("https://news.example/story")),
            None
        );
        // Protection paused on the opener lets its popups through.
        assert_eq!(
            scope.blocks_popup(
                "https://scam.example/landing",
                Some("https://paused.example/")
            ),
            None
        );
        let seen = policy.0.lock().unwrap();
        assert_eq!(seen[0].2, NetworkResourceType::Popup);
        assert_eq!(seen[0].1.as_deref(), Some("https://news.example/story"));
    }

    #[test]
    fn a_popup_chain_is_judged_against_its_opener_on_every_hop_in_standard() {
        let preferences: SitePreferencesSlot = Rc::new(RefCell::new(
            basunanda_core::blocker::PreparedBlockerSites::new(1, std::iter::empty()),
        ));
        let navigation: NavigationSlot = Rc::default();
        let scope = ViewSiteScope::new(preferences, navigation.clone(), "about:blank");
        let policy = Arc::new(Refuses(Mutex::default()));
        navigation.borrow_mut().lists = Some(policy.clone());
        scope.set_popup_opener("https://news.example/story".to_owned());
        // The blank itself is not the target.
        assert_eq!(scope.blocks_navigation("about:blank", false), None);
        // A clean redirector hop does not launder the chain.
        assert_eq!(
            scope.blocks_navigation("https://redirector.example/go", false),
            None
        );
        scope.committed("https://redirector.example/go");
        assert_eq!(
            scope.blocks_navigation("https://hop.example/next", false),
            None
        );
        // The ads destination several hops later is still a popup of the
        // opener, in Standard.
        assert_eq!(
            scope.blocks_navigation("https://scam.example/landing", false),
            Some(NavigationBlockReason::FilterLists)
        );
        let seen = policy.0.lock().unwrap();
        // Every hop is judged as a popup and as a document against the
        // opener before the ordinary exact document judgment against the
        // destination itself. The final hop stops at the opener popup
        // judgment because that already refuses it.
        let judged: Vec<_> = seen
            .iter()
            .map(|judged| (judged.0.as_str(), judged.1.as_deref(), judged.2, judged.3))
            .collect();
        let opener = Some("https://news.example/story");
        let approximate = basunanda_core::blocker::NetworkAttribution::TopLevelApproximation;
        let exact = basunanda_core::blocker::NetworkAttribution::Exact;
        assert_eq!(
            judged,
            vec![
                (
                    "https://redirector.example/go",
                    opener,
                    NetworkResourceType::Popup,
                    approximate,
                ),
                (
                    "https://redirector.example/go",
                    opener,
                    NetworkResourceType::Document,
                    approximate,
                ),
                (
                    "https://redirector.example/go",
                    Some("https://redirector.example/go"),
                    NetworkResourceType::Document,
                    exact,
                ),
                (
                    "https://hop.example/next",
                    opener,
                    NetworkResourceType::Popup,
                    approximate,
                ),
                (
                    "https://hop.example/next",
                    opener,
                    NetworkResourceType::Document,
                    approximate,
                ),
                (
                    "https://hop.example/next",
                    Some("https://hop.example/next"),
                    NetworkResourceType::Document,
                    exact,
                ),
                (
                    "https://scam.example/landing",
                    opener,
                    NetworkResourceType::Popup,
                    approximate,
                ),
            ]
        );
    }

    #[test]
    fn a_user_chosen_document_ends_the_popup_chain() {
        let preferences: SitePreferencesSlot = Rc::new(RefCell::new(
            basunanda_core::blocker::PreparedBlockerSites::new(1, std::iter::empty()),
        ));
        let navigation: NavigationSlot = Rc::default();
        let scope = ViewSiteScope::new(preferences, navigation.clone(), "about:blank");
        navigation.borrow_mut().lists = Some(Arc::new(Refuses(Mutex::default())));
        scope.set_popup_opener("https://news.example/story".to_owned());
        assert_eq!(scope.blocks_navigation("about:blank", false), None);
        // Address-bar navigation: the host clears the chain first, so a
        // document the person chose is judged as itself, not as a popup.
        scope.clear_popup_chain();
        assert_eq!(
            scope.blocks_navigation("https://fine.example/", false),
            None
        );
        // A link click after a real document committed also ends it, after
        // that navigation itself is judged against the opener.
        scope.set_popup_opener("https://news.example/story".to_owned());
        assert_eq!(
            scope.blocks_navigation("https://redirector.example/go", false),
            None
        );
        scope.committed("https://redirector.example/go");
        assert_eq!(
            scope.blocks_navigation_with_gesture("https://fine.example/", false, true),
            None
        );
        assert_eq!(scope.popup_chain_opener(), None);
        // But a gesture before any document committed cannot launder it.
        scope.set_popup_opener("https://news.example/story".to_owned());
        assert_eq!(
            scope.blocks_navigation_with_gesture("https://redirector.example/go", false, true),
            None
        );
        assert_eq!(
            scope.blocks_navigation("https://scam.example/landing", false),
            Some(NavigationBlockReason::FilterLists)
        );
    }

    #[test]
    fn a_view_opened_at_a_refused_address_starts_blank_and_says_why() {
        let preferences: SitePreferencesSlot = Rc::new(RefCell::new(
            basunanda_core::blocker::PreparedBlockerSites::new(1, std::iter::empty()),
        ));
        let navigation: NavigationSlot = Rc::default();
        let first = |url| first_navigation(preferences.clone(), navigation.clone(), url);
        assert_eq!(
            first("https://scam.example/"),
            ("https://scam.example/", None)
        );
        navigation.borrow_mut().badware = Some(Arc::new(Refuses(Mutex::default())));
        assert_eq!(
            first("https://scam.example/"),
            ("about:blank", Some(NavigationBlockReason::Badware))
        );
        assert_eq!(
            first("https://fine.example/"),
            ("https://fine.example/", None)
        );
        // Opened anyway: the host loads as asked.
        navigation
            .borrow_mut()
            .allowed
            .insert("scam.example".to_owned());
        assert_eq!(
            first("https://scam.example/"),
            ("https://scam.example/", None)
        );
    }

    #[test]
    fn unknown_site_preferences_do_not_pause_the_navigation_check() {
        let preferences: SitePreferencesSlot = Rc::new(RefCell::new(None));
        let navigation: NavigationSlot = Rc::default();
        let scope = ViewSiteScope::new(preferences, navigation.clone(), "https://news.example/");
        navigation.borrow_mut().badware = Some(Arc::new(Refuses(Mutex::default())));
        assert_eq!(
            scope.blocks_navigation("https://scam.example/", false),
            Some(NavigationBlockReason::Badware)
        );
    }

    #[test]
    fn the_badware_list_names_a_page_before_the_other_lists() {
        let preferences: SitePreferencesSlot = Rc::new(RefCell::new(
            basunanda_core::blocker::PreparedBlockerSites::new(1, std::iter::empty()),
        ));
        let navigation: NavigationSlot = Rc::default();
        let scope = ViewSiteScope::new(preferences, navigation.clone(), "https://news.example/");
        navigation.borrow_mut().lists = Some(Arc::new(Refuses(Mutex::default())));
        assert_eq!(
            scope.blocks_navigation("https://scam.example/", false),
            Some(NavigationBlockReason::FilterLists)
        );
        navigation.borrow_mut().badware = Some(Arc::new(Refuses(Mutex::default())));
        assert_eq!(
            scope.blocks_navigation("https://scam.example/", false),
            Some(NavigationBlockReason::Badware)
        );
    }
    #[test]
    fn reuse_does_not_encode_the_subscription_payload() {
        let plan = basunanda_core::blocker::DocumentStylePlan {
            css: Arc::from(".site-ad{display:none!important}"),
            generic_index: Arc::from("x".repeat(487_107)),
            generic_index_digest: ContentRuleDigest::from_bytes(
                Sha256::digest("x".repeat(487_107).as_bytes()).into(),
            ),
            exceptions: Arc::from("[]"),
        };
        let identity = DocumentIdentity {
            token: "a".repeat(32),
            url: "https://example.com/next".into(),
            subscription: None,
        };
        let fingerprint = "b".repeat(64);
        let full = document_style_script(
            &identity,
            1,
            &fingerprint,
            &plan,
            DocumentStyleSheets {
                personal: "",
                page_style: "",
                cursor: "",
            },
            false,
        );
        let reuse = document_style_script(
            &identity,
            2,
            &fingerprint,
            &plan,
            DocumentStyleSheets {
                personal: ".personal{display:none!important}",
                page_style: "body{color:#eee}\n",
                cursor: "html{cursor:url(x),auto !important}",
            },
            true,
        );
        assert!(reuse.contains("a.apply('page-style',p[0],p[1],p[2],p[9],p[10])"));
        assert!(reuse.contains("a.apply('cursor',p[0],p[1],p[2],p[11],p[12])"));
        assert!(reuse.contains("cursor:url(x)"));
        assert!(reuse.contains("body{color:#eee}"));
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        assert!(full.len() < 1024);
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        assert!(full.len() > 487_107);
        assert!(reuse.len() < 1024);
        assert!(!reuse.contains(".site-ad"));
        assert!(reuse.contains(".personal"));
        assert!(reuse.contains("reuseSubscription"));
    }
    #[test]
    fn page_styles_follow_the_site_and_never_a_bare_suffix() {
        let styles: std::collections::HashMap<String, Arc<str>> = [
            ("wikipedia.org".to_owned(), Arc::from("a{}")),
            ("example.co.uk".to_owned(), Arc::from("b{}")),
        ]
        .into();
        for (host, expected) in [
            ("wikipedia.org", Some("a{}")),
            ("en.wikipedia.org", Some("a{}")),
            ("evilwikipedia.org", None),
            ("wikipedia.org.evil.example", None),
            ("news.example.co.uk", Some("b{}")),
            ("other.co.uk", None),
            ("org", None),
        ] {
            assert_eq!(
                style_for_host(&styles, host).map(|css| &**css),
                expected,
                "{host}"
            );
        }
    }
    #[test]
    fn a_settled_delivery_releases_the_lock_before_redelivering() {
        let state = DocumentStyleState::default();
        {
            let mut inner = state.lock();
            inner.in_flight = 1;
            inner.active = Some(7);
            inner.dirty = true;
        }
        assert!(state.settle(7));
        let inner = state
            .0
            .try_lock()
            .expect("redelivery would deadlock on the style lock");
        assert!(inner.active.is_none() && !inner.dirty && inner.in_flight == 0);
    }
    #[test]
    fn an_ended_picking_session_restores_what_it_hid() {
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/test-content-style-picker.mjs");
        let output = std::process::Command::new("node")
            .arg("--test")
            .arg(script)
            .output()
            .expect("Node runs the content-style picker tests");
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn subscription_identity_is_bounded_and_nullable() {
        assert!(decode_identity(r#"{"token":"x","url":"y","subscription":null}"#).is_some());
        assert!(decode_identity(r#"{"token":"x","url":"y","subscription":"fake"}"#).is_none());
        assert!(
            decode_identity(r#"{"token":"x","url":"y","subscription":null,"extra":1}"#).is_none()
        );
    }
    #[test]
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn one_generic_pull_survives_visibility_changes_without_overlapping_requests() {
        let tracker = NavigationEpochTracker::new();
        let key = StyleKey {
            epoch: tracker.begin("https://example.com/").unwrap(),
            url: "https://example.com/".into(),
            subscription: None,
            personal: None,
            page_style: None,
            cursor: None,
            paused: false,
        };
        let state = DocumentStyleState::default();
        {
            let mut inner = state.lock();
            inner.applied_key = Some(key.clone());
            inner.generic_enabled = true;
            inner.generic_fingerprint = "a".repeat(64);
            inner.document_token = "b".repeat(32);
        }
        let visible = state.generic_visibility(true);
        let first = state.begin_generic().unwrap();
        assert_eq!(first.3, visible);
        state.generic_visibility(false);
        let shown_again = state.generic_visibility(true);
        assert_ne!(shown_again, first.3);
        assert!(
            state.begin_generic().is_none(),
            "the prior native completion still owns its slot"
        );
        state.end_generic();
        assert_eq!(state.begin_generic().unwrap().3, shown_again);
        let mut replaced = key.clone();
        replaced.url = "https://example.com/next".into();
        state.lock().applied_key = Some(replaced);
        assert!(
            !state.generic_current(&key, &"a".repeat(64)),
            "a changed document cannot accept old tokens"
        );
        state.end_generic();
    }
}
