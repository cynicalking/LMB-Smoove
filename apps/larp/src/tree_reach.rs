//! How far out trees are models before a flat picture stands in for them, for trees alone.
//!
//! A tree is in the world twice, as a pair: the near one is the model and is drawn to a distance of its own; the far one stands in a group that has
//! the pictures, and has written down for each tree where its near one ends. Both ends go by the factor for how far everything is drawn (`lod_scale`
//! times the zoom), 50 to 125 m times that for the kinds there are, so a palm was a flat blob from about 70, 105 or 140 m on at a `lod_scale` of 1,
//! 1.5 or 2. `tree_quality` moves the pictures alone (title+0xdc576f), and trees vanished between the two; so that place is held at 1 (`tree_quality.rs`).
//!
//! Here both move, by one factor:
//!
//! * a near one that comes into the world is drawn that much farther: +0x88 of a thing by itself (title+0x526fd50), +0xe8 for each tree of a group and
//!   +0x88 with it (before title+0x5291600). A large tree gets some metres more, for its picture begins at the near side of it and its model ends by the
//!   middle;
//! * the pictures begin that much farther out (title+0xdc576f), and so does what is written down for each tree of a far one as the card gets it (the fourth
//!   number of title+0x4e65350, at the call title+0x35a4132);
//! * whoever has pictures loaded goes on by the game's own beginning (title+0x556436d): a far one shows its picture as long as its near one is not
//!   loaded, so one that is late leaves no hole.
//!
//! It counts for what comes into the world from the start on. The number of trees that are models grows with the square of the factor.
//!
//! `LARP_TREE_REACH=1` (or `0`) leaves the game's distances; another number is how many times as far (`1` .. `4`).
//!
//! From LarpSandwich Native (`crates/hustler-pc/src/engine/trees.rs`, GPL-3.0-or-later), which found all of this. Left out here: the widths of the
//! bands, the change by the size of the picture on the screen, and its own change-over of a tree and its picture (`tree_change.rs`).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// `vmulss xmm0, xmm0, [the constant 1.0]`, as `tree_quality.rs` leaves it: makes the factor for where the pictures begin.
const BEGINS: (usize, [u8; 8]) = (0x00DC_576F, [0xC5, 0xFA, 0x59, 0x05, 0x61, 0x17, 0x20, 0x05]);
/// Puts down how far a thing by itself is drawn as it comes into the world, the call of it, and the one table of functions it is in.
const SINGLE: usize = 0x0526_FD50;
const SINGLES: usize = 0x00A5_DE36;
const SINGLES_IN_TABLE: usize = 0x0620_8230;
/// Notes that a group of trees has pictures, and the call of it as the group comes into the world.
const NOTES: usize = 0x0529_1600;
const COMES: usize = 0x0529_0A8D;
/// The factor for where pictures begin, and the call of it by whoever has them loaded.
const FACTOR: usize = 0x04E6_7250;
const ASKS: usize = 0x0556_436D;
/// How far an object is drawn, in four numbers; its place in a class's table of functions, and `call [rax+178h]` where they go to the card.
const FOUR_NUMBERS: usize = 0x04E6_5350;
const IN_TABLE: usize = 0x178;
const TO_THE_CARD: (usize, [u8; 6]) = (0x035A_4132, [0xFF, 0x90, 0x78, 0x01, 0x00, 0x00]);
/// The row of a model in the title's table of what has pictures; how many rows there are, the first of them, and the groups of the map to them.
const ROW_OF: usize = 0x0529_0F80;
const ROWS: usize = 0x0767_65A4;
const FIRST: usize = 0x0767_65A8;
const GROUPS: usize = 0x0767_65B0;
const ROW: usize = 0xE0;
/// In a row: whether it has a picture, and where that begins, in metres before any factor.
const HAS_PICTURE: usize = 0x24;
const PICTURE_BEGINS: usize = 0x58;
/// Of a thing or a group: what it is made of; how far it is drawn; its kind of level (four bits, 0: the near one of a pair); of a group, how far each tree is.
const OF: usize = 0x20;
const FAR: usize = 0x88;
const LEVEL: usize = 0x96;
const EACH: usize = 0xE8;
/// Of what it is made of: the two corners of its box, and its model.
const BOX: [usize; 2] = [0x30, 0x40];
const MODEL: usize = 0x5C;
/// Of an object: this bit says that it is a far one with pictures.
const MARKS: usize = 0x33C;
const PICTURES: u8 = 0x40;
/// The bits of a model's number that say which it is; all of them: none.
const WHICH: u32 = 0x3F_FFFF;

/// What else has to be there: the beginnings of the functions, and that the numbers are written where they are changed.
const KNOWN: [(usize, &[u8]); 14] = [
    (SINGLE, &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28]),
    (0x0526_FDA2, &[0x66, 0x41, 0x89, 0x8E, 0x96, 0, 0, 0]),
    (0x0526_FDAA, &[0x66, 0x41, 0x89, 0x86, 0x88, 0, 0, 0]),
    (NOTES, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x78]),
    (0x0529_162E, &[0xF6, 0x81, 0x96, 0, 0, 0, 0x0F]),
    (0x0529_068E, &[0x66, 0x89, 0x8E, 0x88, 0, 0, 0]),
    (0x0529_06BC, &[0x89, 0x8E, 0xE8, 0, 0, 0]),
    (0x0529_0A8A, &[0x48, 0x89, 0xF1]),
    (FACTOR, &[0xC5, 0xFA, 0x10, 0x05, 0xE0, 0xF4, 0x80, 0x02, 0xC3]),
    (0x04E6_721F, &[0xC5, 0xFA, 0x10, 0x71, 0x58]),
    (FOUR_NUMBERS, &[0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x50]),
    (0x035A_412C, &[0x4C, 0x89, 0xF9, 0x49, 0x8B, 0x07]),
    (ROW_OF, &[0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x8B, 0x05, 0x24, 0x56, 0x3E, 0x02]),
    (0x0529_1772, &[0x41, 0x80, 0x7F, 0x24, 0, 0x74, 0xB0]),
];

const TIMES_AS_FAR: f32 = 2.5;
const MOST: f32 = 4.0;

type At = *const u8;
type Single = unsafe extern "system" fn(*mut u8, At, At, u32, usize);
type Notes = unsafe extern "system" fn(*mut u8);
type Factor = unsafe extern "system" fn() -> f32;
type Numbers = unsafe extern "system" fn(At, *mut f32) -> *mut f32;
type RowOf = unsafe extern "system" fn(u32) -> u32;

static BASE: AtomicUsize = AtomicUsize::new(0);
static REACH: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static TOLD: AtomicBool = AtomicBool::new(false);

/// How many times as far `LARP_TREE_REACH` asks for; `None` leaves the game's distances.
fn asked(value: Option<&str>) -> Option<f32> {
    let times = match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => return None,
        Some(v) => v.parse().ok().filter(|n: &f32| n.is_finite() && *n > 0.0).unwrap_or(TIMES_AS_FAR),
        None => TIMES_AS_FAR,
    }
    .clamp(1.0, MOST);
    (times > 1.0).then_some(times)
}

fn reach() -> f32 {
    f32::from_bits(REACH.load(Relaxed))
}

/// # Safety
/// There are as many bytes at `at + offset`.
unsafe fn field<T: Copy>(at: At, offset: usize) -> T {
    // SAFETY: the caller's.
    unsafe { at.add(offset).cast::<T>().read_unaligned() }
}

/// Where the picture of a thing's far one begins, before any factor, if the thing is the near one of such a pair.
///
/// # Safety
/// The title is mapped at `base` and runs; `thing` is one of its things or groups.
unsafe fn near_one(base: usize, thing: At) -> Option<f32> {
    // SAFETY: the caller's; the places are those the title's own functions read (title+0x5291600, title+0x5290e70).
    unsafe {
        let of = field::<At>(thing, OF);
        let (title, first) = (base as At, field::<At>(base as At, FIRST));
        if field::<u16>(thing, LEVEL) & 0xF != 0 || of.is_null() || first.is_null() || field::<u32>(title, GROUPS) == 0 {
            return None;
        }
        let model = field::<u32>(of, MODEL);
        if model & WHICH == WHICH {
            return None;
        }
        let row = std::mem::transmute::<usize, RowOf>(base + ROW_OF)(model);
        if row >= field::<u32>(title, ROWS) {
            return None;
        }
        let row = first.add(row as usize * ROW);
        (field::<u8>(row, HAS_PICTURE) != 0).then(|| field::<f32>(row, PICTURE_BEGINS)).filter(|begins| (1.0..=4000.0).contains(begins))
    }
}

/// How far a near one is drawn that the game has end at `end`, where its picture begins at `begins`, and which has this radius.
fn ends(end: u32, begins: f32, radius: f32, times: f32) -> u32 {
    // (The game has cut off what is behind the point: rather a metre too far than a gap.)
    let far = ((end + 1) as f32 * times).ceil().max((begins * times).ceil());
    let more = if radius.is_finite() { (radius - 8.0).clamp(0.0, 40.0).ceil() } else { 0.0 };
    (far + more) as u32
}

/// The radius of the sphere round what a thing is made of.
///
/// # Safety
/// As [`near_one`], for one that is made of something.
unsafe fn radius(thing: At) -> f32 {
    // SAFETY: the caller's.
    let [least, most] = unsafe { BOX.map(|at| field::<[f32; 3]>(field::<At>(thing, OF), at)) };
    (0..3).map(|i| (most[i] - least[i]).powi(2)).sum::<f32>().sqrt() * 0.5
}

fn tell(what: &str, was: u32, now: u32) {
    if !TOLD.swap(true, Relaxed) {
        tracing::info!(what, was, now, "trees: the first near one is drawn farther (metres before the factor for everything)");
    }
}

/// A group of trees comes into the world.
unsafe extern "system" fn comes(group: *mut u8) {
    let base = BASE.load(Relaxed);
    // SAFETY: the title's function, with its own argument: a group it has just made, which nobody else knows yet.
    unsafe {
        if let Some(begins) = near_one(base, group) {
            let (far, each) = (field::<u16>(group, FAR), field::<u32>(group, EACH));
            // (What the group has beyond its trees' distance is its own extent, and that stays. A distance beyond all sense is none.)
            if each <= 0x3FFF {
                let now = ends(each, begins, radius(group), reach());
                group.add(FAR).cast::<u16>().write_unaligned(u32::from(far).saturating_add(now.saturating_sub(each)).min(u16::MAX.into()) as u16);
                group.add(EACH).cast::<u32>().write_unaligned(now);
                tell("group", each, now);
            }
        }
        std::mem::transmute::<usize, Notes>(base + NOTES)(group);
    }
}

/// A thing by itself comes into the world.
unsafe extern "system" fn comes_alone(thing: *mut u8, from: At, map: At, number: u32, more: usize) {
    let base = BASE.load(Relaxed);
    // SAFETY: the title's function, with its own arguments: a thing it is just making, which nobody else knows yet.
    unsafe {
        std::mem::transmute::<usize, Single>(base + SINGLE)(thing, from, map, number, more);
        if let Some(begins) = near_one(base, thing) {
            let was = u32::from(field::<u16>(thing, FAR));
            let now = ends(was, begins, radius(thing), reach()).min(u16::MAX.into());
            thing.add(FAR).cast::<u16>().write_unaligned(now as u16);
            tell("thing", was, now);
        }
    }
}

/// Where pictures begin, for whoever has them loaded: where the game has it.
unsafe extern "system" fn asks() -> f32 {
    // SAFETY: the title's function, which takes nothing.
    unsafe { std::mem::transmute::<usize, Factor>(BASE.load(Relaxed) + FACTOR)() / reach() }
}

/// How far something is drawn, for the card: where the near ones of a far group's trees end has moved.
unsafe extern "system" fn four_numbers(object: At, four: *mut f32) -> *mut f32 {
    // SAFETY: the function out of the object's own table, with its own arguments; it writes the four numbers. An object of the class with this function has
    // the marks: it reads them itself.
    unsafe {
        let own = field::<usize>(field::<At>(object, 0), IN_TABLE);
        let given = std::mem::transmute::<usize, Numbers>(own)(object, four);
        if own == BASE.load(Relaxed) + FOUR_NUMBERS && field::<u8>(object, MARKS) & PICTURES != 0 {
            let factor = four.add(3);
            factor.write_unaligned(factor.read_unaligned() * reach());
        }
        given
    }
}

/// `call to` at `at`.
fn call(at: usize, to: usize) -> [u8; 5] {
    let mut code = [0xE8, 0, 0, 0, 0];
    code[1..].copy_from_slice(&(to.wrapping_sub(at + 5) as i32).to_le_bytes());
    code
}

/// `vmulss xmm0, xmm0, dword ptr [rip+..]` at `at`, reading the number at `from`; `None` out of its reach.
fn begins_by(at: usize, from: usize) -> Option<[u8; 8]> {
    let far = i32::try_from(from as i64 - (at as i64 + 8)).ok()?;
    let mut code = BEGINS.1;
    code[4..].copy_from_slice(&far.to_le_bytes());
    Some(code)
}

/// Makes the changes in the image at `base`, if it is the build they are known for and `held` says that `tree_quality.rs` is in. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize, held: bool) {
    let Some(times) = asked(std::env::var("LARP_TREE_REACH").ok().as_deref()) else {
        tracing::info!("trees: models end where the game has it (LARP_TREE_REACH)");
        return;
    };
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as At, code.len()) } == code;
    let calls = [
        (COMES, NOTES, comes as *const () as usize),
        (SINGLES, SINGLE, comes_alone as *const () as usize),
        (ASKS, FACTOR, asks as *const () as usize),
    ];
    if !held
        || !blake3_hex.eq_ignore_ascii_case(BUILD)
        || !KNOWN.iter().all(|(at, code)| is(*at, code))
        || !is(BEGINS.0, &BEGINS.1)
        || !is(TO_THE_CARD.0, &TO_THE_CARD.1)
        || !is(SINGLES_IN_TABLE, &(base + SINGLE).to_le_bytes())
        || !calls.iter().all(|&(at, to, _)| is(at, &call(at, to)))
    {
        tracing::warn!("trees: no place known in this build for how far they are models; they end where the game has it");
        return;
    }
    let number = match larp_loader::near_data(base + BEGINS.0, 4) {
        Ok(number) => number,
        Err(e) => return tracing::warn!("trees: how far they are models not changed: {e}"),
    };
    // SAFETY: four bytes of our own near the image, aligned, that nobody else has; they live as long as the process.
    unsafe { (number as *mut f32).write(times) };
    let Some(begins) = begins_by(base + BEGINS.0, number) else {
        return tracing::warn!("trees: how far they are models not changed: the number is out of reach");
    };
    BASE.store(base, Relaxed);
    REACH.store(times.to_bits(), Relaxed);
    let plain = call(TO_THE_CARD.0, FOUR_NUMBERS);
    let plain_and_nop = [&plain[..], &[0x90]].concat();
    // What was done, to be taken back if a later one fails: half of it would leave holes between a tree and its picture.
    let mut undo: Vec<(usize, Vec<u8>)> = Vec::new();
    // SAFETY: whole instructions and one entry of a table in this exact image, compared above, for ones of the same length and
    // functions of the same signatures; no title code runs yet.
    let done = unsafe {
        let mut each = |at: usize, was: &[u8], change: &dyn Fn() -> Result<(), larp_loader::DetourError>| {
            change().map(|()| undo.push((at, was.to_vec())))
        };
        calls
            .iter()
            .try_for_each(|&(at, to, ours)| each(at, &call(at, to), &|| larp_loader::call_site(base + at, &call(at, to), ours)))
            .and_then(|()| {
                let ours = (comes_alone as *const () as usize).to_le_bytes();
                each(SINGLES_IN_TABLE, &(base + SINGLE).to_le_bytes(), &|| larp_loader::patch(base + SINGLES_IN_TABLE, &(base + SINGLE).to_le_bytes(), &ours))
            })
            // (First a plain call of as many bytes with a `nop` behind it; then that goes to ours, which looks into the table.)
            .and_then(|()| each(TO_THE_CARD.0, &TO_THE_CARD.1, &|| larp_loader::patch(base + TO_THE_CARD.0, &TO_THE_CARD.1, &plain_and_nop)))
            .and_then(|()| each(TO_THE_CARD.0, &plain_and_nop, &|| larp_loader::call_site(base + TO_THE_CARD.0, &plain, four_numbers as *const () as usize)))
            .and_then(|()| each(BEGINS.0, &BEGINS.1, &|| larp_loader::patch(base + BEGINS.0, &BEGINS.1, &begins)))
    };
    match done {
        Ok(()) => tracing::info!(times, "trees: they are models this many times as far out before a flat picture stands in (LARP_TREE_REACH)"),
        Err(e) => {
            for (at, was) in undo.into_iter().rev() {
                // SAFETY: as above; what is there now is what was put there.
                let back = unsafe {
                    let now = std::slice::from_raw_parts((base + at) as At, was.len()).to_vec();
                    larp_loader::patch(base + at, &now, &was)
                };
                if let Err(e) = back {
                    tracing::error!("trees: what was at title+{at:#x} does not come back: {e}");
                }
            }
            tracing::warn!("trees: how far they are models not changed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_palm_is_a_model_two_and_a_half_times_as_far_and_never_ends_before_its_picture_begins() {
        // A small one that ends at 100 m, where its picture begins.
        assert_eq!(ends(100, 100.0, 4.0, 2.5), 253);
        // One the game has end a little before its picture; and one with a radius of 15 m, which goes on for 7 m more.
        assert_eq!(ends(96, 100.0, 4.0, 2.5), 250);
        assert_eq!(ends(100, 100.0, 15.0, 2.5), 260);
        for (end, begins) in [(50, 50.0), (70, 70.0), (125, 125.0), (99, 100.0)] {
            for times in [1.5, 2.0, 2.5, 4.0] {
                assert!(ends(end, begins, 6.0, times) as f32 >= begins * times);
            }
        }
        assert_eq!((ends(100, 100.0, f32::NAN, 2.0), ends(100, 100.0, 900.0, 2.0)), (202, 242));
    }

    #[test]
    fn two_and_a_half_times_unless_a_number_or_off_is_asked_for() {
        assert_eq!((asked(None), asked(Some("on"))), (Some(2.5), Some(2.5)));
        assert_eq!((asked(Some(" 2 ")), asked(Some("9")), asked(Some("1")), asked(Some("0.5"))), (Some(2.0), Some(4.0), None, None));
        for off in ["0", "off", "False", "no"] {
            assert_eq!(asked(Some(off)), None, "{off}");
        }
    }

    #[test]
    fn the_calls_are_the_titles_own_and_the_number_is_read_by_the_same_instruction() {
        assert_eq!(call(COMES, NOTES), [0xE8, 0x6E, 0x0B, 0x00, 0x00]);
        assert_eq!(call(SINGLES, SINGLE), [0xE8, 0x15, 0x1F, 0x81, 0x04]);
        assert_eq!(call(ASKS, FACTOR), [0xE8, 0xDE, 0x2E, 0x90, 0xFF]);
        // What `tree_quality.rs` leaves there reads the title's constant 1.0.
        assert_eq!(begins_by(BEGINS.0, 0x05FC_6ED8), Some(BEGINS.1));
        assert_eq!(begins_by(0x1_4000_0000, 0x3_4000_0000), None);
    }

    /// A thing, what it is made of, and an image with the table of what has pictures and a function that finds a row.
    fn world(level: u16, picture: u8) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let (mut thing, mut of, mut row) = (vec![0u8; 0x100], vec![0u8; 0x60], vec![0u8; ROW]);
        thing[LEVEL..][..2].copy_from_slice(&(0xAB0 | level).to_le_bytes());
        thing[FAR..][..2].copy_from_slice(&130u16.to_le_bytes());
        thing[EACH..][..4].copy_from_slice(&100u32.to_le_bytes());
        for (i, side) in [3.0f32, 4.0, 12.0].iter().enumerate() {
            of[BOX[1] + 4 * i..][..4].copy_from_slice(&side.to_le_bytes());
        }
        row[HAS_PICTURE] = picture;
        row[PICTURE_BEGINS..][..4].copy_from_slice(&100.0f32.to_le_bytes());
        let at = of.as_ptr() as usize;
        thing[OF..][..8].copy_from_slice(&at.to_le_bytes());
        (thing, of, row)
    }

    #[test]
    fn a_far_one_and_one_made_of_nothing_are_left_alone() {
        let (mut thing, of, _row) = world(2, 5);
        // (No table is looked at for either: base 0 would be read otherwise.)
        // SAFETY: memory of our own; the image is a page of noughts as far as it is read.
        unsafe {
            let image = vec![0u8; FIRST + 64];
            assert_eq!(near_one(image.as_ptr() as usize, thing.as_ptr()), None);
            assert!((radius(thing.as_ptr()) - 6.5).abs() < 1e-3);
            thing[LEVEL..][..2].copy_from_slice(&0u16.to_le_bytes());
            assert_eq!(near_one(image.as_ptr() as usize, thing.as_ptr()), None, "the table is not there yet");
        }
        drop(of);
    }
}
