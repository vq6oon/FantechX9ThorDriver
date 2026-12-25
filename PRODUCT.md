# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

Native Linux desktop application using Rust and GTK3. There is no web or
mobile surface in this project.

## Users and Purpose

Linux users configuring a Fantech X9 Thor RGB gaming mouse. The desktop window
must remain useful for editing and saving settings even when the mouse is
disconnected; writing to hardware requires a connected device and USB access.

## Capabilities and Constraints

- Six DPI profiles, active-profile selection, profile-cycle switches and LED colors.
- Five remappable mouse buttons and scroll/volume wheel mode.
- Fixed, cyclic, static and off lighting modes, speed and cyclic-color selection.
- Software Fire Key with double-click, hold and toggle modes. The same executable
  runs an evdev/uinput daemon that can stay active after the window closes.
- Apply hardware settings and save locally on success. Keep local saving available
  offline and through Ctrl+S.
- System, light and dark appearance, using the end-4 desktop's generated palette,
  wallpaper and font configuration when available.
- Preserve the USB protocol, settings format, launchers and Fire Key behavior.
  Opening the window and previewing edits must never write to the mouse.
- User-confirmed scope: the desktop GTK3 application only.

## Brand Commitments

Retain the Fantech X9 Thor product name. The user explicitly requested a visual
redesign resembling end-4 dotfiles / illogical-impulse; a full layout replacement
is approved as long as the functions remain usable.

## Evidence on Hand

`src/ui.rs`, `src/ui/`, `src/usb.rs`, `src/theme.rs`, `src/fire.rs`,
`src/fire/engine.rs`, `src/config.rs`, `README.md`, and the locally installed
end-4 shell configuration.

## Product Principles

1. Preserve working device controls before adding visual decoration.
2. Distinguish local saving, applying to hardware and immediate Fire Key changes.
3. Report disconnected devices and errors honestly without blocking editing.
4. Keep native keyboard navigation and readable, resizable desktop layouts.
