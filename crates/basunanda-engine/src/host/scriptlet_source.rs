use basunanda_core::blocker::scriptlet_program_for_modes;
use basunanda_core::ids::ProfileId;

use super::EngineHost;

/// Standard popunder defense, also active in Aggressive and never in Off
/// (the mode wrapper returns before this runs for Off sites).
///
/// The host cannot tell an anchor from a script: both arrive as a
/// user-initiated new-window request, so a clean gambling domain that no
/// list names yet was admitted in Standard on a borrowed play click. The
/// page can tell, so this runs there:
///
/// - A transparent element covering nearly the whole viewport with no
///   text is the overlay a streaming page puts over its player so the
///   play click opens an ad. That includes an invisible anchor: a real
///   full-viewport link carries text or visible styling. The first click
///   on it is swallowed and the element removed, so the next click
///   reaches the player. Real dialogs carry text or controls and are
///   untouched.
/// - `window.open` to another site is refused when it borrows a click
///   that was not on a link or button (a play click on the player, the
///   page body, a plain container), or when it opens somewhere other
///   than the link that was actually clicked. A button click may still
///   open its OAuth or payment window, a clicked link may still open
///   itself, same-site windows and `about:blank` (judged hop by hop by
///   the host popup chain) pass, and a call with no recent click passes
///   to the host, which already refuses non-gesture popups unless the
///   site is allowed.
const STANDARD_SCRIPTLET: &str = r#"
(() => {
  const sameSite = (host) => {
    const here = location.hostname.replace(/\.$/, '').toLowerCase();
    const there = String(host || '').replace(/\.$/, '').toLowerCase();
    return here === there || here.endsWith('.' + there) || there.endsWith('.' + here);
  };
  let clickedAt = 0;
  let clickedHref = '';
  let clickedControl = false;
  document.addEventListener('click', (event) => {
    if (!event.isTrusted) return;
    const el = event.target instanceof Element ? event.target : null;
    const anchor = el ? el.closest('a[href]') : null;
    if (anchor) {
      const rect = anchor.getBoundingClientRect();
      const style = getComputedStyle(anchor);
      const clear = style.backgroundColor === 'transparent' || style.backgroundColor === 'rgba(0, 0, 0, 0)' || Number(style.opacity) < 0.05;
      if (rect.width >= innerWidth * 0.8 && rect.height >= innerHeight * 0.8
          && (anchor.textContent || '').trim().length === 0 && clear) {
        event.preventDefault();
        event.stopImmediatePropagation();
        anchor.remove();
        return;
      }
    }
    if (el && !el.closest('a,button,input,select,textarea,video,[role="button"],[role="dialog"],[contenteditable]')) {
      const rect = el.getBoundingClientRect();
      if (rect.width >= innerWidth * 0.8 && rect.height >= innerHeight * 0.8
          && (el.textContent || '').trim().length === 0) {
        const style = getComputedStyle(el);
        const clear = style.backgroundColor === 'transparent' || style.backgroundColor === 'rgba(0, 0, 0, 0)' || Number(style.opacity) < 0.05;
        if (clear) {
          event.preventDefault();
          event.stopImmediatePropagation();
          el.remove();
          return;
        }
      }
    }
    clickedAt = Date.now();
    clickedHref = anchor ? anchor.href : '';
    clickedControl = Boolean(el && el.closest('a[href],button,input,select,textarea,[role="button"],[role="link"]'));
  }, true);
  const open = window.open;
  window.open = function (url, ...rest) {
    try {
      const target = new URL(url == null || url === '' ? 'about:blank' : String(url), location.href);
      const recent = Date.now() - clickedAt < 1000;
      if (recent && target.protocol !== 'about:' && !sameSite(target.hostname)) {
        if (!clickedControl) return null;
        if (clickedHref && target.href !== clickedHref) return null;
      }
    } catch (e) { /* an unparsable target is the host's call */ }
    return open.call(window, url, ...rest);
  };
})();
"#;

/// Aggressive adds nothing page-side beyond Standard today; its extra
/// popup refusal is host-side. Kept as the wrapper's aggressive slot so
/// the mode program shape stays one place.
const AGGRESSIVE_SCRIPTLET: &str = "";

impl EngineHost {
    /// The program a profile's pages run: its policy's scriptlets plus the
    /// Standard popunder defense, gated by each site's effective mode.
    /// None without site preferences, when every view counts as paused.
    /// The popunder defense runs even when the policy carries no
    /// scriptlets of its own.
    pub(super) fn scriptlet_source(&self, profile: ProfileId) -> Option<String> {
        let sites = self.blocker_sites.get(&profile)?.borrow().clone()?;
        let program = self
            .content_policies
            .get(&profile)
            .and_then(|policy| policy.applied.as_ref())
            .and_then(|applied| applied.cosmetics.as_ref())
            .and_then(|cosmetics| cosmetics.scriptlet_program())
            .unwrap_or_default();
        Some(scriptlet_program_for_modes(
            &format!("{program}\n{STANDARD_SCRIPTLET}"),
            AGGRESSIVE_SCRIPTLET,
            sites.global_mode(),
            sites.mode_overrides(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_defense_covers_overlay_anchor_and_borrowed_click_open() {
        // The invisible full-viewport anchor and the plain overlay are
        // both swallowed; a borrowed non-control click cannot open a
        // cross-site window, and neither can a click that opens
        // somewhere other than the link that was clicked.
        assert!(STANDARD_SCRIPTLET.contains("anchor.remove()"));
        assert!(STANDARD_SCRIPTLET.contains("el.remove()"));
        assert!(STANDARD_SCRIPTLET.contains("if (!clickedControl) return null;"));
        assert!(STANDARD_SCRIPTLET.contains("target.href !== clickedHref"));
        // about:blank chains and same-site windows still pass to the
        // host popup-chain judging.
        assert!(STANDARD_SCRIPTLET.contains("target.protocol !== 'about:'"));
        assert!(STANDARD_SCRIPTLET.contains("!sameSite(target.hostname)"));
    }
}
