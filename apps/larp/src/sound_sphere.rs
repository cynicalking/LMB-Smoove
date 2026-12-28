//! The title's own 3D sound where Windows places sound around the listener (DTS Headphone:X, Dolby Atmos,
//! Windows Sonic).
//!
//! The title sends its sound to Windows' spatial interface as fixed speakers, never as objects that move
//! (title+0x1e7f580 asks for none). How many it mixes for goes by the channels Windows mixes for the device:
//! 2 is stereo, 6 is 5.1, all else 7.1.4. Headphones have 2, also with a spatial format switched on, so that
//! format gets plain stereo to work with. The title has one layout more, its number 12: sixteen speakers all
//! around, four above, four below and one behind, which its pan, its mixer and its stream know to the end. Only
//! its Mono setting asks for that one, when it is switched off again (title+0x25af970), and then the function
//! that opens the stream goes by the channels once more and writes stereo over it.
//!
//! So where that function hands over its choice, stereo becomes the sixteen, if the device it opens offers
//! moving objects (it does so only with a spatial format on) and Mono is off. Everything else stays.
//!
//! The title also notes whether the device has seven channels or more, and by that takes its mix for 3D sound or
//! the one for stereo (title+0x583b500, title+0x583b640): other volumes by direction, front -6 dB and behind
//! about -4 where stereo has -1.5 all around, and another mix of groups of sounds. With the sixteen on a device
//! of two channels it took the stereo ones. So while ours is open, the function that tells says yes.
//!
//! `LARP_SOUND_SPHERE=off` leaves the title's choice; `7.1.4` takes that layout instead of the sixteen.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The call that hands over the layout for the stream being opened, and the function it calls.
const CALL: (usize, [u8; 5]) = (0x01E7_F7BF, [0xE8, 0xFC, 0xF7, 0x52, 0x02]);
const SET_LAYOUT: (usize, [u8; 2]) = (0x043A_EFC0, [0x39, 0x0D]);
/// The title's Mono setting: a byte, 1 when it is on.
const MONO: usize = 0x09AE_A534;

/// `surround(mixer) -> bool`: whether the device has seven channels or more and the stream is open. Its two
/// instructions, `mov al, [rcx+0x3dcf0]; and al, [rcx+0x3dd84]`; only the first is displaced.
const SURROUND: (usize, [u8; 13]) =
    (0x01B0_8420, [0x8A, 0x81, 0xF0, 0xDC, 0x03, 0x00, 0x22, 0x81, 0x84, 0xDD, 0x03, 0x00, 0xC3]);
const SURROUND_DISPLACED: usize = 6;
/// In the mixer: whether the stream is open.
const OPEN_AT: usize = 0x3_DD84;

const STEREO: u32 = 0;
const SURROUND_WITH_HEIGHT: u32 = 10;
const SPHERE: u32 = 12;

/// The image's base and the layout in place of stereo.
static IN_USE: OnceLock<(usize, u32)> = OnceLock::new();
/// Whether the stream was last opened with ours.
static OURS_OPEN: AtomicBool = AtomicBool::new(false);
static SURROUND_ORIGINAL: AtomicUsize = AtomicUsize::new(0);

/// The layout `LARP_SOUND_SPHERE` asks for; `None` leaves the title's.
fn asked(value: Option<&str>) -> Option<u32> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => None,
        Some("7.1.4") => Some(SURROUND_WITH_HEIGHT),
        _ => Some(SPHERE),
    }
}

/// The layout to open the stream with: `ours` for stereo on a device with `objects` moving objects to offer.
fn choose(titles: u32, ours: u32, objects: u32, mono: bool) -> u32 {
    if titles == STEREO && objects > 0 && !mono { ours } else { titles }
}

unsafe extern "system" fn set_layout(layout: u32) {
    let Some(&(base, ours)) = IN_USE.get() else { return };
    // SAFETY: the title's setting in its mapped image, a byte, read as it reads it.
    let mono = unsafe { ((base + MONO) as *const u8).read_volatile() } != 0;
    let objects = larp_hle::modules::audio::spatial_objects_offered();
    let chosen = choose(layout, ours, objects, mono);
    OURS_OPEN.store(chosen != layout, Ordering::Release);
    if chosen != layout {
        tracing::info!(chosen, objects, "sound: the device has a spatial format on: the title mixes for speakers all around instead of stereo (LARP_SOUND_SPHERE=off: stereo)");
    } else {
        tracing::info!(layout, objects, mono, "sound: the title's own choice of speakers stays");
    }
    // SAFETY: the function the title calls here, with its one argument; one of the title's own layouts.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u32)>(base + SET_LAYOUT.0)(chosen) }
}

/// Whether the title is to mix for 3D sound: as it says itself, or as soon as the stream is open with ours.
fn is_surround(titles: u8, ours: bool, open: u8) -> u8 {
    if titles == 0 && ours { open } else { titles }
}

/// In place of the title's `surround`.
///
/// # Safety
/// Called with the title function's argument, its mixer.
unsafe extern "system" fn surround(mixer: *const u8) -> u8 {
    // SAFETY: the function as it was, with its caller's argument; the second byte is one it reads itself.
    unsafe {
        let titles = std::mem::transmute::<usize, unsafe extern "system" fn(*const u8) -> u8>(
            SURROUND_ORIGINAL.load(Ordering::Acquire),
        )(mixer);
        is_surround(titles, OURS_OPEN.load(Ordering::Acquire), mixer.add(OPEN_AT).read_volatile())
    }
}

/// Changes the call in the image at `base`, if it is the build it is known for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    let Some(ours) = asked(std::env::var("LARP_SOUND_SPHERE").ok().as_deref()) else {
        tracing::info!("sound: the title's own choice of speakers (LARP_SOUND_SPHERE=off)");
        return;
    };
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD) || !is(CALL.0, &CALL.1) || !is(SET_LAYOUT.0, &SET_LAYOUT.1) {
        tracing::warn!("sound: no place known in this build for the choice of speakers; it stays the title's");
        return;
    }
    if IN_USE.set((base, ours)).is_err() {
        return;
    }
    // SAFETY: a direct call in this exact image, compared above; the hook has the function's signature and calls
    // it; no title code runs yet.
    match unsafe { larp_loader::call_site(base + CALL.0, &CALL.1, set_layout as *const () as usize) } {
        Ok(()) => tracing::info!(ours, "sound: speakers all around where a spatial format is on (LARP_SOUND_SPHERE=off leaves it out)"),
        Err(e) => return tracing::warn!("sound: the choice of speakers not changed: {e}"),
    }
    if !is(SURROUND.0, &SURROUND.1) {
        return tracing::warn!("sound: the title keeps its mix for stereo: other code where it asks for surround");
    }
    // SAFETY: the start of a function of this exact image, compared above, whose first instruction is whole and
    // no branch's target; the hook has its signature; no title code runs yet.
    match unsafe {
        larp_loader::detour(base + SURROUND.0, &SURROUND.1[..SURROUND_DISPLACED], &[], surround as *const () as usize, &SURROUND_ORIGINAL)
    } {
        Ok(()) => tracing::info!("sound: with them the title takes its mix for 3D sound, not the one for stereo"),
        Err(e) => tracing::warn!("sound: the title keeps its mix for stereo: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_becomes_the_sphere_only_with_a_spatial_format_and_without_mono() {
        assert_eq!(choose(STEREO, SPHERE, 128, false), SPHERE);
        assert_eq!(choose(STEREO, SPHERE, 0, false), STEREO);
        assert_eq!(choose(STEREO, SPHERE, 128, true), STEREO);
        for titles in [3, SURROUND_WITH_HEIGHT, SPHERE] {
            assert_eq!(choose(titles, SPHERE, 128, false), titles);
        }
        assert_eq!(choose(STEREO, SURROUND_WITH_HEIGHT, 16, false), SURROUND_WITH_HEIGHT);
    }

    #[test]
    fn the_mix_is_the_one_for_3d_sound_while_ours_is_open() {
        assert_eq!(is_surround(0, true, 1), 1);
        assert_eq!(is_surround(0, true, 0), 0);
        assert_eq!(is_surround(0, false, 1), 0);
        assert_eq!(is_surround(1, false, 1), 1);
        let at = |i: usize| u32::from_le_bytes(SURROUND.1[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!((at(2), at(8)), (0x3_DCF0, OPEN_AT));
    }

    #[test]
    fn the_switch_is_on_unless_it_says_otherwise() {
        assert_eq!([None, Some("on"), Some("1"), Some("")].map(asked), [Some(SPHERE); 4]);
        assert_eq!([Some("off"), Some(" OFF "), Some("0"), Some("no")].map(asked), [None; 4]);
        assert_eq!(asked(Some("7.1.4")), Some(SURROUND_WITH_HEIGHT));
    }

    #[test]
    fn the_call_goes_to_the_function_that_takes_the_layout() {
        let rel = i32::from_le_bytes(CALL.1[1..].try_into().unwrap());
        assert_eq!((CALL.0 + 5).wrapping_add_signed(rel as isize), SET_LAYOUT.0);
    }
}
