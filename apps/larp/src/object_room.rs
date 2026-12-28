//! Room for the things of the world that are there in full.
//!
//! What stands far away is a short entry on the map only. Coming nearer it is made in full, in a pool the title makes
//! once, as large as its config says ([`HASH`], 1,500). Nobody asks whether a place is free: with none left the title
//! stops itself, exception 0x80000003 (title+0x515566b). With trees, houses and models kept farther out than on a
//! console (`tree_reach`, `LARP_REAL_HOUSES`, `lod_scale`) more of them are there at once, so the pool has [`PLACES`]
//! here, 2.6 MiB more. A place is named by 17 bits, 0x1fffe for none (title+0x515536d).
//!
//! After Darner (trustno1-coder, GPL-3.0-or-later, bc59b57d) and Tequila 0.8.2-rc3's `engine/object_room.rs`.
//! `LARP_OBJECT_ROOM=0` leaves the title's count.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The title's lookup of the count its config has for a pool, `(table, buckets, hash, default)`, and the call for this one.
const LOOKUP: usize = 0x050C_EF40;
const CALL: (usize, [u8; 5]) = (0x05BB_10E0, [0xE8, 0x5B, 0xDE, 0x51, 0xFF]);
/// `mov r8d, <hash> ; mov r9d, 1`, so many bytes before the call.
const HASH: u32 = 0x3CF9_06E1;
const TO_THE_CALL: usize = 0x13;
/// The title's pointer to the pool, and in a pool: how large a place is, how many there are and how many are in use.
const POOL: usize = 0x098F_1478;
const SIZE_AT: usize = 0x8;
const COUNT_AT: usize = 0xC;
const IN_USE_AT: usize = 0x10;
const SIZE: u32 = 0x730;

const PLACES: u32 = 3_000;
const _: () = assert!(PLACES < 0x1_FFFE);

static BASE: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicU32 = AtomicU32::new(0);

extern "system" fn counted(table: usize, buckets: u32, hash: u32, default: u32) -> u32 {
    // SAFETY: the title's lookup, in this image since `install`, with the arguments of its call.
    let lookup: extern "system" fn(usize, u32, u32, u32) -> u32 = unsafe { std::mem::transmute(BASE.load(Relaxed) + LOOKUP) };
    let titles = lookup(table, buckets, hash, default);
    let made = titles.max(PLACES);
    tracing::info!(titles, made, "objects: places for the things that are there in full (LARP_OBJECT_ROOM)");
    made
}

/// How many are in use and how many there are, once the title has made the pool.
///
/// # Safety
/// The title's image is mapped at `base`.
unsafe fn used(base: usize) -> Option<(u32, u32)> {
    // SAFETY: the title's pointer, and the pool it keeps until it ends; its count changes on other threads.
    unsafe {
        let pool = ((base + POOL) as *const usize).read_volatile();
        let read = |field: usize| ((pool + field) as *const u32).read_volatile();
        (pool != 0 && read(SIZE_AT) == SIZE).then(|| (read(IN_USE_AT), read(COUNT_AT)))
    }
}

/// Looks how many are in use now, and at `tell` says it.
pub fn look(tell: bool) {
    let base = BASE.load(Relaxed);
    if base == 0 {
        return;
    }
    // SAFETY: the base `install` was given.
    let Some((now, places)) = (unsafe { used(base) }) else { return };
    let most = MOST.fetch_max(now, Relaxed).max(now);
    if tell {
        tracing::info!(now, most, places, "objects: things there in full");
    }
}

/// Gives the pool of the image at `base` more places, if it is the build it is known for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    if std::env::var("LARP_OBJECT_ROOM").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")) {
        return;
    }
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD) || !is(CALL.0, &CALL.1) || !is(CALL.0 - TO_THE_CALL, &asks()) {
        tracing::warn!("objects: the pool of things there in full is not known in this build; it stays the title's");
        return;
    }
    BASE.store(base, Relaxed);
    // SAFETY: a direct call in this exact image, compared above; the hook has the function's signature and calls it; no
    // title code runs yet.
    if let Err(e) = unsafe { larp_loader::call_site(base + CALL.0, &CALL.1, counted as *const () as usize) } {
        tracing::warn!("objects: the pool of things there in full stays the title's: {e}");
    }
}

fn asks() -> [u8; 12] {
    let h = HASH.to_le_bytes();
    [0x41, 0xB8, h[0], h[1], h[2], h[3], 0x41, 0xB9, 0x01, 0x00, 0x00, 0x00]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call_goes_to_the_lookup() {
        let far = i32::from_le_bytes(CALL.1[1..].try_into().unwrap()) as isize;
        assert_eq!((CALL.0 + 5).wrapping_add_signed(far), LOOKUP);
        assert_eq!(asks()[2..6], [0xE1, 0x06, 0xF9, 0x3C]);
    }

    #[test]
    fn the_places_in_use_are_read_from_a_pool_of_this_size_alone() {
        let mut pool = [0u32, 0, SIZE, 3_000, 1_234, 0];
        let mut address = 0usize;
        // SAFETY: a base from which the title's place for the pointer is the variable above.
        let read = |address: &usize| unsafe { used((address as *const usize as usize).wrapping_sub(POOL)) };
        assert_eq!(read(&address), None);
        address = pool.as_ptr() as usize;
        assert_eq!(read(&address), Some((1_234, 3_000)));
        pool[2] = 16;
        assert_eq!(read(&std::hint::black_box(pool.as_ptr() as usize)), None);
    }
}
