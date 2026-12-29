# Optional Shader Overrides

The `.hlsl`, `.hlsli`, `.views` and `.interface` files here are Fidelity's (GPL-3.0-or-later) for the
ray-traced shadows of lamps (`CS_TraceShadowRays_*`, `CS_DenoiseShadowMaskPoissonDisc*`) and of the sun
(`CS_RTShadowTrace32*`, `CS_RTDistant*`). The build compiles them to `target/shader-replace/`; ship that
folder's contents as `bin/shader-replace/`. Changed from Fidelity's: the number of extra sun rays comes from
`LARP_SUN_RAYS` (`sun_ss_rays` in `sun_supersample.hlsli`, `crates/larp-gpu/src/rr_sun.rs`).
Also Fidelity's: the reflections' trace `6d7fe7745ab9c6d8` with `ray_bin_counts.hlsli`. Ours in it: decals of the ground count by
their painted strength (`decal_strength.hlsli`; `LARP_DECAL_BLEND=0` leaves the program out).
Everything below is LMB's own note on the folder.

In v0.6.0 all title shaders (ray-query sites, non-RT compute/pixel/mesh rules, and HDR/vignette
composites) are translated directly by `larp-shader` with zero shipped `.hlsl` replacements.

This folder is kept as an optional local development hook:

- Drop `<16-hex-hash>.<compute|pixel|vertex|mesh>.hlsl` (plus optional `.views` / `.interface`)
  here, or point `LARP_SHADERS_DIR` at another directory, to have `apps/larp/build.rs` compile
  external DXIL overrides into `target/shader-replace/`.
- When no `.hlsl`, `.views`, or `.interface` files are present, `apps/larp/build.rs` skips `dxc`
  and `DXC_6_10` cleanly with zero warnings.
- At runtime, set `LARP_SHADER_REPLACE=<path>` (or `shader_replace = on` in `options.ini` when
  using a local `bin\shader-replace` folder) to load external overrides; otherwise `larp` runs
  strictly with translated shaders (`crates/larp-gpu/src/shader_replace.rs`).
