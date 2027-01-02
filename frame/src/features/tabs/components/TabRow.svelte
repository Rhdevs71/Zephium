<script lang="ts" module>
  // Rows past the first screenful share the last beat anyway; leaving them
  // out of the entrance keeps launch from animating hundreds of layers.
  const CASCADE_ROWS = 15;
</script>

<script lang="ts">
  import * as m from "$shared/i18n/messages";
  import {
    Cancel01Icon,
    MusicNote01Icon,
    PictureInPictureOnIcon,
  } from "@hugeicons/core-free-icons";
  import { tabFallbackIcon } from "../lib/tab-icon";
  import type { TabView } from "$shared/ipc/bindings";
  import FavIcon from "$shared/ui/FavIcon";
  import { favicons } from "$domain/favicons";
  import Icon from "$shared/ui/Icon";
  import CaptureControl from "$shared/ui/CaptureControl";
  import AudioControl from "$shared/ui/AudioControl";
  import { tabs } from "$domain/tabs";
  import { profiles } from "$domain/profiles";
  import { preferences } from "$domain/preferences";
  import { closeOnMiddleClick } from "../lib/middle-click";

  let {
    cascade = 0,
    tab,
    active,
    grouped = false,
    selected = false,
    multiSelecting = false,
    depth = 0,
    closable = true,
    class: className = "",
    splitCandidate,
    onSelect,
    onClose,
    onContextMenu,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onPointerCancel,
  }: {
    /** This row's place in the launch cascade. */
    cascade?: number;
    tab: TabView;
    active: boolean;
    grouped?: boolean;
    selected?: boolean;
    multiSelecting?: boolean;
    depth?: number;
    closable?: boolean;
    class?: string;
    splitCandidate: boolean;
    onSelect: (id: string, event: MouseEvent) => void;
    onClose: (id: string) => void;
    onContextMenu: (event: MouseEvent, tab: TabView) => void;
    onPointerDown: (event: PointerEvent, tab: TabView) => void;
    onPointerMove: (event: PointerEvent) => void;
    onPointerUp: (event: PointerEvent) => void;
    onPointerCancel: (event: PointerEvent) => void;
  } = $props();

  // Optional camouflage: in a private session the row shows a neutral
  // label and no site icon, so a glance at the column reveals nothing.
  // The tab itself, its tooltip target and history behaviour are untouched.
  const disguised = $derived(
    profiles.inPrivate() && preferences.value("ui.private-disguise") === "true",
  );
  const shownTitle = $derived(disguised ? m.private_tab_disguised() : tab.title);

  function closeTab(event: MouseEvent) {
    event.stopPropagation();
    onClose(tab.id);
  }

  // A tab with no page yet is a different thing from a page whose site simply
  // supplies no icon, and the row should say which.
  let fallback = $derived(tabFallbackIcon(tab.content));
  let indent = $derived(grouped ? 8 : 8 + Math.min(depth, 8) * 13);
  // Manual media offers at the row's end: audio only while the tab makes
  // sound, picture in picture while its media can take it.
  let mediaActions = $derived((tab.audio ? 1 : 0) + (tab.pip ? 1 : 0));
  let mediaEnd = $derived((closable ? 28 : 4) + (tab.capture ? 26 : 0));
</script>

<li
  data-motion-key={`tab:${tab.id}`}
  data-plate
  data-basunanda-tab-id={tab.id}
  data-basunanda-tab-url={tab.url ?? ""}
  data-basunanda-projection-revision={tab.projection_revision}
  data-audio-host
  class={["browse-tab", grouped && "browse-tab-grouped", className]}
  data-selected={active}
  data-multi-selected={selected || undefined}
  data-split-candidate={splitCandidate}
  data-cascade={cascade < CASCADE_ROWS || undefined}
  style:--cascade={cascade}
  style:--tab-media-width={`${mediaActions * 23}px`}
>
  <button
    type="button"
    class="tab-open"
    style:padding-inline-start={`${indent}px`}
    aria-current={active ? "page" : undefined}
    aria-pressed={multiSelecting ? selected : undefined}
    aria-label={shownTitle || m.untitled_tab()}
    oncontextmenu={(event) => onContextMenu(event, tab)}
    onpointerdown={(event) => onPointerDown(event, tab)}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={onPointerCancel}
    onclick={(event) => onSelect(tab.id, event)}
    {...closable ? closeOnMiddleClick(() => onClose(tab.id)) : {}}
  >
    <FavIcon
      image={disguised ? null : favicons.image(tab.icon)}
      tone={favicons.tone(tab.icon)}
      loading={tab.loading}
      size={16}
      lit={active}
      {fallback}
      notched={!!tab.audio}
    />
    <!-- The sentinel always carries the exact title native verifies before
         presenting the page; camouflage only covers it presentationally. -->
    <span data-basunanda-tab-label class="tab-label" class:camouflaged={disguised}>{tab.title}</span
    >
    {#if disguised}
      <span class="tab-label" aria-hidden="true">{shownTitle}</span>
    {/if}
  </button>
  {#if tab.audio}
    <AudioControl
      audio={tab.audio}
      size={16}
      offset={indent}
      onToggle={(muted) => void tabs.setMuted(tab.id, muted)}
    />
  {/if}
  {#if tab.capture}
    <span class="tab-status" style:margin-inline-end={closable ? "28px" : "4px"}>
      <CaptureControl
        site={tab.url ?? tab.title}
        capture={tab.capture}
        onOpen={(x, y) => tabs.openMediaMenu(tab.id, x, y)}
      />
    </span>
  {/if}
  {#if mediaActions > 0}
    <span
      class="tab-media"
      data-active={tab.audio?.audio_only || tab.pip?.in_pip || undefined}
      style:inset-inline-end={`${mediaEnd}px`}
    >
      {#if tab.audio}
        <button
          type="button"
          class="tab-media-action"
          aria-label={m.tab_audio_only()}
          aria-pressed={tab.audio.audio_only}
          title={m.tab_audio_only()}
          onclick={() => void tabs.setAudioOnly(tab.id, !tab.audio!.audio_only)}
        >
          <Icon icon={MusicNote01Icon} size={13} />
        </button>
      {/if}
      {#if tab.pip}
        <button
          type="button"
          class="tab-media-action"
          aria-label={m.media_pip()}
          aria-pressed={tab.pip.in_pip}
          title={m.media_pip()}
          onclick={() => void tabs.togglePictureInPicture(tab.id)}
        >
          <Icon icon={PictureInPictureOnIcon} size={13} />
        </button>
      {/if}
    </span>
  {/if}
  {#if closable}
    <button
      type="button"
      aria-label={m.close_named_tab({ title: shownTitle || m.untitled_tab() })}
      title={m.close_tab()}
      class="tab-close"
      onclick={closeTab}
    >
      <Icon icon={Cancel01Icon} size={12} />
    </button>
  {/if}
</li>

<style>
  /*
    The close control is absolutely positioned rather than reserved in the
    layout. Reserving it cost 28px of every row permanently to a button that
    is invisible until hover, which at 240px is the difference between a
    readable title and one that dies mid-word.
  */
  .browse-tab {
    position: relative;
    display: flex;
    align-items: center;
    height: var(--row-sidebar);
    border-radius: var(--radius-row);
    color: var(--color-label-secondary);
    font-size: var(--sidebar-row-text);
    font-weight: var(--sidebar-row-weight);
    letter-spacing: -0.005em;
    transition:
      background-color var(--motion-fast) var(--ease-out),
      box-shadow var(--motion-fast) var(--ease-out),
      color var(--motion-base) var(--ease-out);
  }

  .browse-tab-grouped {
    border-radius: 0;
  }

  .browse-tab:not([data-selected="true"]):hover {
    background: var(--row-hover);
    color: var(--color-text);
  }

  /* Only the current tab is fully lit, and it is the one row genuinely above
     the column. The rest sit a step back so the list reads as one surface. */
  .browse-tab[data-selected="true"] {
    background: var(--row-active);
    color: var(--color-row-current, var(--color-text));
    font-weight: var(--sidebar-row-weight-current);
  }

  .browse-tab[data-selected="true"]:not(.browse-tab-grouped) {
    box-shadow: var(--row-rim);
  }

  .browse-tab[data-split-candidate="true"] {
    box-shadow: inset 0 0 0 1px var(--color-accent);
  }

  .browse-tab[data-multi-selected="true"],
  .browse-tab[data-multi-selected="true"]:hover {
    background: color-mix(in srgb, var(--color-accent) 16%, var(--row-active));
    box-shadow: inset 0 0 0 1px var(--color-accent);
    color: var(--color-text);
  }

  .browse-tab[data-multi-selected="true"][data-selected="true"] {
    box-shadow: inset 0 0 0 2px var(--color-accent);
  }

  .tab-open {
    display: flex;
    flex: 1;
    align-items: center;
    align-self: stretch;
    gap: 10px;
    min-width: 0;
    padding-inline-end: 4px;
    border: 0;
    border-radius: inherit;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: start;
    cursor: default;
  }

  /* The ring sits inside the row: outside it, it would collide with the
     rows above and below at a 4px gap. */
  .tab-open:focus-visible {
    outline-offset: -2px;
  }

  /*
    A title clipped with an ellipsis reads as a failure; the same title
    dissolving into the row's edge reads as a deliberate edge. The fade is
    always applied — on a short title the gradient falls past the last glyph,
    so it costs nothing and needs no overflow measurement.
  */
  .tab-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    mask-image: var(--mask-fade-end);
    transition: margin-inline-end var(--motion-fast) var(--ease-out);
  }

  .tab-label:dir(rtl) {
    mask-image: var(--mask-fade-end-rtl);
  }

  /* Camouflage covers the exact-title sentinel; the neutral label beside
     it is what a glance at the column sees. */
  .tab-label.camouflaged {
    display: none;
  }

  /* While the close control shows, the title dissolves before it rather than
     running underneath it. */
  .browse-tab:is(:hover, :focus-within) .tab-label,
  :global([data-close-buttons="always"]) .browse-tab:has(.tab-close) .tab-label {
    margin-inline-end: 22px;
  }

  /* The same reserve while an offer is on: it stays visible at rest, so
     the title must end before it without hover too, and hovering then
     moves nothing. The offers already sit clear of the close control
     and the capture indicator, so this one reserve covers both. */
  .browse-tab:is(:hover, :focus-within):has(.tab-media) .tab-label,
  .browse-tab:has(.tab-media[data-active]) .tab-label {
    margin-inline-end: calc(22px + var(--tab-media-width, 0px));
  }

  /* Manual media offers share the close control's terms: shown under
     the pointer or keyboard, and kept while one of them is on so the
     state is told without hovering. Only then — or under the pointer —
     does the title reserve their width, above. */
  .tab-media {
    position: absolute;
    display: flex;
    gap: 2px;
    opacity: 0;
    visibility: hidden;
    transition:
      opacity var(--motion-fast) var(--ease-out),
      visibility var(--motion-fast);
  }

  .browse-tab:is(:hover, :focus-within) .tab-media,
  .tab-media[data-active] {
    opacity: 1;
    visibility: visible;
  }

  .tab-media-action {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 21px;
    height: 21px;
    border: 0;
    border-radius: var(--radius-inset);
    background: transparent;
    color: var(--color-faint);
    cursor: default;
    transition:
      background-color var(--motion-fast) var(--ease-out),
      color var(--motion-fast) var(--ease-out);
  }

  .tab-media-action:hover {
    background: var(--row-pressed);
    color: var(--color-text);
  }

  .tab-media-action[aria-pressed="true"] {
    color: var(--color-accent);
  }

  .tab-status {
    display: flex;
    flex: none;
    align-items: center;
    gap: 2px;
  }

  .tab-close {
    position: absolute;
    inset-inline-end: 5px;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 21px;
    height: 21px;
    border: 0;
    border-radius: var(--radius-inset);
    background: transparent;
    color: var(--color-faint);
    opacity: 0;
    cursor: default;
    transition:
      opacity var(--motion-fast) var(--ease-out),
      background-color var(--motion-fast) var(--ease-out),
      color var(--motion-fast) var(--ease-out);
  }

  .tab-close:hover {
    background: var(--row-pressed);
    color: var(--color-text);
  }

  :global([data-close-buttons="always"]) .tab-close,
  .tab-close:focus-visible {
    opacity: 1;
  }

  .browse-tab:hover .tab-close {
    opacity: 1;
  }

  @media (forced-colors: active) {
    .browse-tab[data-multi-selected="true"] {
      outline: 2px solid Highlight;
      outline-offset: -2px;
    }

    .tab-label {
      mask-image: none;
    }
  }
</style>
