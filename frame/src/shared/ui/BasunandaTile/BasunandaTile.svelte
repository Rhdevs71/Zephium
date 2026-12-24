<script lang="ts">
  /** Basunanda's app icon itself, its own squircle and shadow included, the
   *  same in either theme. */
  let { size = 16 }: { size?: number } = $props();
</script>

<img
  class="basunanda-tile"
  src="/basunanda-icon.png"
  srcset="/basunanda-icon.png 128w, /basunanda-icon@2x.png 256w"
  sizes={`${size}px`}
  width={size}
  height={size}
  alt=""
  aria-hidden="true"
  draggable="false"
/>

<style>
  .basunanda-tile {
    display: inline-block;
    flex: none;
    object-fit: contain;
  }
</style>
