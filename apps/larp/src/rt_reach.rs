//! Things drop out of the ray-traced scenes far closer than they stop being drawn: their shadows and mirror images
//! pop in long after they do.
//!
//! The title keeps three scenes for its rays: the main one (reflections, bounced light, the sun's far rays;
//! title+0x8527dc8), the sun's own for its near rays (title+0x84d5f40) and the lamps'. Each has a table of limits.
//! The collector (title+0x3261fd0) leaves out a thing whose radius over its distance is under the tangent of an
//! angle from that table: +0x24 for what has the top bit of its +0x125, which is what can sway, so the plants (the cells
//! below ask for the same bit), +0x28 for the others, +0x3c for a marked few. For the
//! lamps it is 0.5 degrees, for the main scene 1 (1.25 to 1.5 below the highest structure quality), for the sun
//! 1.5 and 1.25. So a car of 2.5 m radius has a reflection up to 143 m and a sun shadow up to 95 to 115, a street
//! sign of 0.5 m up to 29 and 19 to 23, while both are drawn much farther. (People are not measured this way.)
//!
//! At the start of each frame the title copies each scene's table to the one the frame goes by (title+0x325f6c0,
//! 0x170 bytes from the scene's +0x140 to +0x2b0). Here no angle in that copy stays above the one asked for, by
//! itself the title's own for lamps. The title's table is left alone. What comes in more is at most what the title
//! had picked out as near enough for its rays: 2,000 to 4,000 things in the main scene, with room for 32,768 entries.
//!
//! `LARP_RT_SMALLEST=off` leaves the title's limits; a number is the angle in degrees, smaller reaches farther.
//!
//! **Every plant.** The same table has the size of a cell for plants in the main scene, 5 m (+0x4c). The collector lays
//! 60 by 60 of them round the camera and keeps in each the plant with the largest radius: a smaller one is not taken, and
//! one that was taken goes out again when a larger one comes (title+0x3263640, +0x3265d7a). Nearer than some 60 m a plant
//! does not go by that. So a wall of mangroves across the water was a few single trees in its mirror image, trunks and all
//! of the others gone, and as one moved, whole stretches came and went at that line (counted in the running game: 2.7 to
//! 3.5 plants a cell up to 60 m, 1.2 to 1.3 from there to 150, more again behind the last cell). With a cell of 0 the title
//! takes them all; LMB 0.9.1 asks for that for its path tracer. `LARP_RT_EVERY_PLANT=0` leaves the title's cells.
//!
//! **No more than there is room for.** The angle goes for each single tree of a wood as well. In the swamp the far ones,
//! two entries each, filled the main scene's 32,768 and the sun's 16,384 (2026-12-28), and what comes last is left out,
//! other things in each frame: whole stretches of wood came and went in the water. So the angle for plants follows how
//! full the two are ([`Ease::thin`]): the small one while there is plenty of room, as in the city, up to 1.5 degrees, the
//! one of the consoles' levels, where it gets tight. One number for both scenes, for they are linked: the main one also
//! takes each plant that the sun's asks for (title+0x3262ca4, the smaller of the two angles counts), so changing one
//! alone changes nothing. `LARP_RT_ROOM=0` keeps the small one everywhere.
//!
//! **Swaying where it can be afforded.** A plant that sways is a structure of its own, brought up to date in each frame.
//! The sun's scene has that up to 128 m at every quality (title+0x3283a7e, +0x3283a98), the main one up to 48 m at the
//! highest and not at all below; but the main scene asks the sun's numbers too when its own say no (title+0x3262fc7), so
//! 128 m counts for both. In dense green that is up to 2,048 a frame, the limit past which new ones are left out, cars
//! and people as well. While a frame has much of that work the reach for plants goes down to 48 m ([`Ease::still`]);
//! farther ones stand still for the rays until there is less again. `LARP_RT_SWAY=0` leaves the title's reach, a number is
//! the least one in metres.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The call that copies a scene's table at the start of a frame, and the function it calls: `lea rdx, [rcx+140h] ;
/// add rcx, 2B0h ; mov r8d, 170h ; jmp memcpy`.
const CALL: (usize, [u8; 5]) = (0x0325_EE88, [0xE8, 0x33, 0x08, 0x00, 0x00]);
const COPY: (usize, [u8; 20]) = (
    0x0325_F6C0,
    [
        0x48, 0x8D, 0x91, 0x40, 0x01, 0x00, 0x00, 0x48, 0x81, 0xC1, 0xB0, 0x02, 0x00, 0x00, 0x41, 0xB8, 0x70, 0x01, 0x00,
        0x00,
    ],
);
/// In a scene: the copy a frame goes by.
const USED: usize = 0x2B0;
/// In the table: the smallest angles, in degrees. 0 stands for none of its own.
const ANGLES: [usize; 3] = [0x24, 0x28, 0x3C];
/// The scenes, in the order the title keeps them (title+0x840a500, 0x460 bytes each).
const SCENES: (usize, usize) = (0x0840_A500, 0x460);

/// Where the title has the main scene, the one for reflections and bounced light.
const MAIN: usize = 0x0852_7DC8;
/// In the table: the size of a cell for plants, in metres; 0 stands for no cells.
const PLANT_CELL: usize = 0x4C;

/// Where the title has the sun's scene.
const SUN: usize = 0x084D_5F40;
/// In the table: how far from the camera plants sway, in metres.
const SWAY_REACH: usize = 0x48;
/// How many structures were made or brought up to date in this frame.
const WORK: usize = 0x0840_D8EC;

/// The call that fills a scene, `fill(scene)`, and the function it calls.
const FILL_CALL: (usize, [u8; 5]) = (0x016E_FAB6, [0xE8, 0x15, 0x25, 0xB7, 0x01]);
const FILL: usize = 0x0326_1FD0;
/// In a scene: how many entries it can take, and how many it has.
const MOST: usize = 0x20;
const ENTRIES: usize = 0x24;
/// Which of [`ANGLES`] is for plants (title+0x3262c29: with the bit of +0x125 the one of +0x24, else +0x28).
const PLANTS: usize = 0;

/// The title's own for lamp shadows.
const SMALLEST: f32 = 0.5;
/// At this a thing is some four pixels across at 4K.
const LEAST: f32 = 0.05;

/// The image's base, the largest angle left, and whether every plant is in.
static IN_USE: OnceLock<(usize, f32, bool)> = OnceLock::new();
/// The scenes whose change has been told, a bit each.
static TOLD: AtomicU32 = AtomicU32::new(0);
/// In the same: that every plant is in. (There are three scenes.)
const PLANTS_TOLD: u32 = 1 << 30;

/// The angle for plants (+0x24) at the levels the consoles have.
const CONSOLE_ANGLE: f32 = 1.5;
/// The least reach of swaying plants, in metres: the title's own for the main scene at the highest level.
const SWAY_LEAST: f32 = 48.0;

/// What the plants of the main scene and the sun's give up, each from 0 (nothing) to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ease {
    /// From the smallest angle asked for toward [`CONSOLE_ANGLE`].
    thin: f32,
    /// From the title's reach for swaying toward the least one.
    still: f32,
}

impl Ease {
    /// How full the fuller of the two scenes is: tight from the second on, plenty of room under the first. Nothing
    /// changes in between, so it comes to rest.
    const FULL: (f32, f32) = (0.5, 0.75);
    /// The same for the structures made or brought up to date in a frame (550 on average in the city).
    const WORK: (f32, f32) = (700.0, 900.0);
    /// A frame's step: all of it in half a second at 35 frames, back in half a minute.
    const GIVE: f32 = 0.06;
    const TAKE: f32 = 0.001;

    fn next(self, full: f32, work: u32) -> Self {
        let step = |at: f32, is: f32, (plenty, tight): (f32, f32)| {
            let by = if is >= tight { Self::GIVE } else if is < plenty { -Self::TAKE } else { 0.0 };
            (at + by).clamp(0.0, 1.0)
        };
        Self { thin: step(self.thin, full, Self::FULL), still: step(self.still, work as f32, Self::WORK) }
    }

    /// The angle for plants where the title has `titles` and `ours` is asked for. Where the title's stands, so for the
    /// lamps, it stays.
    fn angle(self, titles: f32, ours: f32) -> f32 {
        if titles > ours { ours + (titles.max(CONSOLE_ANGLE) - ours) * self.thin } else { titles }
    }

    /// How far plants sway where the title has `titles`.
    fn sway(self, titles: f32, least: f32) -> f32 {
        if titles > least { titles + (least - titles) * self.still } else { titles }
    }
}

/// [`Ease`]'s two numbers (their bits), changed once a frame where the main scene's table is copied.
static EASE: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// Since then: how full the fuller of the two scenes became (its bits) and the most work counted.
static FULLEST: AtomicU32 = AtomicU32::new(0);
static MOST_WORK: AtomicU32 = AtomicU32::new(0);
/// Whether the angle follows the room, and the least reach for swaying (its bits; 0: the title's).
static ROOM_ASKED: AtomicBool = AtomicBool::new(false);
static SWAY_ASKED: AtomicU32 = AtomicU32::new(0);
/// Frames until the log is told again: a minute at 35.
static TELL_IN: AtomicU32 = AtomicU32::new(0);
const TELL_EVERY: u32 = 2_100;

fn ease() -> Ease {
    let [thin, still] = EASE.each_ref().map(|v| f32::from_bits(v.load(Ordering::Relaxed)));
    Ease { thin, still }
}

/// Whether `scene` is the main one, and whether it is one of the two.
///
/// # Safety
/// The title's image is mapped at `base`.
unsafe fn which(base: usize, scene: usize) -> (bool, bool) {
    // SAFETY: two variables of the title's, by contract.
    let [main, sun] = unsafe { [MAIN, SUN].map(|at| ((base + at) as *const usize).read()) };
    (scene == main, scene == main || scene == sun)
}

/// In place of the title's call that fills a scene: looks how full it has become and how much work there was. (The title
/// reads the count right behind this call itself, title+0x16efad6.)
unsafe extern "system" fn fill(scene: usize) {
    let Some(&(base, ..)) = IN_USE.get() else { return };
    // SAFETY: the function the title calls here, with its one argument.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(base + FILL)(scene) };
    // SAFETY: by `install` the image is mapped at `base`.
    if !unsafe { which(base, scene) }.1 {
        return;
    }
    // SAFETY: two numbers of the scene and one of the title's, on the thread that has just filled it.
    let ([most, entries], work) =
        unsafe { ([MOST, ENTRIES].map(|at| ((scene + at) as *const u32).read()), ((base + WORK) as *const u32).read()) };
    let full = entries as f32 / most.max(1) as f32;
    if full > f32::from_bits(FULLEST.load(Ordering::Relaxed)) {
        FULLEST.store(full.to_bits(), Ordering::Relaxed);
    }
    MOST_WORK.fetch_max(work, Ordering::Relaxed);
}

/// Once a frame: what follows from the last one.
fn step() {
    let (full, work) = (f32::from_bits(FULLEST.swap(0, Ordering::Relaxed)), MOST_WORK.swap(0, Ordering::Relaxed));
    let ease = ease().next(full, work);
    for (to, now) in EASE.iter().zip([ease.thin, ease.still]) {
        to.store(now.to_bits(), Ordering::Relaxed);
    }
    let left = TELL_IN.load(Ordering::Relaxed);
    if left == 0 && full > 0.0 {
        tracing::info!(full, work, ease.thin, ease.still, "ray tracing: how full the fuller scene is, the structures of the frame, and what plants give up for it (LARP_RT_ROOM, LARP_RT_SWAY)");
        TELL_IN.store(TELL_EVERY, Ordering::Relaxed);
    } else {
        TELL_IN.store(left.saturating_sub(1), Ordering::Relaxed);
    }
}

/// The least reach for swaying that `LARP_RT_SWAY` asks for; 0 leaves the title's.
fn sway_asked(value: Option<&str>) -> f32 {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => 0.0,
        Some(v) => v.parse().ok().filter(|m: &f32| m.is_finite() && *m > 0.0).unwrap_or(SWAY_LEAST),
        None => SWAY_LEAST,
    }
}

/// The angle `LARP_RT_SMALLEST` asks for; `None` leaves the title's.
fn asked(value: Option<&str>) -> Option<f32> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => None,
        Some(v) => Some(v.parse().ok().filter(|a: &f32| a.is_finite() && *a > 0.0).unwrap_or(SMALLEST).max(LEAST)),
        None => Some(SMALLEST),
    }
}

/// Whether a switch that is on by itself is on (`LARP_RT_EVERY_PLANT`, `LARP_RT_ROOM`).
fn on_unless_off(value: Option<&str>) -> bool {
    !matches!(value.map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("0" | "off" | "false" | "no"))
}

/// The angle to go by where the title has `titles`: never a larger one, and none where it has none.
fn within(titles: f32, largest: f32) -> f32 {
    if titles > largest { largest } else { titles }
}

unsafe extern "system" fn copy_table(scene: usize) {
    let Some(&(base, largest, every_plant)) = IN_USE.get() else { return };
    // SAFETY: the function the title calls here, with its one argument.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(base + COPY.0)(scene) };
    // SAFETY: the title's own variable in its mapped image; the number lies in the table it has just written, on the
    // thread that writes it, before anything of the frame reads it.
    unsafe {
        let cell = (scene + USED + PLANT_CELL) as *mut f32;
        if every_plant && scene == ((base + MAIN) as *const usize).read() && cell.read() > 0.0 {
            if TOLD.fetch_or(PLANTS_TOLD, Ordering::Relaxed) & PLANTS_TOLD == 0 {
                tracing::info!(cell = cell.read(), "ray tracing: every plant is in reflections and bounced light, not the largest of each cell (LARP_RT_EVERY_PLANT=0: the title's cells)");
            }
            cell.write(0.0);
        }
    }
    let angles = ANGLES.map(|at| (scene + USED + at) as *mut f32);
    // SAFETY: inside the table the title has just written at this place, on the thread that writes it, before
    // anything of the frame reads it.
    let titles = angles.map(|at| unsafe { at.read() });
    let mut ours = titles.map(|angle| within(angle, largest));
    // SAFETY: by `install` the image is mapped at `base`.
    let (main, linked) = unsafe { which(base, scene) };
    if main {
        step();
    }
    if linked && ROOM_ASKED.load(Ordering::Relaxed) {
        ours[PLANTS] = ease().angle(titles[PLANTS], ours[PLANTS]);
    }
    let least = f32::from_bits(SWAY_ASKED.load(Ordering::Relaxed));
    if linked && least > 0.0 {
        // SAFETY: in the same table as the angles.
        unsafe {
            let reach = (scene + USED + SWAY_REACH) as *mut f32;
            reach.write(ease().sway(reach.read(), least));
        }
    }
    if ours == titles {
        return;
    }
    for (at, angle) in angles.into_iter().zip(ours) {
        // SAFETY: as above.
        unsafe { at.write(angle) };
    }
    let number = scene.wrapping_sub(base + SCENES.0) / SCENES.1;
    let bit = 1u32 << number.min(31);
    if TOLD.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
        tracing::info!(scene = number, ?titles, ?ours, "ray tracing: smaller and farther things stay in this scene (LARP_RT_SMALLEST=off: the title's limits)");
    }
}

/// Changes the call in the image at `base`, if it is the build it is known for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    let largest = asked(std::env::var("LARP_RT_SMALLEST").ok().as_deref());
    let every_plant = on_unless_off(std::env::var("LARP_RT_EVERY_PLANT").ok().as_deref());
    if largest.is_none() {
        tracing::info!("ray tracing: the title's own limits for small and far things (LARP_RT_SMALLEST=off)");
        if !every_plant {
            return;
        }
    }
    // (No angle of the title's is larger than this one.)
    let largest = largest.unwrap_or(f32::INFINITY);
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD) || !is(CALL.0, &CALL.1) || !is(COPY.0, &COPY.1) {
        tracing::warn!("ray tracing: no place known in this build for the limits of small and far things; they stay the title's");
        return;
    }
    if IN_USE.set((base, largest, every_plant)).is_err() {
        return;
    }
    // SAFETY: a direct call in this exact image, compared above; the hook has the function's signature and calls
    // it; no title code runs yet.
    match unsafe { larp_loader::call_site(base + CALL.0, &CALL.1, copy_table as *const () as usize) } {
        Ok(()) => tracing::info!(largest, "ray tracing: things stay in shadows and reflections down to this angle (LARP_RT_SMALLEST)"),
        Err(e) => return tracing::warn!("ray tracing: the limits of small and far things not changed: {e}"),
    }
    let room = on_unless_off(std::env::var("LARP_RT_ROOM").ok().as_deref());
    let sway = sway_asked(std::env::var("LARP_RT_SWAY").ok().as_deref());
    if !room && sway == 0.0 {
        return tracing::info!("ray tracing: plants give nothing up where it gets tight (LARP_RT_ROOM=0, LARP_RT_SWAY=0)");
    }
    if !is(FILL_CALL.0, &FILL_CALL.1) {
        return tracing::warn!("ray tracing: no place known in this build for how full a scene is; plants give nothing up");
    }
    // SAFETY: as above.
    match unsafe { larp_loader::call_site(base + FILL_CALL.0, &FILL_CALL.1, fill as *const () as usize) } {
        Ok(()) => {
            ROOM_ASKED.store(room, Ordering::Relaxed);
            SWAY_ASKED.store(sway.to_bits(), Ordering::Relaxed);
            tracing::info!(room, sway, "ray tracing: far plants and their swaying go by how much there is room for (LARP_RT_ROOM, LARP_RT_SWAY)");
        }
        Err(e) => tracing::warn!("ray tracing: how full a scene is cannot be read: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_angle_grows_and_none_stays_none() {
        for (titles, ours) in [(1.5, 0.5), (1.25, 0.5), (1.0, 0.5), (0.75, 0.5), (0.5, 0.5), (0.25, 0.25), (0.0, 0.0)] {
            assert_eq!(within(titles, SMALLEST), ours, "{titles}");
        }
    }

    #[test]
    fn the_switch_is_the_lamps_angle_unless_it_says_otherwise() {
        assert_eq!([None, Some(""), Some("on"), Some("-1"), Some("nan"), Some("inf")].map(asked), [Some(SMALLEST); 6]);
        assert_eq!([Some("off"), Some(" OFF "), Some("0"), Some("no")].map(asked), [None; 4]);
        assert_eq!([Some("0.25"), Some(" 1 "), Some("0.001")].map(asked), [Some(0.25), Some(1.0), Some(LEAST)]);
    }

    #[test]
    fn every_plant_is_in_unless_the_switch_says_otherwise() {
        assert_eq!([None, Some(""), Some("1"), Some("on")].map(on_unless_off), [true; 4]);
        assert_eq!([Some("0"), Some(" Off "), Some("no")].map(on_unless_off), [false; 3]);
        assert_eq!([1.5, 0.75, 0.0].map(|angle| within(angle, f32::INFINITY)), [1.5, 0.75, 0.0], "the title's angles stay");
    }

    /// Runs `frames` frames at a place: how full the scene is by the angle for plants, and the work by how far they sway.
    fn run(from: Ease, frames: usize, full: impl Fn(f32) -> f32, work: impl Fn(f32) -> f32) -> Ease {
        (0..frames).fold(from, |ease, _| ease.next(full(ease.angle(1.0, SMALLEST)).min(1.0), work(ease.sway(128.0, SWAY_LEAST)).min(2_048.0) as u32))
    }

    #[test]
    fn a_wood_has_room_again_in_half_a_second_and_comes_to_rest() {
        // 5,000 other things, and far plants by the square of the angle: 32,000 entries at 1 degree, 128,000 at 0.5.
        let full = |angle: f32| (5_000.0 + 32_000.0 / angle.powi(2)) / 32_768.0;
        // 2,000 structures at 128 m, 400 of them not plants.
        let work = |reach: f32| 400.0 + 1_600.0 * (reach / 128.0).powi(2);
        let there = run(Ease::default(), 18, full, work);
        assert!(full(there.angle(1.0, SMALLEST)) < 0.75, "{there:?}");
        assert!(work(there.sway(128.0, SWAY_LEAST)) < 900.0, "{there:?}");
        assert_eq!(run(there, 5_000, full, work), there, "it rests");
        // More than fits at any angle: as on the consoles, no larger. The sun's scene has that angle by itself.
        let most = run(Ease::default(), 60, |_| 1.0, |_| 2_048.0);
        assert_eq!([1.0, 1.25, 1.5, 2.0].map(|titles| most.angle(titles, SMALLEST)), [1.5, 1.5, 1.5, 2.0]);
        assert_eq!([128.0, 48.0, 0.0].map(|titles| most.sway(titles, SWAY_LEAST)), [48.0, 48.0, 0.0]);
        // Out of it again: all back within 1,000 frames and some.
        assert_eq!(run(most, 1_050, |_| 0.2, |_| 300.0), Ease::default());
    }

    #[test]
    fn a_city_and_the_lamps_keep_what_they_have() {
        let city = run(Ease::default(), 5_000, |_| 0.6, |_| 850.0);
        assert_eq!((city.angle(1.0, SMALLEST), city.sway(128.0, SWAY_LEAST)), (SMALLEST, 128.0));
        let tight = Ease { thin: 1.0, still: 1.0 };
        assert_eq!([0.5, 0.25, 0.0].map(|titles| tight.angle(titles, within(titles, SMALLEST))), [0.5, 0.25, 0.0], "the title's own small ones");
        assert_eq!(tight.angle(1.0, within(1.0, f32::INFINITY)), 1.0, "LARP_RT_SMALLEST=off");
    }

    #[test]
    fn the_least_reach_for_swaying_is_the_titles_for_the_main_scene() {
        assert_eq!([None, Some(""), Some("on"), Some("-3"), Some("nan")].map(sway_asked), [SWAY_LEAST; 5]);
        assert_eq!([Some("0"), Some(" Off "), Some("64")].map(sway_asked), [0.0, 0.0, 64.0]);
    }

    #[test]
    fn the_call_that_fills_goes_to_the_collector() {
        let rel = i32::from_le_bytes(FILL_CALL.1[1..].try_into().unwrap());
        assert_eq!((FILL_CALL.0 + 5).wrapping_add_signed(rel as isize), FILL);
    }

    #[test]
    fn the_call_goes_to_the_function_that_copies_the_table() {
        let rel = i32::from_le_bytes(CALL.1[1..].try_into().unwrap());
        assert_eq!((CALL.0 + 5).wrapping_add_signed(rel as isize), COPY.0);
        let at = |i: usize| u32::from_le_bytes(COPY.1[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!((at(3), at(10), at(16)), (0x140, USED, 0x170));
        assert!(ANGLES.iter().all(|a| a + 4 <= at(16)));
    }

    /// A stand-in for the title: its copy, and a scene with the sun's table.
    #[test]
    fn the_copy_is_changed_and_the_titles_table_is_not() {
        let mut image = vec![0u8; MAIN + 0x1000];
        let base = image.as_mut_ptr() as usize;
        let code: [u8; 34] = [
            // lea rdx,[rcx+140h] ; add rcx,2B0h ; mov r8d,170h ; xchg rcx,r8 ; push rsi ; push rdi ; mov rsi,rdx ;
            0x48, 0x8D, 0x91, 0x40, 0x01, 0x00, 0x00, 0x48, 0x81, 0xC1, 0xB0, 0x02, 0x00, 0x00, 0x41, 0xB8, 0x70, 0x01,
            0x00, 0x00, 0x49, 0x87, 0xC8, 0x56, 0x57, 0x48, 0x89, 0xD6, 0x4C, 0x89, 0xC7, 0xF3, 0xA4, 0x5F,
        ];
        image[COPY.0..COPY.0 + code.len()].copy_from_slice(&code);
        // pop rsi ; ret
        image[COPY.0 + code.len()..COPY.0 + code.len() + 2].copy_from_slice(&[0x5E, 0xC3]);
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn VirtualProtect(at: usize, len: usize, to: u32, was: *mut u32) -> i32;
        }
        let mut was = 0;
        // SAFETY: memory of this test's own.
        assert_ne!(unsafe { VirtualProtect(base + COPY.0, code.len() + 2, 0x40, &mut was) }, 0);
        IN_USE.set((base, SMALLEST, true)).unwrap();
        let mut scene = vec![0f32; 0x460 / 4];
        scene[(0x140 + PLANT_CELL) / 4] = 5.0;
        for (at, angle) in ANGLES.into_iter().zip([1.5, 1.25, 0.0]) {
            scene[(0x140 + at) / 4] = angle;
        }
        scene[(0x140 + 0x40) / 4] = 600.0;
        // SAFETY: a scene of this test's own, as large as the title's.
        unsafe { copy_table(scene.as_mut_ptr() as usize) };
        assert_eq!(ANGLES.map(|at| scene[(USED + at) / 4]), [0.5, 0.5, 0.0]);
        assert_eq!(ANGLES.map(|at| scene[(0x140 + at) / 4]), [1.5, 1.25, 0.0], "the title's own table");
        assert_eq!(scene[(USED + 0x40) / 4], 600.0, "the rest is copied as it is");
        assert_eq!(scene[(USED + PLANT_CELL) / 4], 5.0, "another scene than the main one keeps its cells");
        // The same one as the main scene: no cells in the frame's copy, and the title's table as it was.
        scene[(0x140 + SWAY_REACH) / 4] = 128.0;
        let at = scene.as_mut_ptr() as usize;
        image[MAIN..MAIN + 8].copy_from_slice(&at.to_le_bytes());
        // SAFETY: as above.
        unsafe { copy_table(at) };
        assert_eq!([USED, 0x140].map(|table| scene[(table + PLANT_CELL) / 4]), [0.0, 5.0]);
        assert_eq!([0x24, SWAY_REACH].map(|at| scene[(USED + at) / 4]), [0.5, 128.0], "nothing given up unasked");
        // Full, and too much work, for as long as it takes: plants alone give way, in the frame's copy alone.
        ROOM_ASKED.store(true, Ordering::Relaxed);
        SWAY_ASKED.store(SWAY_LEAST.to_bits(), Ordering::Relaxed);
        for _ in 0..20 {
            FULLEST.store(1f32.to_bits(), Ordering::Relaxed);
            MOST_WORK.store(2_000, Ordering::Relaxed);
            // SAFETY: as above.
            unsafe { copy_table(at) };
        }
        assert_eq!([0x24, 0x28, SWAY_REACH].map(|at| scene[(USED + at) / 4]), [1.5, 0.5, 48.0]);
        assert_eq!([0x24, 0x28, SWAY_REACH].map(|at| scene[(0x140 + at) / 4]), [1.5, 1.25, 128.0], "the title's own table");
        // The sun's scene goes by the same numbers.
        image[MAIN..MAIN + 8].fill(0);
        image[SUN..SUN + 8].copy_from_slice(&at.to_le_bytes());
        // SAFETY: as above.
        unsafe { copy_table(at) };
        assert_eq!([0x24, 0x28, SWAY_REACH, PLANT_CELL].map(|at| scene[(USED + at) / 4]), [1.5, 0.5, 48.0, 5.0]);
        // SAFETY: as above.
        unsafe { VirtualProtect(base + COPY.0, code.len() + 2, was, &mut was) };
    }
}
