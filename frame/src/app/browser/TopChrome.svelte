<script lang="ts">
  import * as m from "$shared/i18n/messages";
  import {
    ArrowLeft02Icon,
    ArrowRight02Icon,
    Bookmark02Icon,
    Download01Icon,
    EllipsisIcon,
    Refresh01Icon,
    Settings02Icon,
    ShieldCheckIcon,
    SidebarLeftIcon,
  } from "@hugeicons/core-free-icons";
  import { commands } from "$shared/ipc/bindings";
  import { tabs } from "$domain/tabs";
  import { preferences } from "$domain/preferences";
  import { holdChromeModal } from "$domain/surface";
  import { IS_MAC, IS_WINDOWS } from "$shared/platform";
  import { fullscreen } from "$shared/lib/fullscreen.svelte";
  import Icon from "$shared/ui/Icon";
  import IconButton from "$shared/ui/IconButton";
  import Disclosure from "$shared/ui/Disclosure";
  import { AddressField, SiteDetails, SiteHead } from "$features/address";
  import { BlockerShield, HidingBar } from "$features/blocker";
  import { DownloadPulse } from "$features/downloads";
  import { UpdateNotice } from "$features/updates";
  import { ToolShelf } from "$features/dock";
  import { ExtensionsSection, PinnedExtensions } from "$features/extensions";
  import { SidebarBody, type SidebarEntry } from "$features/tabs";
  import { TranslateBar, TranslateButton, translate } from "$features/translate";
  import { PrivateReturn, SidebarNotice, UtilityTray } from "$features/sidebar";
  import Button from "$shared/ui/Button";
  import * as toolHost from "$session/tools.svelte";
  import type { Snippet } from "svelte";

  let {
    pinned,
    today,
    splitting,
    onSelect,
    onSettings,
    onCancelSplit,
    player,
  }: {
    onCancelSplit: () => void;
    player: Snippet<[boolean]>;
    pinned: SidebarEntry[];
    today: SidebarEntry[];
    splitting: boolean;
    onSelect: (id: string) => void;
    onSettings: () => void;
  } = $props();

  let active = $derived(tabs.activeTab());
  let header = $state<HTMLElement>();
  // The strip's native height ends at the toolbar, so a panel opening
  // below it would be cut off by the page. While any disclosure in the
  // strip is open — space switcher, site tray, shields, profile shelf —
  // the chrome holds the page back and draws over the whole window,
  // the same bargain the browser's own dialogs already make.
  $effect(() => {
    if (!header) return;
    let release: (() => void) | null = null;
    const sync = () => {
      const open = header!.querySelector('[aria-expanded="true"], .selection-bar') !== null;
      if (open && !release) release = holdChromeModal();
      if (!open && release) {
        release();
        release = null;
      }
    };
    const observer = new MutationObserver(sync);
    observer.observe(header, {
      attributes: true,
      attributeFilter: ["aria-expanded"],
      childList: true,
      subtree: true,
    });
    sync();
    return () => {
      observer.disconnect();
      release?.();
    };
  });
  let shieldOpen = $state(false);
  // macOS traffic lights own the leading end of the tab row; Windows
  // caption buttons own its trailing end. Both reserves are declared
  // here, once, so the strip never slides under either.
  let captionReserve = $derived(IS_WINDOWS && !fullscreen() ? "146px" : "8px");
  let lightsReserve = $derived(IS_MAC && !fullscreen() ? "var(--traffic-light-inset)" : "0px");

  function openHistoryMenu(forward: boolean, anchor: DOMRect) {
    const id = tabs.activeId();
    if (id) void commands.historyMenuPopup(id, forward, anchor.left, anchor.bottom);
  }

  function openMenu(event: MouseEvent) {
    const target = event.currentTarget;
    if (!(target instanceof HTMLButtonElement)) return;
    const rect = target.getBoundingClientRect();
    void commands.toolsMenuPopup(rect.left, rect.bottom);
  }
</script>

<!--
  The classic strip as its own chrome, not the sidebar stretched across
  the top: a tab row (favicon, title, close; the plus after the last
  tab; the space chip before the window controls), then one toolbar row
  — back, forward, reload, bookmark, the address pill, and the actions
  that act on the page and the browser at its trailing end. Settings is
  always on the toolbar, beside the profile.
-->
<header
  bind:this={header}
  class="top-chrome"
  style:--caption-reserve={captionReserve}
  style:--lights-reserve={lightsReserve}
  aria-label={m.ui_navigation()}
>
  <div class="top-tab-strip" data-tauri-drag-region="deep">
    <SidebarBody variant="top" {pinned} {today} {splitting} {onSelect} />
  </div>
  <div class="top-toolbar">
    <div class="top-nav" role="group" aria-label={m.ui_navigation()}>
      <IconButton
        icon={ArrowLeft02Icon}
        label={m.ui_back()}
        shape="rounded"
        buttonSize={32}
        size={16}
        disabled={active?.can_go_back !== true}
        onclick={tabs.backActive}
        onmenu={(anchor) => openHistoryMenu(false, anchor)}
      />
      <IconButton
        icon={ArrowRight02Icon}
        label={m.ui_forward()}
        shape="rounded"
        buttonSize={32}
        size={16}
        disabled={active?.can_go_forward !== true}
        onclick={tabs.forwardActive}
        onmenu={(anchor) => openHistoryMenu(true, anchor)}
      />
      <IconButton
        icon={Refresh01Icon}
        label={m.ui_reload()}
        shape="rounded"
        buttonSize={32}
        size={16}
        disabled={active === undefined}
        onclick={tabs.reloadActive}
      />
      <IconButton
        icon={Bookmark02Icon}
        label={m.command_bookmark_add()}
        shape="rounded"
        buttonSize={32}
        size={16}
        disabled={!active?.url}
        onclick={() => void commands.runCommand("bookmark.add").catch(() => {})}
      />
    </div>
    <div class="top-address">
      <AddressField>
        {#snippet trailing(page)}
          <TranslateButton />
          <UtilityTray
            label={page === null
              ? m.utilities()
              : page.warning
                ? m.site_info_label_status({ status: page.warning })
                : m.site_info_label()}
            warning={page?.warning}
          >
            {#snippet children(open)}
              {#snippet siteHead(name: string | null, control?: Snippet)}
                <SiteHead {page} label={name}>{@render control?.()}</SiteHead>
              {/snippet}
              <BlockerShield {open} head={page ? siteHead : undefined} />
              <ExtensionsSection />
              <SiteDetails {page} {open} />
            {/snippet}
          </UtilityTray>
        {/snippet}
      </AddressField>
    </div>
    {#if translate.barVisible()}
      <TranslateBar
        inline
        offer={translate.currentOffer()}
        state={translate.currentState()}
        target={translate.currentTarget()}
        onaccept={() => void translate.accept()}
        ondismiss={() => translate.dismiss()}
        onrestore={() => void translate.restore()}
      />
    {/if}
    <span class="top-inline"><HidingBar /><SidebarNotice /></span>
    {#if splitting}
      <span class="top-split" aria-live="polite"
        >{m.choose_split()}<Button variant="ghost" onclick={onCancelSplit}
          >{m.action_cancel()}</Button
        ></span
      >
    {/if}
    <div class="top-actions">
      {@render player(true)}
      <PrivateReturn compact />
      {#if tabs.profile()?.id}<DownloadPulse profile={tabs.profile()!.id} />{/if}
      <UpdateNotice view="glyph" />
      <PinnedExtensions />
      <IconButton
        icon={SidebarLeftIcon}
        label={m.tab_layout_sidebar()}
        shape="rounded"
        buttonSize={32}
        size={16}
        onclick={() => void preferences.set("ui.tab-layout", "sidebar")}
      />
      <Disclosure
        label={m.site_info_blocking()}
        align="end"
        triggerClass="top-shield-trigger"
        panelClass="top-shield-panel sidebar-softens"
        onopen={() => (shieldOpen = true)}
        onclose={() => (shieldOpen = false)}
      >
        {#snippet trigger()}<Icon icon={ShieldCheckIcon} size={16} />{/snippet}
        <BlockerShield open={shieldOpen} />
      </Disclosure>
      <IconButton
        icon={Download01Icon}
        label={m.menu_downloads()}
        shape="rounded"
        buttonSize={32}
        size={16}
        active={toolHost.activeTool() === "downloads"}
        onclick={() =>
          toolHost.activeTool() === "downloads" ? toolHost.close() : toolHost.open("downloads")}
      />
      <IconButton
        icon={Settings02Icon}
        label={m.command_browser_settings()}
        shape="rounded"
        buttonSize={32}
        size={16}
        onclick={onSettings}
      />
      <span class="top-profile"><ToolShelf compact roomy /></span>
      <IconButton
        icon={EllipsisIcon}
        label={m.ui_sidebar_options()}
        shape="rounded"
        buttonSize={32}
        size={16}
        haspopup
        onclick={openMenu}
      />
    </div>
  </div>
</header>

<style>
  /* One chrome ground for the strip and the toolbar, the same token the
     sidebar stands on, with a clear rule where the page begins. */
  .top-chrome {
    flex: none;
    height: var(--top-strip-height);
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--color-chrome);
    color: var(--color-text);
    border-block-end: 1px solid var(--color-border-strong);
    user-select: none;
  }

  .top-tab-strip {
    min-width: 0;
    padding-inline-start: var(--lights-reserve, 0);
  }

  .top-toolbar {
    display: flex;
    flex: 1;
    background: var(--color-surface);
    align-items: center;
    gap: 6px;
    min-width: 0;
    padding-inline: 8px;
    padding-block-end: 6px;
  }

  .top-nav,
  .top-actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: 2px;
  }

  .top-address {
    flex: 1;
    min-width: 0;
  }

  /* The address is one pill on the toolbar row, its text at the start
     like every classic browser; the sidebar's centred resting text and
     bottom padding belong to the column. */
  .top-address :global(form[role="search"]) {
    padding-block-end: 0;
  }

  .top-address :global(.address-field) {
    height: 36px;
    border-radius: 999px;
    background: var(--color-chrome);
  }

  .top-address :global(.address-field input[data-basunanda-address]) {
    text-align: start !important;
    direction: ltr !important;
    padding-inline-start: 8px !important;
  }

  /* The tray trigger is always present on the toolbar, not waiting for
     a pointer to enter a column that is not there. */
  .top-address :global(.utilities-trigger) {
    opacity: 1;
  }

  .top-address :global(.utilities-panel.ui-disclosure-panel) {
    inline-size: min(380px, calc(100vw - 16px));
  }

  .top-actions :global(.top-shield-trigger) {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: var(--radius-inset);
    background: transparent;
    color: var(--color-label-secondary);
    cursor: default;
    outline: none;
  }

  .top-actions :global(.top-shield-trigger:hover),
  .top-actions :global(.top-shield-trigger[data-state="open"]) {
    background: var(--row-hover);
    color: var(--color-text);
  }

  .top-actions :global(.top-shield-trigger:focus-visible) {
    box-shadow: var(--shadow-field-focus);
  }

  .top-actions :global(.top-shield-panel.ui-disclosure-panel) {
    inline-size: min(360px, calc(100vw - 16px));
    max-block-size: calc(100vh - 120px);
    padding: var(--menu-pad);
    overflow-y: auto;
  }

  /* The profile case sits on the toolbar at toolbar size, and its stack
     opens downward from the strip instead of rising from a dock. */
  .top-profile {
    display: flex;
    align-items: center;
  }

  .top-profile :global(.case) {
    width: 32px;
    height: 32px;
  }

  .top-profile :global(.shelf-stack) {
    top: calc(100% + 8px);
    bottom: auto;
    inset-inline: auto 0;
    transform-origin: top right;
  }

  .top-inline {
    display: contents;
  }

  .top-inline :global(.hiding),
  .top-inline :global(.notice) {
    margin: 0;
    max-width: 340px;
  }

  .top-split {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
    color: var(--color-accent);
    font-size: 12px;
    white-space: nowrap;
  }

  /* Tabs on the strip: favicon, ellipsised title, close always shown;
     the active tab is the surface pill lifted off the chrome ground. */
  .top-chrome :global(.browse-tab) {
    height: 38px;
    border-start-start-radius: calc(var(--radius-row) * 0.75);
    border-start-end-radius: calc(var(--radius-row) * 0.75);
    border-end-start-radius: 0;
    border-end-end-radius: 0;
    font-size: 13px;
    color: var(--color-label-secondary);
  }

  .top-chrome :global(.browse-tab:not([data-selected="true"])) {
    box-shadow: inset -1px 0 0 var(--color-border);
  }

  .top-chrome :global(.browse-tab[data-selected="true"]) {
    background: var(--color-surface);
    color: var(--color-text);
    box-shadow: var(--row-rim), var(--shadow-card);
  }

  .top-chrome :global(.tab-open) {
    gap: 8px;
    padding-inline-start: 10px !important;
    padding-inline-end: 26px;
    border-radius: inherit;
  }

  .top-chrome :global(.tab-label) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    mask-image: none;
    margin-inline-end: 0;
  }

  .top-chrome :global(.tab-close) {
    opacity: 1;
  }

  .top-chrome :global(.folder-row) {
    flex: 0 0 auto;
  }

  /* Multi-select keeps its bar, floating under the strip. */
  .top-chrome :global(.selection-bar) {
    position: absolute;
    top: calc(var(--top-strip-height) + 8px);
    inset-inline-end: 12px;
    z-index: 40;
  }
</style>
