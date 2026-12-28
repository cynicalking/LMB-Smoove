//! `LARP_WIRE_HOUSES` (on; `0` leaves the title as it is): a house whose string of lights belongs to the same building stands in the ray-traced
//! scenes with all of it, not with the string alone.
//!
//! The collector that fills a ray-traced scene (title+0x3261fd0, see `rt_reach`) goes by the kind of each thing it picked. Buildings of kind 2 hold
//! overhead wires; it hands them to a function of their own ([`WIRES`]), which makes a body of those parts alone whose material is a wire's, and goes on
//! with the next thing. That is right for the buildings that are nothing but wires. But some hold a house as well: in the Keys two sheds, a railing, a
//! deck and its tables are one building with their string of lights, 28 parts of 29 (2026-12-28, read in the running game). Not one of the 28 came into
//! the sun's scene or the main one. The sun shone through walls and tables, and bounced light and reflections did not know them either.
//!
//! Here such a building goes the ordinary way as well, right behind its wires: what every other building goes, in the same function, with the same
//! limits. Nothing in it asks for another kind. One that is nothing but wires is left as it was.
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The build these places are for.
const KNOWN_BLAKE3: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// `cmp bl, 2 ; jne ORDINARY ; mov r8d, [rsp+0BCh] ; mov rcx, rsi ; call WIRES ; jmp NEXT`, and what stands behind it: `mov r12, [rsp+0A0h]`.
const PLACE: usize = 0x326_2B1C;
const CODE: [u8; 34] = [
    0x80, 0xFB, 0x02, 0x75, 0x15, 0x44, 0x8B, 0x84, 0x24, 0xBC, 0x00, 0x00, 0x00, 0x48, 0x89, 0xF1, 0xE8, 0xFF, 0x61, 0x00, 0x00, 0xE9, 0xB1, 0xFD, 0xFF,
    0xFF, 0x4C, 0x8B, 0xA4, 0x24, 0xA0, 0x00, 0x00, 0x00,
];
/// In it: the call and the jump behind it.
const CALL: usize = 0x10;
const JUMP: usize = 0x15;
/// The wires' function: the scene, the pick (the thing first), flags.
const WIRES: usize = 0x326_8D30;
/// Where the collector goes on with a thing of any other kind, and with the next thing.
const ORDINARY: usize = 0x326_2B36;
const NEXT: usize = 0x326_28E7;
/// The title's table of materials for its rays, 0x30 bytes each; bit 4 of the second byte is a wire's (title+0x326cc30).
const MATERIALS: usize = 0x842_0A48;
const MATERIAL: usize = 0x30;
const WIRE: u8 = 0x10;
/// In a material's program: its number in that table.
const NUMBER: usize = 0xD14;

static BASE: AtomicUsize = AtomicUsize::new(0);
/// The addresses of [`ORDINARY`] and [`NEXT`] in the running title.
static GO_ON: AtomicUsize = AtomicUsize::new(0);
static LEAVE: AtomicUsize = AtomicUsize::new(0);
/// The buildings the log has named.
static TOLD: Mutex<Vec<usize>> = Mutex::new(Vec::new());
const TELL: usize = 32;

/// # Safety
/// `at` is readable.
unsafe fn read<T: Copy>(at: usize) -> T {
    // SAFETY: by contract.
    unsafe { (at as *const T).read_unaligned() }
}

/// How many parts of the thing's finest model are wires, and how many are not. The way [`WIRES`] itself goes through them.
///
/// # Safety
/// `thing` is one the title has picked, `materials` its table.
unsafe fn parts(thing: usize, materials: usize) -> (usize, usize) {
    // SAFETY: by contract; each step is one the title's function takes.
    unsafe {
        let model: usize = read(thing + 8);
        if model == 0 || materials == 0 {
            return (0, 0);
        }
        let (level, looks) = (read::<usize>(model + 0x50), read::<usize>(model + 0x10));
        if level == 0 || looks == 0 {
            return (0, 0);
        }
        let (shapes, list) = (read::<usize>(level), read::<usize>(looks + 0x10));
        let (mut wires, mut others) = (0, 0);
        for i in 0..usize::from(read::<u16>(level + 8)) {
            let shape: usize = read(shapes + 8 * i);
            let numbers: usize = read(shape + 0x20);
            for part in 0..usize::from(read::<u16>(shape + 0x36)) {
                let look: usize = read(list + 8 * usize::from(read::<u16>(numbers + 2 * part)));
                let number: u16 = read(read::<usize>(look) + NUMBER);
                if read::<u8>(materials + MATERIAL * usize::from(number) + 1) & WIRE != 0 { wires += 1 } else { others += 1 }
            }
        }
        (wires, others)
    }
}

/// In place of the title's call of [`WIRES`]: calls it, and says whether the building holds more than wires.
unsafe extern "win64" fn wires(scene: usize, pick: *const usize, flags: u32) -> u8 {
    let base = BASE.load(Relaxed);
    // SAFETY: the function the title calls here, with its arguments; the pick names a thing the title has just gone through.
    let (thing, (wires, others)) = unsafe {
        std::mem::transmute::<usize, unsafe extern "win64" fn(usize, *const usize, u32)>(base + WIRES)(scene, pick, flags);
        (*pick, parts(*pick, read(base + MATERIALS)))
    };
    if others == 0 {
        return 0;
    }
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    if told.len() < TELL && !told.contains(&thing) {
        told.push(thing);
        // SAFETY: the thing's place: metres in a cell of 32 m, the cell behind them.
        let ([x, y, z], [cx, cy]) = unsafe { (read::<[f32; 3]>(thing + 0x70), read::<[i16; 2]>(thing + 0x7C)) };
        tracing::info!(
            others,
            wires,
            "ray tracing: a house in one building with its wires, at {:.0}, {:.0}, {z:.0}: all of it is in shadows and reflections (LARP_WIRE_HOUSES)",
            x + 32.0 * f32::from(cx),
            y + 32.0 * f32::from(cy)
        );
    }
    1
}

/// In place of the jump behind that call. With what [`wires`] said it goes on the ordinary way or to the next thing. Of the registers a call may change
/// the ordinary way needs one, the pick in rdx, which the title too reads again from here after its calls.
#[unsafe(naked)]
unsafe extern "win64" fn behind() {
    core::arch::naked_asm!(
        "test al, al",
        "jz 2f",
        "mov rdx, [rsp + 0x90]",
        "jmp qword ptr [rip + {go_on}]",
        "2:",
        "jmp qword ptr [rip + {leave}]",
        go_on = sym GO_ON,
        leave = sym LEAVE,
    )
}

/// Changes the call and the jump in the image at `base`, if it is the build they are known for. Call before the title runs.
pub fn install(blake3: &str, base: usize) {
    if std::env::var("LARP_WIRE_HOUSES").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")) {
        tracing::info!("ray tracing: of a house in one building with its wires the wires alone, as the title has it (LARP_WIRE_HOUSES)");
        return;
    }
    // SAFETY: the image of this build is mapped at `base`.
    if !blake3.eq_ignore_ascii_case(KNOWN_BLAKE3) || unsafe { read::<[u8; CODE.len()]>(base + PLACE) } != CODE {
        tracing::warn!("ray tracing: no place known in this build for houses in one building with their wires; left as it is");
        return;
    }
    BASE.store(base, Relaxed);
    GO_ON.store(base + ORDINARY, Relaxed);
    LEAVE.store(base + NEXT, Relaxed);
    let five = |at: usize| std::array::from_fn(|i| CODE[at + i]);
    // SAFETY: a direct call in this exact image, compared above; `wires` has the function's signature and calls it; no title code runs yet. What it
    // returns is nothing to the title's own jump behind it.
    if let Err(e) = unsafe { larp_loader::call_site(base + PLACE + CALL, &five(CALL), wires as *const () as usize) } {
        tracing::warn!("ray tracing: houses in one building with their wires: {e}; left as it is");
        return;
    }
    // SAFETY: a direct jump in the same stretch, entered from that call alone. Not a tail jump: `behind` touches neither the stack nor a register the
    // title needs, and goes on inside the same function, to the jump's own aim or to the one of the `jne` above it.
    match unsafe { larp_loader::jmp_site(base + PLACE + JUMP, &five(JUMP), behind as *const () as usize) } {
        Ok(()) => tracing::info!("ray tracing: a house in one building with its wires is in shadows and reflections with all of it (LARP_WIRE_HOUSES)"),
        Err(e) => tracing::warn!("ray tracing: houses in one building with their wires: {e}; left as it is"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thing with one model of one shape, whose parts have the materials `numbers`; the table has a wire's at 5.
    fn counted(numbers: &[u16]) -> (usize, usize) {
        let mut table = vec![0u8; MATERIAL * 8];
        table[MATERIAL * 5 + 1] = WIRE;
        table[MATERIAL * 3 + 1] = 0x02;
        let programs: Vec<Vec<u8>> = (0..8u16)
            .map(|n| {
                let mut p = vec![0u8; NUMBER + 2];
                p[NUMBER..].copy_from_slice(&n.to_le_bytes());
                p
            })
            .collect();
        let looks: Vec<[usize; 1]> = programs.iter().map(|p| [p.as_ptr() as usize]).collect();
        let list: Vec<usize> = looks.iter().map(|l| l.as_ptr() as usize).collect();
        let mut shape = [0usize; 8];
        shape[4] = numbers.as_ptr() as usize;
        shape[6] = numbers.len() << 48;
        let shapes = [shape.as_ptr() as usize];
        let level = [shapes.as_ptr() as usize, 1];
        let holder = [0, 0, list.as_ptr() as usize];
        let mut model = [0usize; 11];
        model[2] = holder.as_ptr() as usize;
        model[10] = level.as_ptr() as usize;
        let thing = [0, model.as_ptr() as usize];
        // SAFETY: made above, as the title has them.
        unsafe { parts(std::hint::black_box(thing.as_ptr() as usize), table.as_ptr() as usize) }
    }

    #[test]
    fn wires_and_the_rest_are_told_apart() {
        assert_eq!(counted(&[5, 5, 5]), (3, 0));
        assert_eq!(counted(&[3, 1, 5, 0]), (1, 3));
        assert_eq!(counted(&[]), (0, 0));
    }

    #[test]
    fn a_thing_without_a_model_has_no_parts() {
        let thing = [0usize; 2];
        // SAFETY: as above.
        assert_eq!(unsafe { parts(thing.as_ptr() as usize, 1) }, (0, 0));
    }

    #[test]
    fn the_call_and_the_jumps_lead_where_they_are_said_to() {
        let aim = |at: usize| (PLACE + at + 5).wrapping_add_signed(i32::from_le_bytes(std::array::from_fn(|i| CODE[at + 1 + i])) as isize);
        assert_eq!((CODE[CALL], aim(CALL)), (0xE8, WIRES));
        assert_eq!((CODE[JUMP], aim(JUMP)), (0xE9, NEXT));
        assert_eq!((CODE[3], PLACE + 5 + usize::from(CODE[4])), (0x75, ORDINARY));
        assert_eq!(PLACE + JUMP + 5, ORDINARY);
    }

    #[unsafe(naked)]
    unsafe extern "win64" fn ordinary() {
        core::arch::naked_asm!("mov rax, rdx", "ret")
    }

    #[unsafe(naked)]
    unsafe extern "win64" fn next() {
        core::arch::naked_asm!("mov eax, 7", "ret")
    }

    /// Enters [`behind`] as the title's code does, with `said` in al and `pick` at [rsp+90h].
    #[unsafe(naked)]
    unsafe extern "win64" fn enter(_said: u8, _pick: usize) -> usize {
        core::arch::naked_asm!(
            "sub rsp, 0xA8",
            "mov [rsp + 0x88], rdx",
            "mov eax, ecx",
            "xor edx, edx",
            "call {behind}",
            "add rsp, 0xA8",
            "ret",
            behind = sym behind,
        )
    }

    #[test]
    fn a_house_goes_on_with_its_pick_and_wires_alone_do_not() {
        GO_ON.store(ordinary as *const () as usize, Relaxed);
        LEAVE.store(next as *const () as usize, Relaxed);
        // SAFETY: the two aims return to `enter`.
        unsafe {
            assert_eq!(enter(1, 0x1234_5678_9ABC), 0x1234_5678_9ABC);
            assert_eq!(enter(0, 0x1234_5678_9ABC), 7);
        }
    }
}
