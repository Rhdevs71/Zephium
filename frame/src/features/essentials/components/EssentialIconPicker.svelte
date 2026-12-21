<!--
  The mark an Essential wears instead of its favicon: the same curated
  symbols and typed emoji a space can wear. Picking applies at once and
  closes; the tile keeps the page title as its name either way.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import * as m from "$shared/i18n/messages";
  import { UnavailableIcon } from "@hugeicons/core-free-icons";
  import type { SpaceIconView, TabView } from "$shared/ipc/bindings";
  import { SPACE_SYMBOLS, emojiOf } from "$shared/lib/icon-look";
  import { tabs } from "$domain/tabs";
  import Icon from "$shared/ui/Icon";

  let { tab, onclose }: { tab: TabView; onclose: () => void } = $props();

  // Seeded from the tab's current mark once, on open; typing owns it after.
  let emoji = $state(
    untrack(() => (tab.custom_icon?.kind === "emoji" ? tab.custom_icon.text : "")),
  );
  let failed = $state(false);

  async function pick(icon: SpaceIconView | null) {
    const result = await tabs.setIcon(tab.id, icon);
    if (result.outcome === "applied" || result.outcome === "deferred" || result.outcome === "no_op")
      onclose();
    else failed = true;
  }

  function typeEmoji(text: string) {
    emoji = text;
    const found = emojiOf(text);
    if (found) void pick({ kind: "emoji", text: found });
  }
</script>

<div class="backdrop" role="presentation" onclick={onclose}></div>
<div class="picker" role="dialog" aria-label={m.essential_icon_title({ title: tab.title })}>
  <div class="head">
    <span>{m.space_icon()}</span>
    <input
      class="emoji-field"
      value={emoji}
      oninput={(event) => typeEmoji(event.currentTarget.value)}
      placeholder={m.space_emoji_short()}
      aria-label={m.space_emoji_placeholder()}
      maxlength={16}
    />
  </div>
  <div class="symbols" role="radiogroup" aria-label={m.space_icon()}>
    <button
      type="button"
      role="radio"
      class="symbol"
      aria-checked={!tab.custom_icon}
      aria-label={m.space_icon_none()}
      title={m.space_icon_none()}
      onclick={() => void pick(null)}
      ><Icon icon={UnavailableIcon} size={15} strokeWidth={1.6} /></button
    >
    {#each SPACE_SYMBOLS as symbol, index (index)}
      <button
        type="button"
        role="radio"
        class="symbol"
        aria-checked={tab.custom_icon?.kind === "symbol" && tab.custom_icon.index === index}
        aria-label={m.space_symbol({ index: String(index + 1) })}
        onclick={() => void pick({ kind: "symbol", index })}
        ><Icon icon={symbol} size={15} strokeWidth={1.8} /></button
      >
    {/each}
  </div>
  {#if failed}<p class="error" role="alert">{m.essential_icon_failed()}</p>{/if}
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 40;
  }

  .picker {
    position: fixed;
    z-index: 41;
    inset-block-start: 72px;
    inset-inline-start: 12px;
    width: 232px;
    padding: 12px;
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-card, var(--row-rim));
    color: var(--color-text);
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-block-end: 8px;
    color: var(--color-faint);
    font-size: var(--text-caption);
    font-weight: 550;
  }

  .emoji-field {
    width: 64px;
    height: 20px;
    padding-inline: 8px;
    border: 0;
    border-radius: var(--radius-capsule);
    background: var(--row-hover);
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-label);
    text-align: center;
    outline: none;
  }

  .symbols {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(24px, 1fr));
    gap: 1px;
  }

  .symbol {
    display: grid;
    height: 26px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-inset);
    background: transparent;
    color: var(--color-muted);
    place-items: center;
  }

  .symbol:hover,
  .symbol:focus-visible {
    outline: none;
    background: var(--row-hover);
    color: var(--color-text);
  }

  .symbol[aria-checked="true"] {
    background: var(--row-active);
    color: var(--color-text);
  }

  .error {
    margin: 8px 0 0;
    color: var(--color-danger);
    font-size: var(--text-label);
  }
</style>
