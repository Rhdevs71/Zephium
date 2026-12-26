//! UI-thread-owned pause signal shared by overlapping registration cohorts.

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use std::rc::Weak;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

type ApplyPause = Rc<dyn Fn(bool)>;
type ApplyMode = Rc<dyn Fn(bool, bool)>;

#[derive(Clone, Default)]
pub(crate) struct ContentPause(Rc<Inner>);

#[derive(Default)]
struct Inner {
    paused: Arc<AtomicBool>,
    aggressive: Arc<AtomicBool>,
    statistics: std::cell::OnceCell<basunanda_core::blocker::BlockedLoadCounter>,
    callbacks: RefCell<Vec<ApplyPause>>,
    mode_callbacks: RefCell<Vec<ApplyMode>>,
}

pub(crate) struct PauseRegistration {
    owner: Weak<Inner>,
    callback: Option<ApplyPause>,
    mode_callback: Option<ApplyMode>,
    alive: Rc<Cell<bool>>,
}

impl ContentPause {
    pub(crate) fn set_statistics(&self, counter: basunanda_core::blocker::BlockedLoadCounter) {
        let _ = self.0.statistics.set(counter);
    }
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    pub(crate) fn statistics(&self) -> Option<&basunanda_core::blocker::BlockedLoadCounter> {
        self.0.statistics.get()
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn signal(&self) -> Arc<AtomicBool> {
        self.0.paused.clone()
    }
    pub(crate) fn paused(&self) -> bool {
        self.0.paused.load(Ordering::Relaxed)
    }

    pub(crate) fn aggressive(&self) -> bool {
        self.0.aggressive.load(Ordering::Relaxed)
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn aggressive_signal(&self) -> Arc<AtomicBool> {
        self.0.aggressive.clone()
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn set(&self, paused: bool) {
        self.set_mode(paused, self.aggressive());
    }

    /// Publishes the view's effective mode: paused is Off, aggressive is
    /// Aggressive, neither is Standard.
    pub(crate) fn set_mode(&self, paused: bool, aggressive: bool) {
        let paused_changed = self.0.paused.swap(paused, Ordering::Relaxed) != paused;
        let aggressive_changed =
            self.0.aggressive.swap(aggressive, Ordering::Relaxed) != aggressive;
        if !paused_changed && !aggressive_changed {
            return;
        }
        // No RefCell borrow is held through a native mutation/re-entry.
        if paused_changed {
            let callbacks = self.0.callbacks.borrow().clone();
            for callback in callbacks {
                callback(self.paused());
            }
        }
        let callbacks = self.0.mode_callbacks.borrow().clone();
        for callback in callbacks {
            callback(self.paused(), self.aggressive());
        }
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn register(&self, callback: impl Fn(bool) + 'static) -> Option<PauseRegistration> {
        let alive = Rc::new(Cell::new(true));
        let active = alive.clone();
        let callback: ApplyPause = Rc::new(move |paused| {
            if active.get() {
                callback(paused);
            }
        });
        {
            let mut callbacks = self.0.callbacks.borrow_mut();
            if callbacks.len() >= 4 {
                return None;
            }
            callbacks.push(callback.clone());
        }
        callback(self.paused());
        Some(PauseRegistration {
            owner: Rc::downgrade(&self.0),
            callback: Some(callback),
            mode_callback: None,
            alive,
        })
    }

    #[cfg(not(target_os = "windows"))]
    pub(crate) fn register_mode(
        &self,
        callback: impl Fn(bool, bool) + 'static,
    ) -> Option<PauseRegistration> {
        let alive = Rc::new(Cell::new(true));
        let active = alive.clone();
        let callback: ApplyMode = Rc::new(move |paused, aggressive| {
            if active.get() {
                callback(paused, aggressive);
            }
        });
        {
            let mut callbacks = self.0.mode_callbacks.borrow_mut();
            if callbacks.len() >= 4 {
                return None;
            }
            callbacks.push(callback.clone());
        }
        callback(self.paused(), self.aggressive());
        Some(PauseRegistration {
            owner: Rc::downgrade(&self.0),
            callback: None,
            mode_callback: Some(callback),
            alive,
        })
    }
}

impl Drop for PauseRegistration {
    fn drop(&mut self) {
        self.alive.set(false);
        if let Some(owner) = self.owner.upgrade() {
            if let Some(callback) = &self.callback {
                owner
                    .callbacks
                    .borrow_mut()
                    .retain(|entry| !Rc::ptr_eq(entry, callback));
            }
            if let Some(callback) = &self.mode_callback {
                owner
                    .mode_callbacks
                    .borrow_mut()
                    .retain(|entry| !Rc::ptr_eq(entry, callback));
            }
        }
    }
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn record_installed_block(
    counter: Option<&basunanda_core::blocker::BlockedLoadCounter>,
    installed: bool,
) {
    if installed {
        if let Some(counter) = counter {
            counter.0.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_block_delivery_counts_only_success_in_the_owning_profile() {
        let first: basunanda_core::blocker::BlockedLoadCounter = Arc::default();
        let second: basunanda_core::blocker::BlockedLoadCounter = Arc::default();
        record_installed_block(Some(&first), false);
        record_installed_block(None, true);
        assert_eq!(first.0.load(Ordering::Relaxed), 0);
        record_installed_block(Some(&first), true);
        assert_eq!(first.0.load(Ordering::Relaxed), 1);
        assert_eq!(second.0.load(Ordering::Relaxed), 0);
    }
    #[test]
    fn overlapping_cohorts_share_pause_and_retired_callbacks_disappear() {
        let pause = ContentPause::default();
        let signal = pause.signal();
        let changes = Rc::new(RefCell::new(Vec::new()));
        let first_changes = changes.clone();
        let first = pause
            .register(move |paused| first_changes.borrow_mut().push((1, paused)))
            .unwrap();
        let second_changes = changes.clone();
        let second = pause
            .register(move |paused| second_changes.borrow_mut().push((2, paused)))
            .unwrap();
        let cosmetic_old = pause.register(|_| {}).unwrap();
        let cosmetic_new = pause.register(|_| {}).unwrap();
        assert!(pause.register(|_| {}).is_none());
        drop(cosmetic_old);
        drop(cosmetic_new);
        pause.set(true);
        assert!(signal.load(Ordering::Relaxed));
        drop(first);
        pause.set(false);
        assert!(!signal.load(Ordering::Relaxed));
        assert_eq!(
            *changes.borrow(),
            vec![(1, false), (2, false), (1, true), (2, true), (2, false)]
        );
        drop(second);
        assert!(pause.0.callbacks.borrow().is_empty());
    }
}
