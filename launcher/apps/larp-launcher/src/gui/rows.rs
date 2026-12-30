use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::{
    guide::{self, GUIDE, Guide, State},
    pipeline::FgBackend,
    registry::{self, BlockKind, RAW_BLOCK_REGISTRY, REGISTRY, SearchHit, SettingId, When},
    toml::{LmbDoc, LmbValue, parse_tolerant_bool},
};
use std::sync::LazyLock;

/// A page of settings; which setting stands where, and in what order, is `larp_settings_core::guide`'s.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Section {
    Core,
    Shadows,
    Lighting,
    World,
    Effects,
    Display,
    Engine,
    Controls,
    Overlay,
    Game,
}

impl Section {
    pub(crate) const ALL: [Self; 10] = [
        Self::Core,
        Self::Shadows,
        Self::Lighting,
        Self::World,
        Self::Effects,
        Self::Display,
        Self::Engine,
        Self::Controls,
        Self::Overlay,
        Self::Game,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Core => "Upscaling & frames",
            Self::Shadows => "Shadows",
            Self::Lighting => "Light & reflections",
            Self::World => "World detail",
            Self::Effects => "Effects",
            Self::Display => "Display & HDR",
            Self::Engine => "Advanced engine",
            Self::Controls => "Controls",
            Self::Overlay => "Overlay & menus",
            Self::Game => "Game & sound",
        }
    }

    /// One line under the page's title.
    pub(crate) fn about(self) -> &'static str {
        match self {
            Self::Core => "How the picture is built and how many frames you see.",
            Self::Shadows => "Ray-traced shadows of the sun and of lamps, and the shadow maps without them.",
            Self::Lighting => "Bounced light, direct light and mirrors.",
            Self::World => "How far trees, buildings and textures keep their detail.",
            Self::Effects => "Fog, water, surfaces, hair and the camera's own effects.",
            Self::Display => "Screen, HDR and Musa's RenoDX picture.",
            Self::Engine => "The engine's own fine controls. Watch for the labels.",
            Self::Controls => "Mouse, keys, first person and the DualSense.",
            Self::Overlay => "The frame rate panel, notices and trophies.",
            Self::Game => "Start, add-ons, sound, memory and shaders.",
        }
    }

    fn of(page: guide::Page) -> Self {
        match page {
            guide::Page::Upscaling => Self::Core,
            guide::Page::Shadows => Self::Shadows,
            guide::Page::Lighting => Self::Lighting,
            guide::Page::World => Self::World,
            guide::Page::Effects => Self::Effects,
            guide::Page::Display => Self::Display,
            guide::Page::Engine => Self::Engine,
            guide::Page::Controls => Self::Controls,
            guide::Page::Overlay => Self::Overlay,
            guide::Page::Game => Self::Game,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
    Choice,
    Toggle,
    Slider {
        min: i64,
        max: i64,
        step: i64,
        unit: &'static str,
    },
    Monitor,
    Preset,
    Text,
}

#[derive(Clone, Copy)]
pub(crate) struct Row {
    pub source: SearchHit,
    pub key: &'static str,
    pub title: &'static str,
    pub guide: &'static Guide,
    pub about: &'static str,
    pub help: &'static str,
    pub section: Section,
    pub kind: Kind,
}

/// Every setting, in the guide's order.
pub(crate) static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    GUIDE
        .iter()
        .filter_map(|guide| {
            let source = REGISTRY
                .iter()
                .find(|def| def.key == guide.key)
                .map(SearchHit::Setting)
                .or_else(|| {
                    RAW_BLOCK_REGISTRY
                        .iter()
                        .find(|raw| raw.key == guide.key)
                        .map(SearchHit::RawBlock)
                })?;
            Some(Row::new(source, guide))
        })
        .collect()
});

impl Row {
    fn new(source: SearchHit, guide: &'static Guide) -> Self {
        let (kind, when) = match source {
            SearchHit::Setting(def) => {
                let kind = match (def.id, def.kind) {
                    (SettingId::Monitor, _) => Kind::Monitor,
                    (SettingId::GraphicsPreset, _) => Kind::Preset,
                    (_, registry::Kind::Bool) => Kind::Toggle,
                    (_, registry::Kind::IntRange { max, .. }) if max > 10_000 => Kind::Text,
                    (
                        _,
                        registry::Kind::IntRange {
                            min,
                            max,
                            step,
                            unit,
                        },
                    ) => {
                        let min = if def.id == SettingId::FirstPersonFov {
                            min - 1
                        } else {
                            min
                        };
                        Kind::Slider {
                            min,
                            max,
                            step,
                            unit,
                        }
                    }
                    (_, registry::Kind::Text) => Kind::Text,
                    _ => Kind::Choice,
                };
                (kind, def.when)
            }
            SearchHit::RawBlock(raw) => (Kind::Choice, raw.when),
        };
        let help = match when {
            When::Live => "Can be changed in F10 during play.",
            When::FrameReset => "Takes effect when the game resets the renderer.",
            When::Restart => "Takes effect on game restart.",
        };
        Self {
            source,
            key: source.key(),
            title: source.label(),
            guide,
            about: guide.about,
            help,
            section: Section::of(guide.page),
            kind,
        }
    }

    /// Rows that show: not what LMB retired, and not what nothing in the game reads.
    pub(crate) fn listed(self) -> bool {
        self.key != "rr_rt_blend" && self.guide.state != State::NoEffect
    }

    /// Whether every word of `query` is somewhere in the row's names and its short text.
    pub(crate) fn found(self, query: &str) -> bool {
        let query = query
            .trim()
            .trim_start_matches('/')
            .replace(['_', '-'], " ")
            .to_lowercase();
        let (section, key) = self.location();
        let text = format!(
            "{} {key} {section} {} {} {}",
            self.title,
            self.guide.group,
            self.guide.short,
            self.section.title()
        )
        .replace(['_', '-'], " ")
        .to_lowercase();
        query.split_whitespace().all(|term| text.contains(term))
    }

    pub(crate) fn grants_addon(self) -> bool {
        matches!(
            self.source,
            SearchHit::Setting(def)
                if matches!(def.id, SettingId::UltimateEdition | SettingId::ViceCityPack)
        )
    }

    pub(crate) fn location(self) -> (&'static str, &'static str) {
        match self.source {
            SearchHit::Setting(def) => (def.section, def.key),
            SearchHit::RawBlock(raw) => ("raw_block", raw.key),
        }
    }

    pub(crate) fn default(self) -> &'static str {
        match self.source {
            SearchHit::Setting(def) => def.default,
            SearchHit::RawBlock(_) => "default",
        }
    }

    pub(crate) fn value(self, doc: &LmbDoc) -> String {
        let (section, key) = self.location();
        let Some(value) = doc.get(section, key) else {
            return self.default().into();
        };
        if matches!(self.kind, Kind::Toggle) {
            return if value.as_bool().unwrap_or(self.default() == "on") {
                "on"
            } else {
                "off"
            }
            .into();
        }
        if let LmbValue::Array(items) = value {
            return items
                .iter()
                .filter_map(LmbValue::as_str)
                .collect::<Vec<_>>()
                .join(", ");
        }
        value.scalar_text().unwrap_or_else(|| self.default().into())
    }

    #[cfg(test)]
    pub(crate) fn get(self, cfg: &LmbConfig) -> String {
        self.value(&cfg.document())
    }

    pub(crate) fn accepts(self, raw: &str) -> bool {
        match self.source {
            SearchHit::Setting(def) if def.id == SettingId::ExtraIds => valid_extra_ids(raw),
            SearchHit::Setting(def) => def.accepts(raw),
            SearchHit::RawBlock(raw_def) => raw == "default" || raw_def.accepts(raw),
        }
    }

    pub(crate) fn set(self, cfg: &mut LmbConfig, raw: &str) {
        if !self.accepts(raw) {
            return;
        }
        if matches!(self.source, SearchHit::Setting(def) if def.id == SettingId::ControlPreset)
            && raw != "custom"
        {
            cfg.apply_controls_preset(raw);
        }
        let (section, key) = self.location();
        cfg.edit_document(|doc| {
            let value = match self.source {
                SearchHit::Setting(def) if def.id == SettingId::ExtraIds => LmbValue::Array(
                    raw.split(',')
                        .map(str::trim)
                        .filter(|id| !id.is_empty())
                        .map(LmbValue::from)
                        .collect(),
                ),
                SearchHit::RawBlock(_) if raw == "default" => {
                    doc.remove(section, key);
                    return;
                }
                SearchHit::RawBlock(def) if def.kind == BlockKind::Bool => {
                    LmbValue::Bool(parse_tolerant_bool(raw).unwrap_or_default())
                }
                _ => raw.into(), // The shared migration normalizes the on-disk type.
            };
            doc.set(section, key, value);
            // How far trees stay detailed counts only at the engine's Ultra; the game's own at its Medium.
            if key == "tree_detail" {
                let level = if raw == "0" { "medium" } else { "ultra" };
                doc.set("raw_block", "tree_quality", level);
            }
        });
    }

    pub(crate) fn choices(self) -> Vec<(String, String)> {
        let tokens: Vec<String> = match self.source {
            SearchHit::Setting(def) => match def.kind {
                registry::Kind::Enum(values) => {
                    values.iter().map(|choice| choice.text.into()).collect()
                }
                registry::Kind::FloatStep { values } => values.iter().map(f64::to_string).collect(),
                registry::Kind::Bool => ["off".into(), "on".into()].into(),
                _ => vec![],
            },
            SearchHit::RawBlock(raw) => std::iter::once("default".into())
                .chain(raw.choices.iter().map(|choice| choice.text.into()))
                .collect(),
        };
        tokens
            .into_iter()
            .map(|token| {
                let label = self.label(&token);
                (token, label)
            })
            .collect()
    }

    /// What LMB Smoove's own settings call their values.
    fn own_label(self, raw: &str) -> Option<String> {
        Some(match (self.key, raw) {
            ("tree_reach" | "real_houses" | "textures_finer", "1") => "1× (the game's)".into(),
            ("tree_reach" | "real_houses" | "textures_finer", n) => format!("{n}×"),
            ("tree_detail", "0") => "The game's".into(),
            ("small_tree_detail" | "plant_detail", "1") => "1× (the game's)".into(),
            ("tree_detail" | "small_tree_detail" | "plant_detail", n) => format!("{n}× as far"),
            ("texture_ask", "0") => "The game's".into(),
            ("texture_ask" | "light_shadows_reach", n) => format!("{n} m"),
            ("texture_hold", "0") => "The game's (0.5 s)".into(),
            ("texture_hold", n) => match n.parse::<u32>() {
                Ok(ms) => format!("{} s", ms / 1000),
                Err(_) => n.into(),
            },
            ("sun_rays", "off") => "Console (half rate)".into(),
            ("sun_rays", "1") => "1 ray".into(),
            ("sun_rays", n) => format!("{n} rays"),
            ("lamp_rays", "auto") => "Auto".into(),
            ("lamp_rays", "on") => "Every pixel".into(),
            ("lamp_rays", "off") => "Console (game's rate)".into(),
            ("light_shadows", "off") => "Off (as in the game)".into(),
            ("rt_smallest", "off") => "The game's".into(),
            ("rt_smallest", n) => format!("{n}°"),
            ("csm_res", "off") => "2048 (the game's)".into(),
            ("gi_history", "short") => "Short".into(),
            ("gi_history", "title") => "Longest (the game's)".into(),
            ("rt_positions_mb" | "stream_budget" | "card_budget", n) if n != "0" => {
                format!("{n} MB")
            }
            ("stream_budget" | "card_budget", _) => "The game decides".into(),
            ("sound_sphere", "on") => "16 speakers".into(),
            ("sound_sphere", "7.1.4") => "7.1.4 (12 speakers)".into(),
            ("sound_sphere", "off") => "Stereo".into(),
            ("sound_tone", "dtsx") => "On (measured)".into(),
            ("sound_tone", "0.5") => "Half".into(),
            ("sound_tone", "1.5") => "Stronger".into(),
            ("renodx_gamut", "auto") => "Your screen's".into(),
            ("renodx_gamut", "dci_p3") => "DCI-P3".into(),
            ("renodx_gamut", "bt2020") => "BT.2020".into(),
            _ => return None,
        })
    }

    pub(crate) fn label(self, raw: &str) -> String {
        if let Some(own) = self.own_label(raw) {
            return own;
        }
        if let Kind::Slider { unit, .. } = self.kind {
            return match (self.key, raw, unit) {
                ("first_person_fov", "0", _) => "Default".into(),
                ("frame_rate", "0", _) => "Uncapped".into(),
                ("hdr_peak_nits", "0", _) => "Auto (EDID)".into(),
                (_, _, "") => raw.into(),
                _ => format!("{raw} {unit}"),
            };
        }
        if self.key == "fg_backend"
            && let Some(backend) = FgBackend::from_token(raw)
        {
            return backend.label().into();
        }
        match raw {
            "off" if self.key == "hdr_tonemap" => "Off (Game, no RenoDX)".into(),
            "vanilla" if self.key == "hdr_tonemap" => "Vanilla (Game)".into(),
            "vanilla_plus" => "Vanilla+".into(),
            "photopic_drt" => "PhotopicDRT (Default)".into(),
            "sdr" if self.key == "hdr_tonemap" => "SDR in HDR".into(),
            "projection" if self.key == "fg_camera" => "Projection (Default)".into(),
            "synced" if self.key == "fg_camera" => "Synced (GPU)".into(),
            "real" if self.key == "fg_camera" => "Real (CPU)".into(),
            "psychov" => "PsychoV-37".into(),
            "frame_warp" => "Frame Warp (Exp.)".into(),
            "dlss" => "DLSS".into(),
            "fsr" => "FSR".into(),
            "xess" => "XeSS".into(),
            "dittosr" => "DittoSR".into(),
            "match_monitor" => "Match monitor".into(),
            "auto_vrr" => "Auto VRR".into(),
            "nis" => "NIS".into(),
            "cas" => "RCAS".into(),
            "fp8" | "fp16" => raw.to_ascii_uppercase(),
            raw if self.key == "fg_multiplier" && raw.ends_with('x') => raw.replace('x', "×"),
            raw if self.key == "resolution" => raw.replace('x', "×"),
            raw => raw
                .replace(['_', '-'], " ")
                .split_whitespace()
                .map(|word| {
                    let mut chars = word.chars();
                    chars.next().map_or_else(String::new, |c| {
                        c.to_uppercase().chain(chars).collect::<String>()
                    })
                })
                .collect::<Vec<_>>()
                .join(" "),
        }
    }
}

pub(crate) fn valid_extra_ids(text: &str) -> bool {
    text.trim().is_empty()
        || text.split(',').all(|id| {
            let id = id.trim();
            (4..=20).contains(&id.len()) && id.bytes().all(|ch| ch.is_ascii_alphanumeric())
        })
}

pub(crate) fn index(key: &str) -> usize {
    ROWS.iter()
        .position(|row| row.key == key)
        .unwrap_or_else(|| panic!("missing row {key}"))
}
