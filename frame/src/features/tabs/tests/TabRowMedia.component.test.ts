import { beforeEach, expect, test, vi } from "vitest";
import { render } from "vitest-browser-svelte";
import { tabFixture } from "$shared/testing/fixtures";
import favicon from "../../../styles/favicon.css?raw";
import TabRow from "../components/TabRow.svelte";

const style = document.createElement("style");
style.textContent = favicon;
document.head.append(style);

const native = vi.hoisted(() => ({
  mute: vi.fn(),
  menu: vi.fn(),
  audioOnly: vi.fn(),
  player: vi.fn(),
  settle: vi.fn(),
}));
vi.mock("$shared/ipc/bindings", async () => {
  const { mockBindings } = await import("$shared/testing/bindings");
  return mockBindings({
    tabSetMuted: native.mute,
    tabMenuPopup: native.menu,
    tabSetAudioOnly: native.audioOnly,
    mediaPlayer: native.player,
  });
});
vi.mock("$domain/operations", async (original) => ({
  ...(await original<typeof import("$domain/operations")>()),
  settle: native.settle,
}));

beforeEach(() => {
  vi.clearAllMocks();
  native.mute.mockResolvedValue({ accepted: true, operation_id: "mute" });
  native.menu.mockResolvedValue(true);
  native.audioOnly.mockResolvedValue({ accepted: true, operation_id: "audio-only" });
  native.player.mockResolvedValue({ accepted: true, operation_id: "player" });
  native.settle.mockResolvedValue({ outcome: "applied", disposition: null });
});

function row(tab: ReturnType<typeof tabFixture>, onSelect = vi.fn()) {
  return render(TabRow, {
    tab,
    active: false,
    splitCandidate: false,
    onSelect,
    onClose: vi.fn(),
    onContextMenu: vi.fn(),
    onPointerDown: vi.fn(),
    onPointerMove: vi.fn(),
    onPointerUp: vi.fn(),
    onPointerCancel: vi.fn(),
  });
}

test("a quiet tab shows no speaker", async () => {
  const screen = await row(tabFixture());
  expect(screen.container.querySelector("[data-basunanda-audio-control]")).toBeNull();
  expect(screen.container.querySelector(".tab-media")).toBeNull();
});

test("a playing tab offers audio only and manual picture in picture without selecting it", async () => {
  const tab = tabFixture({
    audio: { muted: false, audio_only: false, can_mute: true },
    pip: { in_pip: false },
  });
  const onSelect = vi.fn();
  const screen = await row(tab, onSelect);
  await screen.getByRole("button", { name: "Audio only" }).click();
  await expect.poll(() => native.audioOnly.mock.calls).toEqual([[tab.id, true]]);
  await screen.getByRole("button", { name: "Picture in picture" }).click();
  await expect
    .poll(() => native.player.mock.calls)
    .toEqual([[tab.id, { kind: "picture_in_picture" }]]);
  expect(onSelect).not.toHaveBeenCalled();
});

test("audio only and picture in picture stay told while they are on", async () => {
  const tab = tabFixture({
    audio: { muted: false, audio_only: true, can_mute: true },
    pip: { in_pip: true },
  });
  const screen = await row(tab);
  const audioOnly = screen.getByRole("button", { name: "Audio only" });
  const pip = screen.getByRole("button", { name: "Picture in picture" });
  await expect.element(audioOnly).toHaveAttribute("aria-pressed", "true");
  await expect.element(pip).toHaveAttribute("aria-pressed", "true");
  // No hover: an active offer is visible at rest.
  expect(getComputedStyle(screen.container.querySelector(".tab-media")!).opacity).toBe("1");
  await audioOnly.click();
  await expect.poll(() => native.audioOnly.mock.calls).toEqual([[tab.id, false]]);
});

// An active offer is visible at rest, so the title must end before it at
// rest too — not only once hover reserves the same space. The long title
// is the one from the reported overlap.
async function rowAtRest(
  tab: ReturnType<typeof tabFixture>,
  { closable = true, rtl = false, top = false } = {},
) {
  const host = document.createElement("div");
  host.style.width = "240px";
  if (rtl) host.dir = "rtl";
  if (top) {
    // The strip overrides in TopChrome: close space is padding, and the
    // label margin starts at zero.
    host.className = "top-chrome";
    const style = document.createElement("style");
    style.textContent =
      ".top-chrome .tab-open { padding-inline-end: 26px; }" +
      ".top-chrome .tab-label { margin-inline-end: 0; }";
    host.append(style);
  }
  document.body.append(host);
  const screen = await render(TabRow, {
    target: host,
    props: {
      tab: { ...tab, title: "Beautiful English Songs Playlist" },
      active: false,
      closable,
      splitCandidate: false,
      onSelect: vi.fn(),
      onClose: vi.fn(),
      onContextMenu: vi.fn(),
      onPointerDown: vi.fn(),
      onPointerMove: vi.fn(),
      onPointerUp: vi.fn(),
      onPointerCancel: vi.fn(),
    },
  });
  const label = host.querySelector<HTMLElement>("[data-basunanda-tab-label]")!;
  const media = host.querySelector<HTMLElement>(".tab-media")!;
  return { host, screen, label, media };
}

function expectTitleClearsMedia(label: HTMLElement, media: HTMLElement, rtl = false) {
  expect(getComputedStyle(media).opacity).toBe("1");
  const title = label.getBoundingClientRect();
  const offers = media.getBoundingClientRect();
  if (rtl) expect(title.left).toBeGreaterThanOrEqual(offers.right - 0.5);
  else expect(title.right).toBeLessThanOrEqual(offers.left + 0.5);
}

test.each([
  ["audio-only offer", { audio: { muted: false, audio_only: true, can_mute: true } }, "45px"],
  ["picture-in-picture offer", { pip: { in_pip: true } }, "45px"],
  [
    "audio-only plus picture-in-picture offer",
    {
      audio: { muted: false, audio_only: true, can_mute: true },
      pip: { in_pip: true },
    },
    "68px",
  ],
])("title space is reserved without hover for an active %s", async (_name, offers, margin) => {
  const { host, label, media } = await rowAtRest(tabFixture(offers));
  expectTitleClearsMedia(label, media);
  expect(getComputedStyle(label).marginInlineEnd).toBe(margin);
  host.remove();
});

test("active offers clear the title beside capture, without a close button, and in RTL", async () => {
  const both = {
    audio: { muted: false, audio_only: true, can_mute: true },
    pip: { in_pip: true },
    capture: { navigation_id: "000000000000002a", camera: "active", microphone: "none" },
  } as const;
  for (const options of [{}, { closable: false }, { rtl: true }]) {
    const { host, label, media } = await rowAtRest(tabFixture(both), options);
    expectTitleClearsMedia(label, media, options.rtl);
    const capture = host
      .querySelector<HTMLElement>("[data-basunanda-capture-control]")!
      .getBoundingClientRect();
    const offers = media.getBoundingClientRect();
    if (options.rtl) expect(offers.left).toBeGreaterThanOrEqual(capture.right - 0.5);
    else expect(offers.right).toBeLessThanOrEqual(capture.left + 0.5);
    host.remove();
  }
});

test("active offers clear the title on the top strip", async () => {
  const { host, label, media } = await rowAtRest(
    tabFixture({
      audio: { muted: false, audio_only: true, can_mute: true },
      pip: { in_pip: true },
    }),
    { top: true },
  );
  expectTitleClearsMedia(label, media);
  host.remove();
});

test("inactive offers reserve no title space at rest", async () => {
  const { host, label, media } = await rowAtRest(
    tabFixture({
      audio: { muted: false, audio_only: false, can_mute: true },
      pip: { in_pip: false },
    }),
  );
  expect(getComputedStyle(media).opacity).toBe("0");
  expect(getComputedStyle(label).marginInlineEnd).toBe("0px");
  host.remove();
});

test("the speaker mutes its own tab without selecting it", async () => {
  const tab = tabFixture({ audio: { muted: false, audio_only: false, can_mute: true } });
  const onSelect = vi.fn();
  const screen = await row(tab, onSelect);
  await screen.getByRole("button", { name: "Mute tab" }).click();
  await expect.poll(() => native.mute.mock.calls).toEqual([[tab.id, true]]);
  expect(onSelect).not.toHaveBeenCalled();
});

test("sound is told on the favicon, so the title keeps its place", async () => {
  const quiet = await row(tabFixture());
  const at = quiet.container.querySelector("[data-basunanda-tab-label]")!.getBoundingClientRect();
  quiet.unmount();
  const screen = await row(
    tabFixture({ audio: { muted: false, audio_only: false, can_mute: true } }),
  );
  const label = screen.container
    .querySelector("[data-basunanda-tab-label]")!
    .getBoundingClientRect();
  expect(label.left).toBe(at.left);
  expect(label.width).toBe(at.width);
  const favicon = screen.container.querySelector("[data-favicon]")!;
  expect(favicon.hasAttribute("data-notched")).toBe(true);
  const mark = screen.getByRole("button", { name: "Mute tab" }).element().getBoundingClientRect();
  const icon = favicon.getBoundingClientRect();
  expect(Math.abs(mark.left + mark.width / 2 - (icon.left + icon.width / 2))).toBeLessThanOrEqual(
    1,
  );
  expect(Math.abs(mark.top + mark.height / 2 - (icon.top + icon.height / 2))).toBeLessThanOrEqual(
    1,
  );
});

test("hovering the favicon of a playing tab turns it into the speaker", async () => {
  const screen = await row(
    tabFixture({ audio: { muted: false, audio_only: false, can_mute: true } }),
  );
  const mark = screen.container.querySelector("[data-favicon] > *")!;
  expect(getComputedStyle(mark).opacity).toBe("1");
  await screen.getByRole("button", { name: "Mute tab" }).hover();
  await expect.poll(() => getComputedStyle(mark).opacity).toBe("0");
});

test("a muted tab keeps its speaker and unmutes", async () => {
  const tab = tabFixture({ audio: { muted: true, audio_only: false, can_mute: true } });
  const screen = await row(tab);
  await screen.getByRole("button", { name: "Unmute tab" }).click();
  await expect.poll(() => native.mute.mock.calls).toEqual([[tab.id, false]]);
});

test("the camera indicator offers its own tab's media menu without selecting it", async () => {
  const tab = tabFixture({
    capture: { navigation_id: "000000000000002a", camera: "active", microphone: "none" },
  });
  const onSelect = vi.fn();
  const screen = await row(tab, onSelect);
  await screen.getByRole("button", { name: `Camera and microphone for ${tab.url}` }).click();
  await expect.poll(() => native.menu.mock.calls.length).toBe(1);
  const [id, x, y, context] = native.menu.mock.calls[0]!;
  expect(id).toBe(tab.id);
  expect(typeof x).toBe("number");
  expect(typeof y).toBe("number");
  expect(context).toMatchObject({ media_only: true });
  expect(onSelect).not.toHaveBeenCalled();
  expect(native.mute).not.toHaveBeenCalled();
});

// Sampled over the length of the transitions: a hover that lets go and takes
// hold again shows as a false among the samples.
async function hoverStaysHeld(button: HTMLElement, duration = 600) {
  const samples: boolean[] = [];
  const end = performance.now() + duration;
  while (performance.now() < end) {
    samples.push(button.matches(":hover"));
    await new Promise((resolve) => requestAnimationFrame(resolve));
  }
  return samples;
}

test("resting on the badge's corner holds the hover instead of flashing between badge and speaker", async () => {
  const screen = await row(
    tabFixture({ audio: { muted: false, audio_only: false, can_mute: true } }),
  );
  const mark = screen.getByRole("button", { name: "Mute tab" });
  const button = mark.element() as HTMLElement;
  const badge = button.querySelector(".audio-badge")!.getBoundingClientRect();
  const box = button.getBoundingClientRect();
  // The badge's own bottom inline-end corner, as far from the favicon as it reaches.
  await mark.hover({
    position: { x: badge.right - box.left - 0.5, y: badge.bottom - box.top - 0.5 },
  });
  const samples = await hoverStaysHeld(button);
  expect(samples.length).toBeGreaterThan(10);
  expect(samples.every(Boolean)).toBe(true);
  expect(getComputedStyle(button.querySelector(".audio-glyph")!).opacity).toBe("1");
});

test("the hit area is one fixed box over the favicon, whatever the mark is showing", async () => {
  const screen = await row(
    tabFixture({ audio: { muted: false, audio_only: false, can_mute: true } }),
  );
  const mark = screen.getByRole("button", { name: "Mute tab" });
  const button = mark.element() as HTMLElement;
  const glyph = button.querySelector(".audio-glyph")!;
  const favicon = screen.container.querySelector("[data-favicon]")!.getBoundingClientRect();
  const resting = button.getBoundingClientRect();
  expect(resting.left).toBeLessThanOrEqual(favicon.left);
  expect(resting.top).toBeLessThanOrEqual(favicon.top);
  expect(resting.right).toBeGreaterThanOrEqual(favicon.right);
  expect(resting.bottom).toBeGreaterThanOrEqual(favicon.bottom);

  // The corners of everything the mark draws, resting and speaking.
  const corners = [...button.querySelectorAll(".audio-badge, .audio-glyph")].flatMap((part) => {
    const rect = part.getBoundingClientRect();
    return [
      [rect.left + 0.5, rect.top + 0.5],
      [rect.right - 0.5, rect.top + 0.5],
      [rect.left + 0.5, rect.bottom - 0.5],
      [rect.right - 0.5, rect.bottom - 0.5],
    ] as const;
  });
  const stray = () =>
    corners.filter(([x, y]) => {
      const hit = document.elementFromPoint(x, y);
      return hit !== button && !button.contains(hit);
    });
  expect(stray()).toEqual([]);

  await mark.hover();
  await expect.poll(() => getComputedStyle(glyph).opacity).toBe("1");
  await expect.poll(() => getComputedStyle(glyph).scale).toBe("1");
  expect(stray()).toEqual([]);
  expect(button.getBoundingClientRect().toJSON()).toEqual(resting.toJSON());
});
