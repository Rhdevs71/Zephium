import { beforeEach, expect, test, vi } from "vitest";
import {
  clearFocusTask,
  focusTask,
  followFocusRound,
  keepFocusTask,
  pickFocusTask,
} from "../focus-task.svelte";

function memory(): Storage {
  const entries = new Map<string, string>();
  return {
    get length() {
      return entries.size;
    },
    clear: () => entries.clear(),
    getItem: (key) => entries.get(key) ?? null,
    key: (index) => [...entries.keys()][index] ?? null,
    removeItem: (key) => void entries.delete(key),
    setItem: (key, value) => void entries.set(key, value),
  };
}

beforeEach(() => {
  vi.stubGlobal("localStorage", memory());
  clearFocusTask("profile-1");
});

test("a pick is optional, kept per profile, and survives being read back", () => {
  expect(focusTask("profile-1")).toBeNull();
  pickFocusTask("profile-1", { id: "task-1", title: "Write the report" });
  expect(focusTask("profile-1")).toEqual({
    id: "task-1",
    title: "Write the report",
    round: null,
    finished: false,
  });
  expect(focusTask("profile-2")).toBeNull();
  // Stored, so a relaunch reads the same pick.
  expect(localStorage.getItem("basunanda.focus-task.profile-1")).toContain("task-1");
  pickFocusTask("profile-1", null);
  expect(focusTask("profile-1")).toBeNull();
});

test("a round that ends owes the done-or-keep choice, and keeping re-arms it", () => {
  pickFocusTask("profile-1", { id: "task-1", title: "Write the report" });
  followFocusRound("profile-1", null);
  expect(focusTask("profile-1")?.finished).toBe(false);
  followFocusRound("profile-1", "round-1");
  expect(focusTask("profile-1")).toMatchObject({ round: "round-1", finished: false });
  followFocusRound("profile-1", null);
  expect(focusTask("profile-1")?.finished).toBe(true);
  keepFocusTask("profile-1");
  expect(focusTask("profile-1")).toMatchObject({ round: null, finished: false });
  followFocusRound("profile-1", "round-2");
  followFocusRound("profile-1", null);
  expect(focusTask("profile-1")?.finished).toBe(true);
  clearFocusTask("profile-1");
  expect(focusTask("profile-1")).toBeNull();
});

test("a damaged stored pick is dropped, not trusted", () => {
  localStorage.setItem("basunanda.focus-task.profile-9", "{not json");
  expect(focusTask("profile-9")).toBeNull();
  localStorage.setItem(
    "basunanda.focus-task.profile-8",
    JSON.stringify({ id: "", title: "x".repeat(600) }),
  );
  expect(focusTask("profile-8")).toBeNull();
});
