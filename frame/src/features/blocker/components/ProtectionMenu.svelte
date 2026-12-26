<script lang="ts">
  import type { Snippet } from "svelte";
  import {
    ArrowRight01Icon,
    Cancel01Icon,
    CursorPointer01Icon,
    ListViewIcon,
    ReloadIcon,
    ShieldBanIcon,
    ShieldCheckIcon,
  } from "@hugeicons/core-free-icons";
  import * as m from "$shared/i18n/messages";
  import { blocker, blockerSites, hiding, shieldPresentation } from "$domain/blocker";
  import type { BlockerMode, BlockerSiteAction } from "$shared/ipc/bindings";
  import Icon from "$shared/ui/Icon";
  import SegmentedControl from "$shared/ui/SegmentedControl";

  /** What blocking says and does for the page in front. `head` draws the first
   *  row; see BlockerShield. */
  let { head }: { head?: Snippet<[name: string | null, control?: Snippet]> } = $props();
  let status = $derived(blocker.status());
  let shield = $derived(shieldPresentation(status));
  let site = $derived(status.site);
  let on = $derived(status.applied_enabled === true);
  let modeLabel = (mode: BlockerMode) =>
    mode === "off"
      ? m.settings_protection_mode_off()
      : mode === "aggressive"
        ? m.settings_protection_mode_aggressive()
        : m.settings_protection_mode_standard();
  let siteChoices = $derived(
    site
      ? [
          {
            value: "follow",
            label: m.site_info_blocking_follow_mode({ mode: modeLabel(site.global_mode) }),
            checked: site.mode_override === null,
          },
          {
            value: "off",
            label: m.settings_protection_mode_off(),
            checked: site.mode_override === "off",
          },
          {
            value: "standard",
            label: m.settings_protection_mode_standard(),
            checked: site.mode_override === "standard",
          },
          {
            value: "aggressive",
            label: m.settings_protection_mode_aggressive(),
            checked: site.mode_override === "aggressive",
          },
        ]
      : [],
  );
  let busy = $state(false);
  let managing = $state(false);
  let failure = $state("");
  let contextKey = $derived(
    site ? `${site.context.profile}:${site.context.tab}:${site.context.site}` : "",
  );
  $effect(() => {
    void contextKey;
    failure = "";
    managing = false;
  });

  // What the page's own row cannot say: protection that is off, starting or in
  // trouble. A site paused is shown by its switch.
  let standing = $derived(
    status.protection === "disabled"
      ? m.site_info_blocking_off()
      : status.protection === "pending"
        ? m.site_info_blocking_starting()
        : status.protection === "degraded"
          ? m.site_info_blocking_attention()
          : "",
  );
  // With no page in front, such as a new tab, the section is blocking
  // everywhere: one row and the switch that turns it on or off.
  let everywhere = $derived(head === undefined && site === null);
  let present = $derived(
    shield.visible &&
      (head !== undefined ||
        everywhere ||
        standing !== "" ||
        status.desired_enabled !== true ||
        (site !== null && on) ||
        failure !== ""),
  );

  function ok(result: blocker.BlockerMutationResult) {
    return (
      result.state === "processed" &&
      (result.disposition.outcome === "applied" || result.disposition.outcome === "no_op")
    );
  }

  // The context's revision moves with every change, so each step reads it fresh.
  async function change(action: BlockerSiteAction): Promise<boolean> {
    const context = blocker.status().site?.context;
    if (!context) return false;
    const done = ok(await blockerSites.changeSite(context, action));
    if (!done) failure = m.site_info_blocking_failed();
    return done;
  }

  async function run(task: () => Promise<void>) {
    if (busy) return;
    busy = true;
    failure = "";
    try {
      await task();
    } finally {
      busy = false;
    }
  }

  const setSiteMode = (value: string) =>
    run(async () => {
      const mode = value === "follow" ? null : (value as BlockerMode);
      if (!(await blockerSites.setSiteMode(mode))) failure = m.site_info_blocking_failed();
    });
  const setEverywhere = (value: string) =>
    run(async () => {
      if (!ok(await blocker.setMode(value as BlockerMode))) failure = m.site_info_blocking_failed();
    });
  // Radio rows: one tab stop, arrows move and choose, like SegmentedControl.
  function modeKeydown(event: KeyboardEvent) {
    const step =
      event.key === "ArrowDown" || event.key === "ArrowRight"
        ? 1
        : event.key === "ArrowUp" || event.key === "ArrowLeft"
          ? -1
          : null;
    if (step === null && event.key !== "Home" && event.key !== "End") return;
    const rows = Array.from(
      (event.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>(
        '[role="radio"]:not(:disabled)',
      ),
    );
    if (rows.length === 0) return;
    event.preventDefault();
    const at = rows.indexOf(document.activeElement as HTMLButtonElement);
    const next =
      event.key === "Home"
        ? rows[0]
        : event.key === "End"
          ? rows.at(-1)
          : rows[(at + step! + rows.length) % rows.length];
    next?.focus();
    next?.click();
  }

  const showAgain = (ids: string[]) =>
    run(async () => {
      for (const id of ids) if (!(await change({ kind: "remove_hide", id }))) return;
    });

  async function hide() {
    // One picking session at a time: the bar already owns it, and starting
    // again would end the session behind it.
    if (!site || hiding.isActive()) return;
    if (!(await hiding.start(site.context))) failure = m.site_info_hide_failed();
  }
</script>

{#snippet control()}{/snippet}

{#if present && everywhere}
  <section class="protection" data-tray-tools>
    <div class="everywhere">
      <span
        class="everywhere-mark"
        data-on={status.desired_enabled === true || undefined}
        aria-hidden="true"
        ><Icon
          icon={status.desired_enabled === true ? ShieldCheckIcon : ShieldBanIcon}
          size={16}
        /></span
      >
      <span class="everywhere-words">
        <span class="everywhere-name">{m.tray_blocking_everywhere()}</span>
        {#if standing !== ""}<span
            class="everywhere-status"
            class:warning={shield.tone === "warning"}>{standing}</span
          >{/if}
      </span>
      <SegmentedControl
        label={m.settings_protection_mode()}
        size="compact"
        value={status.desired_mode ?? "standard"}
        disabled={busy || status.preference !== "authoritative"}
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
        onchange={(value) => void setEverywhere(value)}
      />
    </div>
    {#if failure}<p class="failure" role="status">{failure}</p>{/if}
  </section>
{:else if present}
  <section class="protection" data-tray-tools>
    {#if head}{@render head(m.site_info_blocking(), control)}{/if}

    {#if standing !== ""}
      <p
        class="standing"
        class:headed={head !== undefined}
        class:warning={shield.tone === "warning"}
      >
        {standing}
      </p>
    {/if}

    {#if site}
      <div
        class="modes"
        role="radiogroup"
        aria-label={m.site_info_blocking_mode()}
        tabindex="-1"
        onkeydown={modeKeydown}
      >
        {#each siteChoices as choice (choice.value)}
          <button
            type="button"
            role="radio"
            aria-checked={choice.checked}
            tabindex={choice.checked ? 0 : -1}
            class="ui-menu-item row mode-row"
            disabled={busy || site.busy || !site.ready}
            onclick={() => void setSiteMode(choice.value)}
          >
            <span class="mode-mark" data-checked={choice.checked || undefined} aria-hidden="true"
            ></span>
            <span class="label">{choice.label}</span>
          </button>
        {/each}
      </div>
    {/if}

    {#if site && on && site.effective_mode !== "off"}
      {#if site.ready}
        <button
          type="button"
          class="ui-menu-item row"
          data-dismiss
          disabled={busy || site.busy}
          onclick={() => void hide()}
        >
          <span class="ui-menu-icon" aria-hidden="true"
            ><Icon icon={CursorPointer01Icon} size={16} /></span
          >
          <span class="label">{m.site_info_hide_elements()}</span>
        </button>
      {:else}
        <button
          type="button"
          class="ui-menu-item row"
          disabled={busy || site.busy}
          onclick={() => void run(async () => void (await change({ kind: "retry" })))}
        >
          <span class="ui-menu-icon" aria-hidden="true"><Icon icon={ReloadIcon} size={16} /></span>
          <span class="label">{m.site_info_blocking_retry()}</span>
        </button>
      {/if}
      {#if site.hides.length > 0}
        <button
          type="button"
          class="ui-menu-item row"
          aria-expanded={managing}
          onclick={() => (managing = !managing)}
        >
          <span class="ui-menu-icon" aria-hidden="true"><Icon icon={ListViewIcon} size={16} /></span
          >
          <span class="label">{m.site_info_hidden()}</span>
          <span class="count">{site.hides.length}</span>
          <span class="chevron" class:open={managing}
            ><Icon icon={ArrowRight01Icon} size={14} /></span
          >
        </button>
        {#if managing}
          <ul class="hides">
            {#each site.hides as hide (hide.id)}
              <li>
                <span class="name" title={hide.label}>{hide.label}</span>
                <button
                  type="button"
                  class="restore"
                  title={m.site_info_hidden_show({ name: hide.label })}
                  aria-label={m.site_info_hidden_show({ name: hide.label })}
                  disabled={busy || site.busy}
                  onclick={() => void showAgain([hide.id])}
                  ><Icon icon={Cancel01Icon} size={12} /></button
                >
              </li>
            {/each}
            {#if site.hides.length > 1}
              <li>
                <button
                  type="button"
                  class="all"
                  disabled={busy || site.busy}
                  onclick={() => void showAgain(site?.hides.map((hide) => hide.id) ?? [])}
                  >{m.site_info_hidden_show_all()}</button
                >
              </li>
            {/if}
          </ul>
        {/if}
      {/if}
    {/if}

    {#if failure}<p class="failure" role="status">{failure}</p>{/if}
  </section>
{/if}

<style>
  .protection {
    display: flex;
    flex-direction: column;
    min-inline-size: 0;
  }

  /* The page's own row, as SiteHead draws it, for blocking everywhere. */
  .everywhere {
    display: flex;
    align-items: center;
    gap: 10px;
    min-block-size: var(--menu-row);
    padding: 2px var(--menu-item-inset);
  }

  .everywhere-mark {
    display: grid;
    flex: none;
    place-items: center;
    inline-size: 16px;
    color: var(--color-muted);
  }

  .everywhere-mark[data-on] {
    color: var(--color-success);
  }

  .everywhere-words {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-inline-size: 0;
  }

  .everywhere-name {
    color: var(--color-text);
    font-size: var(--text-body);
    font-weight: 450;
    line-height: 18px;
  }

  .everywhere-status {
    color: var(--color-muted);
    font-size: var(--text-caption);
    line-height: 14px;
  }

  .everywhere-status.warning {
    color: var(--color-warning);
  }

  /* Under the page's own row, in its words' column; with no row, where every
     row's icon starts. */
  .standing {
    margin: 0 var(--menu-item-inset) 4px;
    color: var(--color-muted);
    font-size: var(--text-caption);
    line-height: 14px;
  }

  .standing.headed {
    margin-block-start: -4px;
    margin-inline-start: calc(var(--menu-item-inset) + 26px);
  }

  .standing.warning {
    color: var(--color-warning);
  }

  .row {
    inline-size: 100%;
    border: 0;
    background: transparent;
    font: inherit;
    font-size: var(--text-body);
    font-weight: 450;
    text-align: start;
  }

  .row:disabled {
    opacity: 0.45;
  }

  .row:focus-visible {
    background: var(--row-active);
    outline: 2px solid var(--color-ring);
    outline-offset: -2px;
  }

  .row:hover:not(:disabled) {
    background: var(--row-active);
  }

  .row:is(:hover, :focus-visible):not(:disabled) .ui-menu-icon {
    color: var(--color-text);
  }

  .label {
    flex: 1;
    min-inline-size: 0;
    text-wrap: balance;
  }

  .count {
    color: var(--color-muted);
    font-size: var(--text-caption);
    font-variant-numeric: tabular-nums;
  }

  .chevron {
    display: grid;
    color: var(--color-faint);
    transition: rotate var(--motion-fast) var(--ease-out);
  }

  .chevron.open {
    rotate: 90deg;
  }

  /* Aligned with the names above it, past the icon column. */
  .hides {
    max-block-size: 184px;
    margin: 0 0 2px;
    padding: 0;
    padding-inline-start: calc(var(--menu-item-inset) + 26px);
    overflow: auto;
    list-style: none;
  }

  .hides li {
    display: flex;
    align-items: center;
    gap: 6px;
    min-block-size: 28px;
    padding-inline-end: 4px;
  }

  .name {
    flex: 1;
    min-inline-size: 0;
    overflow: hidden;
    color: var(--color-text);
    font-size: var(--text-caption);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .restore {
    display: grid;
    flex: none;
    place-items: center;
    inline-size: 22px;
    block-size: 22px;
    border: 0;
    border-radius: var(--radius-inset);
    background: transparent;
    color: var(--color-faint);
    cursor: default;
  }

  .restore:focus-visible {
    outline: 2px solid var(--color-ring);
    outline-offset: -2px;
  }

  .restore:hover:not(:disabled) {
    background: var(--row-hover);
    color: var(--color-text);
  }

  .all {
    padding: 2px 0;
    border: 0;
    background: transparent;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--text-caption);
    cursor: default;
  }

  .all:focus-visible {
    outline: 2px solid var(--color-ring);
    outline-offset: -2px;
  }

  .all:hover:not(:disabled) {
    color: var(--color-text);
  }

  .modes {
    display: flex;
    flex-direction: column;
  }

  .mode-mark {
    flex: none;
    inline-size: 14px;
    block-size: 14px;
    margin-inline: 1px;
    border: 1.5px solid var(--color-faint);
    border-radius: 50%;
  }

  .mode-mark[data-checked] {
    border-color: var(--color-accent, var(--color-text));
    background: radial-gradient(
      circle,
      var(--color-accent, var(--color-text)) 0 4px,
      transparent 5px
    );
  }

  .failure {
    margin: 2px var(--menu-item-inset) 4px;
    color: var(--color-warning);
    font-size: var(--text-caption);
  }
</style>
