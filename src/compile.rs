//! AST → llista de línies numerades com als apunts (posicions 1..=nF).

use crate::parser::{Cond, Program, Stmt, Term, Var};

#[derive(Debug, Clone, PartialEq)]
pub enum CTerm {
    Sym(String),
    Read(usize),
    ReadAccept,
    Top,
}

#[derive(Debug, Clone)]
pub enum CCond {
    Cmp { left: CTerm, negated: bool, right: CTerm },
    Empty,
    In(CTerm, Vec<String>),
    Not(Box<CCond>),
    And(Box<CCond>, Box<CCond>),
    Or(Box<CCond>, Box<CCond>),
}

/// Una línia numerada. Els salts són posicions (1-based) com als apunts.
#[derive(Debug, Clone)]
pub enum Line {
    Right(usize),
    Left(usize),
    Write(Option<usize>, CTerm), // None = accepta
    If { cond: CCond, on_false: usize },
    Else { to: usize },
    EndIf,
    While { cond: CCond, on_false: usize },
    EndWhile { to: usize },
    /// `ramificar`: un successor per branca, a la primera línia de cada Sj (o al
    /// `framificar` si Sj és buit).
    Branch { starts: Vec<usize> },
    /// `amb`: salta al `framificar`.
    Amb { to: usize },
    EndBranch,
    Push(CTerm),
    Pop,
    PushWord(Vec<String>),
    End,
}

#[derive(Debug, Clone)]
pub struct Compiled {
    pub name: String,
    /// Vectors d'entrada, vectors interns i, al final, les variables `simbol`.
    pub vectors: Vec<String>,
    pub n_inputs: usize,
    pub n_symbols: usize,
    pub stack: Option<String>,
    pub lines: Vec<Line>,
    pub src_lines: Vec<usize>, // línia del fitxer font de cada posició
    pub text: Vec<String>,     // programa expandit: text de cada posició, indentat
    /// Restriccions d'autòmat amb pila no complertes (tema 10). Avisos, no errors.
    pub warnings: Vec<String>,
}

impl Compiled {
    pub fn n_f(&self) -> usize {
        self.lines.len()
    }
    pub fn is_nondeterministic(&self) -> bool {
        self.lines.iter().any(|l| matches!(l, Line::Branch { .. }))
    }
    pub fn is_symbol(&self, v: usize) -> bool {
        v >= self.vectors.len() - self.n_symbols
    }
}

pub fn compile(p: &Program) -> Result<Compiled, String> {
    let vectors: Vec<String> = p.inputs.iter().chain(&p.locals).chain(&p.symbols).cloned().collect();
    let all: Vec<&String> = vectors.iter().chain(&p.stack).collect();
    for (i, v) in all.iter().enumerate() {
        if all[..i].contains(v) {
            return Err(format!("'{v}' està declarat dues vegades"));
        }
    }
    let mut c = Compiled {
        name: p.name.clone(),
        n_inputs: p.inputs.len(),
        n_symbols: p.symbols.len(),
        stack: p.stack.clone(),
        vectors,
        lines: vec![],
        src_lines: vec![],
        text: vec![],
        warnings: vec![],
    };
    if c.stack.is_some() {
        if c.n_inputs != 1 {
            c.warnings.push("Un autòmat amb pila té un sol vector d'entrada".into());
        }
        if !p.locals.is_empty() {
            c.warnings.push(format!("Un autòmat amb pila no té vectors interns ({})", p.locals.join(", ")));
        }
    }
    block(&mut c, &p.body, 1)?;
    emit(&mut c, Line::End, p.end_line, 0, "fi".into());
    Ok(c)
}

fn emit(c: &mut Compiled, l: Line, src: usize, depth: usize, text: String) -> usize {
    c.lines.push(l);
    c.src_lines.push(src);
    c.text.push(format!("{}{text}", "  ".repeat(depth)));
    c.lines.len() // posició 1-based
}

/// Capçalera del programa expandit: `programa nom(...)` i declaracions.
pub fn header(c: &Compiled) -> Vec<String> {
    let mut h = vec![format!("programa {}({})", c.name, c.vectors[..c.n_inputs].join(", "))];
    let n_vec = c.vectors.len() - c.n_symbols;
    if n_vec > c.n_inputs {
        h.push(format!("{}: vector", c.vectors[c.n_inputs..n_vec].join(", ")));
    }
    if c.n_symbols > 0 {
        h.push(format!("{}: simbol", c.vectors[n_vec..].join(", ")));
    }
    if let Some(s) = &c.stack {
        h.push(format!("{s}: tipus_pila"));
    }
    h
}

fn stack_name(c: &Compiled) -> &str {
    c.stack.as_deref().unwrap_or("pila")
}

fn show_term(c: &Compiled, t: &CTerm) -> String {
    match t {
        CTerm::Sym(s) => s.clone(),
        CTerm::Read(v) => format!("llegir({})", c.vectors[*v]),
        CTerm::ReadAccept => "llegir(accepta)".into(),
        CTerm::Top => format!("cim({})", stack_name(c)),
    }
}

/// Amb parèntesis només on calen (precedència `no` > `i` > `o`).
fn show_cond(c: &Compiled, k: &CCond, min: u8) -> String {
    let (prec, s) = match k {
        CCond::Cmp { left, negated, right } => {
            (3, format!("{} {} {}", show_term(c, left), if *negated { "/=" } else { "=" }, show_term(c, right)))
        }
        CCond::Empty => (3, format!("buida({})", stack_name(c))),
        CCond::In(t, set) => (3, format!("{} dins {{{}}}", show_term(c, t), set.join(", "))),
        CCond::Not(x) => (3, format!("no {}", show_cond(c, x, 3))),
        CCond::And(l, r) => (2, format!("{} i {}", show_cond(c, l, 2), show_cond(c, r, 3))),
        CCond::Or(l, r) => (1, format!("{} o {}", show_cond(c, l, 1), show_cond(c, r, 2))),
    };
    if prec < min {
        format!("({s})")
    } else {
        s
    }
}

fn vec_idx(c: &Compiled, v: &str, line: usize) -> Result<usize, String> {
    if c.stack.as_deref() == Some(v) {
        return Err(format!("Línia {line}: '{v}' és la pila; només s'hi pot fer empilar, desempilar, cim i buida"));
    }
    c.vectors
        .iter()
        .position(|x| x == v)
        .ok_or_else(|| format!("Línia {line}: '{v}' no està declarat"))
}

/// Vector amb punter: ni la pila ni una variable `simbol`.
fn tape_idx(c: &Compiled, v: &str, line: usize) -> Result<usize, String> {
    let i = vec_idx(c, v, line)?;
    if c.is_symbol(i) {
        return Err(format!("Línia {line}: '{v}' és una variable simbol, no té punter"));
    }
    Ok(i)
}

fn check_stack(c: &Compiled, s: &str, line: usize) -> Result<(), String> {
    match &c.stack {
        Some(p) if p == s => Ok(()),
        _ => Err(format!("Línia {line}: '{s}' no és una pila declarada (falta '{s}: tipus_pila')")),
    }
}

fn term(c: &Compiled, t: &Term, line: usize) -> Result<CTerm, String> {
    Ok(match t {
        Term::Sym(s) => CTerm::Sym(s.clone()),
        Term::Read(Var::Accept) => CTerm::ReadAccept,
        Term::Read(Var::Vec(v)) => CTerm::Read(vec_idx(c, v, line)?),
        Term::Top(s) => {
            check_stack(c, s, line)?;
            CTerm::Top
        }
    })
}

fn cond(c: &Compiled, k: &Cond, line: usize) -> Result<CCond, String> {
    let b = |k: &Cond| cond(c, k, line).map(Box::new);
    Ok(match k {
        Cond::Cmp { left, negated, right } => {
            CCond::Cmp { left: term(c, left, line)?, negated: *negated, right: term(c, right, line)? }
        }
        Cond::Empty(s) => {
            check_stack(c, s, line)?;
            CCond::Empty
        }
        Cond::In(t, set) => CCond::In(term(c, t, line)?, set.clone()),
        Cond::Not(x) => CCond::Not(b(x)?),
        Cond::And(l, r) => CCond::And(b(l)?, b(r)?),
        Cond::Or(l, r) => CCond::Or(b(l)?, b(r)?),
    })
}

/// Tema 10: sobre l'entrada d'un autòmat amb pila només es pot fer `llegir` i `dreta`.
fn pda_warning(c: &mut Compiled, v: usize, what: &str, line: usize) {
    if c.stack.is_some() && v < c.n_inputs {
        c.warnings.push(format!("Línia {line}: un autòmat amb pila no pot fer {what} sobre l'entrada"));
    }
}

fn block(c: &mut Compiled, b: &[Stmt], d: usize) -> Result<(), String> {
    for s in b {
        match s {
            Stmt::Right { vec, line } => {
                let i = tape_idx(c, vec, *line)?;
                emit(c, Line::Right(i), *line, d, format!("dreta({vec})"));
            }
            Stmt::Left { vec, line } => {
                let i = tape_idx(c, vec, *line)?;
                pda_warning(c, i, "esquerra", *line);
                emit(c, Line::Left(i), *line, d, format!("esquerra({vec})"));
            }
            Stmt::Write { target, term: t, line } => {
                let tgt = match target {
                    Var::Accept => None,
                    Var::Vec(v) => Some(vec_idx(c, v, *line)?),
                };
                if let Some(i) = tgt {
                    pda_warning(c, i, "escriure", *line);
                }
                let t = term(c, t, *line)?;
                let txt = format!("escriure({}, {})", tgt.map_or("accepta", |v| &c.vectors[v]), show_term(c, &t));
                emit(c, Line::Write(tgt, t), *line, d, txt);
            }
            Stmt::If { cond: k, then, els, line, end_line } => {
                let k = cond(c, k, *line)?;
                let txt = format!("si {} llavors", show_cond(c, &k, 0));
                let at = emit(c, Line::If { cond: k, on_false: 0 }, *line, d, txt);
                block(c, then, d + 1)?;
                let on_false = if let Some((else_line, eb)) = els {
                    let e = emit(c, Line::Else { to: 0 }, *else_line, d, "si_no".into());
                    block(c, eb, d + 1)?;
                    let end = emit(c, Line::EndIf, *end_line, d, "fsi".into());
                    c.lines[e - 1] = Line::Else { to: end };
                    e + 1
                } else {
                    emit(c, Line::EndIf, *end_line, d, "fsi".into())
                };
                if let Line::If { on_false: f, .. } = &mut c.lines[at - 1] {
                    *f = on_false;
                }
            }
            Stmt::While { cond: k, body, line, end_line } => {
                let k = cond(c, k, *line)?;
                let txt = format!("mentre {} fer", show_cond(c, &k, 0));
                let at = emit(c, Line::While { cond: k, on_false: 0 }, *line, d, txt);
                block(c, body, d + 1)?;
                let end = emit(c, Line::EndWhile { to: at }, *end_line, d, "fmentre".into());
                if let Line::While { on_false: f, .. } = &mut c.lines[at - 1] {
                    *f = end + 1;
                }
            }
            Stmt::Branch { blocks, end_line } => {
                let mut heads = Vec::new(); // (posició de ramificar/amb, el bloc és buit?)
                let mut at = 0;
                for (j, (l, b)) in blocks.iter().enumerate() {
                    let head = if j == 0 {
                        emit(c, Line::Branch { starts: vec![] }, *l, d, "ramificar".into())
                    } else {
                        emit(c, Line::Amb { to: 0 }, *l, d, "amb".into())
                    };
                    if j == 0 {
                        at = head;
                    }
                    heads.push((head, b.is_empty()));
                    block(c, b, d + 1)?;
                }
                let end = emit(c, Line::EndBranch, *end_line, d, "framificar".into());
                let starts = heads.iter().map(|&(h, empty)| if empty { end } else { h + 1 }).collect();
                c.lines[at - 1] = Line::Branch { starts };
                for &(h, _) in &heads[1..] {
                    c.lines[h - 1] = Line::Amb { to: end };
                }
            }
            Stmt::Push { stack, term: t, line } => {
                check_stack(c, stack, *line)?;
                let t = term(c, t, *line)?;
                let txt = format!("empilar({stack}, {})", show_term(c, &t));
                emit(c, Line::Push(t), *line, d, txt);
            }
            Stmt::Pop { stack, line } => {
                check_stack(c, stack, *line)?;
                emit(c, Line::Pop, *line, d, format!("desempilar({stack})"));
            }
            Stmt::PushWord { stack, word, line } => {
                check_stack(c, stack, *line)?;
                let txt = format!("empilar_par({stack}, {})", word.concat());
                emit(c, Line::PushWord(word.clone()), *line, d, txt);
            }
            Stmt::Call { line, .. } => return Err(format!("Línia {line}: crida sense expandir")),
        }
    }
    Ok(())
}
