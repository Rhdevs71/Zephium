import { acceleratorKeys } from "$shared/lib/accelerator";

/** What the keyboard is holding right now, as far as a key event reports.
 *  `codes` are physical positions; `letters` are the ASCII letters on the
 *  keycaps being held, which differ from the codes on layouts such as
 *  AZERTY. */
export type Held = {
  meta: boolean;
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  codes: ReadonlySet<string>;
  letters: ReadonlySet<string>;
};

export const NOTHING_HELD: Held = {
  meta: false,
  ctrl: false,
  alt: false,
  shift: false,
  codes: new Set(),
  letters: new Set(),
};

/** For each part of an accelerator such as `CmdOrCtrl+Shift+Space`, whether
 *  that key is down, so each keycap can light as it is pressed. Letter parts
 *  match the keycap letter, as shortcut matching does, unless
 *  `physicalLetters` names the macOS launcher hotkey's physical key code. */
export function heldParts(
  accelerator: string,
  held: Held,
  mac: boolean,
  options?: { physicalLetters?: boolean },
): boolean[] {
  const codes = new Set([...held.codes].flatMap((code) => acceleratorKeys(code, mac)));
  return acceleratorKeys(accelerator, mac).map((part) => {
    switch (part) {
      case "⌘":
      case "Win":
        return held.meta;
      case "⌃":
      case "Ctrl":
        return held.ctrl;
      case "⌥":
      case "Alt":
        return held.alt;
      case "⇧":
      case "Shift":
        return held.shift;
      default:
        if (/^[A-Z]$/u.test(part) && !options?.physicalLetters && held.letters.size > 0)
          return held.letters.has(part);
        return codes.has(part);
    }
  });
}

export function heldFrom(event: KeyboardEvent, previous: Held): Held {
  const codes = new Set(previous.codes);
  const letters = new Set(previous.letters);
  const letter = /^[A-Za-z]$/u.test(event.key) ? event.key.toUpperCase() : null;
  if (event.type === "keydown") {
    codes.add(event.code);
    if (letter !== null) letters.add(letter);
  } else {
    codes.delete(event.code);
    if (letter !== null) letters.delete(letter);
  }
  return {
    meta: event.metaKey,
    ctrl: event.ctrlKey,
    alt: event.altKey,
    shift: event.shiftKey,
    codes,
    letters,
  };
}
