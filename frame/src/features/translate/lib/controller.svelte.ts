// Translate offer controller. A read-only probe runs locally on the
// committed document when the focused site changes, and again on demand
// from the toolbar button; nothing leaves the device until the person
// accepts the offer in the bar, and only then are segments collected and
// sent to the provider. The manual button re-probes the page as it stands
// now and ignores the automatic-offer preference and earlier dismissals,
// but it never skips that acceptance step.
import { SvelteSet } from "svelte/reactivity";
import { commands, type BlockerSiteContext, type TranslateAction } from "$shared/ipc/bindings";
import { blocker } from "$domain/blocker";
import { preferences } from "$domain/preferences";
import { detectPageLanguage, translateOffer, type TranslateOffer } from "./detect";
import { translateSegments } from "./provider";

export type TranslateState = "offer" | "working" | "done" | "error" | "unknown" | "same";

// An automatic probe can land before the page has rendered its text (the
// site revision is committed at navigation, not at load). An inconclusive
// probe is retried a bounded number of times instead of burning the one
// probe for that revision and never offering again.
const AUTO_RETRIES = 3;
const AUTO_RETRY_MS = 1_500;

let offer = $state<TranslateOffer | null>(null);
let state = $state<TranslateState>("offer");
let target = $state("");
let context: BlockerSiteContext | null = null;
let probedKey = "";
let manual = false;
let retryTimer: ReturnType<typeof setTimeout> | undefined;
const dismissedOrigins = new SvelteSet<string>();

export const currentOffer = () => offer;
export const currentState = () => state;
/** The language a manual request would translate into, for bar copy when
 * there is no offer to carry it. */
export const currentTarget = () => target;
/** Whether the bar has anything to say right now. */
export const barVisible = () =>
  offer !== null || state === "unknown" || state === "same" || state === "error";
/** Whether the focused page can be probed at all; drives the toolbar
 * button's disabled state on new-tab and internal pages. */
export const available = () => blocker.status().site?.ready === true;

async function call(action: TranslateAction) {
  if (!context) return null;
  try {
    const result = await commands.translatePage(context, action);
    return result.status === "ok" ? result.data : null;
  } catch {
    return null;
  }
}

function browserLanguage(): string {
  return preferences.value("ui.language") === "system"
    ? navigator.language
    : preferences.value("ui.language");
}

function siteKey(site: NonNullable<ReturnType<typeof blocker.status>["site"]>): string {
  return `${site.context.profile}:${site.context.tab}:${site.context.site}:${site.context.revision}`;
}

function cancelRetry() {
  clearTimeout(retryTimer);
  retryTimer = undefined;
}

/** One automatic probe for `key`. Returns false when it was inconclusive
 * (no answer, or no language detected yet) and may be worth retrying. */
async function probeForOffer(key: string): Promise<boolean> {
  const site = blocker.status().site;
  if (!site?.ready || siteKey(site) !== key) return true;
  context = site.context;
  const probe = await call({ kind: "probe" });
  if (probedKey !== key) return true;
  if (!probe) return false;
  if (probe.applied) return true;
  const detected = detectPageLanguage(probe.declared, probe.sample);
  if (!detected) return false;
  const found = translateOffer({
    enabled: true,
    browserLanguage: browserLanguage(),
    pageLanguage: detected,
    dismissedOrigins,
    origin: site.context.site,
  });
  if (found) {
    state = "offer";
    offer = found;
  }
  return true;
}

/** Called when the focused site projection changes; probes once per site
 * revision (plus bounded retries while inconclusive) and only while
 * automatic offers are enabled. */
export async function maybeOffer() {
  const site = blocker.status().site;
  if (!site?.ready) {
    offer = null;
    if (state !== "working") state = "offer";
    return;
  }
  if (preferences.value("translate.offer") === "false") {
    // The preference governs automatic offers only; a bar the person asked
    // for with the toolbar button stays until they dismiss it.
    if (!manual) {
      offer = null;
      state = "offer";
    }
    return;
  }
  const key = siteKey(site);
  if (key === probedKey) return;
  probedKey = key;
  manual = false;
  cancelRetry();
  offer = null;
  state = "offer";
  let attempts = 0;
  const attempt = async () => {
    if (await probeForOffer(key)) return;
    attempts += 1;
    if (attempts > AUTO_RETRIES || probedKey !== key) return;
    retryTimer = setTimeout(() => {
      if (preferences.value("translate.offer") !== "false") void attempt();
    }, AUTO_RETRY_MS);
  };
  await attempt();
}

/** The toolbar button: probe the page as it stands now and show the same
 * offer bar the automatic path shows, whatever the automatic preference or
 * an earlier dismissal said. Acceptance in the bar is still what sends
 * page text to the provider. When no offer can be made, the bar says why
 * instead of the click doing nothing. */
export async function request() {
  const site = blocker.status().site;
  if (!site?.ready || state === "working") return;
  const key = siteKey(site);
  cancelRetry();
  probedKey = key;
  manual = true;
  context = site.context;
  dismissedOrigins.delete(site.context.site);
  target = browserLanguage().trim().toLowerCase().split(/[-_]/)[0] ?? "";
  const probe = await call({ kind: "probe" });
  if (probedKey !== key) return;
  if (!probe) {
    offer = null;
    state = "error";
    return;
  }
  if (probe.applied) {
    // Already translated (its bar may have been dismissed): bring back the
    // done bar so Show original stays reachable. The original language is
    // not recorded on the page, and the done copy does not need it.
    offer = { from: target, to: target };
    state = "done";
    return;
  }
  const detected = detectPageLanguage(probe.declared, probe.sample);
  if (!detected) {
    offer = null;
    state = "unknown";
    return;
  }
  if (!target || detected === target) {
    offer = null;
    state = "same";
    return;
  }
  offer = { from: detected, to: target };
  state = "offer";
}

export async function accept() {
  if (!offer) return;
  state = "working";
  try {
    const collected = await call({ kind: "collect" });
    if (!collected) throw new Error("collect failed");
    const translations = await translateSegments({
      consent: true,
      segments: collected.segments,
      from: offer.from,
      to: offer.to,
    });
    const applied = await call({
      kind: "apply",
      entries: [...translations.entries()].map(([id, text]) => ({ id, text })),
    });
    if (!applied?.applied) throw new Error("apply failed");
    state = "done";
  } catch {
    state = "error";
  }
}

export async function restore() {
  await call({ kind: "restore" });
  // A recovered done bar carries no real source language to re-offer from.
  if (offer && offer.from === offer.to) offer = null;
  state = "offer";
}

export function dismiss() {
  if (context) dismissedOrigins.add(context.site);
  offer = null;
  state = "offer";
}
