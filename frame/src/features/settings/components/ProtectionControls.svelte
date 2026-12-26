<script lang="ts">
  import * as m from "$shared/i18n/messages";
  import { onMount } from "svelte";
  import { blocker } from "$domain/blocker";
  import SettingsGroup from "$shared/ui/SettingsGroup";
  import SettingsRow from "$shared/ui/SettingsRow";
  import SegmentedControl from "$shared/ui/SegmentedControl";
  import type { BlockerMode } from "$shared/ipc/bindings";
  import Button from "$shared/ui/Button";

  let status = $derived(blocker.status());
  let busy = $state(false);
  let message = $state("");
  // The segment the person just picked, shown while the change settles so
  // the control never claims a mode Rust has not applied yet. Cleared after
  // settlement, when the authoritative projection speaks again.
  let choosing = $state<BlockerMode | null>(null);
  let mode = $derived(choosing ?? status.desired_mode ?? "standard");
  let modeHelp = $derived(
    mode === "off"
      ? m.settings_protection_mode_off_help()
      : mode === "aggressive"
        ? m.settings_protection_mode_aggressive_help()
        : m.settings_protection_mode_standard_help(),
  );
  let standing = $derived(
    status.protection === "pending"
      ? m.settings_protection_starting()
      : status.protection === "active"
        ? m.settings_protection_active()
        : status.protection === "disabled"
          ? m.settings_protection_off()
          : m.settings_protection_attention(),
  );
  onMount(() => {
    void blocker.refresh();
  });
  async function change(action: () => Promise<blocker.BlockerMutationResult>) {
    if (busy) return;
    busy = true;
    message = "";
    try {
      const result = await action();
      if (result.state === "pending") message = m.settings_protection_change_pending();
      else if (
        result.state !== "processed" ||
        !["applied", "no_op"].includes(result.disposition.outcome)
      )
        message = m.settings_protection_change_failed();
    } finally {
      busy = false;
    }
  }
</script>

<SettingsGroup title={m.settings_protection()} description={m.settings_protection_help()}>
  <SettingsRow
    title={m.settings_protection_mode()}
    description={`${standing} ${modeHelp}`}
    settingId="privacy.blocking"
  >
    <SegmentedControl
      label={m.settings_protection_mode()}
      size="compact"
      value={mode}
      disabled={busy || status.preference !== "authoritative" || status.protection === "pending"}
      options={[
        { value: "off", label: m.settings_protection_mode_off() },
        {
          value: "standard",
          label: m.settings_protection_mode_standard(),
          disabled: !status.can_enable && status.desired_mode === "off",
        },
        {
          value: "aggressive",
          label: m.settings_protection_mode_aggressive(),
          disabled: !status.can_enable && status.desired_mode === "off",
        },
      ]}
      onchange={(value) => {
        choosing = value as BlockerMode;
        void change(() => blocker.setMode(value as BlockerMode)).finally(() => {
          choosing = null;
        });
      }}
    />
  </SettingsRow>
  <SettingsRow
    title={m.settings_protection_lists()}
    description={m.settings_protection_lists_help()}
  >
    <Button
      disabled={busy || !status.can_refresh_sources}
      onclick={() => void change(blocker.refreshSources)}
      >{status.source_phase === "refreshing"
        ? m.settings_protection_updating()
        : m.settings_protection_check_updates()}</Button
    >
  </SettingsRow>
  {#if status.retryable && status.desired_generation}
    <SettingsRow
      title={m.settings_protection_retry()}
      description={m.settings_protection_retry_help()}
      ><Button
        disabled={busy}
        onclick={() => {
          if (status.desired_generation)
            void change(() => blocker.retry(status.desired_generation!));
        }}>{m.settings_protection_retry_action()}</Button
      ></SettingsRow
    >
  {/if}
  {#if message}<p class="feedback" role="status">{message}</p>{/if}
</SettingsGroup>

<style>
  /* Three mode labels need their full words; on a narrow settings page the
     control wraps under the copy instead of truncating Standard/Aggressive. */
  :global(.ui-settings-row[data-setting="privacy.blocking"]) {
    flex-wrap: wrap;
  }

  :global(.ui-settings-row[data-setting="privacy.blocking"] .ui-settings-copy) {
    flex: 1 1 220px;
  }

  :global(.ui-settings-row[data-setting="privacy.blocking"] .ui-settings-control) {
    flex: 1 1 300px;
    max-width: none;
  }

  :global(.ui-settings-row[data-setting="privacy.blocking"] .segmented) {
    width: 100%;
  }

  .feedback {
    margin: 12px 18px;
    color: var(--color-muted);
    font-size: var(--text-body);
  }
</style>
