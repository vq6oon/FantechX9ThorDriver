---
name: "Fantech X9 Thor"
description: "Native GTK3 mouse settings at home beside end-4 illogical-impulse."
# Concrete dark FALLBACK values from ui_theme.DEFAULT_PALETTE, not fixed brand colors.
# Hyphens in color names correspond to underscores in the Python palette keys.
colors:
  bg: "#131318"
  bg-alt: "#1c1b20"
  surface: "#201f25"
  surface-high: "#2a292f"
  subtle: "#35343a"
  border: "#47464f"
  border-strong: "#928f99"
  text: "#e5e1e9"
  text-sub: "#c8c5d0"
  hover: "#35343a"
  active: "#47464f"
  sel: "#474459"
  sel-text: "#e4dff9"
  accent: "#c6c0ff"
  accent-hover: "#e4dfff"
  on-accent: "#2e295f"
  secondary: "#c8c3dc"
  tertiary: "#ebb8cf"
  error: "#ffb4ab"
  error-container: "#93000a"
  on-error: "#ffdad6"
typography:
  body:
    fontFamily: "Google Sans Flex"
    fontSize: "14px"
  headline:
    fontFamily: "Google Sans Flex"
    fontSize: "28px"
    fontWeight: 600
  brand-title:
    fontFamily: "Google Sans Flex"
    fontSize: "22px"
    fontWeight: 600
  section-title:
    fontFamily: "Google Sans Flex"
    fontSize: "16px"
    fontWeight: 600
  window-title:
    fontFamily: "Google Sans Flex"
    fontSize: "14px"
    fontWeight: 600
  label:
    fontFamily: "Google Sans Flex"
    fontSize: "14px"
    fontWeight: 500
  primary-label:
    fontFamily: "Google Sans Flex"
    fontSize: "14px"
    fontWeight: 600
  supporting:
    fontFamily: "Google Sans Flex"
    fontSize: "12px"
  detail-value:
    fontFamily: "Google Sans Flex"
    fontSize: "13px"
    fontWeight: 500
    fontFeature: '"tnum"'
  dpi-number:
    fontFamily: "Google Sans Flex"
    fontSize: "12px"
    fontWeight: 600
    fontFeature: '"tnum"'
  caption:
    fontFamily: "Google Sans Flex"
    fontSize: "11px"
rounded:
  panel: "28px"
  group: "20px"
  row: "16px"
  control: "12px"
  badge: "8px"
  check: "4px"
  pill: "999px"
spacing:
  row-list-inset: "4px"
  compact-control-inset: "8px"
  action-gap: "10px"
  workspace-gap: "12px"
  setting-gap: "16px"
  detail-inset: "20px"
  page-inset: "24px"
components:
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    typography: "{typography.primary-label}"
    rounded: "{rounded.pill}"
    padding: "10px 22px"
  button-primary-hover:
    backgroundColor: "{colors.accent-hover}"
  button-secondary:
    backgroundColor: "transparent"
    textColor: "{colors.text}"
    typography: "{typography.label}"
    rounded: "{rounded.pill}"
    padding: "9px 18px"
  button-secondary-hover:
    backgroundColor: "{colors.surface-high}"
  button-icon:
    backgroundColor: "transparent"
    textColor: "{colors.text}"
    rounded: "{rounded.pill}"
    padding: "{spacing.compact-control-inset}"
  navigation-item:
    backgroundColor: "transparent"
    textColor: "{colors.text-sub}"
    typography: "{typography.label}"
    rounded: "{rounded.pill}"
    padding: "10px 18px"
  navigation-item-hover:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
  navigation-item-selected:
    backgroundColor: "{colors.sel}"
    textColor: "{colors.sel-text}"
    typography: "{typography.primary-label}"
  setting-combo:
    backgroundColor: "{colors.surface-high}"
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    padding: "8px 12px"
  switch:
    backgroundColor: "{colors.subtle}"
    rounded: "{rounded.pill}"
    padding: "2px"
  switch-checked:
    backgroundColor: "{colors.secondary}"
  dpi-badge:
    backgroundColor: "{colors.surface-high}"
    textColor: "{colors.text}"
    typography: "{typography.dpi-number}"
    rounded: "{rounded.badge}"
    padding: "5px 10px"
  profile-row:
    textColor: "{colors.text}"
    rounded: "{rounded.row}"
    padding: "9px 14px 5px"
  profile-row-active:
    backgroundColor: "{colors.sel}"
    textColor: "{colors.sel-text}"
  row-list:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.group}"
    padding: "{spacing.row-list-inset}"
  detail-pane:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    rounded: "{rounded.group}"
    padding: "{spacing.detail-inset}"
  compact-detail:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text}"
    rounded: "{rounded.group}"
    padding: "14px 16px"
  content-panel:
    backgroundColor: "{colors.bg-alt}"
    textColor: "{colors.text}"
    rounded: "{rounded.panel}"
  feedback-banner:
    backgroundColor: "{colors.surface-high}"
    textColor: "{colors.text}"
    typography: "{typography.supporting}"
    rounded: "{rounded.control}"
    padding: "10px 12px"
  feedback-banner-error:
    backgroundColor: "{colors.error-container}"
    textColor: "{colors.on-error}"
  action-footer:
    backgroundColor: "transparent"
    textColor: "{colors.text}"
    padding: "18px 24px"
  profile-shortcut:
    backgroundColor: "transparent"
    textColor: "{colors.text}"
    rounded: "{rounded.pill}"
    padding: "6px"
  profile-shortcut-selected:
    backgroundColor: "{colors.sel}"
    textColor: "{colors.sel-text}"
---

# Design System: Fantech X9 Thor

## Overview

**Creative North Star: "At Home Beside end-4"**

An Operate surface: a native GTK3 settings window that feels at home beside end-4 illogical-impulse. Google Sans Flex, full pill navigation and rounded tonal panels keep the mouse controls familiar and task-first. Character comes from the user's desktop palette and disciplined hierarchy, not a fixed gaming-brand color scheme.

Forms remain native; the supporting mouse is a read-only schematic of the local draft, not a hardware readback. Hardware settings remain drafts until explicit USB Apply; local saving and immediate Fire Key changes are kept visibly distinct. This system covers the Linux desktop window only; it does not define a mobile/web application.

**Key Characteristics:**
- Native settings, not an explorer or dashboard.
- Desktop-derived color roles, with honest fallback palettes.
- Tonal panels, pill navigation and restrained primary emphasis.
- Flexible controls with a supporting, read-only mouse schematic.
- Persistent actions with separate local, USB and software-service outcomes.

This is a code-led record of `driver_frontend.py`, `mouse_preview.py`, `ui_theme.py`, `ui_theme/css/controls.css` and `ui_theme/css/layout.css`, following `.impeccable/surfaces/driver-frontend-py.md`. Frontmatter records actual declarations/defaults; it does not replace the runtime theme resolver. The schema-v2 sidecar adds theme resolution, native metrics, focus, motion and standalone documentation previews.

## Colors

Wallpaper-derived Material roles create a quiet tonal environment; the frontmatter's lavender/charcoal values are the **dark fallback palette only**, not permanent end-4 brand colors. Color-token hyphens map directly to underscores in `ui_theme.py` (for example, `surface-high` → `surface_high`).

### Primary

- **Desktop primary** (`accent`, `on-accent`, `accent-hover`): filled Apply action, focused controls, checked radio/check indicators, scale thumbs and the drawer's mouse icon. Light mode deliberately resolves `accent-hover` to `accent`.
- **Desktop selection** (`sel`, `sel-text`): selected navigation, the active DPI row, selected profile shortcut and the schematic's highlighted main buttons. Selection is tonal, not another filled primary action.

### Secondary

- **Desktop secondary** (`secondary`): slider progress, enabled switch tracks, connected-device text and highlighted side buttons on the schematic. It is a semantic supporting role, not a second brand accent.

### Neutral

| Document token | Generated Material role, then alternate | Actual use |
| --- | --- | --- |
| `bg` | `background`, `surface` | Window and headerbar; enabled switch thumb |
| `bg-alt` | `surface_container_low`, `surface` | Main rounded content shell |
| `surface` | `surface_container`, `surface_container_low` | Grouped settings, drawer summary, detail pane, popup background |
| `surface-high` | `surface_container_high`, `surface_container` | Inputs, badges, hovered rows, schematic body, ordinary feedback |
| `subtle` | `surface_container_highest`, `surface_container_high` | Scale troughs, inactive switch tracks, hovered inputs |
| `border` | `outline_variant`, `outline` | Quiet dividers and schematic seams |
| `border-strong` | `outline`, `outline_variant` | Input and outlined-button boundaries, schematic strokes |
| `text` | `on_surface`, `on_background` | Main labels and values |
| `text-sub` | `on_surface_variant`, `on_surface` | Descriptions, captions, keys and offline text |
| `hover` | `surface_container_highest`, `surface_container_high` | Generic button hover |
| `active` | `surface_variant`, `surface_container_highest` | Generic button press |

`border-strong` is blended toward `text` in 5% steps until it reaches at least 3:1 against `surface-high`. This is the resolver's control-boundary safeguard, not a claim that every arbitrary wallpaper color pair has been audited.

### Other resolved roles

`error`, `error-container` and `on-error` map to `error`, `error_container` and `on_error_container`, with primary/container alternatives as defined in `PALETTE_KEYS`. Error banners use the container pair, not `error` as a text-on-red guess. `tertiary` is resolved from the desktop palette but is not a separate action or navigation treatment in the shipped window; neither it nor `error` should acquire invented UI uses just because the palette supplies them.

### Resolution and fallback behavior

1. Read end-4's generated colors from `$XDG_STATE_HOME/quickshell/user/generated/colors.json` (default `~/.local/state/...`). `System` prefers the shell's real flat JSON palette when its variant matches; nested light/dark color records are also supported.
2. Read `background.wallpaperPath` from `$XDG_CONFIG_HOME/illogical-impulse/config.json`; fall back to GNOME's wallpaper settings if necessary. Infer System light/dark from palette mode, `is_dark_mode`, flat-background luminance, then desktop color-scheme preference.
3. For an opposite Light/Dark override, unavailable colors or a newly selected wallpaper whose generated file is stale, try `matugen --mode <variant> --json hex --dry-run --prefer saturation --source-color-index 0 image <wallpaper>`. No desktop wallpaper or shell palette is rewritten.
4. Validate six-digit hex colors role by role, try the alternate Material key, then use `DEFAULT_PALETTE` or `LIGHT_PALETTE`. The sidecar records the exact light fallback values after the intentional light-hover override; the dark values are in frontmatter.
5. Watch config changes with a 300ms debounce and 2000ms signature polling of the config, wallpaper and generated palette. A temporarily unavailable wallpaper is retried after 1000ms. Theme extraction runs off the GTK thread; stale requests cannot replace a newer result.

**The Desktop Owns the Palette Rule.** Resolve semantic roles from the user's generated desktop colors; the documented hex values are fallback values, never permanent end-4 brand colors.

Profile LED colors are separate configuration data. Their vivid color buttons and the schematic's 85%-opacity LED stroke must not recolor app chrome. Lighting previews are stills: Off uses `border`; Fixed/Cyclic uses the first enabled named effect color, or `border` when none are enabled; other pages use the active profile's configured LED color.

## Typography

**Body / Title / Number Fonts:** Google Sans Flex by default, resolved independently from `appearance.fonts.main`, `.title` and `.numbers` in end-4's config (legacy root `fonts` is also accepted). These are installed font-family names, not bundled assets or mandatory web-font downloads; native font fallback belongs to Pango.

### Hierarchy

| Role | Code treatment | Purpose |
| --- | --- | --- |
| Headline | `headline` | One page heading; not a promotional display face |
| Brand title | `brand-title` | X9 Thor drawer identity |
| Section title | `section-title` | Setting groups and detail-pane title |
| Window title | `window-title` | Native headerbar and drawer-summary title; summary uses tabular numbers |
| Label | `label` | Setting labels and ordinary button labels |
| Primary label | `primary-label` | Apply and selected navigation |
| Supporting | `supporting` | Descriptions, section hints, detail keys/captions, feedback and footer status |
| Detail value | `detail-value` | Right-aligned preview facts with tabular numbers |
| DPI number | `dpi-number` | Stable-width DPI badges, with the configured number family |
| Caption | `caption` | Headerbar subtitle and USB identifier |

There is no authored display scale, line-height, tracking or easing-based text animation. Preserve GTK/Pango metrics instead of adding web typography values. Wrapping copy uses `WORD_CHAR`, a flexible width request and a 72-character maximum hint; detail values use a 24-character maximum hint. These hints are not fixed editor-column widths. The Cairo schematic's “X9” mark inherits the main family and draws at 25px, medium weight, in its scaled coordinate system.

## Layout

This is a resizable desktop window, not a responsive website. `Gtk.Window` requests a **1280×820** default and **820×620** minimum. Breakpoints use the allocated workspace width, not screen size, device type or CSS media queries.

| Workspace width | Navigation | Settings and supporting details |
| --- | --- | --- |
| At least 1200px | 248px drawer | Horizontal `Gtk.Paned`; flexible controls left, read-only details right |
| 900–1199px | 248px drawer | Compact detail summary above independently scrolling controls |
| Below 900px | 64px icon rail | Same compact summary and scrolling controls; no hamburger or mobile navigation |

- **Outer structure:** native headerbar, workspace, permanent navigation, flexing content shell. Workspace padding is `4px 12px 12px`; drawer/content gap is 12px. The native headerbar declares `6px 14px` padding and a 40px minimum content height; its final allocation remains GTK-dependent.
- **Drawer:** brand padding `10px 14px 26px`, 14px icon/label navigation gaps, bottom-anchored profile/device summary and a reconnect action. Rail mode hides text/summary but retains accessible names, tooltips, a status icon and reconnect; rail navigation padding is `10px 12px`.
- **Content:** page header padding `24px 24px 18px`; page layout has 24px horizontal margins. The transparent wide pane separator is 16px. Main setting groups are 24px apart (20px on DPI); grouped rows sit 12px below their heading/hint.
- **Wide detail allocation:** target `min(420, max(330, int(available × 0.34)))` pixels, using the available pane width after its margins. It is not a fixed 760px editor column. Both settings and detail panes have automatic vertical scrolling and no horizontal scrollbar.
- **Compact details:** reparent the summary above settings, set the divider to 94px, and hide the large drawing, values, notes and profile shortcuts. The compact panel uses `14px 16px` padding and a 14px bottom margin. This is an information-density change, not a miniature mouse render.
- **Rows:** standard label/control rows have 16px internal spacing, `14px 16px` padding and a 30px minimum content height. Row-based combo/spin controls request at least 160px width. Descriptions wrap; DPI uses full-width horizontal sliders beneath each profile's radio, number badge, color button and cycle switch.
- **Persistent actions:** the footer is outside the page stack's scrolling content. It contains a flexing status, outlined **Save config** and filled **Apply to mouse**, separated by 10px and inset `18px 24px`. It remains available on all four pages, including at the minimum window size.

The recorded GTK geometry in `.impeccable/review/geometry.json` corroborates 248px/64px navigation, a 420px detail pane at 1600×900, a 351px detail pane at 1366×768, and a 94px compact summary at 1100px and 820px widths. At the captured font settings the footer is 80px tall and both action buttons allocate 44px height. Those last measurements are rendered observations, not fixed-height tokens; font and platform metrics may change them. Review PNGs are development evidence, not runtime assets.

## Elevation & Depth

Tonal layering does the structural work: `bg` window → `bg-alt` content shell → `surface` groups/details → `surface-high` controls and hover. These are semantic roles; light mode is not a literal darker-means-higher rule.

### Shadow Vocabulary

- **Flat chrome:** headerbar, buttons, scale thumbs, spin controls and check/radio indicators explicitly use `box-shadow: none`; icon and text shadows are disabled globally. Content panels and rows add no authored drop shadow.
- **Native popup lift:** `0 8px 24px rgba(0, 0, 0, 0.16)` for menus, popup windows and popovers, with a `border-strong` outline. Tooltips invert `text`/`bg` without adding this shadow.

**The Tone Before Shadow Rule.** Separate the window, content shell and setting groups with tonal surfaces; reserve the existing shadow for menus and popovers.

The mouse drawing is a flat schematic, not a photographic render, material mockup, glow effect or product asset. No blur, glass layer or raster backdrop is part of the shipped UI.

## Shapes

Rounded shapes form a consistent hierarchy: `panel` for the content shell, `group` for row lists/details/device summary, `row` for individual settings, `control` for inputs/color buttons/feedback, `badge` for number badges/swatches/menu rows/tooltips, `check` for checkbox marks, and `pill` for buttons/navigation/tracks/thumbs/radios. Exact radii are normative in frontmatter.

Controls have visible functional boundaries rather than decorative card borders: combo/entry/spin/color buttons and secondary/profile-shortcut buttons use a 1px `border-strong` line; check/radio and switch tracks use 2px. A scale thumb uses a 2px `surface` edge. Grouped tonal surfaces themselves do not get outline boxes.

GTK owns clipping and widget rendering. Do not translate the native source into CSS variables or browser sizing assumptions; the sidecar's HTML snippets are isolated explanatory equivalents only.

## Components

### Action buttons and footer

**Restrained and explicit.** Apply uses the primary pill; Save uses an outlined transparent pill. Base buttons have a 22px minimum content height and a transparent 1px border; padding and variants are captured in frontmatter. Primary hover uses `accent-hover`, secondary hover uses `surface-high`, generic press uses `active`. Icon-only appearance/dismiss buttons retain the pill radius, 8px padding and 24px minimum content dimensions; their hover uses `surface-high`.

Save writes the configuration locally (`Ctrl+S`), never USB. Apply explicitly writes the hardware draft (`Ctrl+Enter`), never silently saves it. Footer text distinguishes “Unsaved changes”, “Saved locally · not applied” and “Applied · config not saved”. Disconnection or USB permission denial disables Apply, not editing or Save; tooltips explain recovery. Fire Key settings persist and affect the software service immediately, without waiting for either footer action.

### Navigation

**A native settings drawer with full pills.** Four named category buttons pair 22px symbolic icons with labels. Default text is `text-sub`, hover is `surface`/`text`, selection is `sel`/`sel-text` with semibold text. A category change updates the heading and native stack; it does not trigger Apply. Keyboard category cycling uses Ctrl+Tab / Ctrl+Shift+Tab and Ctrl+Page Down / Ctrl+Page Up. Rail mode preserves names and tooltips when labels disappear.

### Native inputs and grouped rows

**Familiar controls, themed rather than replaced.** Combo buttons and entries use `surface-high`, a 1px strong outline, 12px radius, `8px 12px` padding and 22px minimum content height. Combo hover uses `subtle`; the arrow requests 16px width. Spin buttons share the outline/radius; their entries have tabular numbers and embedded step buttons use 8px corners/padding and an 18px minimum width.

Checkbox/radio hit areas add `6px 0` padding; their indicator content is at least 15×15px inside 2px borders. Checked indicators use `accent`/`on-accent`. Switch tracks request at least 44×24px content, 2px padding and 2px borders; the 20px thumb moves from `border-strong` to `bg` on a `secondary` checked track. Preserve native keyboard and accessible state behavior.

Setting rows are grouped on one `surface` panel, not standalone bordered cards. Hover uses `surface-high`. Inapplicable lighting/Fire Key groups and disabled controls use `text-sub` with 0.45 opacity; nested disabled descendants reset opacity to 1 to avoid compounded fading. The UI uses a feedback banner for errors, not an invented per-field validation style.

### DPI profile rows and number badges

**Six scan-friendly horizontal controls.** A row combines active-profile radio, an eight-character-width DPI badge, a native LED color button, a cycle-inclusion switch and a full-width scale. The active row uses `sel`/`sel-text`; other rows reveal `surface-high` on hover. Profile-row padding is distinct from ordinary setting-row padding, as captured in frontmatter.

Scale troughs are at least 6px high and 48px wide; the fill uses `secondary`, the 14px thumb uses `accent`, and hover uses `accent-hover`. Scale padding is `8px 0` and the thumb has a `-7px 0` margin. Values select the backend's twelve supported steps from 200 to 4800 DPI, not arbitrary interpolated resolutions; drag, scroll and arrow keys all edit the same draft.

Number badges are read-only, not filter chips. LED buttons have a 26px minimum content size, 4px padding, a 1px strong outline and an 8px-rounded native swatch within a 12px control. Native color chooser labels identify the profile.

### Read-only detail pane and mouse schematic

**A supporting explanation of the current draft.** A tonal panel contains a title, scalable Cairo mouse drawing, “Schematic · local settings preview” caption, labeled values, contextual note and (on DPI) six profile shortcuts. The drawing requests 180×250px, scales a 300×290 coordinate space proportionally, and uses 1.5-unit body strokes plus the distinct 3-unit LED stroke. It does not accept mouse-remapping gestures, animate lighting or read back device state.

Button mapping highlights the last edited physical button; Fire Key highlights its trigger only while enabled. Values and compact summaries communicate the same information without depending on the drawing or LED color. Shortcuts use 1px outlined pills, 6px padding, 20×22px minimum content and `sel`/`sel-text` selection. Shortcuts change the active draft, not USB.

No raster assets ship: the mouse is Cairo/Pango rendering and navigation/status icons come from GTK's symbolic icon theme. The sidecar's inline SVG is a documentation representation of the Cairo paths, not a new shipping asset. Files in `.impeccable/review/` are development-only evidence.

### Feedback, status and appearance

**Visible, specific and recoverable.** The dismissible in-content feedback banner uses `surface-high`/`text`, a 12px radius, `10px 12px` padding, 12px copy and an 18px status icon. Errors switch to `error-container`/`on-error` plus the warning icon. The native revealer retains the message until dismissed or replaced; it is not a transient toast.

The drawer summary reports the active draft profile and connection separately. Connected text uses `secondary`; offline/permission messages retain readable supporting text and explicit tooltips. The compact rail keeps a connection-state icon/tooltip rather than claiming connection by color alone.

Appearance lives in a native headerbar popover: System, Light and Dark with “Colors from your wallpaper” guidance. Popovers use a 16px radius, 8px padding and the existing popup shadow. Appearance changes update locally and mark the configuration unsaved; they do not apply mouse hardware settings.

### Focus and motion

**Native keyboard visibility, short native transitions.** Buttons, combos, entries, spin buttons, scales, switches and check/radio controls use a 2px solid `accent` focus outline with 2px offset and GTK outline radius 12px. Preserve accessible names on icon-only/color controls and wrapping labels on rows; do not substitute hover for keyboard focus.

Page changes crossfade for 150ms in `Gtk.Stack`; feedback uses a 150ms `Gtk.Revealer` slide-down. Both remain native GTK transitions under the desktop's `gtk-enable-animations` setting. There is no authored CSS transition, custom easing, animated LED preview or perpetual motion. Wallpaper debounce/poll/retry intervals are data-update timings, not animation durations.

## Do's and Don'ts

### Do:

- **Do** resolve app colors through `ui_theme.py`; treat the frontmatter palette as the dark fallback and the sidecar's light palette as a fallback, not end-4 brand constants.
- **Do** retain the 28px content shell, 20px tonal groups, 16px rows, 12px inputs and 999px navigation/button pills.
- **Do** keep Save config and Apply to mouse in the persistent `18px 24px` footer, with local saving, explicit USB Apply and immediate Fire Key changes clearly separate.
- **Do** preserve the 1200px detail breakpoint, 900px rail breakpoint, 248px/64px navigation and 820×620 minimum.
- **Do** keep the Cairo schematic read-only and label it as a local settings preview; keep configured LED colors independent of app accents.
- **Do** preserve native inputs, accessible icon labels and the 2px focus outline with 2px offset.

### Don't:

- **Don't** freeze the fallback lavender palette into permanent end-4 colors or use the six profile LED colors to theme app chrome.
- **Don't** move Save or Apply into scrolling page content, merge their outcomes or write to USB when opening, navigating or previewing the window.
- **Don't** make Fire Key wait for Apply or imply its independently running software service is a saved hardware setting.
- **Don't** replace the native settings drawer with an explorer tree, a hamburger or mobile/web navigation.
- **Don't** add drop shadows to rows, buttons or headerbar; reserve `0 8px 24px rgba(0, 0, 0, 0.16)` for existing popup surfaces.
- **Don't** ship review PNGs, product-photo assets or a raster replacement for the Cairo schematic.
