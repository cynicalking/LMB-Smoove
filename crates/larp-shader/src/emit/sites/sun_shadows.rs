use std::cell::Cell;
use std::sync::OnceLock;

/// The twenty RTShadowTrace32HQ / RTShadowTrace32TemporalHQ programs of the sun's ray-traced shadows.
pub const PROGRAMS: [u64; 20] = [
    0x1250_dc06_56b3_c091,
    0x2219_25bf_9ed4_e06e,
    0x22f3_f0f7_4693_bff9,
    0x43ce_3255_529b_200a,
    0x534b_3645_dd34_4ab2,
    0x693d_1d78_7d4a_22eb,
    0x7ec1_22fc_9eed_f367,
    0x8137_8347_8ebb_80e6,
    0x8816_46f6_29ed_5b13,
    0x9701_445d_b7a7_e2f9,
    0x9ad3_5778_22ed_8af2,
    0xa41f_0b55_3a07_e79d,
    0xa96b_b7e1_9625_fc8d,
    0xb1e1_f8b5_8b12_a8bb,
    0xc2d3_fdef_fa83_9418,
    0xd50c_03da_6d93_5d87,
    0xe9c3_9e7e_fe3c_508d,
    0xf656_e96a_62bb_116b,
    0xfb51_5ca9_5d69_4c18,
    0xffd9_788b_a9fe_c033,
];

/// Whether `hash` names one of [`PROGRAMS`].
pub fn is_sun_program(hash: u64) -> bool {
    PROGRAMS.binary_search(&hash).is_ok()
}

pub(crate) const LEAF_LOD_SCALE: f32 = 0.004_625;
pub(crate) const NO_TEST_KINDS: u32 = 0x3_C000;
pub(crate) const SEE_THROUGH_NEVER: u32 = 1 << 9;
pub(crate) const TWO_SIDED: u32 = 1 << 8;
pub(crate) const KIND_BITS: u32 = 7;
pub(crate) const LEAF_KIND: u32 = 3;
pub(crate) const THRESHOLD_AT: u32 = 84;

/// The eight full-rate sun programs whose temporal cap, blur width and noise RR takes raw.
pub const RR_PROGRAMS: [u64; 8] = [
    0x1250_dc06_56b3_c091,
    0x43ce_3255_529b_200a,
    0x534b_3645_dd34_4ab2,
    0x8137_8347_8ebb_80e6,
    0x8816_46f6_29ed_5b13,
    0xb1e1_f8b5_8b12_a8bb,
    0xe9c3_9e7e_fe3c_508d,
    0xfb51_5ca9_5d69_4c18,
];

/// The user-data kind of the word that is [`RR_ON`] while ray reconstruction takes the frame.
pub const USER_SUN_RR: u32 = 0x110;
/// The user-data kind of the frame seed of the sun's white noise under ray reconstruction.
pub const USER_SUN_SEED: u32 = 0x111;
/// The [`USER_SUN_RR`] word while ray reconstruction takes the frame.
pub const RR_ON: u32 = 0x5252_3173;

pub(crate) const NOISE_TEXELS: u32 = 0x1_ffff;
const XXH_PRIME2: u32 = 2_246_822_519;
const XXH_PRIME3: u32 = 3_266_489_917;
const XXH_PRIME4: u32 = 668_265_263;
const XXH_PRIME5: u32 = 374_761_393;

pub(crate) enum WordOp {
    Add,
    Mul,
    Shl,
    LShr,
    Or,
    Xor,
    And,
}

pub(crate) trait Words {
    type W: Copy;
    fn word(&mut self, k: u32) -> Self::W;
    fn op(&mut self, op: WordOp, a: Self::W, b: Self::W) -> Self::W;

    fn with(&mut self, op: WordOp, a: Self::W, k: u32) -> Self::W {
        let k = self.word(k);
        self.op(op, a, k)
    }
}

pub(crate) fn xxhash32<T: Words>(t: &mut T, words: [T::W; 3]) -> T::W {
    let mut h = t.word(XXH_PRIME5.wrapping_add(12));
    for w in words {
        let mixed = t.with(WordOp::Mul, w, XXH_PRIME3);
        h = t.op(WordOp::Add, h, mixed);
        let left = t.with(WordOp::Shl, h, 17);
        let right = t.with(WordOp::LShr, h, 15);
        let turned = t.op(WordOp::Or, left, right);
        h = t.with(WordOp::Mul, turned, XXH_PRIME4);
    }
    for (shift, prime) in [(15, Some(XXH_PRIME2)), (13, Some(XXH_PRIME3)), (16, None)] {
        let down = t.with(WordOp::LShr, h, shift);
        h = t.op(WordOp::Xor, h, down);
        if let Some(p) = prime {
            h = t.with(WordOp::Mul, h, p);
        }
    }
    h
}

pub(crate) fn raw_noise<T: Words>(t: &mut T, x: T::W, y: T::W, seed: T::W, index: T::W) -> T::W {
    let drawn = xxhash32(t, [x, y, seed]);
    let drawn = t.with(WordOp::And, drawn, NOISE_TEXELS);
    let rest = t.with(WordOp::And, index, !NOISE_TEXELS);
    t.op(WordOp::Or, drawn, rest)
}

/// `LARP_SUN_HAIR_CASCADES`: the pixels the cascaded shadow maps still shadow where the sun is ray traced
/// ([`HAIR_PASSES`], [`HAIR_PROGRAMS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HairCascades {
    /// `0`, the default: none. The rays shadow with hair and on it (`apps/larp` `hair`, the sun's scene).
    Off,
    /// `hair`: the hair's own. The default where hair is left out of the sun's scene
    /// (`LARP_HAIR_SUN_SHADOWS=off`): without it hair glows through its whole volume there.
    Hair,
    /// `1`: every pixel of a 16x16 tile with hair in or near it, as the title does.
    Tile,
}

/// The sun shadow switches: `LARP_SUN_LEAF_ALPHA`, `LARP_SUN_LEAF_MIP0`, `LARP_SUN_LEAF_LOD_SCALE`,
/// `LARP_SUN_FULL_RATE`, `LARP_SUN_HAIR_CASCADES`, `LARP_SUN_RR`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub leaf_alpha: bool,
    pub leaf_mip0: bool,
    pub leaf_lod_scale: f32,
    pub full_rate: bool,
    /// Which pixels of the tiles around hair the cascaded shadow maps shadow beside the rays.
    pub hair_cascades: HairCascades,
    pub rr: bool,
}

impl Settings {
    /// What an unset environment gives.
    pub const DEFAULT: Self = Self {
        leaf_alpha: true,
        leaf_mip0: false,
        leaf_lod_scale: LEAF_LOD_SCALE,
        full_rate: true,
        hair_cascades: HairCascades::Off,
        rr: true,
    };

    /// The settings `var` names, each unset or unreadable value at its default.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Self {
        let flag = |name: &str, default: bool| match var(name).map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("1" | "on" | "true" | "yes") => true,
            Some("0" | "off" | "false" | "no") => false,
            _ => default,
        };
        let scale = var("LARP_SUN_LEAF_LOD_SCALE")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|s| s.is_finite() && *s > 0.0)
            .unwrap_or(LEAF_LOD_SCALE);
        let hair_cascades = match var("LARP_SUN_HAIR_CASCADES").map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("1" | "on" | "true" | "yes" | "tile") => HairCascades::Tile,
            Some("0" | "off" | "false" | "no") => HairCascades::Off,
            Some("hair") => HairCascades::Hair,
            _ if !flag("LARP_HAIR_SUN_SHADOWS", true) => HairCascades::Hair,
            _ => Self::DEFAULT.hair_cascades,
        };
        Self {
            leaf_alpha: flag("LARP_SUN_LEAF_ALPHA", Self::DEFAULT.leaf_alpha),
            leaf_mip0: flag("LARP_SUN_LEAF_MIP0", Self::DEFAULT.leaf_mip0),
            leaf_lod_scale: scale,
            full_rate: flag("LARP_SUN_FULL_RATE", Self::DEFAULT.full_rate),
            hair_cascades,
            rr: flag("LARP_SUN_RR", Self::DEFAULT.rr),
        }
    }

    pub(crate) fn words(self) -> Vec<u32> {
        if !self.leaf_alpha {
            return vec![0];
        }
        vec![1, u32::from(self.leaf_mip0), if self.leaf_mip0 { 0 } else { self.leaf_lod_scale.to_bits() }]
    }
}

thread_local! {
    static OVERRIDE: Cell<Option<Settings>> = const { Cell::new(None) };
}

/// The settings on this thread: those of [`with_settings`] inside it, else the environment's.
pub fn settings() -> Settings {
    static ENV: OnceLock<Settings> = OnceLock::new();
    OVERRIDE.get().unwrap_or_else(|| *ENV.get_or_init(|| Settings::from_vars(|n| std::env::var(n).ok())))
}

/// Runs `f` with `s` in place of the environment's settings on this thread.
pub fn with_settings<R>(s: Settings, f: impl FnOnce() -> R) -> R {
    crate::with_translation_setting(&OVERRIDE, Some(s), f)
}

pub(crate) fn rules(hash: u64) -> Option<Vec<u32>> {
    let s = settings();
    if let Some(pass) = RATE_PASSES.iter().find(|p| p.hash == hash) {
        // (one word for the rate; where the hair's tiles go to the plain program, a second one)
        let rate = if s.full_rate { pass.is } else { 0 };
        return match (s.full_rate, s.hair_cascades == HairCascades::Off) {
            (false, false) => None,
            (true, false) => Some(vec![rate]),
            (_, true) => Some(vec![rate, HAIR_CHANGE]),
        };
    }
    if HAIR_PROGRAMS.iter().any(|p| p.hash == hash) {
        return (s.hair_cascades == HairCascades::Hair).then(|| vec![HAIR_CHANGE]);
    }
    let raw = is_rr_program(hash) && s.rr;
    (is_sun_program(hash) && (s.leaf_alpha || raw)).then(|| {
        let mut words = s.words();
        if is_rr_program(hash) {
            words.push(u32::from(raw));
        }
        words
    })
}

fn is_rr_program(hash: u64) -> bool {
    RR_PROGRAMS.binary_search(&hash).is_ok()
}

pub(crate) fn raw_sun(hash: u64) -> bool {
    is_rr_program(hash) && settings().rr
}

pub(crate) fn leaf_alpha(hash: u64) -> bool {
    is_sun_program(hash) && settings().leaf_alpha
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Leaf {
    Whole,
    Reject,
    Alpha,
}

#[cfg(test)]
pub(crate) fn leaf(kinds: u32, threshold: f32, front: bool) -> Leaf {
    let whole = kinds & KIND_BITS == LEAF_KIND;
    let tested = kinds & NO_TEST_KINDS == 0 && threshold > 0.0;
    let unseen = kinds & SEE_THROUGH_NEVER != 0 || (!front && kinds & TWO_SIDED == 0);
    match (tested, whole, unseen) {
        (false, ..) => Leaf::Whole,
        (true, false, true) => Leaf::Reject,
        _ => Leaf::Alpha,
    }
}

#[cfg(test)]
pub(crate) fn leaf_kinds(kinds: u32, commit: bool) -> u32 {
    let kind = kinds & KIND_BITS;
    let decided = match (commit, kind == LEAF_KIND) {
        (true, _) => LEAF_KIND,
        (false, true) => 0,
        (false, false) => kind,
    };
    (kinds & !KIND_BITS) | decided
}

#[cfg(test)]
pub(crate) fn leaf_commits(kinds: u32, threshold: f32, front: bool, alpha: f32) -> bool {
    match leaf(kinds, threshold, front) {
        Leaf::Whole => kinds & KIND_BITS == LEAF_KIND,
        Leaf::Reject => false,
        Leaf::Alpha => alpha >= threshold,
    }
}

#[cfg(test)]
pub(crate) fn leaf_lod(scale: f32, t: f32, width: u32, height: u32) -> f32 {
    let far = (7.0 + (2.0 * scale * t).log2()).max(0.0);
    let coarsest = ((width.min(height) as f32).log2() - 6.0).max(0.0);
    far.min(coarsest)
}

/// A pass that sorts the screen's 16x16 tiles into classes for the sun's ray-traced shadows: the add
/// that makes the class of a tile to trace, `was` at `at`, becomes `is`, class 22.
///
/// `67353810417f6c19` counts the tiles of each class, a pass between makes each class's dispatch size
/// from the counts, and `4e9b58cc637d9272` writes the tiles into the lists of their classes. A tile to
/// trace has the class `22 + level`, its level (0 to 2, fewer rays the higher) from the pass's
/// constants and the tile's bits. At level 0 always (from Fidelity), leaves and what else the title
/// traces at a fraction of the rate keep up with what casts them. Both passes change together: the
/// second writes a tile into the list the first counted it in.
///
/// Which program takes a class is the CPU's choice: level 0 is the full rate where the title gives its
/// levels to the full, half and quarter rates, and the half rate where it gives them to the half,
/// quarter and eighth. shortcut: Fidelity also runs the full-rate code in the two tiled half-rate
/// programs, through HLSL replacements this build does not have.
struct RatePass {
    hash: u64,
    len: usize,
    fnv: u64,
    at: usize,
    was: u32,
    is: u32,
}

const RATE_PASSES: [RatePass; 2] = [
    // v_add_nc_u32 v3, 22, v3 -> v_mov_b32 v3, 22
    RatePass {
        hash: 0x6735_3810_417f_6c19,
        len: 4800,
        fnv: 0xf674_d57a_15df_1e2c,
        at: 0x248,
        was: 0x4A06_0696,
        is: 0x7E06_0296,
    },
    // v_add_nc_u32 v5, 22, v5 -> v_mov_b32 v5, 22
    RatePass {
        hash: 0x4e9b_58cc_637d_9272,
        len: 4544,
        fnv: 0x4fdb_e2f0_c8d3_ea21,
        at: 0x244,
        was: 0x4A0A_0A96,
        is: 0x7E0A_0296,
    },
];

/// The same two passes, the class of a tile's other program: where the sun is ray traced, a tile the
/// rays shadow also goes to one of the title's "misc" programs, which adds what the rays do not have (the
/// clouds and the like) without the cascaded shadow maps. For a tile around a character's hair (bit
/// 0x8000 of its word, `apps/larp` `hair`) that is one of the four `CS_ShadowRenderTiledMiscHair*`
/// instead: the same program and one block more, which filters the cascades and multiplies their shadow
/// into every pixel of the tile, not only the hair's. So around hair the maps' coarse, crawling edges
/// lie over the rays' result.
///
/// The title needs those maps for hair: its sun rays meet none (`apps/larp` `hair`), so without them a head
/// shadows as if bald and hair glows through its whole volume (seen in play). The layer puts hair in the
/// scene the sun's near rays walk, and those then shadow with it and on it. So by default
/// ([`HairCascades::Off`]) `v_and_b32 v, 0x8000, word` here loses its bit: a tile the rays shadow goes to
/// the plain program. `LARP_SUN_HAIR_CASCADES=hair` leaves the tiles to the hair programs and keeps the maps'
/// shadow to the hair's pixels ([`HAIR_PROGRAMS`]); `1` leaves the title's choice. Only these two passes know
/// the bit: the two that sort with the sun's rays off (`eae3498e6553afa8`, `b8f3f7979d6bbc50`) send no tile
/// to the hair programs.
struct HairPass {
    hash: u64,
    /// The and's first word, and where it stands; its literal is the next.
    at: usize,
    and: u32,
}

const HAIR_BIT: u32 = 0x8000;
/// The rules' word for the hair's change.
const HAIR_CHANGE: u32 = 0x4841_4952;

const HAIR_PASSES: [HairPass; 2] = [
    // v_and_b32 v2, 0x8000, v1
    HairPass { hash: 0x6735_3810_417f_6c19, at: 0x17c, and: 0x3604_02FF },
    // v_and_b32 v4, 0x8000, v3
    HairPass { hash: 0x4e9b_58cc_637d_9272, at: 0x178, and: 0x3608_06FF },
];

/// One of the title's four programs for the tiles around hair (`CS_ShadowRenderTiledMiscHair*`), changed so
/// that the cascaded shadow maps shadow the hair's pixels only. Each has the block that filters the maps
/// two or four times (`blocks`), the same way every time:
///
/// - it starts with `v_cmp_ne_u32 vcc, 6, material` (the hair is material 6, and takes no normal
///   offset). The first `s_waitcnt lgkmcnt(0)` after it, which means nothing to the host, becomes
///   `s_mov_b64 s[100:101], vcc`: the lanes that are not hair. No program of the four uses s99 and up.
/// - it ends by multiplying the maps' shadow `m` into the pixel's `x`: `v_mul_legacy_f32 x, m, x`,
///   `v_cmp_lt_f32 vcc, 1e-4, m`, `s_mov_b64 s[24:25], exec`, `v_cndmask_b32 x, m, x, vcc`. It becomes
///   `v_cndmask_b32 m, m, 1.0, s[100:101]`, the multiply, the `s_mov_b64` and an `s_nop`: `m` is 1 but on
///   hair. The choice that goes only kept `m` itself where it is at most 1e-4, where the product is
///   smaller still; the program takes both for full shadow next (`v_cmpx_lt_f32 exec, 1e-4, x`). `m` and
///   `vcc` are written before they are read again.
struct HairProgram {
    hash: u64,
    len: usize,
    fnv: u64,
    /// The wait's place and the multiply's, for each block.
    blocks: &'static [(usize, usize)],
}

const HAIR_PROGRAMS: [HairProgram; 4] = [
    // CS_ShadowRenderTiledMiscHair
    HairProgram { hash: 0x240c_b516_c1af_0bc3, len: 0x82c0, fnv: 0xcc44_6873_c997_67c6, blocks: &[(0x13b8, 0x289c), (0x4c2c, 0x6104)] },
    // CS_ShadowRenderTiledMiscHairAlpha
    HairProgram { hash: 0x1d44_a723_bdeb_bf27, len: 0x90c0, fnv: 0xbc6b_84f7_f5d6_c802, blocks: &[(0x137c, 0x2f74), (0x52f4, 0x6edc)] },
    // CS_ShadowRenderTiledMiscHairPPPC
    HairProgram {
        hash: 0xb4b0_4272_3270_7598,
        len: 0xff00,
        fnv: 0x8224_245b_d4cb_fcf6,
        blocks: &[(0x1438, 0x2920), (0x5214, 0x66f8), (0x8a90, 0x9f78), (0xc834, 0xdd1c)],
    },
    // CS_ShadowRenderTiledMiscHairAlphaPPPC
    HairProgram {
        hash: 0xabd7_a221_0689_8c66,
        len: 0x11b00,
        fnv: 0x9f01_b41d_7161_9e8d,
        blocks: &[(0x142c, 0x303c), (0x591c, 0x7514), (0x9890, 0xb47c), (0xdd24, 0xf91c)],
    },
];

const WAIT: u32 = 0xBF8C_C07F;
/// `s_mov_b64 s[100:101], vcc`
const KEEP_NOT_HAIR: u32 = 0xBEE4_046A;
/// `s_mov_b64 s[24:25], exec`
const KEEP_EXEC: u32 = 0xBE98_047E;
const NOP: u32 = 0xBF80_0000;

/// The five words at a block's multiply as they become, or `None` where they are not the title's.
fn hair_only(was: [u32; 5]) -> Option<[u32; 5]> {
    let [mul, cmp, tiny, keep, choice] = was;
    // v_mul_legacy_f32 x, m, x: VOP2, its first operand (9 bits) a VGPR
    let (m, x) = (mul & 0xff, (mul >> 17) & 0xff);
    let vop2 = |op: u32| (op << 25) | (x << 17) | (x << 9) | 0x100 | m;
    let title = [vop2(7), 0x7C02_00FF | (m << 9), 0x38D1_B717, KEEP_EXEC, vop2(1)];
    // v_cndmask_b32 m, m, 1.0, s[100:101]: VOP3
    let one = [0xD501_0000 | m, (100 << 18) | (242 << 9) | 0x100 | m];
    ([mul, cmp, tiny, keep, choice] == title).then_some([one[0], one[1], mul, KEEP_EXEC, NOP])
}

fn patch_hair(code: &mut [u8]) {
    let Some(program) = HAIR_PROGRAMS.iter().find(|p| p.len == code.len()) else { return };
    if settings().hair_cascades != HairCascades::Hair || super::super::by_hash::code_key(code) != program.fnv {
        return;
    }
    let word = |code: &[u8], at: usize| u32::from_le_bytes(code[at..at + 4].try_into().expect("a word"));
    for &(wait, multiply) in program.blocks {
        let was = std::array::from_fn(|k| word(code, multiply + 4 * k));
        // (the program's key is the title's, so both always hold)
        if let (WAIT, Some(is)) = (word(code, wait), hair_only(was)) {
            code[wait..wait + 4].copy_from_slice(&KEEP_NOT_HAIR.to_le_bytes());
            for (k, w) in is.into_iter().enumerate() {
                code[multiply + 4 * k..multiply + 4 * k + 4].copy_from_slice(&w.to_le_bytes());
            }
        }
    }
}

fn patch_rate(code: &mut [u8]) {
    let Some(pass) = RATE_PASSES.iter().find(|p| p.len == code.len()) else { return };
    let s = settings();
    let plain = s.hair_cascades == HairCascades::Off;
    if !(s.full_rate || plain) || super::super::by_hash::code_key(code) != pass.fnv {
        return;
    }
    if s.full_rate {
        let word = &mut code[pass.at..pass.at + 4];
        if *word == pass.was.to_le_bytes() {
            word.copy_from_slice(&pass.is.to_le_bytes());
        }
    }
    if plain {
        let hair = HAIR_PASSES.iter().find(|h| h.hash == pass.hash).expect("both passes sort hair");
        let (and, literal) = code[hair.at..hair.at + 8].split_at_mut(4);
        if *and == hair.and.to_le_bytes() && *literal == HAIR_BIT.to_le_bytes() {
            literal.copy_from_slice(&0u32.to_le_bytes());
        }
    }
}

struct Marks {
    len: usize,
    fnv: u64,
    at: &'static [(usize, u32, u32)],
}

const MARK_SRC1: u32 = 0x1ff << 9;
const ZERO_SRC1: u32 = 0x80 << 9;

const BLOCK_MARKS: &[Marks] = &[
    Marks { len: 0xae00, fnv: 0xee37b3ae431d9657, at: &[(0x57dc, 0xd501000f, 0x00012080), (0xaca0, 0xd5010001, 0x00012080)] },
    Marks { len: 0xd140, fnv: 0x1256c480d132fe31, at: &[(0x6928, 0xd5010010, 0x00052080), (0xd018, 0xd5010006, 0x00052080)] },
    Marks { len: 0xdf00, fnv: 0xf86b5059a129011c, at: &[(0x701c, 0xd501000f, 0x00092080), (0xddec, 0xd5010005, 0x00052080)] },
    Marks { len: 0xedc0, fnv: 0xa9df78d844ddaaf2, at: &[(0x7778, 0xd501000f, 0x00012080), (0xec50, 0xd5010001, 0x00012080)] },
    Marks { len: 0xf140, fnv: 0x808d68acb3757c51, at: &[(0x79a0, 0xd501000f, 0x00012080), (0xefdc, 0xd5010001, 0x00012080)] },
    Marks { len: 0xf340, fnv: 0x38496aadfa1b744c, at: &[(0x7a40, 0xd5010012, 0x00092080), (0xf1e8, 0xd5010006, 0x00052080)] },
    Marks { len: 0x13280, fnv: 0xab251761357189a0, at: &[(0x9a00, 0xd501000f, 0x00012080), (0x13100, 0xd5010001, 0x00012080)] },
    Marks { len: 0x152c0, fnv: 0x6fe6bd8c19814733, at: &[(0xa9d8, 0xd5010010, 0x00052080), (0x15194, 0xd5010006, 0x00052080)] },
    Marks { len: 0x15b80, fnv: 0x1f308a3ea7245a42, at: &[(0x7624, 0xd5010012, 0x00012080), (0xe8dc, 0xd5010010, 0x00012080), (0x15a08, 0xd5010005, 0x00012080)] },
    Marks { len: 0x160c0, fnv: 0x27167c6d216fb805, at: &[(0xb0e8, 0xd501000f, 0x00092080), (0x15fb4, 0xd5010005, 0x00052080)] },
    Marks { len: 0x17540, fnv: 0xd578ede8f7ad5ad9, at: &[(0xbb38, 0xd5010012, 0x00092080), (0x173e0, 0xd5010006, 0x00052080)] },
    Marks { len: 0x1c180, fnv: 0xeea01d780b42dd7c, at: &[(0x9794, 0xd5010012, 0x00012080), (0x12c5c, 0xd5010010, 0x00012080), (0x1bfe0, 0xd5010005, 0x00012080)] },
    Marks { len: 0x1ed80, fnv: 0x5ecc721421c2d89e, at: &[(0xa65c, 0xd5010015, 0x00052080), (0x14964, 0xd5010015, 0x00052080), (0x1ebf0, 0xd5010006, 0x00052080)] },
    Marks { len: 0x20280, fnv: 0x03a3ecab252245a6, at: &[(0xad70, 0xd5010017, 0x00092080), (0x15798, 0xd5010014, 0x00092080), (0x20124, 0xd5010005, 0x00052080)] },
    Marks { len: 0x21c40, fnv: 0x205cd93f8d144bff, at: &[(0xb63c, 0xd5010012, 0x00012080), (0x16974, 0xd5010010, 0x00012080), (0x21ac4, 0xd5010005, 0x00012080)] },
    Marks { len: 0x22040, fnv: 0x004d0df516736998, at: &[(0xb798, 0xd5010016, 0x00092080), (0x16b70, 0xd5010013, 0x00092080), (0x21eb8, 0xd5010006, 0x00052080)] },
    Marks { len: 0x286c0, fnv: 0x3b3471499ed3667b, at: &[(0xd8c0, 0xd5010012, 0x00012080), (0x1af24, 0xd5010010, 0x00012080), (0x284ec, 0xd5010005, 0x00012080)] },
    Marks { len: 0x37300, fnv: 0xe26a19ee883564ca, at: &[(0x12874, 0xd5010015, 0x00052080), (0x24d64, 0xd5010015, 0x00052080), (0x37130, 0xd5010006, 0x00052080)] },
    Marks { len: 0x38840, fnv: 0x22d27b65474098e6, at: &[(0x12f94, 0xd5010017, 0x00092080), (0x25b64, 0xd5010014, 0x00092080), (0x3866c, 0xd5010005, 0x00052080)] },
    Marks { len: 0x3a740, fnv: 0xb1ff265b9d060f84, at: &[(0x13a28, 0xd5010016, 0x00092080), (0x27040, 0xd5010013, 0x00092080), (0x3a550, 0xd5010006, 0x00052080)] },
];

#[cfg(test)]
pub(crate) fn body_ordinals(hash: u64) -> std::collections::BTreeSet<u32> {
    let mut first = 0;
    let mut out = std::collections::BTreeSet::new();
    for e in super::table() {
        if e.hash == hash {
            out.extend(e.sites.iter().enumerate().filter(|(_, s)| s.body.is_some()).map(|(k, _)| first + k as u32));
        }
        first += e.sites.len() as u32;
    }
    out
}

pub(crate) fn patch_code(code: &mut [u8]) {
    patch_rate(code);
    patch_hair(code);
    if BLOCK_MARKS.iter().all(|m| m.len != code.len()) {
        return;
    }
    let fnv = super::super::by_hash::code_key(code);
    let Some(marks) = BLOCK_MARKS.iter().find(|m| m.len == code.len() && m.fnv == fnv) else { return };
    if !settings().leaf_alpha {
        return;
    }
    for &(at, op, mark) in marks.at {
        let word = |k: usize| u32::from_le_bytes(code[at + 4 * k..at + 4 * k + 4].try_into().expect("a word"));
        if word(0) == op && word(1) == mark {
            code[at + 4..at + 8].copy_from_slice(&((mark & !MARK_SRC1) | ZERO_SRC1).to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_sorted_and_distinct() {
        assert!(PROGRAMS.windows(2).all(|w| w[0] < w[1]));
        assert!(PROGRAMS.iter().all(|&h| is_sun_program(h)));
        assert!(!is_sun_program(0x0789_3bfb_77fe_cebb));
    }

    #[test]
    fn settings_parse_their_variables() {
        let of = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, String)> = pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
            Settings::from_vars(move |n| pairs.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone()))
        };
        assert_eq!(of(&[]), Settings::DEFAULT);
        assert!(!of(&[("LARP_SUN_LEAF_ALPHA", "0")]).leaf_alpha);
        assert!(!of(&[("LARP_SUN_LEAF_ALPHA", " Off ")]).leaf_alpha);
        assert!(of(&[("LARP_SUN_LEAF_ALPHA", "junk")]).leaf_alpha);
        assert!(!of(&[("LARP_SUN_FULL_RATE", "0")]).full_rate);
        for (value, want) in [("1", HairCascades::Tile), (" Off ", HairCascades::Off), ("hair", HairCascades::Hair)] {
            assert_eq!(of(&[("LARP_SUN_HAIR_CASCADES", value)]).hair_cascades, want, "{value}");
        }
        let bald = ("LARP_HAIR_SUN_SHADOWS", "off");
        assert_eq!(of(&[bald]).hair_cascades, HairCascades::Hair, "the maps stay where the rays meet no hair");
        assert_eq!(of(&[bald, ("LARP_SUN_HAIR_CASCADES", "0")]).hair_cascades, HairCascades::Off);
        assert!(of(&[("LARP_SUN_LEAF_ALPHA", " On ")]).leaf_alpha);
        assert!(of(&[("LARP_SUN_LEAF_MIP0", "1")]).leaf_mip0);
        assert!(!of(&[("LARP_SUN_RR", "0")]).rr);
        assert_eq!(of(&[("LARP_SUN_LEAF_LOD_SCALE", "0.01")]).leaf_lod_scale, 0.01);
        for bad in ["-1", "0", "nan", "inf", "x"] {
            assert_eq!(of(&[("LARP_SUN_LEAF_LOD_SCALE", bad)]).leaf_lod_scale, LEAF_LOD_SCALE, "{bad}");
        }
    }

    #[test]
    fn rule_words_tell_every_setting_apart_and_off_ignores_the_rest() {
        let on = Settings::DEFAULT;
        let off = Settings { leaf_alpha: false, ..on };
        assert!(on.leaf_alpha);
        assert_eq!(off.words(), Settings { leaf_mip0: true, leaf_lod_scale: 2.0, ..off }.words());
        let words = [
            off.words(),
            on.words(),
            Settings { leaf_mip0: true, ..on }.words(),
            Settings { leaf_lod_scale: 0.01, ..on }.words(),
        ];
        for (i, a) in words.iter().enumerate() {
            for b in &words[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(
            Settings { leaf_mip0: true, ..on }.words(),
            Settings { leaf_mip0: true, leaf_lod_scale: 0.5, ..on }.words()
        );
    }

    #[test]
    fn overrides_reach_rules_only_for_sun_programs() {
        let on = Settings::DEFAULT;
        with_settings(Settings { leaf_alpha: false, ..on }, || {
            assert_eq!(rules(PROGRAMS[1]), None);
            assert!(!leaf_alpha(PROGRAMS[1]));
        });
        with_settings(on, || {
            assert_eq!(rules(PROGRAMS[1]), Some(on.words()));
            assert!(leaf_alpha(PROGRAMS[19]));
            assert_eq!(rules(0x0789_3bfb_77fe_cebb), None);
            assert!(!leaf_alpha(0x0789_3bfb_77fe_cebb));
        });
    }

    #[test]
    fn rr_programs_are_sorted_full_rate_sun_programs_and_take_a_rule_word() {
        assert!(RR_PROGRAMS.windows(2).all(|w| w[0] < w[1]));
        assert!(RR_PROGRAMS.iter().all(|&h| is_sun_program(h)));
        assert!(Settings::DEFAULT.rr);
        let raw = Settings { leaf_alpha: false, ..Settings::DEFAULT };
        let off = Settings { rr: false, ..raw };
        let leaf = Settings { leaf_alpha: true, ..off };
        let on = with_settings(raw, || (rules(RR_PROGRAMS[0]), rules(PROGRAMS[1]), raw_sun(RR_PROGRAMS[7]), raw_sun(PROGRAMS[1])));
        let gone = with_settings(off, || (rules(RR_PROGRAMS[0]), rules(PROGRAMS[1]), raw_sun(RR_PROGRAMS[7])));
        let leaf_only = with_settings(leaf, || (rules(RR_PROGRAMS[0]), rules(PROGRAMS[1])));
        assert_eq!(on.0, Some(vec![0, 1]));
        assert_eq!((gone.0, gone.1, on.1), (None, None, None));
        assert_eq!(leaf_only.0, Some([leaf.words(), vec![0]].concat()));
        assert_eq!(leaf_only.1, Some(leaf.words()));
        assert!(on.2 && !on.3 && !gone.2);
    }

    #[test]
    fn both_classing_passes_take_the_highest_rate_together_and_only_when_asked() {
        let text = |w: u32| {
            let code: Vec<u8> = [w, 0xBF81_0000].iter().flat_map(|w| w.to_le_bytes()).collect();
            crate::gfx10::decode(&code).unwrap()[0].text(false)
        };
        for (p, reg) in RATE_PASSES.iter().zip(["v3", "v5"]) {
            assert!(!is_sun_program(p.hash) && p.at + 4 <= p.len);
            assert_eq!(text(p.was), format!("v_add_nc_u32 {reg}, 22, {reg}"));
            assert_eq!(text(p.is), format!("v_mov_b32 {reg}, 22"));
            let plain = Settings { hair_cascades: HairCascades::Off, ..Settings::DEFAULT };
            for hair_cascades in [HairCascades::Hair, HairCascades::Tile] {
                let maps = Settings { hair_cascades, ..Settings::DEFAULT };
                assert_eq!(with_settings(maps, || rules(p.hash)), Some(vec![p.is]));
                assert_eq!(with_settings(Settings { full_rate: false, ..maps }, || rules(p.hash)), None);
            }
            assert_eq!(with_settings(plain, || rules(p.hash)), Some(vec![p.is, HAIR_CHANGE]));
            assert_eq!(
                with_settings(Settings { full_rate: false, ..plain }, || rules(p.hash)),
                Some(vec![0, HAIR_CHANGE])
            );
            let mut other = vec![0u8; p.len];
            other[p.at..p.at + 4].copy_from_slice(&p.was.to_le_bytes());
            let before = other.clone();
            with_settings(Settings::DEFAULT, || patch_code(&mut other));
            assert_eq!(other, before, "another program of the same length");
        }
    }

    #[test]
    fn a_hair_blocks_words_become_the_choice_of_one_off_the_hair() {
        let text = |words: &[u32]| -> Vec<String> {
            let code: Vec<u8> = words.iter().chain(&[0xBF81_0000]).flat_map(|w| w.to_le_bytes()).collect();
            crate::gfx10::decode(&code).unwrap().iter().map(|i| i.text(true)).collect()
        };
        assert_eq!(text(&[KEEP_NOT_HAIR])[0], "s_mov_b64 s[100:101], vcc");
        // 240cb516c1af0bc3 at 0x289c
        let title = [0x0E10_1120, 0x7C02_40FF, 0x38D1_B717, KEEP_EXEC, 0x0210_1120];
        let now = text(&hair_only(title).unwrap());
        assert_eq!(now[0], "v_cndmask_b32 v32, v32, 1.0, s[100:101]");
        assert_eq!(now[1], "v_mul_legacy_f32 v8, v32, v8");
        assert_eq!(&now[2..5], ["s_mov_b64 s[24:25], exec", "s_nop 0x0000", "s_endpgm"]);
        for k in 0..5 {
            let mut other = title;
            other[k] ^= 1 << 9;
            assert_eq!(hair_only(other), None, "word {k}");
        }
    }

    #[test]
    #[ignore = "requires LARP_DETERMINISM_CORPUS with the four hair programs' .dxbc containers"]
    fn corpus_hair_programs_keep_the_maps_to_the_hair_only_when_asked() {
        let dir = std::path::PathBuf::from(std::env::var_os("LARP_DETERMINISM_CORPUS").unwrap());
        let mut others = Vec::new();
        for p in &HAIR_PROGRAMS {
            let raw = std::fs::read(dir.join(format!("{:016x}.dxbc", p.hash))).unwrap();
            let c = crate::Container::parse(&raw).unwrap();
            let stored = crate::native::native_programs(c.part(crate::FourCC::DXIL).unwrap().data).unwrap()[0].code.clone();
            let key = (stored.len(), super::super::super::by_hash::code_key(&stored));
            if key != (p.len, p.fnv) {
                others.push(format!("{:016x} {:#x} {:#018x}", p.hash, key.0, key.1));
                continue;
            }
            for hair_cascades in [HairCascades::Off, HairCascades::Hair, HairCascades::Tile] {
                with_settings(Settings { hair_cascades, ..Settings::DEFAULT }, || {
                    let mut now = stored.clone();
                    patch_code(&mut now);
                    let words: Vec<usize> =
                        (0..stored.len()).step_by(4).filter(|&k| stored[k..k + 4] != now[k..k + 4]).collect();
                    let hair = hair_cascades == HairCascades::Hair;
                    // (the wait; and of the five at the multiply all but the kept `s_mov_b64`)
                    let expected: Vec<usize> = p
                        .blocks
                        .iter()
                        .filter(|_| hair)
                        .flat_map(|&(w, m)| [w, m, m + 4, m + 8, m + 16])
                        .collect();
                    assert_eq!(words, expected, "{:016x} {hair_cascades:?}", p.hash);
                    assert_eq!(rules(p.hash).is_some(), hair);
                });
            }
        }
        assert!(others.is_empty(), "other lengths or keys: {others:?}");
    }

    #[test]
    fn the_hair_test_of_both_classing_passes_is_the_and_with_its_bit() {
        for (h, (d, s)) in HAIR_PASSES.iter().zip([("v2", "v1"), ("v4", "v3")]) {
            let text = |bit: u32| {
                let code: Vec<u8> = [h.and, bit, 0xBF81_0000].iter().flat_map(|w| w.to_le_bytes()).collect();
                crate::gfx10::decode(&code).unwrap()[0].text(false)
            };
            assert!(text(HAIR_BIT).starts_with(&format!("v_and_b32 {d}, ")) && text(HAIR_BIT).ends_with(s), "{}", text(HAIR_BIT));
            assert!(text(0).starts_with(&format!("v_and_b32 {d}, ")));
            assert!(RATE_PASSES.iter().any(|p| p.hash == h.hash && h.at + 8 <= p.at));
        }
    }

    #[test]
    #[ignore = "requires LARP_DETERMINISM_CORPUS with the two classing passes' .dxbc containers"]
    fn corpus_classing_passes_send_hair_to_the_plain_program_only_when_asked() {
        let dir = std::path::PathBuf::from(std::env::var_os("LARP_DETERMINISM_CORPUS").unwrap());
        for h in &HAIR_PASSES {
            let raw = std::fs::read(dir.join(format!("{:016x}.dxbc", h.hash))).unwrap();
            let c = crate::Container::parse(&raw).unwrap();
            let stored =
                || crate::native::native_programs(c.part(crate::FourCC::DXIL).unwrap().data).unwrap()[0].code.clone();
            use HairCascades::{Hair, Off, Tile};
            for (full_rate, hair_cascades) in
                [(false, Off), (false, Hair), (false, Tile), (true, Off), (true, Hair), (true, Tile)]
            {
                with_settings(Settings { full_rate, hair_cascades, ..Settings::DEFAULT }, || {
                    let (was, mut now) = (stored(), stored());
                    patch_code(&mut now);
                    let words: Vec<usize> = (0..was.len() / 4).filter(|k| was[4 * k..4 * k + 4] != now[4 * k..4 * k + 4]).collect();
                    let rate = RATE_PASSES.iter().find(|p| p.hash == h.hash).unwrap().at / 4;
                    let expected: Vec<usize> =
                        (hair_cascades == Off).then_some(h.at / 4 + 1).into_iter().chain(full_rate.then_some(rate)).collect();
                    assert_eq!(words, expected, "{:016x} {full_rate} {hair_cascades:?}", h.hash);
                });
            }
        }
    }

    #[test]
    #[ignore = "requires LARP_DETERMINISM_CORPUS with the two classing passes' .dxbc containers"]
    fn corpus_classing_passes_are_patched_at_the_class() {
        let dir = std::path::PathBuf::from(std::env::var_os("LARP_DETERMINISM_CORPUS").unwrap());
        for p in &RATE_PASSES {
            let raw = std::fs::read(dir.join(format!("{:016x}.dxbc", p.hash))).unwrap();
            let c = crate::Container::parse(&raw).unwrap();
            let word = |full_rate: bool| {
                with_settings(Settings { full_rate, ..Settings::DEFAULT }, || {
                    let mut code =
                        crate::native::native_programs(c.part(crate::FourCC::DXIL).unwrap().data).unwrap()[0].code.clone();
                    assert_eq!((code.len(), super::super::super::by_hash::code_key(&code)), (p.len, p.fnv));
                    patch_code(&mut code);
                    u32::from_le_bytes(code[p.at..p.at + 4].try_into().unwrap())
                })
            };
            assert_eq!((word(false), word(true)), (p.was, p.is), "{:016x}", p.hash);
        }
    }

    struct Plain;

    impl Words for Plain {
        type W = u32;

        fn word(&mut self, k: u32) -> u32 {
            k
        }

        fn op(&mut self, op: WordOp, a: u32, b: u32) -> u32 {
            match op {
                WordOp::Add => a.wrapping_add(b),
                WordOp::Mul => a.wrapping_mul(b),
                WordOp::Shl => a << b,
                WordOp::LShr => a >> b,
                WordOp::Or => a | b,
                WordOp::Xor => a ^ b,
                WordOp::And => a & b,
            }
        }
    }

    #[test]
    fn xxhash32_matches_the_reference_digests_of_three_little_endian_words() {
        assert_eq!(xxhash32(&mut Plain, [0, 0, 0]), 0x31b8_da82);
        assert_eq!(xxhash32(&mut Plain, [1, 2, 3]), 0x1f57_8c88);
        assert_eq!(xxhash32(&mut Plain, [127, 1000, 0x1_002a]), 0x7db1_9ebb);
    }

    #[test]
    fn raw_noise_draws_the_texel_and_keeps_the_slice_bits() {
        let index = 0xabcd_ef12;
        let drawn = raw_noise(&mut Plain, 127, 1000, 0x1_002a, index);
        assert_eq!(drawn, (0x7db1_9ebb & 131_071) | (index & 4_294_836_224));
        assert_ne!(raw_noise(&mut Plain, 127, 1000, 0x1_002b, index), drawn);
    }

    #[test]
    fn leaf_truth_table() {
        let leaf3 = 3;
        let other = 1;
        for (kinds, threshold, front, want) in [
            (leaf3, 0.5, true, Leaf::Alpha),
            (leaf3, 0.5, false, Leaf::Alpha),
            (leaf3 | SEE_THROUGH_NEVER, 0.5, true, Leaf::Alpha),
            (leaf3, 0.0, true, Leaf::Whole),
            (leaf3, -1.0, true, Leaf::Whole),
            (leaf3, f32::NAN, true, Leaf::Whole),
            (leaf3 | 0x4000, 0.5, true, Leaf::Whole),
            (leaf3 | 0x2_0000, 0.5, true, Leaf::Whole),
            (other, 0.5, true, Leaf::Alpha),
            (other | SEE_THROUGH_NEVER, 0.5, true, Leaf::Reject),
            (other | SEE_THROUGH_NEVER | TWO_SIDED, 0.5, false, Leaf::Reject),
            (other, 0.5, false, Leaf::Reject),
            (other | TWO_SIDED, 0.5, false, Leaf::Alpha),
            (other | 0x8000, 0.5, false, Leaf::Whole),
            (other, 0.0, true, Leaf::Whole),
        ] {
            assert_eq!(leaf(kinds, threshold, front), want, "{kinds:#x} {threshold} {front}");
        }
    }

    #[test]
    fn commits_follow_the_reference_test() {
        let reference = |kinds: u32, threshold: f32, front: bool, alpha: f32| {
            let whole = kinds & 7 == 3;
            if kinds & 0x3_C000 != 0 || !(0.0 < threshold) {
                return whole;
            }
            if !whole && (kinds & 512 != 0 || (!front && kinds & 256 == 0)) {
                return false;
            }
            alpha >= threshold
        };
        for kinds in [0u32, 1, 2, 3, 4, 7, 0x103, 0x203, 0x301, 0x101, 0x201, 0x4003, 0x2_0001, 0x10b] {
            for threshold in [-0.5f32, 0.0, 0.25, 0.5, f32::NAN] {
                for front in [false, true] {
                    for alpha in [0.0f32, 0.25, 0.49, 0.5, 1.0] {
                        assert_eq!(
                            leaf_commits(kinds, threshold, front, alpha),
                            reference(kinds, threshold, front, alpha),
                            "{kinds:#x} {threshold} {front} {alpha}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rewritten_kinds_decide_as_the_commit_and_keep_the_other_bits() {
        for kinds in [0u32, 1, 3, 5, 7, 0xffff_fff8, 0x1234_5673, 0x1234_5671] {
            for commit in [false, true] {
                let k = leaf_kinds(kinds, commit);
                assert_eq!(k & 7 == 3, commit, "{kinds:#x} {commit}");
                assert_eq!(k & !7, kinds & !7);
                if !commit && kinds & 7 != 3 {
                    assert_eq!(k, kinds);
                }
            }
        }
    }

    #[test]
    fn lod_rises_with_distance_and_stops_at_64_texels() {
        let s = LEAF_LOD_SCALE;
        assert_eq!(leaf_lod(s, 0.0, 1024, 1024), 0.0);
        assert_eq!(leaf_lod(s, 0.5, 1024, 1024), 0.0);
        let near = leaf_lod(s, 5.0, 4096, 4096);
        let far = leaf_lod(s, 20.0, 4096, 4096);
        assert!((far - near - 2.0).abs() < 1e-4, "{near} {far}");
        assert_eq!(leaf_lod(s, 1.0e6, 1024, 512), 3.0);
        assert_eq!(leaf_lod(s, 1.0e6, 32, 32), 0.0);
        assert_eq!(leaf_lod(s, 1.0e6, 0, 0), 0.0);
    }

    #[test]
    fn marks_are_vop3_cndmasks_of_16_and_patch_to_0() {
        for m in BLOCK_MARKS {
            assert!(!m.at.is_empty());
            for &(at, op, mark) in m.at {
                assert_eq!(op >> 16, 0xD501, "{:#x} {at:#x}", m.fnv);
                assert_eq!(mark & 0x1ff, 0x80, "{:#x} {at:#x}", m.fnv);
                assert_eq!(mark & MARK_SRC1, 0x90 << 9, "{:#x} {at:#x}", m.fnv);
                assert!(at.is_multiple_of(4) && at + 8 <= m.len);
            }
        }
        assert!(BLOCK_MARKS.windows(2).all(|w| (w[0].len, w[0].fnv) < (w[1].len, w[1].fnv)));
    }
}
