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
import Shell from "../Shell.svelte";

// Windows geometry: the strip must leave the caption buttons their room.
vi.mock("$shared/platform", () => ({ IS_MAC: false, IS_WINDOWS: true }));
vi.mock("../WorkWorkspace.svelte", async () => await import("./StageStub.svelte"));

const native = vi.hoisted(() => ({ settings: {} as Record<string, string> }));
vi.mock("$shared/ipc/bindings", async () => {
  const { mockBindings } = await import("$shared/testing/bindings");
  return mockBindings({
    pagePermissionCardHost: async () => {},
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

async function openShell(count: number, active = 4) {
  await preferences.init();
  await surface.init();
  await tabs.init();
  const all = titles
    .slice(0, count)
    .map((title, index) =>
      tabFixture({ id: `t${index}`, title, url: `https://example${index}.com/` }),
    );
  const nodes: SidebarNodeView[] = all.map((tab) => ({
    id: tab.id,
    parent_id: null,
    section: "today",
    kind: { type: "tab", tab_id: tab.id },
  }));
  emitNativeEvent("itemsChanged", {
    projection_revision: revision(70),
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
    expect(width).toBeGreaterThanOrEqual(123);
    expect(width).toBeLessThanOrEqual(241);
  }
  expect(Math.max(...widths) - Math.min(...widths)).toBeLessThanOrEqual(2);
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
        (row) => row.getBoundingClientRect().width >= 123,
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
    projection_revision: revision(71),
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
  document.documentElement.dataset.theme = "dark";
  const screen = await openShell(3, 2);
  emitNativeEvent("itemsChanged", {
    projection_revision: revision(72),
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
  await page.screenshot({ path: "../../../../../target/top-newtab.png" });
});
