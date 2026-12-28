//! Streamed textures kept a while after they were last asked for.
//!
//! What wants a texture asks for it in every frame, and the title keeps a record of each request (two maps at
//! title+0x7129070 and +0x7129080). Every frame adds its milliseconds to a record's age, at most 33, a new request sets
//! it back to 0, and at the record's limit the record goes and the texture falls to its coarsest level. The limit comes
//! from the view that asked (its +0x38): 500 ms for the player's own views, 4,500 for one of the others.
//!
//! One of the player's views (the third) asks for other things in each frame, 13 to 590 of them with the camera quite
//! still. What it names every second or so ran out in between: measured in play, 595 textures went from three or four
//! levels to one and back again and again in 25 seconds in front of a standing picture, and it showed as walls and
//! signs that pulse.
//!
//! Here a record lives at least [`HELD`] after its last request. Where the title's own limit is longer it stands. While
//! the streaming pool is nearly full, the layer is giving detail away for memory
//! (`larp_gpu::cardmem::outputdetail`) or places run short (`texture_places`), the title's limit counts again, so that
//! what is not asked for makes room first.
//!
//! `LARP_TEXTURE_HOLD_MS=0` leaves the title's limits; a number is the time in milliseconds.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// `cmp cx, dx ; setae al ; ret`: whether an age has reached its limit. One caller, the title's ageing of the records
/// (title+0x4e463f0), which reads `al` alone.
const ENDED: (usize, [u8; 7]) = (0x04E4_67D0, [0x66, 0x39, 0xD1, 0x0F, 0x93, 0xC0, 0xC3]);
/// The call of it: `movzx ecx, word ptr [r14+14h] ; movzx edx, word ptr [r14+16h] ; call`.
const CALL: (usize, [u8; 15]) =
    (0x04E4_64D5, [0x41, 0x0F, 0xB7, 0x4E, 0x14, 0x41, 0x0F, 0xB7, 0x56, 0x16, 0xE8, 0xEC, 0x02, 0x00, 0x00]);
/// The bytes the title counts as used in its streaming pool, and the pool's budget.
const USED: usize = 0x098D_26D8;
const BUDGET: usize = 0x09C3_E060;

/// Milliseconds a record lives after its last request.
const HELD: u16 = 10_000;
/// The most that can be asked for: an age stops at 65,535.
const MOST: u16 = 60_000;

/// The image's base and the time held.
static IN_USE: OnceLock<(usize, u16)> = OnceLock::new();

/// The time `LARP_TEXTURE_HOLD_MS` asks for; `None` leaves the title's limits.
fn asked(value: Option<&str>) -> Option<u16> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => None,
        Some(v) => Some(v.parse::<u64>().map_or(HELD, |ms| ms.min(u64::from(MOST)) as u16)),
        None => Some(HELD),
    }
}

/// Whether the pool still has an eighth of itself free.
fn room(used: u64, budget: u64) -> bool {
    budget != 0 && used <= budget - budget / 8
}

/// The limit to go by where the title has `titles`.
fn limit(titles: u16, held: u16, room: bool) -> u16 {
    if room { titles.max(held) } else { titles }
}

extern "system" fn ended(age: u16, titles: u16) -> bool {
    let Some(&(base, held)) = IN_USE.get() else { return age >= titles };
    // Young by the title's own limit: nothing else to read.
    if age < titles {
        return false;
    }
    // SAFETY: two aligned eight-byte numbers of the title in its mapped image, known for this build; the title writes
    // them on other threads.
    let [used, budget] = [USED, BUDGET].map(|at| unsafe { &*((base + at) as *const AtomicU64) }.load(Relaxed));
    let ample = room(used, budget) && !larp_gpu::cardmem::outputdetail::giving_way() && !crate::texture_places::tight();
    age >= limit(titles, held, ample)
}

/// Puts [`ended`] in place of the title's comparison in the image at `base`, if it is the build it is known for. Call
/// before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    let Some(held) = asked(std::env::var("LARP_TEXTURE_HOLD_MS").ok().as_deref()) else {
        tracing::info!("textures: held as long as the title does (LARP_TEXTURE_HOLD_MS=0)");
        return;
    };
    // SAFETY: the image of this build is mapped at `base`; the stretch's bytes are read.
    let call = || unsafe { std::slice::from_raw_parts((base + CALL.0) as *const u8, CALL.1.len()) } == CALL.1;
    if !blake3_hex.eq_ignore_ascii_case(BUILD) || !call() {
        tracing::warn!("textures: no place known in this build for how long they are held; it stays the title's");
        return;
    }
    if IN_USE.set((base, held)).is_err() {
        return;
    }
    // SAFETY: a function of seven bytes in this exact image, compared by the call; the replacement has its signature
    // and does all its one caller relies on; no title code runs yet.
    match unsafe { larp_loader::replace(base + ENDED.0, &ENDED.1, ended as *const () as usize) } {
        Ok(()) => tracing::info!(held_ms = held, "textures: held after they were last asked for (LARP_TEXTURE_HOLD_MS)"),
        Err(e) => tracing::warn!("textures: how long they are held not changed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call_goes_to_the_comparison() {
        let end = CALL.1.len();
        let to = (CALL.0 + end).wrapping_add_signed(i32::from_le_bytes(CALL.1[end - 4..].try_into().unwrap()) as isize);
        assert_eq!(to, ENDED.0);
    }

    #[test]
    fn a_record_lives_for_the_longer_limit_while_there_is_room() {
        assert_eq!(limit(500, HELD, true), HELD);
        assert_eq!(limit(4500, 2000, true), 4500);
        assert_eq!(limit(500, HELD, false), 500);
        // Nothing installed: the title's comparison.
        assert!(!ended(499, 500) && ended(500, 500) && ended(501, 500));
    }

    #[test]
    fn the_pool_has_room_until_seven_eighths_and_none_without_a_budget() {
        let budget = 16 << 30;
        assert!(room(0, budget) && room(14 << 30, budget));
        assert!(!room((14 << 30) + 1, budget) && !room(budget, budget) && !room(0, 0));
    }

    #[test]
    fn the_time_is_ten_seconds_unless_a_number_or_off_is_asked_for() {
        assert_eq!(asked(None), Some(HELD));
        assert_eq!(asked(Some("yes")), Some(HELD));
        assert_eq!(asked(Some(" 30000 ")), Some(30_000));
        assert_eq!(asked(Some("9999999")), Some(MOST));
        for off in ["0", "off", "False", "no"] {
            assert_eq!(asked(Some(off)), None, "{off}");
        }
    }
}
