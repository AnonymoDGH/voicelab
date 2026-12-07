//! Mods: folders in the data directory that add themes, styles, scenes and scripts to VoiceLab.
//!
//! This module is only the file side (list, validate, install, export, delete). The scripts run
//! in a sandboxed Web Worker in the UI and can do only what the permissions the user granted
//! allow; nothing here executes mod code. Everything that comes from a mod (names, paths, sizes,
//! CSS values) is validated before it is written or handed to the UI.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use voicelab_core::paths;

/// What a mod's script may ask for. Declared in its manifest, granted by the user.
pub const PERMISSIONS: &[&str] = &["voices", "effects", "engine", "status", "hotkeys", "ui", "appearance"];
const EFFECTS: &[&str] = &["none", "robot", "radio", "demon", "chipmunk", "echo", "cave"];
const BASES: &[&str] = &["estudio", "papel", "medianoche", "neon", "contraste"];
const FILE_EXTENSIONS: &[&str] = &["css", "js", "json", "txt", "md"];
const MAX_FILE: usize = 512 * 1024;
const MAX_TOTAL: usize = 1 << 20;
const MAX_FILES: usize = 16;
const MAX_STORAGE: usize = 256 * 1024;
const MANIFEST: &str = "mod.json";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub permissions: Vec<String>,
    /// CSS file applied to the whole UI while the mod is on.
    pub style: Option<String>,
    /// JavaScript file run in the sandbox while the mod is on.
    pub script: Option<String>,
    pub themes: Vec<ModTheme>,
    pub scenes: Vec<Scene>,
}

/// A colour theme that shows up next to the built-in ones in Settings → Apariencia.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModTheme {
    pub id: String,
    pub name: String,
    pub hint: String,
    /// Built-in theme that fills in every variable the mod does not set.
    pub base: String,
    /// `vars` come with a dark or a light palette (picks the scrollbars and form controls style).
    pub dark: bool,
    /// CSS custom properties, e.g. `"--signal": "#ff4fa3"`.
    pub vars: BTreeMap<String, String>,
}

impl Default for ModTheme {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            hint: String::new(),
            base: "estudio".into(),
            dark: true,
            vars: BTreeMap::new(),
        }
    }
}

/// A one-click combination of voice, tone and effect, with an optional global shortcut.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub voice: Option<String>,
    pub pitch: Option<f32>,
    pub effect: Option<String>,
    pub denoise: Option<bool>,
    pub hotkey: Option<String>,
}

/// The `.vlmod` file: one JSON document with the manifest and its text files.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bundle {
    pub vlmod: u32,
    pub manifest: Manifest,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

/// One folder in the mods directory, valid or not.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub manifest: Option<Manifest>,
    pub error: Option<String>,
}

pub fn root() -> PathBuf {
    paths::data_dir().join("mods")
}

pub fn storage_dir() -> PathBuf {
    paths::data_dir().join("mod-data")
}

// ---- Validation -----------------------------------------------------------------------------

pub fn valid_id(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn valid_file_name(name: &str) -> bool {
    let ok_chars = !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && !name.contains("..")
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    ok_chars
        && Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| FILE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// A value for a CSS custom property: colours, lengths, `color-mix(...)`, `var(...)`; never
/// something that could load a resource or break out of the declaration.
pub fn safe_css_value(v: &str) -> bool {
    let lower = v.to_ascii_lowercase();
    (1..=120).contains(&v.len())
        && !v.contains([';', '{', '}', '<', '>', '\\', '"', '\'', '@'])
        && !["url(", "image(", "image-set(", "expression", "import", "src("].iter().any(|bad| lower.contains(bad))
}

fn valid_var_name(name: &str) -> bool {
    name.len() > 2
        && name.len() <= 40
        && name.starts_with("--")
        && name.bytes().skip(2).all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub fn valid_hotkey(h: &str) -> bool {
    (1..=60).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+')
}

fn short(text: &str, max: usize) -> bool {
    text.chars().count() <= max && !text.contains(['<', '>']) && !text.chars().any(char::is_control)
}

pub fn validate(m: &Manifest) -> Result<(), String> {
    if !valid_id(&m.id) {
        return Err("el id del mod solo puede llevar minúsculas, números y guiones (máx. 40)".into());
    }
    if m.name.trim().is_empty() || !short(&m.name, 60) {
        return Err("el mod necesita un nombre (máx. 60 letras)".into());
    }
    if !short(&m.version, 20) || !short(&m.author, 60) || !short(&m.description, 400) {
        return Err("versión, autor o descripción demasiado largos".into());
    }
    for p in &m.permissions {
        if !PERMISSIONS.contains(&p.as_str()) {
            return Err(format!("permiso desconocido: «{p}»"));
        }
    }
    for (file, ext) in [(&m.style, "css"), (&m.script, "js")] {
        if let Some(f) = file
            && (!valid_file_name(f) || !f.to_ascii_lowercase().ends_with(ext))
        {
            return Err(format!("el archivo «{f}» no es válido (debe ser .{ext}, sin carpetas)"));
        }
    }
    if m.themes.len() > 8 {
        return Err("máximo 8 temas por mod".into());
    }
    for t in &m.themes {
        if !valid_id(&t.id) || t.name.trim().is_empty() || !short(&t.name, 40) || !short(&t.hint, 120) {
            return Err(format!("tema «{}»: id o nombre no válido", t.id));
        }
        if !BASES.contains(&t.base.as_str()) {
            return Err(format!("tema «{}»: base desconocida «{}»", t.id, t.base));
        }
        if t.vars.len() > 60 {
            return Err(format!("tema «{}»: demasiadas variables", t.id));
        }
        for (name, value) in &t.vars {
            if !valid_var_name(name) || !safe_css_value(value) {
                return Err(format!("tema «{}»: la variable «{name}» no es válida", t.id));
            }
        }
    }
    if m.scenes.len() > 24 {
        return Err("máximo 24 escenas por mod".into());
    }
    for s in &m.scenes {
        if !valid_id(&s.id) || s.name.trim().is_empty() || !short(&s.name, 40) {
            return Err(format!("escena «{}»: id o nombre no válido", s.id));
        }
        if s.pitch.is_some_and(|p| !(-12.0..=12.0).contains(&p)) {
            return Err(format!("escena «{}»: el tono va de −12 a +12", s.name));
        }
        if s.effect.as_deref().is_some_and(|e| !EFFECTS.contains(&e)) {
            return Err(format!("escena «{}»: efecto desconocido", s.name));
        }
        if s.hotkey.as_deref().is_some_and(|h| !valid_hotkey(h)) {
            return Err(format!("escena «{}»: atajo no válido", s.name));
        }
        if s.voice.as_deref().is_some_and(|v| !short(v, 80)) {
            return Err(format!("escena «{}»: voz no válida", s.name));
        }
    }
    Ok(())
}

fn validate_files(m: &Manifest, files: &BTreeMap<String, String>) -> Result<(), String> {
    if files.len() > MAX_FILES {
        return Err(format!("demasiados archivos (máx. {MAX_FILES})"));
    }
    let mut total = 0;
    for (name, text) in files {
        if name == MANIFEST || !valid_file_name(name) {
            return Err(format!(
                "el archivo «{name}» no es válido (letras, números, . _ -; extensión css, js, json, txt o md)"
            ));
        }
        if text.len() > MAX_FILE {
            return Err(format!("«{name}» pesa más de {} KB", MAX_FILE / 1024));
        }
        total += text.len();
    }
    if total > MAX_TOTAL {
        return Err(format!("el mod pesa más de {} MB", MAX_TOTAL >> 20));
    }
    for f in [&m.style, &m.script].into_iter().flatten() {
        if !files.contains_key(f) {
            return Err(format!("falta el archivo «{f}»"));
        }
    }
    Ok(())
}

pub fn parse_bundle(text: &str) -> Result<Bundle, String> {
    if text.len() > 2 * MAX_TOTAL {
        return Err("el archivo es demasiado grande para ser un mod".into());
    }
    let bundle: Bundle = serde_json::from_str(text).map_err(|e| format!("no es un mod de VoiceLab: {e}"))?;
    if bundle.vlmod != 1 {
        return Err("este mod es de una versión de VoiceLab que no conozco".into());
    }
    validate(&bundle.manifest)?;
    validate_files(&bundle.manifest, &bundle.files)?;
    Ok(bundle)
}

// ---- Files ----------------------------------------------------------------------------------

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("no se pudo escribir {}: {e}", path.display()))
}

/// Writes the mod into `<root>/<id>`, replacing the previous version.
pub fn install(root: &Path, bundle: &Bundle) -> Result<(), String> {
    let id = &bundle.manifest.id;
    let staging = root.join(format!("{id}.new"));
    let target = root.join(id);
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let result = (|| {
        let manifest = serde_json::to_string_pretty(&bundle.manifest).map_err(|e| e.to_string())?;
        write_file(&staging.join(MANIFEST), &manifest)?;
        for (name, text) in &bundle.files {
            write_file(&staging.join(name), text)?;
        }
        if target.exists() {
            std::fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&staging, &target).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

fn read_text(path: &Path) -> Result<String, String> {
    let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if len > MAX_FILE as u64 {
        return Err(format!("«{}» pesa demasiado", path.display()));
    }
    std::fs::read_to_string(path).map_err(|e| format!("no se pudo leer {}: {e}", path.display()))
}

fn load_manifest(root: &Path, folder: &str) -> Result<Manifest, String> {
    let dir = root.join(folder);
    let manifest: Manifest =
        serde_json::from_str(&read_text(&dir.join(MANIFEST)).map_err(|_| "falta mod.json".to_string())?)
            .map_err(|e| format!("mod.json no es válido: {e}"))?;
    validate(&manifest)?;
    if manifest.id != folder {
        return Err(format!("el id «{}» no coincide con el nombre de la carpeta «{folder}»", manifest.id));
    }
    for f in [&manifest.style, &manifest.script].into_iter().flatten() {
        if !dir.join(f).is_file() {
            return Err(format!("falta el archivo «{f}»"));
        }
    }
    Ok(manifest)
}

/// Every mod folder, valid ones with their manifest and broken ones with the reason.
pub fn list(root: &Path) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut entries: Vec<Entry> = rd
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.') && !name.ends_with(".new"))
        .map(|id| match load_manifest(root, &id) {
            Ok(m) => Entry { id, manifest: Some(m), error: None },
            Err(e) => Entry { id, manifest: None, error: Some(e) },
        })
        .collect();
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    entries
}

/// One file of a mod, by the name its manifest gives it.
pub fn read_file(root: &Path, id: &str, file: &str) -> Result<String, String> {
    if !valid_id(id) || !valid_file_name(file) {
        return Err("archivo no válido".into());
    }
    read_text(&root.join(id).join(file))
}

pub fn export(root: &Path, id: &str) -> Result<Bundle, String> {
    if !valid_id(id) {
        return Err("mod no válido".into());
    }
    let manifest = load_manifest(root, id)?;
    let mut files = BTreeMap::new();
    let rd = std::fs::read_dir(root.join(id)).map_err(|e| e.to_string())?;
    for entry in rd.filter_map(Result::ok) {
        let Ok(name) = entry.file_name().into_string() else { continue };
        if name != MANIFEST && valid_file_name(&name) && entry.file_type().is_ok_and(|t| t.is_file()) {
            files.insert(name.clone(), read_text(&entry.path())?);
        }
    }
    validate_files(&manifest, &files)?;
    Ok(Bundle { vlmod: 1, manifest, files })
}

pub fn delete(root: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("mod no válido".into());
    }
    let dir = root.join(id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(storage_dir().join(format!("{id}.json")));
    Ok(())
}

// ---- Per-mod storage ------------------------------------------------------------------------

pub fn storage_load(dir: &Path, id: &str) -> Result<String, String> {
    if !valid_id(id) {
        return Err("mod no válido".into());
    }
    Ok(std::fs::read_to_string(dir.join(format!("{id}.json")))
        .ok()
        .filter(|t| t.len() <= MAX_STORAGE)
        .unwrap_or_else(|| "{}".into()))
}

pub fn storage_save(dir: &Path, id: &str, json: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("mod no válido".into());
    }
    if json.len() > MAX_STORAGE {
        return Err(format!("el mod guarda demasiado (máx. {} KB)", MAX_STORAGE / 1024));
    }
    if !serde_json::from_str::<serde_json::Value>(json).is_ok_and(|v| v.is_object()) {
        return Err("los datos del mod deben ser un objeto JSON".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    write_file(&dir.join(format!("{id}.json")), json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "voicelab-mods-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn manifest(id: &str) -> Manifest {
        Manifest { id: id.into(), name: "Prueba".into(), ..Manifest::default() }
    }

    fn bundle(id: &str) -> Bundle {
        let mut m = manifest(id);
        m.style = Some("style.css".into());
        m.script = Some("main.js".into());
        m.permissions = vec!["voices".into(), "ui".into()];
        let files = BTreeMap::from([
            ("style.css".into(), ":root{--r:2px}".into()),
            ("main.js".into(), "VoiceLab.log('hola')".into()),
        ]);
        Bundle { vlmod: 1, manifest: m, files }
    }

    #[test]
    fn ids_are_plain_slugs() {
        for ok in ["a", "neon-2", "0abc"] {
            assert!(valid_id(ok), "{ok}");
        }
        for bad in ["", "-a", "A", "a_b", "a/b", "..", "a.b", &"x".repeat(41)] {
            assert!(!valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn file_names_cannot_leave_the_mod_folder() {
        for ok in ["style.css", "main.js", "data.json", "notes.md"] {
            assert!(valid_file_name(ok), "{ok}");
        }
        for bad in ["../x.js", "a/b.js", "a\\b.js", ".hidden.js", "x.exe", "x", "mod..js", "", "a b.js"] {
            assert!(!valid_file_name(bad), "{bad}");
        }
    }

    #[test]
    fn css_values_cannot_load_anything() {
        for ok in ["#ff4fa3", "rgb(10 20 30 / .5)", "color-mix(in srgb, var(--bg) 90%, white)", "12px"] {
            assert!(safe_css_value(ok), "{ok}");
        }
        for bad in [
            "url(http://evil)",
            "red; background: url(x)",
            "} body {",
            "expression(1)",
            "@import x",
            "",
            "URL(x)",
            "a\\b",
        ] {
            assert!(!safe_css_value(bad), "{bad}");
        }
    }

    #[test]
    fn manifests_are_checked() {
        assert!(validate(&manifest("ok")).is_ok());
        assert!(validate(&manifest("Mal Id")).is_err());
        let mut m = manifest("ok");
        m.permissions = vec!["root".into()];
        assert!(validate(&m).is_err());
        let mut m = manifest("ok");
        m.script = Some("../x.js".into());
        assert!(validate(&m).is_err());
        let mut m = manifest("ok");
        m.themes = vec![ModTheme {
            id: "t".into(),
            name: "T".into(),
            vars: BTreeMap::from([("--bg".into(), "url(x)".into())]),
            ..ModTheme::default()
        }];
        assert!(validate(&m).is_err());
        let mut m = manifest("ok");
        m.scenes = vec![Scene { id: "s".into(), name: "S".into(), pitch: Some(30.0), ..Scene::default() }];
        assert!(validate(&m).is_err());
    }

    #[test]
    fn a_bundle_installs_lists_and_exports_back() {
        let root = temp();
        let b = bundle("demo");
        let text = serde_json::to_string(&b).unwrap();
        install(&root, &parse_bundle(&text).unwrap()).unwrap();
        let entries = list(&root);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].manifest.as_ref().unwrap().id, "demo");
        assert_eq!(read_file(&root, "demo", "main.js").unwrap(), "VoiceLab.log('hola')");
        let out = export(&root, "demo").unwrap();
        assert_eq!(out.files, b.files);
        assert_eq!(out.manifest, b.manifest);
        // Installing again replaces it.
        let mut b2 = bundle("demo");
        b2.files.insert("main.js".into(), "// v2".into());
        install(&root, &b2).unwrap();
        assert_eq!(read_file(&root, "demo", "main.js").unwrap(), "// v2");
        delete(&root, "demo").unwrap();
        assert!(list(&root).is_empty());
    }

    #[test]
    fn bad_bundles_are_refused() {
        let good = bundle("demo");
        let mut missing = good.clone();
        missing.files.remove("main.js");
        assert!(parse_bundle(&serde_json::to_string(&missing).unwrap()).is_err());
        let mut evil = good.clone();
        evil.files.insert("../evil.js".into(), "x".into());
        assert!(parse_bundle(&serde_json::to_string(&evil).unwrap()).is_err());
        let mut manifest_file = good.clone();
        manifest_file.files.insert("mod.json".into(), "{}".into());
        assert!(parse_bundle(&serde_json::to_string(&manifest_file).unwrap()).is_err());
        let mut big = good.clone();
        big.files.insert("main.js".into(), "x".repeat(MAX_FILE + 1));
        assert!(parse_bundle(&serde_json::to_string(&big).unwrap()).is_err());
        let mut future = serde_json::to_value(&good).unwrap();
        future["vlmod"] = 2.into();
        assert!(parse_bundle(&future.to_string()).is_err());
        assert!(parse_bundle("not json").is_err());
    }

    #[test]
    fn a_hand_made_folder_is_listed_or_explained() {
        let root = temp();
        std::fs::create_dir_all(root.join("sin-manifiesto")).unwrap();
        std::fs::create_dir_all(root.join("otro")).unwrap();
        std::fs::write(root.join("otro").join(MANIFEST), r#"{"id":"distinto","name":"X"}"#).unwrap();
        std::fs::create_dir_all(root.join("bueno")).unwrap();
        std::fs::write(root.join("bueno").join(MANIFEST), r#"{"id":"bueno","name":"Bueno","permissions":["ui"]}"#)
            .unwrap();
        let entries = list(&root);
        let by_id = |id: &str| entries.iter().find(|e| e.id == id).unwrap();
        assert!(by_id("bueno").error.is_none());
        assert!(by_id("sin-manifiesto").error.as_deref().unwrap().contains("mod.json"));
        assert!(by_id("otro").error.as_deref().unwrap().contains("carpeta"));
    }

    #[test]
    fn storage_is_a_bounded_json_object() {
        let dir = temp();
        assert_eq!(storage_load(&dir, "demo").unwrap(), "{}");
        storage_save(&dir, "demo", r#"{"n":1}"#).unwrap();
        assert_eq!(storage_load(&dir, "demo").unwrap(), r#"{"n":1}"#);
        assert!(storage_save(&dir, "demo", "[1]").is_err());
        assert!(storage_save(&dir, "demo", "nope").is_err());
        assert!(storage_save(&dir, "demo", &format!("{{\"a\":\"{}\"}}", "x".repeat(MAX_STORAGE))).is_err());
        assert!(storage_save(&dir, "../x", "{}").is_err());
    }

    /// The reference mod in the repository (what AI skills point at) must stay valid.
    #[test]
    fn repository_example_mod_is_valid() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let root = temp();
        for entry in std::fs::read_dir(&src).unwrap().flatten().filter(|e| e.path().is_dir()) {
            let dir = entry.path();
            let manifest: Manifest =
                serde_json::from_str(&std::fs::read_to_string(dir.join(MANIFEST)).unwrap()).unwrap();
            let files = std::fs::read_dir(&dir)
                .unwrap()
                .flatten()
                .filter(|f| f.file_name() != MANIFEST)
                .map(|f| (f.file_name().into_string().unwrap(), std::fs::read_to_string(f.path()).unwrap()))
                .collect();
            let bundle = Bundle { vlmod: 1, manifest, files };
            assert_eq!(bundle.manifest.id, dir.file_name().unwrap().to_str().unwrap());
            install(&root, &bundle).unwrap_or_else(|e| panic!("{}: {e}", bundle.manifest.id));
            let json = serde_json::to_string(&bundle).unwrap();
            assert_eq!(parse_bundle(&json).unwrap().manifest, bundle.manifest);
        }
        assert!(list(&root).iter().all(|e| e.error.is_none()));
        assert!(!list(&root).is_empty());
    }
}
