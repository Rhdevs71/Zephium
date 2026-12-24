//! The trackpad's own account of a sideways swipe over the sidebar column.
//! A local scroll monitor reads the phases the DOM never sees and forwards
//! only what a swipe needs: when the fingers land, where they travel and when
//! they lift. Momentum belongs to the gesture that made it and is not sent, so
//! fingers landing mid-momentum begin a new gesture at once.
//!
//! The same monitor reads whole swipes, the back and forward a mouse's side
//! buttons send through software like Logi Options+. Over the column they
//! step to the neighbouring space instead of reaching the chrome, which has
//! no history of its own to walk; over a page they are left alone and go
//! back or forward there. Fingers and whole swipes count as over the column
//! only where the pointer reaches the chrome itself, so a hidden sidebar's
//! card that has slid away leaves its place to the page.
use std::cell::RefCell;
use std::ptr::NonNull;

use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventPhase, NSEventType};
use objc2_foundation::{MainThreadMarker, NSString};
use objc2_web_kit::WKWebView;

use crate::swipe::{SwipePhase, SwipeScroll};

/// Travel before the gesture's axis is judged, and how much more sideways
/// than vertical it must then be; the same judgment the frame makes.
const PROBE: f64 = 6.0;
const DOMINANCE: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Region {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Region {
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stance {
    Idle,
    Probing { sx: f64, sy: f64 },
    Forwarding,
    Declined,
}

/// What the fingers just did, as the monitor reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Touch {
    began: bool,
    ended: bool,
    dx: f64,
    dy: f64,
    inside: bool,
}

/// Advances the stance by one scroll event and says what to forward.
fn step(stance: Stance, touch: Touch) -> (Stance, Option<SwipePhase>) {
    let mut stance = stance;
    let mut forward = None;
    if touch.began {
        let landed = matches!(stance, Stance::Probing { sx, sy } if sx == 0.0 && sy == 0.0);
        if !landed {
            stance = if touch.inside {
                Stance::Probing { sx: 0.0, sy: 0.0 }
            } else {
                Stance::Declined
            };
            if touch.inside {
                forward = Some(SwipePhase::Began);
            }
        }
    }
    match stance {
        Stance::Probing { sx, sy } if touch.dx != 0.0 || touch.dy != 0.0 => {
            let (sx, sy) = (sx + touch.dx, sy + touch.dy);
            stance = if sx.abs() + sy.abs() < PROBE {
                Stance::Probing { sx, sy }
            } else if sx.abs() >= DOMINANCE * sy.abs() {
                Stance::Forwarding
            } else {
                Stance::Declined
            };
            if stance != Stance::Declined {
                forward = Some(if touch.began && forward.is_some() {
                    SwipePhase::Began
                } else {
                    SwipePhase::Changed
                });
            }
        }
        Stance::Forwarding if touch.dx != 0.0 || touch.dy != 0.0 => {
            forward = Some(SwipePhase::Changed)
        }
        _ => {}
    }
    if touch.ended {
        if matches!(stance, Stance::Probing { .. } | Stance::Forwarding) {
            forward = Some(SwipePhase::Lifted);
        }
        stance = Stance::Idle;
    }
    (stance, forward)
}

/// The step a whole swipe asks for: back (-1) or forward (1). AppKit gives
/// a back swipe a positive `deltaX`; one that is mostly vertical asks for
/// none.
fn nudge_step(dx: f64, dy: f64) -> Option<i8> {
    if !dx.is_finite() || !dy.is_finite() || dx == 0.0 || dx.abs() <= dy.abs() {
        return None;
    }
    Some(if dx > 0.0 { -1 } else { 1 })
}

/// Whether a swipe is the column's: the pointer within its region and the
/// view it reaches part of the chrome. The region can outlast a column that
/// slid away, as a hidden sidebar's card does, and the page then under the
/// pointer keeps its swipes and its back and forward.
fn claims(inside: bool, hits_chrome: bool) -> bool {
    inside && hits_chrome
}

/// Whether the pointer reaches the chrome itself rather than a page laid
/// over or beside it.
fn hits_chrome(chrome: &WKWebView, event: &NSEvent) -> bool {
    let Some(window) = chrome.window() else {
        return false;
    };
    let Some(content) = window.contentView() else {
        return false;
    };
    content
        .hitTest(event.locationInWindow())
        .is_some_and(|hit| hit.isDescendantOf(chrome))
}

struct Live {
    monitor: Retained<AnyObject>,
    chrome: Weak<WKWebView>,
    generation: u64,
    region: Region,
    stance: Stance,
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

/// Reads one event; true when a whole swipe over the column was taken for
/// the neighbouring space and must not also walk a history.
fn observe(event: &NSEvent) -> bool {
    let whole = event.r#type() == NSEventType::Swipe;
    if !whole && (!event.hasPreciseScrollingDeltas() || !event.momentumPhase().is_empty()) {
        return false;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let phase = event.phase();
    let script = LIVE.with(|live| {
        let mut live = live.try_borrow_mut().ok()?;
        let live = live.as_mut()?;
        let chrome = live.chrome.load()?;
        let window = chrome.window()?;
        // A whole swipe a mouse posts may name no window; then the key
        // window is the one it was meant for.
        let aimed = match event.window(mtm) {
            Some(named) => std::ptr::eq(&*named, &*window),
            None => whole && window.isKeyWindow(),
        };
        if !aimed {
            return None;
        }
        let at = chrome.convertPoint_fromView(event.locationInWindow(), None);
        let y = if chrome.isFlipped() {
            at.y
        } else {
            chrome.bounds().size.height - at.y
        };
        let inside = live.region.contains(at.x, y);
        if whole {
            let step = nudge_step(event.deltaX(), event.deltaY())?;
            if !claims(inside, hits_chrome(&chrome, event)) {
                return None;
            }
            return Some((
                chrome,
                format!(
                    "window.dispatchEvent(new CustomEvent('basunanda:swipe-nudge',{{detail:{{step:{step}}}}}))"
                ),
            ));
        }
        let fingers = if event.isDirectionInvertedFromDevice() {
            1.0
        } else {
            -1.0
        };
        let began = phase.intersects(NSEventPhase::Began | NSEventPhase::MayBegin);
        // Where the fingers land decides the gesture, so only a landing
        // pays for the hit test.
        let touch = Touch {
            began,
            ended: phase.intersects(NSEventPhase::Ended | NSEventPhase::Cancelled),
            dx: event.scrollingDeltaX() * fingers,
            dy: event.scrollingDeltaY(),
            inside: began && claims(inside, hits_chrome(&chrome, event)),
        };
        let (stance, forward) = step(live.stance, touch);
        live.stance = stance;
        let forward = forward?;
        let detail = SwipeScroll {
            phase: forward,
            dx: touch.dx,
            dy: touch.dy,
            time: event.timestamp() * 1000.0,
        };
        let detail = serde_json::to_string(&detail).ok()?;
        Some((
            chrome,
            format!("window.dispatchEvent(new CustomEvent('basunanda:swipe',{{detail:{detail}}}))"),
        ))
    });
    match script {
        Some((chrome, script)) => {
            // SAFETY: main-thread evaluation in the chrome view that owns the region.
            unsafe {
                chrome.evaluateJavaScript_completionHandler(&NSString::from_str(&script), None)
            };
            whole
        }
        None => false,
    }
}

/// Starts reading swipes over `region` of this chrome, or stops when it is
/// `None`. Returns whether the native stream is live.
pub(super) fn configure(
    chrome: &Retained<WKWebView>,
    generation: u64,
    region: Option<Region>,
) -> bool {
    let region = region.filter(|region| {
        [region.x, region.y, region.width, region.height]
            .iter()
            .all(|value| value.is_finite())
            && region.width > 0.0
            && region.height > 0.0
    });
    let Some(region) = region else {
        dispose(None);
        return false;
    };
    let updated = LIVE.with(|live| {
        let mut live = live.try_borrow_mut().ok()?;
        let live = live.as_mut().filter(|live| live.generation == generation)?;
        live.region = region;
        Some(())
    });
    if updated.is_some() {
        return true;
    }
    dispose(None);
    let handler = block2::RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: the local monitor lends its event throughout this callback.
        let taken = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            observe(unsafe { event.as_ref() })
        }))
        .unwrap_or(false);
        // A whole swipe taken for the neighbouring space goes no further;
        // every other event, fingers included, is only ever read.
        if taken {
            std::ptr::null_mut()
        } else {
            event.as_ptr()
        }
    });
    // SAFETY: an app-local main-thread monitor.
    let Some(monitor) = (unsafe {
        NSEvent::addLocalMonitorForEventsMatchingMask_handler(
            NSEventMask::ScrollWheel | NSEventMask::Swipe,
            &handler,
        )
    }) else {
        return false;
    };
    LIVE.with(|live| {
        *live.borrow_mut() = Some(Live {
            monitor,
            chrome: Weak::from_retained(chrome),
            generation,
            region,
            stance: Stance::Idle,
        });
    });
    true
}

/// Stops the monitor, for this chrome generation only when one is named.
pub(super) fn dispose(generation: Option<u64>) {
    let old = LIVE.with(|live| {
        let mut live = live.try_borrow_mut().ok()?;
        if generation.is_some_and(|generation| {
            live.as_ref()
                .is_some_and(|live| live.generation != generation)
        }) {
            return None;
        }
        live.take()
    });
    if let Some(old) = old {
        // SAFETY: this exact main-thread registration is removed once.
        unsafe { NSEvent::removeMonitor(&old.monitor) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Touch = Touch {
        began: true,
        ended: false,
        dx: 0.0,
        dy: 0.0,
        inside: true,
    };
    const UP: Touch = Touch {
        began: false,
        ended: true,
        dx: 0.0,
        dy: 0.0,
        inside: true,
    };
    fn drag(dx: f64, dy: f64) -> Touch {
        Touch {
            began: false,
            ended: false,
            dx,
            dy,
            inside: true,
        }
    }

    #[test]
    fn a_sideways_swipe_is_forwarded_from_landing_to_lifting() {
        let (stance, sent) = step(Stance::Idle, DOWN);
        assert_eq!(sent, Some(SwipePhase::Began));
        let (stance, sent) = step(stance, drag(4.0, 0.0));
        assert_eq!(sent, Some(SwipePhase::Changed));
        let (stance, sent) = step(stance, drag(4.0, 1.0));
        assert_eq!(
            (stance, sent),
            (Stance::Forwarding, Some(SwipePhase::Changed))
        );
        let (stance, sent) = step(stance, drag(9.0, 0.0));
        assert_eq!(sent, Some(SwipePhase::Changed));
        assert_eq!(step(stance, UP), (Stance::Idle, Some(SwipePhase::Lifted)));
    }

    #[test]
    fn a_vertical_scroll_is_judged_once_and_then_stays_quiet() {
        let (stance, _) = step(Stance::Idle, DOWN);
        let (stance, sent) = step(stance, drag(1.0, 8.0));
        assert_eq!((stance, sent), (Stance::Declined, None));
        assert_eq!(step(stance, drag(0.0, 12.0)), (Stance::Declined, None));
        assert_eq!(step(stance, UP), (Stance::Idle, None));
    }

    #[test]
    fn fingers_landing_mid_gesture_begin_a_new_one() {
        let (stance, _) = step(Stance::Idle, DOWN);
        let (stance, _) = step(stance, drag(20.0, 0.0));
        assert_eq!(stance, Stance::Forwarding);
        let (stance, sent) = step(stance, DOWN);
        assert_eq!(
            (stance, sent),
            (
                Stance::Probing { sx: 0.0, sy: 0.0 },
                Some(SwipePhase::Began)
            )
        );
    }

    #[test]
    fn a_touch_before_the_scroll_begins_is_not_a_second_landing() {
        let (stance, sent) = step(Stance::Idle, DOWN);
        assert_eq!(sent, Some(SwipePhase::Began));
        assert_eq!(step(stance, DOWN), (stance, None));
    }

    #[test]
    fn a_gesture_that_lands_outside_the_region_is_never_forwarded() {
        let outside = Touch {
            inside: false,
            ..DOWN
        };
        let (stance, sent) = step(Stance::Idle, outside);
        assert_eq!((stance, sent), (Stance::Declined, None));
        assert_eq!(step(stance, drag(30.0, 0.0)), (Stance::Declined, None));
    }

    #[test]
    fn a_whole_swipe_steps_back_or_forward_and_vertical_asks_for_none() {
        assert_eq!(nudge_step(1.0, 0.0), Some(-1));
        assert_eq!(nudge_step(-1.0, 0.0), Some(1));
        assert_eq!(nudge_step(0.0, 1.0), None);
        assert_eq!(nudge_step(1.0, 1.0), None);
        assert_eq!(nudge_step(f64::NAN, 0.0), None);
    }

    #[test]
    fn a_slid_away_column_does_not_claim_the_page_in_its_place() {
        assert!(claims(true, true));
        assert!(!claims(true, false));
        assert!(!claims(false, true));
    }

    #[test]
    fn a_swipe_cancelled_before_it_is_judged_still_lifts() {
        let (stance, _) = step(Stance::Idle, DOWN);
        assert_eq!(step(stance, UP), (Stance::Idle, Some(SwipePhase::Lifted)));
    }
}
