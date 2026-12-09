<p align="center">
  <img src="packaging/icon.png" alt="FlowgoCraft Icon" width="128" height="128" />
</p>

<h1 align="center">FlowgoCraft</h1>

<p align="center">
  Editor ed esecutore <strong>multipiattaforma, veloce e open-source</strong> per diagrammi di flusso strutturati, scritto in <strong>Rust</strong> (<code>eframe</code> / <code>egui</code>) e <strong>compatibile al 100% con i file <code>.fprg</code> di Flowgorithm v3</strong>.
</p>

---

Pensato per **scuole superiori (ITIS, Licei Scientifici, Tecnici Informatici)**, università e studenti che vogliono imparare e "forgiare" algoritmi senza essere bloccati su Windows o su software datati.

## Perché scegliere FlowgoCraft rispetto a Flowgorithm originale

| Funzionalità | Flowgorithm originale | FlowgoCraft |
| --- | :---: | :---: |
| **Windows, macOS (Apple Silicon & Intel) e Linux nativi** | Solo Windows | **Tutti e 3 nativi** |
| **Installazione senza privilegi di amministratore / Portable** | No | **Sì** |
| **Compatibilità file `.fprg` XML** | Sì | **100% compatibile** |
| **Modalità Verifica (`--exam`) per verifiche in classe** | No | **Sì (blocca Codifica, C++, AI/MCP)** |
| **Importazione codice C++ (`.cpp`) in diagramma di flusso** | No | **Sì** |
| **Esecuzione e verifica batch da terminale (`--cli`, `--check`)** | No | **Sì** |
| **Open-source (Licenza MIT) con aggiornamenti automatici** | No | **Sì** |

---

## Download e installazione rapida

Scarica il pacchetto per il tuo sistema operativo dalla pagina **[GitHub Releases](https://github.com/nicsolas/flowgorithm-rust/releases/latest)**:

### Windows (`x86_64`)
1. Scarica **`flowgocraft-windows-x86_64.zip`** ed estrailo.
2. **Installazione completa** *(non richiede privilegi di amministratore)*: doppio clic su `install.bat` (crea collegamenti su Desktop/Start e associa i file `.fprg`).
3. **Modalità Portable** *(ideale su chiavetta USB o PC blindati)*: doppio clic su `flowgocraft.exe`.

### macOS (`Apple Silicon M1–M4` e `Intel`)
1. Scarica **`flowgocraft-macos-aarch64.tar.gz`** (Mac con chip Apple M1/M2/M3/M4) oppure **`flowgocraft-macos-x86_64.tar.gz`** (Mac Intel) ed estrailo.
2. **Installazione in `~/Applications`** *(senza `sudo`)*: apri il Terminale nella cartella estratta ed esegui `./install.sh`.
3. **Modalità Portable**: `./flowgocraft`.

### Linux (`x86_64`)
1. Scarica **`flowgocraft-linux-x86_64.tar.gz`** ed estrailo.
2. **Installazione completa** *(icona + menu applicazioni + Scrivania + associazione `.fprg`)*: `./install.sh`.
3. **Modalità Portable**: `./flowgocraft`.

---

## Funzionalità principali

- **Diagrammi di flusso strutturati (`Inizio → Fine`)**: inserimento diretto cliccando sulle frecce, layout automatico ad albero senza sovrapposizioni, zoom (`50%–200%`), Undo/Redo (`Ctrl+Z`/`Ctrl+Y`) e Taglia/Copia/Incolla.
- **Tutte le istruzioni Flowgorithm**: `Dichiarazione` (`Intero`, `Reale`, `Stringa`, `Booleano` e `Array 1D`), `Assegnazione`, `Leggi`, `Scrivi`, `Se`, `Mentre`, `Fai`, `Per`, `Chiamata` e funzioni utente, `Commento`, `Punto di arresto` (anche condizionale) e **Grafica Tartaruga** (`Avanza`, `Ruota`, `Punto iniziale`).
- **Formato `.fprg` XML + importazione C++ (`.cpp`)**: apertura e salvataggio nel formato ufficiale `.fprg`, importazione diretta di sorgenti C++ (`File → Importa codice C++ (.cpp)…`) e retrocompatibilità con `.flow`.
- **Modalità Verifica (`--exam`)**: progettata per i laboratori scolastici. Disabilita la finestra di generazione codice, l'importazione C++, gli esempi pronti, il server MCP e i controlli di rete, mostrando un badge rosso **`MODALITÀ VERIFICA`** visibile a colpo d'occhio dal docente.
- **Pannelli interattivi**:
  - **Finestra Variabili**: schede colorate per tipo con supporto array.
  - **Console**: modalità fumetti o testo semplice con barra di input integrata.
  - **Finestra Codifica**: generazione codice in tempo reale in **Python, C++, Java, JavaScript, C# e Pseudocodice** con evidenziazione sincronizzata ai blocchi.
  - **Grafica Tartaruga**: rendering vettoriale dei tracciati.
- **Esempi didattici integrati**: *Pari o Dispari*, *Somma dei primi N numeri*, *Massimo di N numeri*, *Media voti (Array 1D)* e *Stella Tartaruga*.
- **127+ schemi colori `.fclr`** inclusi ed **esportazione vettoriale `.svg`** pulita (senza filigrane).
- **Server MCP integrato (`--mcp`)**: opzionale, per collegare assistenti AI esterni durante lo studio a casa (automaticamente disabilitato in Modalità Verifica).

---

## Documentazione per scuole e docenti

- **[Guida per Docenti e Tecnici di Laboratorio](docs/GUIDA_DOCENTI.md)**: migrazione da Flowgorithm in 2 minuti, configurazione della Modalità Verifica (`--exam`), verifica batch e correzione automatica dei compiti con `--check` e `--cli`.
- **[Come contribuire](CONTRIBUTING.md)**: segnalazione bug, proposte didattiche e sviluppo.

---

## Utilizzo da riga di comando

```bash
# Avvio normale (opzionalmente aprendo un file .fprg o .cpp)
flowgocraft [esempio.fprg]

# Avvio bloccato in Modalità Verifica (ideale per laboratori scolastici)
flowgocraft --exam [traccia.fprg]

# Esecuzione di un diagramma .fprg o sorgente .cpp da terminale
flowgocraft --cli esempio.fprg

# Esecuzione automatica con input da pipe (utile per correggere verifiche)
printf "5\n" | flowgocraft --cli somma.fprg

# Validazione batch di una cartella di consegne .fprg
flowgocraft --check consegne/*.fprg

# Avvio del server MCP su stdio
flowgocraft --mcp
```

---

## Compilazione da sorgenti

Richiede la toolchain Rust stabile (`rustup`).

```bash
cargo build --release
./target/release/flowgocraft
```

Test e controllo qualità:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

---

## Licenza

Distribuito con **licenza [MIT](LICENSE)** — libero e gratuito per uso personale, scolastico e istituzionale.
