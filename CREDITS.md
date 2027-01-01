# Credits and Build Lineage

## Upstream foundation

This project is a branch from [larp-frontier](https://git.gtahub.st/cuddlyblanket/larp-frontier) from CuddlyBlanket on Forgejo (not on github, but it is GPL-3.0-or-later). It is specifically on the 0.6 branch and is trying to be compatible with the 0.6 launcher specifically from larp-frontier (`3355eda`). It includes the Xbox Series GDK loader, some host modules, a d3d12 translation layer and a shader compiler.

## Release chain from `larp-frontier` (`3355eda`) to `v0.6.3`

The larp-more-better repository is a set of larp-frontier changes recorded in a series of commits from the base 3355eda commit.

Every tagged release, the full engine source is committed at the root of the repository and the launcher source is at launcher/

The BUILD.txt file is a text file that is included in Windows archived files that details the engine commit and SHA256SUMS.txt is another text file that has checksums of binaries.

| Release | Engine / tag commit | Crates and paths | Recorded changes on top of `larp-frontier` (`3355eda`) |
|---|---|---|---|
| `v0.6.0` | `fe98c7b` | `crates/larp-gpu/`, `crates/larp-shader/`, `crates/larp-hle/`, `launcher/` | Parallel four-packfile `cache-v06` precompilation, 8 to 10 GB VRAM streaming cap with WDDM spill guard, planar and interior mirror constant-binding recovery (`#22`), free core placement on Intel hybrid CPUs (`f10205c`), DLAA mip-bias cap (`#46`, `ea948d4`), submerged-volume column-partition fix (`#90`, `moistman7`), native `5120x2160` ultrawide (`#124`, `33b5dfc`), and standalone Rust Desktop Launcher (`launcher/`) |
| `v0.6.1` | `5d9aea1` | `crates/larp-gpu/`, `crates/larp-ingame-ui/`, `packaging/frontier-launcher/` | Dedicated present-queue and 10-bit HDR10 Quick Side Panel and HUD rendering, wrapping menu navigation, `tree_tessellation_enabled` defaulting to `off` (`030a9dd`), and live presented FPS with active frame generator in the compact HUD (`04952d1`) |
| `v0.6.2` | `47542cc` (`a712fff`) | `crates/larp-shader/`, `crates/larp-ingame-ui/`, `packaging/frontier-launcher/` | Opt-in controller `Start+Select` chord (`a88b126`), live-lane gating and 32-bit tile-flag reads in the four tiled shadow classifiers (`490c1c5`), single-wave shared-memory merge barriers (`4d2ba45`), `LARP_TILED_SHADOWS=stripped` dispatch order (`cfdb762`), and `shader_replace = auto` (`406c3b8`) |
| `v0.6.3` | `5c6340c` (`e605cbd`) | `crates/larp-shader/src/emit/`, `crates/larp-gpu/src/perf_flags.rs`, `launcher/compat/v0.6/` | Zero bundled replacement shaders (`bin\shader-replace\` removed), native `CS_SortRayTiles` (`a1bf269d5b19f025`) and `b1317a69b11072be` radix-sort translation (`c4b86a9`, `64b80db`, verified with `zecadinha` and `skodar`), and conservative default-off `LARP_HEAP_PASS_CLAIM`, `LARP_DEEP_BARRIERS` and `LARP_COPY_BATCH_BARRIERS` across engine and launchers (`e605cbd`) |
| `v0.8.0` | `4f79012` / launcher `f2d40e6` | `crates/`, `apps/`, `launcher/` | Fat-LTO + PGO portable `x86-64-v3` and Zen 5 builds, 2 MB Large Pages (`MIMALLOC_ALLOW_LARGE_OS_PAGES=1` + Win32 LSA helper + UAC split-token detection), VBS/HVCI & Power Saver preflight warnings, NVIDIA Streamline FG (`skodar`), Beer RR raw reflections & varied weather (`Beer`), Vodka shader optimizations & `#4044`/`#4224`/`#4312` fixes (`Vodka`), DualSense USB/Bluetooth PS5 haptics (`dualsense-ps5-compatibility`, `DualSense PS5 Parity`, `SAxense`), NVIDIA foliage flicker (`alfredhermesthethird`), far-lamp `TextureCubeArray` (`#248`/`#129`), Vignette-OFF bilateral-grid fix, DLSS SR idle-release hitch fix, live DLSS mode switch (`#305`, `EmanuelErnesto`), 5K/ultrawide lighting tiles (`#284`, `plt-ops`), PS5 Pro preset (`Feroz`), water disturber order (`#217`, `@Phantom`), Intel XeSS 3.0.2 bundling, and unified `lmb.toml` settings/presets |
| `v0.8.1` | `ec5b73a` / launcher `dae869d` | `crates/`, `apps/`, `launcher/` | Beer RR ray capture after culling and restored water/glass guide layers (`Beer`), Beer RR on in the PS5 Pro and High End PC presets, `D16_S8` depth-bias scaling for headlight shadow ripples (`Beer`), `#4020` mip-streaming repair and complete-texture guard (`Vodka`), 12 GiB+ mip-pressure recovery, MVFG backend, RTX 40-series `3x`-`6x` MFG and RTX 20/30-series external MFG proxy rule, FG Camera Mode with non-16:9 Synced (GPU) fix, `Streamline (Skodar)` label (`skodar`), Sony-only DualSense haptics with Xbox rumble restored, personal `card_budget`, v0.6.3 frosted-glass HUD and 27 advanced F10 rows (RenoDX HDR sliders), and launcher self-contained Large Pages setup, bounded cache carry, DLC reconciliation, strict NVIDIA profile probe, one-click pagefile fix and PS5 Pro preset parity |

## Merged on top of `v0.8.1`

| Source | Paths | What was taken |
|---|---|---|
| crsN Nightlight Fix (`crsN`, 2026-12-21 for LMB 0.8.1) | `apps/larp/src/globes.rs`, `apps/larp/src/weather.rs`, `crates/larp-gpu/`, `crates/larp-shader/src/emit/window_rooms.rs` | Lamp globes and lit windows at night. The split lighting order it needs (`LARP_LIGHTING_3WAY_SYNC=past46`) is the default |
| Fidelity (`perftest-2`) | `crates/larp-shader/src/emit/by_hash/`, `emit/lower.rs`, `emit/probe_words.rs`, `emit/sites/sun_shadows.rs`, `crates/larp-hle/src/rtultra.rs` | Linear storage and the mean of nine in the local-light shadow atlas, own-tile denoiser reads, full-rate sun shadow tiles, leaf and fence shadows on by default, GI probe words past 65,535 and the probe spacing reset per GI level. Rewritten as translator rules: no replacement shader is bundled |
| Fidelity (GPL-3.0-or-later) | `shaders/replace/`, `crates/larp-gpu/src/rr_sun.rs`, `crates/larp-shader/src/emit/by_hash/whole.rs` | Its rewritten shaders for ray-traced lamp and sun shadows, with four sun rays per pixel at full rate, and its rule for the lamp shadow tile classifier |
| Fidelity (GPL-3.0-or-later) | `shaders/replace/6d7fe7745ab9c6d8.compute.hlsl`, `ray_bin_counts.hlsli` | The trace of the reflections, rewritten. Changed here: how rays treat decals on the ground (`decal_strength.hlsli`) |
| PengVIn (GPL-3.0-or-later), by way of Fidelity | `crates/larp-game/src/cull_area.rs`, `crates/larp-game/src/phone_exposure.rs`, `apps/larp/src/hooks/cull_area.rs`, `apps/larp/src/hooks/phone_exposure.rs` | The far corners of the nearby detail area in double precision, and the phone's exposure reset left out |
| Fidelity (GPL-3.0-or-later) | `crates/larp-gpu/src/dlss.rs` (`ask_frame_reset`), `crates/larp-hle/src/settings/overlay.rs` (`RAW_UNREAD`) | The frame reset asked for after a change in the settings menu, and the trace of the fields the game never reads |
| Fidelity (GPL-3.0-or-later) | `apps/larp/src/hooks/ultra_plus.rs` | Twice the ray-tracing structures, vertices and memory a frame at `bvh_quality` `ultra+` |
| lmb-sun-shadow-fix (`0.8.1-shadowfix-3`, GPL-3.0-or-later) | `apps/larp/src/hooks.rs`, `crates/larp-gpu/src/rrraw/energy.rs`, `crates/larp-hle/src/settings/overlay.rs`, `crates/larp-ingame-ui/` | The sun's cascaded shadow map fixes, the lamps' shadow map tuning and the Beer RR firefly clamp, with their F10 sliders. The sun's and the clamp are on by default here, the lamps' where lamps are not ray traced |
| Musa Haji's RenoDX mod for the title (MIT) | `shaders/renodx/`, `crates/larp-gpu/src/renodx.rs`, `crates/larp-gpu/build.rs` | The whole mod: 37 programs from the grading tables to the HDR10 output, and its settings. It stands in place of LMB's own `hdr_join` tone mappers, which are gone |
| `larp-more-better-0.8.1-renodx.4`, Musa Haji (GPL-3.0-or-later) | `shaders/footage/`, `crates/larp-shader/src/emit/footage.rs`, `emit/join.rs`, `emit/join/`, `emit/lower/footage.rs`; `crates/larp-gpu/src/hdr.rs`, `renodx.rs`, `gbuffer.rs`; `crates/larp-ingame-ui/src/paint.rs` | The 137 footage blends in HDR, the display followed in play and in the HDR10 metadata, the screen gradient apart from the vignette, the mod's newer default saturation, Ray Reconstruction's guides kept when a second view is drawn, the Graphics tab in the title's pause menu |
| Legend (`FiXaFAiL`), by way of Fidelity | `crates/larp-shader/src/emit/by_hash/gi_ultra_probes.rs` | GI Ultra reflection filters with 8-pixel probes |
| VIctory Suspect 2.2.1, DKSus17 (GPL-3.0-or-later), which gathered the rows below from pull requests of larp-more-better (#) and other forks | `docs/environment-variables.md` | The form they have here, their switches and most of their tests |
| VODKA 0.9.2 (issue 4932, PR 1881): sanleesam, pedrovl97-netizen, fromthemoonx, 1tsethan | `crates/larp-gpu/src/hairtables.rs`, `list.rs`, `list/thin.rs`, `host.rs`, `draw.rs` | The hair's colour tables read where the title records their copy |
| Bionov (#554) | `crates/larp-gpu/src/rrraw/energy.rs`, `rrraw/layers.rs` | Very bright samples of raw reflections stay bright |
| Suspect 2.2.1 | `crates/larp-gpu/src/rrraw.rs`, `rrraw/guides/surfaces.rs` | Glass and water captures, and the ray words, taken from the frame just before when the frame number moved on in between |
| ZakME (#459) | `crates/larp-shader/src/emit/sites/table/` (six reflection programs) | Each pixel of a cut-out surface judged by its own opacity |
| Kelvaroq contributors, after larp-frontier (CuddlyBlanket and contributors) | `crates/larp-gpu/src/hudless.rs` | The pair of shaders that lays the interface over an HDR10 picture |
| Amelo32 (#599) | `crates/larp-gpu/src/present_queue.rs`, `host.rs` | Streamline's swap chain on a queue of its own |
| manupa14 (#571, #578) | `crates/larp-shader/src/emit/by_hash/code.rs`, `crates/larp-hle/src/first_speed.rs` | Both halves of a group of the far trees' culling wait for each other; an object with no place the frame before stands still |
| VODKA: sanleesam (PR 3802, 3781), LinkoArts, ka1qux | `apps/larp/src/poolend.rs`, `crates/larp-loader/src/script_guard.rs` | The end of the pool of render records caught; two null reads of the scripts answered |
| Kelvaroq-Resurrectum 0.4.0 | `apps/larp/src/model_check.rs` | The check of a model that an object does not have |
| Suspect 2.2.1 | `apps/larp/src/heap_events.rs`, `crates/larp-shader/src/emit/by_hash/code.rs` (`CS_Visibility`), `crates/larp-hle/src/modules/xgamesave.rs` | Constants of the particle passes sent in time and their loops bounded; a save waits for a program that reads one of its files |
| Beer 0.15.5 (GPL-3.0-or-later) | `crates/larp-gpu/src/rrraw/energy.rs`, `rrraw/distance.rs`, `dlss/mask_combine.rs`, `crates/larp-hle/src/rrtitle.rs` | Rough surfaces keep the title's filtered reflections, stray bright rays on grainy ground brought down, and lone bright pixels left to the denoiser under raw reflections |
| Suspect 2.2.1 (GPL-3.0-or-later), after 808squigg's Fidelity 1.7.2, Kelvaroq and larp-huang | `crates/larp-gpu/src/rrraw/guides/kept_finish.rs`, `rrdecode.rs` | Wet films, clear coats and bumps in Ray Reconstruction's guides |
| Beer 0.15.5 (GPL-3.0-or-later) | `crates/larp-gpu/src/indirect.rs` | 24 more programs run in parts past 65,535 groups |
| Beer 0.15.5 (GPL-3.0-or-later) | `crates/larp-gpu/src/descriptor/stage.rs` | Tables of a single row shown to the card with their end |
| 808squigg's Fidelity on Hustler, build 5 (GPL-3.0-or-later) | `shaders/replace/559d9f0184e15fe3.compute.hlsl` | The filled column of the lamps' checkerboard shadows in its own place |
| 808squigg's Fidelity on Hustler, build 10 (GPL-3.0-or-later) | `crates/larp-game/src/settings.rs`, `crates/larp-hle/src/settings/lmb_config.rs`, `crates/larp-gpu/src/indirect.rs` (`ProbeTrace`) | The two levels of bounced light above High, and which four programs need their dispatches in parts for them. How many parts, and the count on the card, are ours |
| nerofrizzy's Whiskey 0.1.1, by way of Kelvaroq and Fidelity on Hustler (GPL-3.0-or-later) | `crates/larp-shader/src/emit/by_hash/code.rs` (`CS_DepthProcessingHBO`) | The two counts of a sun shadow tile held to four bits each |
| Suspect 2.2.1 (GPL-3.0-or-later), after larp-more-better's pull request 673 | `crates/larp-gpu/src/cardmem/outputdetail.rs` | The giving way of distant textures' detail while memory is short |
| Beer 0.15.5 (GPL-3.0-or-later) | `crates/larp-hle/src/modules/dstorage.rs` | Textures read at the normal disk priority |
| Beer 0.15.5 (GPL-3.0-or-later) | `crates/larp-hle/src/rtultra.rs` | The title's own memory of bounced light under `crisp` |
| Beer 0.15.5 (GPL-3.0-or-later) | `shaders/replace/34fb51b8a0312e82.compute.hlsl` | The steadier resolve of bounced light |
| Beer 0.15.5 (GPL-3.0-or-later) | `crates/larp-gpu/src/gbuffer.rs` | Ray Reconstruction kept through frames whose surfaces are counted early |
| Beer 0.15.5 (GPL-3.0-or-later) | `crates/larp-gpu/src/resource.rs`, `descriptor/stage.rs` | The depth of volume textures from a later level, and views in use not thrown away |
| Coroq, by way of Fidelity on Hustler (GPL-3.0-or-later) | `apps/larp/src/water_glass.rs` | The scene behind glass seen from under water |
| 808squigg's Fidelity on Hustler, build 5, after Kelvaroq-Resurrectum build 21, sov87 and Hyperport (GPL-3.0-or-later) | `shaders/replace/lamp-rays/` | Lamp shadows with every pixel's own rays for Ray Reconstruction |
| 808squigg's Fidelity on Hustler (GPL-3.0-or-later) | `crates/larp-settings-core/src/guide.rs`, `crates/larp-ingame-ui/src/settings.rs` | Which of the title's settings nothing reads and which levels are alike; its launcher as the model for the pages |
| Beer 0.15.5 (GPL-3.0-or-later) | `crates/larp-settings-core/src/guide.rs` | The measured costs of the upscaler's modes and of Ray Reconstruction |
| LarpSandwich Native (GPL-3.0-or-later) | `apps/larp/src/tree_reach.rs`, `real_houses` in `apps/larp/src/hooks.rs` | Trees as models farther out, kept so as the map ties them to their pictures; real buildings farther out |
| Beer 0.15.6 (GPL-3.0-or-later) | `crates/larp-gpu/src/descriptor.rs` (`readable`), `safecopy.rs` (`readable_region`), `draw.rs` (`raw_view`) | Windows asked once for each stretch of a view heap, not before each read |
| Coroq, by way of Suspect 3.2.0 (GPL-3.0-or-later) | `apps/larp/src/script_rate.rs` | The frame rate the game tells its scripts without a limit |
| Tequila 0.8.2-rc3, mayathaim-hue (GPL-3.0-or-later) | `apps/larp/src/steady_areas.rs` | Places that scripts name now and then stay named in between |
| Darner, trustno1-coder, and Tequila 0.8.2-rc3 (GPL-3.0-or-later) | `apps/larp/src/object_room.rs` | More places for the things that are there in full |
| Fidelity on Hustler, 808squigg (GPL-3.0-or-later) | `crates/larp-shader/src/emit/lower.rs` (`fi_quad_branches`) | Swaps between the pixels of a block behind a branch |
| Lilium's RCAS as RenoDX's mods have it (`lilium_rcas.hlsl` in [`clshortfuse/renodx`](https://github.com/clshortfuse/renodx), `MIT`), after AMD's FSR 1 (`MIT`) | `crates/larp-gpu/src/rcas/RCAS_Main.hlsl`, `sharpen.rs` | The sharpening of the upscaled picture, in place of FidelityFX CAS |

## Reproducing a release from source

Building from source is possible but it does require some specific things:
windows 10 or 11 64 bit
Visual studio 2022 build tools with c++ support
The windows sdk
rust 1.98.1. You can pin this version in rust-toolchain.toml file.

It seems that the bin/larp.exe binary is built for x86-64-v3 with the dist Cargo profile and the bin/larp-znver5.exe is built with znver5 and the release-znver5 profile.

This file is used to ensure parity between launcher/compat/v0.6/ and Desktop Launcher settings as well as pinning engine shas.

```powershell
# 1. Verify workspace tests
cargo test --workspace --locked

# 2. Build bin\larp.exe (x86-64-v3 Fat-LTO profile)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --profile dist --locked --target x86_64-pc-windows-msvc -p larp

# 3. Build bin\larp-znver5.exe (AMD Zen 5 Fat-LTO profile)
$env:RUSTFLAGS = "-C target-cpu=znver5"
cargo build --profile release-znver5 --locked --target x86_64-pc-windows-msvc -p larp

# 4. Test and build larp-launcher.exe
Set-Location launcher
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
cargo test --locked --release
cargo build --locked --release --target x86_64-pc-windows-msvc -p larp-launcher
```

## Third-party notices

See [`LICENSE`](LICENSE) for the `GPL-3.0-or-later` license text and [`packaging/frontier-launcher/THIRD-PARTY.txt`](packaging/frontier-launcher/THIRD-PARTY.txt) for unmodified redistributable runtime libraries, statically linked open-source libraries (`libdeflate` 1.27 under `MIT`, `libopus` 1.5.2 under `BSD-3-Clause`) and `RenoDX` (`MIT`, Carlos Lopez / `clshortfuse` and contributors).

The HDR tone mapping is Musa Haji's RenoDX mod for the title ([`mqhaji/renodx`](https://github.com/mqhaji/renodx/tree/04f5a171e48914b48ddf7682fccbcbc7ee46c187), `MIT`), in [`shaders/renodx`](shaders/renodx) with its [license](shaders/renodx/LICENSE); [`SOURCE.md`](shaders/renodx/SOURCE.md) says how it is built in and the few lines that differ.

The ReShade add-on in [`addon`](addon) is built with the headers of [ReShade](https://github.com/crosire/reshade) 6.7.3 by Patrick Mours (`BSD-3-Clause OR MIT`) and of [Dear ImGui](https://github.com/ocornut/imgui) 1.92.5 by Omar Cornut (`MIT`), unmodified in `addon/include` with their licenses.
