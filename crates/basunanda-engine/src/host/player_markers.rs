//! The player-marker exhaustion signal from a YouTube watch page.
//!
//! Content views expose no privileged IPC, and the marker scriptlet runs
//! in the page's main world, so it cannot call the host. It sets the flag
//! `__basunanda_player_markers_exhausted_v1__` instead, and a view whose
//! committed origin is exactly `https://www.youtube.com` is asked for
//! that flag every two seconds — the same host-query shape the Windows
//! store button uses, on both platforms. Reading the flag clears it, the
//! answer must be the exact token below, and a view may report at most
//! once a minute however often the page sets the flag. No page data
//! travels with the signal.

use std::time::{Duration, Instant};

use basunanda_core::ids::ItemId;
use basunanda_core::ports::engine::EngineEvent;

use super::EngineHost;

const POLL_INTERVAL: Duration = Duration::from_secs(2);
const SIGNAL_INTERVAL: Duration = Duration::from_secs(60);
const TOKEN: &str = "basunanda:player-markers-exhausted";
const QUERY: &str =
    "(()=>{const exhausted=globalThis.__basunanda_player_markers_exhausted_v1__===true;\
if(exhausted)globalThis.__basunanda_player_markers_exhausted_v1__=false;\
return exhausted?'basunanda:player-markers-exhausted':''})()";

#[derive(Default)]
pub(super) struct PlayerMarkersSlot {
    poll: Option<crate::platform::imp::ContentPolicyTimeout>,
    last_signal: Option<Instant>,
}

/// Only the exact committed origin the marker rule runs on may report,
/// and only once a minute per view.
fn signal_admitted(committed_url: &str, last_signal: Option<Instant>, now: Instant) -> bool {
    committed_url.starts_with("https://www.youtube.com/")
        && last_signal.is_none_or(|last| now.duration_since(last) >= SIGNAL_INTERVAL)
}

fn schedule_poll(id: ItemId) -> Option<crate::platform::imp::ContentPolicyTimeout> {
    #[cfg(target_os = "windows")]
    {
        crate::platform::imp::schedule_browser_timeout(POLL_INTERVAL, move || {
            let _ = super::try_with(move |host| host.poll_player_markers(id));
        })
    }
    #[cfg(target_os = "macos")]
    {
        crate::platform::imp::schedule_content_policy_timeout(POLL_INTERVAL, move || {
            let _ = super::try_with(move |host| host.poll_player_markers(id));
        })
    }
}

impl EngineHost {
    /// A document committed: start asking it for the exhaustion flag if
    /// it is a YouTube page, and stop asking a view that left YouTube.
    pub(super) fn player_markers_document_committed(&mut self, id: ItemId) {
        let Some(view) = self.views.get_mut(&id) else {
            return;
        };
        let youtube = view
            .navigation
            .committed_snapshot()
            .is_some_and(|(_, url)| url.starts_with("https://www.youtube.com/"));
        if youtube {
            if view.player_markers.poll.is_none() {
                view.player_markers.poll = schedule_poll(id);
            }
        } else {
            view.player_markers.poll = None;
        }
    }

    fn poll_player_markers(&mut self, id: ItemId) {
        let Some(view) = self.views.get_mut(&id) else {
            return;
        };
        view.player_markers.poll = None;
        let Some((epoch, url)) = view.navigation.committed_snapshot() else {
            return;
        };
        if !url.starts_with("https://www.youtube.com/") {
            return;
        }
        let (permit, navigation) = (view.event_permit.clone(), view.navigation.clone());
        let polled = view
            .view
            .evaluate_script_with_callback(QUERY, move |result| {
                let (permit, navigation) = (permit.clone(), navigation.clone());
                let _ = super::try_with(move |host| {
                    let current = host.views.get(&id).is_some_and(|view| {
                        super::permits::navigation_callback_matches(
                            &view.event_permit,
                            &view.navigation,
                            &permit,
                            &navigation,
                            epoch,
                        )
                    });
                    if current {
                        host.player_markers_polled(id, &result);
                    }
                });
            });
        if polled.is_err() {
            self.schedule_player_markers_poll(id);
        }
    }

    fn schedule_player_markers_poll(&mut self, id: ItemId) {
        if let Some(view) = self.views.get_mut(&id) {
            if view.player_markers.poll.is_none() {
                view.player_markers.poll = schedule_poll(id);
            }
        }
    }

    fn player_markers_polled(&mut self, id: ItemId, result: &str) {
        if matches!(serde_json::from_str::<String>(result).as_deref(), Ok(TOKEN)) {
            let sink = self.sink.clone();
            if let Some(view) = self.views.get_mut(&id) {
                let committed = view.navigation.committed_snapshot().map(|(_, url)| url);
                let now = Instant::now();
                if committed
                    .as_deref()
                    .is_some_and(|url| signal_admitted(url, view.player_markers.last_signal, now))
                {
                    view.player_markers.last_signal = Some(now);
                    view.event_permit
                        .emit(&sink, EngineEvent::PlayerMarkersExhausted { id });
                }
            }
        }
        // Keep asking while the view stays on YouTube: a later video in
        // the same document can exhaust its markers too. Leaving the
        // origin stops the poll at the next tick or commit.
        self.schedule_player_markers_poll(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_youtube_origin_reports_once_a_minute() {
        let now = Instant::now();
        let watch = "https://www.youtube.com/watch?v=abc";
        assert!(signal_admitted(watch, None, now));
        assert!(!signal_admitted(
            "https://www.youtube.com.evil.example/watch?v=abc",
            None,
            now
        ));
        assert!(!signal_admitted(
            "https://m.youtube.com/watch?v=abc",
            None,
            now
        ));
        assert!(!signal_admitted(
            "http://www.youtube.com/watch?v=abc",
            None,
            now
        ));
        assert!(!signal_admitted(watch, Some(now), now), "a repeat signal");
        assert!(signal_admitted(watch, Some(now - SIGNAL_INTERVAL), now));
    }

    #[test]
    fn the_query_clears_the_flag_and_answers_only_the_token() {
        assert!(QUERY.contains("__basunanda_player_markers_exhausted_v1__=false"));
        assert!(QUERY.contains(TOKEN));
    }
}
