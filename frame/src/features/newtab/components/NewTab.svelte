<script lang="ts">
  import { onDestroy, onMount, untrack, type Snippet } from "svelte";
  import {
    CheckListIcon,
    Clock01Icon,
    Image01Icon,
    Settings01Icon,
    Shield01Icon,
  } from "@hugeicons/core-free-icons";
  import * as m from "$shared/i18n/messages";
  import { commands } from "$shared/ipc/bindings";
  import { events } from "$shared/ipc/native-events";
  import { preferences } from "$domain/preferences";
  import { newTabImage, imageFailed, retryImage } from "$session/newtab-background.svelte";
  import { taskCounts } from "$domain/resources";
  import { tabs } from "$domain/tabs";
  import Icon from "$shared/ui/Icon";
  import IconButton from "$shared/ui/IconButton";
  import { greetingFor } from "../lib/greeting";
  import { clockFace, clockFormat, dayKey, focusSpan, untilNextMinute } from "../lib/clock";
  import { readSystemClock, systemHour24 } from "../lib/system-clock.svelte";
  import { focus, localDay } from "$domain/time";
  import { groundPath, notchShape, notchWidth } from "../lib/ground";
  import { layout, type Box } from "../lib/layout";
  import { WORDMARK } from "$shared/lib/wordmark";
  import { reducedMotion } from "$shared/lib/motion";
  import {
    PICTURE,
    placeSky,
    placeSkyInWindow,
    scene as skyScene,
    seen,
    skyFrost,
    SkyPrint,
    type Scene,
  } from "$shared/sky";
  import { IS_WINDOWS } from "$shared/platform";

  let {
    search,
    showSearch = true,
    oncustomize,
    ontasks,
    ontime,
  }: {
    /** The field that hangs in the notch. */
    search: Snippet;
    /** False when chrome already shows an address input (top toolbar,
        always-shown sidebar): one address field on screen, never two. */
    showSearch?: boolean;
    /** Opens this page's settings. */
    oncustomize?: () => void;
    /** Opens Tasks. */
    ontasks?: () => void;
    /** Opens Time. */
    ontime?: () => void;
  } = $props();

  let width = $state(0);
  let height = $state(0);
  // Wallpaper parallax: the layered gradient drifts a few pixels against
  // the pointer, so its layers read at different depths. Pointer moves
  // arrive far faster than frames, so the drift is throttled to one
  // update per animation frame and the layer only asks for its own
  // compositor layer while it is actually moving; at rest it costs
  // nothing.
  let parallax = $state({ x: 0, y: 0 });
  let drifting = $state(false);
  let driftFrame = 0;
  let driftRest: ReturnType<typeof setTimeout> | undefined;
  let driftPoint: { x: number; y: number } | null = null;
  function drift(event: PointerEvent) {
    if (reducedMotion() || width === 0 || height === 0 || document.hidden) return;
    driftPoint = { x: event.clientX, y: event.clientY };
    if (driftFrame !== 0) return;
    driftFrame = requestAnimationFrame(() => {
      driftFrame = 0;
      if (driftPoint === null || width === 0 || height === 0) return;
      drifting = true;
      parallax = {
        x: (driftPoint.x / width - 0.5) * -14,
        y: (driftPoint.y / height - 0.5) * -10,
      };
      clearTimeout(driftRest);
      driftRest = setTimeout(() => (drifting = false), 400);
    });
  }
  onDestroy(() => {
    if (driftFrame !== 0) cancelAnimationFrame(driftFrame);
    clearTimeout(driftRest);
  });
  let now = $state(new Date());
  let due = $state({ today: 0, overdue: 0 });
  let blocked = $state<number | null>(null);
  let focusedBefore = $state(0);

  let incognito = $derived(tabs.profile()?.kind === "incognito");
  let profile = $derived(tabs.profile()?.id ?? null);
  // The wallpaper can be changed from the page itself, beside its settings;
  // a private window imports nothing it would have to keep.
  let showWallpaper = $derived(!incognito && profile !== null);
  let importing = $state(false);
  let wallpaperFailure = $state("");
  let wallpaperBusy = $derived(
    importing || preferences.saving() || preferences.unread("ui.newtab-image"),
  );
  let live = true;
  onDestroy(() => {
    live = false;
  });

  function confirmWallpaperPreference(key: preferences.PreferenceKey, expected: string) {
    if (preferences.saveFailed()) return false;
    if (preferences.value(key) === expected) return true;
    // A skipped write while another preference is saving sets no save error.
    wallpaperFailure = m.settings_save_error();
    return false;
  }

  // The same import the settings page runs: the picker admits the image into
  // this profile, then the choice is recorded and shown at once.
  async function importWallpaper() {
    const owner = profile;
    if (!owner || wallpaperBusy) return;
    importing = true;
    wallpaperFailure = "";
    try {
      const result = await commands.mediaImport(owner);
      if (!live || tabs.profile()?.id !== owner) return;
      if (result.status !== "ok") {
        wallpaperFailure = m.ntp_image_failed();
        return;
      }
      if (result.data.kind === "cancelled") return;
      if (result.data.kind !== "imported") {
        wallpaperFailure = m.ntp_image_failed();
        return;
      }
      const content = result.data.record.draft.content;
      if (content.kind !== "media" || content.asset.kind !== "image") {
        wallpaperFailure = m.ntp_image_failed();
        return;
      }
      await preferences.set("ui.newtab-image", content.asset.digest);
      if (!live || tabs.profile()?.id !== owner) return;
      if (!confirmWallpaperPreference("ui.newtab-image", content.asset.digest)) return;
      retryImage();
      await preferences.set("ui.newtab-background", "image");
      if (!live || tabs.profile()?.id !== owner) return;
      confirmWallpaperPreference("ui.newtab-background", "image");
    } catch {
      if (live) wallpaperFailure = m.ntp_image_failed();
    } finally {
      importing = false;
    }
  }

  let picture = $derived(newTabImage());
  // A gradient preset is painted by CSS alone: no picture, no sky print.
  let gradient = $derived.by(() => {
    const value = preferences.value("ui.newtab-background");
    return [
      "wallpaper-basunanda",
      "gradient-basunanda",
      "gradient-aurora",
      "gradient-dusk",
      "gradient-ocean",
      "gradient-ember",
      "wallpaper-senja",
      "wallpaper-samudra",
      "wallpaper-rimba",
      "wallpaper-batik",
      "wallpaper-wayang",
    ].includes(value)
      ? value === "wallpaper-basunanda"
        ? "wallpaper"
        : value.startsWith("wallpaper-")
          ? value.slice("wallpaper-".length)
          : value.slice("gradient-".length)
      : null;
  });
  let useSky = $derived(picture === null && gradient === null);
  let background = $derived.by(() => {
    const selected = picture;
    return selected
      ? import("./CustomBackground.svelte").catch(() => {
          imageFailed(selected.key);
          return null;
        })
      : null;
  });
  let showWordmark = $derived(preferences.value("ui.newtab-wordmark") !== "false");
  let showTrackers = $derived(preferences.value("ui.newtab-trackers") !== "false");
  let showGreeting = $derived(preferences.value("ui.newtab-greeting") === "true");
  let showClock = $derived(preferences.value("ui.newtab-clock") === "true");
  let showDue = $derived(
    !incognito && preferences.enabled("tasks") && preferences.value("ui.newtab-tasks") === "true",
  );
  let showFocus = $derived(
    preferences.enabled("time") && preferences.value("ui.newtab-focus") !== "false",
  );
  let today = $derived(dayKey(now));

  let firstName = $derived((tabs.profile()?.name ?? "").trim().split(/\s+/u)[0] ?? "");
  let greeting = $derived.by(() => {
    const words = greetingFor(now);
    const named = !incognito && preferences.value("ui.newtab-name") === "true" && firstName;
    return named ? m.ntp_greeting_named({ greeting: words, name: firstName }) : words;
  });
  let clockSetting = $derived(clockFormat(preferences.value("ui.newtab-clock-format")));
  let face = $derived(clockFace(now, clockSetting, undefined, systemHour24()));
  // The system's own setting is read when the page opens and when the window
  // comes back, which is where a change made in System Settings arrives.
  $effect(() => {
    if (!showClock || clockSetting !== "system") return;
    void readSystemClock();
    const reread = () => void readSystemClock();
    window.addEventListener("focus", reread);
    return () => window.removeEventListener("focus", reread);
  });
  let date = $derived(
    new Intl.DateTimeFormat(undefined, { weekday: "long", month: "long", day: "numeric" }).format(
      now,
    ),
  );
  const number = new Intl.NumberFormat();
  let running = $derived(focus.session());
  let focusMinutes = $derived(
    (focusedBefore + (running === null ? 0 : focus.focusedSeconds(running, now.getTime()))) / 60,
  );
  let focusGoalMinutes = $derived(Number(preferences.value("focus.goal")) || 120);
  let focusShare = $derived(
    focusGoalMinutes > 0 ? Math.min(1, Math.max(0, focusMinutes / focusGoalMinutes)) : 0,
  );

  // Private windows show no figures. Each requested figure closes up beside
  // its neighbours; hidden figures do not read their counters.
  let figures = $derived(
    incognito
      ? []
      : [
          ...(showTrackers ? ["trackers"] : []),
          ...(showFocus ? ["focus"] : []),
          ...(showDue ? ["due"] : []),
        ],
  );

  // Read when the page opens and with the minute's redraw while it shows, so
  // it keeps up with browsing in other tabs without a timer of its own.
  $effect(() => {
    const owner = profile;
    void now;
    if (!owner || incognito || !showTrackers) {
      blocked = null;
      return;
    }
    let live = true;
    void commands.blockerStats(owner).then(
      (result) => {
        if (live) blocked = result.status === "ok" ? result.data.today : null;
      },
      () => {},
    );
    return () => {
      live = false;
    };
  });
  // Focus finished earlier today; a running session adds to it live.
  $effect(() => {
    const owner = profile;
    const day = localDay(now);
    void running?.rounds;
    if (!owner || incognito || !showFocus) {
      focusedBefore = 0;
      return;
    }
    let live = true;
    void commands.timeCall(owner, { kind: "focus_days", from_day: day, days: 1 }).then(
      (result) => {
        if (live && result.kind === "focus_days") focusedBefore = result.days[0]?.seconds ?? 0;
      },
      () => {},
    );
    return () => {
      live = false;
    };
  });
  // Left to right: the wallpaper, then the page's settings nearest the corner.
  let controls = $derived([...(showWallpaper ? [32] : []), ...(oncustomize ? [32] : [])]);
  let page = $derived(
    layout(width, height, {
      controls,
      clock: showClock,
      wordmark: showWordmark,
      search: showSearch,
    }),
  );
  let wallpaperBox = $derived(showWallpaper ? page.controls[0] : undefined);
  // The sky is held quieter behind the name and the time, so they read on
  // cloud as well as on open sky.
  let quiet = $derived.by(() => {
    const top = page.mark.y;
    const bottom = page.when === null ? top + page.mark.h : page.when + 20;
    if (bottom <= top) return null;
    const ry = (bottom - top) * 1.4 + 24;
    return { x: width / 2, y: (top + bottom) / 2, rx: Math.max(page.mark.w, 320) * 0.85, ry };
  });
  const at = ({ x, y, w, h }: Box) => `left:${x}px;top:${y}px;width:${w}px;height:${h}px`;

  // On Windows the window's controls come down into the page's top corner on
  // hover; the controls step down out of their way meanwhile, with
  // the same timing, and back up as they go.
  let caption = $state({ height: 0, duration: 0 });
  $effect(() => {
    if (!IS_WINDOWS) return;
    const moved = (event: Event) => {
      const detail = (event as CustomEvent<{ shown?: boolean; height?: number; duration?: number }>)
        .detail;
      if (typeof detail?.shown !== "boolean") return;
      caption = {
        height: detail.shown ? Math.max(0, Number(detail.height) || 0) : 0,
        duration: Math.max(0, Number(detail.duration) || 0),
      };
    };
    window.addEventListener("basunanda:caption", moved);
    void commands.captionReplay().catch(() => {});
    return () => window.removeEventListener("basunanda:caption", moved);
  });
  // The caption paints its buttons 3px inside its band: the controls stop
  // just under them, not under the band, so they step down only as far as
  // they have to.
  const CAPTION_TUCK = 1;
  const stepDown = (box: Box) =>
    caption.height > 0 ? Math.max(0, caption.height - CAPTION_TUCK - box.y) : 0;

  // Day over a light page, night over a dark one.
  let scene = $derived(skyScene());

  // The sky arrives once a session, as the first new tab opens, and is simply
  // there on every one after.
  const arriving = !seen(untrack(() => scene));
  // The print comes up once it is drawn; until then the page is its paper.
  let shown = $state<Scene | null>(seen(untrack(() => scene)) ? untrack(() => scene) : null);

  // The picture is the page: painted with it, nothing drawn of its own. The
  // page is cut by the notch the field hangs in, so the window's own glass
  // reaches down into it around the field.
  let sky = $derived(placeSky(width, page.horizon));
  // The glass beside the page is lit from the picture's left edge, so it is
  // told where the picture lies in the window whenever either moves.
  let section = $state<HTMLElement>();
  $effect(() => {
    if (!useSky) return;
    const { y, h } = sky;
    const pageHeight = height;
    void width;
    if (!section || h <= 0) return;
    // Laid out rather than as drawn: the page may be mid-flight in a push.
    let left = 0;
    let top = 0;
    for (let at: HTMLElement | null = section; at; at = at.offsetParent as HTMLElement | null) {
      left += at.offsetLeft;
      top += at.offsetTop;
    }
    placeSkyInWindow({ left, top, height: pageHeight, y, h });
  });
  const id = $props.id();
  let ground = $derived(groundPath(width, height, page.notch));
  let lip = $derived(notchShape(width, height, page.notch));
  let fieldWidth = $derived(notchWidth(width, page.notch));
  let letters = $derived(
    `scale(${page.mark.w / WORDMARK.width}) ` +
      `translate(${-WORDMARK.x} ${-WORDMARK.y}) scale(${WORDMARK.scaleX} ${WORDMARK.scaleY})`,
  );
  // One pass of light across the name as the first sky arrives, then
  // stillness: driven by the document, nothing left running once it passes.
  const glint = arriving && !reducedMotion();

  // What is due today, overdue included, kept current while the page shows it:
  // read once, then again whenever a task in this profile changes.
  $effect(() => {
    const owner = profile;
    const day = today;
    if (!owner || !showDue) {
      due = { today: 0, overdue: 0 };
      return;
    }
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const read = () =>
      void taskCounts(owner, day).then(
        (counts) => {
          if (live && counts) due = { today: counts.today, overdue: counts.overdue };
        },
        () => {},
      );
    read();
    const listening = events.resourceChanged.listen(({ payload }) => {
      if (payload.profile !== owner || payload.kind !== "task") return;
      clearTimeout(timer);
      timer = setTimeout(read, 250);
    });
    return () => {
      live = false;
      clearTimeout(timer);
      void listening.then((stop) => stop());
    };
  });

  onMount(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    // One redraw per minute, on the turn, and none while the page is hidden.
    function update() {
      now = new Date();
      clearTimeout(timer);
      if (document.visibilityState === "visible")
        timer = setTimeout(update, untilNextMinute(Date.now()));
    }
    function visibility() {
      clearTimeout(timer);
      if (document.visibilityState === "visible") update();
    }
    update();
    document.addEventListener("visibilitychange", visibility);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", visibility);
    };
  });
</script>

<!--
  Drawn by the chrome, so a new tab costs no WebView and shows no paint flash.
  The page is a window onto the Basunanda sky: solid above, dissolving through
  a halftone screen into the page below the horizon. The window's own glass
  reaches down into it through the notch the field hangs in. The dots are
  baked into the picture, so the page only shows it.
-->
<section
  bind:this={section}
  class="newtab"
  class:stacked={page.fieldTop > 0}
  class:arriving={useSky && arriving}
  class:entering={useSky && !arriving}
  class:custom={!useSky && gradient === null}
  class:gradient={gradient !== null}
  data-scene={scene}
  data-ready={!useSky || shown === scene}
  aria-label={m.new_tab()}
  style:--sky-frost={useSky && skyFrost(scene) ? `url("${skyFrost(scene)}")` : undefined}
  style:--sky-frost-size={`${width}px ${height}px`}
  style:--sky-frost-x={`${-(width - fieldWidth) / 2}px`}
  style:--sky-frost-y={`${-page.notch.height}px`}
  bind:clientWidth={width}
  bind:clientHeight={height}
  onpointermove={drift}
>
  {#if ground}<div class="page" aria-hidden="true" style:clip-path={`path(evenodd, "${ground}")`}>
      {#if picture && width > 0 && height > 0}
        {#key picture.key}
          {@const selected = picture}
          {#await background then loaded}
            {#if loaded}<loaded.default
                profile={picture.profile}
                digest={picture.digest}
                {width}
                {height}
                dim={preferences.value("ui.newtab-dim") === "true"}
                onfailure={() => {
                  imageFailed(selected.key);
                }}
              />{/if}
          {/await}
        {/key}
      {:else if gradient}<div
          class="gradient-fill"
          data-gradient={gradient}
          data-drifting={drifting || undefined}
          style:transform={`scale(1.05) translate(${parallax.x}px, ${parallax.y}px)`}
        ></div>
      {:else if useSky && width > 0 && height > 0}<div class="sky">
          <SkyPrint
            {scene}
            {width}
            {height}
            {sky}
            horizon={page.horizon}
            pictureHorizon={PICTURE.horizon}
            {quiet}
            onready={(printed) => (shown = printed)}
          />
        </div>{/if}
    </div>{/if}

  <!-- Light caught along the edge where the page meets the window, fading
       away from it: a strip as tall as the notch, so it is drawn once. -->
  {#if useSky && showSearch}<svg
      class="rim"
      aria-hidden="true"
      style:height={`${page.notch.height + 1}px`}
    >
      <defs>
        <linearGradient id={`${id}-lip`} x1="0" y1="1" x2="0" y2="0">
          <stop offset="0" class="lip" />
          <stop offset="0.6" class="lip" stop-opacity="0" />
        </linearGradient>
      </defs>
      <path d={lip} stroke={`url(#${id}-lip)`} />
    </svg>
  {/if}

  <!-- The name, drawn only as large as itself. -->
  {#if showWordmark}<svg class="mark" role="img" aria-label="Basunanda" style={at(page.mark)}>
      <defs>
        <path id={`${id}-letters`} d={WORDMARK.d} transform={letters} />
        {#if glint && useSky}<linearGradient
            id={`${id}-glint`}
            gradientUnits="userSpaceOnUse"
            x1={-page.mark.h * 3}
            x2="0"
            y1="0"
            y2={page.mark.h}
          >
            <stop offset="0" class="glint" stop-opacity="0" />
            <stop offset="0.5" class="glint" />
            <stop offset="1" class="glint" stop-opacity="0" />
            <animateTransform
              attributeName="gradientTransform"
              type="translate"
              from="0 0"
              to={`${page.mark.w + page.mark.h * 3} 0`}
              begin="0.5s"
              dur="1.3s"
              calcMode="spline"
              keyTimes="0;1"
              keySplines="0.3 0 0.2 1"
              fill="freeze"
            />
          </linearGradient>{/if}
      </defs>
      <use class="name" href={`#${id}-letters`} />
      {#if glint && useSky}<use href={`#${id}-letters`} fill={`url(#${id}-glint)`} />{/if}
    </svg>
  {/if}

  <!-- The band the field hangs in is the window's title bar: beside the
       field, it moves the window. -->
  {#if showSearch}<div
      class="drag"
      data-tauri-drag-region
      aria-hidden="true"
      style:height={`${page.notch.height}px`}
    ></div>{/if}

  {#if showSearch}
    <div
      class="field"
      style:width={`${fieldWidth}px`}
      style:top={`${page.fieldTop}px`}
      style:height={`${page.notch.height - page.fieldTop}px`}
    >
      {@render search()}
    </div>
  {/if}

  {#if showGreeting}
    <p class="greeting" style:bottom={`${height - page.mark.y + 18}px`}>
      {greeting}
    </p>
  {/if}

  {#if page.when !== null}
    <p class="when" style:top={`${page.when}px`}>
      <time class="time" datetime={now.toISOString()}
        >{#if face.period !== null && face.periodLeading}<span class="period"
            >{`${face.period} `}</span
          >{/if}{face.time}{#if face.period !== null && !face.periodLeading}<span class="period"
            >{` ${face.period}`}</span
          >{/if}</time
      ><span class="date">{date}</span>
    </p>
  {/if}

  <!-- In a narrow pane the controls sit above the field. -->
  {#if wallpaperBox}
    <div
      class="control"
      style={at(wallpaperBox)}
      style:translate={`0 ${stepDown(wallpaperBox)}px`}
      style:transition-duration={`${caption.duration}ms`}
    >
      <IconButton
        icon={Image01Icon}
        label={m.ntp_wallpaper()}
        shape="circle"
        size={16}
        buttonSize={32}
        disabled={wallpaperBusy}
        onclick={() => void importWallpaper()}
      />
    </div>
  {/if}
  {#if oncustomize && page.controls.at(-1)}
    <div
      class="control"
      style={at(page.controls.at(-1)!)}
      style:translate={`0 ${stepDown(page.controls.at(-1)!)}px`}
      style:transition-duration={`${caption.duration}ms`}
    >
      <IconButton
        icon={Settings01Icon}
        label={m.settings_customize_newtab()}
        shape="circle"
        size={16}
        buttonSize={32}
        onclick={oncustomize}
      />
    </div>
  {/if}

  {#if wallpaperFailure}
    <p class="wallpaper-failure" role="alert">{wallpaperFailure}</p>
  {/if}

  <!-- A private window has no figures; what it promises stands in their place. -->
  {#if incognito}
    <p class="note">{m.ntp_private()}</p>
  {:else if figures.length}
    <!-- The day in figures, along the foot of the page; they step aside
         while a search is open. -->
    <div class="figures">
      {#each figures as figure (figure)}
        {#if figure === "trackers"}
          <div class="figure">
            <Icon icon={Shield01Icon} size={14} /><span class="name"
              >{m.ntp_trackers_blocked()}</span
            ><span class="value">{number.format(blocked ?? 0)}</span>
          </div>
        {:else if figure === "focus"}
          <button type="button" class="figure" onclick={ontime}>
            <Icon icon={Clock01Icon} size={14} /><span class="name">{m.ntp_focused()}</span><span
              class="value">{focusSpan(focusMinutes)}</span
            ><span
              class="meter"
              role="meter"
              aria-label={m.ntp_focus_goal({ goal: focusSpan(focusGoalMinutes) })}
              aria-valuemin={0}
              aria-valuemax={focusGoalMinutes}
              aria-valuenow={Math.min(focusMinutes, focusGoalMinutes)}
              ><span class="fill" style:transform={`scaleX(${focusShare})`}></span></span
            >
          </button>
        {:else}
          <button type="button" class="figure" onclick={ontasks}>
            <Icon icon={CheckListIcon} size={14} /><span class="name">{m.ntp_due_today()}</span
            ><span class="value">{due.today}</span><span class="foot" class:late={due.overdue > 0}
              >{due.overdue > 0
                ? m.ntp_overdue({ count: due.overdue })
                : m.ntp_nothing_overdue()}</span
            >
          </button>
        {/if}
      {/each}
    </div>
  {/if}
</section>

<style>
  /* Whatever the page leaves open is the window: the chrome's own colour on
     an opaque window, and its material where it has one. Below the horizon
     the page is the colour the sky dissolves into. Everything is placed in
     the page's physical pixels, which do not mirror in a right-to-left page. */
  .newtab {
    --sky-paper: var(--sky-day-paper);
    --sky-shadow: var(--sky-day-shadow);
    --sky-ink: var(--sky-day-ink);
    --sky-name: var(--sky-day-name);
    --sky-type-edge: var(--sky-day-type-edge);
    --sky-type-halo: var(--sky-day-type-halo);
    --sky-lip: var(--sky-day-lip);
    --disc-fill: var(--sky-day-disc-fill);
    --disc-rim: var(--sky-day-disc-rim);
    --sky-card: var(--sky-day-card);
    --sky-card-rim: var(--sky-day-card-rim);
    --sky-card-edge: var(--sky-day-card-edge);
    --sky-edge: var(--sky-day-edge);
    --sky-edge-half: var(--sky-day-edge-half);
    --sky-edge-faint: var(--sky-day-edge-faint);

    position: relative;
    block-size: 100%;
    overflow: hidden;
    background: var(--color-chrome);
    isolation: isolate;
    container: newtab / inline-size;
  }

  .newtab[data-scene="night"] {
    --sky-paper: var(--sky-night-paper);
    --sky-shadow: var(--sky-night-shadow);
    --sky-ink: var(--sky-night-ink);
    --sky-name: var(--sky-night-name);
    --sky-type-edge: var(--sky-night-type-edge);
    --sky-type-halo: var(--sky-night-type-halo);
    --sky-lip: var(--sky-night-lip);
    --disc-fill: var(--sky-night-disc-fill);
    --disc-rim: var(--sky-night-disc-rim);
    --sky-card: var(--sky-night-card);
    --sky-card-rim: var(--sky-night-card-rim);
    --sky-card-edge: var(--sky-night-card-edge);
    --sky-edge: var(--sky-night-edge);
    --sky-edge-half: var(--sky-night-edge-half);
    --sky-edge-faint: var(--sky-night-edge-faint);
  }

  :global(:root:not([data-material="none"])[data-material]) .newtab {
    background: transparent;
  }

  .newtab.custom {
    --sky-card: var(--color-field);
    --sky-card-rim: var(--color-border);
    --sky-card-edge: var(--color-border);
    --disc-fill: var(--color-surface);
    --sky-shadow: var(--newtab-image-dim);
    --sky-ink: var(--sky-night-ink);
    --sky-name: var(--sky-night-name);
    --sky-type-edge: var(--newtab-image-dim);
    --sky-type-halo: var(--newtab-image-dim);
    --disc-rim: var(--color-border);
  }

  .page,
  .sky,
  .gradient-fill {
    position: absolute;
    inset: 0;
  }

  .gradient-fill {
    transition: transform 0.35s ease-out;
  }

  /* Only while the pointer is moving it: a permanent will-change keeps a
     full-screen layer alive on an idle new tab for nothing. */
  .gradient-fill[data-drifting] {
    will-change: transform;
  }

  /* Deep colour in either mode: the night sky's white ink stands on it,
     and the grounds themselves live with the sky tokens. */
  .newtab.gradient {
    --sky-paper: transparent;
    --sky-ink: var(--sky-night-ink);
    --sky-name: var(--sky-night-name);
    --sky-type-edge: var(--sky-night-type-edge);
    --sky-type-halo: var(--sky-night-type-halo);
    --disc-fill: var(--sky-night-disc-fill);
    --disc-rim: var(--sky-night-disc-rim);
    --sky-edge: transparent;
    --sky-edge-half: transparent;
    --sky-edge-faint: transparent;
  }

  .gradient-fill[data-gradient="basunanda"] {
    background: var(--newtab-gradient-basunanda);
  }

  .gradient-fill[data-gradient="wallpaper"] {
    background: url("/basunanda-wallpaper.webp") center / cover no-repeat;
  }

  .gradient-fill[data-gradient="aurora"] {
    background: var(--newtab-gradient-aurora);
  }

  .gradient-fill[data-gradient="dusk"] {
    background: var(--newtab-gradient-dusk);
  }

  .gradient-fill[data-gradient="ocean"] {
    background: var(--newtab-gradient-ocean);
  }

  .gradient-fill[data-gradient="ember"] {
    background: var(--newtab-gradient-ember);
  }

  .gradient-fill[data-gradient="senja"] {
    background: var(--newtab-wallpaper-senja);
  }

  .gradient-fill[data-gradient="samudra"] {
    background: var(--newtab-wallpaper-samudra);
  }

  .gradient-fill[data-gradient="rimba"] {
    background: var(--newtab-wallpaper-rimba);
  }

  .gradient-fill[data-gradient="batik"] {
    background: var(--newtab-wallpaper-batik);
  }

  .gradient-fill[data-gradient="wayang"] {
    background: var(--newtab-wallpaper-wayang);
  }

  .page {
    background: var(--sky-paper);
  }

  /* The picture eases off at the page's sides rather than ending at them,
     so a bright cloud sinks into the edge instead of meeting whatever the
     window's glass is showing beside it. */
  .newtab:not(.custom) .page::after {
    position: absolute;
    inset: 0;
    background: linear-gradient(
      to right,
      var(--sky-edge) 0,
      var(--sky-edge-half) 2.5%,
      var(--sky-edge-faint) 5.5%,
      transparent 9%,
      transparent 91%,
      var(--sky-edge-faint) 94.5%,
      var(--sky-edge-half) 97.5%,
      var(--sky-edge) 100%
    );
    content: "";
    pointer-events: none;
  }

  .sky {
    background-repeat: no-repeat;
  }

  .rim {
    position: absolute;
    inset-block-start: 0;
    inset-inline: 0;
    inline-size: 100%;
    pointer-events: none;
  }

  /* Light along the notch's foot: white by day, a cool moonlit tone at
     night, where white would read as a drawn border. */
  .rim path {
    fill: none;
    stroke-width: 1;
  }

  .lip {
    stop-color: var(--sky-lip);
  }

  .mark {
    position: absolute;
    overflow: visible;
    pointer-events: none;
  }

  .name {
    fill: var(--sky-name);
  }

  .glint {
    stop-color: var(--sky-glint);
  }

  .drag {
    position: absolute;
    z-index: 1;
    inset-block-start: 0;
    inset-inline: 0;
  }

  /* The field fills the notch: the window's glass is its material. */
  .field {
    position: absolute;
    z-index: 2;
    inset-inline: 0;
    margin-inline: auto;
  }

  .greeting,
  .when {
    position: absolute;
    inset-inline: 0;
    margin: 0 auto;
    color: var(--sky-ink);
    text-align: center;
    text-shadow:
      0 0 1px var(--sky-type-edge),
      0 1px 5px var(--sky-type-edge),
      0 1px 18px var(--sky-type-halo);
    pointer-events: none;
  }

  .greeting {
    font-size: 11.5px;
    font-weight: 600;
    line-height: 16px;
    letter-spacing: 0.18em;
    text-transform: uppercase;
    opacity: 0.86;
  }

  /* One line under the name: the time set firm, the date beside it a step
     quieter, a point of light between them. */
  .when {
    display: flex;
    align-items: baseline;
    justify-content: center;
    gap: 8px;
    font-size: 16px;
    line-height: 20px;
  }

  .time {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.01em;
  }

  .period {
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    opacity: 0.86;
  }

  .date {
    font-weight: 400;
    opacity: 0.86;
  }

  .date::before {
    content: "";
    display: inline-block;
    inline-size: 3px;
    block-size: 3px;
    margin-inline-end: 8px;
    border-radius: var(--radius-capsule);
    background: currentcolor;
    vertical-align: middle;
    opacity: 0.6;
  }

  /* A disc of light on the sky: the sky behind it is still, so it needs no
     blur of its own. */
  .control {
    position: absolute;
    z-index: 1;
    transition-property: translate;
    transition-timing-function: var(--ease-emphasized);
    display: grid;
    place-items: center;
    border-radius: var(--radius-capsule);
    background: var(--disc-fill);
    box-shadow:
      inset 0 0 0 0.5px var(--disc-rim),
      inset 0 1px 0 var(--disc-rim);
    color: var(--sky-ink);
  }

  /* In the notch these controls sit on the window, outside the picture. */
  .stacked .control {
    --sky-ink: var(--color-text);
    --disc-fill: var(--color-fill);
    --disc-rim: var(--color-border);
  }

  /* White on the sky for the buttons alone. */
  .control :global(.icon-button) {
    --color-text: var(--sky-ink);
    --color-muted: var(--sky-ink);
    --color-label-secondary: var(--sky-ink);
  }

  /* A refused wallpaper says so on a capsule of its own, above the figures,
     readable on the sky and on any picture alike. */
  .wallpaper-failure {
    position: absolute;
    z-index: 1;
    inset-inline: 0;
    inset-block-end: 68px;
    inline-size: fit-content;
    max-inline-size: calc(100% - 48px);
    margin: 0 auto;
    padding: 7px 14px;
    border-radius: var(--radius-capsule);
    background: var(--color-surface);
    box-shadow:
      inset 0 0 0 0.5px var(--color-border),
      var(--shadow-float);
    color: var(--color-danger);
    font-size: var(--text-label);
    line-height: 1.5;
    text-align: center;
  }

  .note {
    position: absolute;
    inset-inline: 0;
    inset-block-end: 28px;
    margin: 0 auto;
    padding-inline: 24px;
    color: var(--color-faint);
    font-size: var(--text-label);
    line-height: 1.5;
    text-align: center;
  }

  /* The day's figures: quiet capsules on the page, each read as one line. */
  .figures {
    position: absolute;
    inset-inline: 0;
    inset-block-end: 24px;
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    padding-inline: 24px;
    transition:
      opacity var(--motion-base) var(--ease-out),
      translate var(--motion-base) var(--ease-out);
  }

  /* Open results take the sky to themselves: the name and the time step
     back under them rather than showing round them, and return as soon as
     the results close, whatever is left in the field. Each is only as large as
     itself, so the fade composites a few small layers and repaints nothing. */
  .mark,
  .greeting,
  .when {
    transition: opacity var(--motion-base) var(--ease-out);
  }

  .newtab:has(:global(.dock[data-open="true"])) :is(.mark, .greeting, .when) {
    opacity: 0;
  }

  .figure {
    display: flex;
    align-items: center;
    gap: 7px;
    block-size: 34px;
    padding: 0 14px 0 12px;
    border: 0;
    border-radius: var(--radius-capsule);
    background: color-mix(in srgb, var(--color-text) 5%, transparent);
    color: var(--color-muted);
    font: inherit;
    font-size: 12.5px;
    font-weight: 500;
    white-space: nowrap;
    animation: arrive var(--motion-page) var(--ease-emphasized) 80ms backwards;
  }

  .figure :global(svg) {
    flex: none;
    color: var(--color-faint);
  }

  button.figure {
    cursor: default;
    outline: none;
    transition:
      background-color var(--motion-instant) var(--ease-smooth),
      scale var(--motion-slow) var(--ease-smooth);
  }

  button.figure:hover {
    background: color-mix(in srgb, var(--color-text) 9%, transparent);
  }

  button.figure:active {
    scale: 0.97;
    transition-duration: var(--motion-fast);
  }

  button.figure:focus-visible {
    outline: 2px solid var(--color-ring);
    outline-offset: 2px;
  }

  .value {
    color: var(--color-text);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .foot {
    color: var(--color-faint);
  }

  .foot.late {
    color: var(--color-danger);
  }

  /* The day's progress toward the aim. */
  .meter {
    position: relative;
    flex: none;
    inline-size: 28px;
    block-size: 3px;
    margin-inline-start: 2px;
    overflow: hidden;
    border-radius: var(--radius-capsule);
    background: var(--color-fill-strong);
  }

  .fill {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--color-text);
    transform-origin: left center;
  }

  .custom .control {
    --sky-ink: var(--color-text);
  }

  .gradient .figure {
    background: var(--newtab-gradient-figure);
    color: var(--newtab-gradient-figure-ink);
  }

  .gradient .figure .value {
    color: var(--sky-night-ink);
  }

  .gradient .figure .foot:not(.late) {
    color: var(--newtab-gradient-figure-faint);
  }

  .gradient button.figure:hover {
    background: var(--newtab-gradient-figure-hover);
  }

  .custom .figure {
    background: var(--figure-surface, var(--color-surface));
    color: var(--color-label-secondary);
  }

  .custom .figure .foot:not(.late) {
    color: var(--color-label-secondary);
  }

  /* A wash, not a live blur: it keeps arbitrary wallpaper legible at no GPU cost. */
  :global(:root:not([data-material="none"])[data-material]) .newtab.custom {
    --figure-surface: color-mix(in srgb, var(--color-surface) 92%, transparent);
  }

  .custom button.figure:hover {
    background: color-mix(
      in srgb,
      var(--color-text) 9%,
      var(--figure-surface, var(--color-surface))
    );
  }

  /* A narrow pane keeps each figure to its icon and value on one row; the
     rest is still read out. */
  @container newtab (inline-size < 720px) {
    .figure .name,
    .figure .foot {
      position: absolute;
      inline-size: 1px;
      block-size: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }

  @container newtab (inline-size < 300px) {
    .when {
      flex-direction: column;
      align-items: center;
      gap: 2px;
    }

    .date {
      font-size: var(--text-label);
    }

    .date::before {
      display: none;
    }

    .figures {
      padding-inline: 8px;
      gap: 4px;
    }

    .figure {
      gap: 4px;
      padding-inline: 8px;
    }
  }

  /* The first new tab of a session waits for its sky, then the sky and
     what stands on it come up together. */
  .arriving :is(.sky, .mark, .greeting, .when, .control) {
    transition: opacity 640ms var(--ease-out);
  }

  .arriving:not([data-ready="true"]) :is(.sky, .mark, .greeting, .when, .control) {
    opacity: 0;
  }

  /* Every new tab after the first comes up out of its own horizon: the
     picture settles in as the window turns to the sky, and the name rises
     out of the dots into focus, with the time a beat behind it. */
  .entering .page {
    animation: settle 320ms var(--ease-out) backwards;
  }

  .entering .mark {
    animation: rise 720ms var(--ease-emphasized) 40ms backwards;
  }

  .entering :is(.greeting, .when) {
    animation: rise-after 640ms var(--ease-emphasized) 120ms backwards;
  }

  @keyframes settle {
    from {
      opacity: 0;
    }
  }

  @keyframes rise {
    from {
      opacity: 0;
      filter: blur(8px);
      translate: 0 18px;
    }
  }

  @keyframes rise-after {
    from {
      opacity: 0;
      translate: 0 10px;
    }
  }

  @keyframes arrive {
    from {
      opacity: 0;
    }
  }

  @media (forced-colors: active) {
    .sky,
    .gradient-fill {
      display: none;
    }

    .custom .figure,
    .custom button.figure:hover {
      background: Canvas;
      color: CanvasText;
    }

    .name {
      fill: CanvasText;
    }

    .greeting,
    .when {
      color: CanvasText;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .figure,
    .entering :is(.page, .mark, .greeting, .when) {
      animation: none;
    }

    .arriving :is(.sky, .mark, .greeting, .when, .control),
    .figures {
      transition: none;
    }
  }

  :global(:root[data-reduce-motion="true"])
    :is(.figure, .entering .page, .entering .mark, .entering .greeting, .entering .when) {
    animation: none;
  }

  :global(:root[data-reduce-motion="true"])
    :is(.arriving .sky, .arriving .mark, .arriving .control, .figures) {
    transition: none;
  }
</style>
