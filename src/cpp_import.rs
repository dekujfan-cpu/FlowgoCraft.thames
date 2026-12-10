use crate::model::{ForDirection, Function, Parameter, Program, Statement, StmtKind, VarType};
use std::collections::HashSet;

/// Importa un file sorgente C++ (`.cpp`) convertendolo in un diagramma di flusso Flowgorithm.
pub fn import_cpp(source: &str) -> Result<Program, String> {
    let cleaned = strip_preprocessor_and_block_comments(source);
    let tokens = lex_cpp(&cleaned);
    let mut parser = CppParser {
        tokens,
        pos: 0,
        program: Program::new(),
        declared_in_func: HashSet::new(),
    };
    parser.program.functions.clear();
    parser.parse_translation_unit()?;
    if parser.program.functions.is_empty() {
        return Err("Nessuna funzione trovata nel file C++ (atteso almeno `int main()`).".into());
    }
    // Porta Main in posizione 0 se presente altrove
    if let Some(idx) = parser
        .program
        .functions
        .iter()
        .position(|f| f.name.eq_ignore_ascii_case("Main"))
    {
        if idx != 0 {
            let main_fn = parser.program.functions.remove(idx);
            parser.program.functions.insert(0, main_fn);
        }
    }
    Ok(parser.program)
}

fn strip_preprocessor_and_block_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line_start = true;
    while i < chars.len() {
        let c = chars[i];
        // Stringa letterale: copia intatta
        if c == '"' {
            out.push(c);
            i += 1;
            while i < chars.len() {
                let sc = chars[i];
                out.push(sc);
                i += 1;
                if sc == '\\' && i < chars.len() {
                    out.push(chars[i]);
                    i += 1;
                } else if sc == '"' {
                    break;
                }
            }
            line_start = false;
            continue;
        }
        // Direttiva #include / #define / #pragma
        if line_start && c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // Commento a blocco /* ... */
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            out.push(' ');
            continue;
        }
        // Commento di riga // ...
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '\n' {
            line_start = true;
        } else if !c.is_whitespace() {
            line_start = false;
        }
        out.push(c);
        i += 1;
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CppTok {
    Ident(String),
    Number(String),
    Str(String),
    Char(String),
    Sym(String),
}

fn lex_cpp(src: &str) -> Vec<CppTok> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '"' {
            i += 1;
            let mut s = String::new();
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    let next = chars[i + 1];
                    match next {
                        'n' => s.push_str("\\n"),
                        't' => s.push_str("\\t"),
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        other => s.push(other),
                    }
                    i += 2;
                } else if chars[i] == '"' {
                    i += 1;
                    break;
                } else {
                    s.push(chars[i]);
                    i += 1;
                }
            }
            out.push(CppTok::Str(s));
            continue;
        }
        if c == '\'' {
            i += 1;
            let mut s = String::new();
            while i < chars.len() && chars[i] != '\'' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    s.push(chars[i + 1]);
                    i += 2;
                } else {
                    s.push(chars[i]);
                    i += 1;
                }
            }
            if i < chars.len() {
                i += 1;
            }
            out.push(CppTok::Char(s));
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            out.push(CppTok::Number(chars[start..i].iter().collect()));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let w: String = chars[start..i].iter().collect();
            // Salta prefisso std::
            if w == "std" && chars.get(i) == Some(&':') && chars.get(i + 1) == Some(&':') {
                i += 2;
                continue;
            }
            out.push(CppTok::Ident(w));
            continue;
        }
        // Operatori a 2 caratteri
        let two = chars.get(i + 1).map(|&c2| format!("{c}{c2}"));
        if let Some(ref s2) = two {
            if matches!(
                s2.as_str(),
                "<<" | ">>" | "==" | "!=" | "<=" | ">=" | "&&" | "||" | "++" | "--" | "+=" | "-=" | "*=" | "/=" | "%=" | "::"
            ) {
                out.push(CppTok::Sym(s2.clone()));
                i += 2;
                continue;
            }
        }
        out.push(CppTok::Sym(c.to_string()));
        i += 1;
    }
    out
}

struct CppParser {
    tokens: Vec<CppTok>,
    pos: usize,
    program: Program,
    declared_in_func: HashSet<String>,
}

impl CppParser {
    fn peek(&self) -> Option<&CppTok> {
        self.tokens.get(self.pos)
    }

    fn peek_ident(&self) -> Option<&str> {
        match self.peek() {
            Some(CppTok::Ident(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(CppTok::Sym(x)) if x == s)
    }

    fn eat_sym(&mut self, s: &str) -> bool {
        if self.is_sym(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_cpp_type(&mut self) -> Option<Option<VarType>> {
        let save = self.pos;
        // Salta eventuali qualificatori const / unsigned / long / short
        while matches!(
            self.peek_ident(),
            Some("const" | "unsigned" | "signed" | "short" | "long" | "static")
        ) {
            self.pos += 1;
        }
        let vt = match self.peek_ident()? {
            "void" => {
                self.pos += 1;
                Some(None)
            }
            "int" | "size_t" => {
                self.pos += 1;
                Some(Some(VarType::Integer))
            }
            "float" | "double" => {
                self.pos += 1;
                Some(Some(VarType::Real))
            }
            "string" | "char" => {
                self.pos += 1;
                Some(Some(VarType::String))
            }
            "bool" => {
                self.pos += 1;
                Some(Some(VarType::Boolean))
            }
            _ => {
                self.pos = save;
                None
            }
        };
        vt
    }

    fn parse_translation_unit(&mut self) -> Result<(), String> {
        while self.pos < self.tokens.len() {
            // Salta `using namespace std;`
            if self.peek_ident() == Some("using") {
                self.skip_until_semicolon();
                continue;
            }
            let save = self.pos;
            if let Some(ret_type) = self.parse_cpp_type() {
                if let Some(CppTok::Ident(name)) = self.peek().cloned() {
                    self.pos += 1;
                    if self.eat_sym("(") {
                        let params = self.parse_params();
                        if self.eat_sym(";") {
                            // Prototipo di funzione, ignora
                            continue;
                        }
                        if self.eat_sym("{") {
                            let is_main = name.eq_ignore_ascii_case("main");
                            let fn_name = if is_main { "Main".to_string() } else { name };
                            let fn_ret = if is_main { None } else { ret_type };
                            let ret_var = if fn_ret.is_some() {
                                "risultato".to_string()
                            } else {
                                String::new()
                            };
                            self.declared_in_func.clear();
                            for p in &params {
                                self.declared_in_func.insert(p.name.to_ascii_lowercase());
                            }
                            let body = self.parse_block_contents(is_main, &ret_var)?;
                            self.program.functions.push(Function {
                                name: fn_name,
                                params,
                                return_type: fn_ret,
                                return_var: ret_var,
                                body,
                            });
                            continue;
                        }
                    }
                }
            }
            self.pos = save + 1;
        }
        Ok(())
    }

    fn parse_params(&mut self) -> Vec<Parameter> {
        let mut params = Vec::new();
        while self.pos < self.tokens.len() && !self.is_sym(")") {
            if let Some(Some(vt)) = self.parse_cpp_type() {
                self.eat_sym("&"); // ignora passaggio per riferimento nel prototipo
                if let Some(CppTok::Ident(pname)) = self.peek().cloned() {
                    self.pos += 1;
                    let mut is_array = false;
                    let mut is_matrix = false;
                    if self.eat_sym("[") {
                        is_array = true;
                        while self.pos < self.tokens.len() && !self.is_sym("]") {
                            self.pos += 1;
                        }
                        self.eat_sym("]");
                        if self.eat_sym("[") {
                            is_matrix = true;
                            while self.pos < self.tokens.len() && !self.is_sym("]") {
                                self.pos += 1;
                            }
                            self.eat_sym("]");
                        }
                    }
                    params.push(Parameter {
                        name: pname,
                        var_type: vt,
                        is_array,
                        is_matrix,
                    });
                }
            } else {
                self.pos += 1;
            }
            self.eat_sym(",");
        }
        self.eat_sym(")");
        params
    }

    fn parse_block_contents(
        &mut self,
        is_main: bool,
        ret_var: &str,
    ) -> Result<Vec<Statement>, String> {
        let mut stmts = Vec::new();
        while self.pos < self.tokens.len() && !self.is_sym("}") {
            let mut parsed = self.parse_statement(is_main, ret_var)?;
            stmts.append(&mut parsed);
        }
        self.eat_sym("}");
        Ok(stmts)
    }

    fn parse_block_or_single(
        &mut self,
        is_main: bool,
        ret_var: &str,
    ) -> Result<Vec<Statement>, String> {
        if self.eat_sym("{") {
            self.parse_block_contents(is_main, ret_var)
        } else {
            self.parse_statement(is_main, ret_var)
        }
    }

    fn parse_statement(
        &mut self,
        is_main: bool,
        ret_var: &str,
    ) -> Result<Vec<Statement>, String> {
        if self.eat_sym(";") {
            return Ok(Vec::new());
        }
        if self.is_sym("{") {
            self.pos += 1;
            return self.parse_block_contents(is_main, ret_var);
        }

        // Parole chiave di controllo
        match self.peek_ident() {
            Some("if") => return self.parse_if(is_main, ret_var),
            Some("while") => return self.parse_while(is_main, ret_var),
            Some("do") => return self.parse_do(is_main, ret_var),
            Some("for") => return self.parse_for(is_main, ret_var),
            Some("return") => {
                self.pos += 1;
                let expr_toks = self.collect_until_semicolon();
                if is_main || expr_toks.is_empty() || ret_var.is_empty() {
                    return Ok(Vec::new());
                }
                let id = self.program.alloc_id();
                return Ok(vec![Statement::new(
                    id,
                    StmtKind::Assign {
                        variable: ret_var.to_string(),
                        expression: tokens_to_expr(&expr_toks),
                    },
                )]);
            }
            Some("cin") => return self.parse_cin(),
            Some("cout") => return self.parse_cout(),
            Some("system") => {
                self.skip_until_semicolon();
                return Ok(Vec::new());
            }
            Some("swap") => return self.parse_swap(),
            _ => {}
        }

        // Dichiarazione di variabili/array?
        let save = self.pos;
        if let Some(Some(vt)) = self.parse_cpp_type() {
            return self.parse_declaration(vt);
        }
        self.pos = save;

        // Assegnazione, incremento/decremento o chiamata funzione
        let line_toks = self.collect_until_semicolon();
        Ok(self.parse_expr_statement(&line_toks))
    }

    fn parse_declaration(&mut self, var_type: VarType) -> Result<Vec<Statement>, String> {
        let mut out = Vec::new();
        let mut scalar_names = Vec::new();
        let mut init_assigns: Vec<(String, String)> = Vec::new();

        while self.pos < self.tokens.len() && !self.is_sym(";") {
            let Some(CppTok::Ident(name)) = self.peek().cloned() else {
                self.pos += 1;
                continue;
            };
            self.pos += 1;
            self.declared_in_func.insert(name.to_ascii_lowercase());

            if self.eat_sym("[") {
                let mut size_toks = Vec::new();
                while self.pos < self.tokens.len() && !self.is_sym("]") {
                    size_toks.push(self.tokens[self.pos].clone());
                    self.pos += 1;
                }
                self.eat_sym("]");
                let size_expr = if size_toks.is_empty() {
                    "10".to_string()
                } else {
                    tokens_to_expr(&size_toks)
                };
                // Eventuale seconda dimensione per Matrice 2D: `int m[r][c];`
                let mut cols_expr = String::new();
                if self.eat_sym("[") {
                    let mut col_toks = Vec::new();
                    while self.pos < self.tokens.len() && !self.is_sym("]") {
                        col_toks.push(self.tokens[self.pos].clone());
                        self.pos += 1;
                    }
                    self.eat_sym("]");
                    cols_expr = if col_toks.is_empty() {
                        "10".to_string()
                    } else {
                        tokens_to_expr(&col_toks)
                    };
                }
                // Eventuale inizializzatore `= { ... }` (1D)
                if self.eat_sym("=") && self.eat_sym("{") {
                    let mut idx = 0usize;
                    let mut elem_toks = Vec::new();
                    let mut brace_depth = 0i32;
                    while self.pos < self.tokens.len() {
                        if brace_depth == 0 && self.is_sym("}") {
                            break;
                        }
                        if self.is_sym("{") {
                            brace_depth += 1;
                            self.pos += 1;
                        } else if self.is_sym("}") {
                            brace_depth -= 1;
                            self.pos += 1;
                        } else if brace_depth == 0 && self.eat_sym(",") {
                            if !elem_toks.is_empty() && cols_expr.is_empty() {
                                init_assigns.push((format!("{name}[{idx}]"), tokens_to_expr(&elem_toks)));
                                elem_toks.clear();
                                idx += 1;
                            }
                        } else {
                            elem_toks.push(self.tokens[self.pos].clone());
                            self.pos += 1;
                        }
                    }
                    if !elem_toks.is_empty() && cols_expr.is_empty() {
                        init_assigns.push((format!("{name}[{idx}]"), tokens_to_expr(&elem_toks)));
                    }
                    self.eat_sym("}");
                }
                let id = self.program.alloc_id();
                out.push(Statement::new(
                    id,
                    StmtKind::Declare {
                        names: vec![name],
                        var_type,
                        is_array: true,
                        array_size: size_expr,
                        array_cols: cols_expr,
                    },
                ));
            } else {
                scalar_names.push(name.clone());
                if self.eat_sym("=") {
                    let mut expr_toks = Vec::new();
                    let mut depth = 0i32;
                    while self.pos < self.tokens.len() {
                        if depth == 0 && (self.is_sym(",") || self.is_sym(";")) {
                            break;
                        }
                        if self.is_sym("(") || self.is_sym("[") {
                            depth += 1;
                        } else if self.is_sym(")") || self.is_sym("]") {
                            depth -= 1;
                        }
                        expr_toks.push(self.tokens[self.pos].clone());
                        self.pos += 1;
                    }
                    if !expr_toks.is_empty() {
                        init_assigns.push((name, tokens_to_expr(&expr_toks)));
                    }
                }
            }
            self.eat_sym(",");
        }
        self.eat_sym(";");

        if !scalar_names.is_empty() {
            let id = self.program.alloc_id();
            out.insert(
                0,
                Statement::new(
                    id,
                    StmtKind::Declare {
                        names: scalar_names,
                        var_type,
                        is_array: false,
                        array_size: String::new(),
                        array_cols: String::new(),
                    },
                ),
            );
        }
        for (v, e) in init_assigns {
            let id = self.program.alloc_id();
            out.push(Statement::new(
                id,
                StmtKind::Assign {
                    variable: v,
                    expression: e,
                },
            ));
        }
        Ok(out)
    }

    fn parse_cin(&mut self) -> Result<Vec<Statement>, String> {
        self.pos += 1; // salta `cin`
        let mut out = Vec::new();
        while self.pos < self.tokens.len() && !self.is_sym(";") {
            if self.eat_sym(">>") {
                let mut target_toks = Vec::new();
                while self.pos < self.tokens.len() && !self.is_sym(">>") && !self.is_sym(";") {
                    target_toks.push(self.tokens[self.pos].clone());
                    self.pos += 1;
                }
                let var = tokens_to_expr(&target_toks);
                if !var.is_empty() {
                    let id = self.program.alloc_id();
                    out.push(Statement::new(id, StmtKind::Input { variable: var }));
                }
            } else {
                self.pos += 1;
            }
        }
        self.eat_sym(";");
        Ok(out)
    }

    fn parse_cout(&mut self) -> Result<Vec<Statement>, String> {
        self.pos += 1; // salta `cout`
        let mut out = Vec::new();
        let mut parts: Vec<String> = Vec::new();

        while self.pos < self.tokens.len() && !self.is_sym(";") {
            if self.eat_sym("<<") {
                let mut seg = Vec::new();
                let mut depth = 0i32;
                while self.pos < self.tokens.len() {
                    if depth == 0 && (self.is_sym("<<") || self.is_sym(";")) {
                        break;
                    }
                    if self.is_sym("(") || self.is_sym("[") {
                        depth += 1;
                    } else if self.is_sym(")") || self.is_sym("]") {
                        depth -= 1;
                    }
                    seg.push(self.tokens[self.pos].clone());
                    self.pos += 1;
                }
                let is_endl = seg.len() == 1
                    && (matches!(&seg[0], CppTok::Ident(s) if s == "endl")
                        || matches!(&seg[0], CppTok::Str(s) if s == "\\n")
                        || matches!(&seg[0], CppTok::Char(s) if s == "n" || s == "\\n"));
                if is_endl {
                    let expr = if parts.is_empty() {
                        "\"\"".to_string()
                    } else {
                        parts.join(" & ")
                    };
                    let id = self.program.alloc_id();
                    out.push(Statement::new(
                        id,
                        StmtKind::Output {
                            expression: expr,
                            newline: true,
                        },
                    ));
                    parts.clear();
                } else if !seg.is_empty() {
                    parts.push(tokens_to_expr(&seg));
                }
            } else {
                self.pos += 1;
            }
        }
        self.eat_sym(";");

        if !parts.is_empty() {
            let id = self.program.alloc_id();
            out.push(Statement::new(
                id,
                StmtKind::Output {
                    expression: parts.join(" & "),
                    newline: false,
                },
            ));
        }
        Ok(out)
    }

    fn parse_swap(&mut self) -> Result<Vec<Statement>, String> {
        self.pos += 1; // salta `swap`
        let inner = self.collect_paren_group();
        self.eat_sym(";");
        let mut comma = None;
        let mut depth = 0i32;
        for (i, t) in inner.iter().enumerate() {
            match t {
                CppTok::Sym(s) if s == "(" || s == "[" => depth += 1,
                CppTok::Sym(s) if s == ")" || s == "]" => depth -= 1,
                CppTok::Sym(s) if s == "," && depth == 0 => {
                    comma = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let Some(cidx) = comma else {
            return Ok(Vec::new());
        };
        let a = tokens_to_expr(&inner[..cidx]);
        let b = tokens_to_expr(&inner[cidx + 1..]);
        let mut out = Vec::new();
        if self.declared_in_func.insert("temp".into()) {
            let id = self.program.alloc_id();
            out.push(Statement::new(
                id,
                StmtKind::Declare {
                    names: vec!["temp".into()],
                    var_type: VarType::Integer,
                    is_array: false,
                    array_size: String::new(),
                        array_cols: String::new(),
                },
            ));
        }
        let id1 = self.program.alloc_id();
        let id2 = self.program.alloc_id();
        let id3 = self.program.alloc_id();
        out.push(Statement::new(
            id1,
            StmtKind::Assign {
                variable: "temp".into(),
                expression: a.clone(),
            },
        ));
        out.push(Statement::new(
            id2,
            StmtKind::Assign {
                variable: a,
                expression: b.clone(),
            },
        ));
        out.push(Statement::new(
            id3,
            StmtKind::Assign {
                variable: b,
                expression: "temp".into(),
            },
        ));
        Ok(out)
    }

    fn parse_if(&mut self, is_main: bool, ret_var: &str) -> Result<Vec<Statement>, String> {
        self.pos += 1; // salta `if`
        let cond_toks = self.collect_paren_group();
        let true_branch = self.parse_block_or_single(is_main, ret_var)?;
        let false_branch = if self.peek_ident() == Some("else") {
            self.pos += 1;
            self.parse_block_or_single(is_main, ret_var)?
        } else {
            Vec::new()
        };
        let id = self.program.alloc_id();
        Ok(vec![Statement::new(
            id,
            StmtKind::If {
                condition: tokens_to_expr(&cond_toks),
                true_branch,
                false_branch,
            },
        )])
    }

    fn parse_while(&mut self, is_main: bool, ret_var: &str) -> Result<Vec<Statement>, String> {
        self.pos += 1; // salta `while`
        let cond_toks = self.collect_paren_group();
        let body = self.parse_block_or_single(is_main, ret_var)?;
        let id = self.program.alloc_id();
        Ok(vec![Statement::new(
            id,
            StmtKind::While {
                condition: tokens_to_expr(&cond_toks),
                body,
            },
        )])
    }

    fn parse_do(&mut self, is_main: bool, ret_var: &str) -> Result<Vec<Statement>, String> {
        self.pos += 1; // salta `do`
        let body = self.parse_block_or_single(is_main, ret_var)?;
        if self.peek_ident() == Some("while") {
            self.pos += 1;
        }
        let cond_toks = self.collect_paren_group();
        self.eat_sym(";");
        let id = self.program.alloc_id();
        Ok(vec![Statement::new(
            id,
            StmtKind::Do {
                condition: tokens_to_expr(&cond_toks),
                body,
            },
        )])
    }

    fn parse_for(&mut self, is_main: bool, ret_var: &str) -> Result<Vec<Statement>, String> {
        self.pos += 1; // salta `for`
        let header = self.collect_paren_group();
        let body = self.parse_block_or_single(is_main, ret_var)?;

        // Suddivide header in 3 parti separate da `;`
        let mut parts: Vec<Vec<CppTok>> = vec![Vec::new()];
        for t in header {
            if matches!(&t, CppTok::Sym(s) if s == ";") {
                parts.push(Vec::new());
            } else if let Some(last) = parts.last_mut() {
                last.push(t);
            }
        }
        if parts.len() == 3 {
            if let Some((decl_var, var, start, end, dir, step)) =
                try_extract_for_parts(&parts[0], &parts[1], &parts[2])
            {
                let mut out = Vec::new();
                if decl_var && self.declared_in_func.insert(var.to_ascii_lowercase()) {
                    let did = self.program.alloc_id();
                    out.push(Statement::new(
                        did,
                        StmtKind::Declare {
                            names: vec![var.clone()],
                            var_type: VarType::Integer,
                            is_array: false,
                            array_size: String::new(),
                        array_cols: String::new(),
                        },
                    ));
                }
                let fid = self.program.alloc_id();
                out.push(Statement::new(
                    fid,
                    StmtKind::For {
                        variable: var,
                        start,
                        end,
                        direction: dir,
                        step,
                        body,
                    },
                ));
                return Ok(out);
            }
        }

        // Fallback pulito a While per cicli for non standard
        let mut out = self.parse_expr_statement(&parts[0]);
        let mut while_body = body;
        if parts.len() >= 3 {
            while_body.extend(self.parse_expr_statement(&parts[2]));
        }
        let cond = if parts.len() >= 2 && !parts[1].is_empty() {
            tokens_to_expr(&parts[1])
        } else {
            "true".into()
        };
        let wid = self.program.alloc_id();
        out.push(Statement::new(
            wid,
            StmtKind::While {
                condition: cond,
                body: while_body,
            },
        ));
        Ok(out)
    }

    fn parse_expr_statement(&mut self, toks: &[CppTok]) -> Vec<Statement> {
        if toks.is_empty() {
            return Vec::new();
        }
        // `x++` o `++x` o `x--` o `--x`
        if toks.len() == 2 {
            if let (CppTok::Ident(v), CppTok::Sym(op)) | (CppTok::Sym(op), CppTok::Ident(v)) =
                (&toks[0], &toks[1])
            {
                if op == "++" || op == "--" {
                    let sign = if op == "++" { "+" } else { "-" };
                    let id = self.program.alloc_id();
                    return vec![Statement::new(
                        id,
                        StmtKind::Assign {
                            variable: v.clone(),
                            expression: format!("{v} {sign} 1"),
                        },
                    )];
                }
            }
        }
        // Cerca operatore di assegnazione (=, +=, -=, *=, /=, %=)
        let mut depth = 0i32;
        for (i, t) in toks.iter().enumerate() {
            match t {
                CppTok::Sym(s) if s == "(" || s == "[" => depth += 1,
                CppTok::Sym(s) if s == ")" || s == "]" => depth -= 1,
                CppTok::Sym(s)
                    if depth == 0 && matches!(s.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=") =>
                {
                    let lhs = tokens_to_expr(&toks[..i]);
                    let rhs = tokens_to_expr(&toks[i + 1..]);
                    let expr = match s.as_str() {
                        "=" => rhs,
                        "+=" => format!("{lhs} + ({rhs})"),
                        "-=" => format!("{lhs} - ({rhs})"),
                        "*=" => format!("{lhs} * ({rhs})"),
                        "/=" => format!("{lhs} / ({rhs})"),
                        "%=" => format!("{lhs} % ({rhs})"),
                        _ => rhs,
                    };
                    let id = self.program.alloc_id();
                    return vec![Statement::new(
                        id,
                        StmtKind::Assign {
                            variable: lhs,
                            expression: expr,
                        },
                    )];
                }
                _ => {}
            }
        }
        // Chiamata a funzione: `foo(...)`
        if matches!(toks.first(), Some(CppTok::Ident(_)))
            && matches!(toks.get(1), Some(CppTok::Sym(s)) if s == "(")
        {
            let id = self.program.alloc_id();
            return vec![Statement::new(
                id,
                StmtKind::Call {
                    expression: tokens_to_expr(toks),
                },
            )];
        }
        Vec::new()
    }

    fn collect_paren_group(&mut self) -> Vec<CppTok> {
        let mut out = Vec::new();
        if !self.eat_sym("(") {
            return out;
        }
        let mut depth = 1i32;
        while self.pos < self.tokens.len() && depth > 0 {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            if matches!(&t, CppTok::Sym(s) if s == "(") {
                depth += 1;
                out.push(t);
            } else if matches!(&t, CppTok::Sym(s) if s == ")") {
                depth -= 1;
                if depth > 0 {
                    out.push(t);
                }
            } else {
                out.push(t);
            }
        }
        out
    }

    fn collect_until_semicolon(&mut self) -> Vec<CppTok> {
        let mut out = Vec::new();
        while self.pos < self.tokens.len() && !self.is_sym(";") {
            out.push(self.tokens[self.pos].clone());
            self.pos += 1;
        }
        self.eat_sym(";");
        out
    }

    fn skip_until_semicolon(&mut self) {
        while self.pos < self.tokens.len() && !self.is_sym(";") {
            self.pos += 1;
        }
        self.eat_sym(";");
    }
}

fn try_extract_for_parts(
    init: &[CppTok],
    cond: &[CppTok],
    upd: &[CppTok],
) -> Option<(bool, String, String, String, ForDirection, String)> {
    // Init: `[int] i = start`
    let (has_type, rest) = if matches!(init.first(), Some(CppTok::Ident(t)) if matches!(t.as_str(), "int" | "size_t"))
    {
        (true, &init[1..])
    } else {
        (false, init)
    };
    let CppTok::Ident(var) = rest.first()? else {
        return None;
    };
    if !matches!(rest.get(1), Some(CppTok::Sym(s)) if s == "=") {
        return None;
    }
    let start = tokens_to_expr(&rest[2..]);

    // Cond: `i < end` | `i <= end` | `i > end` | `i >= end`
    if !matches!(cond.first(), Some(CppTok::Ident(v)) if v == var) {
        return None;
    }
    let CppTok::Sym(op) = cond.get(1)? else {
        return None;
    };
    let raw_end = tokens_to_expr(&cond[2..]);
    let (dir, end) = match op.as_str() {
        "<" => (ForDirection::Increasing, format!("{raw_end} - 1")),
        "<=" => (ForDirection::Increasing, raw_end),
        ">" => (ForDirection::Decreasing, format!("{raw_end} + 1")),
        ">=" => (ForDirection::Decreasing, raw_end),
        _ => return None,
    };

    // Update: `i++`, `++i`, `i--`, `--i`, `i += k`, `i -= k`
    let step = if upd.len() == 2 {
        "1".to_string()
    } else if upd.len() >= 3 && matches!(&upd[1], CppTok::Sym(s) if s == "+=" || s == "-=") {
        tokens_to_expr(&upd[2..])
    } else {
        "1".to_string()
    };

    Some((has_type, var.clone(), start, end, dir, step))
}

fn tokens_to_expr(toks: &[CppTok]) -> String {
    let mut out = String::new();
    for (i, t) in toks.iter().enumerate() {
        let piece = match t {
            CppTok::Ident(s) => match s.as_str() {
                "sqrt" => "Sqrt".to_string(),
                "abs" => "Abs".to_string(),
                _ => s.clone(),
            },
            CppTok::Number(n) => n.clone(),
            CppTok::Str(s) => format!("\"{}\"", s.replace("\\n", "")),
            CppTok::Char(s) => format!("\"{s}\""),
            CppTok::Sym(s) => s.clone(),
        };
        if i > 0 {
            let prev = &toks[i - 1];
            let no_space = matches!(t, CppTok::Sym(s) if matches!(s.as_str(), "(" | ")" | "[" | "]" | ","))
                || matches!(prev, CppTok::Sym(s) if matches!(s.as_str(), "(" | "[" | "!"));
            if !no_space {
                out.push(' ');
            }
        }
        out.push_str(&piece);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::{Interpreter, StepResult};

    #[test]
    fn imports_and_executes_cpp_bubble_sort_style_program() {
        let cpp = r#"
#include <iostream>
using namespace std;
int main() {
    int n = 4;
    int somma = 0;
    for (int i = 1; i <= n; i++) {
        somma += i;
    }
    cout << "Somma: " << somma << endl;
    return 0;
}
"#;
        let prog = import_cpp(cpp).unwrap();
        let mut interp = Interpreter::start(&prog);
        while !matches!(interp.step(&prog), StepResult::Finished) {}
        assert_eq!(interp.console.last().unwrap().text, "Somma: 10");
    }

    #[test]
    fn imports_cpp_swap_and_while_else_if() {
        let cpp = r#"
#include <iostream>
using namespace std;
int main() {
    int a = 5, b = 2;
    if (a > b) {
        swap(a, b);
    }
    cout << a << " " << b << endl;
    return 0;
}
"#;
        let prog = import_cpp(cpp).unwrap();
        let mut interp = Interpreter::start(&prog);
        while !matches!(interp.step(&prog), StepResult::Finished) {}
        assert_eq!(interp.console.last().unwrap().text, "2 5");
    }
}
