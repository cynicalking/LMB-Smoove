//! Room for materials' constants: more of it, and no harm done when it is used up.
//!
//! What a material's programs read besides textures (colours, how wet, how often a pattern repeats, which textures) stays in one store from its first
//! draw until it changes: then it is written to another place in it, and the old place is given back three frames later. The store is a piece of the
//! frames' data (title+0x760e158) with a map of it, one bit for 16 bytes, set where nobody has them. It has 18 MiB, enough for what a console shows.
//! With everything drawn farther and finer, and the near view of first person on top, it ran full in a night club (2026-12-27: not two units in a row
//! left of 1,179,648). What the title does then (title+0xf9f00):
//!
//! * it looks through the whole map twice for every place it needs, on the thread that everything waits for: 4 to 20 frames a second;
//! * it answers with the 16 bytes before the store, the same for everybody, so materials write over each other: skin with another thing's pattern;
//! * it marks all that was given back up to where it looked last as taken, so the store never gets better, and clears a bit half a gigabyte behind the
//!   map; and when such a place is given back, the first places of the store count as free though others have them.
//!
//! Here the store is made larger ([`more`]; `poolfix.rs` enlarges the block it lies in and what the title is told of its share), and the search is ours. If
//! it is full all the same, who comes gets a piece kept aside for that: those materials look wrong until they are written again, nothing else is touched,
//! and what is given back can be had again.
//!
//! `LARP_MATERIAL_STORE=0` leaves the title's store and search; a number is its size in MiB (`18` .. `64`).
//!
//! The store, its place and that it can be larger: LarpSandwich Native (`crates/hustler-pc/src/render/pool.rs`, GPL-3.0-or-later).

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// `room(to, bytes) -> address`: takes a place, writes its address and a 0 (the frame it was last drawn in) to `to`.
const ROOM: usize = 0x000F_9F00;
const ROOM_BEGINS: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x54];
/// The store: its address, its bytes, where the title looks next, the map, the map's words and its bits.
const STORE: usize = 0x0760_E158;
/// What else has to be there: that the search reads the map's length, and that giving back counts from the store's address.
const KNOWN: [(usize, &[u8]); 2] = [
    (0x000F_9F0A, &[0x44, 0x8B, 0x0D, 0x6B, 0x42, 0x51, 0x07]),
    (0x04FB_0348, &[0x2B, 0x0D, 0x0A, 0xDE, 0x65, 0x02]),
];

/// Bytes of a unit of the map.
const UNIT: u64 = 16;
/// Units at the beginning that no search finds, the piece for when it is full: the most constants one block can have (its size is 16 bits).
const ASIDE: u32 = (64 << 10) / 16;
/// The title's size and the one made of it, in MiB. (With 64 the frames' data comes to 228 MiB; the title counts places in it with 28 bits.)
const TITLES: u32 = 18;
const MIB: u32 = 64;
/// After a search for so many units found nothing, nobody looks for as many again for a while: a full search is what held the frames up.
const REST: Duration = Duration::from_millis(20);
/// How often the log is told how full it is.
const TELL: Duration = Duration::from_secs(60);

type Room = unsafe extern "system" fn(*mut [u64; 2], u64) -> u64;

static BASE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// What the store is to get on top, in KiB.
static MORE: AtomicU32 = AtomicU32::new(0);
static SEARCH: Mutex<Search> = Mutex::new(Search { next: 0, nothing: None, taken: 0, aside: 0, most: 0, told: None });

/// The size `LARP_MATERIAL_STORE` asks for, in MiB; `None` leaves all as the title has it.
fn asked(value: Option<&str>) -> Option<u32> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => None,
        Some(v) => Some(v.parse().map_or(MIB, |mib: u32| mib.clamp(TITLES, MIB))),
        None => Some(MIB),
    }
}

/// How much larger the block with the store has to be, in bytes.
pub fn more() -> u64 {
    u64::from(MORE.load(Relaxed)) << 10
}

/// The store's share in KiB, where the title wants `titles`. (Another number than about its own is no such share.)
fn share(titles: u32, more: u32) -> u32 {
    if (4 << 10..=TITLES << 10).contains(&titles) { titles + more } else { titles }
}

/// Tells the title of the larger share, in the numbers it lays the block out by: KiB at `at`. Only if the block has become larger by [`more`].
///
/// # Safety
/// `at` is that number of the caller's, before it is read.
pub unsafe fn grow(at: *mut u32) {
    // SAFETY: the caller's.
    let titles = unsafe { at.read_unaligned() };
    let now = share(titles, MORE.load(Relaxed));
    if now != titles {
        // SAFETY: as above.
        unsafe { at.write_unaligned(now) };
        tracing::info!("materials: the store of their constants {} -> {} MiB (LARP_MATERIAL_STORE)", titles >> 10, now >> 10);
    }
}

/// The title's map of the store.
struct Map<'a> {
    address: u64,
    bits: &'a [AtomicU32],
    units: u32,
}

impl Map<'_> {
    /// # Safety
    /// `at` is where the title keeps the store's five numbers.
    unsafe fn of(at: usize) -> Option<Map<'static>> {
        // SAFETY: the caller's; the map lives as long as the store, that is for good.
        unsafe {
            let read = |offset: usize| ((at + offset) as *const u64).read_volatile();
            let (address, bits, length) = (read(0), read(0x18), read(0x20));
            let (words, units) = (length as u32, (length >> 32) as u32);
            if address == 0 || bits == 0 || words > 1 << 24 || units.div_ceil(32) > words || units <= 2 * ASIDE {
                return None;
            }
            Some(Map { address, bits: std::slice::from_raw_parts(bits as *const AtomicU32, words as usize), units })
        }
    }

    /// The first unit in `from..end` that is free, or that somebody has.
    fn first(&self, free: bool, from: u32, end: u32) -> Option<u32> {
        let mut at = from;
        while at < end {
            let word = self.bits[(at / 32) as usize].load(Relaxed);
            let wanted = (if free { word } else { !word }) & (u32::MAX << (at % 32));
            if wanted != 0 {
                return Some(at / 32 * 32 + wanted.trailing_zeros()).filter(|&unit| unit < end);
            }
            at = (at / 32 + 1) * 32;
        }
        None
    }

    /// `need` free units in a row: the first from `from` on, else the first of all.
    fn find(&self, from: u32, need: u32) -> Option<u32> {
        let from = from.clamp(ASIDE, self.units);
        for (mut at, end) in [(from, self.units), (ASIDE, self.units.min(from.saturating_add(need)))] {
            while let Some(begins) = self.first(true, at, end).filter(|begins| begins + need <= end) {
                match self.first(false, begins, begins + need) {
                    None => return Some(begins),
                    Some(taken) => at = taken,
                }
            }
        }
        None
    }

    /// (Others give units back meanwhile, in the same words.)
    fn take(&self, at: u32, need: u32) {
        let (mut unit, end) = (at, at + need);
        while unit < end {
            let n = (32 - unit % 32).min(end - unit);
            self.bits[(unit / 32) as usize].fetch_and(!((u32::MAX >> (32 - n)) << (unit % 32)), Relaxed);
            unit += n;
        }
    }

    /// Bytes somebody has. (The first units are whole words.)
    fn used(&self) -> u64 {
        let free: u64 = self.bits[(ASIDE / 32) as usize..].iter().map(|word| u64::from(word.load(Relaxed).count_ones())).sum();
        u64::from(self.units - ASIDE).saturating_sub(free) * UNIT
    }
}

/// Whoever takes a place holds this.
struct Search {
    next: u32,
    /// When a search last found nothing, and for how many units.
    nothing: Option<(Instant, u32)>,
    taken: u64,
    aside: u64,
    most: u64,
    told: Option<Instant>,
}

impl Search {
    /// The address of a place for `need` units, and whether it is the piece kept aside.
    fn place(&mut self, map: &Map, need: u32, now: Instant) -> (u64, bool) {
        let rests = self.nothing.is_some_and(|(at, units)| need >= units && now.saturating_duration_since(at) < REST);
        let found = if rests { None } else { map.find(self.next, need) };
        match found {
            Some(at) => {
                map.take(at, need);
                self.next = at + need;
                self.taken += 1;
                (map.address + UNIT * u64::from(at), false)
            }
            None => {
                if !rests {
                    self.nothing = Some((now, need));
                }
                self.aside += 1;
                (map.address, true)
            }
        }
    }

    fn tell(&mut self, map: &Map, now: Instant) {
        if self.told.is_some_and(|at| now.saturating_duration_since(at) < TELL) {
            return;
        }
        self.told = Some(now);
        let used = map.used();
        self.most = self.most.max(used);
        tracing::info!(
            used_mib = used >> 20,
            of_mib = (u64::from(map.units) * UNIT) >> 20,
            most_mib = self.most >> 20,
            taken = self.taken,
            aside = self.aside,
            "materials: the store of their constants"
        );
    }
}

/// In place of the title's search.
unsafe extern "system" fn room(to: *mut [u64; 2], bytes: u64) -> u64 {
    let need = u32::try_from(bytes.div_ceil(UNIT)).unwrap_or(0);
    // SAFETY: the title's own numbers in its mapped image, known for this build.
    let map = unsafe { Map::of(BASE.load(Relaxed) + STORE) };
    let Some(map) = map.filter(|_| (1..=ASIDE).contains(&need)) else {
        // SAFETY: the title's function, as it was, with its own arguments.
        return unsafe { std::mem::transmute::<usize, Room>(ORIGINAL.load(Relaxed))(to, bytes) };
    };
    let mut search = SEARCH.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    let (address, aside) = search.place(&map, need, now);
    if aside && search.aside == 1 {
        tracing::warn!(units = need, "materials: the store of their constants is full; some share one place and look wrong until they are written again");
    }
    search.tell(&map, now);
    drop(search);
    // SAFETY: the caller's place for the address and the frame of the last draw.
    unsafe { to.write_unaligned([address, 0]) };
    address
}

/// Puts the search in, in the image at `base`, if it is the build this is known for. Call before the title runs and before `poolfix.rs` is asked for sizes.
pub fn install(blake3_hex: &str, base: usize) {
    let Some(mib) = asked(std::env::var("LARP_MATERIAL_STORE").ok().as_deref()) else {
        tracing::info!("materials: the store of their constants is the title's (LARP_MATERIAL_STORE)");
        return;
    };
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD) || !is(ROOM, &ROOM_BEGINS) || !KNOWN.iter().all(|(at, code)| is(*at, code)) {
        tracing::warn!("materials: no place known in this build for the store of their constants; it stays the title's");
        return;
    }
    BASE.store(base, Relaxed);
    // SAFETY: the start of the function, compared above: three whole instructions without operands relative to them; the hook has its signature; no title code
    // runs yet.
    match unsafe { larp_loader::detour(base + ROOM, &ROOM_BEGINS, &[], room as *const () as usize, &ORIGINAL) } {
        Ok(()) => MORE.store((mib - TITLES) << 10, Relaxed),
        Err(e) => tracing::warn!("materials: the store of their constants stays the title's: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: u64 = 0x3827_0000;
    const UNITS: u32 = 4 * ASIDE;

    /// A store of 256 KiB with everything free.
    fn bits() -> Vec<AtomicU32> {
        (0..UNITS / 32).map(|_| AtomicU32::new(u32::MAX)).collect()
    }

    fn search() -> Search {
        Search { next: 0, nothing: None, taken: 0, aside: 0, most: 0, told: None }
    }

    /// As the title gives back (title+0x4fb0330).
    fn give_back(map: &Map, address: u64, bytes: u64) {
        for unit in (address - map.address) / 16..(address - map.address + bytes).div_ceil(16) {
            map.bits[unit as usize / 32].fetch_or(1 << (unit % 32), Relaxed);
        }
    }

    #[test]
    fn places_lie_one_behind_the_other_and_never_in_the_piece_kept_aside() {
        let bits = bits();
        let map = Map { address: AT, bits: &bits, units: UNITS };
        let (mut s, now) = (search(), Instant::now());
        let first = AT + 16 * u64::from(ASIDE);
        assert_eq!(s.place(&map, 3, now), (first, false));
        assert_eq!(s.place(&map, 70, now), (first + 48, false));
        assert_eq!(s.place(&map, 1, now), (first + 73 * 16, false));
        assert_eq!(map.used(), 74 * 16);
        // What is given back is not taken again at once, but when the search comes round.
        give_back(&map, first + 48, 70 * 16);
        assert_eq!(map.used(), 4 * 16);
        assert_eq!(s.place(&map, 2, now), (first + 74 * 16, false));
        assert_eq!(map.find(UNITS - 1, 70), Some(ASIDE + 3));
        assert_eq!(map.find(UNITS - 1, 71), Some(ASIDE + 76));
    }

    #[test]
    fn no_unit_has_two_owners_whatever_comes_and_goes() {
        let bits = bits();
        let map = Map { address: AT, bits: &bits, units: UNITS };
        let (mut s, mut now, mut held, mut owner) = (search(), Instant::now(), Vec::new(), vec![false; UNITS as usize]);
        let mut n = 7u32;
        for _ in 0..40_000 {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            now += Duration::from_millis(1);
            let units = |at: u64, need: u32| (0..need).map(move |i| ((at - AT) / 16) as usize + i as usize);
            if n >> 31 == 0 || held.is_empty() {
                let need = 1 + (n >> 8) % 90;
                let (at, aside) = s.place(&map, need, now);
                if !aside {
                    assert!(units(at, need).all(|u| u >= ASIDE as usize && !std::mem::replace(&mut owner[u], true)));
                    held.push((at, need));
                }
            } else {
                let (at, need) = held.swap_remove((n >> 8) as usize % held.len());
                units(at, need).for_each(|u| owner[u] = false);
                give_back(&map, at, u64::from(need) * 16);
            }
        }
        assert_eq!(map.used(), 16 * owner.iter().filter(|o| **o).count() as u64);
    }

    #[test]
    fn a_full_store_gives_the_piece_aside_touches_nothing_and_gets_better_again() {
        let bits = bits();
        let map = Map { address: AT, bits: &bits, units: UNITS };
        let (mut s, now) = (search(), Instant::now());
        while !s.place(&map, 64, now).1 {}
        assert_eq!((s.taken, s.aside), (u64::from(UNITS - ASIDE) / 64, 1));
        let was: Vec<u32> = bits.iter().map(|b| b.load(Relaxed)).collect();
        assert_eq!(s.place(&map, 4, now), (AT, true));
        assert_eq!(bits.iter().map(|b| b.load(Relaxed)).collect::<Vec<_>>(), was);
        // The shared piece given back frees nobody's place; one of the others is there again, after the rest at the latest.
        give_back(&map, AT, 64 * 16);
        let gone = AT + 16 * u64::from(ASIDE + 128);
        give_back(&map, gone, 64 * 16);
        assert_eq!(s.place(&map, 64, now), (AT, true), "nobody looks again so soon");
        assert_eq!(s.place(&map, 64, now + REST), (gone, false));
        assert_eq!(s.place(&map, 1, now + REST), (AT, true));
    }

    #[test]
    fn the_title_is_told_of_the_larger_share_and_no_other_number_is_changed() {
        assert_eq!(share(18 << 10, 46 << 10), 64 << 10);
        assert_eq!((share(0, 46 << 10), share(40_000, 46 << 10)), (0, 40_000));
        assert_eq!((asked(None), asked(Some(" 40 ")), asked(Some("on"))), (Some(64), Some(40), Some(64)));
        assert_eq!((asked(Some("200")), asked(Some("3")), asked(Some("off")), asked(Some("0"))), (Some(64), Some(18), None, None));
    }

    #[test]
    fn a_store_that_is_not_there_yet_is_none() {
        let bits = bits();
        let mut five = [0u64; 5];
        // SAFETY: five numbers of our own, and a map of our own.
        unsafe {
            assert!(Map::of(five.as_ptr() as usize).is_none());
            five = [AT, u64::from(UNITS) * 16, 0, bits.as_ptr() as u64, u64::from(UNITS / 32) | u64::from(UNITS) << 32];
            let map = Map::of(five.as_ptr() as usize).unwrap();
            assert_eq!((map.address, map.units, map.bits.len()), (AT, UNITS, UNITS as usize / 32));
        }
    }
}
