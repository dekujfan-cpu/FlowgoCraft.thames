mod canvas;
mod codegen;
mod cpp_import;
mod eval;
mod grader;
mod mcp;
mod model;
mod settings;
mod theme;
mod ui;
mod updater;

use crate::eval::{Interpreter, StepResult};
use crate::model::{read_text_lossy, Program};
use std::io::{self, Write};
use std::path::Path;

fn load_program_from_file(path: &Path) -> Result<Program, String> {
    let text = read_text_lossy(path)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "cpp" || ext == "cc" || ext == "cxx" {
        cpp_import::import_cpp(&text)
    } else if text.trim_start().starts_with("<?xml")
        || text.contains("<flowgorithm")
        || text.trim_start().starts_with("%PDF-")
    {
        Program::from_fprg_xml(&text)
    } else {
        Program::from_legacy_flow(&text)
    }
}

fn run_cli_file(path: &str) -> Result<(), String> {
    let program = load_program_from_file(Path::new(path))?;
    let mut interp = Interpreter::start(&program);
    let mut printed = 0usize;
    loop {
        match interp.step(&program) {
            StepResult::Continue | StepResult::BreakpointHit(_) => {
                while printed < interp.console.len() {
                    println!("{}", interp.console[printed].text);
                    printed += 1;
                }
            }
            StepResult::WaitingInput => {
                while printed < interp.console.len() {
                    println!("{}", interp.console[printed].text);
                    printed += 1;
                }
                if let Some(req) = &interp.pending_input {
                    print!("Inserisci {} ({}): ", req.var_name, req.var_type.label_it());
                    io::stdout().flush().map_err(|e| e.to_string())?;
                }
                let mut line = String::new();
                io::stdin()
                    .read_line(&mut line)
                    .map_err(|e| format!("Errore lettura input: {e}"))?;
                interp.submit_input(line.trim())?;
                printed = interp.console.len();
            }
            StepResult::Finished => {
                while printed < interp.console.len() {
                    println!("{}", interp.console[printed].text);
                    printed += 1;
                }
                break;
            }
            StepResult::Error(e) => return Err(e),
        }
    }
    Ok(())
}

fn run_grade_cli(args: &[String]) -> Result<(), String> {
    let Some(suite_path) = args.get(2) else {
        return Err(
            "Uso: flowgocraft --grade <suite.fctest.json> <file1.fprg> [file2 ...] [--csv report.csv]"
                .into(),
        );
    };
    let suite_text = read_text_lossy(Path::new(suite_path))?;
    let suite = grader::TestSuite::from_json(&suite_text)?;
    let mut csv_out: Option<String> = None;
    let mut files: Vec<String> = Vec::new();
    let mut i = 3usize;
    while i < args.len() {
        if args[i] == "--csv" {
            if let Some(p) = args.get(i + 1) {
                csv_out = Some(p.clone());
                i += 2;
                continue;
            } else {
                return Err("Manca il percorso del file dopo --csv.".into());
            }
        }
        files.push(args[i].clone());
        i += 1;
    }
    if files.is_empty() {
        return Err("Specifica almeno un file .fprg / .cpp da valutare.".into());
    }

    println!("=== Auto-Grader: {} ({} test) ===", suite.title, suite.cases.len());
    let mut rows = Vec::new();
    let mut all_passed = true;
    for f in &files {
        match load_program_from_file(Path::new(f)) {
            Ok(prog) => {
                let rep = grader::run_test_suite(&prog, &suite);
                let ok = rep.passed == rep.total && rep.total > 0;
                if !ok {
                    all_passed = false;
                }
                let badge = if ok { "OK  " } else { "FAIL" };
                println!("{badge} [{:>2}/{:<2}] {f}", rep.passed, rep.total);
                for c in &rep.results {
                    if !c.passed {
                        println!("       ✗ {}: {}", c.name, c.reason);
                    }
                }
                rows.push(grader::StudentGradeRow {
                    file: f.clone(),
                    passed: rep.passed,
                    total: rep.total,
                    error: None,
                });
            }
            Err(e) => {
                all_passed = false;
                println!("ERR  [ 0/{:<2}] {f}: {e}", suite.cases.len());
                rows.push(grader::StudentGradeRow {
                    file: f.clone(),
                    passed: 0,
                    total: suite.cases.len(),
                    error: Some(e),
                });
            }
        }
    }
    if let Some(csv_path) = csv_out {
        let csv = grader::class_report_to_csv(&rows);
        std::fs::write(&csv_path, csv)
            .map_err(|e| format!("Impossibile salvare il report CSV '{csv_path}': {e}"))?;
        println!("Report CSV salvato in: {csv_path}");
    }
    if !all_passed {
        std::process::exit(1);
    }
    Ok(())
}

fn print_usage() {
    println!(
        "FlowgoCraft v{}\n\
         \n\
         Uso:\n\
         \x20 flowgocraft [file.fprg|file.cpp|file.flow]     Avvia l'editor grafico\n\
         \x20 flowgocraft --exam [file.fprg]                 Avvia in Modalità Verifica (blocca Codifica, C++, AI/MCP)\n\
         \x20 flowgocraft --cli <file>                       Esegue il diagramma da terminale\n\
         \x20 flowgocraft --check <file1> [file2 ...]        Valida in batch file .fprg / .cpp\n\
         \x20 flowgocraft --grade <suite.json> <file...>     Corregge automaticamente una o più consegne (--csv opzionale)\n\
         \x20 flowgocraft --mcp                              Avvia il server MCP su stdio\n\
         \x20 flowgocraft --version                          Mostra la versione corrente\n\
         \x20 flowgocraft --help                             Mostra questo messaggio",
        updater::CURRENT_VERSION
    );
}

fn main() {
    updater::cleanup_old_binary();
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--help" | "-h") => {
            print_usage();
        }
        Some("--version" | "-V") => {
            println!("flowgocraft {}", updater::CURRENT_VERSION);
        }
        Some("--mcp") => {
            if let Err(e) = mcp::run_stdio_server() {
                eprintln!("Errore server MCP: {e}");
                std::process::exit(1);
            }
        }
        Some("--cli") => {
            if let Some(path) = args.get(2) {
                if let Err(e) = run_cli_file(path) {
                    eprintln!("Errore: {e}");
                    std::process::exit(1);
                }
            } else {
                eprintln!("Uso: flowgocraft --cli <file.fprg|file.cpp|file.flow>");
                std::process::exit(1);
            }
        }
        Some("--check") => {
            let mut ok = 0usize;
            let mut fail = 0usize;
            for path in args.iter().skip(2) {
                match load_program_from_file(Path::new(path)) {
                    Ok(prog) => {
                        let count: usize = (0..prog.functions.len())
                            .map(|i| prog.count_statements(i))
                            .sum();
                        ok += 1;
                        println!("OK  ({count:>3} stmt) {path}");
                    }
                    Err(e) => {
                        fail += 1;
                        eprintln!("ERR {path}: {e}");
                    }
                }
            }
            println!("Totale: {ok} OK, {fail} errori");
            if fail > 0 {
                std::process::exit(1);
            }
        }
        Some("--grade") => {
            if let Err(e) = run_grade_cli(&args) {
                eprintln!("Errore: {e}");
                std::process::exit(1);
            }
        }
        _ => {
            let exam_mode = args.iter().skip(1).any(|a| a == "--exam");
            let initial_file = args
                .iter()
                .skip(1)
                .find(|a| !a.starts_with('-'))
                .map(|s| normalize_cli_path(s));
            if let Err(error) = ui::run(initial_file, exam_mode) {
                eprintln!("Impossibile avviare l'editor grafico: {error}");
            }
        }
    }
}

fn normalize_cli_path(raw: &str) -> std::path::PathBuf {
    if let Some(rest) = raw.strip_prefix("file://") {
        let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
        std::path::PathBuf::from(percent_decode(path_part))
    } else {
        std::path::PathBuf::from(raw)
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
