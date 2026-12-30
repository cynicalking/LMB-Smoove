//! The frame rate the title tells its scripts.
//!
//! One command of a script (title+0x3E87E50) asks how many frames a second the title runs for. The title answers 1,000,000 by the microseconds it
//! wants a frame to take: 30, 40 or 60 on a console. Without a frame-rate limit the engine asks the title for 1,000, and scripts heard that too. One
//! that turns seconds into frames by it waits many times too long. Without a limit they hear 60 now, the fastest of the title's own modes. A limit
//! that is set is told as it is, and the title itself runs for what it was asked for as before.
//!
//! From Coroq (`title_opt/clock.rs`, dd078818, GPL-3.0-or-later), by way of Suspect 3.2.0 (`script_rate.rs`, GPL-3.0-or-later).
//!
//! `LARP_SCRIPT_RATE=0` leaves the title's.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The command's call of [`RATE`].
const CALL: usize = 0x3E8_7E6E;
const ASKS: [u8; 5] = [0xE8, 0x5D, 0x77, 0x02, 0x00];
/// Behind it the answer, made 64 bits wide, goes where the script wants it.
const BEHIND: [u8; 9] = [0x48, 0x8B, 0x4E, 0x08, 0x48, 0x98, 0x48, 0x89, 0x01];
/// The title's function that answers the rate it runs for: no arguments, a number back.
const RATE: usize = 0x3EA_F5D0;
const RATE_CODE: [u8; 29] = [
    0x8B, 0x05, 0xD6, 0x8E, 0xA4, 0x05, 0xC5, 0xFA, 0x10, 0x0D, 0x36, 0xA8, 0x2A, 0x02, 0xC4, 0xE1, 0xFA, 0x2A, 0xC0, 0xC5, 0xF2, 0x5E, 0xC0, 0xC4, 0xE1, 0xFA,
    0x2C, 0xC0, 0xC3,
];
const FASTEST_MODE: i32 = 60;
/// Above every limit there is to set; no limit is 1,000 for the title.
const HIGHEST_LIMIT: i32 = 300;

/// The address of the title's function, set before the call is turned to ours.
static OWN: AtomicUsize = AtomicUsize::new(0);

fn told(asked: i32) -> i32 {
    if asked > HIGHEST_LIMIT { FASTEST_MODE } else { asked }
}

unsafe extern "system" fn rate() -> i32 {
    static SAID: AtomicBool = AtomicBool::new(false);
    // SAFETY: the function the compared call went to.
    let asked = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn() -> i32>(OWN.load(Relaxed))() };
    let told = told(asked);
    if !SAID.swap(true, Relaxed) {
        tracing::info!("script rate: a script asked for the frame rate and was told {told}; the title runs for {asked}");
    }
    told
}

fn wanted(value: Option<&str>) -> bool {
    !matches!(value.map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("0" | "off" | "false" | "no"))
}

/// # Safety
/// `base` is a mapped image that has the call at [`CALL`] and the function at [`RATE`], and none of its code runs yet.
unsafe fn place(base: usize) -> Result<(), String> {
    OWN.store(base + RATE, Relaxed);
    // SAFETY: a direct call, whose old bytes are compared; ours takes and answers what the title's function does.
    unsafe { larp_loader::call_site(base + CALL, &ASKS, rate as *const () as usize) }.map_err(|e| e.to_string())
}

/// Turns the command's call to ours in the image at `base`, if it is the build it is known for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    if !wanted(std::env::var("LARP_SCRIPT_RATE").ok().as_deref()) {
        tracing::info!("script rate: scripts are told 1,000 frames a second without a limit, as the title has it (LARP_SCRIPT_RATE=0)");
        return;
    }
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD) || !is(CALL, &ASKS) || !is(CALL + 5, &BEHIND) || !is(RATE, &RATE_CODE) {
        tracing::warn!("script rate: no place known in this build; without a limit scripts are told 1,000 frames a second");
        return;
    }
    // SAFETY: the build it is known for, compared above, before any title code runs.
    match unsafe { place(base) } {
        Ok(()) => tracing::info!("script rate: without a limit scripts are told {FASTEST_MODE} frames a second, not 1,000 (LARP_SCRIPT_RATE)"),
        Err(e) => tracing::warn!("script rate: the title's answer stays: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_is_told_and_without_one_the_fastest_mode() {
        assert_eq!([0, 30, 40, 60, 61, 138, 300, 301, 999, 1000].map(told), [0, 30, 40, 60, 61, 138, 300, 60, 60, 60]);
        assert!(wanted(None) && wanted(Some("1")) && !wanted(Some(" Off ")) && !wanted(Some("0")));
    }

    #[test]
    fn the_call_is_the_one_to_the_function() {
        let by = i32::from_le_bytes(ASKS[1..].try_into().unwrap());
        assert_eq!((CALL + 5).wrapping_add_signed(by as isize), RATE);
    }

    /// The command as the title has it, run before and after in an image of our own.
    #[cfg(windows)]
    #[test]
    fn the_command_writes_what_ours_answers() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualFree};
        const FIRST: usize = 0x3E8_0000;
        const SIZE: usize = 0x4_0000;
        // SAFETY: memory of our own, given back at the end.
        let at = unsafe { VirtualAlloc(std::ptr::null(), SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE) } as usize;
        assert_ne!(at, 0);
        let base = at.wrapping_sub(FIRST);
        let write = |place: usize, code: &[u8]| {
            let to = base.wrapping_add(place);
            assert!(to >= at && to + code.len() <= at + SIZE);
            // SAFETY: inside the memory from above.
            unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), to as *mut u8, code.len()) };
        };
        // push rsi; sub rsp, 20h; mov rsi, rcx; the command; add rsp, 20h; pop rsi; ret
        write(CALL - 8, &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE]);
        write(CALL, &ASKS);
        write(CALL + 5, &BEHIND);
        write(CALL + 14, &[0x48, 0x83, 0xC4, 0x20, 0x5E, 0xC3]);
        let hears = |asked: i32| {
            let [a, b, c, d] = asked.to_le_bytes();
            write(RATE, &[0xB8, a, b, c, d, 0xC3]); // mov eax, asked; ret
            let mut answer = i64::MIN;
            let call = [0, &raw mut answer as usize];
            // SAFETY: the code written above, given what the title gives its commands.
            unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(*const usize)>(base.wrapping_add(CALL - 8))(call.as_ptr()) };
            answer
        };
        assert_eq!([30, 60, 1000].map(hears), [30, 60, 1000], "the title's own");
        // SAFETY: the image written above.
        unsafe { place(base) }.unwrap();
        assert_eq!([30, 40, 60, 120, 1000].map(hears), [30, 40, 60, 120, 60]);
        // SAFETY: as above; the call is no longer the title's.
        assert!(unsafe { place(base) }.is_err(), "placed once");
        // SAFETY: the memory from above, run by nobody any more.
        unsafe { VirtualFree(at as *mut _, 0, MEM_RELEASE) };
    }
}
