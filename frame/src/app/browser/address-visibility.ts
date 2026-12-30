export interface AddressLayout {
  top: boolean;
  sidebarMode: string;
  sidebarHidden: boolean;
  behavior: string;
  shellMode: string;
}

/** The chrome address is painted only in the top toolbar or an expanded
    sidebar resting in view. Compact keeps its field screen-reader-only,
    and auto-hide, hover, hidden, app-full and fullscreen put the column
    away, so those layouts need the new tab field instead. Address
    position and chrome layout move the expanded field, never hide it. */
function chromeAddressVisible(layout: AddressLayout): boolean {
  if (layout.top) return true;
  if (layout.shellMode === "app-full") return false;
  if (layout.sidebarHidden || layout.sidebarMode !== "default") return false;
  return layout.behavior === "always";
}

export const newTabSearchShown = (layout: AddressLayout): boolean => !chromeAddressVisible(layout);
