import { describe, expect, it } from "vitest";
import { acceleratorFrom, acceleratorKeys, heldModifiers, sameAccelerator } from "../accelerator";

describe("accelerators", () => {
  it("translates every modifier and names keys by their label", () => {
    expect(acceleratorKeys("CmdOrCtrl+Shift+T", true)).toEqual(["⇧", "⌘", "T"]);
    expect(acceleratorKeys("Cmd+Option+N", true)).toEqual(["⌥", "⌘", "N"]);
    expect(acceleratorKeys("Ctrl+Shift+Enter", false)).toEqual(["Ctrl", "Shift", "↵"]);
    expect(acceleratorKeys("Ctrl++", false)).toEqual(["Ctrl", "="]);
    expect(acceleratorKeys("Ctrl+Shift+Tab", true)).toEqual(["⌃", "⇧", "Tab"]);
    expect(acceleratorKeys("Ctrl+Alt+KeyK", true)).toEqual(["⌃", "⌥", "K"]);
    expect(acceleratorKeys("CmdOrCtrl+Shift+Space", false)).toEqual(["Ctrl", "Shift", "Space"]);
    expect(acceleratorKeys("", true)).toEqual([]);
  });

  it("spells letters by keycap, other keys by physical key, modifiers alone as nothing", () => {
    const press = (init: Partial<KeyboardEvent>) =>
      ({
        ctrlKey: false,
        altKey: false,
        shiftKey: false,
        metaKey: false,
        ...init,
      }) as KeyboardEvent;
    expect(acceleratorFrom(press({ code: "Space", altKey: true, metaKey: true }), true)).toBe(
      "Alt+Cmd+Space",
    );
    expect(
      acceleratorFrom(press({ code: "KeyK", key: "K", ctrlKey: true, shiftKey: true }), false),
    ).toBe("Ctrl+Shift+K");
    // AZERTY swaps A/Q and Z/W against the physical codes; the recorded
    // letter must be the one on the keycap, as native matching reads it.
    for (const [code, key, expected] of [
      ["KeyQ", "a", "Ctrl+A"],
      ["KeyA", "q", "Ctrl+Q"],
      ["KeyW", "z", "Ctrl+Z"],
      ["KeyZ", "w", "Ctrl+W"],
      ["KeyQ", "A", "Ctrl+Shift+A"],
    ] as const) {
      expect(
        acceleratorFrom(
          press({ code, key, ctrlKey: true, shiftKey: key === key.toUpperCase() }),
          false,
        ),
      ).toBe(expected);
    }
    // A letter key in another script, or one Option turned into another
    // character, keeps its physical code instead of inventing a letter.
    expect(acceleratorFrom(press({ code: "KeyA", key: "ф", ctrlKey: true }), false)).toBe(
      "Ctrl+KeyA",
    );
    expect(
      acceleratorFrom(press({ code: "KeyQ", key: "æ", metaKey: true, altKey: true }), true),
    ).toBe("Alt+Cmd+KeyQ");
    // The macOS launcher hotkey registers a physical Carbon key code, so
    // its recorder keeps the code even on AZERTY.
    expect(
      acceleratorFrom(press({ code: "KeyQ", key: "a", metaKey: true, shiftKey: true }), true, {
        physicalLetters: true,
      }),
    ).toBe("Shift+Cmd+KeyQ");
    expect(acceleratorFrom(press({ code: "MetaLeft", metaKey: true }), true)).toBeNull();
    expect(acceleratorFrom(press({ code: "KeyK", ctrlKey: true, keyCode: 229 }), false)).toBeNull();
    expect(
      acceleratorFrom(press({ code: "KeyK", metaKey: true, isComposing: true }), true),
    ).toBeNull();
    expect(heldModifiers(press({ metaKey: true, shiftKey: true }), true)).toEqual(["⇧", "⌘"]);
    expect(heldModifiers(press({ ctrlKey: true, altKey: true }), false)).toEqual(["Ctrl", "Alt"]);
    expect(heldModifiers(press({}), false)).toEqual([]);
  });

  it("compares spellings by the keys they name", () => {
    expect(sameAccelerator("Ctrl+Shift+KeyK", "CmdOrCtrl+Shift+K", false)).toBe(true);
    expect(sameAccelerator("Shift+Ctrl+Digit1", "Ctrl+Shift+1", false)).toBe(true);
    expect(sameAccelerator("Ctrl+BracketLeft", "Ctrl+[", false)).toBe(true);
    expect(sameAccelerator("CmdOrCtrl+T", "Cmd+T", true)).toBe(true);
    expect(sameAccelerator("CmdOrCtrl+T", "Ctrl+T", true)).toBe(false);
    expect(sameAccelerator("Ctrl+T", "Ctrl+Shift+T", false)).toBe(false);
    expect(sameAccelerator("", "Ctrl+T", false)).toBe(false);
  });
});
