import { expect, test } from "vitest";
import { undoReopensTab } from "../keyboard";

const chord = (target: EventTarget | null, extra: Partial<KeyboardEvent> = {}) =>
  ({
    key: "z",
    ctrlKey: true,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    isComposing: false,
    keyCode: 90,
    target,
    ...extra,
  }) as KeyboardEvent;

test("undo reopens a tab only where no field or editor owns it", () => {
  const plain = document.createElement("div");
  const field = document.createElement("input");
  const area = document.createElement("textarea");
  const editor = document.createElement("div");
  editor.contentEditable = "true";
  const inside = document.createElement("span");
  editor.append(inside);

  expect(undoReopensTab(chord(plain))).toBe(true);
  expect(undoReopensTab(chord(null))).toBe(true);
  expect(undoReopensTab(chord(field))).toBe(false);
  expect(undoReopensTab(chord(area))).toBe(false);
  expect(undoReopensTab(chord(editor))).toBe(false);
  expect(undoReopensTab(chord(inside))).toBe(false);
  expect(undoReopensTab(chord(plain, { metaKey: true, ctrlKey: false }))).toBe(true);
  expect(undoReopensTab(chord(plain, { shiftKey: true }))).toBe(false);
  expect(undoReopensTab(chord(plain, { altKey: true }))).toBe(false);
  expect(undoReopensTab(chord(plain, { isComposing: true }))).toBe(false);
  expect(undoReopensTab(chord(plain, { key: "y" }))).toBe(false);
});
