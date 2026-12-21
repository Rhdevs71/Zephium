/** A key still belongs to the input method, including WebKit's legacy marker. */
export function isComposing(event: Pick<KeyboardEvent, "isComposing" | "keyCode">): boolean {
  return event.isComposing || event.keyCode === 229;
}

/** Whether Ctrl/Cmd+Z here is the browser's undo (reopen the closed tab)
 *  rather than a field's or editor's. Any editable target keeps its undo,
 *  as does a composition in progress and any other modifier chord. */
export function undoReopensTab(
  event: Pick<
    KeyboardEvent,
    "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey" | "isComposing" | "keyCode" | "target"
  >,
): boolean {
  if (event.key.toLowerCase() !== "z" || event.altKey || event.shiftKey) return false;
  if (event.ctrlKey === event.metaKey) return false;
  if (isComposing(event)) return false;
  const target = event.target;
  if (!(target instanceof Element)) return true;
  if (target.closest("input, textarea, select, [contenteditable]")) return false;
  return !(target instanceof HTMLElement && target.isContentEditable);
}
