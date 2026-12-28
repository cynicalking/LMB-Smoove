//! HDR10 presentation (`LARP_HDR=1`): queries the host display's HDR luminance
//! via `IDXGIOutput6::GetDesc1` for `XDisplayTryEnableHdrMode` and configures
//! the swap chain color space (`DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020`).
//!
//! HDR10 / ST 2084 display helpers and PQ transfer tests (GPL-3.0-or-later).

use std::sync::{Mutex, OnceLock, RwLock};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
    DXGI_FORMAT, DXGI_FORMAT_R10G10B10A2_UNORM,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_HDR_METADATA_HDR10, DXGI_HDR_METADATA_TYPE_HDR10, DXGI_OUTPUT_DESC1,
    IDXGIFactory1, IDXGIOutput6, IDXGISwapChain3, IDXGISwapChain4,
};
use windows::core::Interface;

static HDR_ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
struct Settings {
    output: bool,
    vignette_off: bool,
    vignette_hook: bool,
}

fn settings() -> &'static Settings {
    static SETTINGS: OnceLock<Settings> = OnceLock::new();
    SETTINGS.get_or_init(|| {
        let get = |name| std::env::var(name).ok();
        let settings = settings_from(
            get("LARP_HDR").as_deref(),
            get("LARP_VIGNETTE").as_deref(),
            get("LARP_NO_VIGNETTE").as_deref(),
            get("LARP_HDR_VIGNETTE").as_deref(),
        );
        let vignette_hook = vignette_hook(settings.vignette_off, get("LARP_VIGNETTE_RUNTIME").as_deref());
        larp_shader::emit::composite::set_vignette_switch(vignette_hook);
        larp_shader::emit::footage::set_joined(settings.output && !crate::renodx::left_out());
        Settings { vignette_hook, ..settings }
    })
}

fn vignette_hook(vignette_off: bool, runtime: Option<&str>) -> bool {
    vignette_off || runtime.is_none() || runtime.and_then(parse_bool_flag) == Some(true)
}

fn parse_bool_flag(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn settings_from(
    hdr: Option<&str>,
    vignette: Option<&str>,
    no_vignette: Option<&str>,
    hdr_vignette: Option<&str>,
) -> Settings {
    let output = hdr.is_some_and(asked_on);
    let vignette_off = match vignette.and_then(parse_bool_flag) {
        Some(false) => true,
        Some(true) => false,
        None => no_vignette.and_then(parse_bool_flag) == Some(true)
            || hdr_vignette.and_then(|v| v.trim().parse::<f32>().ok()) == Some(0.0),
    };
    Settings { output, vignette_off, vignette_hook: vignette_off }
}

/// Whether HDR10 output was opted in via the launch settings.
pub fn hdr_enabled() -> bool {
    settings().output
}

pub(crate) fn vignette_off() -> bool {
    settings().vignette_off
}

pub(crate) fn vignette_switchable_at_runtime() -> bool {
    settings().vignette_hook
}

/// Whether a `LARP_HDR` value asks for HDR10: `1`, the spaces around it
/// left out (a cmd line's `set LARP_HDR=1 && ...` leaves `1 `, which kept
/// HDR off with nothing said), as `LARP_HDR_PAPER_WHITE` is read.
fn asked_on(value: &str) -> bool {
    value.trim() == "1"
}

/// Whether the swap chain is currently presenting in HDR10 (PQ / BT.2020).
pub fn hdr_active() -> bool {
    HDR_ACTIVE.load(Ordering::Relaxed)
}

/// How bright white is, in nits, in what the title or the layer lays over the HDR picture as SDR: the interface where
/// the title presents it as a plane of its own (`crate::planes`; its Series S settings do) and the layer's panels.
/// While the RenoDX mod draws, that is its UI Brightness, as in the mod's own program for an interface that lies in
/// the picture: these two went by `LARP_HDR_PAPER_WHITE`, the game's brightness, and the slider did nothing there.
pub fn paper_white() -> f32 {
    crate::renodx::interface_nits().unwrap_or_else(own_paper_white)
}

/// SDR UI paper white brightness in nits on an HDR10 output (`LARP_HDR_PAPER_WHITE`, 40..=1000, default 150;
/// changed at any time by [`set_paper_white`], the HDR Calibration screen).
fn own_paper_white() -> f32 {
    let set = PAPER_WHITE_SET.load(Ordering::Relaxed);
    if set != 0 {
        return f32::from_bits(set);
    }
    static NITS: OnceLock<f32> = OnceLock::new();
    *NITS.get_or_init(|| {
        std::env::var("LARP_HDR_PAPER_WHITE")
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(150.0)
            .clamp(40.0, 1000.0)
    })
}

static PAPER_WHITE_SET: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The HUD's paper white from now on (40 to 1000 nits), the next frame's.
pub fn set_paper_white(nits: f32) {
    if nits.is_finite() {
        PAPER_WHITE_SET.store(nits.clamp(40.0, 1000.0).to_bits(), Ordering::Relaxed);
    }
}

/// Sentinel for `PEAK_NITS_SET` when the user explicitly clears peak nits back to auto/EDID.
const PEAK_NITS_AUTO: u32 = u32::MAX;
static PEAK_NITS_SET: AtomicU32 = AtomicU32::new(0);

/// Updates the HDR display peak luminance override reported by [`display_info`]
/// (e.g. when `settings.ini` `hdr_peak_nits` or F10 peak slider runs at startup/runtime).
/// `Some(n)` with `n > 0` sets an explicit peak in `48..=10000` nits; `Some(0.0)` switches
/// to auto (EDID / `LARP_HDR_MAX_NITS`); `None` reverts to launch environment variables.
pub fn set_peak_nits(nits: Option<f32>) {
    store_peak(&PEAK_NITS_SET, &METADATA_GENERATION, peak_raw(nits));
}

fn peak_raw(nits: Option<f32>) -> u32 {
    match nits {
        Some(n) if n.is_finite() && n > 0.0 => n.clamp(48.0, 10_000.0).to_bits(),
        Some(n) if n == 0.0 => PEAK_NITS_AUTO,
        _ => 0,
    }
}

static METADATA_GENERATION: AtomicU64 = AtomicU64::new(0);
static METADATA_APPLIED: AtomicU64 = AtomicU64::new(0);

fn store_peak(peak: &AtomicU32, generation: &AtomicU64, raw: u32) {
    if peak.swap(raw, Ordering::Relaxed) != raw {
        generation.fetch_add(1, Ordering::Relaxed);
    }
}

fn pending_metadata(generation: &AtomicU64, applied: &AtomicU64) -> Option<u64> {
    let now = generation.load(Ordering::Relaxed);
    (applied.load(Ordering::Relaxed) != now).then_some(now)
}

/// Has the HDR10 metadata sent again with the next picture.
pub(crate) fn metadata_changed() {
    METADATA_GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// Presents between two looks at the window's display.
const LOOK_EVERY: u32 = 600;

pub(crate) fn refresh_metadata_if_needed(swap_chain: &IDXGISwapChain3) {
    static PRESENTS: AtomicU32 = AtomicU32::new(0);
    if hdr_enabled() && PRESENTS.fetch_add(1, Ordering::Relaxed) % LOOK_EVERY == LOOK_EVERY - 1 {
        follow_display(swap_chain);
    }
    let Some(generation) = pending_metadata(&METADATA_GENERATION, &METADATA_APPLIED) else { return };
    if hdr_active() && set_metadata(swap_chain) {
        tracing::info!(
            peak_nits = display_info().map(|[_, max, _]| max),
            "swap chain: HDR10 metadata sent again"
        );
    }
    METADATA_APPLIED.store(generation, Ordering::Relaxed);
}

fn set_metadata(swap_chain: &IDXGISwapChain3) -> bool {
    let (Some(info), Ok(sc4)) = (display_info(), swap_chain.cast::<IDXGISwapChain4>()) else { return false };
    let m = metadata(info, crate::renodx::mastering_primaries());
    // SAFETY: our live swap chain; the struct's own bytes (plain integers).
    let set = unsafe {
        let bytes = std::slice::from_raw_parts(std::ptr::from_ref(&m).cast::<u8>(), std::mem::size_of_val(&m));
        sc4.SetHDRMetaData(DXGI_HDR_METADATA_TYPE_HDR10, Some(bytes))
    };
    if let Err(e) = &set {
        tracing::debug!(error = %e, "swap chain: HDR10 metadata not set");
    }
    set.is_ok()
}

fn parse_peak_env(value: Option<&str>) -> Option<f32> {
    value
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| n.clamp(48.0, 10_000.0))
}

fn resolve_peak_override(
    runtime_raw: u32,
    peak_nits_env: Option<f32>,
    max_nits_env: Option<f32>,
) -> Option<f32> {
    if runtime_raw == PEAK_NITS_AUTO {
        return max_nits_env;
    }
    if runtime_raw != 0 {
        return Some(f32::from_bits(runtime_raw));
    }
    peak_nits_env.or(max_nits_env)
}

fn apply_peak_override(raw: [f32; 3], override_max: Option<f32>) -> [f32; 3] {
    let [min, mut max, mut max_full] = raw;
    if let Some(m) = override_max {
        max = m;
        max_full = max_full.min(m);
    }
    [min, max, max_full]
}

/// SMPTE ST 2084's constants, written as the standard writes them.
const PQ_M1: f64 = 2610.0 / 16384.0;
const PQ_M2: f64 = 2523.0 / 4096.0 * 128.0;
const PQ_C1: f64 = 3424.0 / 4096.0;
const PQ_C2: f64 = 2413.0 / 4096.0 * 32.0;
const PQ_C3: f64 = 2392.0 / 4096.0 * 32.0;

/// Linear BT.709 to linear BT.2020 (rows applied to a column r, g, b); the
/// planes shader carries the same seven digits.
const P709_TO_P2020: [[f64; 3]; 3] = [
    [0.6274039, 0.3292830, 0.0433131],
    [0.0690973, 0.9195404, 0.0113623],
    [0.0163914, 0.0880133, 0.8955953],
];

/// SMPTE ST 2084 inverse EOTF: nits (0 to 10000) to the 0 to 1 PQ signal.
pub(crate) fn pq_encode(nits: f64) -> f64 {
    let y = if nits.is_finite() { nits.clamp(0.0, 10000.0) / 10000.0 } else { 0.0 };
    let p = y.powf(PQ_M1);
    ((PQ_C1 + PQ_C2 * p) / (1.0 + PQ_C3 * p)).powf(PQ_M2)
}

/// An SDR colour (8-bit, gamma 2.2, BT.709) as an R10G10B10A2 word on an
/// HDR10 output: BT.2020 in PQ, its white at `white` nits. Our F10/F3
/// panels written as plain 10-bit codes showed white at 10,000 nits.
pub(crate) fn pq_word([r, g, b]: [u8; 3], white: f32) -> u32 {
    let lin = [r, g, b].map(|c| (f64::from(c) / 255.0).powf(2.2));
    let code = |row: &[f64; 3]| {
        let l = row[0] * lin[0] + row[1] * lin[1] + row[2] * lin[2];
        (pq_encode(l * f64::from(white)) * 1023.0).round() as u32
    };
    let [cr, cg, cb] = P709_TO_P2020.each_ref().map(code);
    cr | cg << 10 | cb << 20 | 3 << 30
}

/// What Windows says of a display.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Display {
    name: [u16; 32],
    color_space: i32,
    /// Its darkest, its brightest, and its brightest over the whole screen.
    nits: [f32; 3],
    /// CIE xy: red, green, blue.
    primaries: [[f32; 2]; 3],
}

impl Display {
    fn of(d: &DXGI_OUTPUT_DESC1) -> Self {
        Self {
            name: d.DeviceName,
            color_space: d.ColorSpace.0,
            nits: [d.MinLuminance, d.MaxLuminance, d.MaxFullFrameLuminance],
            primaries: [d.RedPrimary, d.GreenPrimary, d.BluePrimary],
        }
    }

    fn hdr(&self) -> bool {
        self.color_space == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020.0
    }

    fn named(&self, name: &str) -> bool {
        let end = self.name.iter().position(|&c| c == 0).unwrap_or(self.name.len());
        String::from_utf16_lossy(&self.name[..end]).eq_ignore_ascii_case(name)
    }

    /// Its nits, with what is likely for a value it does not give.
    fn luminance(&self) -> [f32; 3] {
        let [min, max, max_full] = self.nits;
        let bright = |v: f32, or: f32| if v > 100.0 && v.is_finite() { v } else { or };
        let max = bright(max, 1000.0);
        [if min > 0.0 && min.is_finite() { min } else { 0.001 }, max, bright(max_full, max)]
    }

    fn say(&self, what: &str) {
        tracing::info!(
            color_space = self.color_space,
            min_nits = self.nits[0],
            max_nits = self.nits[1],
            max_full_nits = self.nits[2],
            primaries = ?self.primaries,
            "HDR: {what}"
        );
    }
}

/// The displays of all cards, asked now.
fn displays() -> Vec<Display> {
    let mut all = Vec::new();
    // SAFETY: DXGI calls on interfaces we own.
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return all };
        for a in 0.. {
            let Ok(adapter) = factory.EnumAdapters1(a) else { break };
            for o in 0.. {
                let Ok(output) = adapter.EnumOutputs(o) else { break };
                all.extend(output.cast::<IDXGIOutput6>().ok().and_then(|o6| o6.GetDesc1().ok()).map(|d| Display::of(&d)));
            }
        }
    }
    all
}

/// The display to go by until there is a swap chain: the one `LARP_MONITOR` names, else the first (of any
/// card) in HDR, else the first. Only card 0's first output was asked, so a second monitor in HDR, or a
/// monitor on the CPU's graphics, left HDR off.
fn first_display() -> Option<Display> {
    let all = displays();
    let wanted = std::env::var("LARP_MONITOR").unwrap_or_default();
    let named = all.iter().position(|d| d.named(wanted.trim()));
    Some(all[named.or_else(|| pick_output(&all, Display::hdr))?])
}

/// The display gone by: none before it is first asked for.
static DISPLAY: RwLock<Option<Option<Display>>> = RwLock::new(None);

fn display() -> Option<Display> {
    if let Some(known) = *DISPLAY.read().unwrap_or_else(|e| e.into_inner()) {
        return known;
    }
    let found = first_display();
    match &found {
        Some(d) => d.say("display found"),
        None => tracing::warn!("HDR: could not query DXGI output; falling back to SDR"),
    }
    *DISPLAY.write().unwrap_or_else(|e| e.into_inner()) = Some(found);
    found
}

/// Goes by the display the window is on (after Musa Haji's LMB build, `refresh_output`), so that another
/// monitor, or a new Windows HDR calibration, brings its peak and primaries in play.
///
/// The swap chain's own view of it can be older than a change of Windows' HDR, such as the one
/// `crate::hdrauto` makes at the start; what is new in it is therefore asked again.
fn follow_display(swap_chain: &IDXGISwapChain3) {
    // SAFETY: our live swap chain.
    let containing = unsafe {
        let output = swap_chain.GetContainingOutput().ok().and_then(|o| o.cast::<IDXGIOutput6>().ok());
        output.and_then(|o| o.GetDesc1().ok())
    };
    let Some(seen) = containing.map(|d| Display::of(&d)) else { return };
    static SEEN: Mutex<Option<Display>> = Mutex::new(None);
    if SEEN.lock().unwrap_or_else(|e| e.into_inner()).replace(seen) == Some(seen) {
        return;
    }
    let Some(now) = moved_to(display(), seen, displays) else { return };
    now.say("the window's display is this now");
    *DISPLAY.write().unwrap_or_else(|e| e.into_inner()) = Some(Some(now));
    metadata_changed();
}

/// The display to go by from now on, where `seen` is the swap chain's view of it; `None` for the `known` one.
fn moved_to(known: Option<Display>, seen: Display, ask: impl Fn() -> Vec<Display>) -> Option<Display> {
    if known == Some(seen) {
        return None;
    }
    ask().into_iter().find(|d| d.name == seen.name).filter(|&d| known != Some(d))
}

/// Which of the displays to go by: the first in HDR, else the first.
fn pick_output<T>(all: &[T], hdr: impl Fn(&T) -> bool) -> Option<usize> {
    all.iter().position(hdr).or((!all.is_empty()).then_some(0))
}

/// HDR10 static metadata for the swap chain: the primaries the picture is made for, D65, and the
/// display's own peak as the content's, so a TV given it does not tone map
/// the picture again (DWM ignores it in a composed window).
fn metadata([min, max, max_full]: [f32; 3], primaries: [[f64; 2]; 3]) -> DXGI_HDR_METADATA_HDR10 {
    // Chromaticities in units of 0.00002.
    let xy = |p: [f64; 2]| p.map(|v| (v * 50000.0).round() as u16);
    let nits = |n: f32| n.clamp(0.0, 10000.0).round() as u16;
    let [red, green, blue] = primaries.map(xy);
    DXGI_HDR_METADATA_HDR10 {
        RedPrimary: red,
        GreenPrimary: green,
        BluePrimary: blue,
        WhitePoint: xy([0.3127, 0.3290]),
        MaxMasteringLuminance: max.clamp(0.0, 10000.0).round() as u32,
        // In units of 0.0001 nits.
        MinMasteringLuminance: (min.clamp(0.0, 1.0) * 10000.0).round() as u32,
        MaxContentLightLevel: nits(max),
        MaxFrameAverageLightLevel: nits(max_full),
    }
}

/// Host display HDR luminance `[min, max, max_full_frame]` in nits when
/// `LARP_HDR=1` and the Windows display is in HDR mode.
///
/// Follows the window's display ([`follow_display`]), while the peak ceiling dynamically honors
/// [`set_peak_nits`] (e.g. `settings.ini` `hdr_peak_nits`), `LARP_HDR_PEAK_NITS`, and
/// `LARP_HDR_MAX_NITS` so `XDisplayTryEnableHdrMode` and `SetHDRMetaData` never stick at
/// a stale Windows EDID ceiling on launch.
pub fn display_info() -> Option<[f32; 3]> {
    static ENV_PEAKS: OnceLock<(Option<f32>, Option<f32>)> = OnceLock::new();
    if !hdr_enabled() {
        return None;
    }
    let on = display()?;
    if !on.hdr() {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                color_space = on.color_space,
                "HDR: Windows display is not in HDR mode; falling back to SDR"
            );
        }
        return None;
    }
    let raw = on.luminance();
    let &(peak_env, max_env) = ENV_PEAKS.get_or_init(|| {
        (
            parse_peak_env(std::env::var("LARP_HDR_PEAK_NITS").ok().as_deref()),
            parse_peak_env(std::env::var("LARP_HDR_MAX_NITS").ok().as_deref()),
        )
    });
    let override_max = resolve_peak_override(PEAK_NITS_SET.load(Ordering::Relaxed), peak_env, max_env);
    Some(apply_peak_override(raw, override_max))
}

/// The display's primaries as Windows reports them (CIE xy: red, green, blue), while it is in HDR.
pub(crate) fn display_primaries() -> Option<[[f32; 2]; 3]> {
    if !hdr_enabled() {
        return None;
    }
    display().filter(Display::hdr).map(|d| d.primaries)
}

/// Configures the swap chain color space for HDR10 when `LARP_HDR=1` is active
/// and the back buffer is 10-bit (`DXGI_FORMAT_R10G10B10A2_UNORM`).
pub(crate) fn apply_swap_chain(swap_chain: &IDXGISwapChain3, format: DXGI_FORMAT) {
    if hdr_enabled() {
        follow_display(swap_chain);
    }
    let want_hdr = display_info().is_some() && format == DXGI_FORMAT_R10G10B10A2_UNORM;
    let cs = if want_hdr {
        DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020
    } else {
        DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709
    };
    let ok = unsafe { swap_chain.SetColorSpace1(cs) }.is_ok();
    HDR_ACTIVE.store(want_hdr && ok, Ordering::Relaxed);
    if want_hdr {
        if ok {
            let generation = METADATA_GENERATION.load(Ordering::Relaxed);
            set_metadata(swap_chain);
            METADATA_APPLIED.store(generation, Ordering::Relaxed);
            tracing::info!(paper_white = paper_white(), "swap chain: HDR10 (DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020) active");
        } else {
            tracing::warn!("swap chain: SetColorSpace1(HDR10) failed; presenting SDR");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pq_ends_and_order() {
        assert!(pq_encode(0.0) < 1e-5);
        assert!((pq_encode(10000.0) - 1.0).abs() < 1e-9);
        let mut last = -1.0;
        for n in [0.0, 0.1, 1.0, 80.0, 203.0, 1000.0, 4000.0, 10000.0] {
            let v = pq_encode(n);
            assert!(v > last);
            last = v;
        }
        assert_eq!(pq_encode(f64::NAN), pq_encode(0.0));
        assert_eq!(pq_encode(20000.0), pq_encode(10000.0));
    }

    /// SMPTE ST 2084, table values: nits and the 10-bit full range code.
    #[test]
    fn pq_matches_st_2084() {
        for (nits, code) in [(80.0, 497), (100.0, 520), (203.0, 594), (400.0, 668), (1000.0, 769), (10000.0, 1023)] {
            assert_eq!((pq_encode(nits) * 1023.0).round() as u32, code, "{nits} nits");
        }
        assert!((pq_encode(100.0) - 0.508078).abs() < 2e-6);
        assert!((pq_encode(1000.0) - 0.751827).abs() < 2e-6);
    }

    #[test]
    fn panel_white_is_paper_white_and_black_is_black() {
        let white = pq_word([255, 255, 255], 203.0);
        assert_eq!(white >> 30, 3);
        for channel in [white & 1023, (white >> 10) & 1023, (white >> 20) & 1023] {
            assert_eq!(channel, 594);
        }
        assert_eq!(pq_word([0, 0, 0], 203.0), 3 << 30);
        // Pure BT.709 red stays inside BT.2020: green and blue get a little.
        let red = pq_word([255, 0, 0], 150.0);
        assert!(red & 1023 > (red >> 10) & 1023 && (red >> 10) & 1023 > (red >> 20) & 1023);
    }

    #[test]
    fn the_matrix_keeps_white_white() {
        for row in P709_TO_P2020 {
            assert!((row.iter().sum::<f64>() - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn an_hdr_display_is_picked_before_the_first() {
        assert_eq!(pick_output(&[false, true, true], |&h| h), Some(1));
        assert_eq!(pick_output(&[false, false], |&h| h), Some(0));
        assert_eq!(pick_output::<bool>(&[], |&h| h), None);
    }

    #[test]
    fn metadata_is_the_pictures_primaries_and_d65_at_the_display_peak() {
        let m = metadata([0.005, 1000.0, 600.0], [[0.708, 0.292], [0.170, 0.797], [0.131, 0.046]]);
        assert_eq!((m.RedPrimary, m.GreenPrimary, m.BluePrimary), ([35400, 14600], [8500, 39850], [6550, 2300]));
        assert_eq!(m.WhitePoint, [15635, 16450]);
        assert_eq!((m.MaxMasteringLuminance, m.MinMasteringLuminance), (1000, 50));
        assert_eq!((m.MaxContentLightLevel, m.MaxFrameAverageLightLevel), (1000, 600));
    }

    fn a_display(name: &str, hdr: bool, max: f32) -> Display {
        let mut wide = [0u16; 32];
        name.encode_utf16().zip(&mut wide).for_each(|(c, to)| *to = c);
        let space = if hdr { DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 } else { DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709 };
        Display { name: wide, color_space: space.0, nits: [0.0, max, 0.0], primaries: [[0.68, 0.32], [0.265, 0.69], [0.15, 0.06]] }
    }

    #[test]
    fn the_windows_display_is_followed_but_an_old_view_of_it_is_not_believed() {
        let (known, tv) = (a_display("one", true, 1000.0), a_display("two", true, 1500.0));
        let all = || vec![known, tv];
        assert_eq!(moved_to(Some(known), known, || panic!("nothing new is not asked about")), None);
        assert_eq!(moved_to(Some(known), tv, all), Some(tv), "moved to another monitor");
        // Windows' HDR went on after the swap chain's factory was made: it still says SDR.
        let old = a_display("one", false, 270.0);
        assert_eq!(moved_to(Some(known), old, all), None);
        // Windows' HDR calibration changed.
        let calibrated = a_display("one", true, 1800.0);
        assert_eq!(moved_to(Some(known), calibrated, || vec![calibrated, tv]), Some(calibrated));
        assert_eq!(moved_to(Some(known), a_display("three", true, 400.0), all), None, "a display that is gone");
        assert_eq!(moved_to(None, known, all), Some(known));
        assert!(known.named("ONE") && !known.named("") && !known.named("on"));
    }

    #[test]
    fn a_display_without_its_values_gets_likely_ones() {
        assert_eq!(a_display("one", true, 0.0).luminance(), [0.001, 1000.0, 1000.0]);
        assert_eq!(Display { nits: [0.02, 1500.0, 250.0], ..a_display("one", true, 0.0) }.luminance(), [0.02, 1500.0, 250.0]);
        assert_eq!(Display { nits: [f32::NAN, f32::INFINITY, 90.0], ..a_display("one", true, 0.0) }.luminance(), [0.001, 1000.0, 1000.0]);
    }

    #[test]
    fn output_and_vignette_follow_the_launch_settings() {
        let sdr = settings_from(None, Some("0"), None, None);
        assert!(!sdr.output && sdr.vignette_off);
        let hdr = settings_from(Some(" 1 "), None, None, None);
        assert!(hdr.output && !hdr.vignette_off);
        assert!(settings_from(Some("1"), None, None, Some("0.0")).vignette_off);
        assert!(settings_from(Some("1"), None, Some("1"), None).vignette_off);
        assert!(!settings_from(None, Some("1"), Some("1"), Some("0")).vignette_off);
        for off in ["0", "off", "OFF", " false ", "no"] {
            assert!(settings_from(None, Some(off), None, None).vignette_off, "LARP_VIGNETTE={off}");
        }
        for on in ["1", "on", "ON", "true", "yes"] {
            assert!(!settings_from(None, Some(on), Some("1"), Some("0")).vignette_off, "LARP_VIGNETTE={on}");
            assert!(settings_from(None, None, Some(on), None).vignette_off, "LARP_NO_VIGNETTE={on}");
        }
    }

    #[test]
    fn the_vignette_hook_is_live_by_default_with_an_explicit_opt_out() {
        assert!(vignette_hook(false, None));
        for unset in ["", "0", "off", "false", "no", "2"] {
            assert!(!vignette_hook(false, Some(unset)), "LARP_VIGNETTE_RUNTIME={unset}");
            assert!(vignette_hook(true, Some(unset)), "off at the start, LARP_VIGNETTE_RUNTIME={unset}");
        }
        for on in ["1", " on ", "TRUE", "yes"] {
            assert!(vignette_hook(false, Some(on)), "LARP_VIGNETTE_RUNTIME={on}");
        }
    }

    #[test]
    fn hdr_is_asked_for_by_1_with_spaces_around_it() {
        // `set LARP_HDR=1 && larp.exe ...` in cmd leaves `1 `.
        for v in ["1", "1 ", " 1", "\t1\r\n"] {
            assert!(asked_on(v), "{v:?} asks for HDR");
        }
        for v in ["", "0", " 0 ", "10", "on"] {
            assert!(!asked_on(v), "{v:?} does not");
        }
    }

    #[test]
    fn metadata_generation_advances_on_a_changed_peak_and_on_return_to_auto_only() {
        let (peak, generation, applied) = (AtomicU32::new(0), AtomicU64::new(0), AtomicU64::new(0));
        assert_eq!(pending_metadata(&generation, &applied), None);

        store_peak(&peak, &generation, peak_raw(None));
        assert_eq!(generation.load(Ordering::Relaxed), 0);

        store_peak(&peak, &generation, peak_raw(Some(600.0)));
        assert_eq!(generation.load(Ordering::Relaxed), 1);
        assert_eq!(pending_metadata(&generation, &applied), Some(1));
        applied.store(1, Ordering::Relaxed);
        assert_eq!(pending_metadata(&generation, &applied), None);

        store_peak(&peak, &generation, peak_raw(Some(600.0)));
        store_peak(&peak, &generation, peak_raw(Some(600.0)));
        assert_eq!(generation.load(Ordering::Relaxed), 1);
        assert_eq!(pending_metadata(&generation, &applied), None);

        store_peak(&peak, &generation, peak_raw(Some(1300.0)));
        assert_eq!(generation.load(Ordering::Relaxed), 2);
        assert_eq!(f32::from_bits(peak.load(Ordering::Relaxed)), 1300.0);

        store_peak(&peak, &generation, peak_raw(Some(0.0)));
        assert_eq!(peak.load(Ordering::Relaxed), PEAK_NITS_AUTO);
        assert_eq!(generation.load(Ordering::Relaxed), 3);
        store_peak(&peak, &generation, peak_raw(Some(0.0)));
        assert_eq!(generation.load(Ordering::Relaxed), 3);

        store_peak(&peak, &generation, peak_raw(None));
        assert_eq!(generation.load(Ordering::Relaxed), 4);
        assert_eq!(pending_metadata(&generation, &applied), Some(4));

        store_peak(&peak, &generation, peak_raw(Some(30.0)));
        store_peak(&peak, &generation, peak_raw(Some(48.0)));
        assert_eq!(generation.load(Ordering::Relaxed), 5);
    }

    #[test]
    fn peak_override_prefers_runtime_then_peak_nits_then_max_nits_over_edid() {
        let edid_600 = [0.001, 600.0, 400.0];
        // Unset runtime + unset env keeps EDID 600.
        assert_eq!(apply_peak_override(edid_600, resolve_peak_override(0, None, None)), [0.001, 600.0, 400.0]);
        // LARP_HDR_MAX_NITS overrides EDID.
        let max_only = resolve_peak_override(0, None, parse_peak_env(Some("1000")));
        assert_eq!(apply_peak_override(edid_600, max_only), [0.001, 1000.0, 400.0]);
        // LARP_HDR_PEAK_NITS takes precedence over LARP_HDR_MAX_NITS and overrides 600-nit EDID.
        let peak_wins = resolve_peak_override(0, parse_peak_env(Some("1300")), parse_peak_env(Some("1000")));
        assert_eq!(apply_peak_override(edid_600, peak_wins), [0.001, 1300.0, 400.0]);
        // Runtime override (from settings.ini hdr_peak_nits) overrides both env and EDID.
        let rt_wins = resolve_peak_override(1400.0f32.to_bits(), parse_peak_env(Some("1300")), parse_peak_env(Some("1000")));
        assert_eq!(apply_peak_override(edid_600, rt_wins), [0.001, 1400.0, 400.0]);
        // Explicit auto (PEAK_NITS_AUTO) ignores LARP_HDR_PEAK_NITS and falls back to LARP_HDR_MAX_NITS / EDID.
        assert_eq!(resolve_peak_override(PEAK_NITS_AUTO, parse_peak_env(Some("1300")), None), None);
        assert_eq!(resolve_peak_override(PEAK_NITS_AUTO, parse_peak_env(Some("1300")), parse_peak_env(Some("1000"))), Some(1000.0));
        // Clamping and zero/non-finite rejection.
        assert_eq!(parse_peak_env(Some("0")), None);
        assert_eq!(parse_peak_env(Some("-100")), None);
        assert_eq!(parse_peak_env(Some("NaN")), None);
        assert_eq!(apply_peak_override([0.001, 1000.0, 800.0], Some(400.0)), [0.001, 400.0, 400.0]);
    }
}
