<script lang="ts">
  import { installCloseService } from "$shared/lib/close";
  import "$styles/global.css";
  import { onMount, untrack } from "svelte";
  import { WebExtensionAccessPrompt, WebExtensionReview } from "$features/webext";
  import { webext } from "$domain/webext";
  import { PagePermissionPrompt } from "$features/permissions";
  import { updateNotices } from "$features/updates";
  import * as sidebar from "$session/sidebar-mode.svelte";
  import { Dividers } from "$features/split";
  import { commands } from "$shared/ipc/bindings";
  import { IS_MAC } from "$shared/platform";
  import { blocker } from "$domain/blocker";
  import { extensions } from "$domain/extensions";
  import { favicons } from "$domain/favicons";
  import { layout } from "$domain/layout";
  import { operations } from "$domain/operations";
  import { pagePermissions } from "$domain/permissions";
  import { runtime } from "$domain/runtime";
  import { mediaPlayer } from "$domain/media-player";
  import { updates } from "$domain/updates";
  import { focus } from "$domain/time";
  import { tabs } from "$domain/tabs";
  import { theme } from "$domain/appearance";
  import { uiCommands as ui } from "$domain/ui-commands";
  import { surface as browserPage } from "$domain/surface";
  import * as motion from "$session/motion.svelte";
  import * as tools from "$session/tools.svelte";
  import { preferences } from "$domain/preferences";
  import { keymap } from "$domain/keymap";
  import { browserImport, nativeImportAdapter } from "$domain/browser-import";
  import { findInPage } from "$features/address";
  import { acceleratorFrom } from "$shared/lib/accelerator";
  import { applyLanguage } from "$shared/lib/locale.svelte";
  import { fullscreen } from "$shared/lib/fullscreen.svelte";
  import { applySpaceTheme, spaceThemeValues } from "$features/tabs";
  import * as m from "$shared/i18n/messages";
  import Shell from "./Shell.svelte";

  // Follows the stored preference and nothing else. Adopting reads the
  // sidebar's own shape; tracked, that read made every toggle re-adopt the
  // not-yet-saved old value, bouncing the column back and forth and cutting
  // the page's slide short.
  // The top strip normalizes the preferences that only make sense for a
  // column — compact/auto-hide shapes, a floating address, app-full —
  // instead of letting them fight the strip. Stored values are left
  // alone, so returning to the sidebar restores them as chosen.
  const topLayout = () =>
    preferences.value("ui.tab-layout") === "top" ||
    preferences.value("ui.tab-layout") === "horizontal";
  $effect(() => {
    const top = topLayout() && browserPage.currentPage() !== "work";
    theme.applyIdentity({
      "data-style": preferences.value("ui.style"),
      "data-shell-mode": top ? "browser" : preferences.value("ui.shell-mode"),
      "data-cursor": preferences.value("ui.cursor"),
      "data-sidebar-position": top ? "left" : preferences.value("sidebar.position"),
      "data-sidebar-shape": top ? "panel" : preferences.value("sidebar.shape"),
      "data-sidebar-labels": top ? "both" : preferences.value("sidebar.labels"),
      "data-sidebar-material": top ? "theme" : preferences.value("sidebar.material"),
      "data-sidebar-icon-size": top ? "medium" : preferences.value("sidebar.icon-size"),
      "data-window-inset": preferences.value("ui.window-inset"),
      "data-address-position": top ? "sidebar" : preferences.value("ui.address-position"),
      "data-chrome-layout": top ? "standard" : preferences.value("ui.chrome-layout"),
      "data-tab-layout": preferences.value("ui.tab-layout"),
      "data-fullscreen-style": preferences.value("ui.fullscreen-style"),
      "data-fullscreen": String(fullscreen()),
    });
    const root = document.documentElement;
    root.style.setProperty(
      "--window-inset-margin",
      `${preferences.value("ui.window-inset-margin")}px`,
    );
    root.style.setProperty(
      "--window-inset-radius",
      `${preferences.value("ui.window-inset-radius")}px`,
    );
  });

  $effect(() => {
    const behavior = preferences.value("sidebar.behavior");
    // Each behaviour is its own shape: always keeps the chosen column,
    // hover keeps the compact rail in view, and auto-hide / hidden (or the
    // full-page window mode) put the chrome away. Auto-hide returns on
    // the edge peek; hidden stays away until a tool or shortcut asks.
    const mode =
      topLayout() && browserPage.currentPage() !== "work"
        ? "default"
        : preferences.value("ui.shell-mode") === "app-full" ||
            behavior === "auto-hide" ||
            behavior === "hidden"
          ? "hidden"
          : behavior === "hover"
            ? "compact"
            : preferences.value("sidebar.mode");
    if (mode === "default" || mode === "compact" || mode === "hidden")
      untrack(() => sidebar.adoptMode(mode));
  });

  // Native geometry follows the chosen layout: sidebar side, top tab
  // strip, and the floating margin. Fullscreen decides the margin by its
  // own style; outside it, the floating-window setting does.
  let sentLayout = "";
  $effect(() => {
    const margin = Math.max(
      0,
      Math.min(64, Number(preferences.value("ui.window-inset-margin")) || 0),
    );
    const inset = fullscreen()
      ? preferences.value("ui.fullscreen-style") === "floating"
        ? margin
        : 0
      : preferences.value("ui.window-inset") === "true"
        ? margin
        : 0;
    const top = topLayout() && browserPage.currentPage() !== "work";
    const layout = {
      sidebarRight: !top && preferences.value("sidebar.position") === "right",
      // The strip stays reserved through Settings and the other browser
      // pages, which draw under it; only Work returns to its rail. That
      // keeps one geometry across the switch, so the page beneath never
      // has to be re-presented into a different rect.
      topTabs: top,
      inset,
    };
    const key = JSON.stringify(layout);
    if (key === sentLayout) return;
    sentLayout = key;
    void commands.chromeSetLayout(layout.sidebarRight, layout.topTabs, layout.inset);
  });

  $effect(() => {
    const width = Number(preferences.value("sidebar.width"));
    if (width >= 180 && width <= 460) untrack(() => sidebar.applyDragWidth(width));
  });

  $effect(() => {
    theme.applyUiPreferences(
      preferences.value("ui.accent"),
      preferences.value("ui.reduce-motion") === "true",
    );
  });

  // A space with a theme of its own dresses the whole window while it is
  // active. Read as plain values, so a projection that changes nothing about
  // it does not apply the theme again.
  const worn = $derived(
    spaceThemeValues(tabs.activeSpace()?.theme ?? null, {
      theme: preferences.value("ui.theme"),
      custom: preferences.value("ui.theme-custom"),
    }),
  );
  const wornTheme = $derived(worn.theme);
  const wornCustom = $derived(worn.custom);
  $effect(() => {
    const next = {
      theme: wornTheme,
      custom: wornCustom,
      level: preferences.value("ui.theme-contrast"),
      contrast: preferences.value("ui.contrast") === "true",
      font: preferences.value("ui.font"),
      fontSize: preferences.value("ui.font-size"),
      codeFont: preferences.value("ui.code-font"),
    };
    const space = tabs.activeSpaceId();
    untrack(() =>
      applySpaceTheme(space, JSON.stringify(next), () => theme.applyCustomization(next)),
    );
  });

  $effect(() => void applyLanguage(preferences.value("ui.language")));

  $effect(() => {
    theme.applyLayout({
      density:
        preferences.value("ui.density") === "compact"
          ? "compact"
          : preferences.value("ui.density") === "spacious"
            ? "spacious"
            : "comfortable",
      contrast: preferences.value("ui.contrast") === "true",
    });
  });

  // A prompt in the sidebar leaves the page and chrome usable; only the
  // sheet, shown without that column, holds the window.
  let pagePermissionSheet = $derived(
    pagePermissions.prompt()?.in_sidebar === false ? pagePermissions.prompt() : null,
  );
  let consentActive = $derived(
    pagePermissionSheet !== null || webext.review() !== null || webext.accessRequest() !== null,
  );

  // Page keystrokes are matched natively (menu bar, engine key tables, the
  // GTK window handler); these are the same keys while chrome has focus,
  // read from the one resolved keymap.
  function handleKeydown(event: KeyboardEvent) {
    // The native content stage is suppressed while this browser-owned modal
    // is active. Keep chrome shortcuts from mutating tabs behind it as well.
    if (consentActive || event.defaultPrevented || event.isComposing) return;
    const pressed = acceleratorFrom(event, IS_MAC);
    if (pressed === null) return;
    const command = keymap.commandFor(event, IS_MAC, pressed);
    if (command === null) return;
    event.preventDefault();
    void commands.runCommand(command);
  }

  onMount(installCloseService);
  // The startup read can land before the session has a profile, which lists
  // nothing; read again once the profile is known, and when it changes.
  let extensionProfile = $derived(tabs.profile()?.id);
  $effect(() => {
    if (extensionProfile) void webext.refresh();
  });
  // The listing in front shows the browser's own install button in the page.
  let frontTab = $derived(tabs.activeTab()?.id);
  let frontListing = $derived(
    webext.isAvailable() && browserPage.currentPage() === null
      ? extensions.chromeStoreListingId(tabs.activeTab()?.url ?? "")
      : null,
  );
  // Again as loading ends: a view replaced under the tab starts with none.
  let frontLoading = $derived(tabs.activeTab()?.loading ?? false);
  $effect(() => {
    void frontLoading;
    if (frontTab === undefined || frontListing === null) return;
    webext.showStoreButton(frontTab, frontListing, (state) =>
      state === "remove"
        ? m.webext_store_remove()
        : state === "adding"
          ? m.webext_store_adding()
          : m.webext_store_install(),
    );
  });
  onMount(() => {
    let disposed = false;

    // Each async initializer performs its synchronous setup before its first
    // await. In particular, tabs installs every scoped projection listener
    // before bootstrap can ask native code for a snapshot.
    const themeReady = theme.init();

    // Runtime status is emitted by the same actor-ordered bootstrap that
    // supplies tabs, so its listener must exist before tabs starts bootstrap.
    const toolsReady = tools.init();
    const browserPageReady = browserPage.init();
    const preferencesReady = preferences.init();
    const runtimeReady = runtime.init();
    // Native offers the player with the same bootstrap that supplies tabs.
    void mediaPlayer.init();
    void focus.init();
    void updates.init();
    void updateNotices.init();
    const extensionsReady = extensions.init();
    void webext.refresh();
    const stopAccess = webext.listenForAccess();
    const stopStoreClicks = webext.listenForStoreClicks();
    const stopDrops = webext.listenForDrops(() => browserPage.currentPage() !== "work");
    const pagePermissionsReady = pagePermissions.init();

    // Rasters are emitted immediately before the projection that references
    // them, so this listener must exist before tabs asks native to bootstrap.
    const faviconsReady = favicons.init();
    const tabsReady = tabs.init();
    const sidebarReady = sidebar.init();
    const uiEventsReady = ui.init();
    void keymap.init();
    // An embedder (a test) may have provided its own port already.
    const ownsImport = !browserImport.available();
    if (ownsImport) browserImport.provide(nativeImportAdapter());
    void operations.init();
    void blocker.init();
    if (!IS_MAC) void layout.init();
    document.addEventListener("keydown", handleKeydown);

    void (async () => {
      try {
        await Promise.all([
          toolsReady,
          browserPageReady,
          preferencesReady,
          themeReady,
          runtimeReady,
          extensionsReady,
          pagePermissionsReady,
          faviconsReady,
          tabsReady,
          uiEventsReady,
          sidebarReady,
        ]);
        if (disposed) return;
        // Sidebar shape settles from the stored preference, the preference
        // projection and the first destination in no guaranteed order, and
        // a path that changed nothing publishes nothing. With sidebar and
        // preferences both ready, re-publish once so native layout matches
        // the column before the window is admitted.
        sidebar.publishSidebarLayout();
        await applyLanguage(preferences.value("ui.language"));
        if (disposed) return;

        // A hidden native window can suspend animation frames indefinitely.
        // Resolve style/layout synchronously before admitting native reveal.
        void document.documentElement.getBoundingClientRect();
        void getComputedStyle(document.body).backgroundColor;
        if (!(await commands.uiReady())) {
          throw new Error("native startup gate rejected UI");
        }
        motion.reveal();
      } catch {
        // Native owns the fail-closed watchdog. Keep attacker-controlled page
        // data and native internals out of this static diagnostic.
        console.error("trusted UI initialization failed");
      }
    })();

    return () => {
      disposed = true;
      theme.dispose();
      browserPage.dispose();
      tools.dispose();
      motion.dispose();
      preferences.dispose();
      operations.dispose();
      blocker.dispose();
      runtime.dispose();
      mediaPlayer.dispose();
      updates.dispose();
      updateNotices.dispose();
      focus.dispose();
      extensions.dispose();
      pagePermissions.dispose();
      void stopAccess.then((stop) => stop());
      void stopStoreClicks.then((stop) => stop());
      void stopDrops.then((stop) => stop());
      favicons.dispose();
      tabs.dispose();
      ui.dispose();
      keymap.dispose();
      findInPage.dispose();
      if (ownsImport) browserImport.provide(null);
      if (!IS_MAC) layout.dispose();
      document.removeEventListener("keydown", handleKeydown);
    };
  });
</script>

<div class="contents" inert={consentActive}>
  <Shell />
  {#if !IS_MAC}
    <Dividers />
  {/if}
</div>
{#if webext.review() !== null}
  <WebExtensionReview review={webext.review()!} />
{:else if webext.accessRequest() !== null}
  {#key webext.accessRequest()!.request}
    <WebExtensionAccessPrompt request={webext.accessRequest()!} />
  {/key}
{:else if pagePermissionSheet !== null}
  {#key `${pagePermissionSheet.profile_id}:${pagePermissionSheet.item_id}:${pagePermissionSheet.request_id}`}
    <PagePermissionPrompt prompt={pagePermissionSheet} />
  {/key}
{/if}
