//! Distant textures behind an upscaler as sharp as without one.
//!
//! For each view the title works out how many pixels a thing one unit large and one unit away covers (title+0x770d80,
//! from the angle of view and the size it draws at), and keeps two numbers made from it with the view: one that the
//! distance of each texture level goes by (+0xc30), and one for how far away textures are asked for at all (+0xc2c, the
//! same over what it is at 3840x2160). With 2560x1440 drawn for 3840x2160 both are 0.44 of what they are at true 4K, and
//! every distance two thirds. The title has a term of its own for an upscaler (title+0x7128840), but a byte that every
//! setting of its texture streaming sets holds it at 1.
//!
//! Here the call that works it out for a view (title+0x770c34) goes to a function that asks with the size of the output
//! where the view is the one an upscaler enlarges (`larp_gpu::cardmem::outputdetail`). While the title's own term is
//! anything but 1, nothing is changed: it corrects for the upscaler itself then.
//!
//! In one place the title uses the second number the wrong way round, for the roads, the ground and buildings: there a
//! larger one asks from nearer. `texture_ask` takes it out; without that, these textures come later than before.
//!
//! `LARP_TEXTURES_FOR_OUTPUT=0` leaves the title's distances.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use larp_gpu::cardmem::outputdetail;

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The call for a view, and the function: `push rsi ; push rdi ; push rbx ; sub rsp, 830h ; vmovaps [rsp+820h], xmm10`.
const CALL: (usize, [u8; 5]) = (0x0077_0C34, [0xE8, 0x47, 0x01, 0x00, 0x00]);
const PIXELS: (usize, [u8; 19]) =
    (0x0077_0D80, [0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x30, 0x08, 0x00, 0x00, 0xC5, 0x78, 0x29, 0x94, 0x24, 0x20, 0x08, 0x00, 0x00]);
/// The title's own term for an upscaler, squared, and where the function behind the call takes it in:
/// `vmulss xmm0, xmm0, dword ptr [title+0x7128840]`.
const TERM: usize = 0x0712_8840;
const TERM_READ: (usize, [u8; 8]) = (0x0077_0C6D, [0xC5, 0xFA, 0x59, 0x05, 0xCB, 0x7B, 0x9B, 0x06]);

/// `pixels(angle of view, width, height)`.
type Pixels = unsafe extern "system" fn(f32, i32, i32) -> f32;

/// The image's base.
static IN_USE: OnceLock<usize> = OnceLock::new();
/// The size last asked with in place of the title's, to say each once.
static TOLD: AtomicU64 = AtomicU64::new(0);

/// The size to ask with for a view drawn at `width` by `height`, with the title's own term at `term`.
fn asked_with(width: i32, height: i32, term: f32, size: impl FnOnce([u32; 2]) -> [u32; 2]) -> [i32; 2] {
    match [width, height].map(u32::try_from) {
        [Ok(w), Ok(h)] if term == 1.0 && w > 0 && h > 0 => {
            size([w, h]).map(|side| i32::try_from(side).unwrap_or(i32::MAX))
        }
        _ => [width, height],
    }
}

unsafe extern "system" fn pixels(angle: f32, width: i32, height: i32) -> f32 {
    let Some(&base) = IN_USE.get() else { return 0.0 };
    // SAFETY: the title's own number at its place in this image, compared when the call was changed.
    let term = unsafe { std::ptr::read_volatile((base + TERM) as *const f32) };
    let [w, h] = asked_with(width, height, term, outputdetail::size);
    // SAFETY: the function the title calls here, with its own kind of arguments; it keeps nothing.
    let title = unsafe { std::mem::transmute::<usize, Pixels>(base + PIXELS.0) };
    // SAFETY: as above.
    let ours = unsafe { title(angle, w, h) };
    if [w, h] != [width, height] {
        let now = u64::from(w as u32) << 32 | u64::from(h as u32);
        if TOLD.swap(now, Ordering::Relaxed) != now {
            // SAFETY: as above.
            let theirs = unsafe { title(angle, width, height) };
            tracing::info!(
                drawn = ?[width, height], measured_at = ?[w, h], theirs, ours,
                "textures: the distance of every level goes by this size (LARP_TEXTURES_FOR_OUTPUT=0: by the drawn one)"
            );
        }
    }
    ours
}

/// Changes the call in the image at `base`, if it is the build it is known for. Call before the title runs.
pub fn install(blake3_hex: &str, base: usize) {
    if !outputdetail::wanted() {
        tracing::info!("textures: the title's own distances (LARP_TEXTURES_FOR_OUTPUT=0)");
        return;
    }
    // SAFETY: the image of this build is mapped at `base`; each stretch's bytes are read.
    let is = |at: usize, code: &[u8]| unsafe { std::slice::from_raw_parts((base + at) as *const u8, code.len()) } == code;
    if !blake3_hex.eq_ignore_ascii_case(BUILD)
        || !is(CALL.0, &CALL.1)
        || !is(PIXELS.0, &PIXELS.1)
        || !is(TERM_READ.0, &TERM_READ.1)
    {
        tracing::warn!("textures: no place known in this build for the distances of texture levels; they stay the title's");
        return;
    }
    if IN_USE.set(base).is_err() {
        return;
    }
    // SAFETY: a direct call in this exact image, compared above; the hook has the function's signature and calls it;
    // no title code runs yet.
    match unsafe { larp_loader::call_site(base + CALL.0, &CALL.1, pixels as *const () as usize) } {
        Ok(()) => tracing::info!("textures: behind an upscaler they are loaded for the output's size (LARP_TEXTURES_FOR_OUTPUT)"),
        Err(e) => tracing::warn!("textures: the distances of texture levels not changed: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_call_goes_to_the_function_and_the_term_is_the_one_that_is_read() {
        let to = |at: usize, code: &[u8]| {
            let end = code.len();
            (at + end).wrapping_add_signed(i32::from_le_bytes(code[end - 4..].try_into().unwrap()) as isize)
        };
        assert_eq!(to(CALL.0, &CALL.1), PIXELS.0);
        assert_eq!(to(TERM_READ.0, &TERM_READ.1), TERM);
    }

    #[test]
    fn a_view_is_asked_with_the_outputs_size_only_while_the_titles_own_term_is_one() {
        let four_k = |_: [u32; 2]| [3840, 2160];
        assert_eq!(asked_with(2560, 1440, 1.0, four_k), [3840, 2160]);
        // Before the title's first step of its streaming it is 0; 2.25 is its own correction.
        for term in [0.0, 2.25, f32::NAN] {
            assert_eq!(asked_with(2560, 1440, term, four_k), [2560, 1440], "{term}");
        }
        for odd in [[0, 1440], [-1, 5], [2560, 0]] {
            assert_eq!(asked_with(odd[0], odd[1], 1.0, four_k), odd);
        }
    }
}
