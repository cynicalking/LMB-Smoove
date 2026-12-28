//! Who makes the frames between the game's: NVIDIA's DLSS, or what OptiScaler puts in its place. Read from
//! OptiScaler's own files beside the game; nothing is written.

use larp_settings_core::pipeline::FgBackend;
use std::path::Path;

pub(crate) const INI: &str = "bin/OptiScaler.ini";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Frames {
    /// No OptiScaler: DLSS frame generation (or what the backend row names).
    Dlss,
    /// OptiScaler is there and leaves NVIDIA's in its place.
    OptiDlss,
    /// OptiScaler puts Intel's XeFG there.
    XeFg,
    /// OptiScaler puts AMD's there.
    Fsr,
}

impl Frames {
    pub(crate) fn read(root: &Path) -> Self {
        // OptiScaler is loaded as a library Windows would look for; here as dxgi.dll.
        let bin = root.join("bin");
        let loaded = ["dxgi.dll", "winmm.dll", "version.dll", "dbghelp.dll", "wininet.dll", "winhttp.dll"]
            .iter()
            .any(|name| bin.join(name).is_file());
        match std::fs::read(root.join(INI)) {
            Ok(text) if loaded => Self::of(&String::from_utf8_lossy(&text)),
            _ => Self::Dlss,
        }
    }

    fn of(ini: &str) -> Self {
        let value = |wanted: &str| {
            ini.lines()
                .map(str::trim)
                .filter(|line| !line.starts_with([';', '#', '[']))
                .filter_map(|line| line.split_once('='))
                .find(|(key, _)| key.trim().eq_ignore_ascii_case(wanted))
                .map(|(_, value)| value.trim().to_ascii_lowercase())
                .unwrap_or_default()
        };
        let (input, output, swap) = (value("FGInput"), value("FGOutput"), value("FGNvngxReplacement"));
        if input.is_empty() || matches!(input.as_str(), "auto" | "nofg") {
            return Self::OptiDlss;
        }
        // NVIDIA's library exchanged for another one, or its calls taken over for an output of OptiScaler's own.
        if input == "nvngxfg" {
            return match swap.as_str() {
                "none" => Self::OptiDlss,
                name if name.contains("xefg") => Self::XeFg,
                _ => Self::Fsr,
            };
        }
        match output.as_str() {
            "xefg" => Self::XeFg,
            "fsrfg" => Self::Fsr,
            _ => Self::OptiDlss,
        }
    }

    /// Whether OptiScaler's frames are the ones shown: it takes DLSS's place and no other's.
    pub(crate) fn takes_over(self, backend: FgBackend) -> bool {
        matches!(self, Self::XeFg | Self::Fsr)
            && matches!(backend, FgBackend::DlssStreamline | FgBackend::DlssNgx)
    }

    /// Who makes the frames with `backend` in use, and what to know of it.
    pub(crate) fn says(self, backend: FgBackend) -> (&'static str, &'static str) {
        let dlss = matches!(backend, FgBackend::DlssStreamline | FgBackend::DlssNgx);
        match (self, backend) {
            (Self::XeFg, _) if dlss => ("Intel XeFG", "OptiScaler puts Intel's XeFG in the place of DLSS frame generation, because its frames have the higher quality here. The settings below still say DLSS (Streamline) and must stay that way: OptiScaler takes over from there."),
            (Self::Fsr, _) if dlss => ("AMD FSR", "OptiScaler puts AMD's frame generation in the place of DLSS's. The settings below still say DLSS (Streamline) and must stay that way: OptiScaler takes over from there."),
            (_, FgBackend::Off) => ("Frame generation is off", "Choose a multiplier below to turn it on."),
            (Self::XeFg | Self::Fsr, _) => ("OptiScaler is not used", "OptiScaler can only take the place of DLSS frame generation. Set the backend below to Auto or Streamline to get Intel's XeFG."),
            (Self::OptiDlss, _) if dlss => ("NVIDIA DLSS", "OptiScaler is installed but leaves DLSS frame generation in its place. XeFG has the higher quality here: set FGInput=NvngxFG and FGNvngxReplacement=dlssg-to-xefg-vlck in OptiScaler.ini."),
            (_, _) if dlss => ("NVIDIA DLSS", "With OptiScaler beside the game, Intel's XeFG can take the place of DLSS frame generation. Its frames have the higher quality here."),
            (_, FgBackend::Mvfg) => ("MVFG", "The engine's own frames, for every card. DLSS's are better on RTX 40 and 50."),
            _ => ("AMD FSR", "Runs on every card, up to 2x. DLSS's frames are better on RTX 40 and 50."),
        }
    }

    /// The way back to NVIDIA's.
    pub(crate) fn back(self) -> &'static str {
        match self {
            Self::XeFg | Self::Fsr => "Back to DLSS: set FGNvngxReplacement=None in OptiScaler.ini, or take OptiScaler out by moving bin\\dxgi.dll elsewhere (then turn on Load ReShade under Game & sound if you use it). Restart the game.",
            Self::Dlss | Self::OptiDlss => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_makes_the_frames_is_read_from_optiscalers_file() {
        let of = |input: &str, output: &str, swap: &str| {
            Frames::of(&format!("[FrameGen]\n; nofg, xefg - Default (auto) is nofg\nFGInput={input}\nFGOutput={output}\nFGNvngxReplacement={swap}\n"))
        };
        assert_eq!(of("NvngxFG", "auto", "dlssg-to-xefg-vlck"), Frames::XeFg);
        assert_eq!(of("NvngxFG", "auto", "None"), Frames::OptiDlss);
        assert_eq!(of("NvngxFG", "auto", "Nukems"), Frames::Fsr);
        assert_eq!(of("dlssg", "xefg", "auto"), Frames::XeFg);
        assert_eq!(of("dlssg", "fsrfg", "auto"), Frames::Fsr);
        assert_eq!(of("nofg", "xefg", "auto"), Frames::OptiDlss);
        assert_eq!(of("auto", "auto", "auto"), Frames::OptiDlss);
    }

    #[test]
    fn optiscaler_takes_the_place_of_dlss_alone() {
        assert!(Frames::XeFg.takes_over(FgBackend::DlssStreamline));
        assert_eq!(Frames::XeFg.says(FgBackend::DlssStreamline).0, "Intel XeFG");
        assert!(!Frames::XeFg.takes_over(FgBackend::Fsr));
        assert_eq!(Frames::XeFg.says(FgBackend::Fsr).0, "OptiScaler is not used");
        assert_eq!(Frames::XeFg.says(FgBackend::Off).0, "Frame generation is off");
        assert_eq!(Frames::Dlss.says(FgBackend::DlssStreamline).0, "NVIDIA DLSS");
        assert_eq!(Frames::Dlss.says(FgBackend::Fsr).0, "AMD FSR");
    }

    #[test]
    fn without_its_library_the_file_counts_for_nothing() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir(t.path().join("bin")).unwrap();
        std::fs::write(t.path().join(INI), "FGInput=NvngxFG\nFGNvngxReplacement=dlssg-to-xefg-vlck\n").unwrap();
        assert_eq!(Frames::read(t.path()), Frames::Dlss);
        std::fs::write(t.path().join("bin/dxgi.dll"), []).unwrap();
        assert_eq!(Frames::read(t.path()), Frames::XeFg);
    }
}
