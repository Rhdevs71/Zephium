// Translation provider: MyMemory's free anonymous endpoint, no API key.
//
// Privacy boundary, stated plainly: accepting the offer sends the page's
// visible text segments to api.mymemory.translated.net. Nothing is sent
// before that explicit acceptance, segments are bounded, and form fields,
// scripts and editable content are never collected (see page-script.ts).
// The anonymous tier is rate-limited per day; failures surface as an
// error in the bar, never as a silent partial translation claim.

export const PROVIDER_NAME = "MyMemory";
export const MAX_SEGMENTS = 200;
export const MAX_SEGMENT_CHARS = 480;
export const MAX_TOTAL_CHARS = 20_000;

export interface Segment {
  id: number;
  text: string;
}

type FetchLike = (url: string) => Promise<{ ok: boolean; json(): Promise<unknown> }>;

/** Splits collected segments into bounded provider requests. */
export function batchSegments(segments: readonly Segment[]): Segment[][] {
  const batches: Segment[][] = [];
  let current: Segment[] = [];
  let chars = 0;
  for (const segment of segments.slice(0, MAX_SEGMENTS)) {
    const text = segment.text.slice(0, MAX_SEGMENT_CHARS);
    if (chars + text.length > MAX_TOTAL_CHARS) break;
    if (current.length >= 20) {
      batches.push(current);
      current = [];
    }
    current.push({ id: segment.id, text });
    chars += text.length;
  }
  if (current.length) batches.push(current);
  return batches;
}

export function providerUrl(text: string, from: string, to: string): string {
  const query = new URLSearchParams({ q: text, langpair: `${from}|${to}` });
  return `https://api.mymemory.translated.net/get?${query.toString()}`;
}

function translatedText(payload: unknown): string | null {
  if (typeof payload !== "object" || payload === null) return null;
  const data = (payload as { responseData?: { translatedText?: unknown } }).responseData;
  return typeof data?.translatedText === "string" && data.translatedText
    ? data.translatedText
    : null;
}

/**
 * Translates segments after explicit consent. `consent` must be the
 * literal result of the person accepting the offer for this page; without
 * it this refuses before any network call.
 */
export async function translateSegments(input: {
  consent: boolean;
  segments: readonly Segment[];
  from: string;
  to: string;
  fetchImpl?: FetchLike;
}): Promise<Map<number, string>> {
  if (!input.consent) throw new Error("translation requires explicit consent");
  const fetchImpl = input.fetchImpl ?? ((url: string) => fetch(url));
  const results = new Map<number, string>();
  for (const batch of batchSegments(input.segments)) {
    for (const segment of batch) {
      const response = await fetchImpl(providerUrl(segment.text, input.from, input.to));
      if (!response.ok) throw new Error("translation provider unavailable");
      const text = translatedText(await response.json());
      if (text) results.set(segment.id, text);
    }
  }
  return results;
}
