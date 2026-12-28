//! What the layer adds to the title's final composite (`PS_Composite*`): the switch of the screen
//! vignette, and a guard that keeps values that are not finite out of the picture. The tone curve
//! and the grade are the title's own here; the RenoDX mod replaces the programs whole
//! (`larp-gpu` `renodx`).

use crate::gfx10::{Fields, NULL, Operand};
use crate::ir::{Inst, Program, Reg, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub const PROGRAMS: &[u64] = &[
    0x7c64_9c42_2f62_08e4,
    0x0416_2eae_d327_d750,
    0x0d51_6ef9_c316_e80e,
    0x21da_915f_3071_c7a5,
    0x31d2_5b75_128c_30a0,
    0x5970_ee6d_bc47_ec61,
    0x6318_f669_e4f1_7d65,
    0x7a5b_7c59_1df6_8abf,
    0x7e42_3c68_e634_6a24,
    0xbe9c_4e35_19c1_360a,
    0xbfd6_18d6_a92d_6fbd,
    0xedc1_d860_ca8c_db6f,
];

static VIGNETTE: AtomicBool = AtomicBool::new(false);

/// Whether the composites get the vignette's switch; said by the host before it opens the shader cache.
pub fn set_vignette_switch(on: bool) {
    VIGNETTE.store(on, Relaxed);
}

/// Whether program `hash` is translated with the switch, and so reads the layer's constants.
pub fn vignette_switched(hash: u64) -> bool {
    VIGNETTE.load(Relaxed) && PROGRAMS.contains(&hash)
}

/// An instruction: its block and its place there.
pub(super) type Place = (usize, usize);

#[derive(Clone, Copy, Default)]
pub(super) struct Sites {
    pub masks: [Option<(usize, usize, u8)>; 2],
    pub bloom: Option<Place>,
    pub finite_adds: Option<[Place; 3]>,
}

pub(super) fn finite_composite(hash: u64) -> bool {
    matches!(hash, 0x6318_f669_e4f1_7d65 | 0x7c64_9c42_2f62_08e4)
}

pub(super) fn sites(p: &Program, hash: u64) -> Sites {
    let (switched, finite) = (vignette_switched(hash), finite_composite(hash));
    if !switched && !finite {
        return Sites::default();
    }
    let code = Code::new(p);
    let mut sites = Sites::default();
    if switched {
        sites.masks = [logged(hash, find_vignette(&code)), logged(hash, find_tint(&code))];
    }
    if finite {
        sites.finite_adds = logged(hash, find_ungraded(&code));
        sites.bloom = unique(code.insts().filter_map(|(b, i, inst, _)| {
            let Fields::Image {
                rsrc,
                dim: 1,
                dmask,
                ..
            } = inst.fields
            else {
                return None;
            };
            (inst.name() == "image_sample"
                && dmask & 7 == 7
                && descriptor(&code, inst, scalar(rsrc)?, 0x4e0).is_some())
            .then_some((b, i))
        }));
    }
    sites
}

fn logged<T>(hash: u64, result: Result<T, &'static str>) -> Option<T> {
    result
        .map_err(|why| eprintln!("composite {hash:016x}: translated as it is: {why}"))
        .ok()
}

/// A program with its instructions' texts and where its values are made.
pub(super) struct Code<'a> {
    pub(super) p: &'a Program,
    pub(super) text: Vec<Vec<String>>,
    pub(super) defs: crate::det::HashMap<Value, Place>,
    idoms: Vec<usize>,
}

impl<'a> Code<'a> {
    pub(super) fn new(p: &'a Program) -> Self {
        let order = crate::ir::reverse_postorder(&p.blocks);
        let mut index = vec![usize::MAX; p.blocks.len()];
        for (i, &b) in order.iter().enumerate() {
            index[b] = i;
        }
        let text = p
            .blocks
            .iter()
            .map(|b| b.insts.iter().map(|i| i.machine.text(p.wave64)).collect())
            .collect();
        let defs = p
            .blocks
            .iter()
            .enumerate()
            .flat_map(|(b, block)| {
                block.insts.iter().enumerate().flat_map(move |(i, inst)| {
                    inst.writes.iter().map(move |&(_, value)| (value, (b, i)))
                })
            })
            .collect();
        Self {
            p,
            text,
            defs,
            idoms: crate::ir::idoms(&p.blocks, &order, &index),
        }
    }

    pub(super) fn insts(&self) -> impl Iterator<Item = (usize, usize, &'a Inst, &str)> {
        self.p
            .blocks
            .iter()
            .zip(&self.text)
            .enumerate()
            .flat_map(|(b, (block, text))| {
                block
                    .insts
                    .iter()
                    .zip(text)
                    .enumerate()
                    .map(move |(i, (inst, t))| (b, i, inst, t.as_str()))
            })
    }
}

pub(super) fn unique<T>(mut items: impl Iterator<Item = T>) -> Option<T> {
    let first = items.next()?;
    items.next().is_none().then_some(first)
}

fn scalar(op: Operand) -> Option<u8> {
    match op {
        Operand::Scalar { code, .. } => Some(code),
        _ => None,
    }
}

pub(super) fn s_load(inst: &Inst, name: &str, byte: i32) -> Option<(u8, u8)> {
    let Fields::Smem {
        base,
        data: Some(data),
        offset,
        soffset,
        ..
    } = inst.fields
    else {
        return None;
    };
    if inst.name() == name && offset == byte && scalar(soffset) == Some(NULL) {
        Some((scalar(base)?, scalar(data)?))
    } else {
        None
    }
}

/// All four descriptor dwords must come from the same table load.
fn descriptor(code: &Code, inst: &Inst, base: u8, byte: i32) -> Option<[Value; 2]> {
    let &(b, i) = code.defs.get(&inst.read(Reg::S(base))?)?;
    let load = &code.p.blocks[b].insts[i];
    let (table, dest) =
        s_load(load, "s_load_dwordx4", byte).or_else(|| s_load(load, "s_load_dwordx8", byte))?;
    for n in 0..4 {
        if inst.read(Reg::S(base + n))? != load.write(Reg::S(dest + n))? {
            return None;
        }
    }
    Some([load.read(Reg::S(table))?, load.read(Reg::S(table + 1))?])
}

/// The composite's vignette: the instruction (block, place) that makes its strength and the
/// register it writes. The switch scales it by the layer's vignette setting.
///
/// The shape, as in 7c649c422f6208e4 (0x1274, 0x1294): an `image_sample` of one channel
/// (`dmask:0x8`) of a 1-D texture into a register, and the first `v_mul_legacy_f32 d, sN, d` of
/// that register after it in its block.
fn find_vignette(code: &Code) -> Result<(usize, usize, u8), &'static str> {
    unique(code.insts().filter_map(|(b, i, inst, t)| {
        if inst.name() != "v_mul_legacy_f32" {
            return None;
        }
        let o = operands(t);
        let [dest, scale, source] = o[..] else {
            return None;
        };
        if dest != source || !scale.starts_with('s') {
            return None;
        }
        let reg = vreg(dest)?;
        let &(sb, si) = code.defs.get(&inst.read(Reg::V(reg))?)?;
        let sample = &code.p.blocks[sb].insts[si];
        (sb == b
            && si < i
            && sample.name() == "image_sample"
            && matches!(
                sample.fields,
                Fields::Image {
                    dim: 0,
                    dmask: 8,
                    ..
                }
            ))
        .then_some((b, i, reg))
    }))
    .ok_or("expected one vignette mask")
}

/// The composite's second vignette mask: the instruction (block, place) that makes it and its register.
///
/// The shape, as in 7c649c422f6208e4 (0x984 to 0x9b0): `v_mul_legacy_f32 d, sN, d`, then three
/// `v_fma_f32 t, c, x, -x` (a colour times a tint, less itself), then three
/// `v_fma_f32 y, t, d, x` or `v_fmac_f32 x, t, d` (that much of the tint, by the strength).
fn find_tint(code: &Code) -> Result<(usize, usize, u8), &'static str> {
    let mut found = None;
    for (b, texts) in code.text.iter().enumerate() {
        let insts = &code.p.blocks[b].insts;
        for i in 0..texts.len().saturating_sub(6) {
            let o = operands(&texts[i]);
            if !(texts[i].starts_with("v_mul_legacy_f32 ")
                && o.len() == 3
                && o[0] == o[2]
                && o[1].starts_with('s'))
            {
                continue;
            }
            let d = o[0];
            let Some(r) = vreg(d) else { continue };
            let Some(strength) = insts[i].write(Reg::V(r)) else {
                continue;
            };
            let mut tints: Vec<_> = (1..=3)
                .filter_map(|k| {
                    let a = operands(&texts[i + k]);
                    if !texts[i + k].starts_with("v_fma_f32 ")
                        || a.len() != 4
                        || a[3].strip_prefix('-') != Some(a[2])
                    {
                        return None;
                    }
                    let reg = Reg::V(vreg(a[0])?);
                    Some((reg, insts[i + k].write(reg)?))
                })
                .collect();
            let blends = tints.len() == 3
                && (4..=6).all(|k| {
                    let a = operands(&texts[i + k]);
                    let inst = &insts[i + k];
                    if !matches!(inst.name(), "v_fma_f32" | "v_fmac_f32")
                        || a.len() < 3
                        || a[2] != d
                        || inst.read(Reg::V(r)) != Some(strength)
                    {
                        return false;
                    }
                    let Some(reg) = vreg(a[1]).map(Reg::V) else {
                        return false;
                    };
                    let Some(index) = tints
                        .iter()
                        .position(|&(tr, v)| reg == tr && inst.read(tr) == Some(v))
                    else {
                        return false;
                    };
                    tints.swap_remove(index);
                    true
                });
            if blends {
                if found.is_some() {
                    return Err("the HDR join: two tints of the shape");
                }
                found = Some((b, i, r));
            }
        }
    }
    found.ok_or("the HDR join: no tint of the shape")
}

pub(super) fn operands(text: &str) -> Vec<&str> {
    text.split_once(' ').map_or_else(Vec::new, |(_, o)| {
        o.split(", ")
            .map(|x| x.split(' ').next().unwrap_or(""))
            .collect()
    })
}

fn vreg(x: &str) -> Option<u8> {
    x.strip_prefix('v').and_then(|n| n.parse().ok())
}

/// The composite's three adds of a small constant to the picture before the grade, whose inputs
/// are kept finite.
///
/// The shape, as in 7c649c422f6208e4: three `v_add_f32 d, lit(0x3b4b7e21), s` on the way to the
/// grading LUT's 3-D `image_sample_lz`, which follows three multiplications by 14 in its block.
fn find_ungraded(code: &Code) -> Result<[Place; 3], &'static str> {
    let mut found = None;
    for (b, texts) in code.text.iter().enumerate() {
        let mut scaled = 0;
        for (i, t) in texts.iter().enumerate() {
            let inst = &code.p.blocks[b].insts[i];
            if inst.name() == "v_mul_legacy_f32" {
                let a = operands(t);
                scaled += usize::from(a.len() == 3 && a[1] == "lit(0x41600000)");
            }
            if let Fields::Image { dim, .. } = inst.fields {
                if inst.name() == "image_sample_lz" && dim == 2 && scaled == 3 {
                    if found.is_some() {
                        return Err("expected one grading LUT sample");
                    }
                    found = Some((b, i));
                }
                scaled = 0;
            }
        }
    }
    let (sb, si) = found.ok_or("no sample of the grading LUT's shape")?;
    let mut dominators = vec![sb];
    while let Some(&last) = dominators.last() {
        let parent = code.idoms[last];
        if parent == last || parent == usize::MAX {
            break;
        }
        dominators.push(parent);
    }
    let mut adds = Vec::with_capacity(3);
    for b in dominators.into_iter().rev() {
        let end = if b == sb { si } else { code.text[b].len() };
        for (i, t) in code.text[b][..end].iter().enumerate() {
            let a = operands(t);
            if t.starts_with("v_add_f32 ") && a.len() == 3 && a[1] == "lit(0x3b4b7e21)" {
                vreg(a[2]).ok_or("an ungraded input is not a register")?;
                adds.push((b, i));
            }
        }
    }
    adds.try_into().map_err(|_| "expected three dominating ungraded inputs")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `LARP_HDR_TEST_CORPUS`: a folder with the title's composites.
    #[test]
    fn the_composites_have_the_places_the_layer_changes() {
        let Some(corpus) = std::env::var_os("LARP_HDR_TEST_CORPUS").map(std::path::PathBuf::from) else {
            return;
        };
        set_vignette_switch(true);
        for &hash in PROGRAMS {
            let input = std::fs::read(corpus.join(format!("{hash:016x}.dxbc"))).unwrap();
            let container = crate::Container::parse(&input).unwrap();
            let program = super::super::translated_program(&container).unwrap();
            let p = crate::spill::build(&program).unwrap();
            let sites = sites(&p, hash);
            assert!(sites.masks.iter().all(Option::is_some), "{hash:016x}: {:?}", sites.masks);
            assert_eq!(sites.bloom.is_some(), finite_composite(hash), "{hash:016x}");
            assert_eq!(sites.finite_adds.is_some(), finite_composite(hash), "{hash:016x}");
            super::super::translate(&input).unwrap();
        }
    }
}
