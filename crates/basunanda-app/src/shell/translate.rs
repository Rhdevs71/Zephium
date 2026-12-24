//! Admission for host-initiated page translation. The exact focused site
//! context must match, as with the element picker; entries are bounded
//! before any script is built.
use super::*;
use basunanda_core::blocker::BlockerSite;
use basunanda_ipc::BlockerSiteContext;

impl Shell {
    pub(in crate::shell) fn translate_page(
        &self,
        context: &BlockerSiteContext,
        action: basunanda_ipc::TranslateAction,
        reply: std::sync::mpsc::SyncSender<Option<basunanda_ipc::TranslatePageView>>,
    ) {
        use basunanda_core::translate::{TranslateCompletion, TranslateRequest as Request};
        use basunanda_ipc::TranslateAction as Action;
        let admitted = || -> Option<_> {
            let profile = ProfileId::parse(&context.profile)?;
            let id = ItemId::parse(&context.tab)?;
            let site = BlockerSite::try_from(context.site.clone()).ok()?;
            let view = self.focused_blocker_site_view()?;
            if view.context != *context || !view.ready || view.busy {
                return None;
            }
            let request = match action {
                Action::Probe => Request::Probe,
                Action::Collect => Request::Collect,
                Action::Restore => Request::Restore,
                Action::Apply { entries } => {
                    if entries.len() > basunanda_core::translate::MAX_SEGMENTS
                        || entries.iter().any(|entry| {
                            entry.id as usize >= basunanda_core::translate::MAX_SEGMENTS
                                || entry.text.chars().count()
                                    > basunanda_core::translate::MAX_TRANSLATION_CHARS
                        })
                    {
                        return None;
                    }
                    Request::Apply {
                        entries: entries.into_iter().map(|e| (e.id, e.text)).collect(),
                    }
                }
            };
            Some((profile, id, site, request))
        };
        let Some((profile, id, site, request)) = admitted() else {
            let _ = reply.try_send(None);
            return;
        };
        self.engine.translate_page(
            profile,
            id,
            site,
            request,
            TranslateCompletion::new(move |result| {
                let projected = result.map(|result| basunanda_ipc::TranslatePageView {
                    declared: result.declared,
                    sample: result.sample,
                    segments: result
                        .segments
                        .into_iter()
                        .map(|segment| basunanda_ipc::TranslateSegmentView {
                            id: segment.id,
                            text: segment.text,
                        })
                        .collect(),
                    applied: result.applied,
                });
                let _ = reply.try_send(projected);
            }),
        );
    }
}
