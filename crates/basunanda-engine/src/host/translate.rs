//! Bounded host-initiated page translation. Only a committed web document
//! in the named profile/site is scripted; pages receive no IPC bridge.
use super::{try_with, EngineHost};
use basunanda_core::blocker::BlockerSite;
use basunanda_core::ids::{ItemId, ProfileId};
use basunanda_core::translate::{parse_result, script, TranslateCompletion, TranslateRequest};

impl EngineHost {
    pub(crate) fn translate_page(
        &mut self,
        profile: ProfileId,
        id: ItemId,
        site: BlockerSite,
        request: TranslateRequest,
        completion: TranslateCompletion,
    ) {
        if self
            .partitions
            .get(&id)
            .is_none_or(|p| p.profile() != profile)
        {
            return;
        }
        let Some(view) = self.views.get(&id) else {
            return;
        };
        let Some((epoch, url)) = view.navigation.committed_snapshot() else {
            return;
        };
        if BlockerSite::from_url(&url).as_ref() != Some(&site)
            || view.event_permit.active_token().is_none()
        {
            return;
        }
        let Some(script) = script(&request) else {
            return;
        };
        let navigation = view.navigation.clone();
        let holder = std::sync::Mutex::new(Some(completion));
        let _ = view.evaluate_script_with_callback(&script, move |text| {
            let Some(completion) = holder.lock().unwrap_or_else(|p| p.into_inner()).take() else {
                return;
            };
            let result = parse_result(&text);
            let url = url.clone();
            let _ = try_with(move |host| {
                // The document must still be the committed one we scripted.
                let still = host
                    .views
                    .get(&id)
                    .is_some_and(|view| view.navigation.matches_committed_snapshot(epoch, &url));
                let _ = navigation;
                completion.finish(if still { result } else { None });
            });
        });
    }
}
