//! Things drop out of the ray-traced scenes far closer than they stop being drawn: their shadows and mirror images
//! pop in long after they do.
//!
//! The title keeps three scenes for its rays: the main one (reflections, bounced light, the sun's far rays;
//! title+0x8527dc8), the sun's own for its near rays (title+0x84d5f40) and the lamps'. Each has a table of limits.
//! The collector (title+0x3261fd0) leaves out a thing whose radius over its distance is under the tangent of an
//! angle from that table, for things that move (+0x24), things that stand (+0x28) and a marked few (+0x3c). For the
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

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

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

/// The title's own for lamp shadows.
const SMALLEST: f32 = 0.5;
/// At this a thing is some four pixels across at 4K.
const LEAST: f32 = 0.05;

/// The image's base and the largest angle left.
static IN_USE: OnceLock<(usize, f32)> = OnceLock::new();
/// The scenes whose change has been told, a bit each.
static TOLD: AtomicU32 = AtomicU32::new(0);

/// The angle `LARP_RT_SMALLEST` asks for; `None` leaves the title's.
fn asked(value: Option<&str>) -> Option<f32> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => None,
        Some(v) => Some(v.parse().ok().filter(|a: &f32| a.is_finite() && *a > 0.0).unwrap_or(SMALLEST).max(LEAST)),
        None => Some(SMALLEST),
    }
}

/// The angle to go by where the title has `titles`: never a larger one, and none where it has none.
fn within(titles: f32, largest: f32) -> f32 {
    if titles > largest { largest } else { titles }
}

unsafe extern "system" fn copy_table(scene: usize) {
    let Some(&(base, largest)) = IN_USE.get() else { return };
    // SAFETY: the function the title calls here, with its one argument.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(base + COPY.0)(scene) };
    let angles = ANGLES.map(|at| (scene + USED + at) as *mut f32);
    // SAFETY: inside the table the title has just written at this place, on the thread that writes it, before
    // anything of the frame reads it.
    let titles = angles.map(|at| unsafe { at.read() });
    let ours = titles.map(|angle| within(angle, largest));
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
    let Some(largest) = asked(std::env::var("LARP_RT_SMALLEST").ok().as_deref()) else {
        tracing::info!("ray tracing: the title's own limits for small and far things (LARP_RT_SMALLEST=off)");
        return;
    };
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD) || !is(CALL.0, &CALL.1) || !is(COPY.0, &COPY.1) {
        tracing::warn!("ray tracing: no place known in this build for the limits of small and far things; they stay the title's");
        return;
    }
    if IN_USE.set((base, largest)).is_err() {
        return;
    }
    // SAFETY: a direct call in this exact image, compared above; the hook has the function's signature and calls
    // it; no title code runs yet.
    match unsafe { larp_loader::call_site(base + CALL.0, &CALL.1, copy_table as *const () as usize) } {
        Ok(()) => tracing::info!(largest, "ray tracing: things stay in shadows and reflections down to this angle (LARP_RT_SMALLEST)"),
        Err(e) => tracing::warn!("ray tracing: the limits of small and far things not changed: {e}"),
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
        let mut image = vec![0u8; COPY.0 + 0x1000];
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
        IN_USE.set((base, SMALLEST)).unwrap();
        let mut scene = vec![0f32; 0x460 / 4];
        for (at, angle) in ANGLES.into_iter().zip([1.5, 1.25, 0.0]) {
            scene[(0x140 + at) / 4] = angle;
        }
        scene[(0x140 + 0x40) / 4] = 600.0;
        // SAFETY: a scene of this test's own, as large as the title's.
        unsafe { copy_table(scene.as_mut_ptr() as usize) };
        assert_eq!(ANGLES.map(|at| scene[(USED + at) / 4]), [0.5, 0.5, 0.0]);
        assert_eq!(ANGLES.map(|at| scene[(0x140 + at) / 4]), [1.5, 1.25, 0.0], "the title's own table");
        assert_eq!(scene[(USED + 0x40) / 4], 600.0, "the rest is copied as it is");
        // SAFETY: as above.
        unsafe { VirtualProtect(base + COPY.0, code.len() + 2, was, &mut was) };
    }
}
