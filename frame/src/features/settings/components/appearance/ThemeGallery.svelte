<script lang="ts">
  import * as m from "$shared/i18n/messages";
  import { palette, type Mode, type Seeds } from "$domain/appearance";
  import type { ThemeEditor } from "../../lib/theme-editor.svelte";

  let { editor, mode }: { editor: ThemeEditor; mode: Mode } = $props();

  type Card = { id: string; name: string; seeds: Seeds; ground: string; from?: string };
  let cards = $derived.by((): Card[] => {
    const list: Card[] = palette.presets.map((entry) => ({
      id: entry.id,
      name: entry.name,
      seeds: entry[mode],
      ground: entry.ground[mode],
    }));
    const custom = editor.custom;
    if (custom)
      list.push({
        id: palette.CUSTOM_THEME,
        name: m.look_custom(),
        seeds: custom[mode],
        ground: custom.from
          ? (palette.preset(custom.from)?.ground[mode] ?? custom[mode].bg)
          : custom[mode].bg,
        from: custom.from ? palette.preset(custom.from)?.name : undefined,
      });
    return list;
  });
  let grid: HTMLDivElement;

  // A radio group: one tab stop, arrows move the choice.
  function key(event: KeyboardEvent) {
    const steps: Record<string, number> = {
      ArrowRight: 1,
      ArrowDown: columns(),
      ArrowLeft: -1,
      ArrowUp: -columns(),
    };
    let step = steps[event.key];
    if (step === undefined) return;
    // The row runs right to left in RTL, so a sideways arrow steps the way it
    // points there; up and down keep their meaning.
    const sideways = event.key === "ArrowRight" || event.key === "ArrowLeft";
    if (sideways && getComputedStyle(grid).direction === "rtl") step = -step;
    event.preventDefault();
    const index = cards.findIndex((card) => card.id === editor.selected);
    const next = cards[Math.min(cards.length - 1, Math.max(0, index + step))];
    if (!next || next.id === editor.selected) return;
    editor.choose(next.id);
    grid.querySelector<HTMLElement>(`[data-theme-id="${next.id}"]`)?.focus();
  }

  function columns(): number {
    return getComputedStyle(grid).gridTemplateColumns.split(" ").length;
  }
</script>

<div
  class="gallery"
  role="radiogroup"
  aria-label={m.look_theme()}
  tabindex="-1"
  bind:this={grid}
  onkeydown={key}
  data-setting="appearance.palette"
>
  {#each cards as card (card.id)}
    {@const chosen = editor.selected === card.id}
    <button
      type="button"
      role="radio"
      class="card"
      aria-checked={chosen}
      tabindex={chosen ? 0 : -1}
      data-theme-id={card.id}
      onclick={() => editor.choose(card.id)}
    >
      <span
        class="swatch"
        style:--bg={card.seeds.bg}
        style:--fg={card.seeds.fg}
        style:--accent={card.seeds.accent}
        style:--ground={card.ground}
        aria-hidden="true"
      >
        <span class="mini">
          <span class="mini-side">
            <span class="mini-logo"></span>
            <span class="mini-tab active"><i></i><b></b></span>
            <span class="mini-tab"><i></i><b></b></span>
            <span class="mini-tab"><i></i><b></b></span>
            <span class="mini-new"></span>
          </span>
          <span class="mini-main">
            <span class="mini-addr"
              ><i class="mini-lock"></i><b class="mini-url"></b><span class="caret"></span></span
            >
            <span class="mini-page">
              <span class="mini-title"></span>
              <span class="mini-line"></span>
              <span class="mini-line short"></span>
              <span class="mini-action"></span>
            </span>
          </span>
        </span>
      </span>
      <span class="name">{card.name}</span>
      {#if card.from}<span class="from">{m.look_based_on({ name: card.from })}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .gallery {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(136px, 1fr));
    gap: 16px 14px;
    padding: 18px;
    outline: none;
  }

  .card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 7px;
    min-width: 0;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--color-label-secondary);
    font: inherit;
    font-size: var(--text-label);
    cursor: default;
  }

  .card:focus-visible {
    outline: none;
  }

  /* The theme as the browser it would paint: a miniature window in the
     theme's own ground, sidebar, ink and accent, so the choice reads as
     the chrome and page together rather than three loose colours. */
  .swatch {
    display: block;
    box-sizing: border-box;
    width: 100%;
    aspect-ratio: 1.5;
    padding: 7px;
    overflow: hidden;
    border-radius: var(--radius-row);
    background: var(--ground);
    box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--fg) 14%, transparent);
    transition:
      box-shadow var(--motion-fast) var(--ease-out),
      scale var(--motion-slow) var(--ease-spring);
  }

  .card:active .swatch {
    scale: 0.97;
  }

  .mini {
    display: flex;
    gap: 6px;
    height: 100%;
  }

  .mini-side {
    display: flex;
    flex: 0 0 30%;
    flex-direction: column;
    gap: 4px;
    padding: 6px 5px;
    border-radius: 5px;
    background: var(--bg);
    box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--fg) 10%, transparent);
  }

  .mini-logo {
    width: 9px;
    height: 9px;
    margin: 1px 2px 4px;
    border-radius: 50% 50% 50% 4px;
    background: var(--accent);
  }

  .mini-tab {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 4px;
    border-radius: 5px;
  }

  .mini-tab.active {
    background: color-mix(in oklab, var(--fg) 10%, var(--bg));
    box-shadow: inset 2px 0 0 var(--accent);
  }

  .mini-tab i {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--fg) 45%, var(--bg));
  }

  .mini-tab.active i {
    background: var(--accent);
  }

  .mini-tab b {
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--fg) 38%, var(--bg));
  }

  .mini-tab.active b {
    background: color-mix(in oklab, var(--fg) 72%, var(--bg));
  }

  .mini-new {
    width: 8px;
    height: 8px;
    margin: 2px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.5px color-mix(in oklab, var(--fg) 40%, transparent);
  }

  .mini-main {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .mini-addr {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 5px 7px;
    border-radius: 999px;
    background: var(--bg);
    box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--fg) 10%, transparent);
  }

  .mini-lock {
    flex: none;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--accent);
  }

  .mini-url {
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--fg) 55%, var(--bg));
  }

  .caret {
    flex: none;
    width: 2px;
    height: 9px;
    border-radius: 1px;
    background: var(--accent);
  }

  .mini-page {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 5px;
    padding: 8px;
    border-radius: 5px;
    background: var(--bg);
    box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--fg) 8%, transparent);
  }

  .mini-title {
    width: 58%;
    height: 6px;
    border-radius: 3px;
    background: var(--fg);
  }

  .mini-line {
    width: 92%;
    height: 4px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--fg) 34%, var(--bg));
  }

  .mini-line.short {
    width: 64%;
  }

  .mini-action {
    width: 34%;
    height: 10px;
    margin-top: auto;
    border-radius: 999px;
    background: var(--accent);
  }

  @media (prefers-reduced-motion: no-preference) {
    .card:hover .caret {
      animation: caret 1.1s steps(1, end) infinite;
    }

    .mini {
      transition: translate var(--motion-slow) var(--ease-spring);
    }

    .card:hover .mini {
      translate: 0 -2px;
    }
  }

  @keyframes caret {
    50% {
      opacity: 0;
    }
  }

  /* Chosen: a gap in the card's own colour, then the lit ring, which is ink
     in light. */
  .card[aria-checked="true"] .swatch {
    box-shadow:
      inset 0 0 0 1px color-mix(in oklab, var(--fg) 12%, transparent),
      0 0 0 2px var(--color-surface),
      0 0 0 3.5px var(--color-lit);
  }

  .card:focus-visible .swatch {
    box-shadow:
      inset 0 0 0 1px color-mix(in oklab, var(--fg) 12%, transparent),
      0 0 0 2px var(--color-surface),
      0 0 0 3.5px var(--color-ring);
  }

  .name {
    max-width: 100%;
    overflow: hidden;
    line-height: 15px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card[aria-checked="true"] .name {
    color: var(--color-text);
    font-weight: 600;
  }

  .from {
    margin-block-start: -5px;
    color: var(--color-faint);
    font-size: var(--text-caption);
    line-height: 14px;
  }

  @media (forced-colors: active) {
    .card[aria-checked="true"] .swatch {
      outline: 2px solid Highlight;
      outline-offset: 2px;
    }
  }
</style>
