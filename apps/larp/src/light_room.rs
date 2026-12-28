//! Room in the title's list of a frame's local lights, which holds 384.
//!
//! The title first takes lights that are added directly, then those that wait in a list of their own
//! (title+0x25f6020), in no order of distance, and stops when the list is full. Every light added directly
//! beyond the room therefore keeps one of the title's waiting lights out, another one each frame (its
//! worker threads fill the waiting list in blocks): in a bright street at night the lamps of
//! [`crate::weather`]'s `globes`, up to 850 m away, took 52 places and some thirty lights 20 to 60 m from
//! the camera went dark for single frames, all the time.
//!
//! Here the waiting lights past the room are left out by their rank, the farthest first, so the same ones
//! stay; and the lamps get what the title's own lights leave ([`lamps`]).
//!
//! `LARP_LIGHT_ROOM=0` leaves both out.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::{Acquire, Relaxed, Release}};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// `push rsi; push rdi; push rbx; sub rsp, 0x20` of the function that adds the waiting lights.
const ADD_WAITING: usize = 0x025F_6020;
const ADD_WAITING_ENTRY: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20];
/// How many lights the frame's list has.
const COUNT: usize = 0x088C_D814;
const PLACES: usize = 384;
/// The waiting lights: how many entries, the entries, and the table of their ranks (8 bytes each, the rank
/// a float at 4: the squared distance less the squared reach).
const WAITING_LEN: usize = 0x0765_B054;
const WAITING: usize = 0x0765_B058;
const RANKS: usize = 0x0765_A6F8;
const ENTRY: usize = 0x3E0;
/// An entry's place in the table of ranks, which the title has sorted; it passes over one with [`NONE`].
/// The title empties all entries and fills them anew each frame (+0x55560d0, +0x50b2770).
const RANK_AT: usize = 0x3D0;
const NONE: u32 = u32::MAX;

static BASE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// Places the title's own lights left in the last frame, and the lamps added since.
static LEFT: AtomicU32 = AtomicU32::new(PLACES as u32);
static LAMPS: AtomicU32 = AtomicU32::new(0);

/// Moves the entries past the nearest `room` to the end of `waiting` (rank, place among the ranks, entry)
/// and gives them.
fn past(waiting: &mut [(f32, u32, u16)], room: usize) -> &[(f32, u32, u16)] {
    if waiting.len() <= room {
        return &[];
    }
    // (In the title's own order where the ranks are the same; the entry says nothing, its threads differ.)
    waiting.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    &waiting[room..]
}

/// How many lamps to show, following what is left without a jump.
#[derive(Default)]
struct Share(Option<f32>);

impl Share {
    /// Places kept free, for the lights that come and go from one frame to the next.
    const SPARE: f32 = 12.0;
    /// Lamps over which the last ones fade.
    const FADE: f32 = 6.0;

    /// (No more than the lamps there are, or a street that fills up would be reached seconds late.)
    fn step(&mut self, left: u32, lamps: usize) -> f32 {
        let aim = (left as f32 - Self::SPARE).clamp(0.0, lamps as f32 + Self::FADE);
        let now = self.0.map_or(aim, |v| aim.clamp(v - 2.0, v + 0.5));
        self.0 = Some(now);
        now
    }

    /// The part of its light the lamp with `nearer` lamps before it gives.
    fn gain(share: f32, nearer: usize) -> f32 {
        let u = ((share - nearer as f32) / Self::FADE).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    }
}

/// For the `n` lamps of this frame, nearest first: each one's part of its light.
pub(crate) fn lamps(n: usize) -> impl Fn(usize) -> f32 {
    static SHARE: Mutex<Share> = Mutex::new(Share(None));
    let on = ORIGINAL.load(Acquire) != 0;
    let share = SHARE.lock().unwrap_or_else(|e| e.into_inner()).step(LEFT.load(Relaxed), n);
    move |nearer| if on { Share::gain(share, nearer) } else { 1.0 }
}

/// Tells how many lamps this frame has.
pub(crate) fn added(lamps: u32) {
    LAMPS.store(lamps, Relaxed);
}

unsafe fn get<T: Copy>(at: usize) -> T {
    // SAFETY: the caller's, for a readable place.
    unsafe { (at as *const T).read_unaligned() }
}

/// In place of the title's function that adds the waiting lights.
///
/// # Safety
/// Called by the title only, where it calls its own.
unsafe extern "system" fn add_waiting() {
    let base = BASE.load(Relaxed);
    // SAFETY: the build was checked by its hash; the entries are this call's to read, as the title's
    // function does next, and a rank place of `NONE` is one it passes over.
    unsafe {
        let taken = get::<u32>(base + COUNT) as usize;
        let n = (get::<u32>(base + WAITING_LEN) as usize).min(PLACES);
        let (list, ranks) = (get::<usize>(base + WAITING), get::<usize>(base + RANKS));
        if list != 0 && ranks != 0 && taken <= PLACES {
            let mut waiting = [(0.0f32, 0u32, 0u16); PLACES];
            let mut found = 0;
            for i in 0..n {
                let at = get::<u32>(list + i * ENTRY + RANK_AT);
                if at != NONE {
                    waiting[found] = (get::<f32>(ranks + 8 * at as usize + 4), at, i as u16);
                    found += 1;
                }
            }
            let out = past(&mut waiting[..found], PLACES - taken);
            for &(_, _, i) in out {
                ((list + usize::from(i) * ENTRY + RANK_AT) as *mut u32).write_unaligned(NONE);
            }
            if !out.is_empty() {
                static SAID: AtomicBool = AtomicBool::new(false);
                if !SAID.swap(true, Relaxed) {
                    tracing::info!(
                        taken, waiting = found, left_out = out.len(),
                        "lights: the frame's list is full; the farthest of the title's stay out (said once)"
                    );
                }
            }
            let own = taken.saturating_sub(LAMPS.load(Relaxed) as usize) + found;
            LEFT.store(PLACES.saturating_sub(own) as u32, Relaxed);
        }
        std::mem::transmute::<usize, unsafe extern "system" fn()>(ORIGINAL.load(Acquire))();
    }
}

/// Puts [`add_waiting`] in place in the image at `base`, if it is the build it was written for. Call before
/// the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    if std::env::var("LARP_LIGHT_ROOM").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")) {
        tracing::info!("lights: a full list is the title's to fill (LARP_LIGHT_ROOM=0)");
        return;
    }
    if !blake3_hex.eq_ignore_ascii_case(BUILD) {
        tracing::warn!("lights: no place known in this build for the frame's list; it stays the title's to fill");
        return;
    }
    BASE.store(base, Release);
    // SAFETY: the function's first four instructions in this exact image (compared by `detour`), none a
    // branch or RIP-relative; the hook has its signature; no title code runs yet.
    match unsafe {
        larp_loader::detour(base + ADD_WAITING, &ADD_WAITING_ENTRY, &[], add_waiting as *const () as usize, &ORIGINAL)
    } {
        Ok(()) => tracing::info!("lights: the title's own come first in the frame's list (LARP_LIGHT_ROOM=0 leaves it out)"),
        Err(e) => tracing::warn!("lights: the frame's list stays the title's to fill: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{PLACES, Share, past};

    #[test]
    fn the_farthest_stay_out_and_always_the_same_ones() {
        // By rank in the title's table (some the same), spread over the entries by its threads.
        let lights: Vec<(f32, u32, u16)> = (0..384u32).map(|i| ((i / 2) as f32, i, (i * 151 % 384) as u16)).collect();
        let mut a = lights.clone();
        let mut out: Vec<u32> = past(&mut a, 332).iter().map(|l| l.1).collect();
        assert_eq!(out.len(), 52);
        assert!(out.iter().all(|&at| at >= 332), "the farthest: {out:?}");
        // The next frame has them in other entries and another order.
        let mut b: Vec<_> = lights.iter().rev().map(|&(r, at, i)| (r, at, 383 - i)).collect();
        let mut again: Vec<u32> = past(&mut b, 332).iter().map(|l| l.1).collect();
        out.sort_unstable();
        again.sort_unstable();
        assert_eq!(out, again);
        assert!(past(&mut lights.clone(), PLACES).is_empty());
        assert_eq!(past(&mut lights.clone(), 0).len(), 384);
    }

    #[test]
    fn the_lamps_take_only_what_is_left_and_fade() {
        let mut share = Share::default();
        let all = share.step(384, 53);
        assert!((0..53).all(|n| Share::gain(all, n) == 1.0), "room for all: as they were");
        // The street fills up: none jumps, and in the end none is left.
        let mut before: Vec<f32> = vec![1.0; 53];
        for _ in 0..30 {
            let now = share.step(0, 53);
            for (n, was) in before.iter_mut().enumerate() {
                let g = Share::gain(now, n);
                assert!(*was - g < 0.5, "lamp {n}: {was} to {g}");
                *was = g;
            }
        }
        assert!(before.iter().all(|&g| g == 0.0));
        // The nearest come back first.
        for _ in 0..40 {
            share.step(60, 53);
        }
        let now = share.step(60, 53);
        assert!(Share::gain(now, 0) > Share::gain(now, 18) && Share::gain(now, 30) == 0.0);
    }
}
