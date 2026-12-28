mod native_5k {
    use super::super::CODE;
    use crate::gfx10::{Fields, Operand};

    fn value(op: &Operand, regs: &[u32; 128]) -> u32 {
        match *op {
            Operand::Scalar { code, dwords: 1 } => regs[code as usize],
            Operand::Const(code @ 128..=192) => u32::from(code - 128),
            Operand::Literal(v) => v,
            _ => panic!("unexpected reader operand {op:?}"),
        }
    }

    #[test]
    fn shadow_readers_reconstruct_native_5k_columns_on_wave32_and_wave64() {
        let readers: Vec<_> = CODE
            .iter()
            .filter(|r| r.words.get(1) == Some(&0x0008_0000) && r.words.get(3) == Some(&0xbf84_0001))
            .collect();
        assert_eq!(
            readers.len(),
            17,
            "all tiled-shadow reader variants must keep the ninth X bit"
        );

        for r in readers {
            assert!(
                r.every_host,
                "coordinate correctness must apply on both wave widths"
            );
            // Decode the actual BFE / BITCMP / conditional branch / BITSET prefix, followed by
            // a synthetic endpgm instead of the rule's jump back into the surrounding program.
            let mut bytes: Vec<u8> = r.words[..5].iter().flat_map(|w| w.to_le_bytes()).collect();
            bytes.extend(0xbf81_0000u32.to_le_bytes());
            let instructions = crate::gfx10::decode(&bytes).unwrap();
            assert_eq!(instructions.len(), 5);

            for wave64 in [false, true] {
                let Fields::Sop {
                    dst: Some(Operand::Scalar { code: out, .. }),
                    src,
                    ..
                } = instructions[0].fields(wave64)
                else {
                    panic!("expected scalar extraction")
                };
                let Operand::Scalar { code: input, .. } = src[0] else {
                    panic!("expected packed word")
                };
                assert_ne!(input, out);
                for y in [0u32, 1, 134, 135, 255] {
                    for flags in [0u32, 1, 0x1234, 0x3fff] {
                        for x in 0..320u32 {
                            let packed = (x & 255) | (y << 8) | (flags << 16) | ((x & 256) << 22);
                            let mut regs = [0u32; 128];
                            regs[input as usize] = packed;
                            let mut scc = false;
                            let mut pc = 0;
                            while pc < instructions.len() {
                                let inst = &instructions[pc];
                                match (inst.name().unwrap(), inst.fields(wave64)) {
                                    (
                                        "s_bfe_u32",
                                        Fields::Sop {
                                            dst: Some(Operand::Scalar { code, .. }),
                                            src,
                                            ..
                                        },
                                    ) => {
                                        let control = value(&src[1], &regs);
                                        let offset = control & 31;
                                        let width = (control >> 16) & 127;
                                        assert_eq!(width, 8);
                                        regs[code as usize] =
                                            (value(&src[0], &regs) >> offset) & ((1 << width) - 1);
                                    }
                                    ("s_bitcmp1_b32", Fields::Sop { src, .. }) => {
                                        scc = value(&src[0], &regs)
                                            & (1 << (value(&src[1], &regs) & 31))
                                            != 0;
                                    }
                                    ("s_cbranch_scc0", Fields::Sopp { imm }) if !scc => {
                                        let target = inst.offset + 4 + usize::from(imm) * 4;
                                        pc = instructions
                                            .iter()
                                            .position(|i| i.offset == target)
                                            .unwrap();
                                        continue;
                                    }
                                    ("s_cbranch_scc0", _) => {}
                                    (
                                        "s_bitset1_b32",
                                        Fields::Sop {
                                            dst: Some(Operand::Scalar { code, .. }),
                                            src,
                                            ..
                                        },
                                    ) => {
                                        regs[code as usize] |= 1 << (value(&src[0], &regs) & 31);
                                    }
                                    ("s_endpgm", _) => break,
                                    (name, fields) => panic!("unexpected {name}: {fields:?}"),
                                }
                                pc += 1;
                            }
                            assert_eq!(
                                regs[out as usize], x,
                                "wave64={wave64}, key={:x}, x={x}, y={y}",
                                r.fnv
                            );
                            assert_eq!(
                                regs[input as usize], packed,
                                "reader must preserve Y and material flags"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn wide_tile_rules_preserve_existing_classification_patches() {
    let mut rules: Vec<_> = super::CODE.iter().filter(|r| r.len == 4544 && r.fnv == 0x4fdbe2f0c8d3ea21).collect();
    rules.sort_by_key(|r| r.from);
    assert_eq!(rules.len(), 5, "retain all three existing classification fixes plus the two wide-tile edits");
    for r in &rules {
        assert!(r.from < r.to && r.to <= r.len);
        assert_eq!((r.from | r.to) & 3, 0);
        assert!(r.words.len() * 4 <= r.to - r.from);
        assert!(r.every_host);
    }
    for pair in rules.windows(2) { assert!(pair[0].to <= pair[1].from, "wide tile patch must not overwrite an existing fix"); }
}

/// CS_Slod_BatchCull and its siblings: the halves of a group meet before its first lane takes
/// the group off the batch's count, and again before that count is read, on hosts of 32-lane
/// waves only.
#[test]
fn slod_batches_wait_for_both_halves_of_a_group() {
    const BARRIER: u32 = 0xbf8a_0000;
    // The length and the key of the code, the patch before the branch, the wait after the count.
    const PROGRAMS: [(usize, u64, usize, usize); 6] = [
        (21376, 0x0d55_91d8_3a5a_8bcb, 0x4ee8, 0x4f30),
        (11136, 0x0454_e1ad_b35e_9aac, 0x26c8, 0x2710),
        (8832, 0x3038_4946_b5c4_c819, 0x1e74, 0x1eb0),
        (8832, 0x9b23_a084_7bc3_2624, 0x1e74, 0x1eb0),
        (19584, 0x3f88_2082_9385_7e16, 0x4808, 0x4850),
        (19584, 0xf37f_3f88_02d6_64ce, 0x4800, 0x4848),
    ];
    for (len, fnv, before, after) in PROGRAMS {
        let rules: Vec<&super::Code> = super::CODE.iter().filter(|r| r.len == len && r.fnv == fnv).collect();
        let [count, read] = rules[..] else {
            panic!("{fnv:#018x}: {} rules", rules.len());
        };
        assert_eq!((count.from, read.from, read.to), (before, after, after + 4), "{fnv:#018x}");
        // The code moves by the room of a dropped wait: it fills its stretch exactly.
        assert_eq!(count.to, before + 4 * count.words.len(), "{fnv:#018x}");
        assert!(count.to <= read.from && read.to <= len, "{fnv:#018x}");
        // Every lane waits: the barrier stands before exec is cut down to the first lane.
        assert_eq!(count.words[0], BARRIER, "{fnv:#018x}");
        assert_eq!(count.words[1] & 0xff80_ff00, 0xbe80_2400, "{fnv:#018x}: s_and_saveexec_b64");
        assert_eq!(read.words, [BARRIER], "{fnv:#018x}");
        // The other lanes' branch still passes the count, and not the second wait.
        assert_eq!(count.words[2] >> 16, 0xbf88, "{fnv:#018x}: s_cbranch_execz");
        let target = before + 12 + 4 * (count.words[2] & 0xffff) as usize;
        assert!((count.to..=read.from).contains(&target), "{fnv:#018x}: to {target:#x}");
        // A host with the console's waves keeps the title's code.
        assert!(!count.every_host && !read.every_host, "{fnv:#018x}");
    }
}

/// The lamps after a tile's 16th in the classifier of the ray-traced lamp shadows (2620618869072a85): seen on an
/// RTX 5090 with 40 lamps in a tile, the title's program sent rays to the first 16 and none to the other 24.
mod lamps_past_16 {
    use super::super::{CODE, Code};

    fn rule(from: usize) -> &'static Code {
        let mut found = CODE.iter().filter(|r| r.len == 12544 && r.fnv == 0xb65c_23c4_01d0_60aa && r.from == from);
        let rule = found.next().expect("the classifier's rule");
        assert!(found.next().is_none() && rule.every_host);
        assert_eq!(rule.words.len() * 4, rule.to - rule.from, "nothing after it moves");
        rule
    }

    #[test]
    fn every_lamp_of_a_tile_is_sent_to_a_queue() {
        let bytes = |r: &Code| r.words.iter().flat_map(|w| w.to_le_bytes()).chain(0xbf81_0000u32.to_le_bytes()).collect::<Vec<_>>();
        let limit = crate::gfx10::decode(&bytes(rule(0x255c))).unwrap();
        assert_eq!(limit.len(), 2, "one compare, and the end");
        // The second loop only: the first keeps 16 weights and has room for no more.
        assert!(!CODE.iter().any(|r| r.fnv == 0xb65c_23c4_01d0_60aa && r.from < 0x255c));
        assert_eq!(crate::gfx10::decode(&bytes(rule(0x26b0))).unwrap().len(), 11, "ten instructions, and the end");
        // The weight a lamp without one gets: negative ("the fewest rays"), and no NaN, for which that compare fails.
        let half = (0.159_154_94f32.to_bits() & 0xffff) as u16;
        assert_eq!(half >> 15, 1, "negative");
        assert_ne!(half >> 10 & 31, 31, "a number");
    }

    /// The halves of v30 by `(slot & 1) * 16`, as the two compares with 14 and 15 chose them.
    #[test]
    fn slots_14_and_15_keep_their_own_weights() {
        let packed = 0xbeef_1234u32;
        for (slot, weight) in [(14u32, 0x1234), (15, 0xbeef)] {
            assert_eq!((packed >> ((slot << 4) & 31)) & 0xffff, weight, "slot {slot}");
        }
    }
}
