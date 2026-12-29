import { describe, expect, it } from "vitest";
import {
  ACCENT_PRESETS,
  contrastOf,
  decodeShare,
  encodeShare,
  isDefaultTheme,
  onAccent,
  parseTheme,
  preset,
  presets,
  resolveTheme,
  serializeTheme,
} from "../palette";

const nord = resolveTheme("nord", "").spec;

describe("theme storage", () => {
  it("names every preset once, Basunanda first", () => {
    expect(presets[0]!.id).toBe("basunanda");
    expect(new Set(presets.map((entry) => entry.id)).size).toBe(presets.length);
  });

  it("round-trips a custom theme and refuses anything core would refuse", () => {
    expect(parseTheme(serializeTheme(nord))).toEqual(nord);
    const text = serializeTheme(nord);
    for (const invalid of [
      text.replace("#eceff4", "#ECEFF4"),
      text.replace("#eceff4", "#eceff"),
      text.replace(/}$/, ',"contrast":50}'),
      text.replace('"from":"nord"', '"from":"custom"'),
      text.replace("}", ',"css":"x"}'),
      "[]",
      "",
      text + " ".repeat(400),
    ])
      expect(parseTheme(invalid)).toBeNull();
  });

  it("takes a null origin as no origin, as core does", () => {
    const nulled = JSON.stringify({ light: nord.light, dark: nord.dark, from: null });
    expect(parseTheme(nulled)).toEqual({ light: nord.light, dark: nord.dark });
    expect(parseTheme(nulled.replace("null", '"custom"'))).toBeNull();
  });

  it("rejects a non-string origin other than null", () => {
    for (const from of [false, 0, [], {}]) {
      expect(parseTheme(JSON.stringify({ light: nord.light, dark: nord.dark, from }))).toBeNull();
    }
  });

  it("resolves a broken or unknown choice to Basunanda", () => {
    expect(resolveTheme("custom", "{").id).toBe("basunanda");
    expect(resolveTheme("monokai", "").id).toBe("basunanda");
    expect(resolveTheme("custom", serializeTheme(nord))).toMatchObject({ custom: true });
  });

  it("never leaves the interface unthemed, as core resolves it", () => {
    const basunanda = serializeTheme({
      light: preset("grafit")!.light,
      dark: preset("grafit")!.dark,
    });
    expect(isDefaultTheme("basunanda", "", 50, false)).toBe(false);
    expect(isDefaultTheme("grafit", "", 70, false)).toBe(false);
    expect(isDefaultTheme("grafit", "", 50, true)).toBe(false);
    expect(isDefaultTheme("nord", "", 50, false)).toBe(false);
    expect(isDefaultTheme("monokai", "", 70, false)).toBe(false);
    expect(isDefaultTheme("custom", basunanda, 50, false)).toBe(false);
    expect(isDefaultTheme("custom", "{", 70, false)).toBe(false);
  });

  it("shares a theme as one pasteable string", () => {
    const shared = encodeShare({ spec: nord, contrast: 64 });
    expect(shared).toMatch(/^basunanda-theme:v1:[A-Za-z0-9_-]+$/);
    expect(decodeShare(`  ${shared}\n`)).toEqual({ spec: nord, contrast: 64 });
    const share = (body: string) => `zephium-theme:v1:${btoa(body)}`;
    expect(decodeShare(share(serializeTheme(nord)))).toBeNull();
    for (const contrast of ["101", "6.5", '"50"'])
      expect(
        decodeShare(share(serializeTheme(nord).replace(/}$/, `,"contrast":${contrast}}`))),
      ).toBeNull();
    for (const invalid of ["", "zephium-theme:v1:", "basunanda-theme:v2:abc", shared + "!"])
      expect(decodeShare(invalid)).toBeNull();
    expect(decodeShare(`zephium-theme:v1:${btoa('{"light":1}')}`)).toBeNull();
  });

  it("reads a stored contrast strictly", () => {
    expect(contrastOf("0")).toBe(0);
    expect(contrastOf("100")).toBe(100);
    for (const text of ["", "101", "050", "5.5", "-1"]) expect(contrastOf(text)).toBe(50);
  });

  it("offers quick accents as storable light and dark pairs", () => {
    expect(new Set(ACCENT_PRESETS.map((entry) => entry.id)).size).toBe(ACCENT_PRESETS.length);
    for (const entry of ACCENT_PRESETS) {
      const spec = {
        light: { ...nord.light, accent: entry.light },
        dark: { ...nord.dark, accent: entry.dark },
      };
      expect(parseTheme(serializeTheme(spec))).toEqual(spec);
    }
    // Basunanda is the default theme's own accent, so it undoes a quick pick.
    expect(ACCENT_PRESETS[0]).toEqual({
      id: "basunanda",
      light: preset("basunanda")!.light.accent,
      dark: preset("basunanda")!.dark.accent,
    });
  });

  it("sets ink on an accent that reads against it", () => {
    expect(onAccent("#0969da")).toBe("#ffffff");
    expect(onAccent(preset("nord")!.dark.accent)).not.toBe("#ffffff");
    // Every preset accent, both modes, carries small text at 4.5:1 or
    // better with the ink chosen for it.
    const luminance = (hex: string) => {
      const channels = [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255);
      const [r, g, b] = channels.map((c) =>
        c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4,
      );
      return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
    };
    const contrast = (a: string, b: string) => {
      const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
      return (hi! + 0.05) / (lo! + 0.05);
    };
    for (const entry of presets)
      for (const mode of ["light", "dark"] as const)
        expect(contrast(entry[mode].accent, onAccent(entry[mode].accent))).toBeGreaterThanOrEqual(
          4.5,
        );
  });
});
