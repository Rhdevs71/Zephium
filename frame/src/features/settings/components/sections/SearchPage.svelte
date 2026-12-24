<script lang="ts">
  import * as m from "$shared/i18n/messages";
  import { preferences } from "$domain/preferences";
  import { commands } from "$shared/ipc/bindings";
  import SettingsGroup from "$shared/ui/SettingsGroup";
  import SettingsRow from "$shared/ui/SettingsRow";
  import Select from "$shared/ui/Select";
  import EngineMark from "$shared/ui/EngineMark";
  import Field from "$shared/ui/Field";
  import Button from "$shared/ui/Button";
  import Switch from "$shared/ui/Switch";
  import { untrack } from "svelte";
  import SearchShortcuts from "../SearchShortcuts.svelte";
  import PreferenceSwitch from "../PreferenceSwitch.svelte";

  let customUrl = $state(untrack(() => preferences.value("search.custom-url")));
  let editing = $state(false);
  $effect(() => {
    const value = preferences.value("search.custom-url");
    if (!editing) customUrl = value;
  });

  /** Feedback only, mirroring `basunanda_core::search::valid_template`. Native
   *  remains the authority and rejects anything this misses. */
  let invalid = $derived.by(() => {
    const value = customUrl.trim();
    if (!value) return false;
    if (value.length > 2048 || value.split("{searchTerms}").length !== 2) return true;
    try {
      const url = new URL(value.replace("{searchTerms}", "basunanda-query"));
      return (
        url.protocol !== "https:" ||
        !url.search.includes("basunanda-query") ||
        url.hostname.includes("basunanda-query")
      );
    } catch {
      return true;
    }
  });
  let saved = $derived(preferences.value("search.custom-url"));
  let engine = $derived(preferences.value("search.engine"));

  // The token itself never comes back to the frame: the preference only
  // says whether one is saved in the system keychain.
  let token = $state("");
  let tokenBusy = $state(false);
  let tokenFailed = $state(false);
  let tokenSaved = $derived(preferences.value("search.kagi-token") === "stored");
  let tokenInvalid = $derived.by(() => {
    const value = token.trim();
    if (!value) return false;
    if (/^[A-Za-z0-9._~-]{1,256}$/u.test(value)) return false;
    try {
      const url = new URL(value);
      return !(
        url.protocol === "https:" &&
        url.hostname === "kagi.com" &&
        !url.username &&
        !url.password &&
        /^[A-Za-z0-9._~-]{1,256}$/u.test(url.searchParams.get("token") ?? "")
      );
    } catch {
      return true;
    }
  });

  /** Admission is not durable success: wait until the stored flag reads
   *  back as the value this write should have left. */
  async function writeToken(value: string, flag: string) {
    const admission = await commands.settingSet("search.kagi-token", value);
    if (!admission.accepted) throw new Error("not accepted");
    const deadline = performance.now() + 1500;
    while (performance.now() < deadline) {
      if ((await commands.settingGet("search.kagi-token")) === flag) return;
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    throw new Error("readback unavailable");
  }

  async function saveToken(event: SubmitEvent) {
    event.preventDefault();
    if (tokenInvalid || tokenBusy || !token.trim()) return;
    tokenBusy = true;
    tokenFailed = false;
    try {
      await writeToken(token.trim(), "stored");
      token = "";
    } catch {
      tokenFailed = true;
    } finally {
      tokenBusy = false;
    }
  }

  async function clearToken() {
    if (tokenBusy) return;
    tokenBusy = true;
    tokenFailed = false;
    try {
      await writeToken("", "");
      token = "";
    } catch {
      tokenFailed = true;
    } finally {
      tokenBusy = false;
    }
  }

  async function saveCustomUrl(event: SubmitEvent) {
    event.preventDefault();
    if (invalid || preferences.saving()) return;
    const submitted = customUrl;
    await preferences.set("search.custom-url", submitted);
    if (customUrl === submitted && !preferences.saveFailed()) editing = false;
  }
</script>

<SettingsGroup title={m.section_search()} description={m.search_local_description()}>
  <SettingsRow
    settingId="search.provider"
    title={m.search_engine_label()}
    description={m.search_engine_description()}
  >
    <Select
      label={m.search_engine_label()}
      labelHidden
      value={engine}
      disabled={preferences.saving()}
      options={[
        { value: "google", label: "Google" },
        { value: "duckduckgo", label: "DuckDuckGo" },
        { value: "bing", label: "Bing" },
        { value: "brave", label: "Brave Search" },
        { value: "kagi", label: "Kagi" },
        { value: "custom", label: m.search_custom(), disabled: !saved },
      ]}
      onchange={(value) => void preferences.set("search.engine", value)}
    >
      {#snippet lead(value)}<EngineMark engine={value} />{/snippet}
    </Select>
  </SettingsRow>

  <SettingsRow
    settingId="search.suggestions"
    title={m.search_suggestions_label()}
    description={engine !== "custom"
      ? m.search_suggestions_description()
      : m.search_suggestions_unavailable()}
  >
    <Switch
      label={m.search_suggestions_label()}
      labelHidden
      checked={preferences.value("search.suggestions") === "true"}
      disabled={preferences.saving()}
      onchange={(value) => void preferences.set("search.suggestions", String(value))}
    />
  </SettingsRow>

  {#if engine === "kagi"}
    <SettingsRow
      settingId="search.kagi-token"
      title={m.search_kagi_token_label()}
      description={m.search_kagi_token_description()}
    >
      <form onsubmit={saveToken}>
        <Field
          label={m.search_kagi_token_label()}
          labelHidden
          type="password"
          autocomplete="off"
          spellcheck={false}
          value={token}
          maxlength={2048}
          placeholder={tokenSaved ? "••••••••" : undefined}
          error={tokenInvalid || tokenFailed ? m.search_kagi_token_invalid() : undefined}
          hint={tokenInvalid || tokenFailed
            ? undefined
            : tokenSaved
              ? m.search_kagi_token_saved()
              : m.search_kagi_token_hint()}
          oninput={(event) => {
            token = event.currentTarget.value;
            tokenFailed = false;
          }}
        />
        <Button type="submit" disabled={tokenBusy || tokenInvalid || !token.trim()}
          >{m.search_save()}</Button
        >
        {#if tokenSaved}<Button
            type="button"
            variant="secondary"
            disabled={tokenBusy}
            onclick={() => void clearToken()}>{m.search_kagi_token_clear()}</Button
          >{/if}
      </form>
    </SettingsRow>
  {/if}

  <PreferenceSwitch id="search.history" preference="search.history" />
  <SettingsRow
    settingId="search.engines"
    title={m.search_custom()}
    description={m.search_custom_description()}
  >
    <form onsubmit={saveCustomUrl}>
      <Field
        label={m.search_custom()}
        labelHidden
        value={customUrl}
        maxlength={2048}
        spellcheck={false}
        placeholder={"https://example.com/search?q={searchTerms}"}
        error={invalid ? m.search_custom_invalid() : undefined}
        hint={invalid || saved ? undefined : m.search_custom_hint()}
        oninput={(event) => {
          editing = true;
          customUrl = event.currentTarget.value;
        }}
      />
      <Button type="submit" disabled={preferences.saving() || invalid}>{m.search_save()}</Button>
    </form>
  </SettingsRow>
</SettingsGroup>

<SearchShortcuts />

<style>
  form {
    display: flex;
    gap: 8px;
    align-items: start;
    min-inline-size: 0;
  }

  form :global(.ui-field) {
    inline-size: 260px;
  }
</style>
