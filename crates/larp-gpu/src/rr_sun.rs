use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use std::sync::OnceLock;

use larp_shader::emit::sites::sun_shadows::{self, RR_ON, USER_SUN_RR, USER_SUN_SEED};
use larp_shader::emit::{HostShader, UserData};
use larp_shader::RootType;

/// The user-data kind of the extra rays a pixel of the sun's shadow traces
/// (`shaders/replace/sun_supersample.hlsli`, `sun_ss_rays`).
const USER_SUN_RAYS: u32 = 0x113;

/// The two tiled half-rate programs whose replacements run their full-rate siblings' code, and so take
/// ray reconstruction's words as those do.
const HALF_RATE_AT_FULL: [u64; 2] = [0xa41f_0b55_3a07_e79d, 0xffd9_788b_a9fe_c033];

/// `LARP_SUN_RAYS`: the rays a pixel of the ray-traced sun shadow traces with Fidelity's programs, 4 or 1;
/// `None` (`off`) leaves those programs out and the title's own run, translated.
fn rays(value: Option<&str>) -> Option<u32> {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "" | "4" | "on" => Some(4),
        "off" | "0" => None,
        text => match text.parse::<u32>() {
            Ok(n) if (1..=4).contains(&n) => Some(n),
            _ => {
                tracing::warn!("LARP_SUN_RAYS={text}: expected 1 to 4, or off; using 4");
                Some(4)
            }
        },
    }
}

fn chosen_rays() -> Option<u32> {
    static RAYS: OnceLock<Option<u32>> = OnceLock::new();
    *RAYS.get_or_init(|| {
        let rays = rays(std::env::var("LARP_SUN_RAYS").ok().as_deref());
        tracing::info!(?rays, "ray-traced sun shadows: rays a pixel (LARP_SUN_RAYS)");
        rays
    })
}

fn sun_program(hash: &str) -> Option<u64> {
    u64::from_str_radix(hash, 16).ok().filter(|&h| sun_shadows::is_sun_program(h))
}

/// Whether the replacement for `hash` is one of the sun's and `LARP_SUN_RAYS=off` leaves it out.
pub(crate) fn left_out(hash: &str) -> bool {
    sun_program(hash).is_some() && chosen_rays().is_none()
}

/// Declares, in the interface of a replaced sun program, the dwords its replacement reads beside the
/// title's: 2 the extra rays, and in a program that traces every pixel 0 ray reconstruction's word and 1
/// its seed. The title's programs read dword 4 and up.
pub(crate) fn declare(hash: &str, host: &mut HostShader) -> Result<(), String> {
    let Some(program) = sun_program(hash) else { return Ok(()) };
    let raw = sun_shadows::RR_PROGRAMS.contains(&program) || HALF_RATE_AT_FULL.contains(&program);
    let words = [(0, USER_SUN_RR, raw), (1, USER_SUN_SEED, raw), (2, USER_SUN_RAYS, true)];
    if let Some(u) = host.user_data.iter().find(|u| u.index < 4) {
        return Err(format!("the title's program reads user data {}, which the replacement takes for its own", u.index));
    }
    for (index, kind, _) in words.into_iter().filter(|w| w.2) {
        host.user_data.push(UserData { index, slot: 0, root: RootType::Other(kind), dword: 0, sparse: index });
    }
    Ok(())
}

/// Declares the two words of a lamp program that is made for ray reconstruction (`shaders/replace/lamp-rays`): 0 its
/// word, 1 its seed, as in the sun's.
pub(crate) fn declare_lamps(host: &mut HostShader) -> Result<(), String> {
    if let Some(u) = host.user_data.iter().find(|u| u.index < 2) {
        return Err(format!("the title's program reads user data {}, which the replacement takes for its own", u.index));
    }
    for (index, kind) in [(0, USER_SUN_RR), (1, USER_SUN_SEED)] {
        host.user_data.push(UserData { index, slot: 0, root: RootType::Other(kind), dword: 0, sparse: index });
    }
    Ok(())
}

struct Latch {
    rr_until: AtomicU64,
    upscales: AtomicU32,
}

impl Latch {
    const fn new() -> Self {
        Self { rr_until: AtomicU64::new(0), upscales: AtomicU32::new(0) }
    }

    fn upscaled(&self, frame: u64, by_rr: bool) {
        self.upscales.fetch_add(1, Ordering::Relaxed);
        self.rr_until.store(if by_rr { frame.saturating_add(2) } else { 0 }, Ordering::Relaxed);
    }

    fn word(&self, kind: u32, frame: u64, enabled: bool) -> Option<u32> {
        match kind {
            USER_SUN_RR => Some(if enabled && frame < self.rr_until.load(Ordering::Relaxed) { RR_ON } else { 0 }),
            USER_SUN_SEED => Some(self.upscales.load(Ordering::Relaxed)),
            _ => None,
        }
    }
}

static LATCH: Latch = Latch::new();

pub(crate) fn upscaled(by_rr: bool) {
    LATCH.upscaled(crate::frame::current(), by_rr);
}

pub(crate) fn word(kind: u32) -> Option<u32> {
    if kind == USER_SUN_RAYS {
        return Some(chosen_rays().map_or(0, |n| n - 1));
    }
    LATCH.word(kind, crate::frame::current(), sun_shadows::settings().rr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_are_four_unless_asked_and_off_leaves_the_programs_out() {
        for four in [None, Some(""), Some("4"), Some(" On "), Some("9"), Some("many")] {
            assert_eq!(rays(four), Some(4), "{four:?}");
        }
        assert_eq!(rays(Some("1")), Some(1));
        assert_eq!(rays(Some("2")), Some(2));
        assert_eq!(rays(Some("off")), None);
        assert_eq!(rays(Some("0")), None);
    }

    #[test]
    fn only_sun_programs_are_taken_for_the_suns() {
        assert!(sun_program("ffd9788ba9fec033").is_some());
        assert!(sun_program("693d1d787d4a22eb").is_some());
        assert!(sun_program("96ccb14ef981fd85").is_none());
        assert!(sun_program("not a hash").is_none());
        assert!(HALF_RATE_AT_FULL.iter().all(|&h| sun_shadows::is_sun_program(h) && !sun_shadows::RR_PROGRAMS.contains(&h)));
    }

    #[test]
    fn the_word_holds_for_the_frame_after_an_rr_upscale_only() {
        let l = Latch::new();
        assert_eq!(l.word(USER_SUN_RR, 0, true), Some(0));
        l.upscaled(10, true);
        assert_eq!(l.word(USER_SUN_RR, 10, true), Some(RR_ON));
        assert_eq!(l.word(USER_SUN_RR, 11, true), Some(RR_ON));
        assert_eq!(l.word(USER_SUN_RR, 12, true), Some(0));
        assert_eq!(l.word(USER_SUN_RR, 11, false), Some(0));
        l.upscaled(11, false);
        assert_eq!(l.word(USER_SUN_RR, 11, true), Some(0));
    }

    #[test]
    fn the_seed_counts_upscales_and_other_kinds_are_not_ours() {
        let l = Latch::new();
        assert_eq!(l.word(USER_SUN_SEED, 0, true), Some(0));
        l.upscaled(1, true);
        l.upscaled(2, false);
        assert_eq!(l.word(USER_SUN_SEED, 2, false), Some(2));
        assert_eq!(l.word(larp_shader::emit::USER_ZERO, 2, true), None);
        assert_eq!(l.word(USER_SUN_RR + 2, 2, true), None);
    }
}
