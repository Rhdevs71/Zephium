<script lang="ts">
  import * as m from "$shared/i18n/messages";
  import type { TranslateOffer } from "../lib/detect";
  import type { TranslateState } from "../lib/controller.svelte";

  let {
    offer,
    state,
    target,
    onaccept,
    ondismiss,
    onrestore,
    inline = false,
  }: {
    /** On the top toolbar the offer is one compact row beside the
     *  address, because the strip's native height has no room beneath
     *  it to draw a card into. */
    inline?: boolean;
    /** Null when a manual request could not make an offer; `state` then
     * says why and `target` carries the language copy needs. */
    offer: TranslateOffer | null;
    state: TranslateState;
    target: string;
    onaccept: () => void;
    ondismiss: () => void;
    onrestore: () => void;
  } = $props();

  const languageName = (tag: string) =>
    new Intl.DisplayNames([offer?.to ?? target], { type: "language" }).of(tag) ?? tag;
</script>

<div class="translate" class:inline role="status" aria-live="polite">
  <span class="text">
    {#if state === "offer" && offer}
      {m.translate_offer({ from: languageName(offer.from), to: languageName(offer.to) })}
    {:else if state === "working"}
      {m.translate_working()}
    {:else if state === "done" && offer}
      {m.translate_done({ to: languageName(offer.to) })}
    {:else if state === "unknown"}
      {m.translate_unknown()}
    {:else if state === "same"}
      {m.translate_same({ to: languageName(target) })}
    {:else}
      {m.translate_error()}
    {/if}
  </span>
  <span class="actions">
    {#if state === "offer"}
      <button type="button" class="primary" onclick={onaccept}>{m.translate_accept()}</button>
      <button type="button" onclick={ondismiss}>{m.translate_dismiss()}</button>
    {:else if state === "done"}
      <button type="button" onclick={onrestore}>{m.translate_show_original()}</button>
      <button type="button" onclick={ondismiss}>{m.translate_dismiss()}</button>
    {:else if state === "error" || state === "unknown" || state === "same"}
      <button type="button" onclick={ondismiss}>{m.translate_dismiss()}</button>
    {/if}
  </span>
</div>

<style>
  /* A column, not a row: in a narrow sidebar the offer text takes the
     full width and its buttons sit on their own row beneath it, instead
     of the text being squeezed into a five-line sliver beside them. */
  .translate {
    display: flex;
    flex: none;
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
    margin: 2px var(--sidebar-inset) 6px;
    padding: 10px 12px;
    border-radius: var(--radius-row);
    background: var(--color-card);
    color: var(--color-text);
    box-shadow: var(--row-rim);
    font-size: var(--text-body);
    line-height: 1.45;
  }

  .text {
    min-width: 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .actions:empty {
    display: none;
  }

  button {
    flex: none;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-inset);
    padding: 4px 10px;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }

  .translate.inline {
    flex-direction: row;
    align-items: center;
    gap: 6px;
    max-width: 420px;
    margin: 0;
    padding: 4px 6px 4px 10px;
    border-radius: 999px;
    font-size: 12.5px;
  }

  .translate.inline .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .translate.inline .actions {
    flex: none;
    flex-wrap: nowrap;
  }

  .translate.inline button {
    padding: 3px 8px;
    white-space: nowrap;
  }

  button.primary {
    background: var(--color-accent);
    color: var(--color-on-accent);
    border-color: transparent;
  }
</style>
