# The settings in ReShade

`larp-settings.addon64` puts two tabs into ReShade's window:

- **Game Settings**: every setting of the F10 menu, with a search, the advanced ones and the raw engine fields.
- **RenoDX**: the settings of Musa Haji's RenoDX mod for the game, ordered as in the mod's own panel.

It shows and changes the same settings as the F10 menu and saves them to the same `lmb.toml`. While ReShade's
window is open the game lets the mouse go and gets no input.

## Install

ReShade must be the build **with full add-on support**, version **6.7.3 or 6.8.0**. Versions 6.9.0 and 6.9.1 get no
keys and no mouse this way; that is mended in ReShade's source since 2026-12-20, so any later version should do.

1. Copy ReShade's `ReShade64.dll` to `bin`, **under that name**.
2. Copy `larp-settings.addon64` to `bin`.
3. Press Home in the game.

Do not use ReShade's installer for this: it puts ReShade in as `dxgi.dll`, between the game and the graphics card, and
that costs frames. The engine loads `ReShade64.dll` itself (`crates/larp-gpu/src/reshade.rs`), with ReShade's graphics
hooks off, and hands it only the finished picture. ReShade's effects work, except those that need the depth; other
add-ons are not loaded.

To take it out, delete both files, or set `LARP_RESHADE=0`.

## Build

`powershell -ExecutionPolicy Bypass -File build.ps1` needs the Visual C++ build tools and writes
`build\larp-settings.addon64`.

## How it works

`larp.exe` exports `larp_panel` (`apps/larp/src/panel.rs`). `crates/larp-hle/src/settings/panel.rs` describes the
rows and does the changes at the frame hook; `src/larp_panel.h` is its other side, and a test there compares the two.
A new setting of the F10 menu shows up here by itself. Without the add-on none of this runs.
