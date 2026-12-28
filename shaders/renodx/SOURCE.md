# Musa Haji's RenoDX mod for the title

Musa Haji's mod (MIT), from https://github.com/mqhaji/renodx at commit
`04f5a171e48914b48ddf7682fccbcbc7ee46c187` (2026-12-23), its folder for the title, with the files of
RenoDX's shader library (clshortfuse/renodx, MIT, `LICENSE`) that its shaders include. Under `src`, six
files differ from that commit:

- `tonemap/tonemap.hlsli`: the default saturation of PhotopicDRT (0.87, was 0.96 x 0.93) and PsychoV (0.90, was
  1), as the mod has it since its commit `ed3d36f` ("adjust PhotopicDRT and PsychoV default saturation") and
  Musa Haji's LMB build (`larp-more-better-0.8.1-renodx.4`) too. The mod's table keeps no negative or non-finite
  nits (`larp_lut_sanitize` there).
- `composite/composite.hlsli`: LMB's guard of the title's composite against values that are not finite, in the
  bloom and before the grade. These programs take the place of the ones LMB guards, so it was lost.
- `common.hlsli`: `FiniteOrZero`, which both use.
- `shared.h`, `addon.cpp`, `composite/composite.hlsli`: Film Grain, which RenoDX's mods usually have and this one
  does not: `renodx::effects::ApplyFilmGrain` of RenoDX's library (ShortFuse), its strength and seed in the two
  spare words of the constants.

- `README.md` of the mod: the title is not named.

Lines of ours start with `// LMB:`.

- `programs.txt` is ours: which program of the title each shader stands for. The mod itself picks its
  shaders by the hash of a translated program, which differs from build to build.
- `crates/larp-gpu/build.rs` compiles the shaders into the executable.
- `crates/larp-gpu/src/renodx.rs` does what `addon.cpp` does: the settings, the display's peak and
  primaries, and the constants at `b0 space50`.

To take a newer version: replace `src`, put the guard, `FiniteOrZero` and the film grain back in, run the build, and compare
`addon.cpp` and `shared.h` with `renodx.rs` (its tests read both and fail where a setting, a default or a field
moved). From commit `fbd2e8a` on the mod has the footage blends as shaders of its own (`footage/`); with those,
`crates/larp-shader/src/emit/footage.rs` and what belongs to it can go.

`crates/larp-gpu/src/renodx/on_card.rs` runs the mod's programs beside the title's own on the graphics
card: with the tone mapper "Vanilla" their pictures must be the same. It wants the title's programs as
`<hash>.dxbc` (they are not ours to ship) and is therefore left out unless asked for.
