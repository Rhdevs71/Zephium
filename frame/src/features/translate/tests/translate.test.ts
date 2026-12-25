import { describe, expect, it } from "vitest";
import { detectPageLanguage, translateOffer } from "../lib/detect";
import { boundSegments, translateSegments } from "../lib/provider";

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
  it("detects label-heavy English without a declared tag", () => {
    // Test-tool pages are mostly short noun phrases; stopwords dilute
    // below the prose ratio but still lead clearly in absolute terms.
    const labels =
      "Cosmetic filtering Banner advertisements Pop-up windows Video advertisements " +
      "Social widgets Tracking scripts Analytics trackers Error tracking " +
      "Fingerprinting scripts Cryptomining scripts Push notifications Cookie banners " +
      "Newsletter popups Sponsored content Native advertising Sidebar widgets " +
      "Header banners Footer banners Interstitial screens Autoplay media ";
    const sample =
      "Adblock test results Your score and protection summary " +
      labels.repeat(8) +
      "If ads are still visible your blocker is not working when you reload " +
      "this page and check the settings for more filters";
    expect(detectPageLanguage(null, sample)).toBe("en");
  });
  it("does not pull label-heavy Indonesian toward English", () => {
    const labels =
      "Penyaringan kosmetik Iklan spanduk Jendela pop-up Iklan video Widget sosial " +
      "Skrip pelacak Pelacak analitik Pelacakan kesalahan Skrip sidik jari " +
      "Skrip penambangan kripto Notifikasi dorong Spanduk kue Buletin pop-up " +
      "Konten bersponsor Iklan asli Widget bilah samping Spanduk tajuk Spanduk kaki " +
      "Layar perantara Media putar otomatis ";
    const sample =
      "Hasil pengujian pemblokir iklan Skor anda dan ringkasan perlindungan " +
      labels.repeat(8) +
      "Jika iklan masih terlihat pemblokir anda tidak bekerja saat anda memuat " +
      "ulang halaman ini dan memeriksa pengaturan untuk filter lainnya";
    expect(detectPageLanguage(null, sample)).toBe("id");
  });
  it("accepts the og:locale declared form", () => {
    expect(detectPageLanguage("en_US", "Adblock test")).toBe("en");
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
  it("refuses without consent before asking the host", async () => {
    let called = false;
    await expect(
      translateSegments({
        consent: false,
        segments: [{ id: 0, text: "Hello" }],
        from: "en",
        to: "id",
        invokeImpl: async () => {
          called = true;
          throw new Error("unreachable");
        },
      }),
    ).rejects.toThrow("consent");
    expect(called).toBe(false);
  });
  it("translates through the host command with consent and bounds segments", async () => {
    const results = await translateSegments({
      consent: true,
      segments: [{ id: 0, text: "Hello" }],
      from: "en",
      to: "id",
      invokeImpl: async () => [{ id: 0, text: "Halo" }],
    });
    expect(results.get(0)).toBe("Halo");
    const many = Array.from({ length: 500 }, (_, id) => ({ id, text: "x".repeat(100) }));
    expect(boundSegments(many).length).toBeLessThanOrEqual(200);
  });
  it("surfaces a host/provider failure instead of a partial claim", async () => {
    await expect(
      translateSegments({
        consent: true,
        segments: [{ id: 0, text: "Hello" }],
        from: "en",
        to: "id",
        invokeImpl: async () => null,
      }),
    ).rejects.toThrow("unavailable");
  });
});
