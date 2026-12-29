<script lang="ts">
  import * as m from "$shared/i18n/messages";
  import { rememberScroll } from "$shared/ui/scroll-memory";
  import { Add01Icon, IncognitoIcon } from "@hugeicons/core-free-icons";
  import { tabs } from "$domain/tabs";
  import { commands } from "$shared/ipc/bindings";
  import Icon from "$shared/ui/Icon";
  import type { SidebarEntry } from "../lib/sidebar-model";
  import TabList from "./TabList.svelte";
  import TabSelectionBar from "./TabSelectionBar.svelte";
  import { TabSelection } from "../lib/tab-selection.svelte";
  import SpaceBar from "./SpaceBar.svelte";
  import SpacePeek from "./SpacePeek.svelte";
  import { remember } from "../lib/space-memory";
  import { arrive, spaceSwipe, stepSpace } from "../lib/space-swipe";
  import { openOnBackgroundMiddleClick } from "../lib/middle-click";
  import { untrack, type Snippet } from "svelte";

  let {
    pinned,
    today,
    splitting,
    onSelect,
    extras,
    variant = "column",
  }: {
    /** Across the top: one tab row, the plus after the last tab, and the
     *  space chip closing the row before the window controls. */
    variant?: "column" | "top";
    pinned: SidebarEntry[];
    today: SidebarEntry[];
    splitting: boolean;
    onSelect: (id: string) => void;
    /** Set beside the way to open a tab: pinned extensions. */
    extras?: Snippet;
  } = $props();

  const selection = new TabSelection();
  const backgroundClick = openOnBackgroundMiddleClick(tabs.open);
  export function clearSelection() {
    selection.clear();
  }

  let pinnedOrder = $state.raw<string[]>([]);
  let todayOrder = $state.raw<string[]>([]);
  const rangeOrder = $derived([...pinnedOrder, ...todayOrder]);
  let spacePanelOpen = $state(false);

  // Private browsing keeps one space, so it has no switcher.
  const spaced = $derived(tabs.profile()?.kind !== "incognito" && tabs.activeSpace() !== undefined);
  const order = $derived(tabs.spaces().map((space) => space.id));
  let stage = $state<HTMLElement>();
  // Across the top the row can overflow; the active tab is never the one
  // left out of sight when it changes or the window narrows.
  $effect(() => {
    if (variant !== "top") return;
    tabs.activeId();
    const reveal = () =>
      stage
        ?.querySelector<HTMLElement>('[data-selected="true"]')
        ?.scrollIntoView({ block: "nearest", inline: "nearest" });
    reveal();
    window.addEventListener("resize", reveal);
    return () => window.removeEventListener("resize", reveal);
  });
  let sheet = $state<HTMLElement>();
  // The neighbours are drawn only while a swipe has them in view.
  let peeking = $state(false);
  const at = $derived(order.indexOf(tabs.activeSpaceId() ?? ""));
  const before = $derived(at > 0 ? tabs.spaces()[at - 1] : undefined);
  const after = $derived(at !== -1 ? tabs.spaces()[at + 1] : undefined);
  // What a space shows is kept, so that it can be drawn beside the next one.
  $effect(() => {
    const id = tabs.activeSpaceId();
    const nodes = tabs.sidebarNodes();
    const all = tabs.tabs();
    const active = tabs.activeId();
    const spaces = tabs.spaces();
    if (id) untrack(() => remember(id, { nodes, tabs: all, active }, spaces));
  });
  const canStep = (step: 1 | -1) => {
    const at = order.indexOf(tabs.activeSpaceId() ?? "");
    return spaced && at !== -1 && at + step >= 0 && at + step < order.length;
  };
  // Whatever moved the window to another space, the list arrives from the
  // side that space stands on.
  let shownSpace: string | null = null;
  $effect(() => {
    const next = tabs.activeSpaceId();
    untrack(() => {
      const from = shownSpace === null ? -1 : order.indexOf(shownSpace);
      const to = next === null ? -1 : order.indexOf(next);
      if (shownSpace !== null && next !== shownSpace && from !== -1 && to !== -1)
        arrive(stage, to > from ? 1 : -1);
      shownSpace = next;
    });
  });
</script>

<!--
  The only scrolling region in the chrome. Everything above it is pinned so a
  long tab list can never push a scrollbar up alongside the navigation row.

  Pinned tabs are separated by a rule rather than a heading: the rule says
  "these stay" without spending a row on a word, and the rows themselves carry
  the difference by having no close control.
-->
<!-- Opening a tab never scrolls away with the tabs it adds to. In a spaced
     sidebar the plus sits at the end of the rail (see SpaceBar); without
     spaces new tabs join the bottom of the list, so the plus follows them. -->
{#snippet spaceBar()}{#if spaced}<SpaceBar
      extras={variant === "top" ? undefined : extras}
      onOpenChange={(open) => (spacePanelOpen = open)}
    />{/if}{/snippet}
{#if variant === "column"}{@render spaceBar()}{/if}

{#snippet stageBody()}
  <div
    bind:this={stage}
    class="space-stage"
    use:spaceSwipe={{
      canStep: variant === "top" ? () => false : canStep,
      step: stepSpace,
      sheet: () => sheet,
      peek: (on) => (peeking = on),
    }}
  >
    <div bind:this={sheet} class="space-sheet">
      {#if peeking && before}<SpacePeek space={before} side="prev" />{/if}
      <div
        data-sheet="current"
        data-tabs-drop
        data-under-panel
        use:rememberScroll={`${tabs.profile()?.id}/${tabs.activeSpaceId()}/tabs`}
        class="tab-scroller scroll-edges"
        data-glide-scroller
        {...backgroundClick}
      >
        <TabList
          {selection}
          {rangeOrder}
          onVisibleOrder={(order) => (pinnedOrder = order)}
          selectionEscapeBlocked={spacePanelOpen}
          entries={pinned}
          variant={variant === "top" ? "top" : "list"}
          section="pinned"
          label={m.pinned_tabs()}
          cascadeFrom={1}
          {splitting}
          {onSelect}
        />

        {#if pinned.length > 0}
          <div class="tab-divider" aria-hidden="true"></div>
        {/if}

        <TabList
          {selection}
          {rangeOrder}
          onVisibleOrder={(order) => (todayOrder = order)}
          selectionEscapeBlocked={spacePanelOpen}
          entries={today}
          variant={variant === "top" ? "top" : "list"}
          section="today"
          label={m.open_tabs()}
          cascadeFrom={pinned.length + 1}
          {splitting}
          {onSelect}
        />

        {#if !spaced}
          <!-- Below the last row, inside the drop region: the room under it
             stays the end of the list, so a tab dropped here joins the end. -->
          <div class="new-tab-slot" data-cascade style:--cascade={0}>
            <button type="button" class="new-tab" onclick={tabs.open}>
              <Icon icon={Add01Icon} size={16} />
              <span>{m.new_tab()}</span>
            </button>
            {@render extras?.()}
          </div>
          {#if tabs.profile()?.kind !== "incognito"}
            <div class="new-tab-slot" data-cascade style:--cascade={0}>
              <button
                type="button"
                class="new-tab"
                onclick={() => void commands.runCommand("tab.newPrivate").catch(() => {})}
              >
                <Icon icon={IncognitoIcon} size={16} />
                <span>{m.new_private_tab()}</span>
              </button>
            </div>
          {/if}
        {/if}
      </div>
      <TabSelectionBar {selection} />
      {#if peeking && after}<SpacePeek space={after} side="next" />{/if}
    </div>
  </div>
{/snippet}

{#if variant === "top"}
  <div class="top-tab-row">
    {@render stageBody()}
    <button
      type="button"
      class="top-new-tab"
      title={m.new_tab()}
      aria-label={m.new_tab()}
      onclick={tabs.open}><Icon icon={Add01Icon} size={16} /></button
    >
    <span class="top-tab-spacer" aria-hidden="true"></span>
    {@render spaceBar()}
  </div>
{:else}
  {@render stageBody()}
{/if}

<style>
  /* The spaces side by side as one sheet; only the middle one is the list. */
  .space-stage {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    overflow: clip;
  }

  .space-sheet {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .tab-scroller {
    min-height: 0;
    flex: 1;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding-block-end: 4px;
  }

  .tab-divider {
    height: 1px;
    margin: 5px calc(var(--sidebar-inset) + 8px);
    background: var(--color-border);
  }

  .new-tab-slot {
    display: flex;
    flex: 0 1 auto;
    align-items: center;
    gap: 2px;
    min-inline-size: 0;
    padding-inline: var(--sidebar-inset);
    padding-block: 2px calc(var(--sidebar-row-gap) + 2px);
  }

  .new-tab {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-inline-size: 0;
    height: var(--row-sidebar);
    padding-inline: 8px;
    border: 0;
    border-radius: var(--radius-row);
    background: transparent;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--sidebar-row-text);
    font-weight: var(--sidebar-row-weight);
    letter-spacing: -0.005em;
    text-align: start;
    cursor: default;
    outline: none;
    transition:
      background-color var(--motion-fast) var(--ease-out),
      color var(--motion-fast) var(--ease-out);
  }

  .new-tab:hover {
    background: var(--row-hover);
    color: var(--color-label-secondary);
  }

  /* The classic strip's first row: tabs, the plus right after the last
     one, then the space chip held clear of the window controls by the
     caption reserve the shell declares. */
  .top-tab-row {
    display: flex;
    flex: none;
    align-items: flex-end;
    gap: 2px;
    min-width: 0;
    height: 44px;
    padding-inline: 8px var(--caption-reserve, 8px);
  }

  .top-tab-row .space-stage {
    flex: 0 1 auto;
    min-width: 0;
    height: 100%;
  }

  .top-tab-row .space-sheet {
    flex-direction: row;
    align-items: flex-end;
    min-width: 0;
  }

  .top-tab-row .tab-scroller {
    display: flex;
    flex-direction: row;
    align-items: flex-end;
    gap: 2px;
    min-width: 0;
    overflow: auto hidden;
    padding-block: 6px 2px;
    scrollbar-width: none;
  }

  .top-tab-row .tab-divider {
    flex: none;
    width: 1px;
    height: 22px;
    margin: 0 4px;
    align-self: center;
  }

  .top-new-tab {
    display: grid;
    flex: none;
    width: 32px;
    height: 32px;
    margin-block-end: 4px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--color-muted);
    cursor: default;
    place-items: center;
  }

  .top-new-tab:hover,
  .top-new-tab:focus-visible {
    outline: none;
    background: var(--row-hover);
    color: var(--color-text);
  }

  .top-tab-spacer {
    flex: 1;
    min-width: 8px;
    align-self: stretch;
  }

  /* The chip alone closes the row; its own plus and private buttons
     belong to the column, where there is no strip plus. */
  .top-tab-row :global(.space-bar) {
    padding: 0 0 6px;
  }

  .top-tab-row :global(.space-end) {
    display: none;
  }

  .top-tab-row :global(.space-chip) {
    max-width: 180px;
    background: var(--row-hover);
  }

  .top-tab-row .new-tab-slot {
    display: none;
  }

  .top-tab-row :global(.space-panel) {
    inset-inline: auto 0;
    width: min(360px, calc(100vw - 16px));
  }
</style>
