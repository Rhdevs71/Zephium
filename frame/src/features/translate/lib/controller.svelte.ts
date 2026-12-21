// Automatic translate offer controller. A read-only probe runs locally on
// the committed document when the focused site changes; nothing leaves the
// device until the person accepts, and only then are segments collected
// and sent to the provider.
import { SvelteSet } from "svelte/reactivity";
import { commands, type BlockerSiteContext, type TranslateAction } from "$shared/ipc/bindings";
import { blocker } from "$domain/blocker";
import { preferences } from "$domain/preferences";
import { detectPageLanguage, translateOffer, type TranslateOffer } from "./detect";
import { translateSegments } from "./provider";

export type TranslateState = "offer" | "working" | "done" | "error";

let offer = $state<TranslateOffer | null>(null);
let state = $state<TranslateState>("offer");
let context: BlockerSiteContext | null = null;
let probedKey = "";
const dismissedOrigins = new SvelteSet<string>();

export const currentOffer = () => offer;
export const currentState = () => state;

async function call(action: TranslateAction) {
  if (!context) return null;
  try {
    const result = await commands.translatePage(context, action);
    return result.status === "ok" ? result.data : null;
  } catch {
    return null;
  }
}

/** Called when the focused site projection changes; probes at most once
 * per site revision and only while offers are enabled. */
export async function maybeOffer() {
  const site = blocker.status().site;
  if (!site?.ready || preferences.value("translate.offer") === "false") {
    offer = null;
    return;
  }
  const key = `${site.context.profile}:${site.context.tab}:${site.context.site}:${site.context.revision}`;
  if (key === probedKey) return;
  probedKey = key;
  context = site.context;
  offer = null;
  const probe = await call({ kind: "probe" });
  if (!probe || probedKey !== key) return;
  const browserLanguage =
    preferences.value("ui.language") === "system"
      ? navigator.language
      : preferences.value("ui.language");
  const found = translateOffer({
    enabled: true,
    browserLanguage,
    pageLanguage: detectPageLanguage(probe.declared, probe.sample),
    dismissedOrigins,
    origin: site.context.site,
  });
  if (found) {
    state = "offer";
    offer = found;
  }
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
  state = "offer";
}

export function dismiss() {
  if (context) dismissedOrigins.add(context.site);
  offer = null;
}
