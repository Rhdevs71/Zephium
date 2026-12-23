<script lang="ts">
  import PreferenceSelect from "../PreferenceSelect.svelte";
  import PreferenceSwitch from "../PreferenceSwitch.svelte";
  import ZoomLevels from "../ZoomLevels.svelte";
  import ModePicker from "../appearance/ModePicker.svelte";
  import ThemeGallery from "../appearance/ThemeGallery.svelte";
  import ThemeColors from "../appearance/ThemeColors.svelte";
  import FontPicker from "../appearance/FontPicker.svelte";
  import { createThemeEditor } from "../../lib/theme-editor.svelte";
  import { codeFonts, installedCodeFonts } from "../../lib/code-fonts";
  import * as m from "$shared/i18n/messages";
  import { preferences } from "$domain/preferences";
  import type { Mode } from "$domain/appearance";
  import Select from "$shared/ui/Select";
  import Switch from "$shared/ui/Switch";
  import Slider from "$shared/ui/Slider";
  import SegmentedControl from "$shared/ui/SegmentedControl";
  import SettingsGroup from "$shared/ui/SettingsGroup";
  import SettingsRow from "$shared/ui/SettingsRow";
  import { onDestroy, onMount } from "svelte";
  import { IS_WINDOWS } from "$shared/platform";

  const editor = createThemeEditor();
  onDestroy(() => editor.dispose());

  // Read from the root as the page is created, so its first frame is
  // already in the window's mode and material.
  const root = document.documentElement;
  const rootMode = (): Mode => (root.dataset.theme === "light" ? "light" : "dark");
  let material = $state(root.dataset.material ?? "none");
  let windowMode = $state<Mode>(rootMode());
  // Colours are edited for one mode at a time; it starts as the window's.
  let mode = $state<Mode>(rootMode());
  let installed = $state<string[]>([]);
  onMount(() => {
    const update = () => {
      material = root.dataset.material ?? "none";
      const next = rootMode();
      if (next !== windowMode) mode = next;
      windowMode = next;
    };
    update();
    installed = installedCodeFonts();
    const observer = new MutationObserver(update);
    observer.observe(root, { attributes: true, attributeFilter: ["data-material", "data-theme"] });
    return () => observer.disconnect();
  });

  const materialOptions = IS_WINDOWS
    ? [
        { value: "auto", label: m.settings_material_automatic() },
        { value: "mica", label: m.settings_material_mica() },
        { value: "mica_alt", label: m.settings_material_mica_alt() },
        { value: "acrylic", label: m.settings_material_acrylic() },
        { value: "none", label: m.settings_material_none() },
      ]
    : [
        { value: "auto", label: m.settings_material_automatic() },
        { value: "liquid_glass", label: m.settings_material_glass() },
        { value: "vibrancy", label: m.settings_material_vibrancy() },
        { value: "none", label: m.settings_material_solid() },
      ];
  // A choice the system cannot install right now, such as glass on an older
  // macOS or any material under Reduce Transparency, says what is showing.
  let fallback = $derived.by(() => {
    const chosen = preferences.value("ui.material");
    return chosen !== "auto" && material !== "" && chosen !== material;
  });
  const materials: Record<string, () => string> = {
    liquid_glass: m.settings_material_glass,
    vibrancy: m.settings_material_vibrancy,
    acrylic: m.settings_material_acrylic,
    mica: m.settings_material_mica,
    mica_alt: m.settings_material_mica_alt,
    none: m.settings_material_solid,
  };

  // The tint is shown as it is dragged and written once it rests. Windows
  // tints with the theme on its own, so there it is not offered.
  let tintDraft = $state<number | null>(null);
  let tint = $derived(tintDraft ?? Number(preferences.value("ui.window-tint")));
  let tintTimer: ReturnType<typeof setTimeout> | null = null;
  function writeTint() {
    if (tintTimer !== null) clearTimeout(tintTimer);
    tintTimer = null;
    if (tintDraft === null) return;
    const next = String(tintDraft);
    void preferences.set("ui.window-tint", next).finally(() => {
      if (tintTimer === null) tintDraft = null;
    });
  }
  function dragTint(value: number) {
    tintDraft = value;
    if (tintTimer !== null) clearTimeout(tintTimer);
    tintTimer = setTimeout(writeTint, 400);
  }
  onDestroy(writeTint);

  const identityRows = [
    {
      id: "appearance.style",
      key: "ui.style",
      title: m.look_style,
      desc: m.look_style_desc,
      options: [
        ["basunanda", m.style_basunanda],
        ["wayang", m.style_wayang],
        ["batik", m.style_batik],
        ["senja", m.style_senja],
        ["samudra", m.style_samudra],
        ["rimba", m.style_rimba],
        ["kucing", m.style_kucing],
        ["anjing", m.style_anjing],
        ["minimal", m.style_minimal],
      ],
    },
    {
      id: "appearance.shell-mode",
      key: "ui.shell-mode",
      title: m.look_shell_mode,
      desc: m.look_shell_mode_desc,
      options: [
        ["browser", m.shell_browser],
        ["app-full", m.shell_app_full],
      ],
    },
    {
      id: "appearance.tab-layout",
      key: "ui.tab-layout",
      title: m.look_tab_layout,
      desc: m.look_tab_layout_desc,
      options: [
        ["sidebar", m.tab_layout_sidebar],
        ["top", m.tab_layout_top],
      ],
    },
    {
      id: "appearance.fullscreen-style",
      key: "ui.fullscreen-style",
      title: m.look_fullscreen_style,
      desc: m.look_fullscreen_style_desc,
      options: [
        ["full", m.fullscreen_full],
        ["floating", m.fullscreen_floating],
      ],
    },
    {
      id: "appearance.sidebar-shape",
      key: "sidebar.shape",
      title: m.sidebar_shape,
      desc: m.sidebar_shape_desc,
      options: [
        ["panel", m.sidebar_shape_panel],
        ["floating", m.sidebar_shape_floating],
        ["pill", m.sidebar_shape_pill],
        ["minimal", m.sidebar_shape_minimal],
      ],
    },
    {
      id: "appearance.sidebar-position",
      key: "sidebar.position",
      title: m.sidebar_position,
      desc: m.sidebar_position_desc,
      options: [
        ["left", m.sidebar_left],
        ["right", m.sidebar_right],
      ],
    },
    {
      id: "appearance.sidebar-labels",
      key: "sidebar.labels",
      title: m.sidebar_labels,
      desc: m.sidebar_labels_desc,
      options: [
        ["both", m.labels_both],
        ["icons", m.labels_icons],
        ["text", m.labels_text],
      ],
    },
    {
      id: "appearance.sidebar-material",
      key: "sidebar.material",
      title: m.sidebar_material,
      desc: m.sidebar_material_desc,
      options: [
        ["theme", m.sidebar_material_theme],
        ["glass", m.sidebar_material_glass],
        ["solid", m.sidebar_material_solid],
        ["accent", m.sidebar_material_accent],
      ],
    },
    {
      id: "appearance.sidebar-behavior",
      key: "sidebar.behavior",
      title: m.sidebar_behavior,
      desc: m.sidebar_behavior_desc,
      options: [
        ["always", m.behavior_always],
        ["auto-hide", m.behavior_auto_hide],
        ["hover", m.behavior_hover],
        ["hidden", m.behavior_hidden],
      ],
    },
    {
      id: "appearance.sidebar-icon-size",
      key: "sidebar.icon-size",
      title: m.sidebar_icon_size,
      desc: m.sidebar_icon_size_desc,
      options: [
        ["small", m.icon_small],
        ["medium", m.icon_medium],
        ["large", m.icon_large],
      ],
    },
    {
      id: "appearance.cursor",
      key: "ui.cursor",
      title: m.look_cursor,
      desc: m.look_cursor_desc,
      options: [
        ["system", m.cursor_system],
        ["basunanda", m.cursor_basunanda],
        ["paw", m.cursor_paw],
        ["ring", m.cursor_ring],
        ["dot", m.cursor_dot],
      ],
    },
    {
      id: "appearance.address-position",
      key: "ui.address-position",
      title: m.look_address_position,
      desc: m.look_address_position_desc,
      options: [
        ["sidebar", m.address_sidebar],
        ["top", m.address_top],
        ["bottom", m.address_bottom],
        ["left", m.address_left],
        ["right", m.address_right],
      ],
    },
    {
      id: "appearance.chrome-layout",
      key: "ui.chrome-layout",
      title: m.look_chrome_layout,
      desc: m.look_chrome_layout_desc,
      options: [
        ["standard", m.chrome_standard],
        ["address-last", m.chrome_address_last],
        ["head-hidden", m.chrome_head_hidden],
        ["status-top", m.chrome_status_top],
      ],
    },
    {
      id: "appearance.loading",
      key: "ui.loading",
      title: m.look_loading,
      desc: m.look_loading_desc,
      options: [
        ["cat", m.loading_cat],
        ["dog", m.loading_dog],
        ["bar", m.loading_bar],
        ["dots", m.loading_dots],
        ["ring", m.loading_ring],
        ["none", m.loading_none],
      ],
    },
    {
      id: "appearance.mascot",
      key: "ui.mascot",
      title: m.look_mascot,
      desc: m.look_mascot_desc,
      options: [
        ["auto", m.mascot_auto],
        ["cat", m.loading_cat],
        ["dog", m.loading_dog],
        ["none", m.loading_none],
      ],
    },
  ] as const;

  let codeFontOptions = $derived([
    { value: "system", label: m.look_code_system() },
    ...codeFonts
      .filter(({ id }) => installed.includes(id) || preferences.value("ui.code-font") === id)
      .map(({ id, family }) => ({ value: id, label: family })),
  ]);
</script>

<SettingsGroup title={m.look_mode()}>
  <ModePicker
    spec={editor.current}
    contrast={preferences.value("ui.contrast") === "true" ? 100 : editor.contrast}
    glass={material !== "none" && material !== ""}
    tint={IS_WINDOWS ? 0 : tint}
  />
</SettingsGroup>

<SettingsGroup title={m.look_theme()} description={m.look_theme_desc()}>
  <ThemeGallery {editor} {mode} />
</SettingsGroup>

<SettingsGroup title={m.look_colors()}>
  <ThemeColors {editor} bind:mode />
</SettingsGroup>

<SettingsGroup title={m.look_window()}>
  <SettingsRow
    settingId="appearance.material"
    title={m.settings_material()}
    description={fallback
      ? m.settings_material_fallback({ material: materials[material]?.() ?? "" })
      : m.settings_material_desc()}
    ><Select
      label={m.settings_material()}
      labelHidden
      value={preferences.value("ui.material")}
      disabled={preferences.saving()}
      options={materialOptions}
      onchange={(v) => void preferences.set("ui.material", v)}
    /></SettingsRow
  >
  {#if !IS_WINDOWS && material !== "none" && material !== ""}
    <SettingsRow settingId="appearance.tint" title={m.look_tint()} description={m.look_tint_desc()}>
      <div class="slider">
        <Slider
          label={m.look_tint()}
          slim
          value={tint}
          format={(value) => `${value}%`}
          onchange={dragTint}
          oncommit={(value) => {
            tintDraft = value;
            writeTint();
          }}
        />
      </div>
    </SettingsRow>
  {/if}
  <SettingsRow
    settingId="appearance.sidebar"
    title={m.settings_sidebar()}
    description={m.settings_sidebar_desc()}
  >
    <Select
      label={m.settings_sidebar()}
      labelHidden
      value={preferences.value("sidebar.mode")}
      disabled={preferences.saving()}
      options={[
        { value: "default", label: m.settings_expanded() },
        IS_WINDOWS
          ? { value: "compact", label: m.settings_compact() }
          : { value: "hidden", label: m.settings_hidden() },
      ]}
      onchange={(v) => void preferences.set("sidebar.mode", v)}
    />
  </SettingsRow>
</SettingsGroup>

<SettingsGroup title={m.look_style()}>
  {#each identityRows as row (row.id)}
    <SettingsRow settingId={row.id} title={row.title()} description={row.desc()}>
      <Select
        label={row.title()}
        labelHidden
        value={preferences.value(row.key)}
        disabled={preferences.saving()}
        options={row.options.map(([value, label]) => ({ value, label: label() }))}
        onchange={(v) => {
          void preferences.set(row.key, v);
          // A style pack with a matching theme wears it: Kucing and Anjing
          // are whole looks, colours included, not only corner shapes.
          if (
            row.key === "ui.style" &&
            [
              "basunanda",
              "wayang",
              "batik",
              "senja",
              "samudra",
              "rimba",
              "kucing",
              "anjing",
            ].includes(v)
          )
            void preferences.set("ui.theme", v);
        }}
      />
    </SettingsRow>
  {/each}
  <SettingsRow
    settingId="appearance.window-inset"
    title={m.look_window_inset()}
    description={m.look_window_inset_desc()}
    ><Switch
      label={m.look_window_inset()}
      labelHidden
      checked={preferences.value("ui.window-inset") === "true"}
      disabled={preferences.saving()}
      onchange={(v) => void preferences.set("ui.window-inset", String(v))}
    /></SettingsRow
  >
  <SettingsRow
    settingId="appearance.inset-margin"
    title={m.look_inset_margin()}
    description={m.look_inset_margin_desc()}
  >
    <div class="slider">
      <Slider
        label={m.look_inset_margin()}
        slim
        min={0}
        max={64}
        step={1}
        value={Number(preferences.value("ui.window-inset-margin")) || 0}
        format={(value) => `${value}px`}
        onchange={() => {}}
        oncommit={(value) =>
          void preferences.set("ui.window-inset-margin", String(Math.round(value)))}
      />
    </div>
  </SettingsRow>
  <SettingsRow
    settingId="appearance.inset-radius"
    title={m.look_inset_radius()}
    description={m.look_inset_radius_desc()}
  >
    <div class="slider">
      <Slider
        label={m.look_inset_radius()}
        slim
        min={0}
        max={40}
        step={1}
        value={Number(preferences.value("ui.window-inset-radius")) || 0}
        format={(value) => `${value}px`}
        onchange={() => {}}
        oncommit={(value) =>
          void preferences.set("ui.window-inset-radius", String(Math.round(value)))}
      />
    </div>
  </SettingsRow>
  <SettingsRow
    settingId="appearance.sidebar-width"
    title={m.sidebar_width()}
    description={m.sidebar_width_desc()}
  >
    <div class="slider">
      <Slider
        label={m.sidebar_width()}
        slim
        min={180}
        max={460}
        step={2}
        value={Number(preferences.value("sidebar.width")) || 260}
        format={(value) => `${value}px`}
        onchange={() => {}}
        oncommit={(value) => void preferences.set("sidebar.width", String(Math.round(value)))}
      />
    </div>
  </SettingsRow>
</SettingsGroup>

<SettingsGroup title={m.look_typography()}>
  <FontPicker />
  <SettingsRow
    settingId="appearance.font-size"
    title={m.look_size()}
    description={m.look_size_desc()}
  >
    <SegmentedControl
      label={m.look_size()}
      size="compact"
      value={preferences.value("ui.font-size")}
      disabled={preferences.saving()}
      options={[
        { value: "13", label: "13" },
        { value: "14", label: "14" },
        { value: "15", label: "15" },
      ]}
      onchange={(v) => void preferences.set("ui.font-size", v)}
    />
  </SettingsRow>
  <SettingsRow
    settingId="appearance.code-font"
    title={m.look_code_font()}
    description={m.look_code_font_desc()}
  >
    <Select
      label={m.look_code_font()}
      labelHidden
      value={preferences.value("ui.code-font")}
      disabled={preferences.saving()}
      options={codeFontOptions}
      onchange={(v) => void preferences.set("ui.code-font", v)}
    />
  </SettingsRow>
</SettingsGroup>

<SettingsGroup title={m.settings_zoom()}>
  <PreferenceSelect id="appearance.zoom" preference="zoom.default" />
  <ZoomLevels />
</SettingsGroup>

<SettingsGroup title={m.look_advanced()}>
  <PreferenceSwitch id="appearance.mode-switch" preference="ui.mode-switch" />
  <PreferenceSwitch id="appearance.pinned-extensions" preference="ui.pinned-extensions" />
  <PreferenceSelect id="appearance.density" preference="ui.density" />
  <SettingsRow
    settingId="appearance.fullscreen-sidebar"
    title={m.settings_fullscreen_sidebar()}
    description={m.settings_fullscreen_sidebar_desc()}
    ><Switch
      label={m.settings_fullscreen_sidebar()}
      labelHidden
      checked={preferences.value("ui.fullscreen-sidebar") !== "keep"}
      disabled={preferences.saving()}
      onchange={(v) => void preferences.set("ui.fullscreen-sidebar", v ? "hide" : "keep")}
    /></SettingsRow
  >
  <SettingsRow
    settingId="appearance.private-disguise"
    title={m.settings_private_disguise()}
    description={m.settings_private_disguise_desc()}
    ><Switch
      label={m.settings_private_disguise()}
      labelHidden
      checked={preferences.value("ui.private-disguise") === "true"}
      disabled={preferences.saving()}
      onchange={(v) => void preferences.set("ui.private-disguise", String(v))}
    /></SettingsRow
  >
  <SettingsRow
    settingId="appearance.translate-offer"
    title={m.settings_translate_offer()}
    description={m.settings_translate_offer_desc()}
    ><Switch
      label={m.settings_translate_offer()}
      labelHidden
      checked={preferences.value("translate.offer") !== "false"}
      disabled={preferences.saving()}
      onchange={(v) => void preferences.set("translate.offer", String(v))}
    /></SettingsRow
  >
  <SettingsRow
    settingId="appearance.motion"
    title={m.settings_reduce_motion()}
    description={m.settings_reduce_motion_desc()}
    ><Switch
      label={m.settings_reduce_motion()}
      labelHidden
      checked={preferences.value("ui.reduce-motion") === "true"}
      disabled={preferences.saving()}
      onchange={(v) => void preferences.set("ui.reduce-motion", String(v))}
    /></SettingsRow
  >
</SettingsGroup>

<style>
  .slider {
    width: 240px;
  }
</style>
