<script lang="ts">
  import * as m from "$shared/i18n/messages";
  import type { TranslateOffer } from "../lib/detect";

  let {
    offer,
    state,
    onaccept,
    ondismiss,
    onrestore,
  }: {
    offer: TranslateOffer;
    state: "offer" | "working" | "done" | "error";
    onaccept: () => void;
    ondismiss: () => void;
    onrestore: () => void;
  } = $props();

  const languageName = (tag: string) =>
    new Intl.DisplayNames([offer.to], { type: "language" }).of(tag) ?? tag;
</script>

<div class="translate" role="status" aria-live="polite">
  <span class="text">
    {#if state === "offer"}
      {m.translate_offer({ from: languageName(offer.from), to: languageName(offer.to) })}
    {:else if state === "working"}
      {m.translate_working()}
    {:else if state === "done"}
      {m.translate_done({ to: languageName(offer.to) })}
    {:else}
      {m.translate_error()}
    {/if}
  </span>
  {#if state === "offer"}
    <button type="button" class="primary" onclick={onaccept}>{m.translate_accept()}</button>
    <button type="button" onclick={ondismiss}>{m.translate_dismiss()}</button>
  {:else if state === "done"}
    <button type="button" onclick={onrestore}>{m.translate_show_original()}</button>
    <button type="button" onclick={ondismiss}>{m.translate_dismiss()}</button>
  {:else if state === "error"}
    <button type="button" onclick={ondismiss}>{m.translate_dismiss()}</button>
  {/if}
</div>

<style>
  .translate {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    margin: 2px var(--sidebar-inset) 6px;
    padding: 8px 12px;
    border-radius: var(--radius-row);
    background: var(--color-card);
    color: var(--color-text);
    box-shadow: var(--row-rim);
    font-size: var(--text-body);
  }

  .text {
    flex: 1;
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

  button.primary {
    background: var(--color-accent);
    color: var(--color-on-accent);
    border-color: transparent;
  }
</style>
