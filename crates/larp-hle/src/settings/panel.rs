//! The settings for a panel drawn by another module of this process: the ReShade add-on in
//! `addon/`, which shows them in tabs of ReShade's own window.
//!
//! The program exports [`larp_panel`] (`apps/larp`), by which the add-on gets [`Api`]: the menu's
//! catalogue, the values held now, and a way to ask for another. What it asks for is done by
//! [`poll_present`], at the frame hook and through [`OverlaySettings`], the way the F10 menu does it, so
//! both show and save the same. While the panel is open ([`is_open`]) the mouse is let go and the game
//! gets no input, as under the F10 menu.
//!
//! Nothing runs until something asks for the interface.

use std::ffi::{CString, c_char};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use larp_gpu::overlay::ingame;
use larp_gpu::renodx;
use larp_ingame_ui::host::OverlayHost;
use larp_ingame_ui::settings::{Control, Settings, row_disabled_reason, value};
use larp_ingame_ui::{SettingId, Tab, When};

use super::OverlaySettings;
use super::overlay::held_now;

/// Goes up when a field of the structures below moves or changes its meaning.
pub const VERSION: u32 = 1;

/// [`Row::flags`].
pub mod row {
    pub const ADVANCED: u32 = 1;
    /// A field of the engine's settings block, shown while Raw Engine Tweaks is on.
    pub const RAW: u32 = 2;
    /// One of the RenoDX mod's.
    pub const RENODX: u32 = 4;
    /// Raw Engine Tweaks itself.
    pub const RAW_SWITCH: u32 = 8;
    /// The preset row, whose last choices are the saved presets ([`Text::SavedPreset`]).
    pub const PRESET: u32 = 16;
    /// The display's peak, which "Reset all" leaves alone, as the mod's own panel does.
    pub const KEEP: u32 = 32;
}

/// [`Held::flags`].
pub mod held {
    /// Fixed for this run from outside the menu.
    pub const LOCKED: u8 = 1;
    /// Held below the saved choice by a guard of the engine.
    pub const CLAMPED: u8 = 2;
    /// Saved, and used from the next start on.
    pub const PENDING: u8 = 4;
    /// Without effect as the other settings are ([`Held::reason`]).
    pub const IDLE: u8 = 8;
}

/// [`Held::value`] of a choice the menu's options do not have ([`Held::custom`] names it).
pub const CUSTOM: u16 = u16::MAX;

/// A setting as the menu describes it. All text is UTF-8 and lives as long as the program.
#[repr(C)]
pub struct Row {
    pub label: *const c_char,
    /// What it does, and where `lmb.toml` has it.
    pub about: *const c_char,
    /// The heading over it.
    pub section: *const c_char,
    /// `options` texts; an empty one is the game's (or the mod's) own.
    pub options: *const *const c_char,
    /// What an empty option comes to, where that is known.
    pub own: *const c_char,
    pub flags: u32,
    pub option_count: u16,
    pub default: u16,
    /// 0 a switch, 1 a choice, 2 a slider.
    pub control: u8,
    /// The index in [`Api::tabs`].
    pub tab: u8,
    pub reserved: [u8; 6],
}
// SAFETY: pointers to text that is never changed or freed.
unsafe impl Send for Row {}
// SAFETY: as above.
unsafe impl Sync for Row {}

/// What a setting holds now.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Held {
    pub value: u16,
    /// When a change takes effect: 0 at once, 1 with a reset of the frame, 2 at the next start.
    pub when: u8,
    pub flags: u8,
    pub custom: [u8; 32],
    pub reason: [u8; 40],
}

/// The texts of [`Api::text`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Text {
    /// What went wrong with the last change, if anything.
    Notice,
    /// What the RenoDX mod does now.
    RenoDx,
    /// The name of a saved preset; empty where the slot is.
    SavedPreset(usize),
}

impl Text {
    fn of(n: u32) -> Option<Self> {
        match n {
            0 => Some(Self::Notice),
            1 => Some(Self::RenoDx),
            16.. => Some(Self::SavedPreset(n as usize - 16)).filter(|_| n < 16 + PRESETS as u32),
            _ => None,
        }
    }
}

const PRESETS: usize = larp_ingame_ui::host::SAVED_PRESET_SLOTS;

#[repr(C)]
pub struct Api {
    pub version: u32,
    pub row_count: u32,
    pub rows: *const Row,
    pub tabs: *const *const c_char,
    pub tab_count: u32,
    /// The first saved preset among the preset row's options.
    pub first_saved_preset: u32,
    /// Copies what the settings hold into `out` (`count` of them) and gives a number that changes with
    /// them; 0 while there is nothing yet.
    pub read: unsafe extern "system" fn(out: *mut Held, count: u32) -> u32,
    /// Asks for `value`, and to keep it in the file if `save` is not 0.
    pub write: extern "system" fn(row: u32, value: u32, save: u32),
    /// Says whether the panel is open.
    pub opened: extern "system" fn(open: u32),
    /// Copies a text, cut to `size` bytes with its NUL, and gives its length.
    pub text: unsafe extern "system" fn(which: u32, out: *mut c_char, size: u32) -> u32,
}
// SAFETY: pointers to what is never changed or freed, and functions.
unsafe impl Send for Api {}
// SAFETY: as above.
unsafe impl Sync for Api {}

/// How often what the panel shows is read again while it is open.
const EVERY: Duration = Duration::from_millis(250);

static ASKED_FOR: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
/// Set when the panel opens, taken by [`poll_present`].
static OPENED: AtomicBool = AtomicBool::new(false);
/// Set by every read of the panel, taken by [`poll_present`].
static WATCHED: AtomicBool = AtomicBool::new(false);
static REVISION: AtomicU32 = AtomicU32::new(0);
static WRITES: Mutex<Vec<Write>> = Mutex::new(Vec::new());
static SHOWN: Mutex<Shown> = Mutex::new(Shown { held: Vec::new(), notice: String::new(), renodx: String::new(), presets: [const { String::new() }; PRESETS], at: None });

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Write {
    id: SettingId,
    value: u16,
    save: bool,
}

struct Shown {
    held: Vec<Held>,
    notice: String,
    renodx: String,
    presets: [String; PRESETS],
    at: Option<Instant>,
}

fn lock<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether another module's panel over the settings is open.
pub fn is_open() -> bool {
    OPEN.load(Ordering::Acquire)
}

fn when_code(when: When) -> u8 {
    match when {
        When::Now => 0,
        When::Reset => 1,
        When::Start => 2,
    }
}

/// The mod's setting behind a row of the menu, and the heading the mod has over it.
fn renodx_of(id: SettingId) -> Option<(&'static renodx::Setting, &'static str)> {
    use renodx::Field;
    let (field, section) = match id {
        SettingId::HdrPeak => (Field::PeakNits, "Output"),
        SettingId::HdrPaperWhite => (Field::GameNits, "Output"),
        SettingId::HdrUiNits => (Field::UiNits, "Output"),
        SettingId::HdrTonemap => (Field::ToneMapper, "Tone Mapping"),
        SettingId::HdrGamut => (Field::GamutTarget, "Tone Mapping"),
        SettingId::HdrExposure => (Field::Exposure, "Color Grading"),
        SettingId::HdrHighlights => (Field::Highlights, "Color Grading"),
        SettingId::HdrShadows => (Field::Shadows, "Color Grading"),
        SettingId::HdrContrast => (Field::Contrast, "Color Grading"),
        SettingId::HdrSaturation => (Field::Saturation, "Color Grading"),
        SettingId::HdrBlowout => (Field::Blowout, "Color Grading"),
        SettingId::HdrFlare => (Field::Flare, "Color Grading"),
        SettingId::HdrSceneGrading => (Field::SceneGrading, "Color Grading"),
        SettingId::HdrScotopicShift => (Field::ScotopicShift, "Color Grading"),
        SettingId::HdrShadowContrast => (Field::ShadowContrast, "Local Exposure"),
        SettingId::HdrHighlightContrast => (Field::HighlightContrast, "Local Exposure"),
        SettingId::HdrDetailContrast => (Field::DetailContrast, "Local Exposure"),
        SettingId::HdrBloom => (Field::Bloom, "Effects"),
        SettingId::HdrLensFlares => (Field::LensFlares, "Effects"),
        SettingId::HdrDynamicGradient => (Field::DynamicGradient, "Effects"),
        SettingId::HdrVignette => (Field::Vignette, "Effects"),
        SettingId::HdrFilmGrain => (Field::FilmGrain, "Effects"),
        _ => return None,
    };
    renodx::SETTINGS.iter().find(|s| s.field == field).map(|s| (s, section))
}

/// Text for another module, kept for good.
fn text(s: &str) -> *const c_char {
    CString::new(s.replace('\0', " ")).expect("without NUL").into_raw()
}

fn own_text(setting: &renodx::Setting) -> String {
    match setting.field {
        renodx::Field::GamutTarget => "the display's".to_owned(),
        renodx::Field::Exposure => format!("{:.2}", setting.default),
        _ => format!("{:.0}", setting.default),
    }
}

/// The rows, by the number the add-on knows them by.
fn rows() -> &'static [(SettingId, Row)] {
    static ROWS: OnceLock<Vec<(SettingId, Row)>> = OnceLock::new();
    ROWS.get_or_init(|| {
        SettingId::ALL.into_iter().filter(|id| id.listed()).map(|id| {
            let spec = id.spec();
            let mod_row = renodx_of(id);
            let options: Vec<*const c_char> = spec.options.iter().map(|o| text(o)).collect();
            let mut about = Settings::defaults().blurb(id).iter().filter(|line| !line.is_empty()).copied().collect::<Vec<_>>().join("\n");
            if let Some(canon) = id.canon() {
                about.push_str(&format!("\n\nlmb.toml: [{}] {}", canon.section, canon.key));
            }
            let flag = |on: bool, bit: u32| if on { bit } else { 0 };
            let row = Row {
                label: text(spec.label),
                about: text(&about),
                section: text(mod_row.map_or("", |(_, section)| section)),
                options: Vec::leak(options).as_ptr(),
                own: text(&mod_row.map(|(s, _)| own_text(s)).unwrap_or_default()),
                flags: flag(spec.advanced, row::ADVANCED) | flag(id.is_raw(), row::RAW) | flag(mod_row.is_some(), row::RENODX)
                    | flag(id == SettingId::RawTweaks, row::RAW_SWITCH) | flag(id == SettingId::GraphicsPreset, row::PRESET)
                    | flag(id == SettingId::HdrPeak, row::KEEP),
                option_count: spec.options.len() as u16,
                default: spec.default,
                control: match spec.control { Control::Toggle => 0, Control::Choice => 1, Control::Slider => 2 },
                tab: spec.home.index() as u8,
                reserved: [0; 6],
            };
            (id, row)
        }).collect()
    })
}

/// The interface, if this program has the `version` asked for.
pub fn api(version: u32) -> Option<&'static Api> {
    static API: OnceLock<Api> = OnceLock::new();
    if version != VERSION {
        return None;
    }
    let api = API.get_or_init(|| {
        let described = rows();
        // The add-on takes the rows as one array.
        // SAFETY: a bitwise copy of plain pointers and numbers that are never freed.
        let flat: Vec<Row> = described.iter().map(|(_, r)| unsafe { std::ptr::read(r) }).collect();
        let tabs: Vec<*const c_char> = Tab::ALL.iter().map(|t| text(t.label())).collect();
        Api {
            version: VERSION,
            row_count: flat.len() as u32,
            rows: Vec::leak(flat).as_ptr(),
            tab_count: tabs.len() as u32,
            tabs: Vec::leak(tabs).as_ptr(),
            first_saved_preset: u32::from(value::PRESET_FIRST_SAVED),
            read,
            write,
            opened,
            text: copy_text,
        }
    });
    if !ASKED_FOR.swap(true, Ordering::AcqRel) {
        tracing::info!(rows = api.row_count, "settings panel: another module shows the settings");
    }
    Some(api)
}

unsafe extern "system" fn read(out: *mut Held, count: u32) -> u32 {
    WATCHED.store(true, Ordering::Release);
    let shown = lock(&SHOWN);
    if shown.held.is_empty() || out.is_null() {
        return 0;
    }
    let n = shown.held.len().min(count as usize);
    // SAFETY: the caller has room for `count` of them.
    unsafe { std::ptr::copy_nonoverlapping(shown.held.as_ptr(), out, n) };
    REVISION.load(Ordering::Acquire).max(1)
}

extern "system" fn write(row: u32, value: u32, save: u32) {
    let Some((id, _)) = rows().get(row as usize) else { return };
    let Ok(value) = u16::try_from(value) else { return };
    if usize::from(value) < id.spec().options.len() {
        queue(&mut lock(&WRITES), Write { id: *id, value, save: save != 0 });
    }
}

/// A slider being moved asks many times between two frames; only the last counts.
fn queue(writes: &mut Vec<Write>, next: Write) {
    match writes.last_mut().filter(|last| last.id == next.id) {
        Some(last) => *last = Write { save: last.save || next.save, ..next },
        None => writes.push(next),
    }
}

extern "system" fn opened(open: u32) {
    OPEN.store(open != 0, Ordering::Release);
    if open != 0 {
        OPENED.store(true, Ordering::Release);
        WATCHED.store(true, Ordering::Release);
        lock(&SHOWN).at = None;
    }
}

unsafe extern "system" fn copy_text(which: u32, out: *mut c_char, size: u32) -> u32 {
    let shown = lock(&SHOWN);
    let s = match Text::of(which) {
        Some(Text::Notice) => shown.notice.as_str(),
        Some(Text::RenoDx) => shown.renodx.as_str(),
        Some(Text::SavedPreset(i)) => shown.presets[i].as_str(),
        None => "",
    };
    if out.is_null() || size == 0 {
        return s.len() as u32;
    }
    // SAFETY: the caller has room for `size` bytes.
    let room = unsafe { std::slice::from_raw_parts_mut(out.cast::<u8>(), size as usize) };
    put(room, s);
    s.len() as u32
}

/// `s` in `room`, cut at a character, with a NUL.
fn put(room: &mut [u8], s: &str) {
    let mut n = s.len().min(room.len() - 1);
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    room[..n].copy_from_slice(&s.as_bytes()[..n]);
    room[n..].fill(0);
}

/// Does what the panel asked for and reads what the settings hold for it. Called at every frame hook;
/// one relaxed load where no panel is.
#[inline]
pub fn poll_present() {
    if ASKED_FOR.load(Ordering::Relaxed) {
        poll();
    }
}

fn poll() {
    let writes = std::mem::take(&mut *lock(&WRITES));
    let watched = WATCHED.swap(false, Ordering::AcqRel);
    let due = lock(&SHOWN).at.is_none_or(|at| at.elapsed() >= EVERY);
    if writes.is_empty() && !(watched && due) {
        return;
    }
    let mut host = OverlaySettings;
    let mut notice = None;
    for w in &writes {
        notice = Some(change(&mut host, *w));
    }
    // The file is read again when the panel opens; what changes while it is open is known here.
    let Some(settings) = held_now(OPENED.swap(false, Ordering::AcqRel)) else { return };
    if !writes.is_empty() {
        // The F10 menu keeps its own copy, for its restart banner and the statistics it draws.
        ingame::take_held(settings);
    }
    let pending = ingame::pending_restart();
    let held: Vec<Held> = rows().iter().map(|(id, _)| describe(&host, &settings, *id, pending.is_some_and(|p| p.contains(*id)))).collect();
    let presets = host.saved_preset_names().map(|name| name.map(|n| n.as_str().to_owned()).unwrap_or_default());
    let renodx = renodx::status();
    let mut shown = lock(&SHOWN);
    shown.held = held;
    shown.presets = presets;
    shown.renodx = renodx;
    if let Some(notice) = notice {
        shown.notice = notice;
    }
    shown.at = Some(Instant::now());
    drop(shown);
    REVISION.fetch_add(1, Ordering::AcqRel);
}

/// Empty, or what went wrong.
fn change(host: &mut dyn OverlayHost, w: Write) -> String {
    let label = w.id.spec().label;
    if host.fixed(w.id) {
        return format!("{label} is fixed for this run.");
    }
    if host.current(w.id) != Some(w.value) && host.apply_live_setting(w.id, w.value, host.timing(w.id)).is_err() {
        return format!("{label} was not changed.");
    }
    if w.save && host.persist_setting(w.id, w.value).is_err() {
        return format!("{label} was changed, but not saved.");
    }
    String::new()
}

fn describe(host: &dyn OverlayHost, settings: &Settings, id: SettingId, pending: bool) -> Held {
    let lock = host.lock_reason(id);
    let idle = row_disabled_reason(settings, id);
    let flag = |on: bool, bit: u8| if on { bit } else { 0 };
    let mut held = Held {
        value: settings.known(id).unwrap_or(CUSTOM),
        when: when_code(host.timing(id)),
        flags: flag(lock.is_some(), held::LOCKED) | flag(host.clamped(id), held::CLAMPED) | flag(pending, held::PENDING) | flag(idle.is_some(), held::IDLE),
        custom: [0; 32],
        reason: [0; 40],
    };
    if held.value == CUSTOM {
        put(&mut held.custom, host.custom_label(id).as_ref().map_or("Custom", |l| l.as_str()));
    }
    put(&mut held.reason, lock.map(|l| l.label()).or(idle).unwrap_or(""));
    held
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    fn read_text(p: *const c_char) -> &'static str {
        // SAFETY: made by `text`.
        unsafe { CStr::from_ptr(p) }.to_str().unwrap()
    }

    #[test]
    fn the_rows_are_the_menus() {
        let all = rows();
        assert_eq!(all.len(), SettingId::ALL.into_iter().filter(|id| id.listed()).count());
        for (id, r) in all {
            let spec = id.spec();
            assert_eq!(read_text(r.label), spec.label);
            assert!(read_text(r.about).starts_with(Settings::defaults().blurb(*id)[0]), "{id:?}");
            // SAFETY: `option_count` pointers.
            let options = unsafe { std::slice::from_raw_parts(r.options, usize::from(r.option_count)) };
            assert!(options.iter().map(|&o| read_text(o)).eq(spec.options.iter().copied()), "{id:?}");
            assert!(r.default < r.option_count);
            assert_eq!(read_text(r.section).is_empty(), r.flags & row::RENODX == 0, "{id:?}");
        }
        // The raw engine settings are always listed: there is no switch for them.
        assert_eq!(all.iter().filter(|(_, r)| r.flags & row::RAW_SWITCH != 0).count(), 0);
        assert_eq!(all.iter().filter(|(_, r)| r.flags & row::PRESET != 0).count(), 1);
    }

    #[test]
    fn every_setting_of_the_mod_has_its_row() {
        let mut fields: Vec<u8> = rows().iter().filter_map(|(id, _)| renodx_of(*id)).map(|(s, _)| s.field as u8).collect();
        fields.sort_unstable();
        let mut all: Vec<u8> = renodx::SETTINGS.iter().map(|s| s.field as u8).collect();
        all.sort_unstable();
        assert_eq!(fields, all);
    }

    #[test]
    fn the_layout_is_the_one_in_the_addons_header() {
        assert_eq!((size_of::<Row>(), align_of::<Row>()), (56, 8));
        assert_eq!((size_of::<Held>(), align_of::<Held>()), (76, 2));
        assert_eq!(size_of::<Api>(), 64);
        let header = include_str!("../../../../addon/src/larp_panel.h");
        for line in [
            "static_assert(sizeof(LarpRow) == 56)", "static_assert(sizeof(LarpHeld) == 76)", "static_assert(sizeof(LarpPanelApi) == 64)",
            "LARP_PANEL_VERSION = 1", "LARP_ROW_ADVANCED = 1", "LARP_ROW_RAW = 2", "LARP_ROW_RENODX = 4", "LARP_ROW_RAW_SWITCH = 8",
            "LARP_ROW_PRESET = 16", "LARP_ROW_KEEP = 32", "LARP_HELD_LOCKED = 1", "LARP_HELD_CLAMPED = 2", "LARP_HELD_PENDING = 4", "LARP_HELD_IDLE = 8",
            "LARP_CUSTOM = 0xFFFF",
        ] {
            assert!(header.contains(line), "{line}");
        }
        assert!(api(VERSION + 1).is_none());
        assert_eq!(api(VERSION).unwrap().row_count as usize, rows().len());
    }

    #[test]
    fn a_moved_slider_leaves_one_write() {
        let mut q = Vec::new();
        for value in 3..9 {
            queue(&mut q, Write { id: SettingId::HdrExposure, value, save: false });
        }
        queue(&mut q, Write { id: SettingId::HdrExposure, value: 9, save: true });
        queue(&mut q, Write { id: SettingId::HdrExposure, value: 10, save: false });
        assert_eq!(q, [Write { id: SettingId::HdrExposure, value: 10, save: true }]);
        queue(&mut q, Write { id: SettingId::HdrBloom, value: 1, save: false });
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn text_is_cut_at_a_character() {
        let mut room = [7u8; 6];
        put(&mut room, "ab×cd×");
        assert_eq!(&room, "ab×c\0".as_bytes());
        put(&mut room, "abcd×");
        assert_eq!(&room, b"abcd\0\0");
    }
}
