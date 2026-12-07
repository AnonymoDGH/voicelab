//! User settings, persisted as JSON in the data directory.

use std::collections::BTreeMap;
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
    /// Turn the engine on as soon as VoiceLab opens (needs the models and a voice).
    pub auto_start: bool,
    /// Look for a newer VoiceLab when it opens.
    pub check_updates: bool,
    /// Ask before deleting a voice.
    pub confirm_delete: bool,
    /// Say it on screen when the voice changes.
    pub voice_notices: bool,
    /// Accent colour as `#rrggbb`; empty keeps the theme's own.
    pub accent: String,
    /// Interface zoom in percent (80 to 130).
    pub ui_scale: u32,
    /// No animations or transitions.
    pub reduce_motion: bool,
    /// Pictures on the voice tiles.
    pub show_portraits: bool,
    /// "small", "medium" or "large".
    pub tile_size: String,
    /// Global shortcut that mutes and unmutes you ("" = none).
    pub hotkey_mute: String,
    /// Global shortcut that turns "Escucharme" on and off ("" = none).
    pub hotkey_monitor: String,
    /// Mods that are on, with the permissions the user granted each one.
    pub mods_enabled: BTreeMap<String, Vec<String>>,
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
            auto_start: false,
            check_updates: true,
            confirm_delete: true,
            voice_notices: true,
            accent: String::new(),
            ui_scale: 100,
            reduce_motion: false,
            show_portraits: true,
            tile_size: "medium".into(),
            hotkey_mute: String::new(),
            hotkey_monitor: String::new(),
            mods_enabled: BTreeMap::new(),
        }
    }
}

fn path() -> PathBuf {
    paths::data_dir().join("settings.json")
}

fn valid_accent(c: &str) -> bool {
    c.is_empty() || (c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()))
}

fn valid_hotkey(h: &str) -> bool {
    h.len() <= 60 && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+')
}

impl Settings {
    /// Puts out-of-range values back in range: the file can be edited by hand or come from
    /// another version, and the UI trusts what the backend hands it.
    pub fn sanitize(&mut self) {
        self.ui_scale = self.ui_scale.clamp(80, 130);
        if !valid_accent(&self.accent) {
            self.accent.clear();
        }
        if !["small", "medium", "large"].contains(&self.tile_size.as_str()) {
            self.tile_size = "medium".into();
        }
        for h in [&mut self.hotkey_mute, &mut self.hotkey_monitor] {
            if !valid_hotkey(h) {
                h.clear();
            }
        }
        self.mods_enabled.retain(|id, _| crate::mods::valid_id(id));
        for granted in self.mods_enabled.values_mut() {
            granted.retain(|p| crate::mods::PERMISSIONS.contains(&p.as_str()));
            granted.sort();
            granted.dedup();
        }
    }

    pub fn load() -> Self {
        std::fs::read_to_string(path()).map(|text| Self::from_json(&text)).unwrap_or_default()
    }

    /// Settings saved by a version from before the setup assistant belong to someone who already
    /// configured VoiceLab by hand: updating must not put them through the setup again.
    fn from_json(text: &str) -> Self {
        let mut settings: Self = serde_json::from_str(text).unwrap_or_default();
        settings.sanitize();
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
    fn old_settings_get_the_new_options_at_their_defaults() {
        let s = Settings::from_json(r#"{"voice":"carlos"}"#);
        assert_eq!((s.ui_scale, s.tile_size.as_str(), s.accent.as_str()), (100, "medium", ""));
        assert!(s.check_updates && s.confirm_delete && s.voice_notices && s.show_portraits);
        assert!(!s.auto_start && !s.reduce_motion && s.mods_enabled.is_empty());
    }

    #[test]
    fn out_of_range_values_are_put_back() {
        let s = Settings::from_json(
            r##"{"ui_scale":900,"accent":"red; x","tile_size":"huge","hotkey_mute":"a b","mods_enabled":{"Bad Id":["ui"],"ok":["ui","root","ui"]}}"##,
        );
        assert_eq!(
            (s.ui_scale, s.accent.as_str(), s.tile_size.as_str(), s.hotkey_mute.as_str()),
            (130, "", "medium", "")
        );
        assert_eq!(s.mods_enabled.len(), 1);
        assert_eq!(s.mods_enabled["ok"], ["ui"]);
        assert_eq!(Settings::from_json(r##"{"accent":"#FF8a1f","ui_scale":10}"##).accent, "#FF8a1f");
        assert_eq!(Settings::from_json(r#"{"ui_scale":10}"#).ui_scale, 80);
    }

    #[test]
    fn an_explicit_flag_wins() {
        assert!(!Settings::from_json(r#"{"voice":"carlos","setup_done":false}"#).setup_done);
        assert!(Settings::from_json(r#"{"setup_done":true}"#).setup_done);
    }
}
