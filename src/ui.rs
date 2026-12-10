use crate::canvas::{draw_mini_shape, export_function_svg, render_flowchart, CanvasAction};
use crate::codegen::{generate_code, CodeLang, CodeTone};
use crate::cpp_import::import_cpp;
use crate::eval::{ConsoleKind, Interpreter, StepResult, TargetIndex, Value};
use crate::grader::{run_test_suite, SuiteReport, TestCase, TestSuite};
use crate::model::{
    read_text_lossy, ForDirection, Function, InsertLocation, Parameter, Program, Statement,
    StmtKind, TurnDirection, VarType,
};
use crate::settings::{AppSettings, CustomPaletteColors};
use crate::theme::{load_all_palettes, mix_color, parse_schemes_from_zip_bytes, Palette};
use crate::updater::{self, ReleaseInfo, CURRENT_VERSION};
use eframe::egui::{self, Align2, Color32, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const APP_ICON_RGBA: &[u8] = include_bytes!("../packaging/icon_64.rgba");

enum UpdateMsg {
    Checked(Result<Option<ReleaseInfo>, String>),
    Installed(Result<(), String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum ExecutionSpeed {
    Instant,
    Fast,
    #[default]
    Normal,
    Slow,
}

impl ExecutionSpeed {
    fn label(self) -> &'static str {
        match self {
            Self::Instant => "Istantaneo",
            Self::Fast => "Veloce",
            Self::Normal => "Normale",
            Self::Slow => "Lento",
        }
    }

    fn delay_ms(self) -> u64 {
        match self {
            Self::Instant => 0,
            Self::Fast => 140,
            Self::Normal => 420,
            Self::Slow => 850,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RightPanelTab {
    Variables,
    Trace,
    Code,
    Turtle,
}

#[derive(Clone, Debug)]
struct InsertPopup {
    loc: InsertLocation,
    pos: Pos2,
}

#[derive(Clone, Debug)]
struct ContextMenu {
    stmt_id: Option<usize>,
    pos: Pos2,
}

#[derive(Clone, Debug)]
struct StmtEditor {
    stmt_id: usize,
    kind: StmtKind,
    names_text: String,
    error: Option<String>,
}

#[derive(Clone, Debug)]
struct FunctionEditor {
    editing_idx: Option<usize>,
    name: String,
    params: Vec<Parameter>,
    has_return: bool,
    return_type: VarType,
    return_var: String,
    new_param_name: String,
    new_param_type: VarType,
    new_param_array: bool,
    new_param_matrix: bool,
    error: Option<String>,
}

pub fn run(initial_file: Option<PathBuf>, exam_mode: bool) -> eframe::Result<()> {
    let icon = egui::IconData {
        rgba: APP_ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    };
    let title = if exam_mode {
        format!("FlowgoCraft v{CURRENT_VERSION} — [MODALITÀ VERIFICA]")
    } else {
        format!("FlowgoCraft v{CURRENT_VERSION}")
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_app_id("flowgocraft")
            .with_icon(std::sync::Arc::new(icon))
            .with_inner_size([1380.0, 860.0])
            .with_min_inner_size([920.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "FlowgoCraft",
        options,
        Box::new(move |cc| Ok(Box::new(FlowApp::new(cc, initial_file, exam_mode)))),
    )
}

pub struct FlowApp {
    program: Program,
    undo_stack: Vec<Program>,
    redo_stack: Vec<Program>,
    clipboard: Option<Statement>,
    current_func: usize,
    selected_stmt: Option<usize>,
    zoom: f32,

    // Modalità Verifica (blocca Codifica, importazione C++ e AI/MCP)
    exam_mode: bool,
    exam_locked: bool,

    // Esecuzione
    interp: Option<Interpreter>,
    running_auto: bool,
    paused: bool,
    speed: ExecutionSpeed,
    console_input: String,
    console_input_error: Option<String>,
    console_focus_needed: bool,
    chat_mode: bool,

    // Pannelli
    show_right_panel: bool,
    show_variables: bool,
    show_console: bool,
    show_code: bool,
    show_turtle: bool,
    right_layout: RightPanelTab,

    // Codifica
    code_lang: CodeLang,
    code_line_numbers: bool,
    code_colored: bool,
    code_spaced: bool,

    // Temi
    palettes: Vec<Palette>,
    palette: Palette,
    palette_customized: bool,
    show_theme_picker: bool,
    theme_search: String,
    show_theme_editor: bool,

    // Popup e modali
    insert_popup: Option<InsertPopup>,
    context_menu: Option<ContextMenu>,
    stmt_editor: Option<StmtEditor>,
    show_func_manager: bool,
    func_editor: Option<FunctionEditor>,
    show_program_info: bool,
    show_about: bool,
    show_help: bool,
    show_mcp_info: bool,
    show_update_modal: bool,
    show_grader: bool,

    // Auto-Grader / Test automatici
    grader_suite: TestSuite,
    grader_report: Option<SuiteReport>,
    grader_new_name: String,
    grader_new_inputs: String,
    grader_new_expected: String,

    // Auto-updater GitHub
    auto_check_updates: bool,
    update_rx: Option<Receiver<UpdateMsg>>,
    available_update: Option<ReleaseInfo>,
    update_status: String,
    update_busy: bool,

    // Documento e stato
    file_path: Option<PathBuf>,
    dirty: bool,
    status: String,
}

impl FlowApp {
    fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>, exam_mode: bool) -> Self {
        let saved = AppSettings::load();
        let palettes = load_all_palettes();
        let mut palette = palettes
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(&saved.theme_name))
            .cloned()
            .unwrap_or_else(|| palettes.first().cloned().unwrap_or_else(Palette::classic));
        let palette_customized = if let Some(custom) = &saved.custom_colors {
            custom.apply_to(&mut palette);
            true
        } else {
            false
        };
        let speed = match saved.speed_idx {
            0 => ExecutionSpeed::Instant,
            1 => ExecutionSpeed::Fast,
            3 => ExecutionSpeed::Slow,
            _ => ExecutionSpeed::Normal,
        };
        let right_layout = if exam_mode && saved.right_tab_idx == 1 {
            RightPanelTab::Variables
        } else {
            match saved.right_tab_idx {
                1 => RightPanelTab::Code,
                2 => RightPanelTab::Turtle,
                3 => RightPanelTab::Trace,
                _ => RightPanelTab::Variables,
            }
        };

        let mut app = Self {
            program: Program::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            clipboard: None,
            current_func: 0,
            selected_stmt: None,
            zoom: saved.zoom,
            exam_mode,
            exam_locked: exam_mode,
            interp: None,
            running_auto: false,
            paused: false,
            speed,
            console_input: String::new(),
            console_input_error: None,
            console_focus_needed: false,
            chat_mode: saved.chat_mode,
            show_right_panel: saved.show_right_panel,
            show_variables: true,
            show_console: saved.show_console,
            show_code: right_layout == RightPanelTab::Code,
            show_turtle: right_layout == RightPanelTab::Turtle,
            right_layout,
            code_lang: saved.code_lang,
            code_line_numbers: saved.code_line_numbers,
            code_colored: saved.code_colored,
            code_spaced: saved.code_spaced,
            palettes,
            palette,
            palette_customized,
            show_theme_picker: false,
            theme_search: String::new(),
            show_theme_editor: false,
            insert_popup: None,
            context_menu: None,
            stmt_editor: None,
            show_func_manager: false,
            func_editor: None,
            show_program_info: false,
            show_about: false,
            show_help: false,
            show_mcp_info: false,
            show_update_modal: false,
            show_grader: false,
            grader_suite: TestSuite::empty(),
            grader_report: None,
            grader_new_name: String::new(),
            grader_new_inputs: String::new(),
            grader_new_expected: String::new(),
            auto_check_updates: saved.auto_check_updates,
            update_rx: None,
            available_update: None,
            update_status: format!("Versione corrente: v{CURRENT_VERSION}"),
            update_busy: false,
            file_path: None,
            dirty: false,
            status: if exam_mode {
                "MODALITÀ VERIFICA attiva (Codifica sorgente, importazione C++ e AI/MCP disabilitati)."
                    .into()
            } else {
                "Pronto · Clicca su una freccia del diagramma per inserire un'istruzione.".into()
            },
        };
        app.apply_egui_visuals(&cc.egui_ctx);
        if let Some(path) = initial_file {
            if let Err(e) = app.open_path(&path) {
                app.status = format!("Impossibile aprire il file: {e}");
            }
        } else if !exam_mode {
            if let Some(restored) = AppSettings::load_autosave() {
                let has_stmts = restored.functions.len() > 1 || restored.count_statements(0) > 0;
                if has_stmts {
                    app.program = restored;
                    if let Some(last) = saved.last_file.map(PathBuf::from) {
                        if last.exists() {
                            app.file_path = Some(last);
                        }
                    }
                    app.status = "Ultima sessione e aspetto ripristinati automaticamente.".into();
                }
            } else if let Some(last) = saved.last_file.map(PathBuf::from) {
                if last.exists() {
                    let _ = app.open_path(&last);
                }
            }
        }
        // Controllo silenzioso aggiornamenti in background all'avvio (disattivato in Modalità Verifica)
        if !exam_mode && app.auto_check_updates {
            app.start_update_check(false);
        }
        app
    }

    fn save_settings(&self) {
        let speed_idx = match self.speed {
            ExecutionSpeed::Instant => 0,
            ExecutionSpeed::Fast => 1,
            ExecutionSpeed::Normal => 2,
            ExecutionSpeed::Slow => 3,
        };
        let right_tab_idx = match self.right_layout {
            RightPanelTab::Variables => 0,
            RightPanelTab::Code => 1,
            RightPanelTab::Turtle => 2,
            RightPanelTab::Trace => 3,
        };
        let settings = AppSettings {
            theme_name: self.palette.name.clone(),
            custom_colors: self
                .palette_customized
                .then(|| CustomPaletteColors::from_palette(&self.palette)),
            zoom: self.zoom,
            speed_idx,
            chat_mode: self.chat_mode,
            show_right_panel: self.show_right_panel,
            show_console: self.show_console,
            right_tab_idx,
            code_lang: self.code_lang,
            code_line_numbers: self.code_line_numbers,
            code_colored: self.code_colored,
            code_spaced: self.code_spaced,
            auto_check_updates: self.auto_check_updates,
            last_file: self.file_path.as_ref().map(|p| p.display().to_string()),
        };
        settings.save();
    }

    fn set_exam_mode(&mut self, enabled: bool) {
        if self.exam_locked && !enabled {
            self.status =
                "Modalità Verifica bloccata da avvio con --exam: impossibile disattivarla.".into();
            return;
        }
        self.exam_mode = enabled;
        if enabled {
            self.show_code = false;
            self.show_mcp_info = false;
            if self.right_layout == RightPanelTab::Code {
                self.right_layout = RightPanelTab::Variables;
            }
            self.status =
                "MODALITÀ VERIFICA attivata (Codifica sorgente, importazione C++ e AI/MCP bloccati)."
                    .into();
        } else {
            self.status = "Modalità Verifica disattivata.".into();
        }
    }

    fn load_example(&mut self, program: Program, label: &str, open_turtle: bool) {
        self.program = program;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.current_func = 0;
        self.selected_stmt = None;
        self.stop_execution();
        if open_turtle {
            self.show_right_panel = true;
            self.show_turtle = true;
            self.right_layout = RightPanelTab::Turtle;
        }
        self.file_path = None;
        self.dirty = false;
        self.status = format!("Caricato esempio: {label}.");
    }

    fn start_update_check(&mut self, open_modal: bool) {
        if open_modal {
            self.show_update_modal = true;
        }
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_status = "Controllo nuove release su GitHub…".into();
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(UpdateMsg::Checked(updater::check_for_update()));
        });
    }

    fn start_update_install(&mut self) {
        let Some(info) = self.available_update.clone() else {
            return;
        };
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_status = format!("Download e installazione di {} in corso…", info.version);
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(UpdateMsg::Installed(updater::download_and_install(&info)));
        });
    }

    fn poll_updater(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.update_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(UpdateMsg::Checked(res)) => {
                self.update_busy = false;
                self.update_rx = None;
                match res {
                    Ok(Some(info)) => {
                        self.update_status = format!(
                            "Nuova versione disponibile: {} (installata: v{CURRENT_VERSION})",
                            info.version
                        );
                        self.status = format!("Aggiornamento {} disponibile su GitHub!", info.version);
                        self.available_update = Some(info);
                    }
                    Ok(None) => {
                        self.available_update = None;
                        self.update_status =
                            format!("FlowgoCraft è già aggiornato (v{CURRENT_VERSION}).");
                    }
                    Err(e) => {
                        self.update_status = format!("Controllo aggiornamenti non riuscito: {e}");
                    }
                }
            }
            Ok(UpdateMsg::Installed(res)) => {
                self.update_busy = false;
                self.update_rx = None;
                match res {
                    Ok(()) => {
                        self.update_status = "Aggiornamento installato! Riavvio in corso…".into();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => {
                        self.update_status = format!("Errore installazione aggiornamento: {e}");
                    }
                }
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.update_busy = false;
                self.update_rx = None;
            }
        }
    }

    fn apply_egui_visuals(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.visuals = if self.palette.is_dark() {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        style.visuals.panel_fill = self.palette.window;
        style.visuals.window_fill = self.palette.window;
        style.visuals.override_text_color = Some(self.palette.window_text);
        style.visuals.selection.bg_fill = self.palette.selected;
        style.spacing.item_spacing = Vec2::new(6.0, 5.0);
        ctx.set_style(style);
    }

    fn set_palette(&mut self, ctx: &egui::Context, p: Palette) {
        self.status = format!("Combinazione di colori: {}", p.name);
        self.palette = p;
        self.palette_customized = false;
        self.apply_egui_visuals(ctx);
        self.save_settings();
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(self.program.clone());
        if self.undo_stack.len() > 60 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.dirty = true;
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.program.clone());
            self.program = prev;
            self.current_func = self.current_func.min(self.program.functions.len().saturating_sub(1));
            self.selected_stmt = None;
            self.stop_execution();
            self.status = "Azione annullata.".into();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.program.clone());
            self.program = next;
            self.current_func = self.current_func.min(self.program.functions.len().saturating_sub(1));
            self.selected_stmt = None;
            self.stop_execution();
            self.status = "Azione ripristinata.".into();
        }
    }

    fn new_diagram(&mut self) {
        self.program = Program::new();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.current_func = 0;
        self.selected_stmt = None;
        self.file_path = None;
        self.dirty = false;
        self.stop_execution();
        AppSettings::clear_autosave();
        self.save_settings();
        self.status = "Nuovo diagramma creato (Inizio → Fine).".into();
    }

    fn open_file(&mut self) {
        let dialog = if self.exam_mode {
            rfd::FileDialog::new()
                .add_filter("Diagrammi Flowgorithm (.fprg)", &["fprg", "flow"])
                .add_filter("Tutti i file", &["*"])
        } else {
            rfd::FileDialog::new()
                .add_filter("Diagrammi Flowgorithm e C++", &["fprg", "cpp", "flow"])
                .add_filter("Flowgorithm XML (.fprg)", &["fprg"])
                .add_filter("Codice C++ (.cpp)", &["cpp"])
                .add_filter("Tutti i file", &["*"])
        };
        if let Some(path) = dialog.pick_file() {
            if let Err(e) = self.open_path(&path) {
                self.status = format!("Errore apertura: {e}");
            }
        }
    }

    fn import_cpp_file(&mut self) {
        if self.exam_mode {
            self.status = "Importazione C++ disabilitata in Modalità Verifica.".into();
            return;
        }
        let dialog = rfd::FileDialog::new()
            .add_filter("Sorgente C++ (.cpp)", &["cpp", "cc", "cxx"])
            .add_filter("Tutti i file", &["*"]);
        if let Some(path) = dialog.pick_file() {
            if let Err(e) = self.open_path(&path) {
                self.status = format!("Errore importazione C++: {e}");
            }
        }
    }

    fn open_path(&mut self, path: &Path) -> Result<(), String> {
        let text = read_text_lossy(path)?;
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_cpp = ext == "cpp" || ext == "cc" || ext == "cxx";
        if is_cpp && self.exam_mode {
            return Err("Importazione C++ disabilitata in Modalità Verifica.".into());
        }
        let prog = if is_cpp {
            import_cpp(&text)?
        } else if text.trim_start().starts_with("<?xml")
            || text.contains("<flowgorithm")
            || text.trim_start().starts_with("%PDF-")
        {
            Program::from_fprg_xml(&text)?
        } else {
            Program::from_legacy_flow(&text)?
        };
        self.program = prog;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.current_func = 0;
        self.selected_stmt = None;
        self.stop_execution();
        let fname = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if is_cpp {
            self.file_path = None;
            self.dirty = true;
            self.status = format!("Importato da C++: {fname} (pronto per l'esecuzione o il salvataggio .fprg)");
        } else {
            self.file_path = Some(path.to_path_buf());
            self.dirty = false;
            self.status = format!("Aperto: {fname}");
        }
        if !self.exam_mode {
            AppSettings::save_autosave(&self.program);
        }
        self.save_settings();
        Ok(())
    }

    fn save_file(&mut self, save_as: bool) {
        let target = if !save_as {
            self.file_path.clone()
        } else {
            None
        };
        let path = target.or_else(|| {
            let default_name = self
                .file_path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "diagramma.fprg".into());
            rfd::FileDialog::new()
                .add_filter("Flowgorithm XML (.fprg)", &["fprg"])
                .set_file_name(&default_name)
                .save_file()
        });
        if let Some(mut p) = path {
            if p.extension().is_none() {
                p.set_extension("fprg");
            }
            let xml = self.program.to_fprg_xml();
            match fs::write(&p, xml) {
                Ok(()) => {
                    self.file_path = Some(p.clone());
                    self.dirty = false;
                    if !self.exam_mode {
                        AppSettings::save_autosave(&self.program);
                    }
                    self.save_settings();
                    self.status = format!(
                        "Salvato: {}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    );
                }
                Err(e) => self.status = format!("Impossibile salvare: {e}"),
            }
        }
    }

    fn export_svg(&mut self) {
        let func = &self.program.functions[self.current_func];
        let default_name = format!("{}.svg", func.name);
        if let Some(mut path) = rfd::FileDialog::new()
            .add_filter("Immagine vettoriale SVG", &["svg"])
            .set_file_name(&default_name)
            .save_file()
        {
            if path.extension().is_none() {
                path.set_extension("svg");
            }
            let svg = export_function_svg(func, &self.palette, false);
            match fs::write(&path, svg) {
                Ok(()) => {
                    self.status = format!(
                        "Esportato SVG: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    );
                }
                Err(e) => self.status = format!("Errore esportazione SVG: {e}"),
            }
        }
    }

    fn export_html_report(&mut self) {
        let func = &self.program.functions[self.current_func];
        let title = if self.program.metadata.name.trim().is_empty() {
            func.name.clone()
        } else {
            self.program.metadata.name.clone()
        };
        let default_name = format!("{}_scheda.html", func.name);
        if let Some(mut path) = rfd::FileDialog::new()
            .add_filter("Scheda stampabile HTML (PDF / PNG)", &["html"])
            .set_file_name(&default_name)
            .save_file()
        {
            if path.extension().is_none() {
                path.set_extension("html");
            }
            let svg = export_function_svg(func, &self.palette, false);
            let esc = |s: &str| {
                s.replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;")
                    .replace('"', "&quot;")
            };
            let mut trace_html = String::new();
            let mut console_html = String::new();
            if let Some(interp) = &self.interp {
                if !interp.trace_log.is_empty() {
                    let mut var_cols: Vec<String> = Vec::new();
                    for row in &interp.trace_log {
                        for (n, _) in &row.vars {
                            if !var_cols.iter().any(|c| c.eq_ignore_ascii_case(n)) {
                                var_cols.push(n.clone());
                            }
                        }
                    }
                    trace_html.push_str("<h2>Tabella di Traccia</h2><table><thead><tr><th>Passo</th><th>Istruzione</th>");
                    for col in &var_cols {
                        trace_html.push_str(&format!("<th>{}</th>", esc(col)));
                    }
                    trace_html.push_str("<th>Output</th></tr></thead><tbody>");
                    for row in &interp.trace_log {
                        trace_html.push_str(&format!(
                            "<tr><td>{}</td><td><code>{}</code></td>",
                            row.step,
                            esc(&row.stmt_text)
                        ));
                        for col in &var_cols {
                            let v = row
                                .vars
                                .iter()
                                .find(|(n, _)| n.eq_ignore_ascii_case(col))
                                .map(|(_, v)| v.as_str())
                                .unwrap_or("");
                            trace_html.push_str(&format!("<td>{}</td>", esc(v)));
                        }
                        trace_html.push_str(&format!("<td>{}</td></tr>", esc(&row.output)));
                    }
                    trace_html.push_str("</tbody></table>");
                }
                if !interp.console.is_empty() {
                    console_html.push_str("<h2>Output Console</h2><pre>");
                    for c in &interp.console {
                        console_html.push_str(&esc(&c.text));
                        console_html.push('\n');
                    }
                    console_html.push_str("</pre>");
                }
            }
            let html = format!(
                r#"<!DOCTYPE html>
<html lang="it">
<head>
<meta charset="utf-8"/>
<title>{title_esc} — FlowgoCraft</title>
<style>
  body {{ font-family: system-ui, -apple-system, sans-serif; max-width: 1000px; margin: 24px auto; padding: 0 20px; color: #1f2328; }}
  .toolbar {{ display: flex; gap: 10px; align-items: center; padding: 12px 16px; background: #f6f8fa; border: 1px solid #d0d7de; border-radius: 8px; margin-bottom: 20px; }}
  .toolbar button {{ background: #ce422b; color: #fff; border: none; border-radius: 6px; padding: 8px 14px; font-weight: 600; cursor: pointer; }}
  .toolbar button.sec {{ background: #24292f; }}
  .diagram {{ text-align: center; border: 1px solid #e1e4e8; border-radius: 8px; padding: 16px; background: #fff; overflow-x: auto; }}
  .diagram svg {{ max-width: 100%; height: auto; }}
  table {{ width: 100%; border-collapse: collapse; margin-top: 10px; font-size: 13px; }}
  th, td {{ border: 1px solid #d0d7de; padding: 5px 8px; text-align: left; }}
  th {{ background: #f6f8fa; }}
  pre {{ background: #f6f8fa; border: 1px solid #d0d7de; border-radius: 6px; padding: 12px; overflow-x: auto; }}
  @media print {{ .toolbar {{ display: none; }} body {{ margin: 0; max-width: none; }} }}
</style>
</head>
<body>
<div class="toolbar">
  <strong>FlowgoCraft v{ver}</strong>
  <button onclick="window.print()">Stampa / Salva PDF</button>
  <button class="sec" onclick="downloadPng()">Scarica Diagramma PNG (2x HD)</button>
</div>
<h1>{title_esc}</h1>
<div class="diagram" id="diagram">{svg}</div>
{console_html}
{trace_html}
<script>
function downloadPng() {{
  const svg = document.querySelector('#diagram svg');
  if (!svg) return;
  const data = new XMLSerializer().serializeToString(svg);
  const blob = new Blob([data], {{ type: 'image/svg+xml;charset=utf-8' }});
  const url = URL.createObjectURL(blob);
  const img = new Image();
  img.onload = () => {{
    const scale = 2;
    const canvas = document.createElement('canvas');
    canvas.width = img.width * scale;
    canvas.height = img.height * scale;
    const ctx = canvas.getContext('2d');
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.scale(scale, scale);
    ctx.drawImage(img, 0, 0);
    URL.revokeObjectURL(url);
    const a = document.createElement('a');
    a.download = '{fname_esc}.png';
    a.href = canvas.toDataURL('image/png');
    a.click();
  }};
  img.src = url;
}}
</script>
</body>
</html>"#,
                title_esc = esc(&title),
                fname_esc = esc(&func.name),
                ver = CURRENT_VERSION,
                svg = svg,
                console_html = console_html,
                trace_html = trace_html
            );
            match fs::write(&path, html) {
                Ok(()) => {
                    self.status = format!(
                        "Esportata scheda HTML/PDF/PNG: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    );
                }
                Err(e) => self.status = format!("Errore esportazione scheda: {e}"),
            }
        }
    }

    fn export_trace_csv(&mut self) {
        let Some(interp) = &self.interp else {
            self.status = "Esegui prima il diagramma per generare la Tabella di Traccia.".into();
            return;
        };
        let csv = interp.trace_to_csv();
        let default_name = format!("{}_traccia.csv", self.program.functions[self.current_func].name);
        if let Some(mut path) = rfd::FileDialog::new()
            .add_filter("Tabella di Traccia CSV", &["csv"])
            .set_file_name(&default_name)
            .save_file()
        {
            if path.extension().is_none() {
                path.set_extension("csv");
            }
            match fs::write(&path, csv) {
                Ok(()) => {
                    self.status = format!(
                        "Esportata Tabella di Traccia CSV: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    );
                }
                Err(e) => self.status = format!("Errore esportazione CSV: {e}"),
            }
        }
    }

    fn import_schemes_dialog(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Schemi colori Flowgorithm", &["zip", "fclr"])
            .pick_file()
        {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "fclr" {
                match fs::read_to_string(&path).and_then(|txt| {
                    let name = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    Palette::from_fclr(&txt, &name, "Importati")
                        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
                }) {
                    Ok(pal) => {
                        self.palettes.push(pal.clone());
                        self.set_palette(ctx, pal);
                    }
                    Err(e) => self.status = format!("Errore lettura .fclr: {e}"),
                }
            } else {
                match fs::read(&path).and_then(|bytes| {
                    parse_schemes_from_zip_bytes(&bytes)
                        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
                }) {
                    Ok(mut schemes) => {
                        let n = schemes.len();
                        self.palettes.append(&mut schemes);
                        self.status = format!("Importati {n} schemi colori.");
                    }
                    Err(e) => self.status = format!("Errore importazione ZIP: {e}"),
                }
            }
        }
    }

    // =========================================================================
    // Controllo esecuzione
    // =========================================================================

    fn start_or_resume_run(&mut self) {
        self.show_right_panel = true;
        self.show_console = true;
        if self.interp.is_none() || self.interp.as_ref().is_some_and(|i| i.finished) {
            self.interp = Some(Interpreter::start(&self.program));
            self.console_input.clear();
            self.console_input_error = None;
        }
        self.paused = false;
        self.running_auto = true;
        self.status = "Esecuzione in corso…".into();
        self.advance_single_step();
    }

    fn step_once(&mut self) {
        self.show_right_panel = true;
        self.show_console = true;
        self.running_auto = false;
        self.paused = false;
        if self.interp.is_none() || self.interp.as_ref().is_some_and(|i| i.finished) {
            self.interp = Some(Interpreter::start(&self.program));
            self.console_input.clear();
            self.console_input_error = None;
        }
        self.advance_single_step();
    }

    fn pause_execution(&mut self) {
        if self.interp.is_some() {
            self.running_auto = false;
            self.paused = true;
            self.status = "Esecuzione in pausa.".into();
        }
    }

    fn stop_execution(&mut self) {
        self.interp = None;
        self.running_auto = false;
        self.paused = false;
        self.console_input.clear();
        self.console_input_error = None;
        self.status = "Esecuzione fermata.".into();
    }

    fn advance_single_step(&mut self) {
        let Some(interp) = self.interp.as_mut() else {
            return;
        };
        let res = interp.step(&self.program);
        self.current_func = interp
            .current_func_idx
            .min(self.program.functions.len().saturating_sub(1));
        if interp.turtle.used && !self.show_turtle {
            self.show_turtle = true;
            self.right_layout = RightPanelTab::Turtle;
        }
        match res {
            StepResult::Continue => {
                self.status = format!("Passo {} · Esecuzione…", interp.steps);
            }
            StepResult::WaitingInput => {
                self.console_focus_needed = true;
                if let Some(req) = &interp.pending_input {
                    self.status = format!(
                        "In attesa di input per '{}' ({})…",
                        req.var_name,
                        req.var_type.label_it()
                    );
                }
            }
            StepResult::BreakpointHit(_) => {
                self.running_auto = false;
                self.paused = true;
                self.status = "Punto di arresto raggiunto. Premi Passo o Esegui per continuare.".into();
            }
            StepResult::Finished => {
                self.running_auto = false;
                self.paused = false;
                self.status = format!("Esecuzione terminata in {} passaggi.", interp.steps);
            }
            StepResult::Error(msg) => {
                self.running_auto = false;
                self.paused = false;
                self.status = format!("Errore: {msg}");
            }
        }
    }

    fn submit_console_input(&mut self) {
        let raw = self.console_input.clone();
        let res = self
            .interp
            .as_mut()
            .map(|i| i.submit_input(&raw))
            .unwrap_or(Ok(()));
        match res {
            Ok(()) => {
                self.console_input.clear();
                self.console_input_error = None;
                if self.running_auto {
                    self.advance_single_step();
                } else {
                    self.status = "Valore registrato. Premi Passo (F10) o Esegui.".into();
                }
            }
            Err(e) => {
                self.console_input_error = Some(e);
            }
        }
    }

    // =========================================================================
    // Modifica istruzioni
    // =========================================================================

    fn insert_new_stmt(&mut self, loc: &InsertLocation, kind: StmtKind, open_editor: bool) {
        self.push_undo();
        let id = self.program.alloc_id();
        let stmt = Statement::new(id, kind);
        self.program.insert_at(self.current_func, loc, stmt);
        self.selected_stmt = Some(id);
        self.stop_execution();
        if !self.exam_mode {
            AppSettings::save_autosave(&self.program);
        }
        self.status = "Istruzione inserita. Fai doppio clic per modificarla.".into();
        if open_editor {
            self.open_stmt_editor(id);
        }
    }

    fn open_stmt_editor(&mut self, id: usize) {
        if let Some(stmt) = self.program.find_stmt(self.current_func, id).cloned() {
            if matches!(stmt.kind, StmtKind::TurtleHome) {
                return;
            }
            let names_text = match &stmt.kind {
                StmtKind::Declare { names, .. } => names.join(", "),
                _ => String::new(),
            };
            self.stmt_editor = Some(StmtEditor {
                stmt_id: id,
                kind: stmt.kind,
                names_text,
                error: None,
            });
        }
    }

    fn cut_selected(&mut self) {
        if let Some(id) = self.selected_stmt {
            self.push_undo();
            if let Some(removed) = self.program.remove_stmt(self.current_func, id) {
                self.clipboard = Some(removed);
                self.selected_stmt = None;
                self.stop_execution();
                self.status = "Istruzione tagliata negli appunti.".into();
            }
        }
    }

    fn copy_selected(&mut self) {
        if let Some(id) = self.selected_stmt {
            if let Some(stmt) = self.program.find_stmt(self.current_func, id).cloned() {
                self.clipboard = Some(stmt);
                self.status = "Istruzione copiata negli appunti.".into();
            }
        }
    }

    fn delete_selected(&mut self) {
        if let Some(id) = self.selected_stmt {
            self.push_undo();
            if self.program.remove_stmt(self.current_func, id).is_some() {
                self.selected_stmt = None;
                self.stop_execution();
                self.status = "Istruzione eliminata.".into();
            }
        }
    }

    fn paste_at(&mut self, loc: &InsertLocation) {
        if let Some(mut stmt) = self.clipboard.clone() {
            self.push_undo();
            self.program.reassign_ids(&mut stmt);
            let id = stmt.id;
            self.program.insert_at(self.current_func, loc, stmt);
            self.selected_stmt = Some(id);
            self.stop_execution();
            self.status = "Istruzione incollata.".into();
        }
    }

    // =========================================================================
    // Rendering barra dei menu e toolbar vettoriale
    // =========================================================================

    fn render_top_chrome(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("fg_menubar")
            .frame(
                egui::Frame::new()
                    .fill(self.palette.window)
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
                // Riga 1: Barra del menù classica Flowgorithm
                ui.horizontal(|ui| {
                    ui.menu_button("File", |ui| {
                        if ui.button("Nuovo (Ctrl+N)").clicked() {
                            self.new_diagram();
                            ui.close();
                        }
                        if ui.button("Apri… (Ctrl+O)").clicked() {
                            self.open_file();
                            ui.close();
                        }
                        if !self.exam_mode {
                            if ui.button("Importa codice C++ (.cpp)…").clicked() {
                                self.import_cpp_file();
                                ui.close();
                            }
                            ui.menu_button("Esempi pronti", |ui| {
                                if ui.button("Pari o Dispari (Se / Else)").clicked() {
                                    self.load_example(
                                        Program::example_even_odd(),
                                        "Pari o Dispari",
                                        false,
                                    );
                                    ui.close();
                                }
                                if ui.button("Somma dei primi N numeri (Ciclo Per)").clicked() {
                                    self.load_example(
                                        Program::example_sum_loop(),
                                        "Somma dei primi N numeri",
                                        false,
                                    );
                                    ui.close();
                                }
                                if ui.button("Massimo di N numeri (Per + Se)").clicked() {
                                    self.load_example(
                                        Program::example_max_of_n(),
                                        "Massimo di N numeri",
                                        false,
                                    );
                                    ui.close();
                                }
                                if ui.button("Media voti con Array 1D").clicked() {
                                    self.load_example(
                                        Program::example_array_average(),
                                        "Media voti (Array 1D)",
                                        false,
                                    );
                                    ui.close();
                                }
                                if ui.button("Matrice 2D (Diagonale 3×3)").clicked() {
                                    self.load_example(
                                        Program::example_matrix_2d(),
                                        "Matrice 2D (Diagonale 3×3)",
                                        false,
                                    );
                                    ui.close();
                                }
                                if ui.button("Stella con Grafica Tartaruga").clicked() {
                                    self.load_example(
                                        Program::example_turtle_star(),
                                        "Stella Tartaruga",
                                        true,
                                    );
                                    ui.close();
                                }
                            });
                        }
                        ui.separator();
                        if ui.button("Salva (Ctrl+S)").clicked() {
                            self.save_file(false);
                            ui.close();
                        }
                        if ui.button("Salva come…").clicked() {
                            self.save_file(true);
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Esporta immagine SVG…").clicked() {
                            self.export_svg();
                            ui.close();
                        }
                        if ui.button("Esporta scheda stampabile (.html / PDF / PNG)…").clicked() {
                            self.export_html_report();
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Esci").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });

                    ui.menu_button("Modifica", |ui| {
                        if ui
                            .add_enabled(!self.undo_stack.is_empty(), egui::Button::new("Annulla Azione (Ctrl+Z)"))
                            .clicked()
                        {
                            self.undo();
                            ui.close();
                        }
                        if ui
                            .add_enabled(!self.redo_stack.is_empty(), egui::Button::new("Ripristina Azione (Ctrl+Y)"))
                            .clicked()
                        {
                            self.redo();
                            ui.close();
                        }
                        ui.separator();
                        let has_sel = self.selected_stmt.is_some();
                        if ui
                            .add_enabled(has_sel, egui::Button::new("Taglia (Ctrl+X)"))
                            .clicked()
                        {
                            self.cut_selected();
                            ui.close();
                        }
                        if ui
                            .add_enabled(has_sel, egui::Button::new("Copia (Ctrl+C)"))
                            .clicked()
                        {
                            self.copy_selected();
                            ui.close();
                        }
                        if ui
                            .add_enabled(has_sel, egui::Button::new("Cancella (Canc)"))
                            .clicked()
                        {
                            self.delete_selected();
                            ui.close();
                        }
                    });

                    ui.menu_button("Programma", |ui| {
                        if ui.button("Esegui (F5)").clicked() {
                            self.start_or_resume_run();
                            ui.close();
                        }
                        if ui.button("Passo successivo (F10)").clicked() {
                            self.step_once();
                            ui.close();
                        }
                        if ui.button("Pausa").clicked() {
                            self.pause_execution();
                            ui.close();
                        }
                        if ui.button("Ferma").clicked() {
                            self.stop_execution();
                            ui.close();
                        }
                        ui.separator();
                        ui.menu_button("Velocità di esecuzione", |ui| {
                            for sp in [
                                ExecutionSpeed::Instant,
                                ExecutionSpeed::Fast,
                                ExecutionSpeed::Normal,
                                ExecutionSpeed::Slow,
                            ] {
                                if ui.selectable_label(self.speed == sp, sp.label()).clicked() {
                                    self.speed = sp;
                                    ui.close();
                                }
                            }
                        });
                        if ui.button("Rimuovi tutti i punti di arresto").clicked() {
                            let n = self.program.remove_all_breakpoints();
                            self.status = format!("Rimossi {n} punti di arresto.");
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Nuova funzione…").clicked() {
                            self.open_new_function_editor();
                            ui.close();
                        }
                        if ui.button("Gestione funzioni utente…").clicked() {
                            self.show_func_manager = true;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Informazioni programma… (F4)").clicked() {
                            self.show_program_info = true;
                            ui.close();
                        }
                        if ui.button("Test automatici (Auto-Grader)…").clicked() {
                            self.show_grader = true;
                            ui.close();
                        }
                    });

                    ui.menu_button("Aspetto", |ui| {
                        if ui.button("Aumenta ingrandimento (Ctrl++)").clicked() {
                            self.zoom = (self.zoom + 0.15).min(2.0);
                            ui.close();
                        }
                        if ui.button("Diminuisci ingrandimento (Ctrl+-)").clicked() {
                            self.zoom = (self.zoom - 0.15).max(0.5);
                            ui.close();
                        }
                        if ui.button("Reimposta zoom (100%)").clicked() {
                            self.zoom = 1.0;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Scegli combinazione di colori… (127+ temi)").clicked() {
                            self.show_theme_picker = true;
                            ui.close();
                        }
                        if ui.button("Modifica schema colori corrente…").clicked() {
                            self.show_theme_editor = true;
                            ui.close();
                        }
                        if ui.button("Importa schemi (.zip / .fclr)…").clicked() {
                            self.import_schemes_dialog(ctx);
                            ui.close();
                        }
                    });

                    ui.menu_button("Strumenti", |ui| {
                        ui.menu_button("Disposizione finestre", |ui| {
                            if ui.button("Solo Diagramma").clicked() {
                                self.show_right_panel = false;
                                ui.close();
                            }
                            if ui.button("Variabili e Console (Classica)").clicked() {
                                self.show_right_panel = true;
                                self.show_variables = true;
                                self.show_console = true;
                                self.right_layout = RightPanelTab::Variables;
                                ui.close();
                            }
                            if !self.exam_mode
                                && ui.button("Codifica Sorgente e Console").clicked()
                            {
                                self.show_right_panel = true;
                                self.show_code = true;
                                self.show_console = true;
                                self.right_layout = RightPanelTab::Code;
                                ui.close();
                            }
                            if ui.button("Grafica Tartaruga e Console").clicked() {
                                self.show_right_panel = true;
                                self.show_turtle = true;
                                self.show_console = true;
                                self.right_layout = RightPanelTab::Turtle;
                                ui.close();
                            }
                        });
                        ui.separator();
                        if ui.checkbox(&mut self.show_variables, "Finestra Variabili").clicked()
                            && self.show_variables
                        {
                            self.show_right_panel = true;
                            self.right_layout = RightPanelTab::Variables;
                        }
                        if ui
                            .checkbox(&mut self.show_console, "Finestra Esecuzione (Console)")
                            .clicked()
                            && self.show_console
                        {
                            self.show_right_panel = true;
                        }
                        if !self.exam_mode
                            && ui.checkbox(&mut self.show_code, "Finestra Codifica").clicked()
                            && self.show_code
                        {
                            self.show_right_panel = true;
                            self.right_layout = RightPanelTab::Code;
                        }
                        if ui
                            .checkbox(&mut self.show_turtle, "Finestra Grafica Tartaruga")
                            .clicked()
                            && self.show_turtle
                        {
                            self.show_right_panel = true;
                            self.right_layout = RightPanelTab::Turtle;
                        }
                        ui.separator();
                        let mut exam_checked = self.exam_mode;
                        let exam_resp = ui.add_enabled(
                            !self.exam_locked,
                            egui::Checkbox::new(
                                &mut exam_checked,
                                "Modalità Verifica (blocca Codifica / C++ / AI)",
                            ),
                        );
                        if self.exam_locked {
                            exam_resp.on_disabled_hover_text(
                                "Avviata con --exam: disattivabile solo riavviando normalmente.",
                            );
                        } else if exam_resp.clicked() {
                            self.set_exam_mode(exam_checked);
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .button("Esporta immagine in formato vettoriale (.svg)…")
                            .clicked()
                        {
                            self.export_svg();
                            ui.close();
                        }
                    });

                    ui.menu_button("Aiuto", |ui| {
                        if ui.button("Guida rapida e scorciatoie").clicked() {
                            self.show_help = true;
                            ui.close();
                        }
                        if !self.exam_mode && ui.button("Verifica aggiornamenti…").clicked() {
                            self.start_update_check(true);
                            ui.close();
                        }
                        if ui.button("Informazioni su FlowgoCraft").clicked() {
                            self.show_about = true;
                            ui.close();
                        }
                        if !self.exam_mode {
                            ui.separator();
                            if ui.button("Integrazione AI (Server MCP)…").clicked() {
                                self.show_mcp_info = true;
                                ui.close();
                            }
                        }
                    });

                    // Sezione dedicata Aggiornamenti collegata a GitHub (nascosta in Modalità Verifica)
                    if !self.exam_mode {
                        let update_btn_text = if let Some(info) = &self.available_update {
                            egui::RichText::new(format!("Aggiornamenti (● {})", info.version))
                                .strong()
                                .color(Color32::from_rgb(28, 138, 72))
                        } else {
                            egui::RichText::new("Aggiornamenti")
                        };
                        if ui.button(update_btn_text).clicked() {
                            self.show_update_modal = true;
                        }
                    }
                });

                ui.separator();

                // Riga 2: Barra degli strumenti standard con icone vettoriali fedeli
                ui.horizontal(|ui| {
                    if icon_button(ui, "Apri diagramma (Ctrl+O)", false, draw_icon_open).clicked() {
                        self.open_file();
                    }
                    if icon_button(ui, "Salva diagramma (Ctrl+S)", false, draw_icon_save).clicked() {
                        self.save_file(false);
                    }
                    ui.separator();

                    let is_running = self.running_auto;
                    let has_interp = self.interp.is_some()
                        && !self.interp.as_ref().is_some_and(|i| i.finished);
                    if icon_button(ui, "Esegui (F5)", is_running, draw_icon_run).clicked() {
                        self.start_or_resume_run();
                    }
                    if icon_button(ui, "Passo successivo (F10)", false, draw_icon_step).clicked() {
                        self.step_once();
                    }
                    if icon_button(ui, "Pausa", self.paused, |p, r| {
                        draw_icon_pause(p, r, has_interp)
                    })
                    .clicked()
                    {
                        self.pause_execution();
                    }
                    if icon_button(ui, "Ferma esecuzione", false, |p, r| {
                        draw_icon_stop(p, r, has_interp)
                    })
                    .clicked()
                    {
                        self.stop_execution();
                    }
                    ui.separator();

                    // Selettore velocità
                    egui::ComboBox::from_id_salt("tb_speed")
                        .selected_text(self.speed.label())
                        .width(86.0)
                        .show_ui(ui, |ui| {
                            for sp in [
                                ExecutionSpeed::Instant,
                                ExecutionSpeed::Fast,
                                ExecutionSpeed::Normal,
                                ExecutionSpeed::Slow,
                            ] {
                                ui.selectable_value(&mut self.speed, sp, sp.label());
                            }
                        });
                    ui.separator();

                    // Selettore funzione (Main / Funzioni utente)
                    let cur_name = self
                        .program
                        .functions
                        .get(self.current_func)
                        .map(|f| {
                            if f.name.eq_ignore_ascii_case("Main") {
                                "Inizio".to_string()
                            } else {
                                f.name.clone()
                            }
                        })
                        .unwrap_or_else(|| "Inizio".into());
                    egui::ComboBox::from_id_salt("tb_func")
                        .selected_text(cur_name)
                        .width(105.0)
                        .show_ui(ui, |ui| {
                            for (idx, f) in self.program.functions.iter().enumerate() {
                                let lbl = if f.name.eq_ignore_ascii_case("Main") {
                                    "Inizio".to_string()
                                } else {
                                    f.name.clone()
                                };
                                ui.selectable_value(&mut self.current_func, idx, lbl);
                            }
                        });
                    if icon_button(ui, "Gestione funzioni utente", self.show_func_manager, draw_icon_funcs)
                        .clicked()
                    {
                        self.show_func_manager = !self.show_func_manager;
                    }
                    ui.separator();

                    // Zoom
                    if icon_button(ui, "Aumenta ingrandimento", false, draw_icon_zoom_in).clicked() {
                        self.zoom = (self.zoom + 0.15).min(2.0);
                    }
                    if icon_button(ui, "Diminuisci ingrandimento", false, draw_icon_zoom_out).clicked() {
                        self.zoom = (self.zoom - 0.15).max(0.5);
                    }
                    ui.separator();

                    // Toggle pannelli (Variabili, Console, Codifica, Tartaruga)
                    if icon_button(
                        ui,
                        "Finestra Variabili + Console",
                        self.show_right_panel && self.right_layout == RightPanelTab::Variables,
                        draw_icon_vars,
                    )
                    .clicked()
                    {
                        if self.show_right_panel
                            && self.right_layout == RightPanelTab::Variables
                        {
                            self.show_right_panel = false;
                        } else {
                            self.show_right_panel = true;
                            self.show_variables = true;
                            self.show_console = true;
                            self.right_layout = RightPanelTab::Variables;
                        }
                    }
                    if !self.exam_mode
                        && icon_button(
                            ui,
                            "Finestra Codifica Sorgente",
                            self.show_right_panel && self.right_layout == RightPanelTab::Code,
                            draw_icon_code,
                        )
                        .clicked()
                    {
                        if self.show_right_panel
                            && self.right_layout == RightPanelTab::Code
                        {
                            self.show_right_panel = false;
                        } else {
                            self.show_right_panel = true;
                            self.show_code = true;
                            self.show_console = true;
                            self.right_layout = RightPanelTab::Code;
                        }
                    }
                    if icon_button(
                        ui,
                        "Finestra Grafica Tartaruga",
                        self.show_right_panel && self.right_layout == RightPanelTab::Turtle,
                        draw_icon_turtle,
                    )
                    .clicked()
                    {
                        if self.show_right_panel
                            && self.right_layout == RightPanelTab::Turtle
                        {
                            self.show_right_panel = false;
                        } else {
                            self.show_right_panel = true;
                            self.show_turtle = true;
                            self.show_console = true;
                            self.right_layout = RightPanelTab::Turtle;
                        }
                    }
                    ui.separator();

                    // Ruota colori (Schemi colori)
                    if icon_button(
                        ui,
                        "Scegli combinazione di colori (127+ schemi)",
                        self.show_theme_picker,
                        draw_icon_palette,
                    )
                    .clicked()
                    {
                        self.show_theme_picker = !self.show_theme_picker;
                    }

                    // Titolo file e badge Modalità Verifica a destra
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.exam_mode {
                            egui::Frame::new()
                                .fill(Color32::from_rgb(190, 45, 45))
                                .corner_radius(4.0)
                                .inner_margin(egui::Margin::symmetric(8, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new("MODALITÀ VERIFICA")
                                            .small()
                                            .strong()
                                            .color(Color32::WHITE),
                                    );
                                });
                            ui.add_space(6.0);
                        }
                        if self.dirty {
                            ui.label(egui::RichText::new("●").color(Color32::from_rgb(230, 140, 35)));
                        }
                        let doc_name = self
                            .file_path
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "Senza nome.fprg".into());
                        ui.label(egui::RichText::new(doc_name).small().weak());
                    });
                });
            });
    }

    fn render_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("fg_statusbar")
            .frame(
                egui::Frame::new()
                    .fill(self.palette.window)
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&self.status).small());
                    if !self.exam_mode {
                        if let Some(info) = self.available_update.clone() {
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(format!(
                                            "⬆ Aggiorna a {}",
                                            info.version
                                        ))
                                        .small()
                                        .strong()
                                        .color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(35, 145, 85)),
                                )
                                .clicked()
                            {
                                self.show_update_modal = true;
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Badge lingua "IT" come in picture-3.jpg
                        egui::Frame::new()
                            .fill(Color32::from_rgb(45, 110, 195))
                            .corner_radius(3.0)
                            .inner_margin(egui::Margin::symmetric(6, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("IT")
                                        .small()
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                            });
                        ui.separator();
                        ui.label(
                            egui::RichText::new(format!("Zoom: {:.0}%", self.zoom * 100.0)).small(),
                        );
                        ui.separator();
                        ui.label(
                            egui::RichText::new(format!(
                                "{} istruzioni",
                                self.program.count_statements(self.current_func)
                            ))
                            .small(),
                        );
                    });
                });
            });
    }

    // =========================================================================
    // Pannello Destro (Variabili / Codifica / Tartaruga + Console)
    // =========================================================================

    fn render_right_panel(&mut self, ctx: &egui::Context) {
        if !self.show_right_panel {
            return;
        }
        egui::SidePanel::right("fg_right_panel")
            .resizable(true)
            .default_width(430.0)
            .width_range(310.0..=700.0)
            .frame(
                egui::Frame::new()
                    .fill(self.palette.window)
                    .inner_margin(egui::Margin::same(6)),
            )
            .show(ctx, |ui| {
                // Selettore rapido del pannello superiore
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.right_layout,
                        RightPanelTab::Variables,
                        "Variabili",
                    );
                    ui.selectable_value(
                        &mut self.right_layout,
                        RightPanelTab::Trace,
                        "Traccia",
                    );
                    if !self.exam_mode {
                        ui.selectable_value(
                            &mut self.right_layout,
                            RightPanelTab::Code,
                            "Codifica",
                        );
                    }
                    ui.selectable_value(
                        &mut self.right_layout,
                        RightPanelTab::Turtle,
                        "Tartaruga",
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕").on_hover_text("Chiudi pannello").clicked() {
                            self.show_right_panel = false;
                        }
                    });
                });
                ui.separator();

                let total_h = ui.available_height();
                let top_h = if self.show_console {
                    (total_h * 0.50).max(180.0)
                } else {
                    total_h
                };

                egui::Frame::new()
                    .fill(self.palette.page)
                    .stroke(Stroke::new(1.0_f32, self.palette.page_border))
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_min_height(top_h);
                        ui.set_max_height(top_h);
                        match self.right_layout {
                            RightPanelTab::Variables => self.render_variable_watch(ui),
                            RightPanelTab::Trace => self.render_trace_table(ui),
                            RightPanelTab::Code if !self.exam_mode => {
                                self.render_source_code_viewer(ui)
                            }
                            RightPanelTab::Code => self.render_variable_watch(ui),
                            RightPanelTab::Turtle => self.render_turtle_viewer(ui),
                        }
                    });

                if self.show_console {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(self.palette.page)
                        .stroke(Stroke::new(1.0_f32, self.palette.page_border))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            self.render_console_panel(ui);
                        });
                }
            });
    }

    /// Finestra Variabili autentica a schede colorate (feature-variable-watch.png / picture-4.png).
    fn render_variable_watch(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Variabili").strong().color(self.palette.page_text));
            if let Some(interp) = &self.interp {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("Passi: {}", interp.steps))
                            .small()
                            .color(self.palette.page_text),
                    );
                });
            }
        });
        ui.separator();

        egui::ScrollArea::vertical()
            .id_salt("var_watch_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let Some(interp) = &self.interp else {
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new("Avvia l'esecuzione (Esegui o Passo F10) per osservare le variabili in memoria.")
                            .small()
                            .color(Color32::GRAY),
                    );
                    return;
                };

                for frame in interp.call_stack.iter().rev() {
                    // Intestazione funzione azzurra (come in picture-4.png!)
                    let fname = if frame.func_name.eq_ignore_ascii_case("Main") {
                        "Inizio (Main)".to_string()
                    } else {
                        frame.func_name.clone()
                    };
                    egui::Frame::new()
                        .fill(Color32::from_rgb(179, 217, 255))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(80, 120, 175)))
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new(fname)
                                        .strong()
                                        .color(Color32::BLACK),
                                );
                            });
                        });
                    ui.add_space(8.0);

                    if frame.var_order.is_empty() {
                        ui.label(
                            egui::RichText::new("Nessuna variabile dichiarata.")
                                .small()
                                .color(Color32::GRAY),
                        );
                    } else {
                        for key in &frame.var_order {
                            if let Some(entry) = frame.vars.get(key) {
                                let header_col = match entry.var_type {
                                    VarType::Integer => self.palette.integer,
                                    VarType::Real => self.palette.real,
                                    VarType::String => self.palette.string,
                                    VarType::Boolean => self.palette.boolean,
                                };
                                let border_col = mix_color(header_col, Color32::BLACK, 0.35);
                                egui::Frame::new()
                                    .fill(Color32::WHITE)
                                    .stroke(Stroke::new(1.2_f32, border_col))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        // Header colorato con nome variabile centrato
                                        egui::Frame::new()
                                            .fill(header_col)
                                            .inner_margin(egui::Margin::symmetric(8, 4))
                                            .show(ui, |ui| {
                                                ui.set_min_width(ui.available_width());
                                                ui.vertical_centered(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(&entry.display_name)
                                                            .strong()
                                                            .color(Color32::WHITE),
                                                    );
                                                });
                                            });
                                        // Corpo bianco con valore o elementi array
                                        egui::Frame::new()
                                            .fill(Color32::WHITE)
                                            .inner_margin(egui::Margin::symmetric(8, 5))
                                            .show(ui, |ui| {
                                                ui.set_min_width(ui.available_width());
                                                let var_key = entry.display_name.to_ascii_lowercase();
                                                let last_wr = interp.last_written.as_ref();
                                                let hl_bg = Color32::from_rgb(255, 232, 138);
                                                match &entry.value {
                                                    Value::Array(_, items) => {
                                                        for (idx, item) in items.iter().enumerate() {
                                                            let is_hl = matches!(
                                                                last_wr,
                                                                Some((k, TargetIndex::Array1D(i))) if k == &var_key && *i == idx
                                                            );
                                                            ui.horizontal(|ui| {
                                                                ui.label(
                                                                    egui::RichText::new(format!("[{idx}]"))
                                                                        .monospace()
                                                                        .color(Color32::GRAY),
                                                                );
                                                                let mut rt = egui::RichText::new(item.display_string())
                                                                    .color(Color32::BLACK);
                                                                if is_hl {
                                                                    rt = rt.strong().background_color(hl_bg);
                                                                }
                                                                ui.label(rt);
                                                            });
                                                        }
                                                    }
                                                    Value::Matrix(_, grid) => {
                                                        let rows = grid.len();
                                                        let cols = grid.first().map_or(0, Vec::len);
                                                        ui.label(
                                                            egui::RichText::new(format!("Matrice {rows}×{cols}"))
                                                                .small()
                                                                .weak(),
                                                        );
                                                        egui::ScrollArea::horizontal()
                                                            .id_salt(format!("mat_scroll_{}", entry.display_name))
                                                            .show(ui, |ui| {
                                                                egui::Grid::new(format!("mat_grid_{}", entry.display_name))
                                                                    .striped(true)
                                                                    .spacing([6.0, 3.0])
                                                                    .show(ui, |ui| {
                                                                        // Intestazione colonne
                                                                        ui.label(egui::RichText::new("r\\c").monospace().small().color(Color32::GRAY));
                                                                        for c in 0..cols {
                                                                            ui.label(
                                                                                egui::RichText::new(format!("[{c}]"))
                                                                                    .monospace()
                                                                                    .small()
                                                                                    .strong()
                                                                                    .color(Color32::DARK_GRAY),
                                                                            );
                                                                        }
                                                                        ui.end_row();
                                                                        // Righe della matrice
                                                                        for (r, row) in grid.iter().enumerate() {
                                                                            ui.label(
                                                                                egui::RichText::new(format!("[{r}]"))
                                                                                    .monospace()
                                                                                    .small()
                                                                                    .strong()
                                                                                    .color(Color32::DARK_GRAY),
                                                                            );
                                                                            for (c, cell) in row.iter().enumerate() {
                                                                                let is_hl = matches!(
                                                                                    last_wr,
                                                                                    Some((k, TargetIndex::Matrix2D(rr, cc)))
                                                                                        if k == &var_key && *rr == r && *cc == c
                                                                                );
                                                                                let txt = match cell {
                                                                                    Value::Unassigned(_) => "·".to_string(),
                                                                                    other => other.display_string(),
                                                                                };
                                                                                let col = if matches!(cell, Value::Unassigned(_)) {
                                                                                    Color32::GRAY
                                                                                } else {
                                                                                    Color32::BLACK
                                                                                };
                                                                                let mut rt = egui::RichText::new(txt)
                                                                                    .monospace()
                                                                                    .color(col);
                                                                                if is_hl {
                                                                                    rt = rt.strong().background_color(hl_bg);
                                                                                }
                                                                                ui.label(rt);
                                                                            }
                                                                            ui.end_row();
                                                                        }
                                                                    });
                                                            });
                                                    }
                                                    other => {
                                                        let is_hl = matches!(
                                                            last_wr,
                                                            Some((k, TargetIndex::Scalar)) if k == &var_key
                                                        );
                                                        let mut rt = egui::RichText::new(other.display_string())
                                                            .color(Color32::BLACK);
                                                        if is_hl {
                                                            rt = rt.strong().background_color(hl_bg);
                                                        }
                                                        ui.label(rt);
                                                    }
                                                }
                                            });
                                    });
                                ui.add_space(6.0);
                            }
                        }
                    }
                    ui.add_space(6.0);
                }
            });
    }

    /// Tabella di Traccia automatica passo-passo (Trace Table) con esportazione CSV.
    fn render_trace_table(&mut self, ui: &mut egui::Ui) {
        let mut do_export_csv = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Tabella di Traccia").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let has_rows = self
                    .interp
                    .as_ref()
                    .is_some_and(|i| !i.trace_log.is_empty());
                if ui
                    .add_enabled(has_rows, egui::Button::new("Esporta CSV…").small())
                    .clicked()
                {
                    do_export_csv = true;
                }
                if let Some(interp) = &self.interp {
                    ui.label(
                        egui::RichText::new(format!("{} righe", interp.trace_log.len()))
                            .small()
                            .weak(),
                    );
                }
            });
        });
        ui.separator();
        if do_export_csv {
            self.export_trace_csv();
        }
        let Some(interp) = &self.interp else {
            ui.label(
                egui::RichText::new(
                    "Avvia l'esecuzione (F5 o Passo F10) per generare la Tabella di Traccia.",
                )
                .small()
                .weak(),
            );
            return;
        };
        if interp.trace_log.is_empty() {
            ui.label(
                egui::RichText::new("Nessun passo ancora registrato.")
                    .small()
                    .weak(),
            );
            return;
        }
        let mut var_cols: Vec<String> = Vec::new();
        for row in &interp.trace_log {
            for (n, _) in &row.vars {
                if !var_cols.iter().any(|c| c.eq_ignore_ascii_case(n)) {
                    var_cols.push(n.clone());
                }
            }
        }
        egui::ScrollArea::both()
            .id_salt("trace_table_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                egui::Grid::new("trace_table_grid")
                    .striped(true)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("#").strong().small());
                        ui.label(egui::RichText::new("Istruzione").strong().small());
                        for col in &var_cols {
                            ui.label(egui::RichText::new(col).strong().small().monospace());
                        }
                        ui.label(egui::RichText::new("Output").strong().small());
                        ui.end_row();

                        for row in &interp.trace_log {
                            ui.label(egui::RichText::new(row.step.to_string()).small().weak());
                            ui.label(egui::RichText::new(&row.stmt_text).small().monospace());
                            for col in &var_cols {
                                let v = row
                                    .vars
                                    .iter()
                                    .find(|(n, _)| n.eq_ignore_ascii_case(col))
                                    .map(|(_, v)| v.as_str())
                                    .unwrap_or("");
                                ui.label(egui::RichText::new(v).small().monospace());
                            }
                            ui.label(
                                egui::RichText::new(&row.output)
                                    .small()
                                    .color(Color32::from_rgb(25, 115, 60)),
                            );
                            ui.end_row();
                        }
                    });
            });
    }

    /// Finestra Codifica Sorgente autentica (feature-source-code.png).
    fn render_source_code_viewer(&mut self, ui: &mut egui::Ui) {
        let lines = generate_code(&self.program, self.code_lang);
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("code_lang_cb")
                .selected_text(self.code_lang.label())
                .width(110.0)
                .show_ui(ui, |ui| {
                    for lang in CodeLang::ALL {
                        ui.selectable_value(&mut self.code_lang, lang, lang.label());
                    }
                });
            ui.toggle_value(&mut self.code_line_numbers, "#")
                .on_hover_text("Mostra/nascondi numeri di riga");
            ui.toggle_value(&mut self.code_colored, "Colori")
                .on_hover_text("Evidenzia blocchi con i colori del diagramma");
            ui.toggle_value(&mut self.code_spaced, "Spazi")
                .on_hover_text("Interlinea ampia");
            if ui.small_button("Copia").clicked() {
                let full: String = lines
                    .iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.ctx().copy_text(full);
                self.status = format!("Codice {} copiato negli appunti.", self.code_lang.label());
            }
        });
        ui.separator();

        let exec_id = self.interp.as_ref().and_then(|i| i.current_stmt_id);
        let sel_id = self.selected_stmt;

        egui::ScrollArea::both()
            .id_salt("code_viewer_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (idx, line) in lines.iter().enumerate() {
                    let is_exec = exec_id.is_some() && line.stmt_id == exec_id;
                    let is_sel = sel_id.is_some() && line.stmt_id == sel_id;

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if self.code_line_numbers {
                            egui::Frame::new()
                                .fill(self.palette.line_numbers_bg)
                                .inner_margin(egui::Margin::symmetric(5, 1))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{:>3}", idx + 1))
                                            .monospace()
                                            .small()
                                            .color(self.palette.line_numbers_text),
                                    );
                                });
                        }
                        let bg = if is_exec {
                            Some((self.palette.executing, self.palette.executing_border))
                        } else if self.code_colored {
                            match line.tone {
                                CodeTone::Plain => None,
                                CodeTone::Terminator => {
                                    Some((self.palette.terminator, self.palette.terminator_border))
                                }
                                CodeTone::Declare => {
                                    Some((self.palette.declare, self.palette.declare_border))
                                }
                                CodeTone::Assign => {
                                    Some((self.palette.assign, self.palette.assign_border))
                                }
                                CodeTone::Input => {
                                    Some((self.palette.input, self.palette.input_border))
                                }
                                CodeTone::Output => {
                                    Some((self.palette.output, self.palette.output_border))
                                }
                                CodeTone::Decision => {
                                    Some((self.palette.decision, self.palette.decision_border))
                                }
                                CodeTone::Loop => {
                                    Some((self.palette.loop_fill, self.palette.loop_border))
                                }
                                CodeTone::Call => {
                                    Some((self.palette.call_fill, self.palette.call_border))
                                }
                                CodeTone::Comment => {
                                    Some((self.palette.comment_fill, self.palette.comment_border))
                                }
                            }
                        } else {
                            None
                        };

                        if let Some((fill, border)) = bg {
                            let stroke = if is_sel {
                                Stroke::new(1.8_f32, self.palette.selected)
                            } else {
                                Stroke::new(0.8_f32, border)
                            };
                            let resp = egui::Frame::new()
                                .fill(fill)
                                .stroke(stroke)
                                .inner_margin(egui::Margin::symmetric(5, 1))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(&line.text)
                                            .monospace()
                                            .color(Color32::BLACK),
                                    );
                                })
                                .response;
                            if resp.clicked() {
                                if let Some(sid) = line.stmt_id {
                                    self.selected_stmt = Some(sid);
                                }
                            }
                        } else {
                            ui.label(
                                egui::RichText::new(&line.text)
                                    .monospace()
                                    .color(self.palette.page_text),
                            );
                        }
                    });
                    if self.code_spaced {
                        ui.add_space(2.0);
                    }
                }
            });
    }

    /// Finestra Grafica Tartaruga vettoriale (Manuale pp. 29-30, 54-55).
    fn render_turtle_viewer(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Grafica Tartaruga")
                    .strong()
                    .color(self.palette.page_text),
            );
            if let Some(interp) = &self.interp {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "({:.0}, {:.0}) · {:.0}°",
                            interp.turtle.x, interp.turtle.y, interp.turtle.angle_deg
                        ))
                        .small()
                        .color(Color32::GRAY),
                    );
                });
            }
        });
        ui.separator();

        let avail = ui.available_size();
        let (rect, _) = ui.allocate_exact_size(avail.max(Vec2::new(120.0, 120.0)), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::WHITE);

        // Assi leggeri
        let c = rect.center();
        let axis_col = Color32::from_rgb(232, 236, 242);
        painter.line_segment(
            [Pos2::new(rect.left(), c.y), Pos2::new(rect.right(), c.y)],
            Stroke::new(1.0_f32, axis_col),
        );
        painter.line_segment(
            [Pos2::new(c.x, rect.top()), Pos2::new(c.x, rect.bottom())],
            Stroke::new(1.0_f32, axis_col),
        );

        let Some(interp) = &self.interp else {
            painter.text(
                c,
                Align2::CENTER_CENTER,
                "Esegui un programma con comandi Tartaruga",
                FontId::proportional(12.0),
                Color32::GRAY,
            );
            return;
        };

        // Calcolo scala automatica per far stare tutto il disegno
        let mut max_ext = 140.0_f64;
        for seg in &interp.turtle.segments {
            max_ext = max_ext
                .max(seg.x1.abs())
                .max(seg.y1.abs())
                .max(seg.x2.abs())
                .max(seg.y2.abs());
        }
        max_ext = max_ext.max(interp.turtle.x.abs()).max(interp.turtle.y.abs());
        let scale = ((rect.width().min(rect.height()) * 0.44) as f64 / max_ext).min(1.5);
        let to_screen = |x: f64, y: f64| -> Pos2 {
            Pos2::new(c.x + (x * scale) as f32, c.y - (y * scale) as f32)
        };

        for seg in &interp.turtle.segments {
            painter.line_segment(
                [to_screen(seg.x1, seg.y1), to_screen(seg.x2, seg.y2)],
                Stroke::new(1.8_f32, Color32::from_rgb(35, 110, 65)),
            );
        }

        // Disegna il cursore triangolare della Tartaruga
        let tp = to_screen(interp.turtle.x, interp.turtle.y);
        let rad = interp.turtle.angle_deg.to_radians() as f32;
        let dir = Vec2::new(rad.cos(), -rad.sin());
        let side = Vec2::new(-dir.y, dir.x);
        painter.add(Shape::convex_polygon(
            vec![
                tp + dir * 10.0,
                tp - dir * 6.0 + side * 6.0,
                tp - dir * 6.0 - side * 6.0,
            ],
            Color32::from_rgb(46, 160, 72),
            Stroke::new(1.2_f32, Color32::from_rgb(20, 80, 35)),
        ));
    }

    /// Console di esecuzione fedele a `feature-console.png` con fumetti + input inline in basso.
    fn render_console_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Console")
                    .strong()
                    .color(self.palette.page_text),
            );
            ui.separator();
            ui.selectable_value(&mut self.chat_mode, true, "Fumetti");
            ui.selectable_value(&mut self.chat_mode, false, "Testo");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Pulisci").clicked() {
                    if let Some(i) = self.interp.as_mut() {
                        i.console.clear();
                    }
                }
                if ui.small_button("Copia").clicked() {
                    if let Some(i) = &self.interp {
                        let txt: String = i
                            .console
                            .iter()
                            .map(|e| e.text.as_str())
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(txt);
                        self.status = "Contenuto della console copiato.".into();
                    }
                }
            });
        });
        ui.separator();

        let waiting = self
            .interp
            .as_ref()
            .and_then(|i| i.pending_input.clone());

        let input_area_h = if self.console_input_error.is_some() {
            60.0
        } else {
            38.0
        };
        let scroll_h = (ui.available_height() - input_area_h).max(60.0);

        egui::ScrollArea::vertical()
            .id_salt("fg_console_scroll")
            .max_height(scroll_h)
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let Some(interp) = &self.interp else {
                    ui.label(
                        egui::RichText::new("Premi ▶ Esegui (F5) o ⏭ Passo (F10) per avviare il diagramma.")
                            .small()
                            .color(Color32::GRAY),
                    );
                    return;
                };
                if interp.console.is_empty() && waiting.is_none() {
                    ui.label(
                        egui::RichText::new("Nessun output ancora prodotto.")
                            .small()
                            .color(Color32::GRAY),
                    );
                }
                for entry in &interp.console {
                    if self.chat_mode {
                        let (fill, border, text_col, right_aligned) = match entry.kind {
                            ConsoleKind::Output => (
                                self.palette.output,
                                self.palette.output_border,
                                self.palette.output_text,
                                false,
                            ),
                            ConsoleKind::Input => (
                                self.palette.input,
                                self.palette.input_border,
                                self.palette.input_text,
                                true,
                            ),
                            ConsoleKind::Error => (
                                self.palette.error_fill,
                                Color32::from_rgb(120, 20, 20),
                                self.palette.error_text,
                                false,
                            ),
                        };
                        let layout = if right_aligned {
                            egui::Layout::right_to_left(egui::Align::Min)
                        } else {
                            egui::Layout::left_to_right(egui::Align::Min)
                        };
                        ui.with_layout(layout, |ui| {
                            let resp = egui::Frame::new()
                                .fill(fill)
                                .stroke(Stroke::new(1.0_f32, border))
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.set_max_width((ui.available_width() - 28.0).max(120.0));
                                    ui.label(egui::RichText::new(&entry.text).color(text_col));
                                })
                                .response;
                            // Codina triangolare del fumetto come in feature-console.png
                            let r = resp.rect;
                            let painter = ui.painter();
                            let tail = if right_aligned {
                                vec![
                                    Pos2::new(r.right(), r.top() + 6.0),
                                    Pos2::new(r.right() + 7.0, r.top() + 10.0),
                                    Pos2::new(r.right(), r.top() + 14.0),
                                ]
                            } else {
                                vec![
                                    Pos2::new(r.left(), r.top() + 6.0),
                                    Pos2::new(r.left() - 7.0, r.top() + 10.0),
                                    Pos2::new(r.left(), r.top() + 14.0),
                                ]
                            };
                            painter.add(Shape::convex_polygon(tail, fill, Stroke::new(1.0_f32, border)));
                        });
                        ui.add_space(4.0);
                    } else {
                        let (prefix, col) = match entry.kind {
                            ConsoleKind::Input => ("> ", self.palette.integer),
                            ConsoleKind::Output => ("", self.palette.page_text),
                            ConsoleKind::Error => ("ERRORE: ", self.palette.error_fill),
                        };
                        ui.label(
                            egui::RichText::new(format!("{prefix}{}", entry.text))
                                .monospace()
                                .color(col),
                        );
                    }
                }
            });

        // Barra di input integrata in basso (come in feature-console.png e picture-4.png!)
        ui.separator();
        if let Some(err) = &self.console_input_error {
            ui.label(
                egui::RichText::new(err)
                    .small()
                    .color(Color32::from_rgb(190, 40, 40)),
            );
        }
        let mut submit_now = false;
        ui.horizontal(|ui| {
            let hint = if let Some(req) = &waiting {
                format!(
                    "Inserisci {} ({}) e premi Invio…",
                    req.var_name,
                    req.var_type.label_it()
                )
            } else {
                "Input disponibile quando il programma raggiunge un blocco Leggi".into()
            };
            let edit = ui.add_enabled(
                waiting.is_some(),
                egui::TextEdit::singleline(&mut self.console_input)
                    .desired_width((ui.available_width() - 48.0).max(80.0))
                    .hint_text(hint),
            );
            if self.console_focus_needed && waiting.is_some() {
                edit.request_focus();
                self.console_focus_needed = false;
            }
            if waiting.is_some() && edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                submit_now = true;
            }
            if ui
                .add_enabled(waiting.is_some(), egui::Button::new("⬆").min_size(Vec2::new(34.0, 24.0)))
                .on_hover_text("Invia valore (Invio)")
                .clicked()
            {
                submit_now = true;
            }
        });
        if submit_now {
            self.submit_console_input();
        }
    }

    // =========================================================================
    // Popup di inserimento istruzioni sulla freccia (Manuale p. 31, 33)
    // =========================================================================

    fn render_insert_popup(&mut self, ctx: &egui::Context) {
        let Some(popup) = self.insert_popup.clone() else {
            return;
        };
        let mut chosen: Option<(StmtKind, bool)> = None;
        let mut paste_clicked = false;
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));

        egui::Window::new("Aggiungi istruzione")
            .id(Id::new("fg_insert_popup"))
            .fixed_pos(popup.pos)
            .collapsible(false)
            .resizable(false)
            .title_bar(true)
            .show(ctx, |ui| {
                ui.set_min_width(250.0);
                let sz = Vec2::new(112.0, 32.0);

                ui.label(egui::RichText::new("Input / Output").small().strong());
                ui.horizontal(|ui| {
                    if draw_mini_shape(ui, "input", "Leggi", sz, &self.palette).clicked() {
                        chosen = Some((StmtKind::Input { variable: String::new() }, true));
                    }
                    if draw_mini_shape(ui, "output", "Scrivi", sz, &self.palette).clicked() {
                        chosen = Some((
                            StmtKind::Output {
                                expression: String::new(),
                                newline: true,
                            },
                            true,
                        ));
                    }
                });

                ui.add_space(4.0);
                ui.label(egui::RichText::new("Variabili").small().strong());
                ui.horizontal(|ui| {
                    if draw_mini_shape(ui, "declare", "Dichiarazione", sz, &self.palette).clicked() {
                        chosen = Some((
                            StmtKind::Declare {
                                names: Vec::new(),
                                var_type: VarType::Integer,
                                is_array: false,
                                array_size: String::new(),
                                array_cols: String::new(),
                            },
                            true,
                        ));
                    }
                    if draw_mini_shape(ui, "assign", "Assegnazione", sz, &self.palette).clicked() {
                        chosen = Some((
                            StmtKind::Assign {
                                variable: String::new(),
                                expression: String::new(),
                            },
                            true,
                        ));
                    }
                });

                ui.add_space(4.0);
                ui.label(egui::RichText::new("Controllo e Cicli").small().strong());
                ui.horizontal(|ui| {
                    if draw_mini_shape(ui, "if", "Se (If)", sz, &self.palette).clicked() {
                        chosen = Some((
                            StmtKind::If {
                                condition: String::new(),
                                true_branch: Vec::new(),
                                false_branch: Vec::new(),
                            },
                            true,
                        ));
                    }
                    if draw_mini_shape(ui, "while", "Mentre (While)", sz, &self.palette).clicked() {
                        chosen = Some((
                            StmtKind::While {
                                condition: String::new(),
                                body: Vec::new(),
                            },
                            true,
                        ));
                    }
                });
                ui.horizontal(|ui| {
                    if draw_mini_shape(ui, "for", "Per (For)", sz, &self.palette).clicked() {
                        chosen = Some((
                            StmtKind::For {
                                variable: String::new(),
                                start: "1".into(),
                                end: "10".into(),
                                direction: ForDirection::Increasing,
                                step: "1".into(),
                                body: Vec::new(),
                            },
                            true,
                        ));
                    }
                    if draw_mini_shape(ui, "do", "Fai (Do)", sz, &self.palette).clicked() {
                        chosen = Some((
                            StmtKind::Do {
                                condition: String::new(),
                                body: Vec::new(),
                            },
                            true,
                        ));
                    }
                });

                ui.add_space(4.0);
                ui.label(egui::RichText::new("Funzioni e Altro").small().strong());
                ui.horizontal(|ui| {
                    if draw_mini_shape(ui, "call", "Chiamata", sz, &self.palette).clicked() {
                        chosen = Some((StmtKind::Call { expression: String::new() }, true));
                    }
                    if draw_mini_shape(ui, "comment", "Commento", sz, &self.palette).clicked() {
                        chosen = Some((StmtKind::Comment { text: String::new() }, true));
                    }
                });
                ui.horizontal(|ui| {
                    if draw_mini_shape(ui, "breakpoint", "Interruzione", sz, &self.palette).clicked() {
                        chosen = Some((StmtKind::Breakpoint { condition: String::new() }, false));
                    }
                    if draw_mini_shape(ui, "turtle_fwd", "Tartaruga: Avanza", sz, &self.palette).clicked() {
                        chosen = Some((
                            StmtKind::TurtleForward {
                                distance: "50".into(),
                                pen_down: true,
                            },
                            true,
                        ));
                    }
                });
                ui.horizontal(|ui| {
                    if draw_mini_shape(ui, "turtle_turn", "Tartaruga: Ruota", sz, &self.palette).clicked() {
                        chosen = Some((
                            StmtKind::TurtleTurn {
                                angle: "90".into(),
                                direction: TurnDirection::Right,
                            },
                            true,
                        ));
                    }
                    if draw_mini_shape(ui, "turtle_home", "Punto iniziale", sz, &self.palette).clicked() {
                        chosen = Some((StmtKind::TurtleHome, false));
                    }
                });

                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(self.clipboard.is_some(), egui::Button::new("Incolla"))
                        .clicked()
                    {
                        paste_clicked = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Annulla").clicked() {
                            close = true;
                        }
                    });
                });
            });

        if let Some((kind, open_ed)) = chosen {
            self.insert_popup = None;
            self.insert_new_stmt(&popup.loc, kind, open_ed);
        } else if paste_clicked {
            self.insert_popup = None;
            self.paste_at(&popup.loc);
        } else if close {
            self.insert_popup = None;
        }
    }

    fn render_context_menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = self.context_menu.clone() else {
            return;
        };
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Window::new("Azioni")
            .id(Id::new("fg_ctx_menu"))
            .fixed_pos(menu.pos)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(160.0);
                if let Some(id) = menu.stmt_id {
                    if ui.button("Modifica proprietà…").clicked() {
                        self.selected_stmt = Some(id);
                        self.open_stmt_editor(id);
                        close = true;
                    }
                    ui.separator();
                    if ui.button("Taglia (Ctrl+X)").clicked() {
                        self.selected_stmt = Some(id);
                        self.cut_selected();
                        close = true;
                    }
                    if ui.button("Copia (Ctrl+C)").clicked() {
                        self.selected_stmt = Some(id);
                        self.copy_selected();
                        close = true;
                    }
                    if ui.button("Elimina (Canc)").clicked() {
                        self.selected_stmt = Some(id);
                        self.delete_selected();
                        close = true;
                    }
                } else {
                    if ui.button("Aumenta ingrandimento").clicked() {
                        self.zoom = (self.zoom + 0.15).min(2.0);
                        close = true;
                    }
                    if ui.button("Diminuisci ingrandimento").clicked() {
                        self.zoom = (self.zoom - 0.15).max(0.5);
                        close = true;
                    }
                    ui.separator();
                    if ui.button("Combinazioni di colori…").clicked() {
                        self.show_theme_picker = true;
                        close = true;
                    }
                    if ui.button("Esporta immagine SVG…").clicked() {
                        self.export_svg();
                        close = true;
                    }
                }
                ui.separator();
                if ui.button("Chiudi").clicked() {
                    close = true;
                }
            });
        if close {
            self.context_menu = None;
        }
    }

    // =========================================================================
    // Modale Proprietà Istruzione (stile skin-screenshot.png)
    // =========================================================================

    fn render_stmt_editor(&mut self, ctx: &egui::Context) {
        let Some(mut ed) = self.stmt_editor.clone() else {
            return;
        };
        let mut open = true;
        let mut confirm = false;
        let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));

        let (title, shape_tag, shape_lbl, help_text) = match &ed.kind {
            StmtKind::Declare { .. } => (
                "Proprietà Dichiarazione",
                "declare",
                "Dichiarazione",
                "Una Dichiarazione crea variabili e array usati per memorizzare i dati durante l'esecuzione.",
            ),
            StmtKind::Assign { .. } => (
                "Proprietà Assegnazione",
                "assign",
                "Assegnazione",
                "Calcola un'espressione e memorizza il risultato nella variabile indicata.",
            ),
            StmtKind::Input { .. } => (
                "Proprietà Lettura (Input)",
                "input",
                "Leggi",
                "Legge un valore dalla tastiera (Console) e lo salva nella variabile indicata.",
            ),
            StmtKind::Output { .. } => (
                "Proprietà Scrittura (Output)",
                "output",
                "Scrivi",
                "Valuta un'espressione e visualizza il risultato nella Console. Usa le virgolette per il testo e & per concatenare.",
            ),
            StmtKind::If { .. } => (
                "Proprietà Condizione (Se)",
                "if",
                "Se",
                "Valuta un'espressione booleana e prosegue nel ramo Vero oppure Falso.",
            ),
            StmtKind::While { .. } => (
                "Proprietà Ciclo Mentre (While)",
                "while",
                "Mentre",
                "Ripete il blocco interno finché la condizione booleana risulta vera (controllo in testa).",
            ),
            StmtKind::Do { .. } => (
                "Proprietà Ciclo Fai (Do)",
                "do",
                "Fai",
                "Esegue il blocco almeno una volta e lo ripete finché la condizione è vera (controllo in coda).",
            ),
            StmtKind::For { .. } => (
                "Proprietà Ciclo Per (For)",
                "for",
                "Per",
                "Itera una variabile intera da un valore iniziale a un valore finale con passo configurabile.",
            ),
            StmtKind::Call { .. } => (
                "Proprietà Chiamata Funzione",
                "call",
                "Chiamata",
                "Trasferisce il controllo a una funzione o procedura definita dall'utente.",
            ),
            StmtKind::Comment { .. } => (
                "Proprietà Commento",
                "comment",
                "Commento",
                "Aggiunge una nota esplicativa al diagramma senza influenzare l'esecuzione.",
            ),
            StmtKind::Breakpoint { .. } => (
                "Proprietà Punto di arresto",
                "breakpoint",
                "Stop",
                "Sospende l'esecuzione. Se lasci la condizione vuota si ferma sempre (Manuale p. 59).",
            ),
            StmtKind::TurtleForward { .. } => (
                "Proprietà Tartaruga: Avanza",
                "turtle_fwd",
                "Avanza",
                "Sposta la tartaruga della distanza specificata, con penna giù (disegna) o penna su.",
            ),
            StmtKind::TurtleTurn { .. } => (
                "Proprietà Tartaruga: Ruota",
                "turtle_turn",
                "Ruota",
                "Ruota l'angolo della tartaruga verso destra o sinistra del numero di gradi indicato.",
            ),
            StmtKind::TurtleHome => ("Punto iniziale", "turtle_home", "Home", ""),
        };

        egui::Window::new(title)
            .id(Id::new("fg_stmt_editor"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_min_width(470.0);

                // Banner superiore autentico con sagoma a sinistra e spiegazione a destra!
                egui::Frame::new()
                    .fill(mix_color(self.palette.window, self.palette.page, 0.35))
                    .stroke(Stroke::new(1.0_f32, self.palette.page_border))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let _ = draw_mini_shape(
                                ui,
                                shape_tag,
                                shape_lbl,
                                Vec2::new(108.0, 42.0),
                                &self.palette,
                            );
                            ui.add_space(8.0);
                            ui.label(help_text);
                        });
                    });
                ui.add_space(10.0);

                match &mut ed.kind {
                    StmtKind::Declare {
                        var_type,
                        is_array,
                        array_size,
                        array_cols,
                        ..
                    } => {
                        ui.label("Nomi variabili (separati da virgola, es. a, b, somma):");
                        ui.add(
                            egui::TextEdit::singleline(&mut ed.names_text)
                                .desired_width(f32::INFINITY)
                                .hint_text("es. n, somma"),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label("Tipo:");
                                for vt in [
                                    VarType::Integer,
                                    VarType::Real,
                                    VarType::String,
                                    VarType::Boolean,
                                ] {
                                    ui.radio_value(var_type, vt, vt.label_it());
                                }
                            });
                            ui.add_space(32.0);
                            ui.vertical(|ui| {
                                ui.label("Struttura:");
                                let mut mode: u8 = if !*is_array {
                                    0
                                } else if array_cols.trim().is_empty() {
                                    1
                                } else {
                                    2
                                };
                                let prev_mode = mode;
                                ui.radio_value(&mut mode, 0, "Scalare");
                                ui.radio_value(&mut mode, 1, "Array (vettore 1D)");
                                ui.radio_value(&mut mode, 2, "Matrice 2D (righe × colonne)");
                                if mode != prev_mode {
                                    match mode {
                                        0 => {
                                            *is_array = false;
                                            array_size.clear();
                                            array_cols.clear();
                                        }
                                        1 => {
                                            *is_array = true;
                                            if array_size.trim().is_empty() {
                                                *array_size = "10".into();
                                            }
                                            array_cols.clear();
                                        }
                                        _ => {
                                            *is_array = true;
                                            if array_size.trim().is_empty() {
                                                *array_size = "3".into();
                                            }
                                            if array_cols.trim().is_empty() {
                                                *array_cols = "3".into();
                                            }
                                        }
                                    }
                                }
                                if mode == 1 {
                                    ui.add_space(4.0);
                                    ui.label("Dimensione array:");
                                    ui.text_edit_singleline(array_size);
                                } else if mode == 2 {
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label("Righe:");
                                        ui.add(
                                            egui::TextEdit::singleline(array_size)
                                                .desired_width(70.0),
                                        );
                                        ui.label("Colonne:");
                                        ui.add(
                                            egui::TextEdit::singleline(array_cols)
                                                .desired_width(70.0),
                                        );
                                    });
                                }
                            });
                        });
                    }
                    StmtKind::Assign {
                        variable,
                        expression,
                    } => {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label("Variabile:");
                                ui.add(egui::TextEdit::singleline(variable).desired_width(170.0));
                            });
                            ui.label(egui::RichText::new("=").size(18.0).strong());
                            ui.vertical(|ui| {
                                ui.label("Espressione:");
                                ui.add(
                                    egui::TextEdit::singleline(expression)
                                        .desired_width(250.0)
                                        .hint_text("es. somma + 1"),
                                );
                            });
                        });
                    }
                    StmtKind::Input { variable } => {
                        ui.label("Nome della variabile da leggere:");
                        ui.add(
                            egui::TextEdit::singleline(variable)
                                .desired_width(f32::INFINITY)
                                .hint_text("es. eta oppure numeri[i]"),
                        );
                    }
                    StmtKind::Output {
                        expression,
                        newline,
                    } => {
                        ui.label("Espressione da visualizzare:");
                        ui.add(
                            egui::TextEdit::multiline(expression)
                                .desired_width(f32::INFINITY)
                                .desired_rows(3)
                                .hint_text("es. \"Ciao mondo!\" oppure \"Somma: \" & somma"),
                        );
                        ui.add_space(4.0);
                        ui.checkbox(newline, "Ritorno a capo (New Line)");
                    }
                    StmtKind::If { condition, .. }
                    | StmtKind::While { condition, .. }
                    | StmtKind::Do { condition, .. } => {
                        ui.label("Espressione condizionale:");
                        ui.add(
                            egui::TextEdit::singleline(condition)
                                .desired_width(f32::INFINITY)
                                .hint_text("es. eta >= 18 and attivo == true"),
                        );
                    }
                    StmtKind::For {
                        variable,
                        start,
                        end,
                        direction,
                        step,
                        ..
                    } => {
                        ui.label("Variabile contatore:");
                        ui.text_edit_singleline(variable);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label("Valore iniziale:");
                                ui.add(egui::TextEdit::singleline(start).desired_width(140.0));
                            });
                            ui.vertical(|ui| {
                                ui.label("Valore finale:");
                                ui.add(egui::TextEdit::singleline(end).desired_width(140.0));
                            });
                            ui.vertical(|ui| {
                                ui.label("Passo:");
                                ui.add(egui::TextEdit::singleline(step).desired_width(90.0));
                            });
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Direzione:");
                            ui.radio_value(direction, ForDirection::Increasing, "Crescente");
                            ui.radio_value(direction, ForDirection::Decreasing, "Decrescente");
                        });
                    }
                    StmtKind::Call { expression } => {
                        ui.label("Espressione di chiamata (es. Saluta(nome)):");
                        ui.add(
                            egui::TextEdit::singleline(expression).desired_width(f32::INFINITY),
                        );
                    }
                    StmtKind::Comment { text } => {
                        ui.label("Testo del commento:");
                        ui.add(
                            egui::TextEdit::multiline(text)
                                .desired_width(f32::INFINITY)
                                .desired_rows(3),
                        );
                    }
                    StmtKind::Breakpoint { condition } => {
                        ui.label("Condizione opzionale (vuoto = interrompi sempre):");
                        ui.add(
                            egui::TextEdit::singleline(condition)
                                .desired_width(f32::INFINITY)
                                .hint_text("es. i == 5"),
                        );
                    }
                    StmtKind::TurtleForward { distance, pen_down } => {
                        ui.label("Distanza (espressione numerica):");
                        ui.text_edit_singleline(distance);
                        ui.checkbox(pen_down, "Penna giù (disegna linea)");
                    }
                    StmtKind::TurtleTurn { angle, direction } => {
                        ui.label("Angolo in gradi:");
                        ui.text_edit_singleline(angle);
                        ui.horizontal(|ui| {
                            ui.label("Direzione:");
                            ui.radio_value(direction, TurnDirection::Right, "Destra");
                            ui.radio_value(direction, TurnDirection::Left, "Sinistra");
                        });
                    }
                    StmtKind::TurtleHome => {}
                }

                if let Some(err) = &ed.error {
                    ui.add_space(6.0);
                    ui.colored_label(Color32::from_rgb(190, 45, 45), err);
                }

                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Annulla").clicked() {
                        cancel = true;
                    }
                    if ui.button(egui::RichText::new("  OK  ").strong()).clicked() {
                        confirm = true;
                    }
                });
            });

        if confirm {
            if let StmtKind::Declare { names, .. } = &mut ed.kind {
                *names = ed
                    .names_text
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            self.push_undo();
            if let Some(stmt) = self.program.find_stmt_mut(self.current_func, ed.stmt_id) {
                stmt.kind = ed.kind;
            }
            self.stop_execution();
            if !self.exam_mode {
                AppSettings::save_autosave(&self.program);
            }
            self.stmt_editor = None;
            self.status = "Proprietà istruzione aggiornate.".into();
        } else if cancel || !open {
            self.stmt_editor = None;
        } else {
            self.stmt_editor = Some(ed);
        }
    }

    // =========================================================================
    // Modali Gestione Funzioni, Schemi Colori, Info, Aiuto
    // =========================================================================

    fn open_new_function_editor(&mut self) {
        self.func_editor = Some(FunctionEditor {
            editing_idx: None,
            name: String::new(),
            params: Vec::new(),
            has_return: false,
            return_type: VarType::Integer,
            return_var: "risultato".into(),
            new_param_name: String::new(),
            new_param_type: VarType::Integer,
            new_param_array: false,
            new_param_matrix: false,
            error: None,
        });
    }

    fn render_secondary_modals(&mut self, ctx: &egui::Context) {
        // 1. Gestione Funzioni Utente
        if self.show_func_manager {
            let mut open = true;
            let mut open_new = false;
            let mut edit_idx = None;
            let mut delete_idx = None;
            let mut select_idx = None;
            egui::Window::new("Gestione funzioni utente")
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(360.0);
                    for (idx, func) in self.program.functions.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let is_main = idx == 0;
                            let lbl = if is_main {
                                "Inizio (Main)".to_string()
                            } else {
                                func.display_header()
                            };
                            if ui
                                .selectable_label(self.current_func == idx, &lbl)
                                .clicked()
                            {
                                select_idx = Some(idx);
                            }
                            if !is_main {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Elimina").clicked() {
                                            delete_idx = Some(idx);
                                        }
                                        if ui.small_button("Modifica").clicked() {
                                            edit_idx = Some(idx);
                                        }
                                    },
                                );
                            }
                        });
                    }
                    ui.separator();
                    if ui.button("＋ Nuova funzione…").clicked() {
                        open_new = true;
                    }
                });
            if let Some(i) = select_idx {
                self.current_func = i;
            }
            if let Some(i) = delete_idx {
                if i > 0 && i < self.program.functions.len() {
                    self.push_undo();
                    self.program.functions.remove(i);
                    self.current_func = 0;
                }
            }
            if let Some(i) = edit_idx {
                if let Some(f) = self.program.functions.get(i).cloned() {
                    self.func_editor = Some(FunctionEditor {
                        editing_idx: Some(i),
                        name: f.name,
                        params: f.params,
                        has_return: f.return_type.is_some(),
                        return_type: f.return_type.unwrap_or(VarType::Integer),
                        return_var: f.return_var,
                        new_param_name: String::new(),
                        new_param_type: VarType::Integer,
                        new_param_array: false,
            new_param_matrix: false,
                        error: None,
                    });
                }
            }
            if open_new {
                self.open_new_function_editor();
            }
            if !open {
                self.show_func_manager = false;
            }
        }

        // 2. Editor Nuova / Modifica Funzione
        if let Some(mut fe) = self.func_editor.clone() {
            let mut open = true;
            let mut save = false;
            let mut cancel = false;
            egui::Window::new(if fe.editing_idx.is_some() {
                "Proprietà funzione"
            } else {
                "Nuova funzione"
            })
            .collapsible(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.label("Nome funzione:");
                ui.text_edit_singleline(&mut fe.name);
                ui.separator();
                ui.label("Parametri:");
                let mut remove_p = None;
                for (i, p) in fe.params.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{} {}{}",
                            p.var_type.label_it(),
                            p.name,
                            if p.is_matrix {
                                "[][]"
                            } else if p.is_array {
                                "[]"
                            } else {
                                ""
                            }
                        ));
                        if ui.small_button("✕").clicked() {
                            remove_p = Some(i);
                        }
                    });
                }
                if let Some(i) = remove_p {
                    fe.params.remove(i);
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut fe.new_param_name)
                            .desired_width(120.0)
                            .hint_text("nome"),
                    );
                    egui::ComboBox::from_id_salt("new_param_vt")
                        .selected_text(fe.new_param_type.label_it())
                        .show_ui(ui, |ui| {
                            for vt in [
                                VarType::Integer,
                                VarType::Real,
                                VarType::String,
                                VarType::Boolean,
                            ] {
                                ui.selectable_value(&mut fe.new_param_type, vt, vt.label_it());
                            }
                        });
                    if ui.checkbox(&mut fe.new_param_array, "Array").clicked() && !fe.new_param_array {
                        fe.new_param_matrix = false;
                    }
                    if ui.checkbox(&mut fe.new_param_matrix, "Matrice 2D").clicked() && fe.new_param_matrix {
                        fe.new_param_array = true;
                    }
                    if ui.button("Aggiungi").clicked() && !fe.new_param_name.trim().is_empty() {
                        fe.params.push(Parameter {
                            name: fe.new_param_name.trim().to_string(),
                            var_type: fe.new_param_type,
                            is_array: fe.new_param_array || fe.new_param_matrix,
                            is_matrix: fe.new_param_matrix,
                        });
                        fe.new_param_name.clear();
                    }
                });
                ui.separator();
                ui.checkbox(&mut fe.has_return, "Restituisce un valore");
                if fe.has_return {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("ret_vt")
                            .selected_text(fe.return_type.label_it())
                            .show_ui(ui, |ui| {
                                for vt in [
                                    VarType::Integer,
                                    VarType::Real,
                                    VarType::String,
                                    VarType::Boolean,
                                ] {
                                    ui.selectable_value(&mut fe.return_type, vt, vt.label_it());
                                }
                            });
                        ui.label("Variabile di ritorno:");
                        ui.text_edit_singleline(&mut fe.return_var);
                    });
                }
                if let Some(err) = &fe.error {
                    ui.colored_label(Color32::from_rgb(190, 45, 45), err);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        save = true;
                    }
                    if ui.button("Annulla").clicked() {
                        cancel = true;
                    }
                });
            });

            if save {
                let clean = fe.name.trim().to_string();
                if clean.is_empty() || clean.eq_ignore_ascii_case("Main") {
                    fe.error = Some("Inserisci un nome valido (diverso da Main).".into());
                    self.func_editor = Some(fe);
                } else {
                    self.push_undo();
                    if let Some(idx) = fe.editing_idx {
                        if let Some(f) = self.program.functions.get_mut(idx) {
                            f.name = clean;
                            f.params = fe.params;
                            f.return_type = fe.has_return.then_some(fe.return_type);
                            f.return_var = fe.return_var.trim().to_string();
                        }
                    } else {
                        self.program.functions.push(Function {
                            name: clean,
                            params: fe.params,
                            return_type: fe.has_return.then_some(fe.return_type),
                            return_var: fe.return_var.trim().to_string(),
                            body: Vec::new(),
                        });
                        self.current_func = self.program.functions.len() - 1;
                    }
                    self.func_editor = None;
                }
            } else if cancel || !open {
                self.func_editor = None;
            } else {
                self.func_editor = Some(fe);
            }
        }

        // 3. Scegli combinazione di colori (tutti i 127+ schemi .fclr per categoria!)
        if self.show_theme_picker {
            let mut open = true;
            let mut picked: Option<Palette> = None;
            egui::Window::new("Scegli combinazione di colori")
                .collapsible(false)
                .default_size([460.0, 500.0])
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Cerca:");
                        ui.text_edit_singleline(&mut self.theme_search);
                        ui.label(
                            egui::RichText::new(format!("{} schemi", self.palettes.len()))
                                .small()
                                .weak(),
                        );
                    });
                    ui.separator();
                    let query = self.theme_search.trim().to_ascii_lowercase();
                    let mut by_cat: BTreeMap<String, Vec<&Palette>> = BTreeMap::new();
                    for p in &self.palettes {
                        if !query.is_empty()
                            && !p.name.to_ascii_lowercase().contains(&query)
                            && !p.category.to_ascii_lowercase().contains(&query)
                        {
                            continue;
                        }
                        by_cat.entry(p.category.clone()).or_default().push(p);
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (cat, list) in by_cat {
                            egui::CollapsingHeader::new(format!("{cat} ({})", list.len()))
                                .default_open(cat == "Predefiniti" || !query.is_empty())
                                .show(ui, |ui| {
                                    for p in list {
                                        ui.horizontal(|ui| {
                                            // Mini anteprima cromatica (pagina + input + output + if + loop)
                                            for col in [p.page, p.input, p.output, p.decision, p.loop_fill] {
                                                let (r, _) = ui.allocate_exact_size(
                                                    Vec2::new(14.0, 14.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(r, 2.0, col);
                                                ui.painter().rect_stroke(
                                                    r,
                                                    2.0,
                                                    Stroke::new(0.6_f32, Color32::GRAY),
                                                    egui::StrokeKind::Inside,
                                                );
                                            }
                                            let is_cur = self.palette.name == p.name;
                                            if ui.selectable_label(is_cur, &p.name).clicked() {
                                                picked = Some(p.clone());
                                            }
                                        });
                                    }
                                });
                        }
                    });
                });
            if let Some(p) = picked {
                self.set_palette(ctx, p);
            }
            if !open {
                self.show_theme_picker = false;
            }
        }

        // 4. Modifica Schema Colori corrente
        if self.show_theme_editor {
            let mut open = true;
            let mut changed = false;
            egui::Window::new("Modifica schema colori")
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(340.0);
                    egui::Grid::new("palette_edit_grid")
                        .num_columns(2)
                        .show(ui, |ui| {
                            let rows: [(&str, &mut Color32); 11] = [
                                ("Sfondo pagina", &mut self.palette.page),
                                ("Linee / Frecce", &mut self.palette.line),
                                ("Terminatori (Inizio/Fine)", &mut self.palette.terminator),
                                ("Dichiarazione", &mut self.palette.declare),
                                ("Assegnazione", &mut self.palette.assign),
                                ("Lettura (Input)", &mut self.palette.input),
                                ("Scrittura (Output)", &mut self.palette.output),
                                ("Condizione (Se)", &mut self.palette.decision),
                                ("Cicli (Mentre/Per/Fai)", &mut self.palette.loop_fill),
                                ("Chiamata / Tartaruga", &mut self.palette.call_fill),
                                ("Blocco in esecuzione", &mut self.palette.executing),
                            ];
                            for (lbl, col) in rows {
                                ui.label(lbl);
                                if ui.color_edit_button_srgba(col).changed() {
                                    changed = true;
                                }
                                ui.end_row();
                            }
                        });
                    ui.separator();
                    if ui.button("Ripristina Pastel (Classico)").clicked() {
                        self.palette = Palette::classic();
                        self.palette_customized = false;
                        changed = true;
                    }
                });
            if changed {
                if self.palette != Palette::classic() {
                    self.palette_customized = true;
                }
                self.apply_egui_visuals(ctx);
                self.save_settings();
            }
            if !open {
                self.show_theme_editor = false;
            }
        }

        // 5. Informazioni Programma (F4)
        if self.show_program_info {
            let mut open = true;
            egui::Window::new("Informazioni programma")
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(360.0);
                    ui.label("Nome del programma:");
                    ui.text_edit_singleline(&mut self.program.metadata.name);
                    ui.label("Autore/i:");
                    ui.text_edit_singleline(&mut self.program.metadata.authors);
                    ui.label("Descrizione:");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.program.metadata.about)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                });
            if !open {
                self.show_program_info = false;
            }
        }

        // 6. Guida rapida
        if self.show_help {
            let mut open = true;
            egui::Window::new("Guida rapida e scorciatoie")
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(420.0);
                    ui.label("• Passa il mouse su una freccia: diventa arancione. Clicca per aggiungere un'istruzione.");
                    ui.label("• Fai doppio clic su una forma per modificarne le proprietà.");
                    ui.label("• Usa tasto destro su una forma per tagliare, copiare o eliminare.");
                    ui.label("• Le stringhe vanno tra doppi apici (\"Ciao\") e si concatenano con &.");
                    ui.separator();
                    ui.label("Scorciatoie da tastiera:");
                    ui.label("  Ctrl+N: Nuovo  ·  Ctrl+O: Apri  ·  Ctrl+S: Salva");
                    ui.label("  Ctrl+Z / Ctrl+Y: Annulla / Ripristina");
                    ui.label("  Ctrl+X / Ctrl+C / Canc: Taglia / Copia / Elimina blocco");
                    ui.label("  F5: Esegui  ·  F10: Passo successivo  ·  F4: Info programma");
                    ui.label("  Ctrl++ / Ctrl+- / Ctrl+0: Zoom");
                });
            if !open {
                self.show_help = false;
            }
        }

        // 7. Informazioni
        if self.show_about {
            let mut open = true;
            egui::Window::new("Informazioni")
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.heading(format!("FlowgoCraft v{CURRENT_VERSION}"));
                    ui.label("Editor ed esecutore multipiattaforma in Rust (egui/eframe), compatibile al 100% con i file .fprg di Flowgorithm v3.");
                    ui.add_space(6.0);
                    ui.label("• Diagrammi strutturati, formato XML .fprg, importazione C++ ed esportazione SVG");
                    ui.label("• Tipi Intero, Reale, Stringa, Booleano, Array 1D e Funzioni utente");
                    ui.label("• Finestra Variabili, Console a fumetti, Codifica multilingua e Grafica Tartaruga");
                    ui.label("• Modalità Verifica (--exam) per laboratori e verifiche in classe");
                    ui.label(format!("• {} schemi colori .fclr inclusi", self.palettes.len()));
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label(
                        egui::RichText::new("Sviluppato da @nicsolas · Open-source con licenza MIT")
                            .small()
                            .weak(),
                    );
                });
            if !open {
                self.show_about = false;
            }
        }

        // 8. Integrazione AI / Server MCP nascosto (Ctrl+Shift+M o Aiuto -> Integrazione AI)
        if self.show_mcp_info && !self.exam_mode {
            let mut open = true;
            let cfg_json = crate::mcp::mcp_client_config_json();
            egui::Window::new("Integrazione AI (Server MCP)")
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(470.0);
                    ui.label("Questa app integra un server MCP (Model Context Protocol) su stdio avviabile con il flag `--mcp`.");
                    ui.label("Gli studenti o i docenti possono collegarlo a un assistente AI compatibile (Antigravity, Claude Desktop, Cursor, VS Code) per analizzare, testare o convertire diagrammi.");
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Tool MCP esposti:").strong());
                    ui.label("• flowchart_inspect  ·  analizza struttura e blocchi incompleti (.fprg / .cpp)");
                    ui.label("• flowchart_run      ·  esegue il diagramma con input simulati e legge le variabili");
                    ui.label("• flowchart_to_code  ·  converte in Python, C++, Java, JS, C#, Pseudocodice");
                    ui.label("• flowchart_from_cpp ·  converte codice C++ in un file .fprg");
                    ui.label("• flowchart_export_svg · esporta il diagramma in SVG vettoriale");
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Configurazione JSON da incollare nel client MCP:").strong());
                    let mut preview = cfg_json.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut preview)
                            .code_editor()
                            .desired_rows(8)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(6.0);
                    if ui.button("Copia configurazione JSON").clicked() {
                        ui.ctx().copy_text(cfg_json);
                        self.status = "Configurazione MCP copiata negli appunti.".into();
                    }
                });
            if !open {
                self.show_mcp_info = false;
            }
        }

        // 9. Sezione Aggiornamenti collegata a GitHub Releases (nicsolas/FlowgoCraft)
        if self.show_update_modal {
            let mut open = true;
            let mut check_now = false;
            let mut install_now = false;
            let mut auto_toggled = false;
            egui::Window::new("Aggiornamenti FlowgoCraft")
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.set_min_width(450.0);
                    ui.horizontal(|ui| {
                        ui.label(format!("Versione installata: v{CURRENT_VERSION}"));
                        ui.separator();
                        ui.hyperlink_to(
                            "github.com/nicsolas/FlowgoCraft",
                            "https://github.com/nicsolas/FlowgoCraft/releases",
                        );
                    });
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(&self.update_status).strong());
                    if let Some(info) = &self.available_update {
                        ui.add_space(6.0);
                        ui.label(format!("Pacchetto: {}", info.asset_name));
                        if !info.notes.trim().is_empty() {
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .max_height(150.0)
                                .show(ui, |ui| {
                                    ui.label(&info.notes);
                                });
                        }
                        if !info.html_url.is_empty() {
                            ui.hyperlink_to("Apri release su GitHub", &info.html_url);
                        }
                    }
                    ui.add_space(8.0);
                    if ui
                        .checkbox(
                            &mut self.auto_check_updates,
                            "Controlla aggiornamenti automaticamente all'avvio",
                        )
                        .changed()
                    {
                        auto_toggled = true;
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!self.update_busy, egui::Button::new("Controlla ora"))
                            .clicked()
                        {
                            check_now = true;
                        }
                        if self.available_update.is_some()
                            && ui
                                .add_enabled(
                                    !self.update_busy,
                                    egui::Button::new(
                                        egui::RichText::new("⬇ Scarica e installa aggiornamento")
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(Color32::from_rgb(35, 145, 85)),
                                )
                                .clicked()
                        {
                            install_now = true;
                        }
                    });
                });
            if auto_toggled {
                self.save_settings();
            }
            if check_now {
                self.start_update_check(true);
            }
            if install_now {
                self.start_update_install();
            }
            if !open {
                self.show_update_modal = false;
            }
        }

        // 10. Auto-Grader / Test automatici (.fctest.json)
        if self.show_grader {
            let mut open = true;
            let mut run_now = false;
            let mut load_suite = false;
            let mut save_suite = false;
            let mut remove_idx: Option<usize> = None;

            egui::Window::new("Test automatici (Auto-Grader)")
                .collapsible(false)
                .open(&mut open)
                .default_width(580.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Titolo suite:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grader_suite.title)
                                .desired_width(220.0),
                        );
                        if ui.button("Carica .fctest.json…").clicked() {
                            load_suite = true;
                        }
                        if ui.button("Salva suite…").clicked() {
                            save_suite = true;
                        }
                    });
                    ui.separator();

                    ui.label(egui::RichText::new("Casi di test:").strong());
                    egui::ScrollArea::vertical()
                        .id_salt("grader_cases_scroll")
                        .max_height(210.0)
                        .show(ui, |ui| {
                            for (idx, c) in self.grader_suite.cases.iter().enumerate() {
                                let res = self
                                    .grader_report
                                    .as_ref()
                                    .and_then(|r| r.results.get(idx));
                                ui.horizontal(|ui| {
                                    if let Some(r) = res {
                                        let (icon, col) = if r.passed {
                                            ("✔", Color32::from_rgb(30, 145, 75))
                                        } else {
                                            ("✘", Color32::from_rgb(195, 45, 45))
                                        };
                                        ui.label(egui::RichText::new(icon).strong().color(col));
                                    } else {
                                        ui.label(egui::RichText::new("•").weak());
                                    }
                                    ui.label(egui::RichText::new(&c.name).strong());
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "in=[{}]  atteso=[{}]",
                                            c.inputs.join(", "),
                                            c.expected_contains.join(", ")
                                        ))
                                        .small()
                                        .monospace()
                                        .weak(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("✕").clicked() {
                                                remove_idx = Some(idx);
                                            }
                                        },
                                    );
                                });
                                if let Some(r) = res {
                                    if !r.passed {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "   → {} (ottenuto: '{}')",
                                                r.reason,
                                                r.actual_output.replace('\n', " | ")
                                            ))
                                            .small()
                                            .color(Color32::from_rgb(195, 45, 45)),
                                        );
                                    }
                                }
                            }
                        });

                    ui.separator();
                    ui.label(egui::RichText::new("Aggiungi caso di test:").small().strong());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grader_new_name)
                                .desired_width(110.0)
                                .hint_text("Nome test"),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grader_new_inputs)
                                .desired_width(150.0)
                                .hint_text("Input (es. 5, 10)"),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.grader_new_expected)
                                .desired_width(150.0)
                                .hint_text("Output atteso (es. 15)"),
                        );
                        if ui.button("Aggiungi").clicked()
                            && !self.grader_new_expected.trim().is_empty()
                        {
                            let name = if self.grader_new_name.trim().is_empty() {
                                format!("Test {}", self.grader_suite.cases.len() + 1)
                            } else {
                                self.grader_new_name.trim().to_string()
                            };
                            let inputs: Vec<String> = self
                                .grader_new_inputs
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
                            let expected_contains: Vec<String> = self
                                .grader_new_expected
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
                            self.grader_suite.cases.push(TestCase {
                                name,
                                inputs,
                                expected_contains,
                                expected_last_line: None,
                            });
                            self.grader_new_name.clear();
                            self.grader_new_inputs.clear();
                            self.grader_new_expected.clear();
                            self.grader_report = None;
                        }
                    });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("▶ Esegui tutti i test")
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(35, 140, 80)),
                            )
                            .clicked()
                        {
                            run_now = true;
                        }
                        if let Some(rep) = &self.grader_report {
                            let col = if rep.passed == rep.total && rep.total > 0 {
                                Color32::from_rgb(30, 145, 75)
                            } else {
                                Color32::from_rgb(195, 70, 35)
                            };
                            ui.label(
                                egui::RichText::new(format!(
                                    "Esito: {}/{} test superati",
                                    rep.passed, rep.total
                                ))
                                .strong()
                                .color(col),
                            );
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(
                            "Per valutare tutta la classe da terminale: flowgocraft --grade suite.fctest.json consegne/*.fprg --csv voti.csv",
                        )
                        .small()
                        .weak(),
                    );
                });

            if let Some(idx) = remove_idx {
                self.grader_suite.cases.remove(idx);
                self.grader_report = None;
            }
            if load_suite {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Test Suite FlowgoCraft (.fctest.json)", &["json"])
                    .pick_file()
                {
                    match read_text_lossy(&path).and_then(|t| TestSuite::from_json(&t)) {
                        Ok(suite) => {
                            self.grader_suite = suite;
                            self.grader_report = None;
                            self.status = "Suite di test caricata.".into();
                        }
                        Err(e) => self.status = format!("Errore caricamento test suite: {e}"),
                    }
                }
            }
            if save_suite {
                if let Some(mut path) = rfd::FileDialog::new()
                    .add_filter("Test Suite FlowgoCraft (.fctest.json)", &["json"])
                    .set_file_name("verifica.fctest.json")
                    .save_file()
                {
                    if path.extension().is_none() {
                        path.set_extension("json");
                    }
                    match fs::write(&path, self.grader_suite.to_json_pretty()) {
                        Ok(()) => self.status = "Suite di test salvata.".into(),
                        Err(e) => self.status = format!("Errore salvataggio suite: {e}"),
                    }
                }
            }
            if run_now {
                let rep = run_test_suite(&self.program, &self.grader_suite);
                self.status = format!("Auto-Grader: {}/{} test superati.", rep.passed, rep.total);
                self.grader_report = Some(rep);
            }
            if !open {
                self.show_grader = false;
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let (ctrl_n, ctrl_o, ctrl_s, ctrl_z, ctrl_y, ctrl_x, ctrl_c, del, f5, f10, f4, zoom_in, zoom_out, zoom_rst) =
            ctx.input(|i| {
                let c = i.modifiers.ctrl || i.modifiers.command;
                (
                    c && i.key_pressed(egui::Key::N),
                    c && i.key_pressed(egui::Key::O),
                    c && i.key_pressed(egui::Key::S),
                    c && i.key_pressed(egui::Key::Z),
                    c && i.key_pressed(egui::Key::Y),
                    c && i.key_pressed(egui::Key::X),
                    c && i.key_pressed(egui::Key::C),
                    i.key_pressed(egui::Key::Delete),
                    i.key_pressed(egui::Key::F5),
                    i.key_pressed(egui::Key::F10),
                    i.key_pressed(egui::Key::F4),
                    c && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)),
                    c && i.key_pressed(egui::Key::Minus),
                    c && i.key_pressed(egui::Key::Num0),
                )
            });

        if ctrl_n { self.new_diagram(); }
        if ctrl_o { self.open_file(); }
        if ctrl_s { self.save_file(false); }
        if ctrl_z { self.undo(); }
        if ctrl_y { self.redo(); }
        if ctrl_x { self.cut_selected(); }
        if ctrl_c { self.copy_selected(); }
        if del { self.delete_selected(); }
        if f5 { self.start_or_resume_run(); }
        if f10 { self.step_once(); }
        if f4 { self.show_program_info = true; }
        if !self.exam_mode
            && ctx.input(|i| {
                (i.modifiers.ctrl || i.modifiers.command)
                    && i.modifiers.shift
                    && i.key_pressed(egui::Key::M)
            })
        {
            self.show_mcp_info = !self.show_mcp_info;
        }
        if zoom_in { self.zoom = (self.zoom + 0.15).min(2.0); }
        if zoom_out { self.zoom = (self.zoom - 0.15).max(0.5); }
        if zoom_rst { self.zoom = 1.0; }
    }
}

impl Drop for FlowApp {
    fn drop(&mut self) {
        self.save_settings();
        if !self.exam_mode
            && (self.program.functions.len() > 1 || self.program.count_statements(0) > 0)
        {
            AppSettings::save_autosave(&self.program);
        }
    }
}

impl eframe::App for FlowApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_updater(ctx);
        self.handle_shortcuts(ctx);

        // Apertura tramite drag & drop di file .fprg / .cpp / .flow sulla finestra
        let dropped: Option<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .find_map(|f| f.path.clone())
        });
        if let Some(path) = dropped {
            if let Err(e) = self.open_path(&path) {
                self.status = format!("Errore apertura file trascinato: {e}");
            }
        }

        // Avanzamento automatico in base alla velocità selezionata
        if self.running_auto && !self.paused {
            let can_step = self
                .interp
                .as_ref()
                .is_some_and(|i| !i.finished && i.pending_input.is_none());
            if can_step {
                let batch = if self.speed == ExecutionSpeed::Instant { 25 } else { 1 };
                for _ in 0..batch {
                    if !self.running_auto
                        || self.paused
                        || self
                            .interp
                            .as_ref()
                            .is_none_or(|i| i.finished || i.pending_input.is_some())
                    {
                        break;
                    }
                    self.advance_single_step();
                }
                if self.running_auto
                    && !self.paused
                    && self
                        .interp
                        .as_ref()
                        .is_some_and(|i| !i.finished && i.pending_input.is_none())
                {
                    ctx.request_repaint_after(Duration::from_millis(self.speed.delay_ms()));
                }
            }
        }

        self.render_top_chrome(ctx);
        self.render_status_bar(ctx);
        self.render_right_panel(ctx);

        // Pannello centrale: diagramma di flusso strutturato
        let mut actions = Vec::new();
        let exec_id = self
            .interp
            .as_ref()
            .filter(|i| !i.finished && i.current_func_idx == self.current_func)
            .and_then(|i| i.current_stmt_id);
        let err_id = self
            .interp
            .as_ref()
            .filter(|i| i.error.is_some() && i.current_func_idx == self.current_func)
            .and_then(|i| i.current_stmt_id);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(self.palette.page))
            .show(ctx, |ui| {
                egui::ScrollArea::both()
                    .id_salt("fg_canvas_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let func = &self.program.functions[self.current_func];
                        actions = render_flowchart(
                            ui,
                            func,
                            &self.palette,
                            self.zoom,
                            self.selected_stmt,
                            exec_id,
                            err_id,
                        );
                    });
            });

        for action in actions {
            match action {
                CanvasAction::SelectStmt(id) => {
                    self.selected_stmt = id;
                    self.insert_popup = None;
                    self.context_menu = None;
                }
                CanvasAction::EditStmt(id) => {
                    self.selected_stmt = Some(id);
                    self.insert_popup = None;
                    self.context_menu = None;
                    self.open_stmt_editor(id);
                }
                CanvasAction::InsertAt(loc, pos) => {
                    self.context_menu = None;
                    self.insert_popup = Some(InsertPopup { loc, pos });
                }
                CanvasAction::ContextStmt(id, pos) => {
                    self.selected_stmt = Some(id);
                    self.insert_popup = None;
                    self.context_menu = Some(ContextMenu {
                        stmt_id: Some(id),
                        pos,
                    });
                }
                CanvasAction::ContextCanvas(pos) => {
                    self.insert_popup = None;
                    self.context_menu = Some(ContextMenu { stmt_id: None, pos });
                }
            }
        }

        self.render_insert_popup(ctx);
        self.render_context_menu(ctx);
        self.render_stmt_editor(ctx);
        self.render_secondary_modals(ctx);
    }
}

// =============================================================================
// Icone vettoriali della toolbar (fedeli alla barra standard Flowgorithm)
// =============================================================================

fn icon_button(
    ui: &mut egui::Ui,
    tooltip: &str,
    active: bool,
    draw: impl FnOnce(&egui::Painter, Rect),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), Sense::click());
    let painter = ui.painter();
    if active {
        painter.rect_filled(rect, 3.0, Color32::from_rgba_unmultiplied(51, 153, 255, 65));
        painter.rect_stroke(
            rect,
            3.0,
            Stroke::new(1.0_f32, Color32::from_rgb(51, 130, 220)),
            egui::StrokeKind::Inside,
        );
    } else if resp.hovered() {
        painter.rect_filled(rect, 3.0, Color32::from_rgba_unmultiplied(128, 128, 128, 45));
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    draw(painter, rect.shrink(4.0));
    resp.on_hover_text(tooltip)
}

fn draw_icon_open(p: &egui::Painter, r: Rect) {
    let tab = Rect::from_min_max(r.left_top(), Pos2::new(r.left() + r.width() * 0.45, r.top() + 5.0));
    let body = Rect::from_min_max(Pos2::new(r.left(), r.top() + 4.0), r.right_bottom());
    p.rect_filled(tab, 1.0, Color32::from_rgb(235, 195, 75));
    p.rect_filled(body, 1.5, Color32::from_rgb(245, 210, 95));
    p.rect_stroke(body, 1.5, Stroke::new(1.0_f32, Color32::from_rgb(145, 110, 30)), egui::StrokeKind::Inside);
}

fn draw_icon_save(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 1.5, Color32::from_rgb(55, 110, 195));
    p.rect_stroke(r, 1.5, Stroke::new(1.0_f32, Color32::from_rgb(30, 65, 125)), egui::StrokeKind::Inside);
    let top = Rect::from_min_max(
        Pos2::new(r.left() + 3.0, r.top() + 1.0),
        Pos2::new(r.right() - 4.0, r.top() + 7.0),
    );
    p.rect_filled(top, 0.5, Color32::from_rgb(235, 240, 248));
    let bot = Rect::from_min_max(
        Pos2::new(r.left() + 4.0, r.bottom() - 6.0),
        Pos2::new(r.right() - 4.0, r.bottom() - 1.0),
    );
    p.rect_filled(bot, 0.5, Color32::WHITE);
}

fn draw_icon_run(p: &egui::Painter, r: Rect) {
    let pts = vec![
        Pos2::new(r.left() + 2.0, r.top() + 1.0),
        Pos2::new(r.right() - 1.0, r.center().y),
        Pos2::new(r.left() + 2.0, r.bottom() - 1.0),
    ];
    p.add(Shape::convex_polygon(
        pts,
        Color32::from_rgb(72, 196, 108),
        Stroke::new(1.1_f32, Color32::from_rgb(28, 108, 48)),
    ));
}

fn draw_icon_step(p: &egui::Painter, r: Rect) {
    let bar = Rect::from_min_max(
        Pos2::new(r.left() + 1.0, r.top() + 1.0),
        Pos2::new(r.left() + 4.5, r.bottom() - 1.0),
    );
    p.rect_filled(bar, 0.5, Color32::from_rgb(72, 196, 108));
    p.rect_stroke(bar, 0.5, Stroke::new(1.0_f32, Color32::from_rgb(28, 108, 48)), egui::StrokeKind::Inside);
    let pts = vec![
        Pos2::new(r.left() + 7.0, r.top() + 1.0),
        Pos2::new(r.right() - 1.0, r.center().y),
        Pos2::new(r.left() + 7.0, r.bottom() - 1.0),
    ];
    p.add(Shape::convex_polygon(
        pts,
        Color32::from_rgb(72, 196, 108),
        Stroke::new(1.1_f32, Color32::from_rgb(28, 108, 48)),
    ));
}

fn draw_icon_pause(p: &egui::Painter, r: Rect, enabled: bool) {
    let col = if enabled { Color32::from_rgb(220, 150, 35) } else { Color32::from_rgb(160, 160, 160) };
    let b1 = Rect::from_min_max(Pos2::new(r.left() + 3.0, r.top() + 2.0), Pos2::new(r.left() + 7.0, r.bottom() - 2.0));
    let b2 = Rect::from_min_max(Pos2::new(r.right() - 7.0, r.top() + 2.0), Pos2::new(r.right() - 3.0, r.bottom() - 2.0));
    p.rect_filled(b1, 0.5, col);
    p.rect_filled(b2, 0.5, col);
}

fn draw_icon_stop(p: &egui::Painter, r: Rect, enabled: bool) {
    let col = if enabled { Color32::from_rgb(210, 62, 62) } else { Color32::from_rgb(160, 160, 160) };
    p.rect_filled(r.shrink(2.0), 1.0, col);
}

fn draw_icon_funcs(p: &egui::Painter, r: Rect) {
    let top = Rect::from_min_max(Pos2::new(r.left() + 1.0, r.top() + 1.0), Pos2::new(r.right() - 1.0, r.center().y - 1.0));
    let bot = Rect::from_min_max(Pos2::new(r.left() + 1.0, r.center().y + 1.0), Pos2::new(r.right() - 1.0, r.bottom() - 1.0));
    let fill = Color32::from_rgb(236, 196, 250);
    let edge = Color32::from_rgb(120, 80, 145);
    p.rect_filled(top, 4.0, fill);
    p.rect_stroke(top, 4.0, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
    p.rect_filled(bot, 4.0, fill);
    p.rect_stroke(bot, 4.0, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
}

fn draw_icon_zoom_in(p: &egui::Painter, r: Rect) {
    let c = Pos2::new(r.left() + 7.0, r.top() + 7.0);
    p.circle_stroke(c, 5.5, Stroke::new(1.4_f32, Color32::from_rgb(70, 70, 70)));
    p.line_segment([Pos2::new(c.x + 4.0, c.y + 4.0), r.right_bottom()], Stroke::new(1.8_f32, Color32::from_rgb(70, 70, 70)));
    p.line_segment([Pos2::new(c.x - 3.0, c.y), Pos2::new(c.x + 3.0, c.y)], Stroke::new(1.4_f32, Color32::from_rgb(35, 145, 65)));
    p.line_segment([Pos2::new(c.x, c.y - 3.0), Pos2::new(c.x, c.y + 3.0)], Stroke::new(1.4_f32, Color32::from_rgb(35, 145, 65)));
}

fn draw_icon_zoom_out(p: &egui::Painter, r: Rect) {
    let c = Pos2::new(r.left() + 7.0, r.top() + 7.0);
    p.circle_stroke(c, 5.5, Stroke::new(1.4_f32, Color32::from_rgb(70, 70, 70)));
    p.line_segment([Pos2::new(c.x + 4.0, c.y + 4.0), r.right_bottom()], Stroke::new(1.8_f32, Color32::from_rgb(70, 70, 70)));
    p.line_segment([Pos2::new(c.x - 3.0, c.y), Pos2::new(c.x + 3.0, c.y)], Stroke::new(1.4_f32, Color32::from_rgb(195, 50, 50)));
}

fn draw_icon_vars(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 1.5, Color32::WHITE);
    p.rect_stroke(r, 1.5, Stroke::new(1.0_f32, Color32::from_rgb(63, 96, 181)), egui::StrokeKind::Inside);
    let hdr = Rect::from_min_max(r.left_top(), Pos2::new(r.right(), r.top() + 5.0));
    p.rect_filled(hdr, 0.5, Color32::from_rgb(63, 96, 181));
    p.text(
        Pos2::new(r.center().x, r.center().y + 2.5),
        Align2::CENTER_CENTER,
        "x=",
        FontId::proportional(9.5),
        Color32::from_rgb(30, 50, 110),
    );
}

fn draw_icon_code(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 1.5, Color32::WHITE);
    p.rect_stroke(r, 1.5, Stroke::new(1.0_f32, Color32::from_rgb(80, 90, 105)), egui::StrokeKind::Inside);
    p.line_segment([Pos2::new(r.left() + 3.0, r.top() + 4.0), Pos2::new(r.right() - 4.0, r.top() + 4.0)], Stroke::new(2.0_f32, Color32::from_rgb(160, 110, 210)));
    p.line_segment([Pos2::new(r.left() + 5.0, r.center().y), Pos2::new(r.right() - 3.0, r.center().y)], Stroke::new(2.0_f32, Color32::from_rgb(70, 175, 95)));
    p.line_segment([Pos2::new(r.left() + 5.0, r.bottom() - 4.0), Pos2::new(r.right() - 5.0, r.bottom() - 4.0)], Stroke::new(2.0_f32, Color32::from_rgb(75, 140, 210)));
}

fn draw_icon_turtle(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 1.5, Color32::WHITE);
    p.rect_stroke(r, 1.5, Stroke::new(1.0_f32, Color32::from_rgb(60, 130, 80)), egui::StrokeKind::Inside);
    let pts = vec![
        Pos2::new(r.center().x, r.top() + 3.0),
        Pos2::new(r.right() - 3.0, r.bottom() - 3.0),
        Pos2::new(r.left() + 3.0, r.bottom() - 3.0),
    ];
    p.add(Shape::convex_polygon(
        pts,
        Color32::from_rgb(72, 185, 96),
        Stroke::new(1.0_f32, Color32::from_rgb(30, 95, 45)),
    ));
}

fn draw_icon_palette(p: &egui::Painter, r: Rect) {
    let c = r.center();
    let rad = r.width().min(r.height()) * 0.45;
    p.circle_filled(Pos2::new(c.x - 3.0, c.y - 2.0), rad * 0.55, Color32::from_rgb(230, 85, 85));
    p.circle_filled(Pos2::new(c.x + 3.0, c.y - 2.0), rad * 0.55, Color32::from_rgb(80, 185, 95));
    p.circle_filled(Pos2::new(c.x, c.y + 3.0), rad * 0.55, Color32::from_rgb(75, 135, 225));
    p.circle_stroke(c, rad, Stroke::new(1.0_f32, Color32::from_rgb(80, 80, 80)));
}
