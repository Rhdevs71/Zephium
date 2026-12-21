import { afterEach, expect, test, vi } from "vitest";
import { render } from "vitest-browser-svelte";
import { preferences } from "$domain/preferences";
import { emitNativeEvent } from "$shared/testing/native-events";
import SearchPage from "../components/sections/SearchPage.svelte";

const native = vi.hoisted(() => ({
  values: new Map<string, string>(),
  set: vi.fn(async (key: string, value: string) => {
    // Native moves the token into the keychain and stores only the flag.
    native.values.set(key, key === "search.kagi-token" && value ? "stored" : value);
    return { accepted: true, operation_id: null };
  }),
}));

vi.mock("$shared/ipc/bindings", async () => {
  const { mockBindings } = await import("$shared/testing/bindings");
  return mockBindings({
    settingGet: async (key) => native.values.get(key) ?? null,
    settingSet: native.set,
    searchShortcutDefaults: async () => [],
  });
});

vi.mock("$domain/operations", () => ({
  settle: async (admission: Promise<{ accepted: boolean }>) => ({
    outcome: (await admission).accepted ? "deferred" : "rejected",
  }),
}));

afterEach(() => {
  preferences.dispose();
  native.values.clear();
  native.set.mockClear();
});

test("the token field appears only for Kagi and never shows the saved token", async () => {
  native.values.set("search.engine", "duckduckgo");
  await preferences.init();
  const screen = await render(SearchPage);
  await expect
    .element(screen.getByLabelText("Kagi session token", { exact: true }))
    .not.toBeInTheDocument();

  emitNativeEvent("uiCommand", "preference.search.engine=kagi");
  const field = screen.getByLabelText("Kagi session token", { exact: true });
  await expect.element(field).toBeVisible();
  await expect.element(field).toHaveAttribute("type", "password");

  await field.fill("https://kagi.com/search?token=tok-secret&q=%s");
  await screen.getByRole("button", { name: "Save", exact: true }).first().click();
  expect(native.set).toHaveBeenCalledWith(
    "search.kagi-token",
    "https://kagi.com/search?token=tok-secret&q=%s",
  );
  // The field clears and only the presence flag comes back.
  await expect.element(field).toHaveValue("");
  emitNativeEvent("uiCommand", "preference.search.kagi-token=stored");
  await expect.element(screen.getByText(/A token is saved/u)).toBeVisible();
  expect(screen.container.textContent).not.toContain("tok-secret");

  await screen.getByRole("button", { name: "Clear token", exact: true }).click();
  expect(native.set).toHaveBeenLastCalledWith("search.kagi-token", "");
});
