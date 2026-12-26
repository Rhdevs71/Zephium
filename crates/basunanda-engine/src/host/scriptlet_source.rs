use basunanda_core::blocker::scriptlet_program_for_modes;
use basunanda_core::ids::ProfileId;

use super::EngineHost;

/// Aggressive-only page defense: a transparent element covering nearly the
/// whole viewport, with no text and no interactive role, is the overlay a
/// streaming page puts over its player so the play click opens an ad. The
/// first click on it is swallowed and the element is removed, so the next
/// click reaches the player. Real dialogs carry text or controls and are
/// untouched.
const AGGRESSIVE_SCRIPTLET: &str = r#"
(() => {
  const interactive = (el) => el.closest('a,button,input,select,textarea,video,[role="button"],[role="dialog"],[contenteditable]');
  document.addEventListener('click', (event) => {
    const el = event.target;
    if (!(el instanceof Element) || interactive(el)) return;
    const rect = el.getBoundingClientRect();
    if (rect.width < innerWidth * 0.8 || rect.height < innerHeight * 0.8) return;
    if ((el.textContent || '').trim().length > 0) return;
    const style = getComputedStyle(el);
    const clear = style.backgroundColor === 'transparent' || style.backgroundColor === 'rgba(0, 0, 0, 0)' || Number(style.opacity) < 0.05;
    if (!clear) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    el.remove();
  }, true);
})();
"#;

impl EngineHost {
    /// The program a profile's pages run: its policy's scriptlets, gated by
    /// each site's effective mode, plus the aggressive overlay defense on
    /// Aggressive sites. None without scriptlets, or without site
    /// preferences, when every view counts as paused.
    pub(super) fn scriptlet_source(&self, profile: ProfileId) -> Option<String> {
        let sites = self.blocker_sites.get(&profile)?.borrow().clone()?;
        let program = self
            .content_policies
            .get(&profile)?
            .applied
            .as_ref()?
            .cosmetics
            .as_ref()?
            .scriptlet_program()?;
        Some(scriptlet_program_for_modes(
            &program,
            AGGRESSIVE_SCRIPTLET,
            sites.global_mode(),
            sites.mode_overrides(),
        ))
    }
}
