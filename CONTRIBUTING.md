# Contribuire a Flowgorithm Rust

Ogni contributo da parte di studenti, docenti e sviluppatori è benvenuto!

## Come segnalare un bug o proporre una funzionalità

Apri una **Issue** su GitHub includendo:
- Sistema operativo (Windows / macOS / Linux) e versione dell'app (`Aiuto → Informazioni` o `flowgorithm-rust --version`).
- Se il problema riguarda un diagramma specifico, allega il file `.fprg` minimo che riproduce il bug.
- Comportamento atteso vs comportamento osservato.

## Sviluppo locale

```bash
git clone https://github.com/nicsolas/flowgorithm-rust.git
cd flowgorithm-rust
cargo run
```

Prima di aprire una Pull Request, verifica che test e linter passino senza warning:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

## Struttura del codice

- `src/main.rs` — Entry point CLI (`--exam`, `--cli`, `--check`, `--mcp`) e avvio GUI.
- `src/model.rs` — AST del diagramma, serializzazione/parsing `.fprg` XML ed esempi didattici.
- `src/eval.rs` — Interprete passo-passo, valutatore espressioni, funzioni utente e Grafica Tartaruga.
- `src/canvas.rs` — Layout automatico del diagramma, rendering vettoriale ed esportazione SVG.
- `src/ui.rs` — Interfaccia grafica `egui`/`eframe`, pannelli laterali e Modalità Verifica.
- `src/codegen.rs` — Generatore di codice (Python, C++, Java, JavaScript, C#, Pseudocodice).
- `src/cpp_import.rs` — Parser e importatore da sorgenti C++ (`.cpp`).
- `src/theme.rs` — Caricamento ed editing dei 127+ schemi colori `.fclr`.
- `src/mcp.rs` — Server Model Context Protocol su `stdio`.
- `src/updater.rs` — Controllo e installazione automatica degli aggiornamenti da GitHub Releases.
