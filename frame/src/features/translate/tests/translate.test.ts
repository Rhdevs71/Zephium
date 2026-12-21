import { describe, expect, it } from "vitest";
import { detectPageLanguage, translateOffer } from "../lib/detect";
import { batchSegments, translateSegments } from "../lib/provider";

const ENGLISH =
  "The quick brown fox and the dog are in the house with you and this is for the people of the town";
const INDONESIAN =
  "Yang ini adalah untuk kamu dan saya dengan tidak ada yang dari pada itu juga akan di sini";

describe("detectPageLanguage", () => {
  it("detects English and Indonesian from text", () => {
    expect(detectPageLanguage(null, ENGLISH)).toBe("en");
    expect(detectPageLanguage(null, INDONESIAN)).toBe("id");
  });
  it("declared tag breaks the id/ms tie and wins when unsure", () => {
    expect(detectPageLanguage("ms", INDONESIAN)).toBe("ms");
    expect(detectPageLanguage("fr", "Bonjour")).toBe("fr");
    expect(detectPageLanguage(null, "Bonjour")).toBeNull();
  });
  it("detects scripts", () => {
    expect(detectPageLanguage(null, "これはテストですこれはテストです")).toBe("ja");
  });
});

describe("translateOffer", () => {
  const base = {
    enabled: true,
    browserLanguage: "id",
    pageLanguage: "en",
    dismissedOrigins: new Set<string>(),
    origin: "https://example.com",
  };
  it("offers when languages differ", () => {
    expect(translateOffer(base)).toEqual({ from: "en", to: "id" });
  });
  it("never offers same language, disabled, or dismissed origin", () => {
    expect(translateOffer({ ...base, pageLanguage: "id" })).toBeNull();
    expect(translateOffer({ ...base, enabled: false })).toBeNull();
    expect(
      translateOffer({ ...base, dismissedOrigins: new Set(["https://example.com"]) }),
    ).toBeNull();
  });
});

describe("provider consent and bounds", () => {
  it("refuses without consent before any fetch", async () => {
    let called = false;
    await expect(
      translateSegments({
        consent: false,
        segments: [{ id: 0, text: "Hello" }],
        from: "en",
        to: "id",
        fetchImpl: async () => {
          called = true;
          throw new Error("unreachable");
        },
      }),
    ).rejects.toThrow("consent");
    expect(called).toBe(false);
  });
  it("translates with consent and bounds batches", async () => {
    const results = await translateSegments({
      consent: true,
      segments: [{ id: 0, text: "Hello" }],
      from: "en",
      to: "id",
      fetchImpl: async () => ({
        ok: true,
        json: async () => ({ responseData: { translatedText: "Halo" } }),
      }),
    });
    expect(results.get(0)).toBe("Halo");
    const many = Array.from({ length: 500 }, (_, id) => ({ id, text: "x".repeat(100) }));
    const total = batchSegments(many).flat().length;
    expect(total).toBeLessThanOrEqual(200);
  });
});
