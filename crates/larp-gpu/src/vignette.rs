//! The switch of the title's screen vignette (F10 "Vignette", `LARP_VIGNETTE=0`), in SDR and HDR.
//!
//! Off, the dark edges go in two places: the block of the constants the composites and the local
//! exposure's grid take their screen-edge gradients from is made neutral as it is bound
//! ([`vignette_cb_target`]), and the composites' masks are scaled by the layer's constants at
//! `b13 space50` ([`constants`], `larp_shader::emit::composite`). The RenoDX mod's programs have
//! strengths of their own for both (`crate::renodx::constants`).
//!
//! The same constants tell the title's footage blends what picture they blend into
//! (`larp_shader::emit::footage`). They are laid out as in Musa Haji's LMB build, whose shader texts read
//! them (`LarpHdrConfig`).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;

/// The register and space of the layer's constants in a program translated with either.
pub(crate) const REGISTER: u32 = 13;
pub(crate) const SPACE: u32 = 50;
/// Their size, that of the block the shaders declare.
pub(crate) const DWORDS: usize = 32;
/// The dwords read: the tone mapper and the picture's white in nits, for the footage; the strength of the
/// composite's masks; whether the footage is blended for that tone mapper; whether to scale the masks.
const TONE_MAPPER: usize = 0;
const GAME_NITS: usize = 2;
const STRENGTH: usize = 14;
const FOOTAGE: usize = 15;
const SCALE: usize = 25;

fn off() -> &'static AtomicBool {
    static OFF: OnceLock<AtomicBool> = OnceLock::new();
    OFF.get_or_init(|| AtomicBool::new(crate::hdr::vignette_off()))
}

/// Whether the vignette is off now.
#[inline]
pub(crate) fn off_now() -> bool {
    off().load(Relaxed)
}

pub fn switchable_at_runtime() -> bool {
    crate::hdr::vignette_switchable_at_runtime()
}

/// Whether the screen vignette is drawn.
pub fn shown() -> bool {
    !off_now()
}

/// Takes the screen vignette out or puts it back, from the next draw on.
pub fn set_off(value: bool) {
    off().store(value, Relaxed);
}

/// The constants now.
pub(crate) fn constants() -> [u32; DWORDS] {
    fill(off_now(), crate::renodx::for_footage())
}

fn fill(off: bool, footage: Option<(f32, f32)>) -> [u32; DWORDS] {
    let mut data = [0.0f32; DWORDS];
    if let Some((mapper, nits)) = footage {
        data[TONE_MAPPER] = mapper;
        data[GAME_NITS] = nits;
        data[FOOTAGE] = 1.0;
    }
    data[STRENGTH] = if off { 0.0 } else { 1.0 };
    data[SCALE] = f32::from(u8::from(off));
    data.map(f32::to_bits)
}

/// Constant-buffer slot and byte offset of the 212-byte radial-falloff + screen-edge
/// gradient block neutralized at draw/dispatch time when Vignette (Dark Edges) is off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VignetteCbTarget {
    pub(crate) table_slot: u8,
    pub(crate) entry_idx: u32,
    pub(crate) patch_start: usize,
}

/// Returns the constant-buffer override target for every shader that evaluates the
/// PostFX screen-edge gradient & radial falloff block (all 12 `PS_Composite*_97148495`
/// variants, the 4 alternate/late composite variants, and
/// `CS_ComputeLuminanceBilateralGrid_fd055897` which builds the local-exposure grid).
///
/// Neutralizing both the local-exposure bilateral grid and the PostFX composite keeps
/// grid luminance lookups synchronized so disabling Vignette never produces tile-sized
/// sky/cloud/water/silhouette blocks (`#260`–`#280`), with zero shader recompilation.
pub(crate) fn vignette_cb_target(shader_hash: &str) -> Option<VignetteCbTarget> {
    if COMPOSITE_VARIANTS.contains(&shader_hash) {
        Some(VignetteCbTarget {
            table_slot: 1,
            entry_idx: 0x540 / 32,
            patch_start: 592,
        })
    } else if shader_hash == BILATERAL_GRID_SHADER {
        Some(VignetteCbTarget {
            table_slot: 1,
            entry_idx: 0x80 / 32,
            patch_start: 16,
        })
    } else if LATE_COMPOSITE_ENTRY9.contains(&shader_hash) {
        Some(VignetteCbTarget {
            table_slot: 1,
            entry_idx: 0x120 / 32,
            patch_start: 592,
        })
    } else if LATE_COMPOSITE_ENTRY10.contains(&shader_hash) {
        Some(VignetteCbTarget {
            table_slot: 1,
            entry_idx: 0x140 / 32,
            patch_start: 592,
        })
    } else {
        None
    }
}

/// Local-exposure luminance bilateral grid compute shader
/// (`BilateralGrid:CS_ComputeLuminanceBilateralGrid_fd055897`), whose CB at Table 1 + 0x80
/// (entry 4) stores the identical 212-byte radial-falloff + screen-edge gradient block at
/// `[16..228)` (`0x10..0xE4`, offset `-576` from `PS_Composite` CB4 `[592..804)`).
pub(crate) const BILATERAL_GRID_SHADER: &str = "fd46520032208bed";

/// Alternate/late PostFX composite variants sharing the exact `CB4[592..804)` layout at
/// Table 1 + 0x120 (entry 9) and Table 1 + 0x140 (entry 10).
pub(crate) const LATE_COMPOSITE_ENTRY9: &[&str] = &[
    "82d44f765c54eb89",
    "2ec90dde3a54bd61",
];
pub(crate) const LATE_COMPOSITE_ENTRY10: &[&str] = &[
    "1965252b040ab7a1",
    "6866a329e6c04b06",
];

/// Composite variants with both vignette masks. The HDR output helpers are separate.
pub(crate) const COMPOSITE_VARIANTS: &[&str] = &[
    "04162eaed327d750",
    "0d516ef9c316e80e",
    "21da915f3071c7a5",
    "31d25b75128c30a0",
    "5970ee6dbc47ec61",
    "6318f669e4f17d65",
    "7a5b7c591df68abf",
    "7c649c422f6208e4",
    "7e423c68e6346a24",
    "be9c4e3519c1360a",
    "bfd618d6a92d6fbd",
    "edc1d860ca8cdb6f",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_leave_the_masks_alone_until_the_switch_and_follow_it_both_ways() {
        let was = off_now();
        set_off(true);
        assert_eq!([STRENGTH, SCALE].map(|i| f32::from_bits(constants()[i])), [0.0, 1.0]);
        assert!(!shown());
        set_off(false);
        assert_eq!([STRENGTH, SCALE].map(|i| f32::from_bits(constants()[i])), [1.0, 0.0]);
        assert!(shown());
        set_off(was);
    }

    #[test]
    fn footage_is_told_the_tone_mapper_and_the_white_only_while_the_mod_draws() {
        let of = |footage| fill(false, footage).map(f32::from_bits);
        let on = of(Some((2.0, 203.0)));
        assert_eq!((on[TONE_MAPPER], on[GAME_NITS], on[FOOTAGE], on[STRENGTH], on[SCALE]), (2.0, 203.0, 1.0, 1.0, 0.0));
        let title = of(None);
        assert_eq!((title[TONE_MAPPER], title[GAME_NITS], title[FOOTAGE], title[STRENGTH]), (0.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn vignette_cb_target_covers_composite_bilateral_grid_and_late_composites() {
        for &h in COMPOSITE_VARIANTS {
            assert_eq!(
                vignette_cb_target(h),
                Some(VignetteCbTarget { table_slot: 1, entry_idx: 42, patch_start: 592 }),
                "PS_Composite {h}"
            );
        }
        assert_eq!(
            vignette_cb_target(BILATERAL_GRID_SHADER),
            Some(VignetteCbTarget { table_slot: 1, entry_idx: 4, patch_start: 16 }),
        );
        for &h in LATE_COMPOSITE_ENTRY9 {
            assert_eq!(
                vignette_cb_target(h),
                Some(VignetteCbTarget { table_slot: 1, entry_idx: 9, patch_start: 592 }),
                "late composite entry 9 {h}"
            );
        }
        for &h in LATE_COMPOSITE_ENTRY10 {
            assert_eq!(
                vignette_cb_target(h),
                Some(VignetteCbTarget { table_slot: 1, entry_idx: 10, patch_start: 592 }),
                "late composite entry 10 {h}"
            );
        }
        assert_eq!(vignette_cb_target("0000000000000000"), None);
        assert_eq!(vignette_cb_target("088013d3dd53cab2"), None);
    }
}
