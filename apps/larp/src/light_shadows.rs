//! Ray-traced shadows for the title's lights that it does not mark as shadow casters.
//!
//! With ray-traced lamps the title gives a shadow to every light whose flags have one of the marks 0x180
//! (title+0x3282600). A few placed lights of some reach never get them, by the title's own data: neon tubes,
//! some coloured spots and small lamps, which then shine through cars and walls. (One 20 m spot under an
//! overpass is 88 degrees wide to each side and lit a car from all around.) Nor do many lights on vehicles: a
//! boat's blue spot of 11 m and the white ones over its deck. Most others without the marks are glows of 0.1
//! to 2 m, which reach no further than what they sit in; they are left out by their reach, and the weak ones
//! on vehicles (tail and position lights, 15 and less) by their strength. A light's strength is set before
//! its reach; in 2,800 recorded frames none passed a limit used here from one frame to the next, so no shadow
//! comes and goes by it.
//!
//! The title's three functions that make a frame's light from a placed one (title+0x13b5a0, +0x1f01a0,
//! +0x227b20) set its flags, then its reach, then a shadow number for those marked 0x40, and later take the
//! marks away again past the light's shadow distance. So the marks go in where the reach is set
//! ([`set_reach`]), and all that follows is the title's own. Its ray program has a case for each of the four
//! shapes; it marks points, spots and boxes itself, tubes never (as far as recorded).
//!
//! Such a light may sit inside what it is mounted on, as nothing showed it before; its rays therefore end
//! short of it ([`set_penumbra`], the first call after the title set that distance): 0.1 m, which is what the
//! title keeps from every light but a vehicle's when lamps are ray traced (title+0x2e85ab), and a tenth of
//! the reach for large placed ones. (A tenth for all let a floor spot of 4 m through the sofa over it.)
//!
//! One sort of lamp has the opposite fault: the large ones over the hall of a station (9 to 16 m, 3600, at
//! about (-1540, -225)) stand 0.18 to 0.35 m above its ceiling, and their rays end 0.1 m before them, so the
//! ceiling took all their light: the floor under them was black, while two lamps of 844 at the ceiling's own
//! height lit theirs. (Computed with the latter alone, that floor's brightness is the picture's to a tenth; with
//! the large ones let through, the black part would be the brightest.) (A shadow map leaves out what it sees from behind; a ray from the floor meets the
//! ceiling's front.) The title marks these itself. Among the large placed spots recorded, some 570, it writes
//! 0.1 m on that station's alone, and a second sort there, by its lifts, lacks one flag of theirs
//! ([`CEILING_FLAG`]). Their rays end a tenth of the reach before them ([`Rule::above_ceiling`]).
//! `LARP_LIGHT_SHADOWS_CEILING=off` leaves them dark.
//!
//! And one sort of weak light on vehicles casts after all: the tubes that light a boat's deck along its sides
//! (1 m, 0.6). A light without a shadow is held back only by what `CS_ScreenSpaceBentCones` finds blocked in the
//! picture right beside a point, so shoes on that deck had a dark hook a hand wide, apart from the shoe, in place
//! of a shadow ([`STRIPS`]; `LARP_LIGHT_SHADOWS_STRIPS=off`).
//!
//! `LARP_LIGHT_SHADOWS=off` leaves the lights as the title has them; a number is the part of the reach, in
//! percent, for all of them. `LARP_LIGHT_SHADOWS_RULE=strength` asks the same reach and strength of every
//! light, whatever it sits on. `LARP_LIGHT_SHADOWS_REACH` is the least reach in metres.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The calls of `set_reach(light, metres)`, title+0x4db6270.
const REACH_CALLS: [(usize, [u8; 5]); 3] = [
    (0x0013_BBB8, [0xE8, 0xB3, 0xA6, 0xC7, 0x04]),
    (0x001F_06CE, [0xE8, 0x9D, 0x5B, 0xBC, 0x04]),
    (0x0022_80A0, [0xE8, 0xCB, 0xE1, 0xB8, 0x04]),
];
/// The calls of `set_penumbra(light, value)`, title+0x55bf410, made for marked lights only.
const PENUMBRA_CALLS: [(usize, [u8; 5]); 3] = [
    (0x0013_BF32, [0xE8, 0xD9, 0x34, 0x48, 0x05]),
    (0x001F_0B72, [0xE8, 0x99, 0xE8, 0x3C, 0x05]),
    (0x0022_83E7, [0xE8, 0x24, 0x70, 0x39, 0x05]),
];
/// What the two functions do, whole: `vmovss [rcx+0x40], xmm1; ret` (behind a jump) and
/// `vmovss [rcx+0x378], xmm1; ret`.
const REACH_CODE: (usize, [u8; 6]) = (0x04E5_0C60, [0xC5, 0xFA, 0x11, 0x49, 0x40, 0xC3]);
const PENUMBRA_CODE: (usize, [u8; 9]) = (0x055B_F410, [0xC5, 0xFA, 0x11, 0x89, 0x78, 0x03, 0x00, 0x00, 0xC3]);
/// Whether lamps are ray traced: a byte that is not 0, or bit 0 of the one after it.
const TRACED: usize = 0x08D5_9C28;

/// In a light.
const REACH: usize = 0x40;
const POWER: usize = 0x44;
const FLAGS: usize = 0x7C;
const KIND: usize = 0x84;
/// Bit 0: the light was marked when it was made.
const MARKED: usize = 0x367;
/// How far from the light its shadow begins, in metres.
const NEAR: usize = 0x374;
const PENUMBRA: usize = 0x378;

/// Point, spot, tube, box.
const KINDS: [u32; 4] = [1, 2, 4, 32];
/// Casts shadows, from what stands and from what moves.
const MARKS: u32 = 0x40 | 0x80 | 0x100;
/// Lights of effects and cutscenes, and those that only draw a corona or show in reflections.
const OTHERS: u32 = 0x0202_8010;
/// A vehicle's light, and one that moves.
const MOVING: u32 = 0x0400_0008;
/// Both together: the light the title holds in front of the player's face.
const FILL: u32 = 0x4004;
/// What a light must have to be marked: metres, and the title's measure of strength.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Least {
    reach: f32,
    power: f32,
}
const PLACED: Least = Least { reach: 4.0, power: 0.0 };
const ON_VEHICLES: Least = Least { reach: 2.5, power: 50.0 };
/// The one measure for both under `LARP_LIGHT_SHADOWS_RULE=strength`. (Recorded lights of 2.5 m and more have
/// 15 and less, or 36 and more.)
const ALIKE: Least = Least { reach: 2.5, power: 30.0 };
/// A tube on a vehicle. (Read in the game: 1 m and 0.6 on a boat's deck.)
const STRIPS: Least = Least { reach: 0.9, power: 0.5 };
const TUBE: u32 = 4;
const ON_A_VEHICLE: u32 = 0x8;
/// How far before a light its rays end, in metres.
const GAP: f32 = 0.1;
/// From this reach on, a placed light's rays end a part of it before the light instead. (The 20 m spot is
/// 0.8 m behind its tube.)
const LARGE: f32 = 10.0;
const PART: f32 = 0.1;
/// The title's own lamps that stand above their ceiling: spots of this reach and more, with this distance.
const CEILING_REACH: f32 = 8.5;
const CEILING_GAP: std::ops::RangeInclusive<f32> = 0.095..=0.105;
/// Set on them, and not on the other lamps of that station with the same distance, which light what they are
/// to. (What the title means by it is not known.)
const CEILING_FLAG: u32 = 0x20;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rule {
    placed: Least,
    moving: Least,
    /// The part of the reach asked for by `LARP_LIGHT_SHADOWS`, for every light.
    part: Option<f32>,
    /// Whether the title's lamps above a ceiling shine through it.
    ceiling: bool,
    /// Whether tubes on vehicles cast from [`STRIPS`] on.
    strips: bool,
}

/// The image's base and the rule, set before the calls are changed.
static IN_USE: OnceLock<(usize, Rule)> = OnceLock::new();
thread_local! {
    /// The light this thread marked last, until its clearance is set.
    static OURS: Cell<usize> = const { Cell::new(0) };
}

impl Rule {
    /// The rule the three settings ask for; `None` leaves the lights alone. (`1` is on, as in the other
    /// switches.)
    fn asked(shadows: Option<&str>, rule: Option<&str>, reach: Option<&str>) -> Option<Self> {
        let word = |v: Option<&str>| v.map(|v| v.trim().to_ascii_lowercase());
        let number = |v: Option<&str>| v.and_then(|v| v.trim().parse::<f32>().ok());
        if matches!(word(shadows).as_deref(), Some("0" | "off" | "false" | "no")) {
            return None;
        }
        let part = number(shadows).filter(|p| (2.0..=90.0).contains(p)).map(|p| p / 100.0);
        let alike = word(rule).as_deref() == Some("strength");
        let (mut placed, mut moving) = if alike { (ALIKE, ALIKE) } else { (PLACED, ON_VEHICLES) };
        if let Some(reach) = number(reach).filter(|m| (0.5..=1000.0).contains(m)) {
            placed.reach = reach;
            if alike {
                moving.reach = reach;
            }
        }
        Some(Self { placed, moving, part, ceiling: true, strips: true })
    }

    /// The same with what `LARP_LIGHT_SHADOWS_CEILING` says.
    fn with_ceiling(self, value: Option<&str>) -> Self {
        let off = value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"));
        Self { ceiling: !off, ..self }
    }

    /// The same with what `LARP_LIGHT_SHADOWS_STRIPS` says.
    fn with_strips(self, value: Option<&str>) -> Self {
        let off = value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"));
        Self { strips: !off, ..self }
    }

    /// Whether a light the title marked itself, with `near` for its distance, is one that stands above the
    /// ceiling it shines through.
    fn above_ceiling(&self, kind: u32, flags: u32, reach: f32, near: f32) -> bool {
        self.ceiling
            && kind == 2
            && flags & (MOVING | OTHERS) == 0
            && flags & (MARKS & !0x40) != 0
            && flags & CEILING_FLAG != 0
            && reach >= CEILING_REACH
            && CEILING_GAP.contains(&near)
    }

    /// Whether a light the title just made is one to mark: one with none of the marks that lights up enough.
    fn marks(&self, kind: u32, flags: u32, reach: f32, power: f32) -> bool {
        let enough = |least: Least| reach >= least.reach && power >= least.power;
        let strip = self.strips && kind == TUBE && flags & ON_A_VEHICLE != 0;
        KINDS.contains(&kind)
            && flags & (MARKS | OTHERS) == 0
            && flags & FILL != FILL
            && (enough(if flags & MOVING != 0 { self.moving } else { self.placed }) || strip && enough(STRIPS))
    }

    /// How far before a light it marked the rays end.
    fn gap(&self, flags: u32, reach: f32) -> f32 {
        match self.part {
            Some(part) => reach * part,
            None if flags & MOVING == 0 && reach >= LARGE => reach * PART,
            None => GAP,
        }
    }
}

/// Sets the reach of a light the title is making, and the marks if `rule` has them for it; whether it has.
///
/// # Safety
/// `light` is a light (0x3D0 bytes, 16-aligned), this thread's alone, with its flags, kind and strength set.
unsafe fn reached(light: *mut u8, reach: f32, rule: Option<&Rule>) -> bool {
    // SAFETY: the caller's.
    unsafe {
        light.add(REACH).cast::<f32>().write(reach);
        let flags = light.add(FLAGS).cast::<u32>();
        let (kind, power) = (light.add(KIND).cast::<u32>().read(), light.add(POWER).cast::<f32>().read());
        let ours = rule.is_some_and(|rule| rule.marks(kind, flags.read(), reach, power));
        if ours {
            flags.write(flags.read() | MARKS);
            *light.add(MARKED) |= 1;
        }
        ours
    }
}

/// Moves the end of the rays away from a light [`reached`] marked.
///
/// # Safety
/// As for [`reached`], with its reach and its own distance set.
unsafe fn cleared(light: *mut u8, rule: &Rule) {
    // SAFETY: the caller's.
    unsafe {
        let near = light.add(NEAR).cast::<f32>();
        let (flags, reach) = (light.add(FLAGS).cast::<u32>().read(), light.add(REACH).cast::<f32>().read());
        near.write(near.read().max(rule.gap(flags, reach)));
    }
}

/// Moves the end of the rays of a lamp the title marked itself below the ceiling it stands above; whether it is
/// one.
///
/// # Safety
/// As for [`cleared`].
unsafe fn lowered(light: *mut u8, rule: &Rule) -> bool {
    // SAFETY: the caller's.
    unsafe {
        let near = light.add(NEAR).cast::<f32>();
        let word = |at: usize| light.add(at).cast::<u32>().read();
        let reach = light.add(REACH).cast::<f32>().read();
        let is = rule.above_ceiling(word(KIND), word(FLAGS), reach, near.read());
        if is {
            near.write(reach * PART);
        }
        is
    }
}

/// The rule while lamps are ray traced.
fn rule_now() -> Option<&'static Rule> {
    IN_USE.get().and_then(|(base, rule)| {
        let traced = (base + TRACED) as *const u8;
        // SAFETY: the two bytes are the title's own setting in its mapped image, read as it reads them.
        let on = unsafe { traced.read_volatile() != 0 || traced.add(1).read_volatile() & 1 != 0 };
        on.then_some(rule)
    })
}

/// In place of the title's `set_reach` where it makes a light: the reach, and the marks for one that is to
/// have them.
///
/// # Safety
/// Called only from [`REACH_CALLS`], with the title function's arguments.
unsafe extern "system" fn set_reach(light: *mut u8, reach: f32) {
    // SAFETY: a light the title is making; its flags, kind and strength are set just before.
    unsafe {
        let ours = reached(light, reach, rule_now());
        OURS.set(if ours { light as usize } else { 0 });
        if ours {
            static SAID: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
            let moving = light.add(FLAGS).cast::<u32>().read() & MOVING != 0;
            if !SAID[usize::from(moving)].swap(true, Relaxed) {
                let at = light.cast::<[f32; 3]>().read();
                let power = light.add(POWER).cast::<f32>().read();
                tracing::info!(?at, reach, power, moving, "lights: a light without shadow marks casts shadows now (said once for each sort)");
            }
        }
    }
}

/// In place of the title's `set_penumbra` where it makes a light: the value, and the clearance for one
/// [`set_reach`] marked.
///
/// # Safety
/// Called only from [`PENUMBRA_CALLS`], with the title function's arguments.
unsafe extern "system" fn set_penumbra(light: *mut u8, value: f32) {
    // SAFETY: as in `set_reach`; the title set the distance just before.
    unsafe {
        light.add(PENUMBRA).cast::<f32>().write(value);
        let ours = OURS.replace(0) == light as usize;
        if ours && let Some((_, rule)) = IN_USE.get() {
            cleared(light, rule);
        } else if !ours && let Some(rule) = rule_now() && lowered(light, rule) {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Relaxed) {
                let at = light.cast::<[f32; 3]>().read();
                tracing::info!(?at, "lights: a lamp above its ceiling shines through it now (said once; LARP_LIGHT_SHADOWS_CEILING=off leaves it dark)");
            }
        }
    }
}

/// Changes the calls in the image at `base`, if it is the build they are known for. Call before the title
/// runs.
pub fn install(blake3_hex: &str, base: usize) {
    let asked = |name: &str| std::env::var(name).ok();
    let rule = Rule::asked(
        asked("LARP_LIGHT_SHADOWS").as_deref(),
        asked("LARP_LIGHT_SHADOWS_RULE").as_deref(),
        asked("LARP_LIGHT_SHADOWS_REACH").as_deref(),
    )
    .map(|rule| rule.with_ceiling(asked("LARP_LIGHT_SHADOWS_CEILING").as_deref()))
    .map(|rule| rule.with_strips(asked("LARP_LIGHT_SHADOWS_STRIPS").as_deref()));
    let Some(rule) = rule else {
        tracing::info!("lights: those without shadow marks stay without shadows (LARP_LIGHT_SHADOWS=off)");
        return;
    };
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD)
        || !is(REACH_CODE.0, &REACH_CODE.1)
        || !is(PENUMBRA_CODE.0, &PENUMBRA_CODE.1)
        || !REACH_CALLS.iter().chain(&PENUMBRA_CALLS).all(|(at, call)| is(*at, call))
    {
        tracing::warn!("lights: no place known in this build for the shadow marks; the lights stay as the title has them");
        return;
    }
    if IN_USE.set((base, rule)).is_err() {
        return;
    }
    // (The clearance first: without it no light may be marked.)
    let penumbra = PENUMBRA_CALLS.iter().map(|c| (c, set_penumbra as *const () as usize));
    let reach = REACH_CALLS.iter().map(|c| (c, set_reach as *const () as usize));
    for ((at, call), hook) in penumbra.chain(reach) {
        // SAFETY: a direct call in this exact image, compared above; the hook does what the function it
        // stands in for does and has its signature; no title code runs yet.
        if let Err(e) = unsafe { larp_loader::call_site(base + at, call, hook) } {
            tracing::warn!("lights: the call at title+{at:#x} not changed: {e}; lights made there stay as the title has them");
            return;
        }
    }
    tracing::info!(?rule, "lights: those without shadow marks cast ray-traced shadows (LARP_LIGHT_SHADOWS=off leaves it out)");
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT: Rule = Rule { placed: PLACED, moving: ON_VEHICLES, part: None, ceiling: true, strips: true };
    const STRENGTH: Rule = Rule { placed: ALIKE, moving: ALIKE, part: None, ceiling: true, strips: true };

    #[test]
    fn lights_that_never_had_a_mark_and_light_up_enough() {
        // Read in the game: kind, flags, reach, strength; then whether the default and the one measure mark it.
        for (kind, flags, reach, power, default, strength, what) in [
            (2, 0x0024_0022, 20.0, 60.0, true, true, "the spot over the car"),
            (4, 0x0004_1002, 4.0, 45.0, true, true, "the neon tube before it"),
            (2, 0x0008_1002, 6.5, 100.0, true, true, "a coloured spot"),
            (32, 0x0004_1202, 4.0, 200.0, true, true, "a box"),
            (2, 0x0004_0022, 4.0, 125.0, true, true, "a floor spot under a plant"),
            (4, 0x0000_0022, 4.0, 0.5, true, false, "a tube that hardly shines"),
            (1, 0x0004_0222, 3.0, 298.0, false, true, "a small bright lamp"),
            (1, 0x0004_0022, 3.0, 7.0, false, false, "a small weak one"),
            (2, 0x042C_100A, 11.1, 178.0, true, true, "the boat's blue spot"),
            (2, 0x0404_102A, 2.8, 153.0, true, true, "a white one over its deck"),
            (2, 0x0404_102A, 4.0, 1050.0, true, true, "a beacon"),
            (2, 0x0004_102A, 4.0, 875.0, true, true, "the same, standing"),
            (2, 0x0404_102A, 1.8, 101.0, false, false, "a short one on the deck"),
            (2, 0x0424_102A, 9.2, 2.0, false, false, "a position light"),
            (2, 0x0400_102A, 2.5, 15.0, false, false, "a tail light"),
            (2, 0x0004_13C2, 35.0, 500.0, false, false, "a street lamp, marked"),
            (2, 0x0424_116A, 12.0, 500.0, false, false, "a headlight, marked"),
            (1, 0x0000_4004, 10.0, 60.0, false, false, "the player's fill light"),
            (1, 0x0400_4004, 10.0, 60.0, false, false, "the same, moving"),
            (1, 0x0000_0010, 12.0, 500.0, false, false, "crsN's lamps"),
            (1, 0x8420_0010, 5.0, 500.0, false, false, "sparks"),
            (1, 0x0004_0002, 0.1, 500.0, false, false, "a glow"),
            (8, 0x0000_0002, 20.0, 500.0, false, false, "no kind the ray program knows"),
        ] {
            assert_eq!(DEFAULT.marks(kind, flags, reach, power), default, "{what}");
            assert_eq!(STRENGTH.marks(kind, flags, reach, power), strength, "{what}, one measure");
        }
    }

    #[test]
    fn the_strips_along_a_boats_deck_cast_and_other_weak_lights_do_not() {
        for (kind, flags, reach, power, is, what) in [
            (4, 0x0404_1028, 1.0, 0.6, true, "the green strip"),
            (4, 0x0404_1028, 1.0, 0.1, false, "one that is as good as off"),
            (4, 0x0404_1028, 0.3, 5.0, false, "a glow"),
            (4, 0x0004_1022, 1.5, 5.0, false, "a neon tube on a wall"),
            (2, 0x0404_0008, 1.2, 0.6, false, "a small spot on the boat"),
            (2, 0x0424_1028, 7.4, 3.5, false, "its position light"),
            (4, 0x0404_11E8, 1.0, 0.6, false, "a strip that has the marks"),
        ] {
            assert_eq!(DEFAULT.marks(kind, flags, reach, power), is, "{what}");
            assert!(!DEFAULT.with_strips(Some(" Off ")).marks(kind, flags, reach, power), "{what}, off");
        }
        assert_eq!([None, Some("on"), Some("1")].map(|v| DEFAULT.with_strips(v)), [DEFAULT; 3]);
        assert_eq!(DEFAULT.gap(0x0404_1028, 1.0), 0.1);
    }

    #[test]
    fn the_rays_end_as_near_as_the_titles_own_but_for_large_placed_lights() {
        assert_eq!(DEFAULT.gap(0x0004_01E2, 4.0), 0.1, "the floor spot");
        assert_eq!(DEFAULT.gap(0x0024_01E2, 20.0), 2.0, "the spot behind its tube");
        assert_eq!(DEFAULT.gap(0x042C_11CA, 11.1), 0.1, "the boat's");
        let tenth = Rule { part: Some(0.1), ..DEFAULT };
        assert_eq!((tenth.gap(0x0004_01E2, 4.0), tenth.gap(0x042C_11CA, 20.0)), (0.4, 2.0), "as asked, for all");
    }

    #[test]
    fn only_the_lamps_above_their_ceiling_shine_through_it() {
        for (kind, flags, reach, near, is, what) in [
            (2, 0x0004_01E2, 16.0, 0.1, true, "the station's"),
            (2, 0x0004_01E2, 9.0, 0.1, true, "its smallest"),
            (2, 0x0004_01C2, 9.0, 0.1, false, "one by its lifts"),
            (2, 0x0004_11E1, 6.0, 0.2, false, "a lamp beside its doors"),
            (2, 0x0000_13C2, 25.0, 0.2, false, "a street lamp"),
            (2, 0x0004_11C2, 16.0, 0.01, false, "one with the least distance"),
            (2, 0x0004_11E1, 1.0, 0.1, false, "a glow"),
            (2, 0x0424_116A, 12.5, 0.1, false, "a headlight"),
            (1, 0x0004_01E2, 16.0, 0.1, false, "a point"),
            (2, 0x0004_0022, 16.0, 0.1, false, "one without the marks"),
        ] {
            assert_eq!(DEFAULT.above_ceiling(kind, flags, reach, near), is, "{what}");
            assert!(!DEFAULT.with_ceiling(Some("off")).above_ceiling(kind, flags, reach, near), "{what}, off");
        }
        assert_eq!(DEFAULT.with_ceiling(None), DEFAULT);
        assert_eq!(DEFAULT.with_ceiling(Some("1")), DEFAULT);
        #[repr(align(16))]
        struct Light([u8; 0x3D0]);
        let mut light = Light([0; 0x3D0]);
        let mut put = |at: usize, v: [u8; 4]| light.0[at..at + 4].copy_from_slice(&v);
        put(KIND, 2u32.to_le_bytes());
        put(FLAGS, 0x0004_01E2u32.to_le_bytes());
        put(REACH, 16.0f32.to_le_bytes());
        put(NEAR, 0.1f32.to_le_bytes());
        // SAFETY: a light of this test's own.
        assert!(unsafe { lowered(light.0.as_mut_ptr(), &DEFAULT) });
        assert_eq!(f32::from_le_bytes(light.0[NEAR..NEAR + 4].try_into().unwrap()), 1.6);
        // SAFETY: as above.
        assert!(!unsafe { lowered(light.0.as_mut_ptr(), &DEFAULT) }, "not twice");
    }

    #[test]
    fn the_switches_read_off_on_words_and_numbers() {
        for on in [None, Some("on"), Some("1"), Some("-3"), Some("nan"), Some("95")] {
            assert_eq!(Rule::asked(on, None, None), Some(DEFAULT), "{on:?}");
        }
        for off in ["0", " OFF ", "false", "no"] {
            assert_eq!(Rule::asked(Some(off), Some("strength"), Some("3")), None, "{off:?}");
        }
        assert_eq!(Rule::asked(Some("20"), None, None), Some(Rule { part: Some(0.2), ..DEFAULT }));
        assert_eq!(Rule::asked(None, Some(" Strength "), None), Some(STRENGTH));
        assert_eq!(Rule::asked(None, Some("kind"), None), Some(DEFAULT));
        let three = |least| Least { reach: 3.0, ..least };
        assert_eq!(Rule::asked(None, None, Some(" 3 ")), Some(Rule { placed: three(PLACED), ..DEFAULT }));
        assert_eq!(
            Rule::asked(None, Some("strength"), Some("3")),
            Some(Rule { placed: three(ALIKE), moving: three(ALIKE), part: None, ceiling: true, strips: true })
        );
        for other in ["", "0", "nan", "far"] {
            assert_eq!(Rule::asked(None, None, Some(other)), Some(DEFAULT), "{other:?}");
        }
    }

    /// Flags, mark, reach and distance of a light made as the title's functions make it.
    fn made(rule: Option<&Rule>, flags: u32, reach: f32, power: f32, near: f32) -> (u32, u8, f32, f32) {
        #[repr(align(16))]
        struct Light([u8; 0x3D0]);
        let mut light = Light([0; 0x3D0]);
        let at = light.0.as_mut_ptr();
        // SAFETY: a light's bytes.
        unsafe {
            at.add(KIND).cast::<u32>().write(2);
            at.add(FLAGS).cast::<u32>().write(flags);
            at.add(POWER).cast::<f32>().write(power);
            let ours = reached(at, reach, rule);
            at.add(NEAR).cast::<f32>().write(near);
            if ours {
                cleared(at, rule.unwrap());
            }
            (
                at.add(FLAGS).cast::<u32>().read(),
                *at.add(MARKED),
                at.add(REACH).cast::<f32>().read(),
                at.add(NEAR).cast::<f32>().read(),
            )
        }
    }

    #[test]
    fn a_light_gets_marks_and_a_gap_only_under_the_rule() {
        let on = Some(&DEFAULT);
        assert_eq!(made(on, 0x0024_0022, 20.0, 60.0, 0.01), (0x0024_01E2, 1, 20.0, 2.0));
        assert_eq!(made(on, 0x0004_0022, 4.0, 125.0, 0.01), (0x0004_01E2, 1, 4.0, 0.1));
        assert_eq!(made(on, 0x0004_0022, 4.0, 125.0, 0.3), (0x0004_01E2, 1, 4.0, 0.3), "its own, if larger");
        assert_eq!(made(on, 0x042C_100A, 11.1, 178.0, 0.01), (0x042C_11CA, 1, 11.1, 0.1));
        assert_eq!(made(on, 0x0004_13C2, 35.0, 500.0, 0.01), (0x0004_13C2, 0, 35.0, 0.01), "the title's own: as it was");
        assert_eq!(made(None, 0x0024_0022, 20.0, 60.0, 0.01), (0x0024_0022, 0, 20.0, 0.01), "shadow maps: as it was");
    }

    #[test]
    fn without_a_rule_in_use_the_hooks_do_what_the_title_does() {
        #[repr(align(16))]
        struct Light([u8; 0x3D0]);
        let mut light = Light([0; 0x3D0]);
        let at = light.0.as_mut_ptr();
        // SAFETY: a light's bytes; no rule is in use in the tests.
        unsafe {
            at.add(KIND).cast::<u32>().write(2);
            at.add(FLAGS).cast::<u32>().write(0x0024_0022);
            set_reach(at, 20.0);
            at.add(NEAR).cast::<f32>().write(0.01);
            set_penumbra(at, 0.25);
            assert_eq!(at.add(FLAGS).cast::<u32>().read(), 0x0024_0022);
            assert_eq!(at.add(REACH).cast::<f32>().read(), 20.0);
            assert_eq!(at.add(NEAR).cast::<f32>().read(), 0.01);
            assert_eq!(at.add(PENUMBRA).cast::<f32>().read(), 0.25);
        }
    }
}
