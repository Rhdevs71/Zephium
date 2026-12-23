<script lang="ts">
  import { TranslateIcon } from "@hugeicons/core-free-icons";
  import Icon from "$shared/ui/Icon";
  import * as m from "$shared/i18n/messages";
  import * as translate from "../lib/controller.svelte";

  /** The manual translate trigger at the end of the address field, beside
   * the utilities tray. Unlike the tray glyph it stays in view: it is the
   * way in when the automatic offer did not appear, so it cannot wait for
   * the pointer to reveal it. Clicking only probes and shows the offer
   * bar; accepting there is what sends page text to the provider. */
  let available = $derived(translate.available());
  let active = $derived(
    translate.currentOffer() !== null &&
      (translate.currentState() === "done" || translate.currentState() === "working"),
  );
</script>

<button
  type="button"
  class="translate-trigger"
  disabled={!available}
  aria-label={m.translate_page()}
  title={m.translate_page()}
  aria-pressed={active || undefined}
  onclick={() => void translate.request()}
>
  <Icon icon={TranslateIcon} size={15} />
</button>

<style>
  /* Same footprint as the utilities tray glyph it stands beside. */
  .translate-trigger {
    display: grid;
    place-items: center;
    flex: none;
    width: 26px;
    height: 26px;
    border: 0;
    border-radius: var(--radius-inset);
    background: transparent;
    color: var(--color-faint);
    cursor: default;
    outline: none;
    transition:
      background-color var(--motion-fast) var(--ease-out),
      color var(--motion-fast) var(--ease-out),
      opacity var(--motion-fast) var(--ease-out);
  }

  .translate-trigger:disabled {
    opacity: 0.35;
  }

  .translate-trigger:focus-visible {
    box-shadow: var(--shadow-field-focus);
  }

  .translate-trigger[aria-pressed="true"] {
    color: var(--color-accent);
  }

  .translate-trigger:hover:not(:disabled) {
    background: var(--row-hover);
    color: var(--color-text);
  }

  /* The resting address centres on the field, not the input (see
     AddressField); this button and its gap widen the trailing side by
     34px, so the centring padding grows by twice that. */
  :global(.address-field:has(> .translate-trigger)) {
    --address-centering: 54px;
  }
</style>
