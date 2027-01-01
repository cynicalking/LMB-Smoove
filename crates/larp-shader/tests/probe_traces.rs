//! The title's traces of the bounced light's screen probes can start at a group of their own: without that their dispatches
//! do not run in parts (`larp-gpu`'s `indirect.rs`, `OverKind::ProbeTrace`), and past 65,535 groups the light at the bottom of
//! the picture stays that of earlier frames.
//!
//! `LARP_CS_FOLDER=<folder of the title's .dxbc files> cargo test -p larp-shader --features host --test probe_traces -- --ignored`

#![cfg(all(windows, feature = "host"))]

use larp_shader::RootType;
use larp_shader::emit::{self, USER_GROUP_BASE};

#[test]
#[ignore = "needs the title's programs (LARP_CS_FOLDER)"]
fn the_probes_traces_can_start_at_a_group() {
    let folder = std::path::PathBuf::from(std::env::var_os("LARP_CS_FOLDER").expect("LARP_CS_FOLDER"));
    emit::set_host_max_wave(32);
    let host = emit::host::Host::new().expect("a card");
    for hash in ["306e8053bb5c7b83", "3adb6fc86da11a5b", "9ac4b1d124bf5473", "f22a76fcb967ee59"] {
        let bytes = std::fs::read(folder.join(format!("{hash}.dxbc"))).expect(hash);
        let shader = emit::translate(&bytes).unwrap_or_else(|e| panic!("{hash}: {e}"));
        let base = shader.user_data.iter().filter(|u| u.root == RootType::Other(USER_GROUP_BASE)).count();
        assert_eq!(base, 1, "{hash}: no word for its first group");
        host.compute_pipeline(&shader).unwrap_or_else(|e| panic!("{hash}: the card refuses it: {e}"));
    }
}
