// Page-language detection and the translate offer decision.
//
// Detection is local and cheap: the document's declared language wins when
// present, otherwise stopword scoring over a bounded text sample plus
// script ranges. Nothing leaves the device here; translation itself only
// runs after the person accepts the offer (see provider.ts).

const STOPWORDS: Record<string, readonly string[]> = {
  en: [
    "the",
    "and",
    "of",
    "to",
    "in",
    "is",
    "you",
    "that",
    "it",
    "for",
    "on",
    "are",
    "with",
    "this",
    "from",
    "your",
    "we",
    "our",
    "if",
    "or",
    "not",
    "no",
    "can",
    "will",
    "be",
    "by",
    "at",
    "as",
    "all",
    "more",
    "than",
    "then",
    "when",
    "what",
    "how",
    "about",
    "into",
    "over",
    "after",
    "only",
    "also",
    "any",
    "each",
    "other",
    "some",
    "there",
    "their",
    "they",
    "them",
    "these",
    "those",
    "has",
    "have",
    "but",
    "who",
    "which",
    "while",
    "because",
    "before",
    "between",
    "through",
    "during",
    "under",
    "again",
    "here",
    "why",
    "very",
    "just",
    "should",
    "now",
  ],
  id: [
    "yang",
    "dan",
    "di",
    "ini",
    "itu",
    "dengan",
    "untuk",
    "tidak",
    "dari",
    "pada",
    "adalah",
    "akan",
    "juga",
    "atau",
    "saya",
    "anda",
    "kami",
    "kita",
    "bisa",
    "ada",
    "lebih",
    "sudah",
    "belum",
    "hanya",
    "karena",
    "sebelum",
    "setelah",
    "antara",
    "tentang",
    "seperti",
    "jika",
    "maka",
    "namun",
    "tetapi",
    "semua",
    "setiap",
    "lain",
    "banyak",
  ],
  ms: [
    "yang",
    "dan",
    "di",
    "ini",
    "itu",
    "dengan",
    "untuk",
    "tidak",
    "dari",
    "pada",
    "adalah",
    "akan",
    "juga",
    "atau",
    "saya",
    "anda",
    "kami",
    "kita",
    "boleh",
    "ada",
    "lebih",
    "sudah",
    "belum",
    "hanya",
    "kerana",
    "sebelum",
    "selepas",
    "antara",
    "tentang",
    "seperti",
    "jika",
    "maka",
    "namun",
    "tetapi",
    "semua",
    "setiap",
    "lain",
    "banyak",
  ],
  de: [
    "der",
    "die",
    "und",
    "in",
    "den",
    "von",
    "zu",
    "mit",
    "sich",
    "des",
    "auf",
    "für",
    "ist",
    "im",
    "ein",
  ],
  fr: [
    "le",
    "de",
    "un",
    "et",
    "à",
    "il",
    "être",
    "en",
    "que",
    "pour",
    "dans",
    "qui",
    "sur",
    "plus",
    "pas",
  ],
  es: [
    "el",
    "de",
    "que",
    "y",
    "en",
    "un",
    "ser",
    "se",
    "no",
    "haber",
    "por",
    "con",
    "su",
    "para",
    "como",
  ],
  pt: ["de", "a", "o", "que", "e", "do", "da", "em", "um", "para", "é", "com", "não", "uma", "os"],
  nl: [
    "de",
    "het",
    "een",
    "van",
    "ik",
    "te",
    "dat",
    "die",
    "in",
    "een",
    "hij",
    "het",
    "niet",
    "zijn",
    "is",
  ],
  it: [
    "di",
    "e",
    "la",
    "per",
    "un",
    "in",
    "con",
    "del",
    "sono",
    "le",
    "si",
    "dei",
    "a",
    "da",
    "che",
  ],
};

const SCRIPTS: readonly (readonly [RegExp, string])[] = [
  [/[\u3040-\u30ff]/, "ja"],
  [/[\uac00-\ud7af]/, "ko"],
  [/[\u4e00-\u9fff]/, "zh"],
  [/[\u0400-\u04ff]/, "ru"],
  [/[\u0600-\u06ff]/, "ar"],
  [/[\u0e00-\u0e7f]/, "th"],
  [/[\u0900-\u097f]/, "hi"],
];

/** Primary subtag of a BCP 47 tag, lowercased ("pt-BR" -> "pt"). */
function primaryLanguage(tag: string | null | undefined): string | null {
  if (!tag) return null;
  const primary = tag.trim().toLowerCase().split(/[-_]/)[0];
  return primary && /^[a-z]{2,3}$/.test(primary) ? primary : null;
}

/**
 * Detects the page language from its declared tag and a bounded text
 * sample. Returns a primary subtag or null when unsure — unsure never
 * produces an offer.
 */
export function detectPageLanguage(declared: string | null, sample: string): string | null {
  const fromTag = primaryLanguage(declared);
  const text = sample.slice(0, 4000);
  for (const [pattern, language] of SCRIPTS) {
    const hits = text.match(new RegExp(pattern.source, "g"))?.length ?? 0;
    if (hits >= 8) return language;
  }
  const words = text.toLowerCase().match(/[a-zà-ÿ']+/g) ?? [];
  if (words.length < 12) return fromTag;
  let best: string | null = null;
  let bestScore = 0;
  let bestHits = 0;
  const scores = new Map<string, number>();
  for (const [language, stopwords] of Object.entries(STOPWORDS)) {
    const set = new Set(stopwords);
    const hits = words.filter((word) => set.has(word)).length;
    const score = hits / words.length;
    scores.set(language, score);
    if (score > bestScore) {
      bestScore = score;
      bestHits = hits;
      best = language;
    }
  }
  // Indonesian and Malay are near-twins; neither counts as the other's
  // runner-up when judging whether the lead is clear.
  const twin = best === "id" ? "ms" : best === "ms" ? "id" : null;
  const secondScore = Math.max(
    0,
    ...[...scores].filter(([language]) => language !== best && language !== twin).map(([, v]) => v),
  );
  // Indonesian and Malay share stopwords; the declared tag breaks the tie.
  if ((best === "id" || best === "ms") && (fromTag === "id" || fromTag === "ms")) return fromTag;
  if (bestScore >= 0.04) return best;
  // Label-heavy pages (test tools, dashboards) dilute stopwords with short
  // noun phrases, so a clear absolute lead at a lower ratio still counts.
  if (bestHits >= 8 && bestScore >= 0.02 && bestScore >= secondScore * 1.5) return best;
  return fromTag;
}

export interface TranslateOffer {
  from: string;
  to: string;
}

/**
 * The offer decision: only when offers are enabled, both languages are
 * known, they differ, and this origin was not dismissed before.
 */
export function translateOffer(input: {
  enabled: boolean;
  browserLanguage: string | null;
  pageLanguage: string | null;
  dismissedOrigins: ReadonlySet<string>;
  origin: string;
}): TranslateOffer | null {
  const to = primaryLanguage(input.browserLanguage);
  const from = primaryLanguage(input.pageLanguage);
  if (!input.enabled || !to || !from || to === from) return null;
  if (input.dismissedOrigins.has(input.origin)) return null;
  return { from, to };
}
