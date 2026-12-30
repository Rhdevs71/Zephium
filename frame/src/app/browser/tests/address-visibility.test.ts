import { describe, expect, it } from "vitest";
import { newTabSearchShown } from "../address-visibility";

const base = {
  top: false,
  sidebarMode: "default",
  sidebarHidden: false,
  behavior: "always",
  shellMode: "browser",
};

describe("new tab address invariant", () => {
  it.each([
    ["top toolbar", { top: true }, false],
    ["sidebar always expanded", {}, false],
    ["sidebar compact", { sidebarMode: "compact" }, true],
    ["sidebar hidden mode", { sidebarMode: "hidden", sidebarHidden: true }, true],
    ["auto-hide", { behavior: "auto-hide", sidebarMode: "hidden", sidebarHidden: true }, true],
    ["hover rail", { behavior: "hover", sidebarMode: "compact" }, true],
    ["hidden behavior", { behavior: "hidden", sidebarMode: "hidden", sidebarHidden: true }, true],
    ["app-full", { shellMode: "app-full", sidebarMode: "hidden", sidebarHidden: true }, true],
    ["fullscreen hidden", { sidebarHidden: true }, true],
  ])("%s", (_name, patch, shown) => {
    expect(newTabSearchShown({ ...base, ...patch })).toBe(shown);
  });
});
