//! User settings, persisted as JSON in the data directory.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use voicelab_core::dsp::fx::Effect;
use voicelab_core::{Variant, paths};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub input: Option<String>,
    pub output: Option<String>,
    pub monitor: Option<String>,
    pub monitor_enabled: bool,
    pub variant: Variant,
    pub threads: usize,
    pub voice: Option<String>,
    pub gate_db: f32,
    pub input_gain: f32,
    pub output_gain: f32,
    pub hotkey: String,
    /// UI theme id ("auto", "estudio", "papel", "medianoche", "neon", "contraste").
    pub theme: String,
    /// Noise suppression on the microphone.
    pub denoise: bool,
    pub effect: Effect,
    /// Pitch shift in semitones.
    pub pitch: f32,
    /// Ctrl+Alt+1..9 pick the voice in that slot from any app.
    pub voice_hotkeys: bool,
    /// The automatic setup ran (or was skipped): do not offer it again at start-up.
    pub setup_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input: None,
            output: None,
            monitor: None,
            monitor_enabled: false,
            variant: Variant::LowLatency,
            threads: 1,
            voice: None,
            gate_db: -50.0,
            input_gain: 1.0,
            output_gain: 1.0,
            hotkey: "CommandOrControl+Alt+V".into(),
            theme: "auto".into(),
            denoise: false,
            effect: Effect::None,
            pitch: 0.0,
            voice_hotkeys: true,
            setup_done: false,
        }
    }
}

fn path() -> PathBuf {
    paths::data_dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read_to_string(path()).map(|text| Self::from_json(&text)).unwrap_or_default()
    }

    /// Settings saved by a version from before the setup assistant belong to someone who already
    /// configured VoiceLab by hand: updating must not put them through the setup again.
    fn from_json(text: &str) -> Self {
        let mut settings: Self = serde_json::from_str(text).unwrap_or_default();
        let has_flag = serde_json::from_str::<serde_json::Value>(text).is_ok_and(|v| v.get("setup_done").is_some());
        if !has_flag && settings.voice.is_some() {
            settings.setup_done = true;
        }
        settings
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_install_runs_the_setup() {
        assert!(!Settings::from_json("").setup_done);
        assert!(!Settings::from_json("{}").setup_done);
        assert!(!Settings::from_json("not json").setup_done);
    }

    #[test]
    fn updating_from_a_version_without_the_assistant_skips_it() {
        // 0.2.0 settings: a chosen voice and no `setup_done`.
        let old = r#"{"voice":"carlos","variant":"ultra","threads":2,"denoise":true}"#;
        let s = Settings::from_json(old);
        assert!(s.setup_done);
        assert_eq!((s.voice.as_deref(), s.threads), (Some("carlos"), 2));
    }

    #[test]
    fn an_explicit_flag_wins() {
        assert!(!Settings::from_json(r#"{"voice":"carlos","setup_done":false}"#).setup_done);
        assert!(Settings::from_json(r#"{"setup_done":true}"#).setup_done);
    }
}
