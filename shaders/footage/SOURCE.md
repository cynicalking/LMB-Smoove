# Footage blends for the RenoDX mod's tone mappers

Musa Haji's, from their LMB build `larp-more-better-0.8.1-renodx.4` (GPL-3.0-or-later), `shaders/hdr`, unchanged:
the blend of the title's footage programs (`PS_PostFXFootage_*`) in SDR's values.

They are not compiled by our build. `crates/larp-shader/src/emit/join/hdr_footage_join.ll` and
`hdr_footage_ictcp.ll` are what dxc 1.10 made of the two `*_probe.hlsl` there (their first lines name it), and are
unchanged too; the translator puts them into the title's programs (`crates/larp-shader/src/emit/footage.rs`). After
a change here, make them again with that build's `tools/build-hdr-join.ps1`.

`config.hlsli` is that build's whole block of constants. Ours (`crates/larp-gpu/src/vignette.rs`) fills the ones
that are read: the tone mapper, the picture's white, and the two of the vignette's switch.
