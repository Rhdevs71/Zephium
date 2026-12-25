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
      {@render sittingFigure()}
    </button>
  {:else}
    <div class="pet stage" data-variant={variant} role="status" aria-label={label}>
      <span class="runner">
        <span class="flipper">
          {@render runningFigure()}
        </span>
        <span class="shadow"></span>
      </span>
      <span class="ground"></span>
      <span class="loadbar"><i></i></span>
    </div>
  {/if}

  <!-- Side profile, quadruped: spine, shoulder and hip joints, two-segment
       legs (upper + cannon + paw) trotting in diagonal pairs. The old
       front-facing figure jogged sideways with straight stick legs
       rotating around a point between them, which read as a glitch. -->
  {#snippet runningFigure()}
    <svg class="run-svg" viewBox="0 0 150 104" width="118" height="82" aria-hidden="true">
      <g class="spine">
        <path
          class="tail"
          d="M34 46 Q12 42 8 22"
          fill="none"
          stroke-width="6.5"
          stroke-linecap="round"
        />
        <!-- far legs, darker, behind the body -->
        <g class="leg far hind-far">
          <path class="upper" d="M44 58 L40 76" />
          <g class="lower" style="transform-origin: 40px 76px">
            <path d="M40 76 L44 92" />
            <ellipse class="paw" cx="47" cy="93" rx="5" ry="3" />
          </g>
        </g>
        <g class="leg far front-far">
          <path class="upper" d="M104 58 L102 76" />
          <g class="lower" style="transform-origin: 102px 76px">
            <path d="M102 76 L100 92" />
            <ellipse class="paw" cx="103" cy="93" rx="5" ry="3" />
          </g>
        </g>
        <ellipse class="body" cx="72" cy="52" rx="38" ry="19" />
        <ellipse class="belly" cx="74" cy="62" rx="24" ry="8" />
        <!-- near legs -->
        <g class="leg near hind-near">
          <path class="thigh" d="M40 50 Q30 62 38 74 Q44 80 44 76 L50 58 Q46 48 40 50 Z" />
          <g class="lower" style="transform-origin: 42px 76px">
            <path d="M42 76 L40 92" />
            <ellipse class="paw" cx="43" cy="93" rx="5.5" ry="3.2" />
          </g>
        </g>
        <g class="leg near front-near">
          <path class="upper" d="M108 56 L110 76" />
          <g class="lower" style="transform-origin: 110px 76px">
            <path d="M110 76 L112 92" />
            <ellipse class="paw" cx="115" cy="93" rx="5.5" ry="3.2" />
          </g>
        </g>
        <g class="head-run">
          {#if variant === "cat"}
            <path class="ear-shape" d="M104 30 L100 12 L116 22 Z" />
            <path class="ear-shape" d="M120 28 L124 11 L132 24 Z" />
            <path class="inner-ear" d="M106 27 L104 17 L113 23 Z" />
          {:else}
            <ellipse class="floppy" cx="106" cy="36" rx="7" ry="15" />
          {/if}
          <circle class="face" cx="118" cy="38" r="17" />
          <ellipse class="muzzle" cx="131" cy="45" rx="9" ry="6.5" />
          <g class="eyes-run">
            <circle class="eye" cx="124" cy="36" r="2.6" />
            <circle class="glint" cx="125" cy="35" r="0.9" />
          </g>
          <path class="nose" d="M136 42 q3 -1 4 1 q-1 3 -4 2 q-2 -1 0 -3" />
          <path
            class="mouth"
            d="M134 48 q-3 3 -7 2"
            fill="none"
            stroke-width="1.7"
            stroke-linecap="round"
          />
          {#if variant === "cat"}
            <path
              class="whisker"
              d="M130 44 L143 41 M130 48 L142 50"
              fill="none"
              stroke-width="1.3"
              stroke-linecap="round"
            />
          {:else}
            <path
              class="collar"
              d="M104 50 q10 6 20 2"
              fill="none"
              stroke-width="4"
              stroke-linecap="round"
            />
            <circle class="bell" cx="114" cy="56" r="3" />
          {/if}
        </g>
      </g>
    </svg>
  {/snippet}

  <!-- Sitting front view for the corner mascot: haunches at the sides,
       front legs planted with paws attached, one foreleg that can lift
       to the cheek (scratch) or mouth (lick) around its shoulder. -->
  {#snippet sittingFigure()}
    <svg viewBox="0 0 120 110" width="92" height="84" aria-hidden="true">
      <g class="whole">
        <path
          class="tail"
          d="M86 96 Q112 94 106 70"
          fill="none"
          stroke-width="7"
          stroke-linecap="round"
        />
        <ellipse class="haunch" cx="36" cy="88" rx="13" ry="16" />
        <ellipse class="haunch" cx="84" cy="88" rx="13" ry="16" />
        <ellipse class="body" cx="60" cy="76" rx="26" ry="25" />
        <ellipse class="belly" cx="60" cy="84" rx="14" ry="15" />
        <ellipse class="foot" cx="34" cy="104" rx="10" ry="4.5" />
        <ellipse class="foot" cx="86" cy="104" rx="10" ry="4.5" />
        <g class="foreleg">
          <path d="M50 82 L49 100" stroke-width="8" stroke-linecap="round" fill="none" />
          <ellipse class="paw" cx="49" cy="103" rx="6" ry="4" />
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
        <g class="raised-paw">
          <path d="M70 82 L71 100" stroke-width="8" stroke-linecap="round" fill="none" />
          <ellipse class="paw" cx="71" cy="103" rx="6" ry="4" />
          <circle class="paw-pad" cx="71" cy="103" r="3" />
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

  .pet svg * {
    transform-box: view-box;
  }

  button.pet {
    pointer-events: auto;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
  }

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

  /* Face the way it travels: flip on the return leg, in sync with
     run-across (3.2s each way, 6.4s full cycle). */
  .flipper {
    display: block;
    animation: flip-dir 6.4s steps(1, end) infinite;
  }

  @keyframes flip-dir {
    0%,
    49.9% {
      scale: 1 1;
    }

    50%,
    100% {
      scale: -1 1;
    }
  }

  .runner svg {
    display: block;
  }

  .shadow {
    display: block;
    width: 72px;
    height: 9px;
    margin: -6px auto 0;
    border-radius: 50%;
    background: color-mix(in srgb, var(--color-text) 22%, transparent);
    animation: shadow-pulse 0.42s ease-in-out infinite alternate;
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
    }

    to {
      left: calc(100% - 122px);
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
      scale: 0.8 0.8;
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
  .haunch,
  .foot,
  .thigh,
  .paw {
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
  }

  .tail {
    stroke: currentcolor;
  }

  .leg path,
  .foreleg path,
  .raised-paw path {
    stroke: currentcolor;
    stroke-width: 7.5;
    stroke-linecap: round;
    fill: none;
  }

  .leg.far {
    opacity: 0.55;
  }

  .paw-pad {
    fill: color-mix(in srgb, salmon 55%, white);
    opacity: 0;
  }

  .raised-paw {
    transform-origin: 70px 82px;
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

  /* ---- Trot: diagonal pairs (hind-near + front-far, hind-far +
     front-near) swing opposite; knees fold while the leg swings
     forward and extend as it pushes back. ---- */
  .spine {
    transform-origin: 72px 52px;
    animation: spine-flex 0.42s ease-in-out infinite alternate;
  }

  .leg {
    animation: leg-swing 0.84s ease-in-out infinite;
  }

  .hind-near,
  .front-far {
    animation-delay: 0s;
  }

  .hind-far,
  .front-near {
    animation-delay: -0.42s;
  }

  .hind-near {
    transform-origin: 44px 56px;
  }

  .hind-far {
    transform-origin: 44px 58px;
  }

  .front-near {
    transform-origin: 108px 56px;
  }

  .front-far {
    transform-origin: 104px 58px;
  }

  .leg .lower {
    animation: knee-fold 0.84s ease-in-out infinite;
  }

  .hind-near .lower,
  .front-far .lower {
    animation-delay: 0s;
  }

  .hind-far .lower,
  .front-near .lower {
    animation-delay: -0.42s;
  }

  .head-run {
    transform-origin: 106px 48px;
    animation: head-run-bob 0.42s ease-in-out infinite alternate;
  }

  .run-svg .tail {
    transform-origin: 34px 46px;
    animation: tail-flow 0.42s ease-in-out infinite alternate;
  }

  [data-variant="dog"] .run-svg .tail {
    animation-duration: 0.21s;
  }

  .run-svg .ear-shape,
  .run-svg .floppy {
    transform-origin: 112px 26px;
    animation: ear-flap 0.42s ease-in-out infinite alternate-reverse;
  }

  .eyes-run {
    transform-origin: 124px 36px;
    animation: blink 3.4s ease-in-out infinite;
  }

  @keyframes leg-swing {
    0%,
    100% {
      rotate: 24deg;
    }

    50% {
      rotate: -26deg;
    }
  }

  @keyframes knee-fold {
    0%,
    100% {
      rotate: -6deg;
    }

    25% {
      rotate: 34deg;
    }

    50% {
      rotate: 4deg;
    }

    75% {
      rotate: -14deg;
    }
  }

  @keyframes spine-flex {
    from {
      translate: 0 1px;
      rotate: 1.2deg;
    }

    to {
      translate: 0 -2.5px;
      rotate: -1.2deg;
    }
  }

  @keyframes head-run-bob {
    from {
      rotate: 2deg;
      translate: 0 0.5px;
    }

    to {
      rotate: -2.5deg;
      translate: 1px -1px;
    }
  }

  @keyframes tail-flow {
    from {
      rotate: -6deg;
    }

    to {
      rotate: 8deg;
    }
  }

  @keyframes ear-flap {
    from {
      rotate: -4deg;
    }

    to {
      rotate: 5deg;
    }
  }

  /* ---- Sitting poses ---- */
  .pet.mascot .tail {
    transform-origin: 86px 96px;
    animation: tail-sway 1.6s ease-in-out infinite alternate;
  }

  [data-variant="dog"].pet.mascot .tail {
    animation: tail-wag 0.28s ease-in-out infinite alternate;
  }

  [data-pose="scratch"] .raised-paw {
    animation: scratch 0.2s ease-in-out infinite alternate;
  }

  [data-pose="scratch"] .paw-pad {
    opacity: 1;
  }

  [data-pose="scratch"] .head {
    transform: rotate(10deg) translateX(2px);
  }

  [data-pose="lick"] .raised-paw {
    transform: rotate(-168deg);
  }

  [data-pose="lick"] .paw-pad {
    opacity: 1;
  }

  [data-pose="lick"] .head {
    transform: rotate(-6deg) translateY(3px);
  }

  [data-pose="lick"] .tongue {
    animation: lick 0.45s ease-in-out infinite alternate;
  }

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

  [data-pose="jump"] .whole {
    animation: jump 0.62s ease-in-out infinite;
  }

  [data-pose="jump"] .raised-paw {
    transform: rotate(42deg);
  }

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

  @keyframes scratch {
    from {
      transform: rotate(-136deg);
    }

    to {
      transform: rotate(-150deg);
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
      transform: rotate(0deg);
    }

    to {
      transform: rotate(0deg);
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
    .pet *,
    .loading-bar span,
    .loading-dots i,
    .loading-ring {
      animation: none;
    }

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
