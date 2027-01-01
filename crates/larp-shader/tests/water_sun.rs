//! Far water does not read the rays' picture of the sun, which is of what lies behind the water (`emit/by_hash/water_sun.rs`).
//!
//! Asks the title's own programs:
//! `LARP_CS_FOLDER=<folder of the title's .dxbc files> cargo test -p larp-shader --test water_sun -- --include-ignored`
//! With `LARP_WATER_OUT=<folder>` it also writes the translated programs there.

use larp_shader::{Container, FourCC, emit, gfx10::decode, native_programs};

/// The program, the length of its code, and of each place: where, the title's instruction, ours.
type Places = &'static [(usize, &'static str, &'static str)];
const PROGRAMS: [(&str, usize, Places); 5] = [
    ("0e366d15868e17bd", 8960, &[(0x1754, "s_and_b32 s2, s6, 1", "s_and_b32 s2, s6, 0")]),
    ("5dc3b25986622949", 14528, &[(0x1c0c, "s_and_b32 s0, s6, 1", "s_and_b32 s0, s6, 0")]),
    ("6f225b641c5b0708", 22592, &[(0x1c30, "s_and_b32 s0, s6, 1", "s_and_b32 s0, s6, 0")]),
    (
        "6871d6e4b3ac9a10",
        44800,
        &[(0x1c28, "s_and_b32 s12, 1, s24", "s_and_b32 s12, 0, s24"), (0x72ec, "s_and_b32 s0, 1, s16", "s_and_b32 s0, 0, s16")],
    ),
    (
        "a10179ab7eda0dc3",
        44032,
        &[(0x1ae8, "s_and_b32 s12, 1, s24", "s_and_b32 s12, 0, s24"), (0x6fbc, "s_and_b32 s0, 1, s16", "s_and_b32 s0, 0, s16")],
    ),
];

#[test]
#[ignore = "needs the title's programs (LARP_CS_FOLDER)"]
fn far_water_takes_the_sun_as_without_rays() {
    let folder = std::path::PathBuf::from(std::env::var_os("LARP_CS_FOLDER").expect("LARP_CS_FOLDER"));
    for (hash, len, places) in PROGRAMS {
        let bytes = std::fs::read(folder.join(format!("{hash}.dxbc"))).expect(hash);
        let container = Container::parse(&bytes).expect(hash);
        let programs = native_programs(container.part(FourCC::DXIL).expect(hash).data).expect(hash);
        let program = programs.iter().find(|p| p.code.len() == len).unwrap_or_else(|| panic!("{hash}: no code of {len} bytes"));
        let text = |code: &[u8], at: usize| decode(code).unwrap().iter().find(|i| i.offset == at).map(|i| i.text(program.wave64)).unwrap_or_default();
        let ours = program.patched_code();
        for &(at, was, is) in places {
            // The word it asks: the constant at +228, by the load just before.
            let load = decode(&program.code).unwrap().iter().filter(|i| i.offset < at && i.offset + 48 >= at).map(|i| i.text(program.wave64)).collect::<Vec<_>>();
            println!("{hash} {at:#x}: {load:?}");
            assert_eq!((text(&program.code, at).as_str(), text(&ours, at).as_str()), (was, is), "{hash} at {at:#x}");
        }
        let changed = ours.iter().zip(&program.code).enumerate().filter(|(at, (a, b))| a != b && *at >= 0x1700).map(|(at, _)| at & !3).collect::<std::collections::BTreeSet<_>>();
        assert!(places.iter().all(|p| changed.contains(&p.0)), "{hash}: {changed:x?}");
        let made = emit::translate(&bytes).expect(hash);
        if let Some(out) = std::env::var_os("LARP_WATER_OUT") {
            std::fs::write(std::path::Path::new(&out).join(format!("{hash}.dxil")), &made.dxil).expect(hash);
        }
    }
}
