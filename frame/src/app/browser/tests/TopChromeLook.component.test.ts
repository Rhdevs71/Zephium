import "$styles/global.css";
import { afterEach, expect, test, vi } from "vitest";
import { render } from "vitest-browser-svelte";
import { page } from "vitest/browser";
import type { SidebarNodeView } from "$shared/ipc/bindings";
import { emitNativeEvent } from "$shared/testing/native-events";
import { revision, spaceFixture, tabFixture } from "$shared/testing/fixtures";
import { preferences } from "$domain/preferences";
import { tabs } from "$domain/tabs";
import { surface } from "$domain/surface";
import { adoptMode } from "$session/sidebar-mode.svelte";
import Shell from "../Shell.svelte";

// Windows geometry: the strip must leave the caption buttons their room.
vi.mock("$shared/platform", () => ({ IS_MAC: false, IS_WINDOWS: true }));
vi.mock("../WorkWorkspace.svelte", async () => await import("./StageStub.svelte"));

const native = vi.hoisted(() => ({ settings: {} as Record<string, string> }));
vi.mock("$shared/ipc/bindings", async () => {
  const { mockBindings } = await import("$shared/testing/bindings");
  return mockBindings({
    pagePermissionCardHost: async () => {},
    chromeModal: async () => {},
    runCommand: async (id) => {
      emitNativeEvent("uiCommand", id);
      return { accepted: true, operation_id: null };
    },
    tabsBootstrap: async () => {},
    sidebarSetHidden: async () => {},
    settingGet: async (key) => native.settings[key] ?? null,
    settingSet: async (key, value) => {
      native.settings[key] = value;
      emitNativeEvent("uiCommand", `preference.${key}=${value}`);
      return { accepted: true, operation_id: null };
    },
  });
});

afterEach(async () => {
  await preferences.set("ui.tab-layout", "sidebar");
  preferences.dispose();
  surface.dispose();
  tabs.dispose();
  vi.clearAllMocks();
});

const titles = [
  "Brave Shields: how the tracker blocking actually works",
  "rust programming language at DuckDuckGo",
  "Raycast - Your shortcut to everything",
  "X. It's what's happening / X",
  "Agentic Infrastructure - Vercel",
  "GitHub Actions workflow runs and re-runs",
  "YouTube",
  "Spotify - Web Player: Music for everyone",
  "Hacker News",
  "MDN Web Docs: CSS flex layout guide",
  "New Tab",
  "Settings",
];

let shellRevision = 70;
async function openShell(count: number, active = 4) {
  await preferences.init();
  await surface.init();
  await tabs.init();
  const all = Array.from({ length: count }, (_, index) =>
    tabFixture({
      id: `t${index}`,
      title: titles[index] ?? `Tab number ${index + 1} with a long readable title`,
      url: `https://example${index}.com/`,
    }),
  );
  const nodes: SidebarNodeView[] = all.map((tab) => ({
    id: tab.id,
    parent_id: null,
    section: "today",
    kind: { type: "tab", tab_id: tab.id },
  }));
  emitNativeEvent("itemsChanged", {
    projection_revision: revision(shellRevision++),
    profile: null,
    spaces: [spaceFixture("space-1", "Personal")],
    active_space_id: "space-1",
    nodes,
    tabs: all,
    active: all[active]?.id ?? all[0]!.id,
    split_group: null,
  });
  await preferences.set("ui.tab-layout", "top");
  return render(Shell);
}

function emitCount(count: number, rev: number) {
  const all = Array.from({ length: count }, (_, index) =>
    tabFixture({
      id: `t${index}`,
      title: titles[index] ?? `Tab number ${index + 1} with a long readable title`,
      url: `https://example${index}.com/`,
    }),
  );
  emitNativeEvent("itemsChanged", {
    projection_revision: revision(rev),
    profile: null,
    spaces: [spaceFixture("space-1", "Personal")],
    active_space_id: "space-1",
    nodes: all.map((tab) => ({
      id: tab.id,
      parent_id: null,
      section: "today",
      kind: { type: "tab", tab_id: tab.id },
    })),
    tabs: all,
    active: all.at(-1)!.id,
    split_group: null,
  });
}

test("tabs keep normal width until the strip is full, then shrink evenly", async () => {
  await page.viewport(1280, 800);
  document.documentElement.dataset.theme = "light";
  const screen = await openShell(3, 2);
  const widths = () =>
    [...screen.container.querySelectorAll<HTMLElement>(".browse-tab")].map(
      (row) => row.getBoundingClientRect().width,
    );
  // Before full: normal width, no premature shrink.
  await expect.poll(() => widths().length).toBe(3);
  for (const width of widths()) expect(width).toBeGreaterThanOrEqual(238);
  await page.screenshot({ path: "../../../../../target/top-tabs-3.png" });

  // Past full: every inactive tab shrinks evenly, active stays readable.
  emitCount(8, shellRevision++);
  await expect.poll(() => widths().length).toBe(8);
  await expect.poll(() => Math.max(...widths())).toBeLessThan(200);
  const inactive = widths().slice(0, -1);
  expect(Math.max(...inactive) - Math.min(...inactive)).toBeLessThanOrEqual(3);
  expect(widths().at(-1)!).toBeGreaterThanOrEqual(118);
  await page.screenshot({ path: "../../../../../target/top-tabs-8.png" });

  emitCount(15, shellRevision++);
  await expect.poll(() => widths().length).toBe(15);
  await expect.poll(() => Math.min(...widths())).toBeGreaterThanOrEqual(55);
  expect(Math.max(...widths().slice(0, -1))).toBeLessThan(96);
  const activeLabel = screen.container.querySelector<HTMLElement>(
    '[data-selected="true"] .tab-label',
  )!;
  expect(activeLabel.getBoundingClientRect().width).toBeGreaterThan(40);
  expect(getComputedStyle(activeLabel).display).not.toBe("none");
  await page.screenshot({ path: "../../../../../target/top-tabs-15.png" });

  // Past the floor the strip scrolls; plus and Space stay in place.
  emitCount(25, shellRevision++);
  await expect.poll(() => widths().length).toBe(25);
  const scroller = screen.container.querySelector<HTMLElement>(".tab-scroller")!;
  await expect.poll(() => scroller.scrollWidth).toBeGreaterThan(scroller.clientWidth);
  const plus = screen.container.querySelector<HTMLElement>(".top-new-tab")!;
  expect(plus.getBoundingClientRect().right).toBeLessThanOrEqual(1280 - 146);
  const chip = screen.container.querySelector<HTMLElement>(".space-chip")!;
  expect(chip.getBoundingClientRect().right).toBeLessThanOrEqual(1280 - 146 + 1);
  await page.screenshot({ path: "../../../../../target/top-tabs-25.png" });

  await page.viewport(760, 800);
  await page.screenshot({ path: "../../../../../target/top-tabs-25-narrow.png" });
});

test("the top strip with many tabs, then narrow, then Settings and back", async () => {
  await page.viewport(1280, 800);
  document.documentElement.dataset.theme = "light";
  const screen = await openShell(12);
  const strip = screen.container.querySelector<HTMLElement>(".top-chrome")!;
  expect(strip).not.toBeNull();
  expect(screen.container.querySelectorAll("[data-basunanda-address]")).toHaveLength(1);
  expect(screen.container.querySelector(".browser-sidebar")).toBeNull();

  const rows = [...screen.container.querySelectorAll<HTMLElement>(".browse-tab")];
  expect(rows).toHaveLength(12);
  const widths = rows.map((row) => row.getBoundingClientRect().width);
  // Every tab inside the Brave band, shrinking evenly.
  for (const width of widths) {
    expect(width).toBeGreaterThanOrEqual(55);
    expect(width).toBeLessThanOrEqual(241);
  }
  // The plus sits right after the last tab; the Space chip ends before
  // the Windows caption reserve.
  const plus = screen.container.querySelector<HTMLElement>(".top-new-tab")!;
  const last = rows.at(-1)!.getBoundingClientRect();
  expect(plus.getBoundingClientRect().left - last.right).toBeLessThan(16);
  const chip = screen.container.querySelector<HTMLElement>(".space-chip")!;
  expect(chip.getBoundingClientRect().right).toBeLessThanOrEqual(1280 - 146 + 1);
  await page.screenshot({ path: "../../../../../target/top-tabs-many.png" });

  await page.viewport(760, 800);
  await expect
    .poll(() =>
      [...screen.container.querySelectorAll<HTMLElement>(".browse-tab")].every(
        (row) => row.getBoundingClientRect().width >= 55,
      ),
    )
    .toBe(true);
  await page.screenshot({ path: "../../../../../target/top-tabs-narrow.png" });

  await page.viewport(1280, 800);
  emitNativeEvent("uiCommand", "browser.settings");
  await expect.poll(() => screen.container.querySelector(".top-settings-nav") !== null).toBe(true);
  expect(screen.container.querySelector(".top-chrome")).not.toBeNull();
  expect(screen.container.querySelectorAll("[data-basunanda-address]")).toHaveLength(1);
  await page.screenshot({ path: "../../../../../target/top-settings.png" });

  // Back to the sidebar: one address again, column restored.
  await preferences.set("ui.tab-layout", "sidebar");
  emitNativeEvent("browserReturn", {
    projection_revision: revision(shellRevision++),
    profile: null,
    spaces: [spaceFixture("space-1", "Personal")],
    active_space_id: "space-1",
    nodes: [],
    tabs: [tabFixture({ id: "t4", title: titles[4] })],
    active: "t4",
    split_group: null,
  });
  await expect.poll(() => screen.container.querySelector(".browser-sidebar") !== null).toBe(true);
  expect(screen.container.querySelector(".top-chrome")).toBeNull();
  expect(screen.container.querySelectorAll("[data-basunanda-address]")).toHaveLength(1);
  await page.screenshot({ path: "../../../../../target/sidebar-return.png" });
});

test("the new tab page under the strip keeps one address", async () => {
  await page.viewport(1280, 800);
  // Cream seed ground like the live report (Everforest light): toolbar
  // glyphs and the placeholder must stay readable on it.
  const root = document.documentElement;
  root.dataset.theme = "light";
  root.setAttribute("data-palette", "");
  root.style.setProperty("--seed-light-bg", "#fdf6e3");
  root.style.setProperty("--seed-light-fg", "#5c6a72");
  root.style.setProperty("--seed-light-accent", "#8da101");
  root.style.setProperty("--seed-light-on-accent", "#ffffff");
  const screen = await openShell(3, 2);
  emitNativeEvent("itemsChanged", {
    projection_revision: revision(shellRevision++),
    profile: null,
    spaces: [spaceFixture("space-1", "Personal")],
    active_space_id: "space-1",
    nodes: [{ id: "t2", parent_id: null, section: "today", kind: { type: "tab", tab_id: "t2" } }],
    tabs: [tabFixture({ id: "t2", title: "New Tab", url: "" })],
    active: "t2",
    split_group: null,
  });
  await expect
    .poll(() => screen.container.querySelector("[data-basunanda-new-tab]") !== null)
    .toBe(true);
  expect(screen.container.querySelectorAll("[data-basunanda-address]")).toHaveLength(1);
  // One address input on screen in total: the NTP hangs no second
  // search field under a toolbar that already carries the address.
  const inputs = [...screen.container.querySelectorAll("input")].filter(
    (input) => input.offsetParent !== null,
  );
  expect(inputs).toHaveLength(1);
  // No empty shell either: the notch, its drag band and rim are gone,
  // not just the field inside them.
  expect(screen.container.querySelector("[data-basunanda-new-tab] .field")).toBeNull();
  expect(screen.container.querySelector("[data-basunanda-new-tab] .drag")).toBeNull();
  expect(screen.container.querySelector("[data-basunanda-new-tab] .rim")).toBeNull();
  await page.screenshot({ path: "../../../../../target/top-newtab.png" });

  // No sidebar-layout glyph among the actions; the puzzle opens the
  // real extensions panel (manage destination included).
  const actions = screen.container.querySelector(".top-actions")!;
  expect(actions.querySelector('[aria-label="Sidebar tabs"]')).toBeNull();
  const puzzle = actions.querySelector<HTMLButtonElement>('[aria-label="Extensions"]')!;
  expect(puzzle).not.toBeNull();
  puzzle.click();
  await expect.poll(() => puzzle.getAttribute("aria-expanded")).toBe("true");
  await page.screenshot({ path: "../../../../../target/top-extensions-panel.png" });
  puzzle.click();
  await expect.poll(() => puzzle.getAttribute("aria-expanded")).toBe("false");

  // Dark ground: same strip, glyphs still read.
  root.dataset.theme = "dark";
  root.style.setProperty("--seed-dark-bg", "#2d353b");
  root.style.setProperty("--seed-dark-fg", "#d3c6aa");
  root.style.setProperty("--seed-dark-accent", "#a7c080");
  root.style.setProperty("--seed-dark-on-accent", "#2d353b");
  await page.screenshot({ path: "../../../../../target/top-newtab-dark.png" });
  root.dataset.theme = "light";

  // Sidebar always shown: its address is the one input, NTP adds none.
  await preferences.set("ui.tab-layout", "sidebar");
  await expect.poll(() => screen.container.querySelector(".browser-sidebar") !== null).toBe(true);
  await expect
    .poll(
      () =>
        [...screen.container.querySelectorAll("input")].filter(
          (input) => input.offsetParent !== null,
        ).length,
    )
    .toBe(1);
  await page.screenshot({ path: "../../../../../target/sidebar-newtab.png" });

  expect(screen.container.querySelector("[data-basunanda-new-tab] .field")).toBeNull();

  // Compact rail: its address is screen-reader-only, so the NTP field
  // and its notch return together, never an empty shell.
  adoptMode("compact");
  await expect
    .poll(() => screen.container.querySelector("[data-basunanda-new-tab] .field") !== null)
    .toBe(true);
  expect(screen.container.querySelector("[data-basunanda-new-tab] .drag")).not.toBeNull();
  await page.screenshot({ path: "../../../../../target/sidebar-compact-newtab.png" });
  root.dataset.theme = "dark";
  await page.screenshot({ path: "../../../../../target/sidebar-compact-newtab-dark.png" });
  root.dataset.theme = "light";
  adoptMode("default");
});
