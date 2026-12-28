//! Places enough for the textures asked for, and a brake before they run out.
//!
//! What asks for a texture takes places from three pools of the title's: one for the request, one for the texture it
//! names, one for each level of it that is wanted (the pointers in [`POOLS`]). Where one has none left the title stops
//! itself, exception 0x80000003 (title+0x3e42a8d, +0x3e425da and +0x3e42d40). Asking from farther (`texture_ask`) and
//! holding for longer (`texture_hold`) emptied the second in two minutes of play.
//!
//! Each is made once, as large as the title's config says for its hash. The first two name their places by 16 bits with
//! 0xfffe for none, the third by 18, and all who name one go by the pool's own address. The queue and the list that
//! new requests go through are made as long as the first pool (title+0x5b13a4b, +0x5b13a6c), so they grow with it. Here
//! the first two get [`PLACES`] and the third four times what it had.
//!
//! What still comes near the end, or near the memory Windows can hand out, is held back ([`tight`]): from three
//! quarters of any of them in use on, or with under 6 GB of commit left, textures are held as long as the title holds
//! them and roads and buildings ask from no farther than at 3840x2160, until there has been room again.
//!
//! `LARP_TEXTURE_PLACES=0` leaves the title's counts; a number is that of the first two, never under the title's. The
//! brake stays.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The title's lookup of the count its config has for a pool, `(table, buckets, hash, default)`.
const LOOKUP: usize = 0x050C_EF40;
/// `mov r8d, <hash> ; mov r9d, 1` starts twelve of these bytes; between them and the call the table is fetched.
const TO_THE_CALL: usize = 0x13;

/// A pool: where its count is looked up and the call's bytes, its hash, the title's pointer to it, the size of a place,
/// and the most places its names can tell apart.
struct Pool {
    call: (usize, [u8; 5]),
    hash: u32,
    at: usize,
    place: u32,
    most: u32,
    what: &'static str,
}

const POOLS: [Pool; 3] = [
    Pool { call: (0x05B1_3B20, [0xE8, 0x1B, 0xB4, 0x5B, 0xFF]), hash: 0x7DBA_9E3A, at: 0x098C_C208, place: 16, most: 65_533, what: "requests" },
    Pool { call: (0x05DC_1020, [0xE8, 0x1B, 0xDF, 0x30, 0xFF]), hash: 0xFD0C_01EF, at: 0x098D_26A0, place: 16, most: 65_533, what: "textures" },
    Pool { call: (0x01D4_B890, [0xE8, 0xAB, 0x36, 0x38, 0x03]), hash: 0x77E9_2DFA, at: 0x098C_C210, place: 48, most: 200_000, what: "levels" },
];
/// In a pool the size of a place, their count and how many are in use.
const SIZE_AT: usize = 0x8;
const COUNT_AT: usize = 0xC;
const IN_USE_AT: usize = 0x10;

/// The places made in the first two, and how many times as many as the title's in the third.
const PLACES: u32 = 65_000;
const LEVELS_TIMES: u32 = 4;
/// Commit left under which it is tight, and over which it is not any more.
const COMMIT_SHORT: u64 = 6 << 30;
const COMMIT_ROOM: u64 = 8 << 30;
/// Milliseconds between two looks.
const LOOK_EVERY: u64 = 100;
/// Looks between two lines on how full the pools are: a minute.
const TELL_EVERY: u32 = 600;

static BASE: AtomicUsize = AtomicUsize::new(0);
static ASKED: AtomicU32 = AtomicU32::new(0);
static TIGHT: AtomicBool = AtomicBool::new(false);
static NEXT_LOOK: AtomicU64 = AtomicU64::new(0);
static TOLD: AtomicU32 = AtomicU32::new(0);
static LOOKS: AtomicU32 = AtomicU32::new(0);
static PEAK: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];

/// The count `LARP_TEXTURE_PLACES` asks for; 0 leaves the title's.
fn asked(value: Option<&str>) -> u32 {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => 0,
        Some(v) => v.parse::<u64>().map_or(PLACES, |n| n.min(u64::from(u32::MAX)) as u32),
        None => PLACES,
    }
}

/// The count to make `pool` with: never fewer than the title's, never more than its names can tell apart.
fn places(pool: &Pool, titles: u32, asked: u32) -> u32 {
    let wanted = match (asked, pool.place) {
        (0, _) => titles,
        (_, 48) => titles.saturating_mul(LEVELS_TIMES),
        _ => asked,
    };
    titles.max(wanted.min(pool.most))
}

extern "system" fn counted(table: usize, buckets: u32, hash: u32, default: u32) -> u32 {
    // SAFETY: the title's lookup, in this image since `install`, with the arguments of its call.
    let lookup: extern "system" fn(usize, u32, u32, u32) -> u32 = unsafe { std::mem::transmute(BASE.load(Relaxed) + LOOKUP) };
    let titles = lookup(table, buckets, hash, default);
    let Some(pool) = POOLS.iter().find(|p| p.hash == hash) else { return titles };
    let made = places(pool, titles, ASKED.load(Relaxed));
    tracing::info!(titles, made, "textures: places for {} (LARP_TEXTURE_PLACES)", pool.what);
    made
}

/// Whether it is tight, `was` being the last answer: three quarters in use, or little commit; over again at five
/// eighths, with some gigabytes more of commit.
fn judge(was: bool, in_use: u32, count: u32, commit: u64) -> bool {
    let (in_use, count) = (u64::from(in_use), u64::from(count));
    if was {
        in_use * 8 > count * 5 || commit < COMMIT_ROOM
    } else {
        in_use * 4 >= count * 3 && count != 0 || commit < COMMIT_SHORT
    }
}

/// The places in use and the count of each pool; `None` before all are made.
fn pools() -> Option<[(u32, u32); 3]> {
    let base = BASE.load(Relaxed);
    if base == 0 {
        return None;
    }
    let mut found = [(0, 0); 3];
    for (pool, found) in POOLS.iter().zip(&mut found) {
        // SAFETY: the title's pointer in its mapped image, known for this build.
        let at = unsafe { ((base + pool.at) as *const usize).read_volatile() };
        if at == 0 {
            return None;
        }
        // SAFETY: the pool the title made, kept until it ends; its count of those in use changes on other threads.
        let read = |field: usize| unsafe { ((at + field) as *const u32).read_volatile() };
        if read(SIZE_AT) != pool.place {
            return None;
        }
        *found = (read(IN_USE_AT), read(COUNT_AT));
    }
    Some(found)
}

/// Whether textures are to be asked for and held as the title does it. Looks again every [`LOOK_EVERY`] ms, and sets
/// `texture_ask`'s number when the answer changes.
pub fn tight() -> bool {
    static START: OnceLock<Instant> = OnceLock::new();
    let now = START.get_or_init(Instant::now).elapsed().as_millis() as u64;
    let due = NEXT_LOOK.load(Relaxed);
    if now < due || NEXT_LOOK.compare_exchange(due, now + LOOK_EVERY, Relaxed, Relaxed).is_err() {
        return TIGHT.load(Relaxed);
    }
    let Some(pools) = pools() else { return TIGHT.load(Relaxed) };
    let commit = larp_gpu::pager::available_system_memory().map_or(u64::MAX, |(_, commit)| commit);
    let was = TIGHT.load(Relaxed);
    let is = pools.iter().any(|&(in_use, count)| judge(was, in_use, count, commit));
    for (peak, (in_use, _)) in PEAK.iter().zip(pools) {
        peak.fetch_max(in_use, Relaxed);
    }
    if is != was {
        TIGHT.store(is, Relaxed);
        crate::texture_ask::hold_back(is);
        if TOLD.fetch_add(1, Relaxed) < 40 {
            tracing::info!(tight = is, ?pools, commit_mb = commit >> 20, "textures: asked for and held as the title does it while it is tight");
        }
    }
    let tell = LOOKS.fetch_add(1, Relaxed) % TELL_EVERY == 0;
    crate::object_room::look(tell);
    if tell {
        let peak = PEAK.each_ref().map(|p| p.load(Relaxed));
        tracing::info!(?pools, ?peak, commit_mb = commit >> 20, tight = is, "textures: places in use of all, for requests, textures and levels");
    }
    is
}

/// Gives the pools of the image at `base` more places, if it is the build it is known for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    let known = |p: &Pool| is(p.call.0, &p.call.1) && is(p.call.0 - TO_THE_CALL, &asks_for(p.hash));
    if !blake3_hex.eq_ignore_ascii_case(BUILD) || !POOLS.iter().all(known) {
        tracing::warn!("textures: the pools of places are not known in this build; they stay the title's");
        return;
    }
    BASE.store(base, Relaxed);
    ASKED.store(asked(std::env::var("LARP_TEXTURE_PLACES").ok().as_deref()), Relaxed);
    for pool in &POOLS {
        // SAFETY: a direct call in this exact image, compared above; the hook has the function's signature and calls
        // it; no title code runs yet.
        if let Err(e) = unsafe { larp_loader::call_site(base + pool.call.0, &pool.call.1, counted as *const () as usize) } {
            tracing::warn!("textures: the places for {} not changed: {e}", pool.what);
        }
    }
}

/// `mov r8d, <hash> ; mov r9d, 1`.
fn asks_for(hash: u32) -> [u8; 12] {
    let h = hash.to_le_bytes();
    [0x41, 0xB8, h[0], h[1], h[2], h[3], 0x41, 0xB9, 0x01, 0x00, 0x00, 0x00]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_call_goes_to_the_lookup() {
        for pool in &POOLS {
            let far = i32::from_le_bytes(pool.call.1[1..].try_into().unwrap()) as isize;
            assert_eq!((pool.call.0 + 5).wrapping_add_signed(far), LOOKUP, "{}", pool.what);
        }
        assert_eq!(asks_for(0x7DBA_9E3A)[..6], [0x41, 0xB8, 0x3A, 0x9E, 0xBA, 0x7D]);
    }

    #[test]
    fn a_count_never_shrinks_and_stays_under_the_mark_for_none() {
        let [requests, textures, levels] = &POOLS;
        for pool in [requests, textures] {
            assert_eq!((places(pool, 20_000, PLACES), places(pool, 20_000, 0), places(pool, 20_000, 100)), (65_000, 20_000, 20_000));
            assert_eq!(places(pool, 1, u32::MAX), pool.most);
            assert!(pool.most < 0xFFFE && PLACES <= pool.most);
        }
        assert_eq!((places(levels, 30_000, PLACES), places(levels, 30_000, 0), places(levels, 60_000, PLACES)), (120_000, 30_000, 200_000));
        assert!(levels.most < 0x3_FFFF);
        assert_eq!((asked(None), asked(Some("off")), asked(Some(" 40000 "))), (PLACES, 0, 40_000));
    }

    #[test]
    fn it_is_tight_from_three_quarters_on_and_until_five_eighths() {
        let much = 40 << 30;
        assert!(!judge(false, 48_749, 65_000, much) && judge(false, 48_750, 65_000, much));
        assert!(judge(true, 40_626, 65_000, much) && !judge(true, 40_625, 65_000, much));
        // No pool yet is not a full one.
        assert!(!judge(false, 0, 0, much));
        // Commit alone, with its own way back.
        assert!(judge(false, 0, 65_000, COMMIT_SHORT - 1) && !judge(false, 0, 65_000, COMMIT_SHORT));
        assert!(judge(true, 0, 65_000, COMMIT_ROOM - 1) && !judge(true, 0, 65_000, COMMIT_ROOM));
    }

    #[test]
    fn nothing_is_tight_before_the_image_is_there() {
        assert!(pools().is_none() && !tight());
    }
}
