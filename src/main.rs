mod canvas;
mod codegen;
mod cpp_import;
mod eval;
mod mcp;
mod model;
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

fn main() {
    updater::cleanup_old_binary();
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--mcp") {
        if let Err(e) = mcp::run_stdio_server() {
            eprintln!("Errore server MCP: {e}");
            std::process::exit(1);
        }
    } else if args.get(1).map(String::as_str) == Some("--cli") {
        if let Some(path) = args.get(2) {
            if let Err(e) = run_cli_file(path) {
                eprintln!("Errore: {e}");
                std::process::exit(1);
            }
        } else {
            eprintln!("Uso: flowchart-rust --cli <file.fprg|file.cpp|file.flow>");
            std::process::exit(1);
        }
    } else if args.get(1).map(String::as_str) == Some("--check") {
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
    } else {
        let initial_file = args
            .get(1)
            .filter(|a| !a.starts_with('-'))
            .map(std::path::PathBuf::from);
        if let Err(error) = ui::run(initial_file) {
            eprintln!("Impossibile avviare l'editor grafico: {error}");
        }
    }
}
