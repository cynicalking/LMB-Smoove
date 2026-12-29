//! The lit windows of far buildings on every near building for three frames.
//!
//! At night the title draws lit windows for buildings far away as boxes of light of their own. They come in over the 100 m before the distance at
//! which a building stands there with its real rooms, so on a near building they are at nought. That length is a number in the buffer of the two
//! programs that draw them (`81749e9de9a48b7b` and `5661fc67ffeefd94`, the 27th word); at 0 they leave the coming in out, and each window there is has its full light.
//!
//! The title puts 0 there for as long as a counter runs. The step that settles the detail of each thing in each frame starts the counter for one
//! frame or two when it meets the plain far form of a building (kind 5, level 1 to 3) that should stand there and is not loaded yet:
//!
//! ```text
//! 04E6A2D8  E8 33 1D 1E FB   call 0004C010   ; counter = the larger of the counter and ecx
//! ```
//!
//! With the title's own distances that all but never happens in play: what is needed is there in time. Where things keep their detail farther than the
//! title has it (`lod_scale` 1.5) a building is asked for sooner than it is loaded for, comes a frame late, and with it, for three frames, all the
//! windows of the whole city light up, on every building near the camera too. (Filmed picture by picture on 2026-12-29: at the same places each time,
//! the 27th word 0 in those frames and in no others.)
//!
//! So the call goes, and the windows always come in by distance. A building that is late has its windows a few frames later with it.
//!
//! `LARP_WINDOW_FADE=0` leaves the title's.

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The one call that starts the counter.
const CALL: usize = 0x4E6_A2D8;
const STARTS: [u8; 5] = [0xE8, 0x33, 0x1D, 0x1E, 0xFB];
const NOTHING: [u8; 5] = [0x0F, 0x1F, 0x44, 0x00, 0x00];
/// What it calls, and what it rests on: the counter's function, how the call's argument is made, what is put back behind it.
const AROUND: [(usize, &[u8]); 3] = [
    (0x4_C010, &[0x8B, 0x05, 0xF2, 0x66, 0xB0, 0x06, 0x39, 0xC8, 0x0F, 0x4F, 0xC8, 0x89, 0x0D, 0xE7, 0x66, 0xB0, 0x06, 0xC3]),
    (0x4E6_A2C9, &[0x8A, 0x86, 0x94, 0x00, 0x00, 0x00, 0x31, 0xC9, 0x24, 0x20, 0x3C, 0x01, 0x83, 0xD1, 0x01]),
    (0x4E6_A2DD, &[0x4D, 0x89, 0xE0, 0x4C, 0x89, 0xFA, 0x4C, 0x89, 0xF1, 0x41, 0x89, 0xE9, 0xE9]),
];

fn wanted(value: Option<&str>) -> bool {
    !matches!(value.map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("0" | "off" | "false" | "no"))
}

/// Takes the call out of the image at `base`, if it is the build it is known for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    if !wanted(std::env::var("LARP_WINDOW_FADE").ok().as_deref()) {
        tracing::info!("windows: a far building that loads late lights all windows for three frames, as the title has it (LARP_WINDOW_FADE=0)");
        return;
    }
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD) || !is(CALL, &STARTS) || !AROUND.iter().all(|(at, code)| is(*at, code)) {
        tracing::warn!("windows: no place known in this build for the counter that lights all windows; they may flash at night");
        return;
    }
    // SAFETY: one whole instruction for another of the same length in this exact image, compared above; what the call would change (the counter, eax, ecx,
    // the flags) is read by nothing behind it, and no title code runs yet.
    match unsafe { larp_loader::patch(base + CALL, &STARTS, &NOTHING) } {
        Ok(()) => tracing::info!("windows: far ones always come in by distance, no flash when a building loads late (LARP_WINDOW_FADE)"),
        Err(e) => tracing::warn!("windows: the counter that lights all of them not changed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_unless_told_off() {
        assert!(wanted(None) && wanted(Some("1")) && !wanted(Some(" Off ")) && !wanted(Some("0")));
    }

    #[test]
    fn the_call_is_the_one_to_the_counter() {
        let by = i32::from_le_bytes(STARTS[1..].try_into().unwrap());
        assert_eq!((CALL + 5).wrapping_add_signed(by as isize), AROUND[0].0);
        assert_eq!(AROUND[2].0, CALL + 5);
    }
}
