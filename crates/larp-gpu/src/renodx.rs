//! RenoDX for Grand Theft Auto VI, Musa Haji's mod (MIT; `shaders/renodx`, `SOURCE.md` there): its
//! programs in place of the title's whole chain from the grading tables to the HDR10 output, chosen by
//! the title's own program instead of by a translated one's hash.
//!
//! This is what the mod's `addon.cpp` does with ReShade: the settings, the display's peak and
//! primaries, and the constants the programs read at `b0 space50` ([`constants`]), given to every draw
//! and dispatch of theirs. The title bakes its tone mapping table every frame, so a setting changed in
//! play shows with the next one.
//!
//! The title's blends of footage over the picture (screens, filters, recordings) stay its own programs; what
//! Musa Haji's LMB build changes in them for the mod's tone mappers is `larp_shader::emit::footage`, and its
//! settings are in the layer's constants (`crate::vignette`).
//!
//! The programs are used in runs that start with HDR on (`LARP_HDR=1`) and the mod not off
//! (`LARP_HDR_TONEMAP=off`). Where the title then outputs SDR after all (Windows' HDR is off), they are
//! given the mod's own neutral settings, with which they draw as the title's.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;

use larp_shader::emit::{HostShader, USER_ZERO, UserData};
use larp_shader::{HwStage, RootType};

/// The register and space of the constants (`shader_injection` in the mod's `shared.h`).
pub(crate) const REGISTER: u32 = 0;
pub(crate) const SPACE: u32 = 50;
pub(crate) const DWORDS: usize = 32;

/// One of the mod's programs, compiled by the build.
pub(crate) struct Program {
    /// The title's program it stands for.
    pub(crate) hash: &'static str,
    pub(crate) stage: &'static str,
    /// The title's name of it.
    pub(crate) name: &'static str,
    pub(crate) code: &'static [u8],
    /// For the view heap of 2M descriptors.
    pub(crate) wide: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/renodx.rs"));

/// The mod's settings, numbered by the dword of `ShaderInjectData` each fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Field {
    PeakNits = 0,
    GameNits = 1,
    UiNits = 2,
    ToneMapper = 3,
    GamutTarget = 4,
    Exposure = 5,
    Highlights = 6,
    Shadows = 7,
    Contrast = 8,
    Saturation = 9,
    Blowout = 10,
    Flare = 11,
    SceneGrading = 12,
    ScotopicShift = 13,
    Bloom = 14,
    LensFlares = 15,
    DynamicGradient = 16,
    Vignette = 17,
    ShadowContrast = 18,
    HighlightContrast = 19,
    DetailContrast = 20,
    /// RenoDX's own, which the mod does not have.
    FilmGrain = 30,
}

/// The first of the nine dwords of the target gamut's matrix.
const GAMUT_TO_XYZ: usize = 21;
/// Where in its noise the film grain begins, 0 to 1.
const FILM_GRAIN_SEED: usize = 31;

/// A setting as the mod's `addon.cpp` has it.
pub struct Setting {
    pub field: Field,
    /// The mod's name of it.
    pub key: &'static str,
    /// The variable it starts with.
    pub env: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
    /// From the setting's value to the shaders'.
    scale: f32,
}

const fn s(
    field: Field, key: &'static str, env: &'static str, default: f32, min: f32, max: f32, scale: f32,
) -> Setting {
    Setting { field, key, env, default, min, max, scale }
}

/// The tone mapper's value for the mod left out. In a run that has its programs they then draw the
/// title's picture.
pub const OFF: f32 = -1.0;
pub const VANILLA: f32 = 0.0;
pub const PHOTOPIC_DRT: f32 = 2.0;
pub const PSYCHOV: f32 = 3.0;
/// The peak's value for "the display's".
const DISPLAY: f32 = 0.0;

pub static SETTINGS: [Setting; 22] = [
    s(Field::PeakNits, "ToneMapPeakNits", "LARP_HDR_PEAK_NITS", DISPLAY, 48.0, 10_000.0, 1.0),
    s(Field::GameNits, "ToneMapGameNits", "LARP_HDR_GAME_NITS", 203.0, 48.0, 500.0, 1.0),
    s(Field::UiNits, "ToneMapUINits", "LARP_RENODX_UI_NITS", 203.0, 48.0, 500.0, 1.0),
    s(Field::ToneMapper, "ToneMapType", "LARP_HDR_TONEMAP", PHOTOPIC_DRT, 0.0, 4.0, 1.0),
    s(Field::GamutTarget, "ToneMapGamutTarget", "LARP_RENODX_GAMUT", 0.0, 0.0, 2.0, 1.0),
    s(Field::Exposure, "ColorGradeExposure", "LARP_RENODX_EXPOSURE", 1.0, 0.0, 2.0, 1.0),
    s(Field::Highlights, "ColorGradeHighlights", "LARP_RENODX_HIGHLIGHTS", 50.0, 0.0, 100.0, 0.02),
    s(Field::Shadows, "ColorGradeShadows", "LARP_RENODX_SHADOWS", 50.0, 0.0, 100.0, 0.02),
    s(Field::Contrast, "ColorGradeContrast", "LARP_RENODX_CONTRAST", 50.0, 0.0, 100.0, 0.02),
    s(Field::Saturation, "ColorGradeSaturation", "LARP_RENODX_SATURATION", 50.0, 0.0, 100.0, 0.02),
    s(Field::Blowout, "ColorGradeBlowout", "LARP_RENODX_BLOWOUT", 0.0, 0.0, 100.0, 0.01),
    s(Field::Flare, "ColorGradeFlare", "LARP_RENODX_FLARE", 0.0, 0.0, 100.0, 0.01),
    s(Field::SceneGrading, "ColorGradeStrength", "LARP_RENODX_SCENE_GRADING", 100.0, 0.0, 100.0, 0.01),
    s(Field::ScotopicShift, "ColorGradeScotopicShiftStrength", "LARP_RENODX_SCOTOPIC_SHIFT", 100.0, 0.0, 100.0, 0.01),
    s(Field::ShadowContrast, "LocalExposureShadowContrast", "LARP_RENODX_SHADOW_CONTRAST", 100.0, 0.0, 100.0, 0.01),
    s(
        Field::HighlightContrast, "LocalExposureHighlightContrast", "LARP_RENODX_HIGHLIGHT_CONTRAST",
        100.0, 0.0, 100.0, 0.01,
    ),
    s(Field::DetailContrast, "LocalExposureDetailContrast", "LARP_RENODX_DETAIL_CONTRAST", 100.0, 0.0, 100.0, 0.01),
    s(Field::Bloom, "FxBloomStrength", "LARP_RENODX_BLOOM", 100.0, 0.0, 100.0, 0.01),
    s(Field::LensFlares, "FxLensFlareStrength", "LARP_RENODX_LENS_FLARES", 100.0, 0.0, 100.0, 0.01),
    s(Field::DynamicGradient, "FxDynamicGradientStrength", "LARP_RENODX_DYNAMIC_GRADIENT", 100.0, 0.0, 100.0, 0.01),
    s(Field::Vignette, "FxVignetteStrength", "LARP_RENODX_VIGNETTE", 100.0, 0.0, 100.0, 0.01),
    s(Field::FilmGrain, "FxFilmGrain", "LARP_RENODX_FILM_GRAIN", 0.0, 0.0, 100.0, 0.02),
];


/// The field numbered `n`.
pub fn field(n: u8) -> Option<Field> {
    SETTINGS.iter().map(|s| s.field).find(|&f| f as u8 == n)
}

/// What a `LARP_HDR_TONEMAP` value names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Named {
    /// The mod's tone mapper of that number.
    Mapper(f32),
    /// The mod is left out and the title's own programs draw.
    Off,
    /// A tone mapper LMB had before the mod, under RenoDX's name or not; there is none like it.
    Former,
}

/// The tone mapper `name` names; the names LMB used stand for the mod's where it has the same.
pub fn tone_mapper(name: &str) -> Option<Named> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "vanilla" | "native" | "game" => Named::Mapper(VANILLA),
        "vanilla_plus" | "vanilla+" => Named::Mapper(1.0),
        "photopic_drt" | "photopicdrt" | "renodx" => Named::Mapper(PHOTOPIC_DRT),
        "psychov" | "psychov-37" => Named::Mapper(PSYCHOV),
        "sdr" => Named::Mapper(4.0),
        "off" => Named::Off,
        "renodrt" | "reference" | "aces" | "dice" | "neutral" | "reinhard" => Named::Former,
        _ => return None,
    })
}

/// The name `lmb.toml` keeps for the tone mapper `name` names.
pub fn token(name: &str) -> Option<&'static str> {
    Some(match tone_mapper(name)? {
        Named::Off => "off",
        Named::Former => "photopic_drt",
        Named::Mapper(v) => ["vanilla", "vanilla_plus", "photopic_drt", "psychov", "sdr"][v as usize],
    })
}

fn gamut_target(name: &str) -> Option<f32> {
    match name.trim().to_ascii_lowercase().as_str() {
        "auto" => Some(0.0),
        "dci_p3" | "dci-p3" | "p3" => Some(1.0),
        "bt2020" | "bt.2020" => Some(2.0),
        _ => None,
    }
}

/// The values set, as `f32` bits, and those the start gave.
struct Values {
    now: [AtomicU32; SETTINGS.len()],
    start: [f32; SETTINGS.len()],
}

/// `text` as a value of the setting numbered `field`, for the settings' files and the menu.
pub fn parse(field: u8, text: &str) -> Option<f32> {
    let s = SETTINGS.iter().find(|s| s.field as u8 == field)?;
    match text.trim() {
        t if s.field == Field::PeakNits && t.eq_ignore_ascii_case("display") => Some(DISPLAY),
        t => value_of(s, t),
    }
}

/// `text` as the setting's value within its range; the peak also takes 0, the display's.
fn value_of(s: &Setting, text: &str) -> Option<f32> {
    let named = match s.field {
        Field::ToneMapper => match tone_mapper(text)? {
            Named::Mapper(v) => return Some(v),
            Named::Off => return Some(OFF),
            Named::Former => return Some(s.default),
        },
        Field::GamutTarget => gamut_target(text),
        _ => None,
    };
    named.or_else(|| text.trim().parse().ok()).and_then(|v| within(s, v))
}

fn within(s: &Setting, v: f32) -> Option<f32> {
    if !v.is_finite() {
        return None;
    }
    if s.field == Field::PeakNits && v <= 0.0 {
        return Some(DISPLAY);
    }
    if s.field == Field::ToneMapper && v < 0.0 {
        return Some(OFF);
    }
    Some(v.clamp(s.min, s.max))
}

fn values() -> &'static Values {
    static VALUES: OnceLock<Values> = OnceLock::new();
    VALUES.get_or_init(|| {
        let start = SETTINGS.each_ref().map(|s| {
            let Some(text) = std::env::var(s.env).ok().filter(|t| !t.trim().is_empty()) else { return s.default };
            value_of(s, &text).unwrap_or_else(|| {
                tracing::warn!("RenoDX: {}={text}: not a value of {}; its default {} is used", s.env, s.key, s.default);
                s.default
            })
        });
        Values { now: start.map(|v| AtomicU32::new(v.to_bits())), start }
    })
}

fn index(field: Field) -> usize {
    SETTINGS.iter().position(|s| s.field as u8 == field as u8).expect("every field has its setting")
}

/// Whether the start leaves the mod out (`LARP_HDR_TONEMAP=off`).
pub(crate) fn left_out() -> bool {
    std::env::var("LARP_HDR_TONEMAP").ok().as_deref().and_then(tone_mapper) == Some(Named::Off)
}

/// Whether this run uses the mod's programs.
pub fn wanted() -> bool {
    static WANTED: OnceLock<bool> = OnceLock::new();
    *WANTED.get_or_init(|| {
        let named = std::env::var("LARP_HDR_TONEMAP").ok();
        let mapper = named.as_deref().and_then(tone_mapper);
        let on = crate::hdr::hdr_enabled() && !left_out();
        if on {
            if mapper == Some(Named::Former) {
                tracing::info!(
                    named = named.as_deref(),
                    "RenoDX: this tone mapper of LMB's is gone; the mod's own default, PhotopicDRT, is used"
                );
            }
            tracing::info!(programs = PROGRAMS.len(), tone_mapper = mapper_name(), "RenoDX for GTA VI (Musa Haji): in use");
        }
        on
    })
}

/// The programs to use in place of the title's.
pub(crate) fn programs() -> &'static [Program] {
    if wanted() { PROGRAMS } else { &[] }
}

#[cfg(test)]
pub(crate) fn all() -> &'static [Program] {
    PROGRAMS
}

/// Gives the interface of the title's program `hash`, translated as `host`, the root constants the mod's
/// program for it reads: the title's own words, where a table's is that of its root parameter past the
/// stage's first (4 in a compute shader, 8 in a pixel shader), and 0 in the words after them, one of
/// which the mod adds to the row it reads. The translation leaves out the word of a table it reads as a
/// constant buffer (`flat_tables`) and has words of its own behind them.
pub(crate) fn declare(hash: &str, host: &mut HostShader) {
    if !PROGRAMS.iter().any(|p| p.hash == hash) {
        return;
    }
    let first: u32 = if host.stage == HwStage::Cs { 4 } else { 8 };
    let mut tables: Vec<u8> = host.user_data.iter().filter(|u| u.root == RootType::Table).map(|u| u.slot).collect();
    tables.extend(host.flat_tables.iter().map(|t| t.0));
    host.user_data = (0..4)
        .map(|n| {
            let index = first + n;
            let table = tables.iter().find(|&&slot| u32::from(slot) == n);
            let (slot, root) = table.map_or((0, RootType::Other(USER_ZERO)), |&slot| (slot, RootType::Table));
            UserData { index, slot, root, dword: 0, sparse: index }
        })
        .collect();
}

/// A setting's value, in the setting's own units; the peak 0 while it is the display's.
pub fn value(field: Field) -> f32 {
    f32::from_bits(values().now[index(field)].load(Relaxed))
}

/// Sets `field` ([`Field`]'s number) to `value`, or back to what the start gave; taken by the next draw.
pub fn ask(n: u8, value: Option<f64>) {
    let Some(field) = field(n) else { return };
    let i = index(field);
    let v = value.map_or(Some(values().start[i]), |v| within(&SETTINGS[i], v as f32));
    let Some(v) = v else { return };
    values().now[i].store(v.to_bits(), Relaxed);
    if field == Field::PeakNits {
        crate::hdr::set_peak_nits(if value.is_none() && v == DISPLAY { None } else { Some(v) });
    }
    if field == Field::GamutTarget {
        crate::hdr::metadata_changed();
    }
}

/// The peak set by the user, in nits; `None` while it is the display's.
pub fn explicit_peak_nits() -> Option<f32> {
    Some(value(Field::PeakNits)).filter(|&v| v > 0.0)
}

/// The peak highlights are taken to, in nits. 1000 where the display does not say, as the mod does.
pub fn peak_in_use() -> f32 {
    explicit_peak_nits()
        .or_else(|| crate::hdr::display_info().map(|[_, max, _]| max))
        .unwrap_or(1000.0)
        .clamp(48.0, 10_000.0)
}

fn mapper_name() -> &'static str {
    if value(Field::ToneMapper) < 0.0 {
        return "Off";
    }
    ["Vanilla", "Vanilla+", "PhotopicDRT", "PsychoV-37", "SDR"][value(Field::ToneMapper).clamp(0.0, 4.0) as usize]
}

type Matrix = [f32; 9];
/// CIE xy of a display's red, green and blue.
type Primaries = [[f64; 2]; 3];

const DCI_P3_XY: Primaries = [[0.680, 0.320], [0.265, 0.690], [0.150, 0.060]];
const BT2020_XY: Primaries = [[0.708, 0.292], [0.170, 0.797], [0.131, 0.046]];

/// The mod's `gamut.hpp`: linear RGB to XYZ with D65 white.
const DCI_P3: Matrix = [
    0.486_570_95, 0.265_667_7, 0.198_217_29, 0.228_974_56, 0.691_738_5, 0.079_286_91, 0.0, 0.045_113_38, 1.043_944_4,
];
const BT2020: Matrix = [
    0.636_958_05, 0.144_616_9, 0.168_880_98, 0.262_700_2, 0.677_998_07, 0.059_301_717, 0.0, 0.028_072_693, 1.060_985,
];

/// A display's primaries `r`, `g` and `b`, brought into BT.2020; `None` where they are not a display's
/// (`DetectFromOutputDesc`). A red of exactly 0.68, 0.32 is one, as in Musa Haji's LMB build: the two add up
/// to 1, which the mod itself does not take.
fn brought_in([r, g, b]: [[f32; 2]; 3]) -> Option<Primaries> {
    let a_point = |p: [f32; 2]| p.iter().all(|v| v.is_finite() && *v > 0.0 && *v < 1.0) && p[0] + p[1] <= 1.0;
    if ![r, g, b].into_iter().all(a_point)
        || r[0] <= 0.5 || r[1] <= 0.2 || g[1] <= 0.5 || b[0] >= 0.25 || b[1] <= 0.01 || b[1] >= 0.2
    {
        return None;
    }
    if 0.5 * ((g[0] - r[0]) * (b[1] - r[1]) - (b[0] - r[0]) * (g[1] - r[1])).abs() <= 0.05 {
        return None;
    }
    let inside = |[px, py]: [f32; 2]| {
        let (x, y, z) = (px / py, 1.0, (1.0 - px - py) / py);
        let r = (1.716_651_2 * x - 0.355_670_78 * y - 0.253_366_3 * z).max(0.0);
        let g = (-0.666_684_35 * x + 1.616_481_2 * y + 0.015_768_546 * z).max(0.0);
        let b = (0.017_639_857 * x - 0.042_770_613 * y + 0.942_103_1 * z).max(0.0);
        let row = |i: usize| BT2020[i] * r + BT2020[i + 1] * g + BT2020[i + 2] * b;
        let sum = row(0) + row(3) + row(6);
        [f64::from(row(0) / sum), f64::from(row(3) / sum)]
    };
    Some([r, g, b].map(inside))
}

/// The matrix of a display with these primaries: linear RGB to XYZ with D65 white.
fn gamut_to_xyz(p: Primaries) -> Matrix {
    let [xr, xg, xb] = p.map(|[x, y]| x / y);
    let [zr, zg, zb] = p.map(|[x, y]| (1.0 - x - y) / y);
    let c = [
        [zb - zg, xb * zg - xg * zb, xg - xb],
        [zr - zb, xr * zb - xb * zr, xb - xr],
        [zg - zr, xg * zr - xr * zg, xr - xg],
    ];
    let det = xr * c[0][0] + xg * c[1][0] + xb * c[2][0];
    let inverse = if det == 0.0 { 0.0 } else { 1.0 / det };
    let white = [0.950_455_927_1, 1.000_000_000_1, 1.089_057_750_7];
    let scale = c.map(|c| (c[0] * white[0] + c[1] * white[1] + c[2] * white[2]) * inverse);
    let rows = [[xr, xg, xb], [1.0; 3], [zr, zg, zb]];
    std::array::from_fn(|i| (rows[i / 3][i % 3] * scale[i % 3]) as f32)
}

/// The primaries of the display the window is on; `None` where Windows gives none of a display.
fn display_primaries() -> Option<Primaries> {
    crate::hdr::display_primaries().and_then(brought_in)
}

fn target_gamut() -> Matrix {
    match value(Field::GamutTarget) as u32 {
        1 => DCI_P3,
        2 => BT2020,
        _ => {
            let primaries = display_primaries();
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                tracing::info!(?primaries, "RenoDX: the display's primaries (else BT.2020)");
            }
            primaries.map_or(BT2020, gamut_to_xyz)
        }
    }
}

/// The primaries the picture is made for, for the HDR10 metadata: the mod's target gamut, else BT.2020.
pub(crate) fn mastering_primaries() -> Primaries {
    if !wanted() {
        return BT2020_XY;
    }
    match value(Field::GamutTarget) as u32 {
        1 => DCI_P3_XY,
        2 => BT2020_XY,
        _ => display_primaries().unwrap_or(BT2020_XY),
    }
}

/// The constants of the mod's programs for `value` of each setting.
fn fill(value: impl Fn(&Setting) -> f32, peak: f32, gamut: Matrix) -> [u32; DWORDS] {
    let mut data = [0.0f32; DWORDS];
    for s in &SETTINGS {
        data[s.field as usize] = value(s) * s.scale;
    }
    data[Field::PeakNits as usize] = peak;
    data[GAMUT_TO_XYZ..][..9].copy_from_slice(&gamut);
    data.map(f32::to_bits)
}

/// The mod's "preset off": the title's picture.
fn neutral() -> [u32; DWORDS] {
    fill(|s| if s.field == Field::ToneMapper { VANILLA } else { s.default }, 1000.0, BT2020)
}

/// The constants for a draw or dispatch of one of the mod's programs.
pub(crate) fn constants() -> [u32; DWORDS] {
    static SAID: AtomicBool = AtomicBool::new(false);
    let drawing = drawing();
    let mut data = if drawing {
        if !SAID.swap(true, Relaxed) {
            tracing::info!(
                tone_mapper = mapper_name(),
                peak_nits = peak_in_use(),
                game_nits = value(Field::GameNits),
                ui_nits = value(Field::UiNits),
                "RenoDX: draws the HDR picture"
            );
        }
        let mut data = fill(|s| value(s.field), peak_in_use(), target_gamut());
        if value(Field::FilmGrain) > 0.0 {
            static DRAWS: AtomicU32 = AtomicU32::new(0);
            data[FILM_GRAIN_SEED] = film_grain_seed(DRAWS.fetch_add(1, Relaxed)).to_bits();
        }
        data
    } else {
        neutral()
    };
    if crate::vignette::off_now() {
        without_vignette(&mut data);
    }
    data
}

/// The seed of the `n`th draw, from 0 up to 1 (SplitMix64); the grain moves, for each frame's picture is a new draw.
/// RenoDX's mods take a random number at each present.
fn film_grain_seed(n: u32) -> f32 {
    let mut z = u64::from(n).wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u32 << 24) as f32
}

/// The menu's switch, Vignette (Dark Edges), takes both out that the mod has apart: the round vignette and the
/// screen gradients, which are the dark edges of ordinary play. (Musa Haji's LMB build leaves the gradients to
/// their own setting. The switch then does nothing one can see.)
fn without_vignette(data: &mut [u32; DWORDS]) {
    for field in [Field::Vignette, Field::DynamicGradient] {
        data[field as usize] = 0.0f32.to_bits();
    }
}

/// Whether the mod draws the picture now: its programs are in the run, HDR shows and it is not off.
fn drawing() -> bool {
    crate::hdr::hdr_active() && value(Field::ToneMapper) >= 0.0
}

/// The tone mapper the title's footage is to be blended for, and the picture's white in nits; `None` for
/// the title's own blend.
pub(crate) fn for_footage() -> Option<(f32, f32)> {
    let mapper = value(Field::ToneMapper);
    (wanted() && drawing() && mapper > VANILLA).then(|| (mapper, value(Field::GameNits)))
}

/// The mod's UI Brightness while it goes by it: it draws, and not as the title's Vanilla, whose interface is as bright
/// as the title has it.
pub(crate) fn interface_nits() -> Option<f32> {
    (wanted() && drawing()).then(|| interface_for(value(Field::ToneMapper), value(Field::UiNits))).flatten()
}

fn interface_for(mapper: f32, nits: f32) -> Option<f32> {
    (mapper > VANILLA).then_some(nits)
}

/// For the F10 menu: whether the mod runs, and with what.
pub fn status() -> String {
    if !wanted() {
        return "Not in this run: it needs HDR on (and the tone mapper not off) at the start.".to_owned();
    }
    if !crate::hdr::hdr_active() {
        return "Waiting for the game's HDR picture.".to_owned();
    }
    format!(
        "{} to {:.0} nits, game {:.0}, UI {:.0}.",
        mapper_name(), peak_in_use(), value(Field::GameNits), value(Field::UiNits)
    )
}

#[cfg(test)]
mod on_card;

#[cfg(test)]
mod tests {
    use super::*;

    fn source(name: &str) -> String {
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/renodx/src/games/gta6").join(name);
        std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display())).replace("\r\n", "\n")
    }

    /// The fields' numbers are the dwords of the mod's `ShaderInjectData`.
    #[test]
    fn the_fields_are_where_the_mods_shaders_read_them() {
        let text = source("shared.h");
        let body = text.split("struct ShaderInjectData {").nth(1).unwrap().split("};").next().unwrap();
        let names: Vec<&str> =
            body.lines().filter_map(|l| l.trim().strip_prefix("float ")).map(|l| l.trim_end_matches(';')).collect();
        assert_eq!(names.len(), DWORDS);
        assert_eq!(names[GAMUT_TO_XYZ], "gamut_to_xyz_00");
        assert_eq!(names[GAMUT_TO_XYZ + 8], "gamut_to_xyz_22");
        assert_eq!(names[FILM_GRAIN_SEED], "film_grain_seed");
        let addon = source("addon.cpp");
        for s in &SETTINGS {
            let at = addon.find(&format!(".key = \"{}\"", s.key)).unwrap_or_else(|| panic!("no setting {}", s.key));
            let binding = addon[at..].split("shader_injection.").nth(1).unwrap().split(',').next().unwrap();
            assert_eq!(names[s.field as usize], binding, "{}", s.key);
        }
        assert!(text.contains("register(b0, space50)"));
    }

    /// Defaults, ranges and scales are the mod's.
    #[test]
    fn the_settings_are_the_mods() {
        let addon = source("addon.cpp");
        assert_eq!(addon.matches(".key = \"").count(), SETTINGS.len());
        for s in &SETTINGS {
            let at = addon.find(&format!(".key = \"{}\"", s.key)).unwrap();
            let block = addon[at..].split("new renodx::utils::settings::Setting{").next().unwrap();
            let number = |name: &str| {
                let text = block.split(&format!(".{name} = ")).nth(1)?.split([',', '\n']).next()?;
                match text {
                    "TONE_MAP_TYPE_PHOTOPIC_DRT" => Some(2.0),
                    "TONE_MAP_GAMUT_TARGET_AUTO" => Some(0.0),
                    "FALLBACK_PEAK_NITS" => Some(DISPLAY),
                    t => Some(t.trim_end_matches('f').parse::<f32>().unwrap()),
                }
            };
            assert_eq!(number("default_value"), Some(s.default), "{}", s.key);
            if !matches!(s.field, Field::ToneMapper | Field::GamutTarget) {
                assert_eq!((number("min").unwrap_or(0.0), number("max")), (s.min, Some(s.max)), "{}", s.key);
                let scale = block.split("return value * ").nth(1).map_or(1.0, |t| {
                    t.split("f;").next().unwrap().parse::<f32>().unwrap()
                });
                assert_eq!(scale, s.scale, "{}", s.key);
            }
        }
        let off = addon.split("void OnPresetOff()").nth(1).unwrap().split("});").next().unwrap();
        assert!(off.contains("{\"ToneMapType\", 0.f}"));
        for s in SETTINGS.iter().filter(|s| !matches!(s.field, Field::PeakNits | Field::ToneMapper | Field::GamutTarget)) {
            let value = off.split(&format!("{{\"{}\", ", s.key)).nth(1).unwrap().split("f}").next().unwrap();
            assert_eq!(value.parse::<f32>().unwrap(), s.default, "{}", s.key);
        }
    }

    #[test]
    fn every_program_of_the_mod_is_held_once_for_both_heaps() {
        let addon = source("addon.cpp");
        let listed: Vec<&str> =
            addon.split("GameShader(0x").skip(1).map(|l| l[10..].split(')').next().unwrap()).collect();
        assert_eq!(listed.len(), PROGRAMS.len());
        let mut hashes = std::collections::HashSet::new();
        for p in PROGRAMS {
            assert!(listed.contains(&p.name), "{}", p.name);
            assert!(hashes.insert(p.hash), "{}", p.name);
            assert!(p.hash.len() == 16 && matches!(p.stage, "pixel" | "compute"), "{}", p.name);
            assert!(p.code.starts_with(b"DXBC") && p.wide.starts_with(b"DXBC") && p.code != p.wide, "{}", p.name);
        }
    }

    #[test]
    fn the_programs_get_the_words_they_read() {
        let word = |index, slot, root| UserData { index, slot, root, dword: 0, sparse: index };
        let words = |hash: &str, stage, user_data: Vec<UserData>, flat: Vec<(u8, u32)>| {
            let mut host = HostShader { stage, user_data, flat_tables: flat, ..crate::shader_replace::empty_host() };
            declare(hash, &mut host);
            host.user_data.iter().map(|u| (u.index, (u.root == RootType::Table).then_some(u.slot))).collect::<Vec<_>>()
        };
        let zero = RootType::Other(USER_ZERO);
        // A copy whose translation has its own words in the other order.
        let copy = vec![word(9, 0, RootType::Other(0x10b)), word(10, 0, zero)];
        assert_eq!(
            words("a2530e1f5fec64a3", HwStage::Ps, copy, vec![(0, 1)]),
            [(8, Some(0)), (9, None), (10, None), (11, None)]
        );
        // The composite: its first table is read as a constant buffer, its second is not.
        let composite = vec![word(9, 1, RootType::Table), word(10, 0, zero)];
        assert_eq!(
            words("7c649c422f6208e4", HwStage::Ps, composite, vec![(0, 7), (1, 4)]),
            [(8, Some(0)), (9, Some(1)), (10, None), (11, None)]
        );
        let builder = vec![word(5, 1, RootType::Table)];
        assert_eq!(
            words("9cf35ba02ea589f6", HwStage::Cs, builder, Vec::new()),
            [(4, None), (5, Some(1)), (6, None), (7, None)]
        );
        assert_eq!(words("0123456789abcdef", HwStage::Ps, Vec::new(), Vec::new()), []);
    }

    #[test]
    fn the_film_grain_begins_elsewhere_each_time() {
        let seeds: Vec<f32> = (0..4096).map(film_grain_seed).collect();
        assert!(seeds.iter().all(|s| (0.0..1.0).contains(s)));
        let different: std::collections::HashSet<u32> = seeds.iter().map(|s| s.to_bits()).collect();
        assert!(different.len() > 4090);
        let mean = seeds.iter().sum::<f32>() / seeds.len() as f32;
        assert!((mean - 0.5).abs() < 0.02, "{mean}");
    }

    #[test]
    fn neutral_is_the_titles_picture() {
        let data = neutral().map(f32::from_bits);
        assert_eq!(data[Field::ToneMapper as usize], 0.0);
        assert_eq!(data[5..10], [1.0; 5]);
        assert_eq!(data[10..12], [0.0; 2]);
        assert_eq!(data[12..21], [1.0; 9]);
        assert_eq!(data[30..], [0.0; 2]);
    }

    #[test]
    fn the_vignettes_switch_takes_the_dark_edges_out_and_nothing_else() {
        let before = neutral();
        let mut data = before;
        without_vignette(&mut data);
        for i in 0..DWORDS {
            let edges = i == Field::Vignette as usize || i == Field::DynamicGradient as usize;
            assert_eq!(data[i], if edges { 0 } else { before[i] }, "dword {i}");
        }
        assert_eq!([Field::Vignette, Field::DynamicGradient].map(|f| f32::from_bits(before[f as usize])), [1.0; 2]);
    }

    /// As `PS_BlitUISDRToBackbuffer` of the mod: its own tone mappers go by UI Brightness, Vanilla by the title.
    #[test]
    fn the_interface_goes_by_its_own_brightness_but_in_vanilla() {
        for mapper in [1.0, PHOTOPIC_DRT, PSYCHOV, 4.0] {
            assert_eq!(interface_for(mapper, 150.0), Some(150.0), "{mapper}");
        }
        assert_eq!([interface_for(VANILLA, 150.0), interface_for(OFF, 150.0)], [None, None]);
        let blit = source("ui/PS_BlitUISDRToBackbuffer.ps_6_6.hlsl");
        assert!(blit.contains("RENODX_TONE_MAP_TYPE != TONE_MAP_TYPE_VANILLA") && blit.contains("ap1 *= RENODX_GRAPHICS_WHITE_NITS"));
    }

    #[test]
    fn names_of_tone_mappers() {
        for (name, is) in [
            ("vanilla", Named::Mapper(0.0)), ("game", Named::Mapper(0.0)), ("Vanilla_Plus", Named::Mapper(1.0)),
            ("photopic_drt", Named::Mapper(2.0)), ("renodx", Named::Mapper(2.0)), (" psychov ", Named::Mapper(3.0)),
            ("sdr", Named::Mapper(4.0)), ("off", Named::Off), ("dice", Named::Former), ("renodrt", Named::Former),
        ] {
            assert_eq!(tone_mapper(name), Some(is), "{name}");
        }
        assert_eq!(tone_mapper("hable"), None);
    }

    #[test]
    fn values_keep_to_their_ranges() {
        let of = |field: Field, text| parse(field as u8, text);
        assert_eq!(of(Field::PeakNits, "0"), Some(DISPLAY));
        assert_eq!(of(Field::PeakNits, "Display"), Some(DISPLAY));
        assert_eq!(of(Field::ToneMapper, "off"), Some(OFF));
        for name in ["vanilla", "vanilla_plus", "photopic_drt", "psychov", "sdr", "off"] {
            assert_eq!(token(name), Some(name));
        }
        assert_eq!((token("game"), token("dice"), token("hable")), (Some("vanilla"), Some("photopic_drt"), None));
        assert_eq!(of(Field::PeakNits, "20"), Some(48.0));
        assert_eq!(of(Field::Highlights, "250"), Some(100.0));
        assert_eq!(of(Field::Exposure, "NaN"), None);
        assert_eq!(of(Field::Exposure, "much"), None);
        assert_eq!(of(Field::GamutTarget, "DCI-P3"), Some(1.0));
        assert_eq!(of(Field::ToneMapper, "aces"), Some(PHOTOPIC_DRT));
        for n in 0..=255 {
            assert_eq!(field(n).map(|f| f as u8), (n < 21 || n == Field::FilmGrain as u8).then_some(n));
        }
    }

    #[test]
    fn a_displays_primaries_make_its_matrix() {
        let near = |a: Matrix, b: Matrix| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 4e-3);
        let gamut_to_xyz = |primaries| brought_in(primaries).map(super::gamut_to_xyz);
        // (Exactly 0.68, 0.32: they add up to 1.)
        let exact = gamut_to_xyz([[0.68, 0.32], [0.265, 0.69], [0.15, 0.06]]).unwrap();
        assert!(near(exact, DCI_P3), "{exact:?}");
        let p3 = gamut_to_xyz([[0.6796, 0.3198], [0.2651, 0.6904], [0.1504, 0.0596]]).unwrap();
        assert!(near(p3, DCI_P3), "{p3:?}");
        let wide = gamut_to_xyz([[0.7079, 0.2919], [0.1701, 0.7969], [0.1309, 0.0459]]).unwrap();
        assert!(near(wide, BT2020), "{wide:?}");
        // Wider than BT.2020: brought into it.
        let laser = gamut_to_xyz([[0.72, 0.27], [0.12, 0.83], [0.13, 0.04]]).unwrap();
        assert!(laser.iter().all(|v| *v > -1e-6), "{laser:?}");
        assert_eq!(gamut_to_xyz([[0.0; 2]; 3]), None);
        assert_eq!(gamut_to_xyz([[0.64, 0.33], [0.64, 0.33], [0.15, 0.06]]), None);
    }
}
