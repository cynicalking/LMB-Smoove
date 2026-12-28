//! Streamed textures as detailed behind an upscaler as without one (`LARP_TEXTURES_FOR_OUTPUT`).
//!
//! The title works out how large a thing is on the screen from the size it draws at, and from that how far away it
//! loads which level of a texture, and how far away any at all. Behind an upscaler every step so comes nearer by the
//! render scale: with 2560x1440 drawn for 3840x2160 at two thirds of the distance. Its own term for an upscaler is held
//! at 1 at every setting of its texture streaming. Here the calculation gets the size of the output ([`size`], read by
//! `apps/larp` `texture_reach.rs`), and comes out as it does without an upscaler, never farther.
//!
//! More levels are more memory, on the card and in the PC. So this gives way before anything else does ([`GiveWay`]):
//! to half of it, then to none, while the card's use is past its target, the title's pool refuses loads or the PC's
//! memory is short; and it comes back a step at a time once there has been room for a while. The streaming pressure
//! ([`super::pressure_tick`]) takes its levels off whatever comes out of this, so it keeps the last word.
//!
//! The giving way is Suspect 2.2.1's (crates/suspect-gpu/src/cardmem/outputdetail.rs), whose factor is after pull
//! request 673 of larp-more-better; GPL-3.0-or-later. Suspect corrects the choice of the level alone, not the distance
//! up to which textures are asked for.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use super::{Headroom, LookState};

/// `LARP_TEXTURES_FOR_OUTPUT` (default on; `0` turns it off).
pub fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| parse(std::env::var("LARP_TEXTURES_FOR_OUTPUT").ok().as_deref()))
}

fn parse(value: Option<&str>) -> bool {
    !matches!(value.map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("0" | "off" | "false" | "no"))
}

/// Steps given away now ([`GiveWay`]).
static GIVEN: AtomicU32 = AtomicU32::new(0);

/// Whether detail is being given away for memory now (never without `LARP_TEXTURES_FOR_OUTPUT`, whose look at the
/// memory this is).
pub fn giving_way() -> bool {
    GIVEN.load(Relaxed) != 0
}

/// The size a view of `drawn` pixels is to be measured at: the output's while it is the one an upscaler of ours enlarges,
/// between the two while half is given away; any other view (a mirror, a shadow map, the title's own upscaler) its own.
pub fn size(drawn: [u32; 2]) -> [u32; 2] {
    let sizes = if crate::dlss::upscaler_mode() == crate::dlss::OWN { None } else { crate::dlss::live_sizes() };
    size_from(drawn, sizes, GIVEN.load(Relaxed))
}

fn size_from(drawn: [u32; 2], live: Option<([u32; 2], [u32; 2])>, given: u32) -> [u32; 2] {
    let Some((render, output)) = live else { return drawn };
    let main = std::array::from_fn::<bool, 2, _>(|i| drawn[i].abs_diff(render[i]) * 50 <= render[i]);
    if main != [true; 2] || output[0] <= drawn[0] || output[1] <= drawn[1] {
        return drawn;
    }
    match given {
        0 => output,
        1 => std::array::from_fn(|i| (f64::from(drawn[i]) * f64::from(output[i])).sqrt() as u32),
        _ => drawn,
    }
}

/// How many steps the correction gives way in: whole, half, none.
const MOST_GIVEN: u32 = 2;

/// How the memory stands for the streamed textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Memory {
    /// The next frames' textures fit.
    Room,
    /// They may not: what there is stays, and nothing comes back.
    Near,
    /// The card is past its target, the title's pool refuses loads, or the
    /// PC's free memory is low.
    Short,
    /// The card is past its budget: the system moves memory to the PC's.
    Over,
}

/// The PC's free memory under which it counts as short, as for the other
/// caches (`crate::host::ram_idle_ms`), and what is to be free again.
const RAM_SHORT: u64 = 2 << 30;
const RAM_ROOM: u64 = 3 << 30;

fn memory(state: LookState, headroom: Headroom, pressure: u32, ram: Option<u64>) -> Memory {
    if state == LookState::PastBudget {
        Memory::Over
    } else if state == LookState::PastTarget || pressure > 0 || ram.is_some_and(|free| free < RAM_SHORT) {
        Memory::Short
    } else if matches!(headroom, Headroom::NearTarget | Headroom::PastTarget) || ram.is_some_and(|free| free < RAM_ROOM) {
        Memory::Near
    } else {
        Memory::Room
    }
}

/// Frames in a row of short memory before a step is given, and the frames a
/// step has to show in the card's use before the next.
const HOT_FRAMES: u32 = 8;
const SETTLE_FRAMES: u32 = 120;
/// Frames in a row with room before a step comes back (ten seconds at 60),
/// doubled each time one that came back is given again within
/// [`UNDONE_FRAMES`], up to [`MOST_BOUNCES`] doublings (five minutes).
const CALM_FRAMES: u32 = 600;
const UNDONE_FRAMES: u32 = 3600;
const MOST_BOUNCES: u32 = 5;

/// How much of the correction is given away now, stepped once a frame.
#[derive(Debug, Clone, Copy)]
struct GiveWay {
    given: u32,
    hot: u32,
    calm: u32,
    since: u32,
    came_back: bool,
    bounces: u32,
}

impl GiveWay {
    const NEW: GiveWay = GiveWay { given: 0, hot: 0, calm: 0, since: SETTLE_FRAMES, came_back: false, bounces: 0 };

    fn step(&mut self, memory: Memory) -> u32 {
        self.since = self.since.saturating_add(1);
        self.hot = if matches!(memory, Memory::Short | Memory::Over) { self.hot.saturating_add(1) } else { 0 };
        self.calm = if memory == Memory::Room { self.calm.saturating_add(1) } else { 0 };
        let over = memory == Memory::Over;
        if self.given < MOST_GIVEN && self.hot >= HOT_FRAMES && (over || self.since >= SETTLE_FRAMES) {
            if self.came_back {
                self.bounces = if self.since <= UNDONE_FRAMES { (self.bounces + 1).min(MOST_BOUNCES) } else { 0 };
            }
            self.given = if over { MOST_GIVEN } else { self.given + 1 };
            (self.hot, self.calm, self.since, self.came_back) = (0, 0, 0, false);
        } else if self.given > 0 && self.calm >= CALM_FRAMES << self.bounces {
            self.given -= 1;
            (self.hot, self.calm, self.since, self.came_back) = (0, 0, 0, true);
        }
        self.given
    }
}

struct State {
    frame: u64,
    way: GiveWay,
    /// The PC's free memory at the last look, and the frames to the next.
    ram: Option<u64>,
    ram_in: u32,
}

/// Frames between two looks at the PC's free memory.
const RAM_LOOK_FRAMES: u32 = 60;

/// Steps the giving way for the title's frame `frame` as it begins (`crate::frame`), after the pressure's step. A
/// second call for the same frame does nothing.
pub(crate) fn tick(frame: u64) {
    static STATE: Mutex<State> = Mutex::new(State { frame: u64::MAX, way: GiveWay::NEW, ram: None, ram_in: 0 });
    if !wanted() {
        return;
    }
    let Ok(mut s) = STATE.try_lock() else { return };
    if s.frame == frame {
        return;
    }
    s.frame = frame;
    s.ram_in = s.ram_in.saturating_sub(1);
    if s.ram_in == 0 {
        s.ram_in = RAM_LOOK_FRAMES;
        s.ram = crate::host::available_physical_ram();
    }
    let look = super::look_state_for_pressure(super::look_state(), crate::poolheap::has_replaced());
    let ram = s.ram;
    let given = s.way.step(memory(look, super::headroom(), super::pressure_level(), ram));
    drop(s);
    if GIVEN.swap(given, Relaxed) != given {
        tracing::info!(
            given,
            "card memory: {given} of {MOST_GIVEN} steps of the distant textures' detail given up for memory (LARP_TEXTURES_FOR_OUTPUT)"
        );
    }
}

/// This part of the memory account's line; empty while nothing is given up.
pub(super) fn summary_line() -> String {
    match GIVEN.load(Relaxed) {
        0 => String::new(),
        given => format!("; distant textures: {given} of {MOST_GIVEN} steps of the output's detail given up for memory"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    fn run(way: &mut GiveWay, memory: Memory, frames: u32) -> u32 {
        (0..frames).fold(way.given, |_, _| way.step(memory))
    }

    #[test]
    fn the_enlarged_view_alone_is_measured_at_the_outputs_size() {
        let live = Some(([2560, 1440], [3840, 2160]));
        assert_eq!(size_from([2560, 1440], live, 0), [3840, 2160]);
        assert_eq!(size_from([2558, 1441], live, 0), [3840, 2160], "a pixel off is the same view");
        assert_eq!(size_from([2560, 1440], live, 1), [3135, 1763], "half of it");
        assert_eq!(size_from([2560, 1440], live, 2), [2560, 1440]);
        // A mirror, a square map, a view already as large, and no upscaler of ours.
        for other in [[1280, 720], [2048, 2048], [2560, 1024], [3840, 2160]] {
            assert_eq!(size_from(other, live, 0), other);
        }
        assert_eq!(size_from([3840, 2160], Some(([3840, 2160], [3840, 2160])), 0), [3840, 2160]);
        assert_eq!(size_from([2560, 1440], None, 0), [2560, 1440]);
        assert!(parse(None) && parse(Some("1")) && !parse(Some(" Off ")) && !parse(Some("0")));
    }

    #[test]
    fn memory_is_short_by_the_card_the_titles_pool_or_the_pc() {
        use Headroom::{Clear, NearTarget, PastTarget as Past, Unreported};
        use LookState::{PastBudget, PastTarget, UnderTarget, Unknown};
        for (state, headroom, pressure, ram, want) in [
            (UnderTarget, Clear, 0, Some(8 * GB), Memory::Room),
            // No figures of the card or the PC: as the rest of the layer, there is room.
            (Unknown, Unreported, 0, None, Memory::Room),
            (UnderTarget, NearTarget, 0, Some(8 * GB), Memory::Near),
            (UnderTarget, Clear, 0, Some(3 * GB - 1), Memory::Near),
            // A pool on its way out holds the card past the target for a moment.
            (UnderTarget, Past, 0, Some(8 * GB), Memory::Near),
            (PastTarget, Past, 0, Some(8 * GB), Memory::Short),
            (UnderTarget, Clear, 1, Some(8 * GB), Memory::Short),
            (UnderTarget, Clear, 0, Some(2 * GB - 1), Memory::Short),
            (PastBudget, Past, 4, Some(GB), Memory::Over),
        ] {
            assert_eq!(memory(state, headroom, pressure, ram), want, "{state:?} {headroom:?} {pressure} {ram:?}");
        }
    }

    #[test]
    fn it_gives_way_step_by_step_and_at_once_past_the_budget() {
        let mut way = GiveWay::NEW;
        assert_eq!(run(&mut way, Memory::Near, 100_000), 0, "near the target it stays");
        assert_eq!(run(&mut way, Memory::Short, HOT_FRAMES - 1), 0);
        assert_eq!(run(&mut way, Memory::Room, 1), 0, "a short moment is none");
        assert_eq!(run(&mut way, Memory::Short, HOT_FRAMES), 1);
        assert_eq!(run(&mut way, Memory::Short, SETTLE_FRAMES - 1), 1, "the first step has to show first");
        assert_eq!(run(&mut way, Memory::Short, 1), 2);
        assert_eq!(run(&mut way, Memory::Short, 1_000_000), MOST_GIVEN);
        let mut way = GiveWay::NEW;
        assert_eq!(run(&mut way, Memory::Over, HOT_FRAMES), MOST_GIVEN);
    }

    #[test]
    fn it_comes_back_only_after_lasting_room_and_more_slowly_when_undone() {
        let mut way = GiveWay::NEW;
        run(&mut way, Memory::Over, HOT_FRAMES);
        assert_eq!(run(&mut way, Memory::Near, 1_000_000), 2, "near the target nothing comes back");
        assert_eq!(run(&mut way, Memory::Room, CALM_FRAMES - 1), 2);
        assert_eq!(run(&mut way, Memory::Near, 1), 2);
        assert_eq!(run(&mut way, Memory::Room, CALM_FRAMES - 1), 2, "in a row");
        assert_eq!(run(&mut way, Memory::Room, 1), 1);
        assert_eq!(run(&mut way, Memory::Room, CALM_FRAMES), 0);

        // The world does not fit with it: each round trip waits twice as long as the one before.
        let mut waits = Vec::new();
        for _ in 0..8 {
            let mut short = 0;
            while way.step(Memory::Short) == 0 {
                short += 1;
                assert!(short < 1_000);
            }
            let mut room = 1;
            while way.step(Memory::Room) != 0 {
                room += 1;
            }
            waits.push(room);
        }
        assert_eq!(waits, [1, 2, 3, 4, 5, 5, 5, 5].map(|bounces| CALM_FRAMES << bounces));

        // One that lasted starts over.
        run(&mut way, Memory::Near, UNDONE_FRAMES);
        assert_eq!(run(&mut way, Memory::Short, HOT_FRAMES), 1);
        assert_eq!(run(&mut way, Memory::Room, CALM_FRAMES), 0);
    }
}
