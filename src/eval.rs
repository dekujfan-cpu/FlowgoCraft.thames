use crate::model::{ForDirection, Function, Program, Statement, StmtKind, TurnDirection, VarType};
use std::collections::HashMap;
use std::f64::consts::PI;

/// Valore tipizzato a runtime di Flowgorithm.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Integer(i64),
    Real(f64),
    String(String),
    Boolean(bool),
    Array(VarType, Vec<Value>),
    Matrix(VarType, Vec<Vec<Value>>),
    Unassigned(VarType),
}

impl Value {
    pub fn var_type(&self) -> VarType {
        match self {
            Self::Integer(_) => VarType::Integer,
            Self::Real(_) => VarType::Real,
            Self::String(_) => VarType::String,
            Self::Boolean(_) => VarType::Boolean,
            Self::Array(t, _) => *t,
            Self::Matrix(t, _) => *t,
            Self::Unassigned(t) => *t,
        }
    }

    pub fn as_f64(&self) -> Result<f64, String> {
        match self {
            Self::Integer(n) => Ok(*n as f64),
            Self::Real(n) => Ok(*n),
            Self::Unassigned(_) => Err("Variabile non inizializzata.".into()),
            _ => Err("Atteso un valore numerico.".into()),
        }
    }

    pub fn as_i64(&self) -> Result<i64, String> {
        match self {
            Self::Integer(n) => Ok(*n),
            Self::Real(n) => Ok(n.trunc() as i64),
            Self::Unassigned(_) => Err("Variabile non inizializzata.".into()),
            _ => Err("Atteso un valore intero.".into()),
        }
    }

    pub fn as_bool(&self) -> Result<bool, String> {
        match self {
            Self::Boolean(b) => Ok(*b),
            Self::Unassigned(_) => Err("Variabile booleana non inizializzata.".into()),
            _ => Err("Atteso un valore booleano (True/False).".into()),
        }
    }

    pub fn coerce_to(self, target: VarType) -> Result<Value, String> {
        match (target, self) {
            (VarType::Integer, Value::Integer(n)) => Ok(Value::Integer(n)),
            (VarType::Integer, Value::Real(r)) => Ok(Value::Integer(r.trunc() as i64)),
            (VarType::Real, Value::Real(r)) => Ok(Value::Real(r)),
            (VarType::Real, Value::Integer(n)) => Ok(Value::Real(n as f64)),
            (VarType::String, Value::String(s)) => Ok(Value::String(s)),
            (VarType::String, other) => Ok(Value::String(other.display_string())),
            (VarType::Boolean, Value::Boolean(b)) => Ok(Value::Boolean(b)),
            (t, other) => Err(format!(
                "Tipo non compatibile: atteso {}, trovato {}.",
                t.label_it(),
                other.var_type().label_it()
            )),
        }
    }

    pub fn parse_input(target: VarType, raw: &str) -> Result<Value, String> {
        let trimmed = raw.trim();
        match target {
            VarType::Integer => trimmed
                .parse::<i64>()
                .map(Value::Integer)
                .map_err(|_| "Inserisci un numero intero valido (es. 42).".into()),
            VarType::Real => trimmed
                .replace(',', ".")
                .parse::<f64>()
                .map(Value::Real)
                .map_err(|_| "Inserisci un numero reale valido (es. 3.14).".into()),
            VarType::String => Ok(Value::String(raw.to_string())),
            VarType::Boolean => match trimmed.to_ascii_lowercase().as_str() {
                "true" | "vero" | "si" | "sì" | "1" => Ok(Value::Boolean(true)),
                "false" | "falso" | "no" | "0" => Ok(Value::Boolean(false)),
                _ => Err("Inserisci 'true'/'vero' oppure 'false'/'falso'.".into()),
            },
        }
    }

    pub fn display_string(&self) -> String {
        match self {
            Self::Integer(n) => n.to_string(),
            Self::Real(r) => {
                if r.fract() == 0.0 && r.is_finite() && r.abs() < 1e15 {
                    format!("{r:.1}")
                } else {
                    format!("{r}")
                }
            }
            Self::String(s) => s.clone(),
            Self::Boolean(b) => {
                if *b {
                    "true".into()
                } else {
                    "false".into()
                }
            }
            Self::Array(_, items) => {
                let inner: Vec<String> = items.iter().map(|v| v.display_string()).collect();
                format!("[{}]", inner.join(", "))
            }
            Self::Matrix(_, rows) => {
                let r_str: Vec<String> = rows
                    .iter()
                    .map(|row| {
                        let inner: Vec<String> = row.iter().map(|v| v.display_string()).collect();
                        format!("[{}]", inner.join(", "))
                    })
                    .collect();
                format!("[{}]", r_str.join(", "))
            }
            Self::Unassigned(_) => "(non assegnata)".into(),
        }
    }
}

/// Variabile registrata in uno stack frame (case-insensitive per lookup, preserva il nome originale).
#[derive(Clone, Debug)]
pub struct VarEntry {
    pub display_name: String,
    pub var_type: VarType,
    pub value: Value,
}

#[derive(Clone, Debug)]
pub struct StackFrame {
    pub func_name: String,
    pub func_idx: usize,
    /// Chiave: nome in minuscolo.
    pub vars: HashMap<String, VarEntry>,
    pub var_order: Vec<String>,
}

impl StackFrame {
    pub fn new(func_name: String, func_idx: usize) -> Self {
        Self {
            func_name,
            func_idx,
            vars: HashMap::new(),
            var_order: Vec::new(),
        }
    }

    pub fn declare(&mut self, name: &str, var_type: VarType, value: Value) {
        let key = name.to_ascii_lowercase();
        if !self.vars.contains_key(&key) {
            self.var_order.push(key.clone());
        }
        self.vars.insert(
            key,
            VarEntry {
                display_name: name.to_string(),
                var_type,
                value,
            },
        );
    }

    pub fn get(&self, name: &str) -> Option<&VarEntry> {
        self.vars.get(&name.to_ascii_lowercase())
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut VarEntry> {
        self.vars.get_mut(&name.to_ascii_lowercase())
    }
}

/// Segmento disegnato dalla Tartaruga.
#[derive(Clone, Debug, PartialEq)]
pub struct TurtleSegment {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

/// Stato della Grafica Tartaruga (Manuale pp. 29-30, 54-55).
#[derive(Clone, Debug)]
pub struct TurtleState {
    pub x: f64,
    pub y: f64,
    /// Angolo in gradi (90° = verso l'alto, come da manuale p. 29/54).
    pub angle_deg: f64,
    pub segments: Vec<TurtleSegment>,
    pub used: bool,
}

impl Default for TurtleState {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            angle_deg: 90.0,
            segments: Vec::new(),
            used: false,
        }
    }
}

impl TurtleState {
    pub fn home(&mut self) {
        self.x = 0.0;
        self.y = 0.0;
        self.angle_deg = 90.0;
        self.used = true;
    }

    pub fn forward(&mut self, dist: f64, pen_down: bool) {
        let rad = self.angle_deg.to_radians();
        let nx = (self.x + dist * rad.cos()).clamp(-1_000_000.0, 1_000_000.0);
        let ny = (self.y + dist * rad.sin()).clamp(-1_000_000.0, 1_000_000.0);
        if pen_down {
            if self.segments.len() >= 25_000 {
                self.segments.remove(0);
            }
            self.segments.push(TurtleSegment {
                x1: self.x,
                y1: self.y,
                x2: nx,
                y2: ny,
            });
        }
        self.x = nx;
        self.y = ny;
        self.used = true;
    }

    pub fn turn(&mut self, angle: f64, dir: TurnDirection) {
        match dir {
            TurnDirection::Right => self.angle_deg -= angle,
            TurnDirection::Left => self.angle_deg += angle,
        }
        self.used = true;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleKind {
    Output,
    Input,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleEntry {
    pub kind: ConsoleKind,
    pub text: String,
    pub finished_line: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetIndex {
    Scalar,
    Array1D(usize),
    Matrix2D(usize, usize),
}

#[derive(Clone, Debug)]
pub struct PendingInput {
    pub var_name: String,
    pub index: TargetIndex,
    pub var_type: VarType,
}

/// Blocco di controllo nello stack di esecuzione dell'interprete passo-passo.
#[derive(Clone, Debug)]
enum ExecFrame {
    Block {
        stmts: Vec<Statement>,
        next_idx: usize,
    },
    While {
        stmt_id: usize,
        condition: String,
        body: Vec<Statement>,
    },
    Do {
        stmt_id: usize,
        condition: String,
        body: Vec<Statement>,
        first_run: bool,
    },
    For {
        stmt_id: usize,
        variable: String,
        end_val: i64,
        direction: ForDirection,
        step_val: i64,
        body: Vec<Statement>,
        initialized: bool,
        start_expr: String,
        end_expr: String,
        step_expr: String,
    },
    FunctionCall {
        func_idx: usize,
        return_var: String,
        return_type: Option<VarType>,
        /// Se presente, assegna il risultato della funzione a questa variabile del chiamante
        assign_target: Option<(String, TargetIndex)>,
        body_pushed: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepResult {
    Continue,
    WaitingInput,
    BreakpointHit(usize),
    Finished,
    Error(String),
}

/// Riga della Tabella di Traccia (Trace Table) registrata durante l'esecuzione.
#[derive(Clone, Debug)]
pub struct TraceRow {
    pub step: usize,
    pub stmt_text: String,
    pub vars: Vec<(String, String)>,
    pub output: String,
}

/// Interprete passo-passo completo di Flowgorithm.
pub struct Interpreter {
    pub call_stack: Vec<StackFrame>,
    exec_stack: Vec<ExecFrame>,
    pub console: Vec<ConsoleEntry>,
    pub turtle: TurtleState,
    pub current_stmt_id: Option<usize>,
    pub current_func_idx: usize,
    pub pending_input: Option<PendingInput>,
    pub steps: usize,
    pub finished: bool,
    pub error: Option<String>,
    /// Ultima variabile / cella di array o matrice modificata (per evidenziazione nella UI).
    pub last_written: Option<(String, TargetIndex)>,
    /// Tabella di Traccia automatica passo-passo (max 2.000 righe).
    pub trace_log: Vec<TraceRow>,
    rng_state: u64,
}

impl Interpreter {
    pub fn start(program: &Program) -> Self {
        let main_body = program
            .functions
            .first()
            .map(|f| f.body.clone())
            .unwrap_or_default();
        let main_name = program
            .functions
            .first()
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "Main".into());
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x5EED_CAFE_1234_5678);
        Self {
            call_stack: vec![StackFrame::new(main_name, 0)],
            exec_stack: vec![ExecFrame::Block {
                stmts: main_body,
                next_idx: 0,
            }],
            console: Vec::new(),
            turtle: TurtleState::default(),
            current_stmt_id: None,
            current_func_idx: 0,
            pending_input: None,
            steps: 0,
            finished: false,
            error: None,
            last_written: None,
            trace_log: Vec::new(),
            rng_state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn record_trace(&mut self, stmt_text: String, output: String) {
        if self.trace_log.len() >= 2_000 {
            return;
        }
        let mut vars = Vec::new();
        if let Some(frame) = self.call_stack.last() {
            for key in &frame.var_order {
                if let Some(entry) = frame.vars.get(key) {
                    let summary = match &entry.value {
                        Value::Array(_, items) => format!("[{} elem.]", items.len()),
                        Value::Matrix(_, grid) => {
                            let r = grid.len();
                            let c = grid.first().map_or(0, Vec::len);
                            format!("[{r}×{c}]")
                        }
                        Value::Unassigned(_) => "—".into(),
                        other => other.display_string(),
                    };
                    vars.push((entry.display_name.clone(), summary));
                }
            }
        }
        self.trace_log.push(TraceRow {
            step: self.steps,
            stmt_text,
            vars,
            output,
        });
    }

    /// Esporta la Tabella di Traccia in formato CSV (pronto per Excel / Google Fogli).
    pub fn trace_to_csv(&self) -> String {
        let mut var_cols: Vec<String> = Vec::new();
        for row in &self.trace_log {
            for (name, _) in &row.vars {
                if !var_cols.iter().any(|c| c.eq_ignore_ascii_case(name)) {
                    var_cols.push(name.clone());
                }
            }
        }
        let csv_cell = |s: &str| -> String {
            if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains(';') {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        };
        let mut out = String::new();
        let mut header = vec!["Passo".to_string(), "Istruzione".to_string()];
        header.extend(var_cols.iter().cloned());
        header.push("Output".to_string());
        out.push_str(&header.iter().map(|h| csv_cell(h)).collect::<Vec<_>>().join(","));
        out.push('\n');

        for row in &self.trace_log {
            let mut cells = vec![row.step.to_string(), row.stmt_text.clone()];
            for col in &var_cols {
                let val = row
                    .vars
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case(col))
                    .map(|(_, v)| v.as_str())
                    .unwrap_or("");
                cells.push(val.to_string());
            }
            cells.push(row.output.clone());
            out.push_str(&cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
            out.push('\n');
        }
        out
    }

    fn next_random(&mut self, n: i64) -> Result<i64, String> {
        if n <= 0 {
            return Err("Random(n) richiede n > 0.".into());
        }
        // xorshift64*
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        Ok((v % (n as u64)) as i64)
    }

    pub fn submit_input(&mut self, raw: &str) -> Result<(), String> {
        let Some(req) = self.pending_input.clone() else {
            return Ok(());
        };
        let val = Value::parse_input(req.var_type, raw)?;
        let frame = self
            .call_stack
            .last_mut()
            .ok_or("Nessuno stack frame attivo.")?;
        match req.index {
            TargetIndex::Array1D(idx) => {
                let entry = frame
                    .get_mut(&req.var_name)
                    .ok_or_else(|| format!("Array '{}' non dichiarato.", req.var_name))?;
                if let Value::Array(vt, ref mut arr) = entry.value {
                    if idx >= arr.len() {
                        return Err(format!(
                            "Indice array {} fuori intervallo (dimensione {}).",
                            idx,
                            arr.len()
                        ));
                    }
                    arr[idx] = val.coerce_to(vt)?;
                } else {
                    return Err(format!("'{}' non è un array.", req.var_name));
                }
            }
            TargetIndex::Matrix2D(r, c) => {
                let entry = frame
                    .get_mut(&req.var_name)
                    .ok_or_else(|| format!("Matrice '{}' non dichiarata.", req.var_name))?;
                if let Value::Matrix(vt, ref mut grid) = entry.value {
                    let rows = grid.len();
                    let cols = grid.first().map_or(0, Vec::len);
                    if r >= rows || c >= cols {
                        return Err(format!(
                            "Indice matrice [{r}][{c}] fuori intervallo (dimensioni {rows}×{cols})."
                        ));
                    }
                    grid[r][c] = val.coerce_to(vt)?;
                } else {
                    return Err(format!("'{}' non è una matrice 2D.", req.var_name));
                }
            }
            TargetIndex::Scalar => {
                if let Some(entry) = frame.get_mut(&req.var_name) {
                    let vt = entry.var_type;
                    entry.value = val.coerce_to(vt)?;
                } else {
                    frame.declare(&req.var_name, req.var_type, val);
                }
            }
        }
        self.last_written = Some((req.var_name.to_ascii_lowercase(), req.index.clone()));
        let target_label = match &req.index {
            TargetIndex::Scalar => req.var_name.clone(),
            TargetIndex::Array1D(i) => format!("{}[{i}]", req.var_name),
            TargetIndex::Matrix2D(r, c) => format!("{}[{r}][{c}]", req.var_name),
        };
        let input_txt = raw.trim().to_string();
        self.record_trace(format!("Leggi {target_label} ← {input_txt}"), String::new());
        self.console.push(ConsoleEntry {
            kind: ConsoleKind::Input,
            text: input_txt,
            finished_line: true,
        });
        self.pending_input = None;
        Ok(())
    }

    pub fn step(&mut self, program: &Program) -> StepResult {
        if self.finished {
            return StepResult::Finished;
        }
        if self.pending_input.is_some() {
            return StepResult::WaitingInput;
        }
        self.steps += 1;
        if self.steps > 100_000 {
            let msg = "Esecuzione interrotta dopo 100.000 passaggi: possibile ciclo infinito.".to_string();
            self.fail(msg.clone());
            return StepResult::Error(msg);
        }
        if self.call_stack.len() > 256 {
            let msg = "Errore di Stack Overflow: troppe chiamate ricorsive annidate.".to_string();
            self.fail(msg.clone());
            return StepResult::Error(msg);
        }

        loop {
            let Some(top) = self.exec_stack.pop() else {
                self.finished = true;
                self.current_stmt_id = None;
                return StepResult::Finished;
            };

            match top {
                ExecFrame::Block { stmts, next_idx } => {
                    if next_idx >= stmts.len() {
                        continue;
                    }
                    let stmt = stmts[next_idx].clone();
                    if next_idx + 1 < stmts.len() {
                        self.exec_stack.push(ExecFrame::Block {
                            stmts,
                            next_idx: next_idx + 1,
                        });
                    }
                    self.current_stmt_id = Some(stmt.id);
                    if let Some(frame) = self.call_stack.last() {
                        self.current_func_idx = frame.func_idx;
                    }
                    return self.execute_statement(&stmt, program);
                }
                ExecFrame::While {
                    stmt_id,
                    condition,
                    body,
                } => {
                    self.current_stmt_id = Some(stmt_id);
                    match self.eval_expr(&condition, program).and_then(|v| v.as_bool()) {
                        Ok(true) => {
                            self.exec_stack.push(ExecFrame::While {
                                stmt_id,
                                condition,
                                body: body.clone(),
                            });
                            self.exec_stack.push(ExecFrame::Block {
                                stmts: body,
                                next_idx: 0,
                            });
                            return StepResult::Continue;
                        }
                        Ok(false) => {
                            return StepResult::Continue;
                        }
                        Err(e) => {
                            self.fail(e.clone());
                            return StepResult::Error(e);
                        }
                    }
                }
                ExecFrame::Do {
                    stmt_id,
                    condition,
                    body,
                    first_run,
                } => {
                    if first_run {
                        self.exec_stack.push(ExecFrame::Do {
                            stmt_id,
                            condition,
                            body: body.clone(),
                            first_run: false,
                        });
                        self.exec_stack.push(ExecFrame::Block {
                            stmts: body,
                            next_idx: 0,
                        });
                        continue;
                    }
                    self.current_stmt_id = Some(stmt_id);
                    match self.eval_expr(&condition, program).and_then(|v| v.as_bool()) {
                        Ok(true) => {
                            self.exec_stack.push(ExecFrame::Do {
                                stmt_id,
                                condition,
                                body: body.clone(),
                                first_run: false,
                            });
                            self.exec_stack.push(ExecFrame::Block {
                                stmts: body,
                                next_idx: 0,
                            });
                            return StepResult::Continue;
                        }
                        Ok(false) => {
                            return StepResult::Continue;
                        }
                        Err(e) => {
                            self.fail(e.clone());
                            return StepResult::Error(e);
                        }
                    }
                }
                ExecFrame::For {
                    stmt_id,
                    variable,
                    mut end_val,
                    direction,
                    mut step_val,
                    body,
                    initialized,
                    start_expr,
                    end_expr,
                    step_expr,
                } => {
                    self.current_stmt_id = Some(stmt_id);
                    let cur_val = if !initialized {
                        let s = match self.eval_expr(&start_expr, program).and_then(|v| v.as_i64()) {
                            Ok(v) => v,
                            Err(e) => {
                                self.fail(e.clone());
                                return StepResult::Error(e);
                            }
                        };
                        end_val = match self.eval_expr(&end_expr, program).and_then(|v| v.as_i64()) {
                            Ok(v) => v,
                            Err(e) => {
                                self.fail(e.clone());
                                return StepResult::Error(e);
                            }
                        };
                        step_val = if step_expr.trim().is_empty() {
                            1
                        } else {
                            match self.eval_expr(&step_expr, program).and_then(|v| v.as_i64()) {
                                Ok(v) if v > 0 => v,
                                Ok(_) => {
                                    let e = "Il passo del ciclo Per deve essere positivo.".to_string();
                                    self.fail(e.clone());
                                    return StepResult::Error(e);
                                }
                                Err(e) => {
                                    self.fail(e.clone());
                                    return StepResult::Error(e);
                                }
                            }
                        };
                        if let Err(e) = self.assign_scalar(&variable, Value::Integer(s)) {
                            self.fail(e.clone());
                            return StepResult::Error(e);
                        }
                        s
                    } else {
                        let prev = self
                            .call_stack
                            .last()
                            .and_then(|f| f.get(&variable))
                            .and_then(|e| e.value.as_i64().ok())
                            .unwrap_or(0);
                        let next = match direction {
                            ForDirection::Increasing => prev + step_val,
                            ForDirection::Decreasing => prev - step_val,
                        };
                        if let Err(e) = self.assign_scalar(&variable, Value::Integer(next)) {
                            self.fail(e.clone());
                            return StepResult::Error(e);
                        }
                        next
                    };

                    let keep_going = match direction {
                        ForDirection::Increasing => cur_val <= end_val,
                        ForDirection::Decreasing => cur_val >= end_val,
                    };
                    if keep_going {
                        self.exec_stack.push(ExecFrame::For {
                            stmt_id,
                            variable,
                            end_val,
                            direction,
                            step_val,
                            body: body.clone(),
                            initialized: true,
                            start_expr,
                            end_expr,
                            step_expr,
                        });
                        self.exec_stack.push(ExecFrame::Block {
                            stmts: body,
                            next_idx: 0,
                        });
                    }
                    return StepResult::Continue;
                }
                ExecFrame::FunctionCall {
                    func_idx,
                    return_var,
                    return_type,
                    assign_target,
                    body_pushed,
                } => {
                    if !body_pushed {
                        let body = program
                            .functions
                            .get(func_idx)
                            .map(|f| f.body.clone())
                            .unwrap_or_default();
                        self.current_func_idx = func_idx;
                        self.exec_stack.push(ExecFrame::FunctionCall {
                            func_idx,
                            return_var,
                            return_type,
                            assign_target,
                            body_pushed: true,
                        });
                        self.exec_stack.push(ExecFrame::Block {
                            stmts: body,
                            next_idx: 0,
                        });
                        continue;
                    } else {
                        // Funzione terminata: pop frame e restituisci eventuale valore
                        let finished_frame = self.call_stack.pop();
                        if let Some(caller) = self.call_stack.last() {
                            self.current_func_idx = caller.func_idx;
                        }
                        if let (Some(rt), Some((target_var, target_idx))) =
                            (return_type, assign_target)
                        {
                            let ret_val = finished_frame
                                .as_ref()
                                .and_then(|f| f.get(&return_var))
                                .map(|e| e.value.clone())
                                .unwrap_or(Value::Unassigned(rt));
                            if let Err(e) = self.assign_target(&target_var, target_idx, ret_val) {
                                self.fail(e.clone());
                                return StepResult::Error(e);
                            }
                        }
                        continue;
                    }
                }
            }
        }
    }

    fn execute_statement(&mut self, stmt: &Statement, program: &Program) -> StepResult {
        match &stmt.kind {
            StmtKind::Comment { .. } => StepResult::Continue,
            StmtKind::Breakpoint { condition } => {
                if condition.trim().is_empty() {
                    return StepResult::BreakpointHit(stmt.id);
                }
                match self.eval_expr(condition, program).and_then(|v| v.as_bool()) {
                    Ok(true) => StepResult::BreakpointHit(stmt.id),
                    Ok(false) => StepResult::Continue,
                    Err(e) => {
                        self.fail(e.clone());
                        StepResult::Error(e)
                    }
                }
            }
            StmtKind::Declare {
                names,
                var_type,
                is_array,
                array_size,
                array_cols,
            } => {
                if names.is_empty() {
                    let e = "Dichiarazione incompleta: inserisci almeno un nome di variabile.".to_string();
                    self.fail(e.clone());
                    return StepResult::Error(e);
                }
                let arr_dims: Option<(usize, Option<usize>)> = if *is_array {
                    let rows = match self.eval_expr(array_size, program).and_then(|v| v.as_i64()) {
                        Ok(n) if n > 0 && n <= 100_000 => n as usize,
                        Ok(_) => {
                            let e = "La dimensione dell'array deve essere tra 1 e 100.000.".to_string();
                            self.fail(e.clone());
                            return StepResult::Error(e);
                        }
                        Err(e) => {
                            self.fail(e.clone());
                            return StepResult::Error(e);
                        }
                    };
                    if !array_cols.trim().is_empty() {
                        let cols = match self.eval_expr(array_cols, program).and_then(|v| v.as_i64()) {
                            Ok(n) if n > 0 && n <= 100_000 => n as usize,
                            Ok(_) => {
                                let e = "Il numero di colonne della matrice deve essere tra 1 e 100.000.".to_string();
                                self.fail(e.clone());
                                return StepResult::Error(e);
                            }
                            Err(e) => {
                                self.fail(e.clone());
                                return StepResult::Error(e);
                            }
                        };
                        if rows.saturating_mul(cols) > 100_000 {
                            let e = "La matrice supera il limite massimo di 100.000 celle.".to_string();
                            self.fail(e.clone());
                            return StepResult::Error(e);
                        }
                        Some((rows, Some(cols)))
                    } else {
                        Some((rows, None))
                    }
                } else {
                    None
                };
                if let Some(frame) = self.call_stack.last_mut() {
                    for name in names {
                        let clean = name.trim();
                        if clean.is_empty() {
                            continue;
                        }
                        let val = match arr_dims {
                            Some((rows, Some(cols))) => Value::Matrix(
                                *var_type,
                                vec![vec![Value::Unassigned(*var_type); cols]; rows],
                            ),
                            Some((len, None)) => {
                                Value::Array(*var_type, vec![Value::Unassigned(*var_type); len])
                            }
                            None => Value::Unassigned(*var_type),
                        };
                        frame.declare(clean, *var_type, val);
                    }
                }
                StepResult::Continue
            }
            StmtKind::Assign {
                variable,
                expression,
            } => {
                let (var_name, idx_exprs) = match parse_target(variable) {
                    Ok(v) => v,
                    Err(e) => {
                        self.fail(e.clone());
                        return StepResult::Error(e);
                    }
                };
                let idx = match self.eval_target_index(&idx_exprs, program) {
                    Ok(i) => i,
                    Err(e) => {
                        self.fail(e.clone());
                        return StepResult::Error(e);
                    }
                };
                // Supporto chiamata diretta a funzione utente come RHS (es. y = Doppio(x))
                if let Some((fname, args)) = parse_direct_call(expression) {
                    if let Some(fidx) = program
                        .functions
                        .iter()
                        .position(|f| f.name.eq_ignore_ascii_case(&fname))
                    {
                        match self.push_user_function(
                            program,
                            fidx,
                            &args,
                            Some((var_name, idx)),
                        ) {
                            Ok(()) => return StepResult::Continue,
                            Err(e) => {
                                self.fail(e.clone());
                                return StepResult::Error(e);
                            }
                        }
                    }
                }
                match self.eval_expr(expression, program) {
                    Ok(val) => {
                        let val_str = val.display_string();
                        if let Err(e) = self.assign_target(&var_name, idx.clone(), val) {
                            self.fail(e.clone());
                            return StepResult::Error(e);
                        }
                        let lbl = match idx {
                            TargetIndex::Scalar => var_name,
                            TargetIndex::Array1D(i) => format!("{var_name}[{i}]"),
                            TargetIndex::Matrix2D(r, c) => format!("{var_name}[{r}][{c}]"),
                        };
                        self.record_trace(format!("{lbl} = {val_str}"), String::new());
                        StepResult::Continue
                    }
                    Err(e) => {
                        self.fail(e.clone());
                        StepResult::Error(e)
                    }
                }
            }
            StmtKind::Input { variable } => {
                let (var_name, idx_exprs) = match parse_target(variable) {
                    Ok(v) => v,
                    Err(e) => {
                        self.fail(e.clone());
                        return StepResult::Error(e);
                    }
                };
                let idx = match self.eval_target_index(&idx_exprs, program) {
                    Ok(i) => i,
                    Err(e) => {
                        self.fail(e.clone());
                        return StepResult::Error(e);
                    }
                };
                let var_type = self
                    .call_stack
                    .last()
                    .and_then(|f| f.get(&var_name))
                    .map(|e| e.var_type)
                    .unwrap_or(VarType::Real);
                self.pending_input = Some(PendingInput {
                    var_name,
                    index: idx,
                    var_type,
                });
                StepResult::WaitingInput
            }
            StmtKind::Output {
                expression,
                newline,
            } => match self.eval_expr(expression, program) {
                Ok(val) => {
                    let text = val.display_string();
                    self.record_trace(format!("Scrivi {}", expression.trim()), text.clone());
                    if let Some(last) = self.console.last_mut() {
                        if last.kind == ConsoleKind::Output && !last.finished_line {
                            last.text.push_str(&text);
                            last.finished_line = *newline;
                            return StepResult::Continue;
                        }
                    }
                    self.console.push(ConsoleEntry {
                        kind: ConsoleKind::Output,
                        text,
                        finished_line: *newline,
                    });
                    StepResult::Continue
                }
                Err(e) => {
                    self.fail(e.clone());
                    StepResult::Error(e)
                }
            },
            StmtKind::If {
                condition,
                true_branch,
                false_branch,
            } => match self.eval_expr(condition, program).and_then(|v| v.as_bool()) {
                Ok(true) => {
                    if !true_branch.is_empty() {
                        self.exec_stack.push(ExecFrame::Block {
                            stmts: true_branch.clone(),
                            next_idx: 0,
                        });
                    }
                    StepResult::Continue
                }
                Ok(false) => {
                    if !false_branch.is_empty() {
                        self.exec_stack.push(ExecFrame::Block {
                            stmts: false_branch.clone(),
                            next_idx: 0,
                        });
                    }
                    StepResult::Continue
                }
                Err(e) => {
                    self.fail(e.clone());
                    StepResult::Error(e)
                }
            },
            StmtKind::While { condition, body } => {
                self.exec_stack.push(ExecFrame::While {
                    stmt_id: stmt.id,
                    condition: condition.clone(),
                    body: body.clone(),
                });
                StepResult::Continue
            }
            StmtKind::Do { condition, body } => {
                self.exec_stack.push(ExecFrame::Do {
                    stmt_id: stmt.id,
                    condition: condition.clone(),
                    body: body.clone(),
                    first_run: true,
                });
                StepResult::Continue
            }
            StmtKind::For {
                variable,
                start,
                end,
                direction,
                step,
                body,
            } => {
                self.exec_stack.push(ExecFrame::For {
                    stmt_id: stmt.id,
                    variable: variable.clone(),
                    end_val: 0,
                    direction: *direction,
                    step_val: 1,
                    body: body.clone(),
                    initialized: false,
                    start_expr: start.clone(),
                    end_expr: end.clone(),
                    step_expr: step.clone(),
                });
                StepResult::Continue
            }
            StmtKind::Call { expression } => {
                let Some((fname, args)) = parse_direct_call(expression) else {
                    let e = format!("Chiamata non valida: '{}'. Usa NomeFunzione(arg1, ...).", expression);
                    self.fail(e.clone());
                    return StepResult::Error(e);
                };
                let Some(fidx) = program
                    .functions
                    .iter()
                    .position(|f| f.name.eq_ignore_ascii_case(&fname))
                else {
                    let e = format!("Funzione '{}' non trovata.", fname);
                    self.fail(e.clone());
                    return StepResult::Error(e);
                };
                match self.push_user_function(program, fidx, &args, None) {
                    Ok(()) => StepResult::Continue,
                    Err(e) => {
                        self.fail(e.clone());
                        StepResult::Error(e)
                    }
                }
            }
            StmtKind::TurtleForward { distance, pen_down } => {
                match self.eval_expr(distance, program).and_then(|v| v.as_f64()) {
                    Ok(d) => {
                        self.turtle.forward(d, *pen_down);
                        StepResult::Continue
                    }
                    Err(e) => {
                        self.fail(e.clone());
                        StepResult::Error(e)
                    }
                }
            }
            StmtKind::TurtleTurn { angle, direction } => {
                match self.eval_expr(angle, program).and_then(|v| v.as_f64()) {
                    Ok(a) => {
                        self.turtle.turn(a, *direction);
                        StepResult::Continue
                    }
                    Err(e) => {
                        self.fail(e.clone());
                        StepResult::Error(e)
                    }
                }
            }
            StmtKind::TurtleHome => {
                self.turtle.home();
                StepResult::Continue
            }
        }
    }

    fn push_user_function(
        &mut self,
        program: &Program,
        func_idx: usize,
        arg_exprs: &[String],
        assign_target: Option<(String, TargetIndex)>,
    ) -> Result<(), String> {
        let func: &Function = &program.functions[func_idx];
        if arg_exprs.len() != func.params.len() {
            return Err(format!(
                "La funzione '{}' richiede {} parametri, forniti {}.",
                func.name,
                func.params.len(),
                arg_exprs.len()
            ));
        }
        let mut evaluated_args = Vec::with_capacity(arg_exprs.len());
        for expr in arg_exprs {
            evaluated_args.push(self.eval_expr(expr, program)?);
        }
        let mut new_frame = StackFrame::new(func.name.clone(), func_idx);
        for (param, val) in func.params.iter().zip(evaluated_args) {
            let coerced = if param.is_array || param.is_matrix {
                val
            } else {
                val.coerce_to(param.var_type)?
            };
            new_frame.declare(&param.name, param.var_type, coerced);
        }
        if let Some(rt) = func.return_type {
            if !func.return_var.trim().is_empty() {
                new_frame.declare(&func.return_var, rt, Value::Unassigned(rt));
            }
        }
        self.call_stack.push(new_frame);
        self.exec_stack.push(ExecFrame::FunctionCall {
            func_idx,
            return_var: func.return_var.clone(),
            return_type: func.return_type,
            assign_target,
            body_pushed: false,
        });
        Ok(())
    }

    fn eval_target_index(
        &mut self,
        idx_exprs: &[String],
        program: &Program,
    ) -> Result<TargetIndex, String> {
        match idx_exprs.len() {
            0 => Ok(TargetIndex::Scalar),
            1 => {
                let n = self.eval_expr(&idx_exprs[0], program)?.as_i64()?;
                if n < 0 {
                    return Err("L'indice di un array non può essere negativo.".into());
                }
                Ok(TargetIndex::Array1D(n as usize))
            }
            2 => {
                let r = self.eval_expr(&idx_exprs[0], program)?.as_i64()?;
                let c = self.eval_expr(&idx_exprs[1], program)?.as_i64()?;
                if r < 0 || c < 0 {
                    return Err("Gli indici di una matrice non possono essere negativi.".into());
                }
                Ok(TargetIndex::Matrix2D(r as usize, c as usize))
            }
            _ => Err("Sono supportati al massimo 2 indici (vettore 1D o matrice 2D).".into()),
        }
    }

    fn assign_scalar(&mut self, name: &str, val: Value) -> Result<(), String> {
        self.assign_target(name, TargetIndex::Scalar, val)
    }

    fn assign_target(&mut self, name: &str, idx: TargetIndex, val: Value) -> Result<(), String> {
        let frame = self
            .call_stack
            .last_mut()
            .ok_or("Nessuno stack frame attivo.")?;
        match &idx {
            TargetIndex::Array1D(i) => {
                let i = *i;
                let entry = frame
                    .get_mut(name)
                    .ok_or_else(|| format!("Array '{}' non dichiarato.", name))?;
                if let Value::Array(vt, ref mut arr) = entry.value {
                    if i >= arr.len() {
                        return Err(format!(
                            "Indice array {} fuori intervallo (dimensione {}).",
                            i,
                            arr.len()
                        ));
                    }
                    arr[i] = val.coerce_to(vt)?;
                } else {
                    return Err(format!("'{}' non è un array.", name));
                }
            }
            TargetIndex::Matrix2D(r, c) => {
                let (r, c) = (*r, *c);
                let entry = frame
                    .get_mut(name)
                    .ok_or_else(|| format!("Matrice '{}' non dichiarata.", name))?;
                if let Value::Matrix(vt, ref mut grid) = entry.value {
                    let rows = grid.len();
                    let cols = grid.first().map_or(0, Vec::len);
                    if r >= rows || c >= cols {
                        return Err(format!(
                            "Indice matrice [{r}][{c}] fuori intervallo (dimensioni {rows}×{cols})."
                        ));
                    }
                    grid[r][c] = val.coerce_to(vt)?;
                } else {
                    return Err(format!("'{}' non è una matrice 2D.", name));
                }
            }
            TargetIndex::Scalar => {
                if let Some(entry) = frame.get_mut(name) {
                    let vt = entry.var_type;
                    entry.value = val.coerce_to(vt)?;
                } else {
                    // Comodità didattica: consente assegnazione anche se non ancora dichiarata esplicitamente
                    let vt = val.var_type();
                    frame.declare(name, vt, val);
                }
            }
        }
        self.last_written = Some((name.to_ascii_lowercase(), idx));
        Ok(())
    }

    fn fail(&mut self, msg: String) {
        self.error = Some(msg.clone());
        self.finished = true;
        self.console.push(ConsoleEntry {
            kind: ConsoleKind::Error,
            text: msg,
            finished_line: true,
        });
    }

    pub fn eval_expr(&mut self, source: &str, program: &Program) -> Result<Value, String> {
        let tokens = tokenize(source)?;
        let mut parser = ExprParser {
            tokens,
            pos: 0,
            interp: self,
            program,
        };
        let val = parser.parse_or()?;
        if parser.pos < parser.tokens.len() {
            return Err(format!(
                "Token inatteso nell'espressione: {:?}",
                parser.tokens[parser.pos]
            ));
        }
        Ok(val)
    }
}

/// Analizza una destinazione di assegnazione/input: `x`, `arr[i + 1]`, oppure `mat[r][c]`.
fn parse_target(raw: &str) -> Result<(String, Vec<String>), String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("Nome variabile mancante.".into());
    }
    let Some(first_open) = s.find('[') else {
        return Ok((s.to_string(), Vec::new()));
    };
    let name = s[..first_open].trim().to_string();
    if name.is_empty() {
        return Err("Nome array/matrice mancante.".into());
    }
    let mut indices = Vec::new();
    let mut rest = s[first_open..].trim();
    while !rest.is_empty() {
        if !rest.starts_with('[') {
            return Err("Sintassi indice non valida (atteso '[').".into());
        }
        let mut depth = 0i32;
        let mut close_pos = None;
        for (i, ch) in rest.char_indices() {
            match ch {
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        close_pos = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = close_pos else {
            return Err("Parentesi quadra di chiusura mancante nell'indice.".into());
        };
        let idx = rest[1..end].trim().to_string();
        if idx.is_empty() {
            return Err("Indice mancante tra le parentesi quadre.".into());
        }
        indices.push(idx);
        rest = rest[end + 1..].trim();
    }
    if indices.len() > 2 {
        return Err("Sono supportati al massimo 2 indici (vettore 1D o matrice 2D).".into());
    }
    Ok((name, indices))
}

/// Riconosce una chiamata diretta del tipo `NomeFunzione(a, b)`.
fn parse_direct_call(raw: &str) -> Option<(String, Vec<String>)> {
    let s = raw.trim();
    let open = s.find('(')?;
    if !s.ends_with(')') {
        return None;
    }
    let name = s[..open].trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    let inner = s[open + 1..s.len() - 1].trim();
    if inner.is_empty() {
        return Some((name.to_string(), Vec::new()));
    }
    let mut args = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut start = 0usize;
    for (i, ch) in inner.char_indices() {
        match ch {
            '"' => in_str = !in_str,
            '(' | '[' if !in_str => depth += 1,
            ')' | ']' if !in_str => depth -= 1,
            ',' if !in_str && depth == 0 => {
                args.push(inner[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(inner[start..].trim().to_string());
    Some((name.to_string(), args))
}

// =============================================================================
// Tokenizer & Recursive Descent Expression Parser (Manuale pp. 36-39)
// =============================================================================

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Int(i64),
    Real(f64),
    Str(String),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Amp,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
    And,
    Or,
    Not,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '(' => { out.push(Tok::LParen); i += 1; }
            ')' => { out.push(Tok::RParen); i += 1; }
            '[' => { out.push(Tok::LBracket); i += 1; }
            ']' => { out.push(Tok::RBracket); i += 1; }
            ',' => { out.push(Tok::Comma); i += 1; }
            '+' => { out.push(Tok::Plus); i += 1; }
            '-' => { out.push(Tok::Minus); i += 1; }
            '*' | '×' => { out.push(Tok::Star); i += 1; }
            '/' | '÷' => { out.push(Tok::Slash); i += 1; }
            '%' => { out.push(Tok::Percent); i += 1; }
            '^' => { out.push(Tok::Caret); i += 1; }
            '≤' => { out.push(Tok::Lte); i += 1; }
            '≥' => { out.push(Tok::Gte); i += 1; }
            '≠' => { out.push(Tok::Neq); i += 1; }
            '¬' => { out.push(Tok::Not); i += 1; }
            '∧' => { out.push(Tok::And); i += 1; }
            '∨' => { out.push(Tok::Or); i += 1; }
            'π' => { out.push(Tok::Ident("pi".into())); i += 1; }
            '&' => {
                if chars.get(i + 1) == Some(&'&') {
                    out.push(Tok::And);
                    i += 2;
                } else {
                    out.push(Tok::Amp);
                    i += 1;
                }
            }
            '|' => {
                if chars.get(i + 1) == Some(&'|') {
                    out.push(Tok::Or);
                    i += 2;
                } else {
                    return Err("Usa '||' oppure 'or' per l'OR logico.".into());
                }
            }
            '=' => {
                if chars.get(i + 1) == Some(&'=') {
                    i += 2;
                } else {
                    i += 1;
                }
                out.push(Tok::Eq);
            }
            '!' => {
                if chars.get(i + 1) == Some(&'=') {
                    out.push(Tok::Neq);
                    i += 2;
                } else {
                    out.push(Tok::Not);
                    i += 1;
                }
            }
            '<' => {
                if chars.get(i + 1) == Some(&'=') {
                    out.push(Tok::Lte);
                    i += 2;
                } else if chars.get(i + 1) == Some(&'>') {
                    out.push(Tok::Neq);
                    i += 2;
                } else {
                    out.push(Tok::Lt);
                    i += 1;
                }
            }
            '>' => {
                if chars.get(i + 1) == Some(&'=') {
                    out.push(Tok::Gte);
                    i += 2;
                } else {
                    out.push(Tok::Gt);
                    i += 1;
                }
            }
            '"' | '“' => {
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '"' || chars[i] == '”' {
                        i += 1;
                        closed = true;
                        break;
                    }
                    s.push(chars[i]);
                    i += 1;
                }
                if !closed {
                    return Err("Manca la virgoletta di chiusura della stringa.".into());
                }
                out.push(Tok::Str(s));
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = i;
                let mut has_dot = c == '.';
                i += 1;
                while i < chars.len() && (chars[i].is_ascii_digit() || (!has_dot && chars[i] == '.'))
                {
                    if chars[i] == '.' {
                        has_dot = true;
                    }
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                if has_dot {
                    let v = text.parse::<f64>().map_err(|_| format!("Numero non valido: {text}"))?;
                    out.push(Tok::Real(v));
                } else {
                    let v = text.parse::<i64>().map_err(|_| format!("Intero non valido: {text}"))?;
                    out.push(Tok::Int(v));
                }
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = i;
                i += 1;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                match word.to_ascii_lowercase().as_str() {
                    "and" => out.push(Tok::And),
                    "or" => out.push(Tok::Or),
                    "not" => out.push(Tok::Not),
                    "mod" => out.push(Tok::Percent),
                    _ => out.push(Tok::Ident(word)),
                }
            }
            other => return Err(format!("Carattere non riconosciuto nell'espressione: '{other}'.")),
        }
    }
    if out.is_empty() {
        return Err("Espressione vuota.".into());
    }
    Ok(out)
}

struct ExprParser<'a> {
    tokens: Vec<Tok>,
    pos: usize,
    interp: &'a mut Interpreter,
    program: &'a Program,
}

impl<'a> ExprParser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    // Precedenza 1: OR (||, or, ∨)
    fn parse_or(&mut self) -> Result<Value, String> {
        let mut left = self.parse_and()?;
        while matches!(self.peek(), Some(Tok::Or)) {
            self.pos += 1;
            let right = self.parse_and()?;
            left = Value::Boolean(left.as_bool()? || right.as_bool()?);
        }
        Ok(left)
    }

    // Precedenza 2: AND (&&, and, ∧)
    fn parse_and(&mut self) -> Result<Value, String> {
        let mut left = self.parse_relational()?;
        while matches!(self.peek(), Some(Tok::And)) {
            self.pos += 1;
            let right = self.parse_relational()?;
            left = Value::Boolean(left.as_bool()? && right.as_bool()?);
        }
        Ok(left)
    }

    // Precedenza 3: Relazionali (==, =, !=, <>, <, <=, >, >=)
    fn parse_relational(&mut self) -> Result<Value, String> {
        let left = self.parse_concat()?;
        let op = match self.peek() {
            Some(Tok::Eq) => Some(Tok::Eq),
            Some(Tok::Neq) => Some(Tok::Neq),
            Some(Tok::Lt) => Some(Tok::Lt),
            Some(Tok::Lte) => Some(Tok::Lte),
            Some(Tok::Gt) => Some(Tok::Gt),
            Some(Tok::Gte) => Some(Tok::Gte),
            _ => None,
        };
        if let Some(op) = op {
            self.pos += 1;
            let right = self.parse_concat()?;
            return compare_values(&left, &op, &right);
        }
        Ok(left)
    }

    // Precedenza 4: Concatenazione (&)
    fn parse_concat(&mut self) -> Result<Value, String> {
        let mut left = self.parse_add()?;
        while matches!(self.peek(), Some(Tok::Amp)) {
            self.pos += 1;
            let right = self.parse_add()?;
            left = Value::String(format!("{}{}", left.display_string(), right.display_string()));
        }
        Ok(left)
    }

    // Precedenza 5: Addizione e sottrazione (+, -)
    fn parse_add(&mut self) -> Result<Value, String> {
        let mut left = self.parse_mul()?;
        loop {
            match self.peek() {
                Some(Tok::Plus) => {
                    self.pos += 1;
                    let right = self.parse_mul()?;
                    left = match (&left, &right) {
                        (Value::Integer(a), Value::Integer(b)) => Value::Integer(a + b),
                        (Value::String(a), _) => {
                            Value::String(format!("{a}{}", right.display_string()))
                        }
                        (_, Value::String(b)) => {
                            Value::String(format!("{}{b}", left.display_string()))
                        }
                        _ => Value::Real(left.as_f64()? + right.as_f64()?),
                    };
                }
                Some(Tok::Minus) => {
                    self.pos += 1;
                    let right = self.parse_mul()?;
                    left = match (&left, &right) {
                        (Value::Integer(a), Value::Integer(b)) => Value::Integer(a - b),
                        _ => Value::Real(left.as_f64()? - right.as_f64()?),
                    };
                }
                _ => break,
            }
        }
        Ok(left)
    }

    // Precedenza 6: Moltiplicazione, divisione, modulo (*, /, %, mod)
    fn parse_mul(&mut self) -> Result<Value, String> {
        let mut left = self.parse_power()?;
        loop {
            match self.peek() {
                Some(Tok::Star) => {
                    self.pos += 1;
                    let right = self.parse_power()?;
                    left = match (&left, &right) {
                        (Value::Integer(a), Value::Integer(b)) => Value::Integer(a * b),
                        _ => Value::Real(left.as_f64()? * right.as_f64()?),
                    };
                }
                Some(Tok::Slash) => {
                    self.pos += 1;
                    let right = self.parse_power()?;
                    let d = right.as_f64()?;
                    if d == 0.0 {
                        return Err("Divisione per zero.".into());
                    }
                    // Come da manuale p. 37: "La divisione ritorna sempre un numero reale"
                    left = Value::Real(left.as_f64()? / d);
                }
                Some(Tok::Percent) => {
                    self.pos += 1;
                    let right = self.parse_power()?;
                    let b = right.as_i64()?;
                    if b == 0 {
                        return Err("Modulo per zero.".into());
                    }
                    left = Value::Integer(left.as_i64()? % b);
                }
                _ => break,
            }
        }
        Ok(left)
    }

    // Precedenza 7: Potenza (^)
    fn parse_power(&mut self) -> Result<Value, String> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Tok::Caret)) {
            self.pos += 1;
            let exp = self.parse_power()?;
            return Ok(Value::Real(base.as_f64()?.powf(exp.as_f64()?)));
        }
        Ok(base)
    }

    // Precedenza 8: Unari (-, +, !, not)
    fn parse_unary(&mut self) -> Result<Value, String> {
        match self.peek() {
            Some(Tok::Minus) => {
                self.pos += 1;
                let v = self.parse_unary()?;
                match v {
                    Value::Integer(n) => Ok(Value::Integer(-n)),
                    _ => Ok(Value::Real(-v.as_f64()?)),
                }
            }
            Some(Tok::Plus) => {
                self.pos += 1;
                self.parse_unary()
            }
            Some(Tok::Not) => {
                self.pos += 1;
                let v = self.parse_unary()?;
                Ok(Value::Boolean(!v.as_bool()?))
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<Value, String> {
        let tok = self
            .peek()
            .cloned()
            .ok_or_else(|| "Espressione incompleta.".to_string())?;
        match tok {
            Tok::Int(n) => {
                self.pos += 1;
                Ok(Value::Integer(n))
            }
            Tok::Real(r) => {
                self.pos += 1;
                Ok(Value::Real(r))
            }
            Tok::Str(s) => {
                self.pos += 1;
                Ok(Value::String(s))
            }
            Tok::LParen => {
                self.pos += 1;
                let v = self.parse_or()?;
                if !matches!(self.peek(), Some(Tok::RParen)) {
                    return Err("Manca una parentesi di chiusura ')'.".into());
                }
                self.pos += 1;
                Ok(v)
            }
            Tok::Ident(name) => {
                self.pos += 1;
                // Chiamata di funzione predefinita?
                if matches!(self.peek(), Some(Tok::LParen)) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Tok::RParen)) {
                        loop {
                            args.push(self.parse_or()?);
                            if matches!(self.peek(), Some(Tok::Comma)) {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.peek(), Some(Tok::RParen)) {
                        return Err(format!("Manca ')' nella chiamata a {name}."));
                    }
                    self.pos += 1;
                    return self.call_builtin(&name, &args);
                }

                // Costanti predefinite (Manuale p. 39)
                match name.to_ascii_lowercase().as_str() {
                    "true" | "vero" => return Ok(Value::Boolean(true)),
                    "false" | "falso" => return Ok(Value::Boolean(false)),
                    "pi" => return Ok(Value::Real(PI)),
                    _ => {}
                }

                // Accesso array/matrice: arr[idx] oppure mat[r][c]
                if matches!(self.peek(), Some(Tok::LBracket)) {
                    self.pos += 1;
                    let idx1 = self.parse_or()?.as_i64()?;
                    if !matches!(self.peek(), Some(Tok::RBracket)) {
                        return Err(format!("Manca ']' nell'accesso a {name}."));
                    }
                    self.pos += 1;
                    if idx1 < 0 {
                        return Err("Indice negativo.".into());
                    }
                    // Controlla se segue un secondo indice `[c]` per Matrice 2D
                    if matches!(self.peek(), Some(Tok::LBracket)) {
                        self.pos += 1;
                        let idx2 = self.parse_or()?.as_i64()?;
                        if !matches!(self.peek(), Some(Tok::RBracket)) {
                            return Err(format!("Manca ']' nel secondo indice della matrice {name}."));
                        }
                        self.pos += 1;
                        if idx2 < 0 {
                            return Err("Indice di colonna negativo.".into());
                        }
                        let entry = self
                            .interp
                            .call_stack
                            .last()
                            .and_then(|f| f.get(&name))
                            .ok_or_else(|| format!("Matrice '{name}' non dichiarata."))?;
                        if let Value::Matrix(_, grid) = &entry.value {
                            let r = idx1 as usize;
                            let c = idx2 as usize;
                            let rows = grid.len();
                            let cols = grid.first().map_or(0, Vec::len);
                            return grid.get(r).and_then(|row| row.get(c)).cloned().ok_or_else(|| {
                                format!(
                                    "Indice [{r}][{c}] fuori intervallo per '{name}' (dimensioni {rows}×{cols})."
                                )
                            });
                        }
                        return Err(format!("'{name}' non è una matrice 2D."));
                    }
                    let entry = self
                        .interp
                        .call_stack
                        .last()
                        .and_then(|f| f.get(&name))
                        .ok_or_else(|| format!("Array '{name}' non dichiarato."))?;
                    if let Value::Array(_, items) = &entry.value {
                        let i = idx1 as usize;
                        return items.get(i).cloned().ok_or_else(|| {
                            format!(
                                "Indice {i} fuori intervallo per '{name}' (dimensione {}).",
                                items.len()
                            )
                        });
                    }
                    return Err(format!("'{name}' non è un array."));
                }

                // Lookup variabile nello stack frame corrente
                let entry = self
                    .interp
                    .call_stack
                    .last()
                    .and_then(|f| f.get(&name))
                    .ok_or_else(|| format!("La variabile '{name}' non è stata dichiarata."))?;
                if matches!(entry.value, Value::Unassigned(_)) {
                    return Err(format!("La variabile '{name}' non ha ancora un valore."));
                }
                Ok(entry.value.clone())
            }
            other => Err(format!("Elemento inatteso nell'espressione: {other:?}")),
        }
    }

    fn call_builtin(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        let lower = name.to_ascii_lowercase();
        let need = |n: usize| -> Result<(), String> {
            if args.len() != n {
                Err(format!("{name} richiede {n} argomento/i."))
            } else {
                Ok(())
            }
        };
        match lower.as_str() {
            "abs" => {
                need(1)?;
                match &args[0] {
                    Value::Integer(n) => Ok(Value::Integer(n.abs())),
                    v => Ok(Value::Real(v.as_f64()?.abs())),
                }
            }
            "sqrt" => {
                need(1)?;
                let x = args[0].as_f64()?;
                if x < 0.0 {
                    return Err("Sqrt di un numero negativo.".into());
                }
                Ok(Value::Real(x.sqrt()))
            }
            "sin" => { need(1)?; Ok(Value::Real(args[0].as_f64()?.sin())) }
            "cos" => { need(1)?; Ok(Value::Real(args[0].as_f64()?.cos())) }
            "tan" => { need(1)?; Ok(Value::Real(args[0].as_f64()?.tan())) }
            "arcsin" => { need(1)?; Ok(Value::Real(args[0].as_f64()?.asin())) }
            "arccos" => { need(1)?; Ok(Value::Real(args[0].as_f64()?.acos())) }
            "arctan" => { need(1)?; Ok(Value::Real(args[0].as_f64()?.atan())) }
            "int" => { need(1)?; Ok(Value::Integer(args[0].as_f64()?.trunc() as i64)) }
            "ln" | "log" => {
                need(1)?;
                let x = args[0].as_f64()?;
                if x <= 0.0 {
                    return Err("Logaritmo definito solo per numeri positivi.".into());
                }
                Ok(Value::Real(x.ln()))
            }
            "log10" => {
                need(1)?;
                let x = args[0].as_f64()?;
                if x <= 0.0 {
                    return Err("Log10 definito solo per numeri positivi.".into());
                }
                Ok(Value::Real(x.log10()))
            }
            "sgn" => {
                need(1)?;
                let x = args[0].as_f64()?;
                Ok(Value::Integer(if x > 0.0 { 1 } else if x < 0.0 { -1 } else { 0 }))
            }
            "len" => {
                need(1)?;
                Ok(Value::Integer(args[0].display_string().chars().count() as i64))
            }
            "char" => {
                need(2)?;
                let s = args[0].display_string();
                let i = args[1].as_i64()?;
                if i < 0 {
                    return Err("Indice carattere negativo in Char(s, i).".into());
                }
                let ch = s
                    .chars()
                    .nth(i as usize)
                    .ok_or_else(|| format!("Indice {i} fuori dalla lunghezza di \"{s}\"."))?;
                Ok(Value::String(ch.to_string()))
            }
            "tochar" => {
                need(1)?;
                let code = args[0].as_i64()? as u32;
                let ch = char::from_u32(code).ok_or("Codice carattere non valido.")?;
                Ok(Value::String(ch.to_string()))
            }
            "tocode" => {
                need(1)?;
                let s = args[0].display_string();
                let ch = s.chars().next().ok_or("Stringa vuota in ToCode.")?;
                Ok(Value::Integer(ch as i64))
            }
            "tofixed" => {
                need(2)?;
                let r = args[0].as_f64()?;
                let digits = args[1].as_i64()?.clamp(0, 12) as usize;
                Ok(Value::String(format!("{r:.digits$}")))
            }
            "tointeger" => {
                need(1)?;
                let s = args[0].display_string();
                let n = s
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| format!("Impossibile convertire '{s}' in Intero."))?;
                Ok(Value::Integer(n.trunc() as i64))
            }
            "toreal" => {
                need(1)?;
                let s = args[0].display_string();
                let r = s
                    .trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .map_err(|_| format!("Impossibile convertire '{s}' in Reale."))?;
                Ok(Value::Real(r))
            }
            "tostring" => {
                need(1)?;
                Ok(Value::String(args[0].display_string()))
            }
            "random" => {
                need(1)?;
                let n = args[0].as_i64()?;
                Ok(Value::Integer(self.interp.next_random(n)?))
            }
            "size" => {
                need(1)?;
                match &args[0] {
                    Value::Array(_, items) => Ok(Value::Integer(items.len() as i64)),
                    Value::Matrix(_, grid) => {
                        let rows = grid.len();
                        let cols = grid.first().map_or(0, Vec::len);
                        Ok(Value::Integer((rows * cols) as i64))
                    }
                    _ => Err("Size(a) richiede un array o una matrice.".into()),
                }
            }
            "rows" | "righe" => {
                need(1)?;
                match &args[0] {
                    Value::Matrix(_, grid) => Ok(Value::Integer(grid.len() as i64)),
                    Value::Array(_, items) => Ok(Value::Integer(items.len() as i64)),
                    _ => Err("Rows(m) richiede una matrice 2D.".into()),
                }
            }
            "cols" | "colonne" => {
                need(1)?;
                match &args[0] {
                    Value::Matrix(_, grid) => {
                        let cols = grid.first().map_or(0, Vec::len);
                        Ok(Value::Integer(cols as i64))
                    }
                    _ => Err("Cols(m) richiede una matrice 2D.".into()),
                }
            }
            _ => {
                // Valutazione sincrona di una funzione utente dentro un'espressione!
                if let Some(fidx) = self
                    .program
                    .functions
                    .iter()
                    .position(|f| f.name.eq_ignore_ascii_case(name))
                {
                    let func = &self.program.functions[fidx];
                    if args.len() != func.params.len() {
                        return Err(format!(
                            "La funzione '{}' richiede {} parametri.",
                            func.name,
                            func.params.len()
                        ));
                    }
                    let mut sub = Interpreter::start(self.program);
                    sub.rng_state = self.interp.rng_state;
                    let mut frame = StackFrame::new(func.name.clone(), fidx);
                    for (p, v) in func.params.iter().zip(args.iter().cloned()) {
                        let coerced = if p.is_array || p.is_matrix {
                            v
                        } else {
                            v.coerce_to(p.var_type)?
                        };
                        frame.declare(&p.name, p.var_type, coerced);
                    }
                    if let Some(rt) = func.return_type {
                        if !func.return_var.trim().is_empty() {
                            frame.declare(&func.return_var, rt, Value::Unassigned(rt));
                        }
                    }
                    sub.call_stack = vec![frame];
                    sub.exec_stack = vec![ExecFrame::Block {
                        stmts: func.body.clone(),
                        next_idx: 0,
                    }];
                    loop {
                        match sub.step(self.program) {
                            StepResult::Continue => {}
                            StepResult::Finished => break,
                            StepResult::Error(e) => return Err(e),
                            StepResult::WaitingInput => {
                                return Err("Input non supportato dentro una chiamata in espressione.".into());
                            }
                            StepResult::BreakpointHit(_) => {}
                        }
                    }
                    self.interp.rng_state = sub.rng_state;
                    self.interp.console.extend(sub.console);
                    if let Some(rt) = func.return_type {
                        let rv = sub
                            .call_stack
                            .last()
                            .and_then(|f| f.get(&func.return_var))
                            .map(|e| e.value.clone())
                            .unwrap_or(Value::Unassigned(rt));
                        return Ok(rv);
                    }
                    return Err(format!("La procedura '{}' non restituisce un valore.", func.name));
                }
                Err(format!("Funzione sconosciuta: '{name}'."))
            }
        }
    }
}

fn compare_values(left: &Value, op: &Tok, right: &Value) -> Result<Value, String> {
    let res = match (left, right) {
        (Value::Integer(a), Value::Integer(b)) => match op {
            Tok::Eq => a == b,
            Tok::Neq => a != b,
            Tok::Lt => a < b,
            Tok::Lte => a <= b,
            Tok::Gt => a > b,
            Tok::Gte => a >= b,
            _ => unreachable!(),
        },
        (Value::Integer(_) | Value::Real(_), Value::Integer(_) | Value::Real(_)) => {
            let a = left.as_f64()?;
            let b = right.as_f64()?;
            match op {
                Tok::Eq => (a - b).abs() < 1e-12,
                Tok::Neq => (a - b).abs() >= 1e-12,
                Tok::Lt => a < b,
                Tok::Lte => a <= b,
                Tok::Gt => a > b,
                Tok::Gte => a >= b,
                _ => unreachable!(),
            }
        }
        (Value::String(a), Value::String(b)) => match op {
            Tok::Eq => a == b,
            Tok::Neq => a != b,
            Tok::Lt => a < b,
            Tok::Lte => a <= b,
            Tok::Gt => a > b,
            Tok::Gte => a >= b,
            _ => unreachable!(),
        },
        (Value::Boolean(a), Value::Boolean(b)) => match op {
            Tok::Eq => a == b,
            Tok::Neq => a != b,
            _ => return Err("I booleani supportano solo == e !=.".into()),
        },
        _ => return Err("Impossibile confrontare valori di tipo diverso.".into()),
    };
    Ok(Value::Boolean(res))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_flowgorithm_operators_and_builtins() {
        let prog = Program::new();
        let mut interp = Interpreter::start(&prog);
        assert_eq!(interp.eval_expr("1 + 3 ^ 2", &prog).unwrap(), Value::Real(10.0));
        assert_eq!(interp.eval_expr("10 mod 3", &prog).unwrap(), Value::Integer(1));
        assert_eq!(interp.eval_expr("10 % 3", &prog).unwrap(), Value::Integer(1));
        assert_eq!(
            interp.eval_expr("\"Ciao \" & 42", &prog).unwrap(),
            Value::String("Ciao 42".into())
        );
        assert_eq!(
            interp.eval_expr("Len(\"casa\")", &prog).unwrap(),
            Value::Integer(4)
        );
        assert_eq!(
            interp.eval_expr("Char(\"casa\", 1)", &prog).unwrap(),
            Value::String("a".into())
        );
        assert_eq!(
            interp.eval_expr("ToFixed(123.456, 1)", &prog).unwrap(),
            Value::String("123.5".into())
        );
        assert_eq!(
            interp.eval_expr("5 > 3 and not (2 == 4)", &prog).unwrap(),
            Value::Boolean(true)
        );
    }

    #[test]
    fn runs_example_sum_loop_end_to_end() {
        let prog = Program::example_sum_loop();
        let mut interp = Interpreter::start(&prog);
        loop {
            match interp.step(&prog) {
                StepResult::Continue => {}
                StepResult::WaitingInput => {
                    interp.submit_input("5").unwrap();
                }
                StepResult::Finished => break,
                other => panic!("esito inatteso: {other:?}"),
            }
        }
        assert!(interp.console.iter().any(|c| c.text.contains("15")));
    }

    #[test]
    fn runs_turtle_star_and_produces_segments() {
        let prog = Program::example_turtle_star();
        let mut interp = Interpreter::start(&prog);
        while !matches!(interp.step(&prog), StepResult::Finished) {}
        assert_eq!(interp.turtle.segments.len(), 36);
        assert!(interp.turtle.used);
    }

    #[test]
    fn supports_arrays_user_functions_and_conditional_breakpoints() {
        use crate::model::Parameter;
        let mut prog = Program::new();
        let mut f_double = Function {
            name: "Doppio".into(),
            params: vec![Parameter {
                name: "x".into(),
                var_type: VarType::Integer,
                is_array: false,
                is_matrix: false,
            }],
            return_type: Some(VarType::Integer),
            return_var: "ris".into(),
            body: Vec::new(),
        };
        let s1 = prog.alloc_id();
        f_double.body.push(Statement::new(
            s1,
            StmtKind::Assign {
                variable: "ris".into(),
                expression: "x * 2".into(),
            },
        ));
        prog.functions.push(f_double);

        let a_decl = prog.alloc_id();
        let a_set = prog.alloc_id();
        let r_decl = prog.alloc_id();
        let r_call = prog.alloc_id();
        let bp = prog.alloc_id();
        let out = prog.alloc_id();
        prog.functions[0].body = vec![
            Statement::new(
                a_decl,
                StmtKind::Declare {
                    names: vec!["v".into()],
                    var_type: VarType::Integer,
                    is_array: true,
                    array_size: "3".into(),
                    array_cols: String::new(),
                },
            ),
            Statement::new(
                a_set,
                StmtKind::Assign {
                    variable: "v[1]".into(),
                    expression: "7".into(),
                },
            ),
            Statement::new(
                r_decl,
                StmtKind::Declare {
                    names: vec!["res".into()],
                    var_type: VarType::Integer,
                    is_array: false,
                    array_size: String::new(),
                    array_cols: String::new(),
                },
            ),
            Statement::new(
                r_call,
                StmtKind::Assign {
                    variable: "res".into(),
                    expression: "Doppio(v[1])".into(),
                },
            ),
            Statement::new(
                bp,
                StmtKind::Breakpoint {
                    condition: "res == 14".into(),
                },
            ),
            Statement::new(
                out,
                StmtKind::Output {
                    expression: "res & \"-\" & Size(v)".into(),
                    newline: true,
                },
            ),
        ];

        let mut interp = Interpreter::start(&prog);
        let mut hit_bp = false;
        loop {
            match interp.step(&prog) {
                StepResult::Continue => {}
                StepResult::BreakpointHit(id) => {
                    assert_eq!(id, bp);
                    hit_bp = true;
                }
                StepResult::Finished => break,
                other => panic!("esito inatteso: {other:?}"),
            }
        }
        assert!(hit_bp);
        assert_eq!(interp.console.last().unwrap().text, "14-3");
    }

    fn run_with_inputs(prog: &Program, inputs: &[&str]) -> Vec<String> {
        let mut interp = Interpreter::start(prog);
        let mut idx = 0usize;
        loop {
            match interp.step(prog) {
                StepResult::Continue | StepResult::BreakpointHit(_) => {}
                StepResult::WaitingInput => {
                    let val = inputs
                        .get(idx)
                        .unwrap_or_else(|| panic!("Input #{idx} mancante nel test"));
                    idx += 1;
                    interp.submit_input(val).unwrap();
                }
                StepResult::Finished => break,
                StepResult::Error(e) => panic!("Errore esecuzione imprevisto: {e}"),
            }
        }
        interp.console.into_iter().map(|c| c.text).collect()
    }

    #[test]
    fn executes_all_new_school_examples_correctly() {
        let out_even = run_with_inputs(&Program::example_even_odd(), &["42"]);
        assert_eq!(out_even.last().unwrap(), "42 è PARI");

        let out_odd = run_with_inputs(&Program::example_even_odd(), &["7"]);
        assert_eq!(out_odd.last().unwrap(), "7 è DISPARI");

        let out_max = run_with_inputs(&Program::example_max_of_n(), &["4", "3", "12.5", "-2", "9"]);
        assert_eq!(out_max.last().unwrap(), "Il valore massimo è: 12.5");

        let out_avg = run_with_inputs(&Program::example_array_average(), &["3", "6", "8", "10"]);
        assert_eq!(out_avg.last().unwrap(), "La media dei voti è: 8.0");

        let out_mat = run_with_inputs(&Program::example_matrix_2d(), &[]);
        assert_eq!(
            out_mat.last().unwrap(),
            "Somma diagonale principale (3x3): 14"
        );
    }

    #[test]
    fn records_trace_table_and_last_written_matrix_cell() {
        let prog = Program::example_matrix_2d();
        let mut interp = Interpreter::start(&prog);
        let mut saw_matrix_write = false;
        while !matches!(interp.step(&prog), StepResult::Finished) {
            if matches!(
                interp.last_written,
                Some((ref name, TargetIndex::Matrix2D(2, 2))) if name == "mat"
            ) {
                saw_matrix_write = true;
            }
        }
        assert!(saw_matrix_write);
        assert!(!interp.trace_log.is_empty());
        let csv = interp.trace_to_csv();
        assert!(csv.starts_with("Passo,Istruzione,"));
        assert!(csv.contains("mat[2][2] = 9"));
        assert!(csv.contains("Somma diagonale principale (3x3): 14"));
    }
}
