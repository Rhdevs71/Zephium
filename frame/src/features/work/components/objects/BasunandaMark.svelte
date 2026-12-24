<script module lang="ts">
  /** Whether a name is Basunanda itself, which has no site mark to borrow. */
  export const isBasunanda = (name: string) => /^basunanda\b/iu.test(name.trim());
</script>

<script lang="ts">
  import BasunandaTile from "$shared/ui/BasunandaTile";

  let { size = 16 }: { size?: number } = $props();
</script>

<BasunandaTile {size} />
