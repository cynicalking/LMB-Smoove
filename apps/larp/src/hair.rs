//! Hair shadowed in the sun with the title's own `rt_local_shadows` (Low): issue #12,
//! `docs/help-wanted-hair.md`. On by default; `LARP_HAIR_TILE_SHADOWS=off` (or `0`) leaves the
//! title as it is. The title's bytes are compared first: another build of the title is left alone.
//!
//! What the title does (target title 1.0.2.1, image offsets). The sun's tiled shadows send
//! a tile to the four hair programs (`CS_ShadowRenderTiledMiscHair*`) only when the tile
//! classifier (`9991e29feaa26e3e`) gives it bit 0x8000, and it does so only for pixels inside a
//! box of type 4 in the list the CPU hands it (`t1+2` boxes, `t1+3` types). The only box of
//! type 4 is the one the strand-hair submit (+0x3b0180) adds around a character's hair
//! (+0x3b14b9, `AddAABB(.., 2)`), when bit 28 of the hair's draw flags is set. That bit is
//! composed at +0x3b10a5 from three bytes (+0x8d59c28, +0x8d59c29, +0x8d7aae0) that +0x5b28110
//! sets once, at boot, only when the settings' `rt_local_shadows` (+0x58c) is above Low. At Low
//! (the title's own) no hair
//! box is made, the hair's tiles go through `CS_ShadowRenderTiledMiscAlpha`, and hair lit by
//! the sun from behind or beside glows through its whole volume.
//!
//! The patch: bit 28 is set whatever those bytes say. The three bytes stay as the title made
//! them, so the local lights' ray-traced shadows (which the same bytes turn on, with the blocky
//! tiles of issue #4 above Low) are untouched. The box list is bounded (+0x516e2d0 drops a box
//! when the list is full), so more boxes cannot overrun it.

/// `cmp byte [rip+...], 0 ; je ; mov cl, [..c29] ; or cl, [..c28] ; mov eax, [rbp-10h] ;
/// movzx ecx, cl ; and ecx, 1 ; shl ecx, 1Ch ; jmp +5`: bit 28 of the hair's draw flags from
/// the three boot bytes. The flags-off path (`mov eax, [rbp-10h] ; xor ecx, ecx`) follows at
/// +0x3b10c8, and both meet at +0x3b10cd (`and eax, 0xefffffff ; ... ; or eax, ecx`).
const BIT28_AT: usize = 0x3b_10a5;
const BIT28: [u8; 35] = [
    0x80, 0x3d, 0x34, 0x9a, 0x9c, 0x08, 0x00, 0x74, 0x1a, 0x8a, 0x0d, 0x75, 0x8b, 0x9a, 0x08, 0x0a,
    0x0d, 0x6e, 0x8b, 0x9a, 0x08, 0x8b, 0x45, 0xf0, 0x0f, 0xb6, 0xc9, 0x83, 0xe1, 0x01, 0xc1, 0xe1,
    0x1c, 0xeb, 0x05,
];
/// `mov eax, [rbp-10h] ; mov ecx, 10000000h ; jmp +3b10cd ; nop5`: over the first fifteen
/// bytes, the `cmp`, `je` and `mov cl` they replace, so whole instructions give way to whole
/// instructions. The rest of the block is left in place, never reached.
const SET_BIT28: [u8; 15] = [
    0x8b, 0x45, 0xf0, 0xb9, 0x00, 0x00, 0x00, 0x10, 0xeb, 0x1e, 0x0f, 0x1f, 0x44, 0x00, 0x00,
];

/// The lamps' ray-traced shadows and hair. The title keeps a ray-tracing scene of its own for them
/// (+0x84cea58, made at boot by +0x5b28160 where `rt_local_shadows` is above Low; one list a light),
/// and settings with each scene, among them whether a character added to it brings its hair (+0x62 of
/// the settings; +0x4e966d0 asks, after the body is added). For the lamps' scene +0x5b28af0 sets it from
/// the same three boot bytes: `!((c29 | c28) & aae0) & 1`, 0 whenever the lamps' shadows are ray
/// traced. So a character's head shadows from a lamp as if it were bald (read in the running title:
/// the lamps' scene held the body, mask 0x80, and never the hair, mask 0x01, which the main scene had).
///
/// The patch: the byte is 1. The hair's instance is one opaque structure under mask 0x01, which the
/// lamps' rays (0xD5) take. What it shadows on itself close by is left out by the programs that trace
/// (`shaders/replace/trace_shadow_rays.hlsli`, `HAIR_GAP`).
///
/// `mov cl, [c29] ; or cl, [c28] ; and cl, [aae0] ; not cl ; and cl, al ; mov [rdi+62h], cl`, with
/// `al` 1 since +0x5b28c1c.
const LAMP_HAIR_AT: usize = 0x5b2_8c42;
const LAMP_HAIR: [u8; 25] = [
    0x8a, 0x0d, 0xe1, 0x0f, 0x23, 0x03, 0x0a, 0x0d, 0xda, 0x0f, 0x23, 0x03, 0x22, 0x0d, 0x8c, 0x1e,
    0x25, 0x03, 0xf6, 0xd1, 0x20, 0xc1, 0x88, 0x4f, 0x62,
];
/// Where the `not cl ; and cl, al` stands in [`LAMP_HAIR`], and `mov cl, 1 ; xchg ax, ax` over it.
const LAMP_HAIR_NOT: usize = 18;
const SET_LAMP_HAIR: [u8; 4] = [0xb1, 0x01, 0x66, 0x90];

/// The sun's ray-traced shadows and hair: the same choice, for the scene the sun's near rays walk. The
/// title makes it at +0x3283b50, in the module of the sun's shadows (kept at +0x84d5f40), and +0x3283a10
/// fills its settings: +0x5c..+0x64 by one `mov rdx, 0x0100000043000000 ; ... ; mov [rsi+5Ch], rdx`,
/// whose byte for +0x62 is 0. The other scene the sun's rays walk, a list of the main one, has hair, but
/// the walk's mask (0xA0) leaves it out. So no sun ray meets hair (read in the running title: the
/// scene held the player's body and never the hair; seen in play: a bald shadow on the ground, and hair lit
/// through to the outline of the head), and the title has only its cascaded shadow maps for it.
///
/// The patch: the byte is 1. +0x4e966d0 is the byte's only reader. The near walk's mask (0xE5) takes hair;
/// what a hair shadows on itself close by is left out by the programs that trace
/// (`shaders/replace/sun_hair.hlsli`). With hair there, the maps are left out around it
/// (`larp_shader` `sites/sun_shadows.rs`, which reads the same variable).
///
/// From `xor eax, eax ; mov cl, 1 ; mov rdx, imm64` to `mov [rsi+5Ch], rdx`.
const SUN_HAIR_AT: usize = 0x328_3a58;
const SUN_HAIR: [u8; 47] = [
    0x31, 0xc0, 0xb1, 0x01, 0x48, 0xba, 0x00, 0x00, 0x00, 0x43, 0x00, 0x00, 0x00, 0x01, 0xc5, 0xfc,
    0x11, 0x06, 0xc5, 0xf8, 0x13, 0x46, 0x30, 0xc7, 0x46, 0x38, 0x00, 0x00, 0x80, 0x3f, 0xc5, 0xf8,
    0x29, 0x56, 0x20, 0x88, 0x46, 0x64, 0x88, 0x4e, 0x44, 0x88, 0x4e, 0x58, 0x48, 0x89, 0x56,
];
/// Where the immediate's byte for +0x62 stands in [`SUN_HAIR`]: the seventh of the eight from +0x5c.
const SUN_HAIR_BYTE: usize = 6 + (0x62 - 0x5c);

/// The image's bytes at `at`, if they are `bytes`.
fn matches(base: usize, size: usize, at: usize, bytes: &[u8]) -> bool {
    if at.checked_add(bytes.len()).is_none_or(|end| end > size) {
        return false;
    }
    // SAFETY: inside the mapped image (checked against its size).
    unsafe { std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) == bytes }
}

/// Applies the patch to the title image of `size` bytes at `base`, unless
/// `LARP_HAIR_TILE_SHADOWS=off`. Call before the title runs.
pub fn install(base: usize, size: usize) {
    let mode = std::env::var("LARP_HAIR_TILE_SHADOWS").unwrap_or_default();
    match mode.trim().to_ascii_lowercase().as_str() {
        "off" | "0" => tracing::info!(
            "title patch: hair tile shadows left as the title has them (LARP_HAIR_TILE_SHADOWS=off)"
        ),
        "" | "on" | "1" => tracing::info!("title patch: {}", hair_tile_shadows(base, size)),
        other => {
            tracing::warn!(
                "title patch: LARP_HAIR_TILE_SHADOWS={other} is not known (on, off); on"
            );
            tracing::info!("title patch: {}", hair_tile_shadows(base, size));
        }
    }
    let lamps = std::env::var("LARP_HAIR_LAMP_SHADOWS").unwrap_or_default();
    match lamps.trim().to_ascii_lowercase().as_str() {
        "off" | "0" => tracing::info!(
            "title patch: hair left out of the lamps' ray-traced shadows as the title has it (LARP_HAIR_LAMP_SHADOWS=off)"
        ),
        other => {
            if !matches!(other, "" | "on" | "1") {
                tracing::warn!("title patch: LARP_HAIR_LAMP_SHADOWS={other} is not known (on, off); on");
            }
            tracing::info!("title patch: {}", hair_lamp_shadows(base, size));
        }
    }
    let sun = std::env::var("LARP_HAIR_SUN_SHADOWS").unwrap_or_default();
    match sun.trim().to_ascii_lowercase().as_str() {
        "off" | "0" => tracing::info!(
            "title patch: hair left out of the sun's ray-traced shadows as the title has it (LARP_HAIR_SUN_SHADOWS=off)"
        ),
        other => {
            if !matches!(other, "" | "on" | "1") {
                tracing::warn!("title patch: LARP_HAIR_SUN_SHADOWS={other} is not known (on, off); on");
            }
            tracing::info!("title patch: {}", hair_sun_shadows(base, size));
        }
    }
}

fn hair_sun_shadows(base: usize, size: usize) -> String {
    if !matches(base, size, SUN_HAIR_AT, &SUN_HAIR) {
        return "hair in the sun's ray-traced shadows left out: the title's bytes are not the ones expected (another build?)".into();
    }
    let at = SUN_HAIR_AT + SUN_HAIR_BYTE;
    // SAFETY: one byte of an immediate, inside a straight run of the title's code compared above; no
    // title code runs yet.
    if let Err(e) = unsafe { larp_loader::patch(base + at, &SUN_HAIR[SUN_HAIR_BYTE..=SUN_HAIR_BYTE], &[1]) } {
        return format!("hair in the sun's ray-traced shadows: title+{at:#x} not patched: {e}");
    }
    "hair in the sun's ray-traced shadows (LARP_HAIR_SUN_SHADOWS=off leaves it out)".into()
}

fn hair_lamp_shadows(base: usize, size: usize) -> String {
    if !matches(base, size, LAMP_HAIR_AT, &LAMP_HAIR) {
        return "hair in the lamps' ray-traced shadows left out: the title's bytes are not the ones expected (another build?)".into();
    }
    let at = LAMP_HAIR_AT + LAMP_HAIR_NOT;
    // SAFETY: four bytes, two whole instructions, inside a straight run of the title's code compared
    // above, replaced by two whole instructions that write the same register; no title code runs yet.
    if let Err(e) = unsafe {
        larp_loader::patch(base + at, &LAMP_HAIR[LAMP_HAIR_NOT..LAMP_HAIR_NOT + SET_LAMP_HAIR.len()], &SET_LAMP_HAIR)
    } {
        return format!("hair in the lamps' ray-traced shadows: title+{at:#x} not patched: {e}");
    }
    "hair in the lamps' ray-traced shadows (LARP_HAIR_LAMP_SHADOWS=off leaves it out)".into()
}

fn hair_tile_shadows(base: usize, size: usize) -> String {
    if !matches(base, size, BIT28_AT, &BIT28) {
        return "hair tile shadows left out: the title's bytes are not the ones expected (another build?)".into();
    }
    // SAFETY: the start of a block of this image, compared above, that the title enters only at
    // its first byte (a `jmp` from +0x3b10a1 and the fall-through; nothing else in the image
    // branches into it). The fifteen bytes replaced are three whole instructions, and those
    // written are whole instructions ending in a jump to where the block ends (and a `nop` never
    // reached); no title code runs yet.
    if let Err(e) =
        unsafe { larp_loader::patch(base + BIT28_AT, &BIT28[..SET_BIT28.len()], &SET_BIT28) }
    {
        return format!("hair tile shadows: title+{BIT28_AT:#x} not patched: {e}");
    }
    "hair in the hair tile shadows whatever rt_local_shadows is (LARP_HAIR_TILE_SHADOWS=off leaves it out)".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jump_lands_where_the_block_ends() {
        // `jmp rel8` at +8 of the patch: the next instruction's address plus its operand.
        let after_jmp = BIT28_AT + 10;
        assert_eq!(SET_BIT28[8], 0xeb);
        assert_eq!(after_jmp + SET_BIT28[9] as usize, 0x3b_10cd);
        // The title's own `jmp +5` at the end of the block lands there too.
        assert_eq!(BIT28[33], 0xeb);
        assert_eq!(BIT28_AT + BIT28.len() + BIT28[34] as usize, 0x3b_10cd);
    }

    #[test]
    fn the_bytes_replaced_are_whole_instructions() {
        // `cmp byte [rip+d32], 0` (7), `je rel8` (2), `mov cl, [rip+d32]` (6).
        assert_eq!(&BIT28[..2], &[0x80, 0x3d]);
        assert_eq!(BIT28[7], 0x74);
        assert_eq!(&BIT28[9..11], &[0x8a, 0x0d]);
        assert_eq!(SET_BIT28.len(), 7 + 2 + 6);
        // `mov ecx, imm32`: bit 28 alone.
        assert_eq!(SET_BIT28[3], 0xb9);
        assert_eq!(
            u32::from_le_bytes(SET_BIT28[4..8].try_into().unwrap()),
            1 << 28
        );
    }

    #[test]
    fn the_suns_byte_is_the_immediates_for_the_hair_setting() {
        // `mov rdx, imm64` (REX.W B8+2), then in the end `mov [rsi+5Ch], rdx`
        assert_eq!(&SUN_HAIR[4..6], &[0x48, 0xba]);
        assert_eq!(&SUN_HAIR[SUN_HAIR.len() - 3..], &[0x48, 0x89, 0x56]);
        let mut imm: [u8; 8] = SUN_HAIR[6..14].try_into().unwrap();
        // +0x5c: 128.0; +0x60 to +0x63: 0, 0, 0, 1
        assert_eq!((f32::from_le_bytes(imm[..4].try_into().unwrap()), &imm[4..]), (128.0, &[0, 0, 0, 1][..]));
        imm[SUN_HAIR_BYTE - 6] = 1;
        assert_eq!(&imm[4..], &[0, 0, 1, 1], "+0x62 alone");
        assert_eq!(SUN_HAIR_AT + SUN_HAIR_BYTE, 0x328_3a64);
    }

    #[test]
    fn the_lamps_byte_is_set_by_whole_instructions() {
        // `not cl` (2), `and cl, al` (2), then `mov [rdi+62h], cl`.
        let was = &LAMP_HAIR[LAMP_HAIR_NOT..];
        assert_eq!(was, &[0xf6, 0xd1, 0x20, 0xc1, 0x88, 0x4f, 0x62]);
        // `mov cl, imm8` (2) and a two-byte nop.
        assert_eq!(SET_LAMP_HAIR, [0xb1, 1, 0x66, 0x90]);
        // The three loads name the boot bytes: next instruction + displacement.
        for (k, target) in [(0usize, 0x8d5_9c29usize), (6, 0x8d5_9c28), (12, 0x8d7_aae0)] {
            let d = i32::from_le_bytes(LAMP_HAIR[k + 2..k + 6].try_into().unwrap());
            assert_eq!(LAMP_HAIR_AT + k + 6 + d as usize, target);
        }
    }

    #[test]
    fn other_bytes_are_left_alone() {
        let image = vec![0xccu8; 0x40_0000];
        let base = image.as_ptr() as usize;
        assert!(hair_tile_shadows(base, image.len()).contains("left out"));
        assert!(hair_tile_shadows(base, 0x3b_10c0).contains("left out"));
        assert!(hair_lamp_shadows(base, image.len()).contains("left out"));
    }
}
