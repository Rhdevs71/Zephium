// Translation provider boundary. The provider call itself runs in the
// host (`translate_segments` in desktop/src/translate_provider.rs): the
// privileged chrome CSP is fail-closed (`connect-src ipc:` only), so a
// frame fetch to the provider is blocked by construction and accepting
// the offer always failed. This module keeps the consent gate and the
// segment bounds, then hands the bounded segments to the host command.
//
// Privacy boundary, stated plainly: accepting the offer sends the page's
// visible text segments to api.mymemory.translated.net (MyMemory's free
// anonymous endpoint, no API key). Nothing is sent before that explicit
// acceptance, segments are bounded, and form fields, scripts and
// editable content are never collected (the page script lives in
// crates/basunanda-core/src/translate.rs). The anonymous tier is
// rate-limited per day; failures surface as an error in the bar, never
// as a silent partial translation claim.
import { commands, type TranslateEntry } from "$shared/ipc/bindings";

const MAX_SEGMENTS = 200;
const MAX_SEGMENT_CHARS = 480;
const MAX_TOTAL_CHARS = 20_000;

export interface Segment {
  id: number;
  text: string;
}

type InvokeLike = (
  segments: Segment[],
  from: string,
  to: string,
) => Promise<TranslateEntry[] | null>;

async function invokeHost(
  segments: Segment[],
  from: string,
  to: string,
): Promise<TranslateEntry[] | null> {
  const result = await commands.translateSegments(segments, from, to);
  return result.status === "ok" ? result.data : null;
}

/** Bounds collected segments to what the host command admits. */
export function boundSegments(segments: readonly Segment[]): Segment[] {
  const bounded: Segment[] = [];
  let chars = 0;
  for (const segment of segments.slice(0, MAX_SEGMENTS)) {
    const text = segment.text.slice(0, MAX_SEGMENT_CHARS);
    if (chars + text.length > MAX_TOTAL_CHARS) break;
    bounded.push({ id: segment.id, text });
    chars += text.length;
  }
  return bounded;
}

/**
 * Translates segments after explicit consent. `consent` must be the
 * literal result of the person accepting the offer for this page; without
 * it this refuses before the host is asked to send anything.
 */
export async function translateSegments(input: {
  consent: boolean;
  segments: readonly Segment[];
  from: string;
  to: string;
  invokeImpl?: InvokeLike;
}): Promise<Map<number, string>> {
  if (!input.consent) throw new Error("translation requires explicit consent");
  const invoke = input.invokeImpl ?? invokeHost;
  const entries = await invoke(boundSegments(input.segments), input.from, input.to);
  if (!entries) throw new Error("translation provider unavailable");
  return new Map(entries.map((entry) => [entry.id, entry.text]));
}
