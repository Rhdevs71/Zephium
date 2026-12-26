import { blocker, blockerSites, hiding } from "$domain/blocker";
import { expandBriefly } from "$session/sidebar-mode.svelte";

export async function toggleSiteProtection(): Promise<void> {
  const status = blocker.status();
  const site = status.site;
  if (!site?.ready || site.busy) return;
  // The shortcut toggles this site between Off and following the global mode.
  await blockerSites.setSiteMode(site.effective_mode === "off" ? null : "off");
}

// One hiding episode at a time. The column's expansion belongs to the
// episode, not to one start: starting again would release it and close the
// bar the episode is shown in.
let hold: (() => void) | null = null;

// The rail has no room for the hiding bar, so the column opens for the
// session and folds back when it ends.
export async function hideElements(): Promise<void> {
  const context = blocker.status().site?.context;
  if (!context || hold !== null || hiding.isActive()) return;
  const restore = expandBriefly();
  hold = restore;
  const release = () => {
    if (hold !== restore) return;
    hold = null;
    restore();
  };
  const started = await hiding.start(context, release).catch(() => false);
  if (!started) release();
}
