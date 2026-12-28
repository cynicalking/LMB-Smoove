use larp_shader::emit::composite::PROGRAMS;
use std::path::Path;

/// The translator's list of the title's final composites and the layer's name the same programs.
#[test]
fn the_vignette_switch_covers_the_composites() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../larp-gpu/src/vignette.rs");
    let text = std::fs::read_to_string(path).unwrap();
    let list = text
        .split("COMPOSITE_VARIANTS: &[&str] = &[")
        .nth(1)
        .expect("the composite list");
    let list = list.split("];").next().unwrap();
    let mut expected: Vec<u64> = list
        .split('"')
        .skip(1)
        .step_by(2)
        .map(|hash| u64::from_str_radix(hash, 16).unwrap())
        .collect();
    expected.sort_unstable();
    let mut actual = PROGRAMS.to_vec();
    actual.sort_unstable();
    assert_eq!(actual.len(), 12);
    assert_eq!(actual, expected);
}
