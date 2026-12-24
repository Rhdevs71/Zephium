<script lang="ts">
  let {
    variant,
    mascot = false,
    label = "Loading",
  }: { variant: string; mascot?: boolean; label?: string } = $props();

  const poses = ["idle", "scratch", "lick", "yawn", "jump", "sleep"] as const;
  let poseIndex = $state(0);
  let petted = $state(false);
  const pose = $derived(petted ? "jump" : poses[poseIndex]);

  $effect(() => {
    if (variant !== "cat" && variant !== "dog") return;
    // Only the corner mascot ambles through its poses. The loading pet is
    // running the whole time, so cycling scratch/lick/sleep under the run
    // only fought the leg swing and read as a glitch.
    if (!mascot) return;
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const timer = window.setInterval(() => {
      poseIndex = (poseIndex + 1) % poses.length;
    }, 4200);
    return () => window.clearInterval(timer);
  });

  let petTimer: ReturnType<typeof setTimeout> | null = null;
  function pet() {
    petted = true;
    if (petTimer !== null) clearTimeout(petTimer);
    petTimer = setTimeout(() => (petted = false), 1300);
  }
</script>

{#if variant === "cat" || variant === "dog"}
  {#if mascot}
    <button
      type="button"
      class="pet mascot"
      data-pose={pose}
      data-variant={variant}
      aria-label={label}
      onclick={pet}
    >
      {@render petFigure()}
    </button>
  {:else}
    <div class="pet stage" data-pose={pose} data-variant={variant} role="status" aria-label={label}>
      <span class="runner">
        {@render petFigure()}
        <span class="shadow"></span>
      </span>
      <span class="ground"></span>
      <span class="loadbar"><i></i></span>
    </div>
  {/if}
  {#snippet petFigure()}
    <svg viewBox="0 0 120 110" width="92" height="84" aria-hidden="true">
      <g class="whole">
        <path
          class="tail"
          d="M84 92 Q112 88 108 62"
          fill="none"
          stroke-width="7"
          stroke-linecap="round"
        />
        <ellipse class="body" cx="60" cy="78" rx="27" ry="24" />
        <ellipse class="belly" cx="60" cy="86" rx="15" ry="14" />
        <path class="hind" d="M34 98 q-8 6 4 7 l14 0 q6 -6 -4 -9 Z" />
        <path class="hind" d="M86 98 q8 6 -4 7 l-14 0 q-6 -6 4 -9 Z" />
        <path class="front-leg" d="M50 84 L49 103" stroke-width="8" stroke-linecap="round" />
        <g class="raised-paw">
          <path d="M70 84 L74 103" stroke-width="8" stroke-linecap="round" fill="none" />
          <circle class="paw-pad" cx="74" cy="104" r="4.5" />
        </g>
        <g class="head">
          {#if variant === "cat"}
            <path class="ear-shape" d="M40 34 L36 12 L54 24 Z" />
            <path class="ear-shape" d="M80 34 L84 12 L66 24 Z" />
            <path class="inner-ear" d="M42 30 L40 18 L50 25 Z" />
            <path class="inner-ear" d="M78 30 L80 18 L70 25 Z" />
          {:else}
            <ellipse class="floppy" cx="37" cy="42" rx="8" ry="17" />
            <ellipse class="floppy" cx="83" cy="42" rx="8" ry="17" />
          {/if}
          <circle class="face" cx="60" cy="42" r="24" />
          {#if variant === "cat"}
            <path
              class="tabby"
              d="M52 22 q1 6 0 10 M60 20 q0 6 0 10 M68 22 q-1 6 0 10"
              fill="none"
              stroke-width="2.4"
              stroke-linecap="round"
            />
          {/if}
          <ellipse class="muzzle" cx="60" cy="52" rx="12" ry="8" />
          <g class="eyes">
            <circle class="eye" cx="50" cy="42" r="3" />
            <circle class="eye" cx="70" cy="42" r="3" />
            <circle class="glint" cx="51" cy="41" r="1" />
            <circle class="glint" cx="71" cy="41" r="1" />
          </g>
          <path class="nose" d="M57 50 q3 -2 6 0 q-1 3 -3 3 q-2 0 -3 -3" />
          <path
            class="mouth"
            d="M60 53 q0 4 -5 4 M60 53 q0 4 5 4"
            fill="none"
            stroke-width="1.8"
            stroke-linecap="round"
          />
          <ellipse class="yawn-mouth" cx="60" cy="56" rx="5" ry="6" />
          <path class="tongue" d="M56 57 q4 10 8 0 q-4 2 -8 0" />
          {#if variant === "cat"}
            <path
              class="whisker"
              d="M42 50 L28 47 M42 54 L29 56 M78 50 L92 47 M78 54 L91 56"
              fill="none"
              stroke-width="1.4"
              stroke-linecap="round"
            />
          {:else}
            <path
              class="collar"
              d="M44 62 q16 8 32 0"
              fill="none"
              stroke-width="4.5"
              stroke-linecap="round"
            />
            <circle class="bell" cx="60" cy="68" r="3.4" />
          {/if}
        </g>
        <text class="zzz z1" x="88" y="26">Z</text>
        <text class="zzz z2" x="97" y="17">Z</text>
      </g>
    </svg>
  {/snippet}
{:else if variant === "bar"}
  <div class="loading-bar" role="status" aria-label="Loading"><span></span></div>
{:else if variant === "dots"}
  <div class="loading-dots" role="status" aria-label="Loading"><i></i><i></i><i></i></div>
{:else if variant === "ring"}
  <div class="loading-ring" role="status" aria-label="Loading"></div>
{/if}

<style>
  .pet {
    position: fixed;
    right: 20px;
    bottom: 14px;
    z-index: 60;
    pointer-events: none;
    color: var(--color-accent);
  }

  .pet svg {
    overflow: visible;
  }

  button.pet {
    pointer-events: auto;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
  }

  /* Loading, per the approved mockup: the mascot runs back and forth over
     a dashed ground that scrolls under it, with the load bar beneath, so
     the wait reads as a journey instead of a pet jogging on the spot. */
  .pet.stage {
    right: 18px;
    bottom: 12px;
    width: min(330px, 62vw);
    height: 132px;
  }

  .runner {
    position: absolute;
    bottom: 26px;
    left: 0;
    display: block;
    animation: run-across 3.2s ease-in-out infinite alternate;
  }

  .runner svg {
    display: block;
  }

  .shadow {
    display: block;
    width: 58px;
    height: 9px;
    margin: -7px auto 0;
    border-radius: 50%;
    background: color-mix(in srgb, var(--color-text) 22%, transparent);
    animation: shadow-pulse 0.36s ease-in-out infinite alternate;
  }

  .ground {
    position: absolute;
    right: 0;
    bottom: 22px;
    left: 0;
    height: 3px;
    background: repeating-linear-gradient(
      90deg,
      color-mix(in srgb, var(--color-accent) 65%, transparent) 0 24px,
      transparent 24px 44px
    );
    animation: ground-scroll 0.5s linear infinite;
  }

  .loadbar {
    position: absolute;
    right: 8px;
    bottom: 4px;
    left: 8px;
    height: 7px;
    overflow: hidden;
    border-radius: 999px;
    background: color-mix(in srgb, var(--color-accent) 20%, transparent);
  }

  .loadbar i {
    display: block;
    width: 42%;
    height: 100%;
    border-radius: 999px;
    background: var(--color-accent);
    animation: loadbar-slide 1.4s ease-in-out infinite;
  }

  @keyframes run-across {
    from {
      left: 2px;
      rotate: -2deg;
    }

    to {
      left: calc(100% - 96px);
      rotate: 2deg;
    }
  }

  @keyframes ground-scroll {
    to {
      background-position-x: -44px;
    }
  }

  @keyframes shadow-pulse {
    from {
      scale: 1 1;
      opacity: 0.85;
    }

    to {
      scale: 0.78 0.8;
      opacity: 0.5;
    }
  }

  @keyframes loadbar-slide {
    0% {
      translate: -110% 0;
    }

    55% {
      translate: 90% 0;
    }

    100% {
      translate: 240% 0;
    }
  }

  .body,
  .face,
  .ear-shape,
  .hind {
    fill: currentcolor;
  }

  .belly,
  .muzzle {
    fill: color-mix(in srgb, var(--color-accent) 12%, white);
  }

  .inner-ear {
    fill: color-mix(in srgb, salmon 55%, white);
  }

  .floppy {
    fill: currentcolor;
    opacity: 0.72;
    transform-origin: 60px 28px;
  }

  .tail {
    stroke: currentcolor;
    transform-origin: 84px 92px;
    animation: tail-sway 1.6s ease-in-out infinite alternate;
  }

  [data-variant="dog"] .tail {
    animation: tail-wag 0.28s ease-in-out infinite alternate;
  }

  .front-leg {
    stroke: currentcolor;
  }

  .raised-paw path {
    stroke: currentcolor;
  }

  .paw-pad {
    fill: color-mix(in srgb, salmon 55%, white);
    opacity: 0;
  }

  .raised-paw {
    transform-origin: 70px 84px;
    transition: transform 0.45s ease-in-out;
  }

  .head {
    transform-origin: 60px 58px;
    transition: transform 0.45s ease-in-out;
  }

  .eyes {
    transform-origin: 60px 42px;
    animation: blink 3.4s ease-in-out infinite;
  }

  .eye {
    fill: var(--color-text);
  }

  .glint {
    fill: white;
  }

  .nose {
    fill: color-mix(in srgb, color-mix(in srgb, red 72%, black) 75%, white);
  }

  .mouth,
  .whisker,
  .tabby {
    stroke: var(--color-text);
    opacity: 0.55;
  }

  .yawn-mouth {
    fill: color-mix(in srgb, color-mix(in srgb, red 72%, black) 55%, black);
    transform: scale(0);
    transform-origin: 60px 56px;
    transition: transform 0.4s ease-in-out;
  }

  .tongue {
    fill: color-mix(in srgb, salmon 65%, white);
    transform: scaleY(0);
    transform-origin: 60px 57px;
    transition: transform 0.35s ease-in-out;
  }

  [data-variant="dog"] .tongue {
    animation: pant 0.5s ease-in-out infinite alternate;
  }

  .collar {
    stroke: color-mix(in srgb, red 72%, black);
  }

  .bell {
    fill: color-mix(in srgb, orange 70%, white);
  }

  .whole {
    transform-origin: 60px 104px;
    animation: breathe 2.2s ease-in-out infinite alternate;
  }

  .zzz {
    fill: var(--color-text);
    font-size: 11px;
    font-weight: 700;
    opacity: 0;
  }

  /* Pose: garuk kepala — kaki depan naik ke telinga, kepala miring, kaki bergetar */
  [data-pose="scratch"] .raised-paw {
    animation: scratch 0.22s ease-in-out infinite alternate;
  }

  [data-pose="scratch"] .paw-pad {
    opacity: 1;
  }

  [data-pose="scratch"] .head {
    transform: rotate(9deg);
  }

  /* Pose: jilat kaki — kaki naik ke mulut, lidah keluar, kepala menunduk */
  [data-pose="lick"] .raised-paw {
    transform: rotate(-118deg);
  }

  [data-pose="lick"] .paw-pad {
    opacity: 1;
  }

  [data-pose="lick"] .head {
    transform: rotate(-7deg) translateY(3px);
  }

  [data-pose="lick"] .tongue {
    animation: lick 0.45s ease-in-out infinite alternate;
  }

  /* Pose: menguap — mulut terbuka lebar, mata terpejam, kepala mendongak */
  [data-pose="yawn"] .yawn-mouth {
    transform: scale(1);
  }

  [data-pose="yawn"] .mouth {
    opacity: 0;
  }

  [data-pose="yawn"] .eyes {
    animation: none;
    transform: scaleY(0.12);
  }

  [data-pose="yawn"] .head {
    transform: rotate(-6deg) translateY(-2px);
  }

  /* Pose: melompat — seluruh badan naik, kaki menekuk, ekor tegak */
  [data-pose="jump"] .whole {
    animation: jump 0.62s ease-in-out infinite;
  }

  [data-pose="jump"] .tail {
    animation: tail-up 0.62s ease-in-out infinite alternate;
  }

  [data-pose="jump"] .raised-paw {
    transform: rotate(-38deg);
  }

  /* Pose: tidur — mata terpejam, kepala mengangguk pelan, Z melayang */
  [data-pose="sleep"] .eyes {
    animation: none;
    transform: scaleY(0.1);
  }

  [data-pose="sleep"] .head {
    animation: nod 2.4s ease-in-out infinite alternate;
  }

  [data-pose="sleep"] .whole {
    animation: breathe 3.6s ease-in-out infinite alternate;
  }

  [data-pose="sleep"] .zzz {
    animation: zfloat 2.2s ease-in-out infinite;
  }

  [data-pose="sleep"] .z2 {
    animation-delay: 0.7s;
  }

  /* Loading, the pet runs: body bobbing, legs swinging, tail up. The
     corner mascot keeps its slower poses instead. */
  .pet:not(.mascot) .whole {
    animation: run-bob 0.36s ease-in-out infinite alternate;
  }

  .pet:not(.mascot) .front-leg,
  .pet:not(.mascot) .raised-paw {
    transform-origin: 60px 84px;
    animation: run-leg 0.36s ease-in-out infinite alternate;
  }

  .pet:not(.mascot) .raised-paw {
    animation-direction: alternate-reverse;
  }

  .pet:not(.mascot) .hind {
    animation: run-bob 0.36s ease-in-out infinite alternate-reverse;
  }

  .pet.stage svg {
    width: 104px;
    height: auto;
  }

  /* Ears and floppy dog ears flap against the bob, a beat behind it. */
  .pet:not(.mascot) .ear-shape,
  .pet:not(.mascot) .floppy {
    transform-origin: 60px 30px;
    animation: ear-flap 0.36s ease-in-out infinite alternate-reverse;
  }

  .pet:not(.mascot) .head {
    animation: head-bob 0.72s ease-in-out infinite alternate;
  }

  @keyframes ear-flap {
    from {
      rotate: -3deg;
    }

    to {
      rotate: 4deg;
    }
  }

  @keyframes head-bob {
    from {
      rotate: -2deg;
    }

    to {
      rotate: 2.5deg;
    }
  }

  @keyframes run-bob {
    from {
      translate: 0 0;
    }

    to {
      translate: 0 -3px;
    }
  }

  @keyframes run-leg {
    from {
      rotate: -14deg;
    }

    to {
      rotate: 16deg;
    }
  }

  @keyframes breathe {
    from {
      transform: scaleY(1);
    }

    to {
      transform: scaleY(1.025);
    }
  }

  @keyframes blink {
    0%,
    92%,
    100% {
      transform: scaleY(1);
    }

    95% {
      transform: scaleY(0.1);
    }
  }

  @keyframes tail-sway {
    from {
      transform: rotate(-7deg);
    }

    to {
      transform: rotate(9deg);
    }
  }

  @keyframes tail-wag {
    from {
      transform: rotate(-16deg);
    }

    to {
      transform: rotate(18deg);
    }
  }

  @keyframes tail-up {
    from {
      transform: rotate(0deg);
    }

    to {
      transform: rotate(22deg);
    }
  }

  @keyframes scratch {
    from {
      transform: rotate(-128deg);
    }

    to {
      transform: rotate(-112deg);
    }
  }

  @keyframes lick {
    from {
      transform: scaleY(0.4);
    }

    to {
      transform: scaleY(1.15);
    }
  }

  @keyframes pant {
    from {
      transform: scaleY(0.75);
    }

    to {
      transform: scaleY(1.1);
    }
  }

  @keyframes jump {
    0%,
    100% {
      transform: translateY(0) scaleY(0.96);
    }

    45% {
      transform: translateY(-17px) scaleY(1.04) rotate(-2deg);
    }
  }

  @keyframes nod {
    from {
      transform: rotate(4deg) translateY(1px);
    }

    to {
      transform: rotate(10deg) translateY(4px);
    }
  }

  @keyframes zfloat {
    0% {
      opacity: 0;
      transform: translateY(4px);
    }

    35% {
      opacity: 0.85;
    }

    100% {
      opacity: 0;
      transform: translateY(-7px);
    }
  }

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
      transform: translateY(0);
      opacity: 0.5;
    }

    to {
      transform: translateY(-8px);
      opacity: 1;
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
    .pet *,
    .loading-bar span,
    .loading-dots i,
    .loading-ring {
      animation: none;
    }

    /* Reduced motion swaps the running mascot for the bar alone. */
    .pet.stage {
      height: 20px;
    }

    .pet.stage .runner,
    .pet.stage .ground {
      display: none;
    }
  }

  :global(:root[data-reduce-motion="true"]) .pet * {
    animation: none;
  }

  :global(:root[data-reduce-motion="true"]) .pet.stage {
    height: 20px;
  }

  :global(:root[data-reduce-motion="true"]) .pet.stage .runner,
  :global(:root[data-reduce-motion="true"]) .pet.stage .ground {
    display: none;
  }
</style>
