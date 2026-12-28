//! From how far away roads, ground and buildings ask for their textures.
//!
//! Before a thing of the map asks for its textures, the title looks whether it is near enough (title+0x4e99c30), and
//! what a thing that passed asks for goes by its distance too. For the two kinds the map is mostly made of it takes a
//! limit of the thing's own, and that is no measure of what one can see: 5 to 25 m for most pieces of 250 m a side.
//! It stands in four places, and all of them have to let a thing through:
//!
//! * kind 12 (buildings, ground): `limit^2 >= distance^2 x the view's number` (title+0x4e9a440). That number is larger
//!   for a finer picture, so a finer picture asks from nearer;
//! * kind 12 with a tree of its parts, which is nearly all that are large: some part has to lie within the limit of the
//!   camera (title+0x4e9a620). Within 300 m of one street 571 of 709 did not;
//! * kind 13 (roads, far buildings): twice the limit, on a way of its own (title+0x4e99da6), 10 m for most;
//! * the level asked for (title+0x4fd0680): where the title finds no size for a texture, the finest level goes as far
//!   as a quarter of the limit times the setting `tex_lod_scale_global`, each coarser one twice as far.
//!
//! Zoomed in, the view's numbers grow and the same things pass: sharp in the zoom, coarse again after it.
//!
//! Here the two calls of the first function go to [`near_enough`], which asks the title and then lets through what
//! is nearer than a least distance, by the box of the thing and by its parts. The two calls of the last go to
//! [`limits`], which takes a quarter, a half and all of that distance as the least for the levels. Where the size of a
//! texture is known the level still goes by the size on the screen.
//!
//! `LARP_TEXTURE_ASK=0` leaves it all to the title; another number is the least distance in metres (`20` .. `2000`).

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// `near(thing, view, kind, type, distance)`, its beginning, and its calls.
const NEAR: (usize, [u8; 6]) = (0x04E9_9C30, [0x41, 0x56, 0x56, 0x57, 0x55, 0x53]);
const NEAR_CALLS: [usize; 2] = [0x0220_1494, 0x0220_16EE];
/// `limits(thing, view, kind, .., .., &(limits, how many))`, squares of the distances of the levels, the finest first.
const LIMITS: (usize, [u8; 6]) = (0x04FD_0680, [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC]);
const LIMITS_CALLS: [usize; 2] = [0x021F_A31B, 0x04FD_05CA];
/// `any(parts, &(x, y, z, radius))`: whether a part of a thing is within a sphere.
const PARTS: (usize, [u8; 6]) = (0x04E9_A620, [0x48, 0x83, 0xEC, 0x48, 0xC5, 0xF8]);

/// The two kinds.
const KINDS: std::ops::RangeInclusive<u32> = 12..=13;
/// In a thing: its parts, and the upper and the lower corner of its box. In a view: where the camera is.
const PARTS_AT: usize = 0xE0;
const BOX_AT: [usize; 2] = [0xF0, 0x100];
const CAMERA_AT: usize = 0xBE0;

/// Nearer than this, in metres, all of them ask.
const LEAST: f32 = 300.0;
/// The same while the places for textures run short ([`hold_back`]).
const LEAST_WHILE_TIGHT: f32 = 60.0;

type Near = unsafe extern "system" fn(*const u8, *const u8, u32, u32, f32) -> u8;
type Parts = unsafe extern "system" fn(*const u8, *const [f32; 4]) -> u8;
type Limits = unsafe extern "system" fn(*const u8, *const u8, u32, u32, u32, *const Levels);

#[repr(C)]
struct Levels {
    squares: *mut f32,
    count: u32,
}

/// The image's base, and the least distance now and as asked for; 0 before.
static BASE: AtomicUsize = AtomicUsize::new(0);
static NOW: AtomicU32 = AtomicU32::new(0);
static ASKED: AtomicU32 = AtomicU32::new(0);

/// The least distance `LARP_TEXTURE_ASK` asks for; `None` leaves the title's.
fn asked(value: Option<&str>) -> Option<f32> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => None,
        Some(v) => Some(v.parse().ok().filter(|n: &f32| n.is_finite() && *n > 0.0).unwrap_or(LEAST).clamp(20.0, 2000.0)),
        None => Some(LEAST),
    }
}

/// Lets roads and buildings ask from less far (`back`), or from as far as was asked for again.
pub fn hold_back(back: bool) {
    let far = f32::from_bits(ASKED.load(Relaxed));
    NOW.store(if back { far.min(LEAST_WHILE_TIGHT) } else { far }.to_bits(), Relaxed);
}

/// The square of the distance from `from` to the box between two corners; 0 inside it.
fn to_box([high, low]: [[f32; 3]; 2], from: [f32; 3]) -> f32 {
    (0..3).map(|i| (low[i].min(high[i]) - from[i]).max(from[i] - high[i].max(low[i])).max(0.0)).map(|d| d * d).sum()
}

/// Whether a thing at `thing` that the title found too far for `view` is within `least` metres, itself and, where it
/// has them, one of its parts by `any`.
///
/// # Safety
/// The title's thing and view, or as much memory of our own.
unsafe fn within(thing: *const u8, view: *const u8, least: f32, any: impl FnOnce(*const u8, [f32; 4]) -> bool) -> bool {
    // SAFETY: the caller's; the title reads the same places in the function that was asked first.
    let at = |from: *const u8, offset: usize| unsafe { from.add(offset).cast::<[f32; 3]>().read_unaligned() };
    let camera = at(view, CAMERA_AT);
    let corners = BOX_AT.map(|corner| at(thing, corner));
    let numbers = corners.iter().chain([&camera]).flatten().all(|n| n.is_finite());
    if !numbers || to_box(corners, camera) > least * least {
        return false;
    }
    // SAFETY: as above.
    let parts = unsafe { thing.add(PARTS_AT).cast::<*const u8>().read_unaligned() };
    parts.is_null() || any(parts, [camera[0], camera[1], camera[2], least])
}

unsafe extern "system" fn near_enough(thing: *const u8, view: *const u8, kind: u32, class: u32, distance: f32) -> u8 {
    let base = BASE.load(Relaxed);
    // SAFETY: the function this call was made for, with its own arguments.
    let title = unsafe { std::mem::transmute::<usize, Near>(base + NEAR.0)(thing, view, kind, class, distance) };
    let least = f32::from_bits(NOW.load(Relaxed));
    if title != 0 || !KINDS.contains(&kind) || least <= 0.0 || thing.is_null() || view.is_null() {
        return title;
    }
    let any = |parts: *const u8, sphere: [f32; 4]| {
        let sphere = Aligned(sphere);
        // SAFETY: the title's function on the title's parts, as it is called behind the test that failed.
        unsafe { std::mem::transmute::<usize, Parts>(base + PARTS.0)(parts, &sphere.0) != 0 }
    };
    // SAFETY: the title's own thing and view, read by the function above a moment ago.
    u8::from(unsafe { within(thing, view, least, any) })
}

/// The title reads the sphere as one register.
#[repr(align(16))]
struct Aligned([f32; 4]);

/// The least squares for `count` levels: all of `least` for the last, half as far for each finer one.
fn at_least(squares: &mut [f32], least: f32) {
    let mut far = least;
    for square in squares.iter_mut().rev() {
        *square = square.max(far * far);
        far *= 0.5;
    }
}

unsafe extern "system" fn limits(thing: *const u8, view: *const u8, kind: u32, a: u32, b: u32, out: *const Levels) {
    // SAFETY: the function this call was made for, with its own arguments.
    unsafe { std::mem::transmute::<usize, Limits>(BASE.load(Relaxed) + LIMITS.0)(thing, view, kind, a, b, out) };
    let least = f32::from_bits(NOW.load(Relaxed));
    if !KINDS.contains(&kind) || least <= 0.0 || out.is_null() {
        return;
    }
    // SAFETY: the caller's own room, which the title wrote three numbers to just now.
    unsafe {
        if !(*out).squares.is_null() && (*out).count == 3 {
            at_least(std::slice::from_raw_parts_mut((*out).squares, 3), least);
        }
    }
}

/// `call to` at `at`, as the title has it.
fn call(at: usize, to: usize) -> [u8; 5] {
    let mut code = [0xE8, 0, 0, 0, 0];
    code[1..].copy_from_slice(&(to.wrapping_sub(at + 5) as i32).to_le_bytes());
    code
}

/// Changes the four calls in the image at `base`, if it is the build they are known for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    let Some(least) = asked(std::env::var("LARP_TEXTURE_ASK").ok().as_deref()) else {
        tracing::info!("textures: roads and buildings ask from the title's distance (LARP_TEXTURE_ASK=0)");
        return;
    };
    let calls = NEAR_CALLS
        .map(|at| (at, NEAR.0, near_enough as *const () as usize))
        .into_iter()
        .chain(LIMITS_CALLS.map(|at| (at, LIMITS.0, limits as *const () as usize)));
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD)
        || ![NEAR, LIMITS, PARTS].iter().all(|(at, code)| is(*at, code))
        || !calls.clone().all(|(at, to, _)| is(at, &call(at, to)))
    {
        tracing::warn!("textures: no place known in this build for how far roads and buildings ask from; it stays the title's");
        return;
    }
    BASE.store(base, Relaxed);
    ASKED.store(least.to_bits(), Relaxed);
    NOW.store(least.to_bits(), Relaxed);
    let mut changed = 0;
    for (at, to, ours) in calls {
        // SAFETY: a whole call in this exact image, compared above, for one of the same signature; no title code runs yet.
        match unsafe { larp_loader::call_site(base + at, &call(at, to), ours) } {
            Ok(()) => changed += 1,
            Err(e) => tracing::warn!("textures: the call at title+{at:#x} for how far roads and buildings ask from not changed: {e}"),
        }
    }
    tracing::info!(least_m = least, changed, "textures: roads, ground and buildings ask from at least this far (LARP_TEXTURE_ASK)");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thing with its box and its parts, and a view with its camera.
    fn made(high: [f32; 3], low: [f32; 3], parts: usize, camera: [f32; 3]) -> (Vec<u8>, Vec<u8>) {
        let (mut thing, mut view) = (vec![0u8; 0x120], vec![0u8; 0xC50]);
        let put = |to: &mut [u8], at: usize, v: [f32; 3]| v.iter().enumerate().for_each(|(i, n)| to[at + 4 * i..][..4].copy_from_slice(&n.to_le_bytes()));
        put(&mut thing, BOX_AT[0], high);
        put(&mut thing, BOX_AT[1], low);
        thing[PARTS_AT..][..8].copy_from_slice(&parts.to_le_bytes());
        put(&mut view, CAMERA_AT, camera);
        (thing, view)
    }

    #[test]
    fn a_road_is_near_by_its_box_from_every_side() {
        let road = [[100.0, 50.0, 2.0], [-100.0, -50.0, 0.0]];
        assert_eq!(to_box(road, [0.0, 0.0, 1.0]), 0.0);
        assert_eq!((to_box(road, [130.0, 0.0, 1.0]), to_box(road, [-103.0, -54.0, 1.0])), (900.0, 25.0));
        // The corners the other way round.
        assert_eq!(to_box([road[1], road[0]], [130.0, 0.0, 1.0]), 900.0);
    }

    #[test]
    fn a_thing_without_parts_goes_by_its_box_and_one_with_them_by_both() {
        let near = |parts: usize, x: f32, any: bool| {
            let (thing, view) = made([10.0, 10.0, 10.0], [0.0, 0.0, 0.0], parts, [x, 5.0, 5.0]);
            let mut seen = None;
            // SAFETY: memory of our own, as long as what is read of it.
            let is = unsafe { within(thing.as_ptr(), view.as_ptr(), 300.0, |parts, sphere| { seen = Some((parts as usize, sphere)); any }) };
            (is, seen)
        };
        assert_eq!(near(0, 310.0, false), (true, None));
        assert_eq!(near(0, 311.0, true), (false, None));
        let sphere = Some((0x1000, [200.0, 5.0, 5.0, 300.0]));
        assert_eq!((near(0x1000, 200.0, true), near(0x1000, 200.0, false)), ((true, sphere), (false, sphere)));
        // Too far by the box: the parts are not looked at. What is no number is not near.
        assert_eq!(near(0x1000, 400.0, true), (false, None));
        assert_eq!(near(0, f32::NAN, true).0, false);
    }

    #[test]
    fn the_levels_reach_a_quarter_a_half_and_all_of_it_and_longer_ones_stay() {
        // Twice a limit of 5 m with a scale of 4: 10, 20 and 40 m.
        let mut road = [100.0, 400.0, 1600.0];
        at_least(&mut road, 300.0);
        assert_eq!(road.map(f32::sqrt), [75.0, 150.0, 300.0]);
        let mut far = [200.0f32 * 200.0, 400.0 * 400.0, 800.0 * 800.0];
        at_least(&mut far, 300.0);
        assert_eq!(far.map(f32::sqrt), [200.0, 400.0, 800.0]);
    }

    #[test]
    fn each_call_is_the_titles_own() {
        assert_eq!(call(0x0220_1494, NEAR.0), [0xE8, 0x97, 0x87, 0xC9, 0x02]);
        for at in NEAR_CALLS.into_iter().chain(LIMITS_CALLS) {
            for to in [NEAR.0, LIMITS.0] {
                let code = call(at, to);
                assert_eq!((at + 5) as i64 + i64::from(i32::from_le_bytes(code[1..].try_into().unwrap())), to as i64);
            }
        }
    }

    #[test]
    fn it_gives_way_and_comes_back() {
        ASKED.store(300.0f32.to_bits(), Relaxed);
        hold_back(true);
        assert_eq!(f32::from_bits(NOW.load(Relaxed)), 60.0);
        hold_back(false);
        assert_eq!(f32::from_bits(NOW.load(Relaxed)), 300.0);
        ASKED.store(40.0f32.to_bits(), Relaxed);
        hold_back(true);
        assert_eq!(f32::from_bits(NOW.load(Relaxed)), 40.0);
    }

    #[test]
    fn three_hundred_metres_unless_a_number_or_off_is_asked_for() {
        assert_eq!((asked(None), asked(Some("on"))), (Some(300.0), Some(300.0)));
        assert_eq!((asked(Some(" 150 ")), asked(Some("4")), asked(Some("9999"))), (Some(150.0), Some(20.0), Some(2000.0)));
        for off in ["0", "off", "False", "no"] {
            assert_eq!(asked(Some(off)), None, "{off}");
        }
    }
}
