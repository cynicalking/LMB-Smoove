//! `tree_quality`: how far away trees and plants keep their detailed models.
//!
//! A tree has up to four models, and the title takes the first whose distance (mesh +0x70, 18, 30 and 45 m for many, 10,
//! 20 and 30 for plants) times the view's number times a factor is past the camera's: a tree one walks up to springs
//! into its full model with moving leaves at 10 to 20 m. The title's factor for these is 1 at every setting; what High
//! and Ultra move is where the flat far tree takes over, and there trees vanished ([`HANDOFF`], kept at 1).
//!
//! Here the factor is the setting's: twice as far at High, four times at Ultra (`LARP_TREE_DETAIL`, `1.5` .. `8`;
//! `0`: one and a half and twice, for the trees of [`tree_keys::TREES`] alone, as LMB has it). It is for all that stand
//! in the title's table of trees and plants with a full model, 801 kinds where the list has 403. The last model keeps
//! its room, and a pass that has not the models for a factor gets the next smaller one.
//!
//! What is smaller than a tree has numbers of its own, never more than the trees': small trees and palms, with a radius
//! under [`TREE_FROM`], four times (`LARP_SMALL_TREE_DETAIL`), bushes and plants, under [`SMALL_FROM`], two and a half
//! times (`LARP_PLANT_DETAIL`; `1` .. `8` both). In dense green most of what stands there is that small, and the ground
//! covered grows with the square of the factor. (Both had one and a half until step 105; a city street has as many of
//! them as of trees, and they changed their models 15 to 45 m in front of the player.)
//!
//! In some passes a model has nothing to draw, and the title says "no model" for them. That is no failure: asked again
//! with a smaller factor it gave the next coarser one, in front of the player ([`none_here`]; `LARP_TREE_PASSES=0`).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "tree_keys.rs"]
mod tree_keys;

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const CURRENT: usize = 0x068b_d138;
const LOOKUP: usize = 0x0529_0f80;
const COUNT: usize = 0x0767_65a4;
const ROWS: usize = 0x0767_65a8;
const GROUPS: usize = 0x0767_65b0;
const MAP: usize = 0x0767_65b8;
const ONE: usize = 0x05fc_6ed8;
const SCALAR: usize = 0x000b_0760;
const BOUNDS: usize = 0x0006_dfe0;
const DRAW: usize = 0x0557_9ce0;
const DRAW_ALT: usize = 0x04ed_f2b0;
const HANDOFF: usize = 0x00dc_576f;
const STOCK: [u8; 8] = [0xc5, 0xfa, 0x59, 0x05, 0xc1, 0x79, 0xaf, 0x05];
const FIXED: [u8; 8] = [0xc5, 0xfa, 0x59, 0x05, 0x61, 0x17, 0x20, 0x05];
const UNIT_ARG: [u8; 8] = [0xc7, 0x44, 0x24, 0x48, 0, 0, 0x80, 0x3f];

static BASE: AtomicUsize = AtomicUsize::new(0);
type Ptr = *const u8;
type Lookup = unsafe extern "win64" fn(u32) -> u32;
type Scalar = unsafe extern "win64" fn(*mut u32, *mut i32, Ptr, u32, u32, u32, f32, u32, u8, f32);
type Bounds = unsafe extern "win64" fn(Ptr, Ptr, Ptr, f32, *mut u16);
type Draw = unsafe extern "win64" fn(Ptr, *mut f32, *mut f32) -> u32;

#[inline]
unsafe fn field<T: Copy>(p: Ptr, offset: usize) -> T {
    unsafe { p.add(offset).cast::<T>().read_unaligned() }
}

/// The factors there are, the largest first.
const STEPS: [f32; 6] = [8.0, 6.0, 4.0, 3.0, 2.0, 1.5];
const ULTRA: f32 = 4.0;

/// Ultra's factor by `LARP_TREE_DETAIL`, High's being half of it and 1.5 at least; `None`: LMB's own two and its list.
fn asked(value: Option<&str>) -> Option<f32> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => None,
        Some(v) => Some(v.parse().ok().filter(|n: &f32| n.is_finite() && *n > 0.0).unwrap_or(ULTRA).clamp(1.5, 8.0)),
        None => Some(ULTRA),
    }
}

/// The radius from which on a plant counts as a tree, in metres: some 6 m tall; and as a small tree: some 3 m.
const TREE_FROM: f32 = 3.0;
const SMALL_FROM: f32 = 1.5;
const SMALL_TREES: f32 = 4.0;
const PLANTS: f32 = 2.5;
/// In a thing: the radius of the sphere round it (the collector of the ray-traced scenes reads it there too,
/// title+0x32635f6).
const RADIUS: usize = 0xF0;

/// The largest factor for what is smaller than a tree.
fn smaller_asked(value: Option<&str>, without: f32) -> f32 {
    value.and_then(|v| v.trim().parse().ok()).filter(|n: &f32| n.is_finite()).unwrap_or(without).clamp(1.0, 8.0)
}

/// The factors for small trees and for plants, by `LARP_SMALL_TREE_DETAIL` and `LARP_PLANT_DETAIL`.
fn smaller() -> [f32; 2] {
    static SMALLER: OnceLock<[f32; 2]> = OnceLock::new();
    *SMALLER.get_or_init(|| {
        [("LARP_SMALL_TREE_DETAIL", SMALL_TREES), ("LARP_PLANT_DETAIL", PLANTS)]
            .map(|(name, without)| smaller_asked(std::env::var(name).ok().as_deref(), without))
    })
}

/// The factor for a plant of this radius where a tree has `tree`. One whose radius makes no sense counts as a tree.
#[inline]
fn by_size(tree: f32, radius: f32, [small, plants]: [f32; 2]) -> f32 {
    if !(radius > 0.0 && radius < TREE_FROM) {
        tree
    } else if radius < SMALL_FROM {
        tree.min(plants)
    } else {
        tree.min(small)
    }
}

/// Whether the title looks up, for a pass of this kind, which models have anything to draw in it (title+0x6e1b2): then no
/// model at all is its answer, and not a factor it cannot do.
fn looks_up(kind: u32) -> bool {
    matches!(kind, 0x16..=0x1C | 0x23 | 0x30 | 0x41..=0x53 | 0x55)
}

fn passes() -> bool {
    static PASSES: OnceLock<bool> = OnceLock::new();
    *PASSES.get_or_init(|| !matches!(std::env::var("LARP_TREE_PASSES").ok().map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("0" | "off" | "false" | "no")))
}

/// Whether "no model" for this group in this pass is what the title means to say.
///
/// # Safety
/// The arguments of [`bounds`].
unsafe fn none_here(obj: Ptr, entity: Ptr, pass: Ptr) -> bool {
    // (The places are those the title's own function reads: title+0x6e156, +0x6e193, +0x6e1b6.)
    passes() && unsafe { field::<u8>(entity, 0x94) & 3 == 0 && field::<usize>(obj, 0x218) != 0 && looks_up(field::<u32>(pass, 8)) }
}

fn ours() -> Option<f32> {
    static OURS: OnceLock<Option<f32>> = OnceLock::new();
    *OURS.get_or_init(|| asked(std::env::var("LARP_TREE_DETAIL").ok().as_deref()))
}

/// The factor for the title's number of the setting (1.5 at High, 2 at Ultra, 1 below).
#[inline]
fn requested(title: f32, ours: Option<f32>) -> f32 {
    match ours {
        Some(ultra) if title == 2.0 => ultra,
        Some(ultra) if title == 1.5 => (ultra * 0.5).max(1.5),
        None if title == 1.5 || title == 2.0 => title,
        _ => 1.0,
    }
}

/// The factors to try for `k`: itself, then the smaller ones of [`STEPS`].
fn down_from(k: f32) -> impl Iterator<Item = f32> {
    std::iter::once(k).chain(STEPS.into_iter().filter(move |&s| s < k)).filter(|&s| s > 1.0)
}

#[inline]
fn best_fit(d: &[f32; 4], last: usize, requested: f32) -> f32 {
    if !(1..=3).contains(&last) || !(requested > 1.0 && requested <= STEPS[0]) {
        return 1.0;
    }
    let mut prev = 0.0;
    for &at in &d[..=last] {
        if !at.is_finite() || at <= prev {
            return 1.0;
        }
        prev = at;
    }
    down_from(requested).find(|k| d[last - 1] * k < d[last]).unwrap_or(1.0)
}

#[inline]
unsafe fn factor(base: usize, obj: Ptr, mesh: Ptr, last: u32) -> f32 {
    if last == 0 || last > 3 || mesh.is_null() || obj.is_null() {
        return 1.0;
    }
    unsafe {
        let ours = ours();
        let k = requested(((base + CURRENT) as *const f32).read_volatile(), ours);
        if k <= 1.0 || field::<Ptr>(obj, 8) != mesh || u32::from(field::<u8>(obj, 0x127) & 3) != last
        {
            return 1.0;
        }
        let handle = field::<u32>(obj, 0x100);
        if handle & 0x3f_ffff == 0x3f_ffff {
            return 1.0;
        }
        let count = ((base + COUNT) as *const u32).read_volatile();
        let rows = ((base + ROWS) as *const Ptr).read_volatile();
        let groups = ((base + GROUPS) as *const u32).read_volatile();
        if rows.is_null()
            || count == 0
            || count > 65535
            || !groups.is_power_of_two()
            || ((base + MAP) as *const Ptr).read_volatile().is_null()
        {
            return 1.0;
        }
        let lookup: Lookup = std::mem::transmute(base + LOOKUP);
        let id = lookup(handle);
        if id >= count {
            return 1.0;
        }
        let row = rows.add(id as usize * 0xe0);
        if field::<u32>(row, 0) != handle
            || field::<u8>(row, 0x24) == 0
            || field::<u16>(row, 0x2a) != id as u16
            || ours.is_none() && tree_keys::TREES.binary_search(&field::<u64>(row, 0x10)).is_err()
        {
            return 1.0;
        }
        for i in 0..4 {
            let present = field::<usize>(mesh, 0x50 + i * 8) != 0;
            if present != (i <= last as usize) {
                return 1.0;
            }
        }
        let k = if ours.is_some() { by_size(k, field(obj, RADIUS), smaller()) } else { k };
        let d = field::<[f32; 4]>(mesh, 0x70);
        best_fit(&d, last as usize, k)
    }
}

#[unsafe(naked)]
unsafe extern "win64" fn ordinary() {
    core::arch::naked_asm!("mov [rsp + 0x50], rbx", "jmp {}", sym scalar)
}

#[unsafe(naked)]
unsafe extern "win64" fn shared() {
    core::arch::naked_asm!("mov [rsp + 0x50], rdi", "jmp {}", sym scalar)
}

#[unsafe(naked)]
unsafe extern "win64" fn reselect() {
    core::arch::naked_asm!("mov [rsp + 0x50], r14", "jmp {}", sym scalar)
}

#[allow(clippy::too_many_arguments)]
unsafe extern "win64" fn scalar(
    index: *mut u32,
    fade: *mut i32,
    mesh: Ptr,
    flags: u32,
    shift: u32,
    last: u32,
    distance: f32,
    forced: u32,
    lock: u8,
    obj: Ptr,
) {
    let base = BASE.load(Ordering::Acquire);
    unsafe {
        let original: Scalar = std::mem::transmute(base + SCALAR);
        let k = factor(base, obj, mesh, last);
        original(index, fade, mesh, flags, shift, last, distance, forced, lock, k);
    }
}

unsafe extern "win64" fn bounds(obj: Ptr, entity: Ptr, pass: Ptr, scale: f32, mask: *mut u16) {
    let base = BASE.load(Ordering::Acquire);
    unsafe {
        let original: Bounds = std::mem::transmute(base + BOUNDS);
        let last = u32::from(field::<u8>(obj, 0x127) & 3);
        if last != 0 && scale.is_finite() && scale > 0.0 {
            let k = factor(base, obj, field(obj, 8), last);
            for k in down_from(k).filter(|k| (scale * k).is_finite()) {
                original(obj, entity, pass, scale * k, mask);
                if mask.read_unaligned() & 31 != 0 || none_here(obj, entity, pass) {
                    return;
                }
            }
        }
        original(obj, entity, pass, scale, mask);
    }
}

unsafe extern "win64" fn distances<const RVA: usize>(obj: Ptr, out: *mut f32, fades: *mut f32) -> u32 {
    let base = BASE.load(Ordering::Acquire);
    unsafe {
        let original: Draw = std::mem::transmute(base + RVA);
        let last = original(obj, out, fades);
        if (1..=3).contains(&last) {
            let k = factor(base, obj, field(obj, 8), last);
            if k > 1.0 {
                let d = out.cast::<[f32; 4]>().read_unaligned();
                let k = best_fit(&d, last as usize, k);
                if k > 1.0 {
                    for (i, &v) in d[..last as usize].iter().enumerate() {
                        out.add(i).write_unaligned(v * k);
                    }
                }
            }
        }
        last
    }
}

unsafe fn matches(at: usize, expected: &[u8]) -> bool {
    unsafe { std::slice::from_raw_parts(at as Ptr, expected.len()) == expected }
}

unsafe fn restore(at: usize, old: &[u8]) -> anyhow::Result<()> {
    unsafe {
        if !matches(at, old) {
            let now = std::slice::from_raw_parts(at as Ptr, old.len()).to_vec();
            let _ = larp_loader::patch(at, &now, old);
            anyhow::ensure!(matches(at, old), "tree v10 could not restore {at:#x}");
        }
    }
    Ok(())
}

fn supported(hash: &str) -> bool {
    hash.eq_ignore_ascii_case(BUILD)
}

pub(super) unsafe fn install(hash: &str, image: &larp_loader::LoadedImage) -> anyhow::Result<bool> {
    if !supported(hash) {
        tracing::warn!("tree v10 skipped, unsupported title build");
        return Ok(false);
    }
    unsafe { install_at(image.base()) }
}

unsafe fn install_at(base: usize) -> anyhow::Result<bool> {
    let check = |rva, expected: &[u8]| unsafe { matches(base + rva, expected) };

    let world: &[(usize, &[u8])] = &[
        (HANDOFF, &STOCK),
        (ONE, &[0, 0, 128, 63]),
        (0x0620_34b8, &[0, 0, 128, 63, 0, 0, 128, 63, 0, 0, 192, 63, 0, 0, 0, 64]),
        (0x0556_43be, &[0x48, 0x8b, 0x15, 0xb3, 0x22, 0x11, 2]),
        (0x054e_4ae3, &[0xc5, 0xfa, 0xc2, 5, 0x34, 0x25, 0xae, 0, 1]),
    ];
    for &(at, want) in world {
        if !check(at, want) {
            tracing::warn!("tree v10 skipped, unexpected tree settings at {at:#x}");
            return Ok(false);
        }
    }
    unsafe {
        if larp_loader::patch(base + HANDOFF, &STOCK, &FIXED).is_err() || !check(HANDOFF, &FIXED) {
            restore(base + HANDOFF, &STOCK)?;
            tracing::warn!("tree v10 skipped, could not install 1x handoff");
            return Ok(false);
        }
    }

    let guards: &[(usize, &[u8])] = &[
        (
            LOOKUP,
            &[0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x8b, 0x05, 0x24, 0x56, 0x3e, 0x02],
        ),
        (SCALAR, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53]),
        (BOUNDS, &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53]),
        (DRAW, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0xc5]),
        (DRAW_ALT, &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x28]),
        (0x0005_1be1, &[0x48, 0x89, 0xcb]),
        (0x0008_fe5e, &[0x48, 0x89, 0xcf]),
        (0x0509_3273, &[0x49, 0x89, 0xce]),
        (0x0005_1c76, &UNIT_ARG),
        (0x0008_ff16, &UNIT_ARG),
        (0x0509_3f36, &UNIT_ARG),
        (0x0646_d1e0, &(base + 0x04e6_56e0).to_le_bytes()),
        (0x0646_d850, &(base + 0x04e6_56e0).to_le_bytes()),
        (0x0646_deb0, &(base + 0x04ed_f480).to_le_bytes()),
    ];
    let calls = [
        (0x0005_1c8c, [0xe8, 0xcf, 0xea, 0x05, 0x00], ordinary as *const () as usize),
        (0x0008_ff2c, [0xe8, 0x2f, 0x08, 0x02, 0x00], shared as *const () as usize),
        (0x0509_3f4a, [0xe8, 0x11, 0xc8, 0x01, 0xfb], reselect as *const () as usize),
        (0x04ec_70d1, [0xe8, 0x0a, 0x6f, 0x1a, 0xfb], bounds as *const () as usize),
        (0x0557_9b17, [0xe8, 0xc4, 0x44, 0xaf, 0xfa], bounds as *const () as usize),
    ];
    let slots = [
        (0x0646_d1e8, (base + DRAW).to_le_bytes(), distances::<DRAW> as *const () as usize),
        (0x0646_d858, (base + DRAW).to_le_bytes(), distances::<DRAW> as *const () as usize),
        (0x0646_deb8, (base + DRAW_ALT).to_le_bytes(), distances::<DRAW_ALT> as *const () as usize),
    ];
    if guards.iter().any(|&(a, want)| !check(a, want))
        || calls.iter().any(|(a, want, _)| !check(*a, want))
        || slots.iter().any(|(a, want, _)| !check(*a, want))
    {
        tracing::warn!("tree v10 kept 1x requests and handoff only, conflicting mesh code");
        return Ok(false);
    }

    let mut undo: Vec<(usize, &[u8])> = Vec::with_capacity(calls.len() + slots.len());
    unsafe {
        let result = (|| -> anyhow::Result<()> {
            for (at, old, target) in &calls {
                undo.push((base + at, old));
                larp_loader::call_site(base + at, old, *target)?;
                anyhow::ensure!(!check(*at, old), "unchanged tree call at {at:#x}");
            }
            for (at, old, target) in &slots {
                undo.push((base + at, old));
                let new = target.to_le_bytes();
                larp_loader::patch(base + at, old, &new)?;
                anyhow::ensure!(check(*at, &new), "tree slot write failed at {at:#x}");
            }
            Ok(())
        })();
        if let Err(error) = result {
            for (at, old) in undo.into_iter().rev() {
                restore(at, old)?;
            }
            tracing::warn!("tree v10 kept 1x requests and handoff only ({error})");
            return Ok(false);
        }
    }
    BASE.store(base, Ordering::Release);
    let ours = ours();
    tracing::info!(high = requested(1.5, ours), ultra = requested(2.0, ours), small_trees = smaller()[0], plants = smaller()[1], passes = passes(), listed_only = ours.is_none(), "trees: detailed models of trees and plants reach this many times as far (LARP_TREE_DETAIL, LARP_SMALL_TREE_DETAIL, LARP_PLANT_DETAIL, LARP_TREE_PASSES)");
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bush_gets_less_than_a_tree() {
        let ours = [SMALL_TREES, PLANTS];
        assert_eq!([8.0, 3.0, 2.9, 1.5, 1.4, 0.4].map(|radius| by_size(6.0, radius, ours)), [6.0, 6.0, 4.0, 4.0, 2.5, 2.5]);
        assert_eq!([0.0, -1.0, f32::NAN, f32::INFINITY].map(|radius| by_size(4.0, radius, ours)), [4.0; 4], "no radius");
        assert_eq!([1.0, 2.0].map(|radius| by_size(1.5, radius, [8.0; 2])), [1.5; 2], "never more than a tree");
        assert_eq!([None, Some("x"), Some("0"), Some("2"), Some("99")].map(|v| smaller_asked(v, PLANTS)), [PLANTS, PLANTS, 1.0, 2.0, 8.0]);
        // At 1 there is nothing to look for, and at 1.5 the kinds that have room for it get it.
        assert_eq!([1.0, 1.5].map(|k| best_fit(&[10.0, 20.0, 45.0, 0.0], 2, k)), [1.0, 1.5]);
    }

    #[test]
    fn no_model_is_an_answer_only_where_the_title_looks_it_up() {
        let (mut obj, mut entity, mut pass) = ([0u8; 0x220], [0u8; 0x98], [0u8; 0x10]);
        let mut says = |looks: u64, flags: u8, kind: u32| {
            obj[0x218..].copy_from_slice(&looks.to_le_bytes());
            entity[0x94] = flags;
            pass[8..12].copy_from_slice(&kind.to_le_bytes());
            unsafe { none_here(obj.as_ptr(), entity.as_ptr(), pass.as_ptr()) }
        };
        assert!(says(1, 0, 0x16) && says(1, 0xFC, 0x53) && says(1, 0, 0x41));
        assert!(!says(0, 0, 0x16) && !says(1, 1, 0x16) && !says(1, 0, 0x1D) && !says(1, 0, 0x15));
        assert_eq!((0..0x100).filter(|&kind| looks_up(kind)).count(), 7 + 1 + 1 + 19 + 1);
    }

    #[test]
    fn primary_tree_keys_only() {
        let keys = &tree_keys::TREES;
        assert_eq!(keys.len(), 403);
        assert!(keys.windows(2).all(|a| a[0] < a[1]));
        for key in [0xd54aaff52fb779d4, 0x180d045c67d3186b, 0x864a2d1a6219793f] {
            assert!(keys.binary_search(&key).is_ok());
        }
        for proxy in [0xa8d4a1bce1a05953, 0x2d44c0310b64cae6, 0x654053d6ee2187c9] {
            assert!(keys.binary_search(&proxy).is_err());
        }
    }

    #[test]
    fn finite_ends_preserve_high_when_doubling_would_fail() {
        for (end, high, ultra) in [
            (9998.0, 1.5, 2.0),
            (91.0, 1.5, 2.0),
            (90.0, 1.5, 1.5),
            (80.0, 1.5, 1.5),
            (67.5, 1.0, 1.0),
            (40.0, 1.0, 1.0),
            (f32::NAN, 1.0, 1.0),
            (f32::INFINITY, 1.0, 1.0),
        ] {
            let d = [18.0, 30.0, 45.0, end];
            assert_eq!(best_fit(&d, 3, 1.0), 1.0);
            assert_eq!(best_fit(&d, 3, 1.5), high);
            assert_eq!(best_fit(&d, 3, 2.0), ultra);
        }
        assert_eq!(best_fit(&[10.0, 17.0, 0.0, 0.0], 1, 2.0), 1.5);
        assert_eq!(best_fit(&[10.0, 20.0, 30.0, 0.0], 2, 2.0), 1.0);
    }

    #[test]
    fn ultra_is_four_times_and_never_past_the_last_model() {
        let royal = [18.0, 30.0, 45.0, 9998.0];
        assert_eq!((best_fit(&royal, 3, 2.0), best_fit(&royal, 3, 4.0), best_fit(&royal, 3, 8.0)), (2.0, 4.0, 8.0));
        // Room for three times, for twice, for none.
        assert_eq!(best_fit(&[18.0, 30.0, 45.0, 150.0], 3, 4.0), 3.0);
        assert_eq!(best_fit(&[18.0, 30.0, 45.0, 100.0], 3, 4.0), 2.0);
        assert_eq!(best_fit(&[18.0, 30.0, 45.0, 60.0], 3, 4.0), 1.0);
        assert_eq!(down_from(4.0).collect::<Vec<_>>(), [4.0, 3.0, 2.0, 1.5]);
        assert_eq!(down_from(2.5).collect::<Vec<_>>(), [2.5, 2.0, 1.5]);
        assert_eq!(down_from(1.0).count(), 0);
    }

    #[test]
    fn the_setting_moves_the_models_at_high_and_ultra_alone() {
        for title in [0.0, 1.0, 1.25, f32::NAN] {
            assert_eq!((requested(title, Some(4.0)), requested(title, None)), (1.0, 1.0), "{title}");
        }
        assert_eq!((requested(1.5, Some(4.0)), requested(2.0, Some(4.0))), (2.0, 4.0));
        assert_eq!((requested(1.5, Some(2.0)), requested(2.0, Some(2.0))), (1.5, 2.0));
        assert_eq!((requested(1.5, None), requested(2.0, None)), (1.5, 2.0));
    }

    #[test]
    fn four_times_unless_a_number_or_off_is_asked_for() {
        assert_eq!((asked(None), asked(Some("on"))), (Some(4.0), Some(4.0)));
        assert_eq!((asked(Some(" 3 ")), asked(Some("1")), asked(Some("20"))), (Some(3.0), Some(1.5), Some(8.0)));
        for off in ["0", "off", "False", "no"] {
            assert_eq!(asked(Some(off)), None, "{off}");
        }
    }

    #[test]
    fn invalid_inputs_keep_stock() {
        let royal = [18.0, 30.0, 45.0, 9998.0];
        assert_eq!(best_fit(&royal, 0, 2.0), 1.0);
        assert_eq!(best_fit(&royal, 4, 2.0), 1.0);
        assert_eq!(best_fit(&royal, 3, f32::NAN), 1.0);
        assert_eq!(best_fit(&[0.0, 15.0, 30.0, 9998.0], 3, 2.0), 1.0);
        assert_eq!(best_fit(&royal, 3, 1.0), 1.0);
        assert_eq!(best_fit(&royal, 3, 9.0), 1.0);
        assert_eq!(best_fit(&[18.0, 18.0, 45.0, 9998.0], 3, 2.0), 1.0);
        assert_eq!(best_fit(&[18.0, 30.0, 25.0, 9998.0], 3, 2.0), 1.0);
    }

    #[test]
    fn a_lookup_without_a_selector_slot_or_object_keeps_stock() {
        let mesh = [0u8; 0x100];
        let obj = [0u8; 0x200];
        for last in [0, 4, 9] {
            assert_eq!(unsafe { factor(0, obj.as_ptr(), mesh.as_ptr(), last) }, 1.0);
        }
        assert_eq!(unsafe { factor(0, std::ptr::null(), mesh.as_ptr(), 2) }, 1.0);
        assert_eq!(unsafe { factor(0, obj.as_ptr(), std::ptr::null(), 2) }, 1.0);
    }

    #[test]
    fn the_fixed_handoff_reads_the_games_own_constant_one() {
        assert_eq!(STOCK[..4], FIXED[..4]);
        assert_ne!(STOCK[4..], FIXED[4..]);
        let fixed = u32::from_le_bytes(FIXED[4..].try_into().unwrap());
        assert_eq!(HANDOFF + 8 + fixed as usize, ONE);
        assert_ne!(HANDOFF + 8 + u32::from_le_bytes(STOCK[4..].try_into().unwrap()) as usize, ONE);
    }

    #[test]
    fn only_the_retail_build_is_supported() {
        assert!(supported(BUILD));
        assert!(supported(&BUILD.to_ascii_uppercase()));
        assert!(!supported(&"0".repeat(64)));
        assert!(!supported(""));
        assert!(!supported(&BUILD[1..]));
    }

    #[test]
    fn an_image_that_is_not_the_retail_one_is_left_untouched_and_the_hook_stays_inactive() {
        let image = vec![0u8; 0x0770_0000];
        assert!(!unsafe { install_at(image.as_ptr() as usize) }.unwrap());
        assert_eq!(BASE.load(Ordering::Acquire), 0);
        assert!(image.iter().all(|&b| b == 0));
    }
}
