// Copyright 2020-2024 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use std::{collections::HashMap, sync::Mutex};

#[cfg(target_os = "macos")]
use objc2::runtime::ProtocolObject;
#[cfg(target_os = "macos")]
use objc2::AnyThread;
use objc2::{define_class, rc::Retained, runtime::Bool, DeclaredClass, Message};
#[cfg(target_os = "macos")]
use objc2_app_kit::{
  NSDraggingDestination, NSEvent, NSEventModifierFlags as Flags, NSEventType, NSMenu,
  NSTrackingArea, NSView, NSWindowStyleMask,
};
#[cfg(target_os = "macos")]
use objc2_foundation::{ns_string, NSPoint, NSString};
use objc2_foundation::{NSObjectProtocol, NSUUID};

#[cfg(not(target_os = "macos"))]
use crate::native_admission::InFlightAdmission;
#[cfg(target_os = "ios")]
use crate::wkwebview::ios::WKWebView::WKWebView;
#[cfg(target_os = "macos")]
use crate::{
  native_admission::InFlightAdmission,
  wkwebview::{drag_drop, responder_is_owned_by_webview, synthetic_mouse_events},
  DragDropEvent,
};
#[cfg(target_os = "ios")]
use objc2_ui_kit::UIEvent as NSEvent;
#[cfg(target_os = "macos")]
use objc2_web_kit::WKWebView;

pub struct WryWebViewIvars {
  pub(crate) webview_id: String,
  pub(crate) is_child: bool,
  #[cfg(target_os = "macos")]
  pub(crate) drag_drop_handler: Option<Box<dyn Fn(DragDropEvent) -> bool>>,
  #[cfg(target_os = "macos")]
  pub(crate) accept_first_mouse: objc2::runtime::Bool,
  #[cfg(target_os = "macos")]
  pub(crate) context_menu_handler:
    Option<Box<dyn Fn(&NSEvent, Option<Retained<NSMenu>>) -> Option<Retained<NSMenu>>>>,
  #[cfg(target_os = "macos")]
  pub(crate) lookup_gesture: bool,
  #[cfg(target_os = "ios")]
  pub(crate) input_accessory_view_builder: Option<Box<crate::InputAccessoryViewBuilder>>,
  /// `Some` while the view's tracking areas are parked: the ones WebKit
  /// installed (and any it adds meanwhile), held out of the view. AppKit's
  /// own areas (tool tips, gesture recognizers) stay installed: AppKit drops
  /// them without `removeTrackingArea:` and frees what they point to, so a
  /// parked copy would come back dangling.
  #[cfg(target_os = "macos")]
  pub(crate) parked_tracking: std::cell::RefCell<Option<Vec<Retained<NSTrackingArea>>>>,
  /// The view is also skipped by hit-testing.
  #[cfg(target_os = "macos")]
  pub(crate) skips_hit_test: std::cell::Cell<bool>,
  pub(crate) custom_protocol_task_ids: Mutex<HashMap<usize, Retained<NSUUID>>>,
  /// One in-flight scope per registered scheme, by protocol index: a slow IPC
  /// call never holds back the app's own assets, nor they it.
  pub(crate) custom_protocol_admission: Vec<InFlightAdmission>,
}

define_class!(
  #[unsafe(super(WKWebView))]
  #[ivars = WryWebViewIvars]
  pub struct WryWebView;

  /// Overridden NSView methods.
  impl WryWebView {
    #[cfg(target_os = "macos")]
    #[unsafe(method(acceptsFirstResponder))]
    fn accepts_first_responder(&self) -> Bool {
      if self.isHidden() {
        Bool::NO
      } else {
        unsafe { objc2::msg_send![super(self), acceptsFirstResponder] }
      }
    }

    #[cfg(target_os = "macos")]
    #[unsafe(method(becomeFirstResponder))]
    fn become_first_responder(&self) -> Bool {
      if self.isHidden() {
        Bool::NO
      } else {
        unsafe { objc2::msg_send![super(self), becomeFirstResponder] }
      }
    }

    #[unsafe(method(performKeyEquivalent:))]
    fn perform_key_equivalent(&self, event: &NSEvent) -> Bool {
      // Preserve the child-view menu workaround for https://github.com/tauri-apps/tauri/issues/9426.
      // Focused page editors need these Edit shortcuts as keydown events first (#663).
      if self.ivars().is_child {
        #[cfg(target_os = "macos")]
        let forward_to_page = self.should_forward_edit_key_equivalent(event);
        #[cfg(not(target_os = "macos"))]
        let forward_to_page = false;

        if !forward_to_page {
          return Bool::NO;
        }
      }
      unsafe { objc2::msg_send![super(self), performKeyEquivalent: event] }
    }

    #[cfg(target_os = "macos")]
    #[unsafe(method_id(hitTest:))]
    fn hit_test(&self, point: NSPoint) -> Option<Retained<NSView>> {
      if self.ivars().skips_hit_test.get() {
        None
      } else {
        unsafe { objc2::msg_send![super(self), hitTest: point] }
      }
    }

    #[cfg(target_os = "macos")]
    #[unsafe(method(addTrackingArea:))]
    fn add_tracking_area(&self, area: &NSTrackingArea) {
      if let Some(parked) = self.ivars().parked_tracking.borrow_mut().as_mut() {
        if is_webkit_area(area) {
          parked.push(area.retain());
          return;
        }
      }
      unsafe { objc2::msg_send![super(self), addTrackingArea: area] }
    }

    #[cfg(target_os = "macos")]
    #[unsafe(method(removeTrackingArea:))]
    fn remove_tracking_area(&self, area: &NSTrackingArea) {
      if let Some(parked) = self.ivars().parked_tracking.borrow_mut().as_mut() {
        if let Some(index) = parked.iter().position(|held| std::ptr::eq(&**held, area)) {
          parked.remove(index);
          return;
        }
      }
      unsafe { objc2::msg_send![super(self), removeTrackingArea: area] }
    }

    /// WebKit reads the pointer location in screen coordinates right before
    /// it sets a cursor; noting that read lets the cursor guard tell which
    /// view is asking.
    #[cfg(target_os = "macos")]
    #[unsafe(method(convertPoint:fromView:))]
    fn convert_point_from_view(&self, point: NSPoint, view: Option<&NSView>) -> NSPoint {
      if view.is_none() {
        crate::wkwebview::cursor_guard::note_conversion(self, point);
      }
      unsafe { objc2::msg_send![super(self), convertPoint: point, fromView: view] }
    }

    #[cfg(target_os = "macos")]
    #[unsafe(method(acceptsFirstMouse:))]
    fn accept_first_mouse(&self, _event: &NSEvent) -> Bool {
      self.ivars().accept_first_mouse
    }

    #[cfg(target_os = "macos")]
    #[unsafe(method_id(menuForEvent:))]
    fn menu_for_event(&self, event: &NSEvent) -> Option<Retained<NSMenu>> {
      (|| -> Option<Retained<NSMenu>> {
        let default_menu = unsafe { objc2::msg_send![super(self), menuForEvent: event] };
        let Some(handler) = &self.ivars().context_menu_handler else {
          return default_menu;
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
          handler(event, default_menu)
        }))
        .unwrap_or(None)
      })()
    }

    /// Force Click stage 2 is Look Up when the embedder asked for the
    /// dictionary-only gesture; every other stage keeps WebKit's handling.
    #[cfg(target_os = "macos")]
    #[unsafe(method(pressureChangeWithEvent:))]
    fn pressure_change_with_event(&self, event: &NSEvent) {
      // SAFETY: a main-thread event read on the live event AppKit passed in.
      let stage: isize = unsafe { objc2::msg_send![event, stage] };
      if self.ivars().lookup_gesture && stage == 2 {
        self.lookup_at(event);
      } else {
        unsafe { objc2::msg_send![super(self), pressureChangeWithEvent: event] }
      }
    }

    /// Three-finger tap Look Up, same dictionary-only path as Force Click.
    #[cfg(target_os = "macos")]
    #[unsafe(method(quickLookWithEvent:))]
    fn quick_look_with_event(&self, event: &NSEvent) {
      if self.ivars().lookup_gesture {
        self.lookup_at(event);
      } else {
        unsafe { objc2::msg_send![super(self), quickLookWithEvent: event] }
      }
    }

    /// A bare Escape that web content did not handle must not collapse a
    /// window the person made fullscreen themselves; AppKit's default
    /// `cancelOperation:` exits native fullscreen. Element fullscreen is
    /// WebKit's own window and keeps its Escape exit, and Cmd-. is untouched.
    #[cfg(target_os = "macos")]
    #[unsafe(method(cancelOperation:))]
    fn cancel_operation(&self, sender: Option<&objc2::runtime::AnyObject>) {
      if !self.escape_is_swallowed() {
        unsafe { objc2::msg_send![super(self), cancelOperation: sender] }
      }
    }

    #[cfg(target_os = "ios")]
    #[unsafe(method_id(inputAccessoryView))]
    fn input_accessory_view(&self) -> Option<Retained<objc2_ui_kit::UIView>> {
      if let Some(builder) = &self.ivars().input_accessory_view_builder {
        builder(self)
      } else {
        unsafe { objc2::msg_send![super(self), inputAccessoryView] }
      }
    }
  }
  unsafe impl NSObjectProtocol for WryWebView {}

  // Drag & Drop
  #[cfg(target_os = "macos")]
  unsafe impl NSDraggingDestination for WryWebView {
    #[unsafe(method(draggingEntered:))]
    fn dragging_entered(
      &self,
      drag_info: &ProtocolObject<dyn objc2_app_kit::NSDraggingInfo>,
    ) -> objc2_app_kit::NSDragOperation {
      drag_drop::dragging_entered(self, drag_info)
    }

    #[unsafe(method(draggingUpdated:))]
    fn dragging_updated(
      &self,
      drag_info: &ProtocolObject<dyn objc2_app_kit::NSDraggingInfo>,
    ) -> objc2_app_kit::NSDragOperation {
      drag_drop::dragging_updated(self, drag_info)
    }

    #[unsafe(method(performDragOperation:))]
    fn perform_drag_operation(
      &self,
      drag_info: &ProtocolObject<dyn objc2_app_kit::NSDraggingInfo>,
    ) -> Bool {
      drag_drop::perform_drag_operation(self, drag_info)
    }

    #[unsafe(method(draggingExited:))]
    fn dragging_exited(&self, drag_info: &ProtocolObject<dyn objc2_app_kit::NSDraggingInfo>) {
      drag_drop::dragging_exited(self, drag_info)
    }
  }

  // Synthetic mouse events
  #[cfg(target_os = "macos")]
  impl WryWebView {
    #[unsafe(method(otherMouseDown:))]
    fn other_mouse_down(&self, event: &NSEvent) {
      synthetic_mouse_events::other_mouse_down(self, event)
    }

    #[unsafe(method(otherMouseUp:))]
    fn other_mouse_up(&self, event: &NSEvent) {
      synthetic_mouse_events::other_mouse_up(self, event)
    }
  }
);

#[cfg(target_os = "macos")]
impl WryWebView {
  fn should_forward_edit_key_equivalent(&self, event: &NSEvent) -> bool {
    let is_key_down = event.r#type() == NSEventType::KeyDown;
    let modifiers = event.modifierFlags();
    // Keep the Command keyboard layout while translating without Shift or Caps Lock.
    let key = (is_key_down && modifiers.contains(Flags::Command))
      .then(|| event.charactersByApplyingModifiers(Flags::Command))
      .flatten();
    let child_focused = key.is_some()
      && self.window().is_some_and(|window| {
        responder_is_owned_by_webview(window.firstResponder().as_ref(), self)
      });
    is_focused_edit_key_equivalent(modifiers, key.as_deref(), is_key_down, child_focused)
  }

  /// While inert the view takes no mouse input at all: it is skipped by
  /// hit-testing and holds none of WebKit's tracking areas, which AppKit
  /// delivers to even when another view covers this one (they set the cursor
  /// under the cover). Turning it off gives WebKit's areas back.
  pub fn set_pointer_inert(&self, inert: bool) {
    self.ivars().skips_hit_test.set(inert);
    self.set_tracking_parked(inert);
  }

  pub fn is_pointer_inert(&self) -> bool {
    self.ivars().skips_hit_test.get()
  }

  /// Holds the tracking areas out of the view while it keeps taking clicks
  /// and drags: a view under another one stops competing for the cursor.
  pub fn set_tracking_parked(&self, parked: bool) {
    if parked == self.ivars().parked_tracking.borrow().is_some() {
      return;
    }
    if parked {
      let areas: Vec<_> = self
        .trackingAreas()
        .iter()
        .filter(|area| is_webkit_area(area))
        .collect();
      *self.ivars().parked_tracking.borrow_mut() = Some(areas.clone());
      for area in &areas {
        unsafe { objc2::msg_send![super(self), removeTrackingArea: &**area] }
      }
    } else {
      let areas = self.ivars().parked_tracking.borrow_mut().take();
      for area in areas.into_iter().flatten() {
        unsafe { objc2::msg_send![super(self), addTrackingArea: &*area] }
      }
    }
  }

  pub fn is_tracking_parked(&self) -> bool {
    self.ivars().parked_tracking.borrow().is_some()
  }

  fn escape_is_swallowed(&self) -> bool {
    let Some(mtm) = objc2_foundation::MainThreadMarker::new() else {
      return false;
    };
    // SAFETY: main-thread reads of the current event and this live view.
    let key_code = unsafe {
      let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
      app.currentEvent().map(|event| event.keyCode())
    };
    let window_fullscreen = self
      .window()
      .is_some_and(|window| window.styleMask().contains(NSWindowStyleMask::FullScreen));
    // SAFETY: a respondsToSelector: probe, then the WKFullscreenState read.
    let element_fullscreen = unsafe {
      let answers: bool = objc2::msg_send![self, respondsToSelector: objc2::sel!(fullscreenState)];
      // WKFullscreenState is an NSInteger; naming it pins the msg_send return.
      answers && {
        let state: isize = objc2::msg_send![self, fullscreenState];
        state != 0
      }
    };
    escape_swallowed(key_code, window_fullscreen, element_fullscreen)
  }

  /// Asks the page for the plain-text word under the gesture and shows the
  /// system definition for it. Links, fields, and editable text answer
  /// nothing, so no preview loads and no field content is read out. The
  /// page can only choose which bounded word is defined; the gesture that
  /// starts this is native, never page script.
  fn lookup_at(&self, event: &NSEvent) {
    let point = self.convertPoint_fromView(event.locationInWindow(), None);
    // SAFETY: a main-thread magnification read on this live view.
    let magnification: f64 = unsafe { objc2::msg_send![self, magnification] };
    let scale = if magnification.is_finite() && magnification > 0.0 {
      magnification
    } else {
      1.0
    };
    let script = lookup_script(point.x / scale, point.y / scale);
    let view = self.retain();
    let done = block2::RcBlock::new(
      move |result: *mut objc2::runtime::AnyObject, _error: *mut objc2_foundation::NSError| {
        if result.is_null() {
          return;
        }
        // SAFETY: WebKit lends the result object for this callback; only an
        // NSString is read, and only after its class is checked.
        let word = unsafe {
          (&*result)
            .downcast_ref::<NSString>()
            .map(|string| string.to_string())
        };
        let Some(word) = word.filter(|word| lookup_word_admits(word.as_str())) else {
          return;
        };
        // SAFETY: main-thread AppKit calls on the retained live view; the
        // attributed string is owned here and released after the call.
        unsafe {
          let text: Retained<objc2_foundation::NSAttributedString> = objc2::msg_send![
            objc2_foundation::NSAttributedString::alloc(),
            initWithString: &*NSString::from_str(&word)
          ];
          let _: () =
            objc2::msg_send![&*view, showDefinitionForAttributedString: &*text, atPoint: point];
        }
      },
    );
    // SAFETY: main-thread WebKit evaluation of a fixed script; WebKit copies
    // the completion block.
    unsafe {
      let _: () = objc2::msg_send![
        self,
        evaluateJavaScript: &*NSString::from_str(&script),
        completionHandler: &*done
      ];
    }
  }
}

#[cfg(target_os = "macos")]
fn is_focused_edit_key_equivalent(
  modifiers: Flags,
  key: Option<&NSString>,
  is_key_down: bool,
  child_focused: bool,
) -> bool {
  let modifiers = modifiers & (Flags::DeviceIndependentFlagsMask - Flags::CapsLock);
  is_key_down
    && child_focused
    && (modifiers == Flags::Command || modifiers == (Flags::Command | Flags::Shift))
    && key.is_some_and(|key| {
      key.isEqualToString(ns_string!("z"))
        || (modifiers == Flags::Command && key.isEqualToString(ns_string!("a")))
    })
}

/// Bare Escape (key code 53) is swallowed only while the window itself is
/// fullscreen and no element fullscreen is presenting.
#[cfg(target_os = "macos")]
fn escape_swallowed(
  key_code: Option<u16>,
  window_fullscreen: bool,
  element_fullscreen: bool,
) -> bool {
  key_code == Some(53) && window_fullscreen && !element_fullscreen
}

/// One bounded word: no whitespace, no controls, at most 64 characters.
#[cfg(target_os = "macos")]
fn lookup_word_admits(word: &str) -> bool {
  !word.is_empty()
    && word.chars().count() <= 64
    && word.chars().all(|c| !c.is_whitespace() && !c.is_control())
}

#[cfg(target_os = "macos")]
fn lookup_script(x: f64, y: f64) -> String {
  format!(
    "(() => {{ const x = {x}, y = {y}; \
     const sel = getSelection(); \
     if (sel && !sel.isCollapsed) {{ \
       const t = sel.toString().trim(); \
       if (t && t.length <= 64 && !/\\s/.test(t)) {{ \
         for (const r of sel.getRangeAt(0).getClientRects()) {{ \
           if (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom) return t; \
         }} \
       }} \
     }} \
     if (!document.caretRangeFromPoint) return null; \
     const range = document.caretRangeFromPoint(x, y); \
     if (!range) return null; \
     const node = range.startContainer; \
     if (node.nodeType !== 3) return null; \
     const el = node.parentElement; \
     if (!el || el.closest('a[href],input,textarea,select,[contenteditable]')) return null; \
     const text = node.textContent || ''; \
     const word = /[\\p{{L}}\\p{{M}}\\p{{N}}'\\u2019-]/u; \
     let a = Math.min(range.startOffset, text.length), b = a; \
     while (a > 0 && word.test(text[a - 1])) a--; \
     while (b < text.length && word.test(text[b])) b++; \
     const w = text.slice(a, b).replace(/^['\\u2019-]+|['\\u2019-]+$/g, ''); \
     return w && w.length <= 64 ? w : null; }})()"
  )
}

/// An area WebKit installed for its own mouse tracking: its owner is a
/// WebKit object, and WebKit adds and removes it through the public calls
/// this class intercepts.
#[cfg(target_os = "macos")]
fn is_webkit_area(area: &NSTrackingArea) -> bool {
  use objc2::{runtime::AnyObject, ClassType};
  use objc2_foundation::NSBundle;
  use std::sync::OnceLock;

  // SAFETY: a bundle lookup for a class loaded in this process.
  let bundle = |class| Retained::as_ptr(&unsafe { NSBundle::bundleForClass(class) }) as usize;
  static WEBKIT: OnceLock<usize> = OnceLock::new();
  let webkit = *WEBKIT.get_or_init(|| bundle(WKWebView::class()));
  // SAFETY: an installed area's owner outlives it, as AppKit requires.
  let owner: Option<Retained<AnyObject>> = unsafe { objc2::msg_send![area, owner] };
  owner.is_some_and(|owner| bundle(owner.class()) == webkit)
}

// Custom Protocol Task Checker
impl WryWebView {
  pub(crate) fn add_custom_task_key(&self, task_id: usize) -> Option<Retained<NSUUID>> {
    let task_uuid = NSUUID::new();
    self
      .ivars()
      .custom_protocol_task_ids
      .lock()
      .ok()?
      .insert(task_id, task_uuid.clone());
    Some(task_uuid)
  }
  pub(crate) fn remove_custom_task_key(&self, task_id: usize) {
    if let Ok(mut task_ids) = self.ivars().custom_protocol_task_ids.lock() {
      task_ids.remove(&task_id);
    }
  }
  pub(crate) fn get_custom_task_uuid(&self, task_id: usize) -> Option<Retained<NSUUID>> {
    self
      .ivars()
      .custom_protocol_task_ids
      .lock()
      .ok()?
      .get(&task_id)
      .cloned()
  }
}

#[cfg(test)]
mod tests {
  #[cfg(target_os = "macos")]
  #[test]
  fn edit_key_equivalents_require_key_down_and_child_focus() {
    use super::{is_focused_edit_key_equivalent, ns_string, Flags};

    let cmd = Flags::Command;
    let shift = Flags::Shift;
    let z = Some(ns_string!("z"));
    let a = Some(ns_string!("a"));
    for (modifiers, key, key_down, focused, expected) in [
      (cmd, z, true, true, true),
      (cmd | shift, z, true, true, true),
      (cmd, a, true, true, true),
      (cmd | Flags::CapsLock, a, true, true, true),
      (cmd | shift, a, true, true, false),
      (cmd | Flags::Option, z, true, true, false),
      (cmd | Flags::Control, a, true, true, false),
      (Flags::empty(), z, true, true, false),
      (cmd, z, false, true, false),
      (cmd, z, true, false, false),
      (cmd, None, true, true, false),
    ] {
      assert_eq!(
        is_focused_edit_key_equivalent(modifiers, key, key_down, focused),
        expected,
        "{modifiers:?}, key={key:?}, key_down={key_down}, focused={focused}"
      );
    }
  }

  #[cfg(target_os = "macos")]
  #[test]
  fn hidden_webview_refuses_both_responder_admission_routes() {
    let source = include_str!("wry_web_view.rs");
    for method in ["fn accepts_first_responder", "fn become_first_responder"] {
      let body = source
        .split(method)
        .nth(1)
        .and_then(|source| source.split("    #[").next())
        .expect("bounded responder override");
      assert!(body.contains("if self.isHidden()"));
      assert!(body.contains("Bool::NO"));
      assert!(body.contains("super(self)"));
    }
  }

  #[cfg(target_os = "macos")]
  #[test]
  fn parking_holds_only_webkit_areas() {
    let source = include_str!("wry_web_view.rs");
    let section = |from: &str, to: &str| {
      source
        .split(from)
        .nth(1)
        .and_then(|rest| rest.split(to).next())
        .expect("bounded section")
        .to_owned()
    };
    let add = section("fn add_tracking_area", "fn remove_tracking_area");
    assert!(add.contains("if is_webkit_area(area)"));
    let remove = section("fn remove_tracking_area", "fn convert_point_from_view");
    assert!(remove.contains("position("));
    assert!(remove.contains("super(self), removeTrackingArea: area"));
    let park = section("pub fn set_tracking_parked", "pub fn is_tracking_parked");
    assert!(park.contains(".filter(|area| is_webkit_area(area))"));
  }

  #[cfg(target_os = "macos")]
  #[test]
  fn bare_escape_is_swallowed_only_for_window_fullscreen() {
    use super::escape_swallowed;
    assert!(escape_swallowed(Some(53), true, false));
    assert!(
      !escape_swallowed(Some(53), true, true),
      "element fullscreen keeps Escape"
    );
    assert!(!escape_swallowed(Some(53), false, false));
    assert!(
      !escape_swallowed(Some(47), true, false),
      "Cmd-. is not Escape"
    );
    assert!(!escape_swallowed(None, true, false));
  }

  #[cfg(target_os = "macos")]
  #[test]
  fn lookup_admits_one_bounded_word_only() {
    use super::{lookup_script, lookup_word_admits};
    assert!(lookup_word_admits("specifications"));
    assert!(lookup_word_admits("l\u{2019}ami"));
    assert!(!lookup_word_admits(""));
    assert!(!lookup_word_admits("two words"));
    assert!(!lookup_word_admits(&"a".repeat(65)));
    let script = lookup_script(10.5, 20.25);
    assert!(script.contains("caretRangeFromPoint"));
    assert!(script.contains("a[href],input,textarea,select,[contenteditable]"));
  }

  #[test]
  fn native_context_menu_preserves_default_before_bounded_embedder_merge() {
    let source = include_str!("wry_web_view.rs");
    let body = source
      .split("fn menu_for_event")
      .nth(1)
      .and_then(|source| source.split("fn accept_first_mouse").next())
      .expect("menuForEvent override");
    let native = body.find("menuForEvent: event").expect("super menu");
    let handler = body
      .find("handler(event, default_menu)")
      .expect("embedder merge");
    assert!(native < handler);
    assert!(body.contains("catch_unwind"));
    assert!(body.contains("unwrap_or(None)"));
  }
}
