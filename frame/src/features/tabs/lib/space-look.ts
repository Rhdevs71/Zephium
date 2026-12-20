import type { SpaceLookInputV1 } from "$shared/ipc/bindings";

export { SPACE_SYMBOLS, emojiOf, firstGrapheme } from "$shared/lib/icon-look";
/** Avatar hues, shared with profiles. */
export const SPACE_COLORS = 10;

/** A new space wears nothing: no icon, no hue, the window's own theme. */
export const FRESH_LOOK: SpaceLookInputV1 = { icon: null, color: 0, theme: null };
