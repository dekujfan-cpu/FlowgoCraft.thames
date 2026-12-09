# Flowgorithm Rust

Ricostruzione multipiattaforma in **Rust** (`eframe` / `egui`) di Flowgorithm, pensata per imparare gli algoritmi tramite diagrammi di flusso strutturati con fedeltà grafica e funzionale al manuale Flowgorithm v3.

## Funzionalità principali

- **Diagrammi di flusso strutturati (`Inizio → Fine`)**: inserimento diretto cliccando sulle frecce (evidenziate in arancione al passaggio del mouse), layout automatico ad albero senza sovrapposizioni, zoom (`50%–200%`), Undo/Redo (`Ctrl+Z`/`Ctrl+Y`) e Taglia/Copia/Incolla.
- **Tutte le istruzioni Flowgorithm**: `Dichiarazione` (Intero, Reale, Stringa, Booleano e Array 1D), `Assegnazione`, `Leggi` (Input), `Scrivi` (Output con opzione ritorno a capo), `Se` (`If`), `Mentre` (`While`), `Fai` (`Do`), `Per` (`For`), `Chiamata` e funzioni utente, `Commento`, `Punto di arresto` (anche condizionale) e **Grafica Tartaruga** (`Avanza`, `Ruota`, `Punto iniziale`).
- **Formato `.fprg` XML + importazione C++ (`.cpp`)**: apertura e salvataggio nel formato XML ufficiale `.fprg`, importazione diretta di sorgenti C++ (`File → Importa codice C++ (.cpp)…`) e retrocompatibilità con file `.flow`.
- **Pannelli interattivi**:
  - **Finestra Variabili**: schede colorate per tipo (Intero blu, Reale viola, Stringa rosso, Booleano verde-ottanio) con supporto array.
  - **Console**: modalità fumetti (verde/blu) o testo semplice con barra di input integrata in basso.
  - **Finestra Codifica**: generazione codice in tempo reale in **Python, C++, Java, JavaScript, C# e Pseudocodice** con evidenziazione sincronizzata ai blocchi.
  - **Grafica Tartaruga**: rendering vettoriale dei tracciati.
- **127+ schemi colori `.fclr`** inclusi (con ricerca per categoria, modifica colori e importazione `.zip`/`.fclr`) ed **esportazione vettoriale `.svg`**.
- **Server MCP integrato (`--mcp`)**: server Model Context Protocol su `stdio` opzionale (nascosto durante il normale uso didattico, configurabile da `Aiuto → Integrazione AI (Server MCP)…` o `Ctrl+Shift+M`) per collegare assistenti AI esterni.

## Compilazione e avvio

```bash
cargo build --release
./target/release/flowchart-rust
```

Oppure in sviluppo:

```bash
cargo run
```

### Modalità da riga di comando

```bash
# Esecuzione di un diagramma .fprg o sorgente .cpp da terminale
./target/release/flowchart-rust --cli esempio.fprg

# Validazione batch di file .fprg / .cpp
./target/release/flowchart-rust --check file1.fprg file2.cpp

# Avvio del server MCP su stdio
./target/release/flowchart-rust --mcp
```

## Test e qualità del codice

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```
