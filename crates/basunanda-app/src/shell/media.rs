//! The sidebar's media player. A tab's page is watched from the moment it
//! starts making sound until it has no media left; the player follows the
//! latest of the focused profile's tabs to start playing that is not on
//! screen. Runtime only, private tabs alike; agent pages have no tab.

use super::*;
use basunanda_core::item::TabContent;
use basunanda_core::media::MediaSnapshot;
use basunanda_core::ports::engine::MediaAction;
use basunanda_ipc::{MediaPlayerAction, MediaPlayerView, TabPipView};

/// WebKit reports the picture-in-picture return button itself, so macOS
/// hears `MediaReturnRequested` and needs no guess. WebView2 exposes no such
/// signal: on Windows the button only shows up as picture in picture ending
/// while playback carries on, where the close button pauses instead.
const PIP_RETURN_IS_INFERRED: bool = cfg!(target_os = "windows");

/// How long a sidebar-requested picture-in-picture exit can take to be
/// reported before it stops counting as the person's own exit.
const PIP_EXIT_GRACE: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether a media report is the Windows back-to-tab button: the same item
/// left picture in picture still playing, and the person is not already
/// looking at its tab in the focused window. A paused or finished exit is
/// the close button, and a new item is a new video, not a return.
pub(super) fn pip_return_inferred(
    previous: Option<&MediaSnapshot>,
    next: Option<&MediaSnapshot>,
    already_there: bool,
) -> bool {
    !already_there
        && matches!(
            (previous, next),
            (Some(previous), Some(next))
                if previous.in_pip
                    && !next.in_pip
                    && next.playing
                    && !next.ended
                    && previous.item == next.item
        )
}

impl Shell {
    /// A tab began making sound: its media may be worth a player.
    pub(super) fn watch_tab_media(&self, id: ItemId) {
        if self
            .items
            .tab(id)
            .is_some_and(|tab| tab.content == TabContent::Web && tab.has_view())
        {
            let _ = self.engine.watch_media(id);
        }
    }

    /// The tab row's manual picture-in-picture offer, while the page's
    /// media can take it or already has.
    pub(super) fn pip_view(&self, id: ItemId) -> Option<TabPipView> {
        self.media
            .get(id)
            .filter(|media| media.can_pip || media.in_pip)
            .map(|media| TabPipView {
                in_pip: media.in_pip,
            })
    }

    pub(super) fn on_media_changed(&mut self, id: ItemId, media: Option<MediaSnapshot>) {
        let live = self
            .items
            .tab(id)
            .is_some_and(|tab| tab.content == TabContent::Web && tab.has_view());
        let media = media.filter(|_| live);
        // The first report out of picture in picture spends a sidebar exit
        // request, whatever it says about playback.
        let own_exit = media.as_ref().is_some_and(|media| !media.in_pip)
            && self
                .media_pip_exits
                .remove(&id)
                .is_some_and(|asked| asked.elapsed() < PIP_EXIT_GRACE);
        let returned = PIP_RETURN_IS_INFERRED
            && !own_exit
            && pip_return_inferred(
                self.media.get(id),
                media.as_ref(),
                self.on_screen(id) && self.window_focused,
            );
        let was_running = self.keeps_running(id);
        let pip_before = self.pip_view(id);
        if self.media.observe(id, media, std::time::Instant::now()) {
            self.project_media_player();
        }
        // The tab row offers picture in picture by hand; only its own
        // change reprojects the row, not every position report.
        if self.pip_view(id) != pip_before {
            self.project_tab(id);
        }
        self.follow_running(id, was_running);
        if returned {
            self.return_to_media(id);
        }
    }

    /// The whole app left or regained the foreground: switching to another
    /// app offers the active tab's video the same automatic picture in
    /// picture a tab switch does, and coming back takes an automatic
    /// presentation home. A manually started picture in picture is not
    /// owned by the automatic script, so it is left alone either way.
    pub(super) fn app_active_changed(&mut self, active: bool) {
        let Some(id) = self.windows.focused().and_then(|window| window.active) else {
            return;
        };
        if active {
            let _ = self.engine.automatic_pip(id, false);
        } else if self.tab_preferences.automatic_pip {
            let _ = self.engine.automatic_pip(id, true);
        }
    }

    /// The tab closed, or its page went away with its media.
    pub(super) fn forget_tab_media(&mut self, id: ItemId) {
        self.media_pip_exits.remove(&id);
        let had_pip = self.pip_view(id).is_some();
        if self.media.forget(id) {
            self.project_media_player();
        }
        if had_pip {
            self.project_tab(id);
        }
    }

    fn on_screen(&self, id: ItemId) -> bool {
        self.windows.iter().any(|window| {
            window.active == Some(id)
                || window.splits.as_ref().is_some_and(|tree| tree.contains(id))
        })
    }

    fn shown_media(&self) -> Option<(ItemId, &MediaSnapshot, std::time::Instant)> {
        let profile = self.windows.focused()?.profile;
        if self.profile_deletion_quarantines(profile) {
            return None;
        }
        self.media.shown(
            |id| {
                self.items
                    .tab(id)
                    .is_some_and(|tab| tab.content == TabContent::Web && tab.has_view())
                    && self.profile_of_item(id) == Some(profile)
            },
            |id| self.on_screen(id),
        )
    }

    pub(super) fn media_player_tab(&self) -> Option<ItemId> {
        self.shown_media().map(|(id, ..)| id)
    }

    /// The player as of the page's last report, so a later projection of the
    /// same report compares equal.
    fn media_player_view(&self) -> Option<(MediaPlayerView, std::time::Instant)> {
        let (id, media, at) = self.shown_media()?;
        let tab = self.items.tab(id)?;
        let profile = self.profile_of_item(id);
        let title = if media.title.is_empty() {
            tab.title.clone()
        } else {
            media.title.clone()
        };
        let artist = if media.artist.is_empty() {
            tab.url
                .as_ref()
                .and_then(|url| url.host_str())
                .map(|host| host.strip_prefix("www.").unwrap_or(host).to_owned())
                .unwrap_or_default()
        } else {
            media.artist.clone()
        };
        let view = MediaPlayerView {
            tab_id: id.to_string(),
            title,
            artist,
            icon: self.tab_icon(id, tab, profile),
            duration: media.duration,
            position: media.position,
            rate: media.rate,
            playing: media.playing,
            waiting: media.waiting,
            can_pip: media.can_pip,
            in_pip: media.in_pip,
            muted: tab.audio.muted,
            can_mute: self.engine.can_mute(),
            audio_only: tab.audio.audio_only,
        };
        Some((view, at))
    }

    /// Sends the player when it differs from what chrome holds. The position
    /// goes out as of now; chrome runs it on from there.
    pub(super) fn project_media_player(&self) {
        let current = self.media_player_view();
        let reported = current.as_ref().map(|(view, _)| view.clone());
        {
            let Ok(mut last) = self.presentation.last_media_player.try_borrow_mut() else {
                return;
            };
            if last.as_ref() == Some(&reported) {
                return;
            }
            *last = Some(reported);
        }
        let view = current.map(|(mut view, at)| {
            if let Some((_, media, _)) = self.shown_media() {
                view.position = media.position_after(at.elapsed().as_secs_f64());
            }
            view
        });
        self.publish_icons();
        (self.emit)(Projection::MediaPlayer(view));
    }

    /// The player can show a tab of another space; going to it shows that
    /// space, arriving on the tab.
    pub(super) fn show_media_tab(&mut self, id: ItemId) -> OperationDisposition {
        if self.item_in_focused_scope(id) {
            return self.operation_activate(id);
        }
        let Some(&(Placement::Favorites { space } | Placement::Space { space, .. })) =
            self.items.get(id).map(|item| &item.placement)
        else {
            return operation_result(OperationOutcome::Rejected, OperationReason::InvalidScope);
        };
        if self
            .active_browser_page()
            .is_some_and(|page| page != crate::BrowserPage::Work)
            && !self.browser_return_ready
        {
            self.browser_after_return = Some(Box::new(Command::MediaPlayer {
                id,
                action: MediaPlayerAction::Show,
            }));
            return self.operation_show_browser_page(None);
        }
        let (effects, blank) = self.show_space_at(space, id);
        let native = self.commit(effects);
        if let Some(blank) = blank {
            self.close_in_any_space(blank);
        }
        mutation_result(native)
    }

    pub(super) fn operation_media_player(
        &mut self,
        id: ItemId,
        action: MediaPlayerAction,
    ) -> OperationDisposition {
        // The player acts on the tab it shows. Manual picture in picture
        // is also the tab row's offer, so any tab in the focused scope
        // whose media can take it (or already has) may ask.
        let manual_pip = action == MediaPlayerAction::PictureInPicture
            && self.item_in_focused_scope(id)
            && self.pip_view(id).is_some();
        if self.media_player_tab() != Some(id) && !manual_pip {
            return operation_result(OperationOutcome::Rejected, OperationReason::InvalidScope);
        }
        let action = match action {
            MediaPlayerAction::Close => {
                self.media.dismiss(id);
                self.project_media_player();
                return operation_result(
                    OperationOutcome::Applied,
                    OperationReason::MutationApplied,
                );
            }
            MediaPlayerAction::Show => return self.show_media_tab(id),
            MediaPlayerAction::Play => MediaAction::Play,
            MediaPlayerAction::Pause => MediaAction::Pause,
            MediaPlayerAction::Seek { seconds } if seconds.is_finite() && seconds >= 0.0 => {
                MediaAction::Seek(seconds)
            }
            MediaPlayerAction::Seek { .. } => {
                return operation_result(OperationOutcome::Rejected, OperationReason::InvalidInput);
            }
            MediaPlayerAction::PictureInPicture => MediaAction::PictureInPicture,
        };
        // Ending picture in picture from the player is not a return to the
        // tab; the report it causes must not be read as one.
        let ending_pip = action == MediaAction::PictureInPicture
            && self.media.get(id).is_some_and(|media| media.in_pip);
        // The page's answer comes back through the watch.
        if self.engine.media_action(id, action) == NativeDispatch::Scheduled {
            if ending_pip {
                self.media_pip_exits.insert(id, std::time::Instant::now());
            }
            operation_result(OperationOutcome::Applied, OperationReason::MutationApplied)
        } else {
            operation_result(
                OperationOutcome::NativeAdmissionFailed,
                OperationReason::NativeDispatchRejected,
            )
        }
    }
}
