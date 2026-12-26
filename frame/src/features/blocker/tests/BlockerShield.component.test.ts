import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { render } from "vitest-browser-svelte";
import "$styles/global.css";
import "$shared/ui/Menu/surface.css";
import type { BlockerStatusView } from "$shared/ipc/bindings";
import BlockerShieldHost from "./BlockerShieldHost.svelte";

const native = vi.hoisted(() => ({
  refresh: vi.fn(async () => {}),
  setSiteMode: vi.fn(async (_mode: string | null) => true),
  setMode: vi.fn(async (_mode: string) => ({
    state: "processed",
    disposition: { outcome: "applied" },
  })),
  changeSite: vi.fn(async (..._args: unknown[]) => ({
    state: "processed",
    disposition: { outcome: "applied" },
  })),
  hide: vi.fn(async (..._args: unknown[]) => true),
  hidingActive: vi.fn(() => false),
  stats: vi.fn(async () => ({
    status: "ok" as const,
    data: { today: 12345, last7Days: 0, days: [] },
  })),
  status: null as unknown as BlockerStatusView,
}));
vi.mock("$domain/blocker", async (original) => ({
  ...(await original<typeof import("$domain/blocker")>()),
  blocker: { status: () => native.status, refresh: native.refresh, setMode: native.setMode },
  blockerSites: { setSiteMode: native.setSiteMode, changeSite: native.changeSite },
  hiding: { start: native.hide, isActive: native.hidingActive },
}));
vi.mock("$shared/ipc/bindings", async () => {
  const { mockBindings } = await import("$shared/testing/bindings");
  return mockBindings({ blockerStats: native.stats });
});

const CONTEXT = { profile: "profile", tab: "tab", site: "meet.example", revision: "1" };

function blocking(
  over: Record<string, unknown> = {},
  site: Record<string, unknown> = {},
): BlockerStatusView {
  return {
    protection: "active",
    applied_enabled: true,
    desired_enabled: true,
    desired_mode: "standard",
    applied_mode: "standard",
    can_enable: true,
    preference: "authoritative",
    site: {
      context: CONTEXT,
      paused: false,
      global_mode: "standard",
      mode_override: null,
      effective_mode: "standard",
      private_session: false,
      ready: true,
      busy: false,
      hides: [],
      ...site,
    },
    ...over,
  } as unknown as BlockerStatusView;
}

beforeEach(() => {
  native.status = blocking();
});
afterEach(() => vi.clearAllMocks());

const followOf = (screen: Awaited<ReturnType<typeof render>>) =>
  screen.getByRole("radio", { name: /Follow global/u });

const shield = (props: { open: boolean; headed?: boolean }) => render(BlockerShieldHost, props);

test("closed, it reads nothing and draws no controls, only the row that is the page's", async () => {
  const screen = await shield({ open: false });
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(native.refresh).not.toHaveBeenCalled();
  await expect.element(screen.getByRole("radio")).not.toBeInTheDocument();
  await expect.element(screen.getByText("Block on this site")).toBeVisible();
});

test("opening reads the standing, and it reads again at every opening", async () => {
  const screen = await shield({ open: true });
  await expect.element(followOf(screen)).toBeVisible();
  expect(native.refresh).toHaveBeenCalledTimes(1);
  await screen.rerender({ open: false });
  await screen.rerender({ open: true });
  await expect.poll(() => native.refresh.mock.calls.length).toBe(2);
});

test("the site follows the global mode until an override is picked", async () => {
  const screen = await shield({ open: true });
  await expect.element(followOf(screen)).toHaveAttribute("aria-checked", "true");
  expect(screen.container.querySelector(".head .name")!.textContent).toBe("Block on this site");
  expect(native.stats).not.toHaveBeenCalled();
  await screen.getByRole("radio", { name: "Aggressive" }).click();
  expect(native.setSiteMode).toHaveBeenCalledExactlyOnceWith("aggressive");
});

test("an Off override is checked, and Follow global clears it", async () => {
  native.status = blocking({}, { paused: true, mode_override: "off", effective_mode: "off" });
  const screen = await shield({ open: true });
  await expect
    .element(screen.getByRole("radio", { name: "Off" }))
    .toHaveAttribute("aria-checked", "true");
  await followOf(screen).click();
  expect(native.setSiteMode).toHaveBeenCalledExactlyOnceWith(null);
});

test("a mode change that did not go through says so", async () => {
  native.setSiteMode.mockResolvedValueOnce(false);
  const screen = await shield({ open: true });
  await screen.getByRole("radio", { name: "Off" }).click();
  await expect.element(screen.getByRole("status")).toHaveTextContent("Couldn't change blocking.");
});

test("global Off still offers a per-site override", async () => {
  native.status = blocking(
    {
      protection: "disabled",
      applied_enabled: false,
      desired_enabled: false,
      desired_mode: "off",
      applied_mode: "off",
    },
    { global_mode: "off", effective_mode: "off" },
  );
  const screen = await shield({ open: true });
  await screen.getByRole("radio", { name: "Standard" }).click();
  expect(native.setSiteMode).toHaveBeenCalledExactlyOnceWith("standard");
});

test("absent blocking leaves the page's row without a name, and nothing else", async () => {
  native.status = blocking({ protection: "unavailable", applied_enabled: null });
  const screen = await shield({ open: true });
  await expect.element(screen.getByText("Block on this site")).not.toBeInTheDocument();
  await expect.element(screen.getByRole("radio")).not.toBeInTheDocument();
  expect(screen.container.querySelector(".head")).not.toBeNull();
  expect(screen.container.querySelectorAll("button")).toHaveLength(0);
});

test("a page with no site of its own, a new tab, has no section while blocking is in order", async () => {
  native.status = blocking({ site: null });
  const screen = await shield({ open: true, headed: false });
  await expect.poll(() => native.refresh.mock.calls.length).toBe(1);
  expect(screen.container.querySelector("section")).toBeNull();
  expect(native.stats).not.toHaveBeenCalled();
});

test("with no page, blocking everywhere is the global three-mode control", async () => {
  native.status = blocking({
    protection: "disabled",
    applied_enabled: false,
    desired_enabled: false,
    desired_mode: "off",
    applied_mode: "off",
    site: null,
  });
  const screen = await shield({ open: true, headed: false });
  await expect.element(screen.getByText("Turned off in Settings")).toBeVisible();
  await screen.getByRole("radio", { name: "Aggressive" }).click();
  expect(native.setMode).toHaveBeenCalledExactlyOnceWith("aggressive");
});

test("Hide elements starts the picker for this page and leaves the panel", async () => {
  const screen = await shield({ open: true });
  const hide = screen.getByRole("button", { name: "Hide elements…" });
  await expect.element(hide).toHaveAttribute("data-dismiss");
  expect(hide.element().querySelector(".ui-menu-icon svg")).not.toBeNull();
  expect(hide.element().getBoundingClientRect().height).toBe(34);
  await hide.click();
  expect(native.hide).toHaveBeenCalledExactlyOnceWith(CONTEXT);
});

test("Hide elements while hiding is on leaves the picking session alone", async () => {
  native.hidingActive.mockReturnValueOnce(true);
  const screen = await shield({ open: true });
  await screen.getByRole("button", { name: "Hide elements…" }).click();
  expect(native.hide).not.toHaveBeenCalled();
});

test("a row the keyboard is on has a ring", async () => {
  native.status = blocking({}, { hides: [{ id: "a", label: "Cookie banner" }] });
  const screen = await shield({ open: true });
  await expect.element(followOf(screen)).toBeVisible();
  const rows = [...screen.container.querySelectorAll<HTMLElement>("button.row")];
  // Four mode rows, Hide elements, and the hidden-elements row.
  expect(rows).toHaveLength(6);
  for (const row of rows.slice(4))
    expect(row.querySelector(".ui-menu-icon svg")).not.toBeNull();

  const hide = screen.getByRole("button", { name: "Hide elements…" });
  hide.element().focus({ focusVisible: true } as FocusOptions);
  await expect.element(hide).toHaveFocus();
  expect(hide.element().matches(":focus-visible")).toBe(true);
  expect(getComputedStyle(hide.element()).outlineStyle).toBe("solid");
});

test("what was hidden is counted, listed on request, and shown again one by one or all", async () => {
  native.status = blocking(
    {},
    {
      hides: [
        { id: "a", label: "Cookie banner" },
        { id: "b", label: "Newsletter" },
      ],
    },
  );
  const screen = await shield({ open: true });
  const hidden = screen.getByRole("button", { name: /Hidden on this site/u });
  await expect.element(hidden).toHaveTextContent("2");
  await expect.element(screen.getByText("Cookie banner")).not.toBeInTheDocument();

  await hidden.click();
  await expect.element(screen.getByText("Cookie banner")).toBeVisible();
  await screen.getByRole("button", { name: "Show Cookie banner again" }).click();
  expect(native.changeSite).toHaveBeenLastCalledWith(CONTEXT, { kind: "remove_hide", id: "a" });

  await screen.getByRole("button", { name: "Show all" }).click();
  expect(native.changeSite).toHaveBeenCalledWith(CONTEXT, { kind: "remove_hide", id: "a" });
  expect(native.changeSite).toHaveBeenLastCalledWith(CONTEXT, { kind: "remove_hide", id: "b" });
});

test("a page whose controls are not ready offers to retry them", async () => {
  native.status = blocking({}, { ready: false });
  const screen = await shield({ open: true });
  await screen.getByRole("button", { name: "Retry site controls" }).click();
  expect(native.changeSite).toHaveBeenCalledExactlyOnceWith(CONTEXT, { kind: "retry" });
});
