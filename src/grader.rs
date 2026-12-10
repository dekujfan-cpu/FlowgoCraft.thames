use crate::eval::{ConsoleKind, Interpreter, StepResult};
use crate::model::Program;
use serde_json::{json, Value};

#[derive(Clone, Debug)]
pub struct TestCase {
    pub name: String,
    pub inputs: Vec<String>,
    /// Tutte queste sottostringhe devono comparire nell'output complessivo (case-insensitive).
    pub expected_contains: Vec<String>,
    /// Se impostato, l'ultima riga prodotta in Console deve coincidere (trimmed, case-insensitive).
    pub expected_last_line: Option<String>,
}

#[derive(Clone, Debug)]
pub struct TestSuite {
    pub title: String,
    pub cases: Vec<TestCase>,
}

#[derive(Clone, Debug)]
pub struct CaseResult {
    pub name: String,
    pub passed: bool,
    pub actual_output: String,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct SuiteReport {
    pub passed: usize,
    pub total: usize,
    pub results: Vec<CaseResult>,
}

#[derive(Clone, Debug)]
pub struct StudentGradeRow {
    pub file: String,
    pub passed: usize,
    pub total: usize,
    pub error: Option<String>,
}

impl TestSuite {
    pub fn empty() -> Self {
        Self {
            title: "Suite di test".into(),
            cases: vec![TestCase {
                name: "Test 1".into(),
                inputs: vec!["5".into()],
                expected_contains: vec!["15".into()],
                expected_last_line: None,
            }],
        }
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let root: Value =
            serde_json::from_str(text).map_err(|e| format!("JSON test suite non valido: {e}"))?;
        let title = root
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Suite di test")
            .to_string();
        let arr = root
            .get("cases")
            .and_then(Value::as_array)
            .ok_or("Campo 'cases' (array) mancante nel file .fctest.json.")?;
        let mut cases = Vec::with_capacity(arr.len());
        for (idx, item) in arr.iter().enumerate() {
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("Test {}", idx + 1));
            let inputs = item
                .get("inputs")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|v| match v {
                            Value::String(s) => s.clone(),
                            other => other.to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let expected_contains = item
                .get("expected_contains")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|v| match v {
                            Value::String(s) => s.clone(),
                            other => other.to_string(),
                        })
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let expected_last_line = item
                .get("expected_last_line")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            cases.push(TestCase {
                name,
                inputs,
                expected_contains,
                expected_last_line,
            });
        }
        Ok(Self { title, cases })
    }

    pub fn to_json_pretty(&self) -> String {
        let cases_json: Vec<Value> = self
            .cases
            .iter()
            .map(|c| {
                let mut obj = json!({
                    "name": c.name,
                    "inputs": c.inputs,
                    "expected_contains": c.expected_contains,
                });
                if let Some(last) = &c.expected_last_line {
                    if !last.trim().is_empty() {
                        obj["expected_last_line"] = Value::String(last.clone());
                    }
                }
                obj
            })
            .collect();
        let root = json!({
            "title": self.title,
            "cases": cases_json,
        });
        serde_json::to_string_pretty(&root).unwrap_or_default()
    }
}

/// Esegue tutti i casi di test di una `TestSuite` su un `Program` con limite anti-loop infinito.
pub fn run_test_suite(program: &Program, suite: &TestSuite) -> SuiteReport {
    let mut results = Vec::with_capacity(suite.cases.len());
    let mut passed = 0usize;

    for case in &suite.cases {
        let res = run_single_case(program, case);
        if res.passed {
            passed += 1;
        }
        results.push(res);
    }

    SuiteReport {
        passed,
        total: suite.cases.len(),
        results,
    }
}

fn run_single_case(program: &Program, case: &TestCase) -> CaseResult {
    const MAX_STEPS: usize = 50_000;
    let mut interp = Interpreter::start(program);
    let mut input_idx = 0usize;

    loop {
        if interp.steps >= MAX_STEPS {
            return CaseResult {
                name: case.name.clone(),
                passed: false,
                actual_output: collect_output(&interp),
                reason: format!("Interrotto dopo {MAX_STEPS} passi (possibile ciclo infinito)."),
            };
        }
        match interp.step(program) {
            StepResult::Continue | StepResult::BreakpointHit(_) => {}
            StepResult::WaitingInput => {
                let Some(raw) = case.inputs.get(input_idx) else {
                    return CaseResult {
                        name: case.name.clone(),
                        passed: false,
                        actual_output: collect_output(&interp),
                        reason: format!(
                            "Input mancante: il diagramma ha richiesto più di {} valori.",
                            case.inputs.len()
                        ),
                    };
                };
                input_idx += 1;
                if let Err(e) = interp.submit_input(raw) {
                    return CaseResult {
                        name: case.name.clone(),
                        passed: false,
                        actual_output: collect_output(&interp),
                        reason: format!("Input '{raw}' rifiutato: {e}"),
                    };
                }
            }
            StepResult::Finished => break,
            StepResult::Error(e) => {
                return CaseResult {
                    name: case.name.clone(),
                    passed: false,
                    actual_output: collect_output(&interp),
                    reason: format!("Errore a runtime: {e}"),
                };
            }
        }
    }

    let lines: Vec<String> = interp
        .console
        .iter()
        .filter(|c| c.kind == ConsoleKind::Output)
        .map(|c| c.text.trim().to_string())
        .collect();
    let full_output = lines.join("\n");
    let full_lower = full_output.to_ascii_lowercase();

    for expected in &case.expected_contains {
        if !full_lower.contains(&expected.trim().to_ascii_lowercase()) {
            return CaseResult {
                name: case.name.clone(),
                passed: false,
                actual_output: full_output,
                reason: format!("Output atteso mancante: '{expected}'"),
            };
        }
    }

    if let Some(exp_last) = &case.expected_last_line {
        let actual_last = lines.last().map(String::as_str).unwrap_or("");
        if !actual_last.eq_ignore_ascii_case(exp_last.trim()) {
            return CaseResult {
                name: case.name.clone(),
                passed: false,
                actual_output: full_output,
                reason: format!(
                    "Ultima riga attesa '{exp_last}', ottenuta '{actual_last}'"
                ),
            };
        }
    }

    CaseResult {
        name: case.name.clone(),
        passed: true,
        actual_output: full_output,
        reason: "OK".into(),
    }
}

fn collect_output(interp: &Interpreter) -> String {
    interp
        .console
        .iter()
        .filter(|c| c.kind == ConsoleKind::Output)
        .map(|c| c.text.trim().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Esporta i risultati di una classe intera in CSV (pronto per Excel / Registro Elettronico).
pub fn class_report_to_csv(rows: &[StudentGradeRow]) -> String {
    let csv_cell = |s: &str| -> String {
        if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains(';') {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    };
    let mut out = String::from("File,Superati,Totali,Percentuale,Esito,Dettagli\n");
    for r in rows {
        let pct = (r.passed * 100).checked_div(r.total).unwrap_or(0);
        let status = if r.error.is_some() {
            "ERRORE"
        } else if r.passed == r.total && r.total > 0 {
            "SUPERATO"
        } else {
            "INCOMPLETO"
        };
        let details = r.error.as_deref().unwrap_or("");
        out.push_str(&format!(
            "{},{},{},{}%,{},{}\n",
            csv_cell(&r.file),
            r.passed,
            r.total,
            pct,
            status,
            csv_cell(details)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_sum_loop_pass_and_fail_cases() {
        let prog = Program::example_sum_loop();
        let suite = TestSuite::from_json(
            r#"{
                "title": "Test Somma N",
                "cases": [
                    { "name": "n=5", "inputs": ["5"], "expected_contains": ["15"] },
                    { "name": "n=10", "inputs": ["10"], "expected_contains": ["55"] },
                    { "name": "sbagliato apposta", "inputs": ["3"], "expected_contains": ["999"] }
                ]
            }"#,
        )
        .unwrap();
        let report = run_test_suite(&prog, &suite);
        assert_eq!(report.total, 3);
        assert_eq!(report.passed, 2);
        assert!(report.results[0].passed);
        assert!(report.results[1].passed);
        assert!(!report.results[2].passed);

        let csv = class_report_to_csv(&[StudentGradeRow {
            file: "rossi.fprg".into(),
            passed: report.passed,
            total: report.total,
            error: None,
        }]);
        assert!(csv.contains("rossi.fprg,2,3,66%,INCOMPLETO"));
    }
}
