<script lang="ts">
  let { variant }: { variant: string } = $props();
</script>

{#if variant === "bar"}
  <div class="loading-bar" role="status" aria-label="Loading"><span></span></div>
{:else if variant === "dots"}
  <div class="loading-dots" role="status" aria-label="Loading"><i></i><i></i><i></i></div>
{:else if variant === "ring"}
  <div class="loading-ring" role="status" aria-label="Loading"></div>
{/if}

<style>
  .loading-bar {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    height: 3px;
    z-index: 60;
    overflow: hidden;
    pointer-events: none;
  }

  .loading-bar span {
    display: block;
    width: 38%;
    height: 100%;
    background: var(--color-accent);
    animation: loading-slide 1.1s ease-in-out infinite;
  }

  @keyframes loading-slide {
    from {
      transform: translateX(-110%);
    }

    to {
      transform: translateX(280%);
    }
  }

  .loading-dots {
    position: fixed;
    right: 26px;
    bottom: 24px;
    z-index: 60;
    display: flex;
    gap: 6px;
    pointer-events: none;
  }

  .loading-dots i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--color-accent);
    animation: loading-hop 0.7s ease-in-out infinite alternate;
  }

  .loading-dots i:nth-child(2) {
    animation-delay: 0.15s;
  }

  .loading-dots i:nth-child(3) {
    animation-delay: 0.3s;
  }

  @keyframes loading-hop {
    from {
      translate: 0 0;
    }

    to {
      translate: 0 -8px;
    }
  }

  .loading-ring {
    position: fixed;
    right: 26px;
    bottom: 22px;
    z-index: 60;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 3px solid color-mix(in srgb, var(--color-accent) 25%, transparent);
    border-top-color: var(--color-accent);
    pointer-events: none;
    animation: loading-spin 0.8s linear infinite;
  }

  @keyframes loading-spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .loading-bar span,
    .loading-dots i,
    .loading-ring {
      animation: none;
    }
  }

  :global(:root[data-reduce-motion="true"]) .loading-bar span,
  :global(:root[data-reduce-motion="true"]) .loading-dots i,
  :global(:root[data-reduce-motion="true"]) .loading-ring {
    animation: none;
  }
</style>
