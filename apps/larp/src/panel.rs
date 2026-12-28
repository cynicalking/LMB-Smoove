//! The export by which the ReShade add-on (`addon/`) gets the settings; see `larp_hle::settings::panel`.
//! `build.rs` puts it in the program's export table.

use larp_hle::settings::panel::Api;

/// The settings' interface of the `version` asked for, or null.
#[unsafe(no_mangle)]
pub extern "system" fn larp_panel(version: u32) -> *const Api {
    larp_hle::settings::panel::api(version).map_or(std::ptr::null(), std::ptr::from_ref)
}
