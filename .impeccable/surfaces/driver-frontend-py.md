---
version: 1
slug: "driver-frontend-py"
primary_target: "driver_frontend.py"
related_targets: ["ui_theme.py","ui_theme/css"]
---

# Desktop mouse settings redesign

Mode: Operate. Native Linux / GTK3, code-first. User confirmed desktop-only;
the existing device protocol, config format and Fire Key daemon stay intact.

## Direction contract

**THESIS:** Make the mouse controls feel at home beside the user's installed
end-4 illogical-impulse settings, not a VS Code explorer with a new accent.

**OWN-WORLD:** Use the shell's real Material palette and Google Sans Flex;
rounded tonal surfaces, full pill navigation, restrained primary controls and
native GTK inputs. Match system appearance, with explicit light/dark overrides.

**STORY:** Choose a settings category, adjust native controls, see the current
draft on a mouse schematic, then save locally or explicitly apply to hardware.
Disconnected and permission-denied states never prevent local editing.

**FIRST VIEWPORT:** Collapsible left navigation, bottom-anchored device summary,
flexing settings pane and a live detail/preview pane. Under 1200px, details become
a compact summary above controls; under 900px, navigation becomes an icon rail.
One Apply or Save locally button stays at the bottom of every page. No fixed
760px editor column or hamburger. Profile rows use horizontal sliders.

**FORM:** The explicit end-4 brief constrains the visual vocabulary; native
settings organization is preserved. seed:ddfc77758facfd69, assigned position 4;
catalog materials are not substituted for the user's requested end-4 identity.
Signature interaction: the draft profile's real LED color and selected buttons
are reflected immediately in a labeled schematic, without writing to USB.
Reveal new colors from the theme selector over 360ms. Keep the selector responsive
to clicks, drags and arrow keys throughout. Page changes use a short native
crossfade. All motion respects GTK's animation setting.

**FINISH:** "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"

## Verification

Render all four pages in GTK, check light/dark and offline/error states, exercise
keyboard focus and controls, verify USB payloads with a fake device, and prove
live wallpaper recoloring against an isolated config (never change the user's
desktop wallpaper). Capture 1920x1080, 1600x900, 1366x768 and 820x620.
