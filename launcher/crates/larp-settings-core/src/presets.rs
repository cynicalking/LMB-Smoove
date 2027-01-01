use std::collections::BTreeSet;
use std::fmt;
use std::sync::LazyLock;

use crate::registry::{BlockKind, PresetScope, RAW_BLOCK_REGISTRY, REGISTRY, Surface};
use crate::toml::migration::canonical_value;
use crate::toml::{LmbDoc, LmbValue, ParseIssue, migrate_in_place, parse_tolerant_bool};

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub settings: LmbDoc,
    inherit: BTreeSet<(&'static str, &'static str)>,
}

impl Preset {
    pub fn new(name: impl Into<String>, settings: LmbDoc) -> Self {
        Self {
            name: name.into(),
            settings,
            inherit: BTreeSet::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedPreset {
    pub preset: Preset,
    pub stripped_keys: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PresetError {
    Parse(Vec<ParseIssue>),
    InvalidValue { section: String, key: String },
    Empty,
}

impl fmt::Display for PresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(issues) => match issues.first() {
                Some(issue) => write!(f, "{} on line {}", issue.message, issue.line),
                None => f.write_str("Invalid preset TOML"),
            },
            Self::InvalidValue { section, key } => write!(f, "Invalid value for [{section}] {key}"),
            Self::Empty => f.write_str("Preset contains no portable settings"),
        }
    }
}

impl std::error::Error for PresetError {}

/// The consoles' presets, and the build's own (`high_end_pc`, "It's Over"), which stands last.
pub static BUILTIN_PRESETS: LazyLock<[Preset; 6]> = LazyLock::new(|| {
    [
        builtin("ps5_pro", "series-x", "quality", PS5_PRO, PS5_PRO_SHADOWS),
        builtin("ps5_pro_lite", "series-x", "quality", PS5_PRO, PS5_PRO_LITE_SHADOWS),
        builtin("series_x", "series-x", "quality", CONSOLE, &[]),
        builtin("series_s", "series-s", "balanced", CONSOLE, &[]),
        builtin("low_spec_8gb", "series-s", "quality", CONSOLE, LOW_SPEC),
        builtin("high_end_pc", "series-x", "quality", ITS_OVER, &[]),
    ]
});

/// Every setting key owned by built-in graphics presets: every `PresetScope::Quality`
/// row in `REGISTRY` plus all `RAW_BLOCK_REGISTRY` keys.
fn all_quality_keys() -> BTreeSet<(&'static str, &'static str)> {
    let mut keys = BTreeSet::new();
    for def in REGISTRY {
        if def.preset_scope == PresetScope::Quality {
            keys.insert((def.section, def.key));
        }
    }
    for raw in RAW_BLOCK_REGISTRY {
        keys.insert(("raw_block", raw.key));
    }
    keys
}

/// A preset of `values` and then `more` over what every preset sets; a key in several counts as its last.
fn builtin(
    name: &str,
    console: &str,
    mode: &str,
    values: &[(&'static str, &str)],
    more: &[(&'static str, &str)],
) -> Preset {
    let mut doc = LmbDoc::new();
    doc.set("meta", "console", console);
    doc.set("graphics", "upscaler_mode", mode);
    // Built-in presets own and reset EVERY PresetScope::Quality row and EVERY
    // RAW_BLOCK_REGISTRY key not explicitly stamped by this preset.
    let mut owned = all_quality_keys();
    for &(key, value) in COMMON.iter().chain(values).chain(more) {
        let (section, key) = game_location(key);
        let value = validated(section, key, &LmbValue::from(value))
            .unwrap_or_else(|| panic!("{name}: {key} = {value} is no value of the registry's"));
        doc.set(section, key, value);
    }
    owned.retain(|&(section, key)| doc.get(section, key).is_none());
    Preset {
        name: name.into(),
        settings: doc,
        inherit: owned,
    }
}

fn game_location(key: &'static str) -> (&'static str, &'static str) {
    let key = if key == "shadow_soft_shadows" {
        "soft_shadows"
    } else {
        key
    };
    if let Some(def) = REGISTRY
        .iter()
        .find(|def| matches!(def.section, "graphics" | "smoove") && def.key == key)
    {
        return (def.section, def.key);
    }
    ("raw_block", key)
}

/// Copy the template's settings. Built-in templates remove every `PresetScope::Quality`
/// and `[raw_block]` key not stamped by the template before applying its values,
/// while leaving all `PresetScope::UserPersonal` settings untouched.
pub fn apply_preset(doc: &mut LmbDoc, preset: &Preset) {
    migrate_in_place(doc);
    for &(section, key) in &preset.inherit {
        doc.remove(section, key);
        doc.remove_empty_section(section);
    }
    if owns_raw_block(preset) {
        let keys: Vec<String> = doc
            .section("raw_block")
            .map(|(key, _)| key.to_owned())
            .collect();
        for key in keys {
            doc.remove("raw_block", &key);
        }
        doc.remove_empty_section("raw_block");
    }
    for (path, key, value) in preset.settings.entries() {
        if let [section] = path.as_slice() {
            doc.set(section, key, value.clone());
        }
    }
}

fn owns_raw_block(preset: &Preset) -> bool {
    preset
        .inherit
        .iter()
        .any(|&(section, _)| section == "raw_block")
}

fn is_default_or_inherited(section: &str, key: &str, value: &LmbValue) -> bool {
    if value
        .as_str()
        .is_some_and(|text| text.eq_ignore_ascii_case("default"))
    {
        return true;
    }
    if section == "raw_block" {
        return false;
    }
    let Some(def) = REGISTRY
        .iter()
        .find(|def| def.section == section && def.key == key)
    else {
        return false;
    };
    let expected = canonical_value(def, &LmbValue::from(def.default));
    expected.is_some() && canonical_value(def, value) == expected
}

/// Compare template-owned values, independent of the previous preset label.
pub fn detect_active_preset<'a>(doc: &LmbDoc, presets: &'a [Preset]) -> &'a str {
    presets
        .iter()
        .find(|preset| {
            let entries = preset.settings.entries();
            !entries.is_empty()
                && entries.into_iter().all(|(path, key, expected)| {
                    let [section] = path.as_slice() else {
                        return false;
                    };
                    let actual = doc.get(section, key);
                    actual == Some(expected)
                        || actual.is_some_and(|actual| {
                            let expected = validated(section, key, expected);
                            expected.is_some() && validated(section, key, actual) == expected
                        })
                })
                && preset.inherit.iter().all(|&(section, key)| {
                    doc.get(section, key)
                        .is_none_or(|value| is_default_or_inherited(section, key, value))
                })
        })
        .map_or("Custom", |preset| preset.name.as_str())
}

/// Export a partial TOML file with only values on the portable settings allowlist.
pub fn export_preset(doc: &LmbDoc, name: &str) -> String {
    let mut portable = portable_settings(doc, false)
        .expect("export skips invalid values")
        .0;
    portable.set("meta", "name", name);
    portable.to_toml()
}

/// Import leaves the caller's configuration untouched until it applies the returned preset.
pub fn import_preset(text: &str) -> Result<ImportedPreset, PresetError> {
    let (doc, issues) = LmbDoc::parse_with_issues(text);
    if !issues.is_empty() {
        return Err(PresetError::Parse(issues));
    }
    let name = doc
        .get("meta", "name")
        .and_then(LmbValue::as_str)
        .unwrap_or("Imported")
        .to_owned();
    let (settings, stripped_keys) = portable_settings(&doc, true)?;
    if settings.entries().is_empty() {
        return Err(PresetError::Empty);
    }
    Ok(ImportedPreset {
        preset: Preset::new(name, settings),
        stripped_keys,
    })
}

fn portable_settings(doc: &LmbDoc, strict: bool) -> Result<(LmbDoc, Vec<String>), PresetError> {
    let mut doc = doc.clone();
    migrate_in_place(&mut doc);
    let mut portable = LmbDoc::new();
    let mut stripped_keys = BTreeSet::new();
    for (path, key, value) in doc.entries() {
        let section = path.join(".");
        if path.len() == 1 && section == "meta" && key == "name" {
            continue;
        }
        let direct = path.len() == 1;
        let allowed = direct
            && (REGISTRY.iter().any(|def| {
                def.section == section
                    && def.key == key
                    && (def.surface == Surface::Both || def.preset_scope == PresetScope::Quality)
                    && def.kind != crate::registry::Kind::Text
                    && !matches!(key, "card_budget" | "profile")
            }) || (section == "raw_block"
                && RAW_BLOCK_REGISTRY.iter().any(|raw| raw.key == key)));
        if !allowed || value.as_str().is_some_and(looks_like_path) {
            stripped_keys.insert(format!("{section}.{key}"));
            continue;
        }
        match validated(&section, key, value) {
            Some(value) => portable.set(&section, key, value),
            None if strict => {
                return Err(PresetError::InvalidValue {
                    section,
                    key: key.into(),
                });
            }
            None => {}
        }
    }
    Ok((portable, stripped_keys.into_iter().collect()))
}

fn looks_like_path(value: &str) -> bool {
    value.contains('\\')
        || value.starts_with(['/', '~'])
        || value.contains("://")
        || (value.as_bytes().get(1) == Some(&b':') && value.as_bytes()[0].is_ascii_alphabetic())
        || (value.contains('/')
            && !value
                .split('/')
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())))
}

fn validated(section: &str, key: &str, value: &LmbValue) -> Option<LmbValue> {
    if section == "raw_block" {
        let raw = RAW_BLOCK_REGISTRY.iter().find(|raw| raw.key == key)?;
        let token = value.scalar_text()?;
        if !raw.accepts(&token) {
            return None;
        }
        if raw.kind == BlockKind::Bool {
            return parse_tolerant_bool(&token).map(LmbValue::Bool);
        }
        let token = raw
            .choices
            .iter()
            .find(|choice| {
                choice.text.eq_ignore_ascii_case(&token)
                    || choice
                        .text
                        .parse::<f64>()
                        .ok()
                        .is_some_and(|choice| token.parse::<f64>().ok() == Some(choice))
            })?
            .text;
        return Some(LmbValue::from(token));
    }
    let def = REGISTRY
        .iter()
        .find(|def| def.section == section && def.key == key)?;
    canonical_value(def, value)
}

/// What every preset sets, unless it says otherwise itself.
const COMMON: &[(&str, &str)] = &[
    ("upscaler", "dlss"),
    ("ray_reconstruction", "off"),
    ("rr_mode", "default"),
    ("dlss_preset", "default"),
    ("rr_rt_blend", "off"),
    ("rt_ultra", "off"),
    ("fg_backend", "auto"),
    ("fg_multiplier", "2x"),
    ("latency_mode", "reflex"),
    ("low_memory", "auto"),
    ("ui_half", "default"),
    ("vram_limit", "off"),
    ("stream_budget", "0"),
    ("tree_tessellation", "off"),
    ("rt_gi_ultra", "off"),
    ("hair_tile_shadows", "on"),
    ("aniso_16", "on"),
    ("weather_fix", "on"),
    ("rain_fix", "on"),
    ("water_disturber_order", "on"),
];

/// The world as the consoles have it: none of LMB Smoove's reach. Its repairs stay (hair in shadows,
/// textures that are kept, leaves with their shapes).
const CONSOLE: &[(&str, &str)] = &[
    ("tree_reach", "1"),
    ("tree_detail", "0"),
    ("small_tree_detail", "1"),
    ("plant_detail", "1"),
    ("real_houses", "1"),
    ("textures_finer", "1"),
    ("textures_for_output", "off"),
    ("texture_ask", "0"),
    ("rt_smallest", "off"),
    ("light_shadows", "off"),
];

const LOW_SPEC: &[(&str, &str)] = &[
    ("low_memory", "on"),
    ("vram_limit", "85"),
    ("stream_budget", "3600"),
    ("texture_hold", "0"),
];

/// The PS5 Pro's own profile, as Tex2 read it out of the game's files in November 2026 (29 rows, in the press at
/// Notebookcheck and WindowsForum; Rockstar has not confirmed it). 1440p drawn, no frame generation and the game's
/// own filters, as on the console. What the table does not name stays as the game has it.
const PS5_PRO: &[(&str, &str)] = &[
    ("fg_multiplier", "off"),
    ("tree_reach", "1"),
    ("tree_detail", "0"),
    ("small_tree_detail", "1"),
    ("plant_detail", "1"),
    ("real_houses", "1"),
    ("textures_finer", "1"),
    ("textures_for_output", "off"),
    ("texture_ask", "0"),
    ("rt_smallest", "off"),
    ("light_shadows", "off"),
    ("global_illumination_quality", "high"),
    ("bvh_quality", "ultra"),
    ("tessellation", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "medium"),
    ("tree_quality", "medium"),
    ("imposter_quality", "medium"),
    ("texture_streaming_quality", "medium"),
    ("timecycle_quality", "medium"),
    ("decoration_resolution_shift", "0"),
    ("particle_lighting_quality", "high"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"),
    ("weapon_max_texture_quality", "medium"),
    ("volumetrics_lighting_quality", "medium"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
];

/// Its ray-traced shadows of the sun and of lamps, at the console's own rates (half and less, and the game's filter).
const PS5_PRO_SHADOWS: &[(&str, &str)] = &[
    ("rt_directional_shadows", "high"),
    ("rt_local_shadows", "high"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("sun_rays", "off"),
    ("sun_full_rate", "off"),
    ("lamp_rays", "off"),
    ("directional_shadow_quality", "low"),
    ("local_shadow_quality", "low"),
    ("directional_screen_space_shadow_quality", "0"),
];

/// The same without them: shadow maps, larger and with the sharp part over the whole screen (lmb-sun-shadow-fix).
const PS5_PRO_LITE_SHADOWS: &[(&str, &str)] = &[
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "low"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "off"),
    ("directional_shadow_quality", "high"),
    ("csm_res", "3072"),
    ("csm_full_frustum", "on"),
    ("soft_shadows", "low"),
    ("local_shadow_quality", "medium"),
    ("directional_screen_space_shadow_quality", "1"),
];

/// "It's Over (High End PC)": the settings LMB Smoove is made with and for (RTX 5090, 2026-12-28).
const ITS_OVER: &[(&str, &str)] = &[
    ("ray_reconstruction", "on"),
    ("rr_mode", "quality"),
    ("rr_raw", "on"),
    ("rt_ultra", "crisp"),
    ("dlss_preset", "l"),
    ("fg_multiplier", "4x"),
    ("sharpening", "0.3"),
    ("sharpen_mode", "cas"),
    ("stream_budget", "16384"),
    ("lod_scale", "1.5"),
    ("view_distance", "1.5"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "low"),
    ("soft_shadows", "low"),
    ("reflection_quality", "high"),
    ("tree_reach", "2.5"),
    ("tree_detail", "4"),
    ("small_tree_detail", "4"),
    ("plant_detail", "2.5"),
    ("real_houses", "2"),
    ("textures_finer", "2.5"),
    ("textures_for_output", "on"),
    ("texture_ask", "300"),
    ("texture_hold", "10000"),
    ("sun_rays", "4"),
    ("sun_full_rate", "on"),
    ("sun_leaf_alpha", "on"),
    ("hair_sun_shadows", "on"),
    ("hair_lamp_shadows", "on"),
    ("lamp_rays", "auto"),
    ("light_shadows", "on"),
    ("light_shadows_reach", "2.5"),
    ("rt_smallest", "0.5"),
    ("csm_res", "off"),
    ("csm_full_frustum", "off"),
    ("gi_history", "0.98"),
    ("gi_steady", "off"),
    ("rr_finish_guide", "off"),
    ("rt_positions_mb", "2048"),
    ("reflex_wait", "off"),
    ("bvh_quality", "ultra+"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "ultra"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("directional_screen_space_shadow_quality", "0"),
    ("fur_display_quality", "ultra"),
    ("global_illumination_quality", "high"),
    ("hair_gpu_memory_budget", "ultra"),
    ("hair_simulation_quality", "ultra"),
    ("lighting_quality", "high"),
    ("max_tex_upgrades_per_frame", "40"),
    ("mirror_quality", "ultra"),
    ("particle_quality", "high"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("rt_directional_shadows", "high"),
    ("rt_dynamic_shadows", "on"),
    ("rt_local_shadows", "high"),
    ("rt_lod_light_shadows", "on"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_particle_shadows", "on"),
    ("subsurface_scatter_quality", "ultra"),
    ("tessellation", "ultra"),
    ("tex_lod_scale_global", "4"),
    ("texture_streaming_quality", "ultra"),
    ("timecycle_quality", "medium"),
    ("tree_quality", "ultra"),
    ("vehicle_hd_count", "4"),
    ("vehicle_max_texture_quality", "ultra"),
    ("volumetrics_lighting_quality", "medium"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("vrs_enabled", "off"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("weapon_max_texture_quality", "ultra"),
];
