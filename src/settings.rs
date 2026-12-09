use crate::codegen::CodeLang;
use crate::model::Program;
use crate::theme::{color_to_hex, parse_color, Palette};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

/// Cartella di configurazione utente (`~/.config/flowgocraft` su Linux, `%APPDATA%\FlowgoCraft` su Windows).
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("FlowgoCraft");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("flowgocraft");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("flowgocraft");
    }
    std::env::temp_dir().join("flowgocraft")
}

#[derive(Clone, Debug)]
pub struct AppSettings {
    pub theme_name: String,
    pub custom_colors: Option<CustomPaletteColors>,
    pub zoom: f32,
    pub speed_idx: u8,
    pub chat_mode: bool,
    pub show_right_panel: bool,
    pub show_console: bool,
    pub right_tab_idx: u8,
    pub code_lang: CodeLang,
    pub code_line_numbers: bool,
    pub code_colored: bool,
    pub code_spaced: bool,
    pub auto_check_updates: bool,
    pub last_file: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CustomPaletteColors {
    pub page: String,
    pub line: String,
    pub terminator: String,
    pub declare: String,
    pub assign: String,
    pub input: String,
    pub output: String,
    pub decision: String,
    pub loop_fill: String,
    pub call_fill: String,
    pub executing: String,
}

impl CustomPaletteColors {
    pub fn from_palette(p: &Palette) -> Self {
        Self {
            page: color_to_hex(p.page),
            line: color_to_hex(p.line),
            terminator: color_to_hex(p.terminator),
            declare: color_to_hex(p.declare),
            assign: color_to_hex(p.assign),
            input: color_to_hex(p.input),
            output: color_to_hex(p.output),
            decision: color_to_hex(p.decision),
            loop_fill: color_to_hex(p.loop_fill),
            call_fill: color_to_hex(p.call_fill),
            executing: color_to_hex(p.executing),
        }
    }

    pub fn apply_to(&self, p: &mut Palette) {
        if let Some(c) = parse_color(&self.page) { p.page = c; }
        if let Some(c) = parse_color(&self.line) { p.line = c; }
        if let Some(c) = parse_color(&self.terminator) { p.terminator = c; }
        if let Some(c) = parse_color(&self.declare) { p.declare = c; }
        if let Some(c) = parse_color(&self.assign) { p.assign = c; }
        if let Some(c) = parse_color(&self.input) { p.input = c; }
        if let Some(c) = parse_color(&self.output) { p.output = c; }
        if let Some(c) = parse_color(&self.decision) { p.decision = c; }
        if let Some(c) = parse_color(&self.loop_fill) { p.loop_fill = c; }
        if let Some(c) = parse_color(&self.call_fill) { p.call_fill = c; }
        if let Some(c) = parse_color(&self.executing) { p.executing = c; }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme_name: "Pastel (Classico)".into(),
            custom_colors: None,
            zoom: 1.0,
            speed_idx: 2,
            chat_mode: true,
            show_right_panel: true,
            show_console: true,
            right_tab_idx: 0,
            code_lang: CodeLang::Python,
            code_line_numbers: true,
            code_colored: true,
            code_spaced: true,
            auto_check_updates: true,
            last_file: None,
        }
    }
}

impl AppSettings {
    fn settings_path() -> PathBuf {
        config_dir().join("settings.json")
    }

    pub fn autosave_path() -> PathBuf {
        config_dir().join("autosave.fprg")
    }

    pub fn load() -> Self {
        let Ok(text) = fs::read_to_string(Self::settings_path()) else {
            return Self::default();
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            return Self::default();
        };
        let def = Self::default();
        let custom_colors = v.get("custom_colors").and_then(|c| {
            if c.is_null() {
                return None;
            }
            Some(CustomPaletteColors {
                page: c.get("page")?.as_str()?.to_string(),
                line: c.get("line")?.as_str()?.to_string(),
                terminator: c.get("terminator")?.as_str()?.to_string(),
                declare: c.get("declare")?.as_str()?.to_string(),
                assign: c.get("assign")?.as_str()?.to_string(),
                input: c.get("input")?.as_str()?.to_string(),
                output: c.get("output")?.as_str()?.to_string(),
                decision: c.get("decision")?.as_str()?.to_string(),
                loop_fill: c.get("loop_fill")?.as_str()?.to_string(),
                call_fill: c.get("call_fill")?.as_str()?.to_string(),
                executing: c.get("executing")?.as_str()?.to_string(),
            })
        });
        let code_lang = match v.get("code_lang").and_then(Value::as_str).unwrap_or("Python") {
            "C++" => CodeLang::Cpp,
            "Java" => CodeLang::Java,
            "JavaScript" => CodeLang::JavaScript,
            "C#" => CodeLang::CSharp,
            "Pseudocodice" => CodeLang::Pseudocode,
            _ => CodeLang::Python,
        };
        Self {
            theme_name: v
                .get("theme_name")
                .and_then(Value::as_str)
                .unwrap_or(&def.theme_name)
                .to_string(),
            custom_colors,
            zoom: v
                .get("zoom")
                .and_then(Value::as_f64)
                .map(|z| (z as f32).clamp(0.5, 2.0))
                .unwrap_or(def.zoom),
            speed_idx: v
                .get("speed_idx")
                .and_then(Value::as_u64)
                .map(|n| n as u8)
                .unwrap_or(def.speed_idx),
            chat_mode: v
                .get("chat_mode")
                .and_then(Value::as_bool)
                .unwrap_or(def.chat_mode),
            show_right_panel: v
                .get("show_right_panel")
                .and_then(Value::as_bool)
                .unwrap_or(def.show_right_panel),
            show_console: v
                .get("show_console")
                .and_then(Value::as_bool)
                .unwrap_or(def.show_console),
            right_tab_idx: v
                .get("right_tab_idx")
                .and_then(Value::as_u64)
                .map(|n| n as u8)
                .unwrap_or(def.right_tab_idx),
            code_lang,
            code_line_numbers: v
                .get("code_line_numbers")
                .and_then(Value::as_bool)
                .unwrap_or(def.code_line_numbers),
            code_colored: v
                .get("code_colored")
                .and_then(Value::as_bool)
                .unwrap_or(def.code_colored),
            code_spaced: v
                .get("code_spaced")
                .and_then(Value::as_bool)
                .unwrap_or(def.code_spaced),
            auto_check_updates: v
                .get("auto_check_updates")
                .and_then(Value::as_bool)
                .unwrap_or(def.auto_check_updates),
            last_file: v
                .get("last_file")
                .and_then(Value::as_str)
                .map(String::from),
        }
    }

    pub fn save(&self) {
        let dir = config_dir();
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let custom_json = self.custom_colors.as_ref().map(|c| {
            json!({
                "page": c.page,
                "line": c.line,
                "terminator": c.terminator,
                "declare": c.declare,
                "assign": c.assign,
                "input": c.input,
                "output": c.output,
                "decision": c.decision,
                "loop_fill": c.loop_fill,
                "call_fill": c.call_fill,
                "executing": c.executing,
            })
        });
        let doc = json!({
            "theme_name": self.theme_name,
            "custom_colors": custom_json,
            "zoom": self.zoom,
            "speed_idx": self.speed_idx,
            "chat_mode": self.chat_mode,
            "show_right_panel": self.show_right_panel,
            "show_console": self.show_console,
            "right_tab_idx": self.right_tab_idx,
            "code_lang": self.code_lang.label(),
            "code_line_numbers": self.code_line_numbers,
            "code_colored": self.code_colored,
            "code_spaced": self.code_spaced,
            "auto_check_updates": self.auto_check_updates,
            "last_file": self.last_file,
        });
        if let Ok(pretty) = serde_json::to_string_pretty(&doc) {
            let _ = fs::write(Self::settings_path(), pretty);
        }
    }

    pub fn save_autosave(program: &Program) {
        let dir = config_dir();
        if fs::create_dir_all(&dir).is_ok() {
            let _ = fs::write(Self::autosave_path(), program.to_fprg_xml());
        }
    }

    pub fn load_autosave() -> Option<Program> {
        let text = fs::read_to_string(Self::autosave_path()).ok()?;
        Program::from_fprg_xml(&text).ok()
    }

    pub fn clear_autosave() {
        let _ = fs::remove_file(Self::autosave_path());
    }
}
