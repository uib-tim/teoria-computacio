//! Configuracions i derivació directa ⊢ (apunts, tema 2).

use crate::compile::{CCond, CTerm, Compiled, Line};
use std::collections::HashSet;
use std::fmt;

pub const BLANK: &str = "#";
pub const ERROR: &str = "e";

/// Un vector: caselles des de la 1 (la 0 és sempre `#`), sense `#` finals, i el punter.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tape {
    pub cells: Vec<String>,
    pub ptr: usize,
    /// Variable `simbol`: una sola casella, punter fix a 1.
    pub fixed: bool,
}

impl Tape {
    pub fn read(&self) -> &str {
        if self.ptr == 0 {
            return BLANK;
        }
        self.cells.get(self.ptr - 1).map_or(BLANK, |s| s.as_str())
    }
    fn write(&mut self, sym: &str) {
        if self.ptr == 0 {
            return; // la casella 0 no es modifica mai
        }
        if self.cells.len() < self.ptr {
            self.cells.resize(self.ptr, BLANK.to_string());
        }
        self.cells[self.ptr - 1] = sym.to_string();
        while self.cells.last().is_some_and(|s| s == BLANK) {
            self.cells.pop();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Config {
    pub n: usize,
    pub tapes: Vec<Tape>,
    /// Contingut de la pila, de baix a dalt (el cim és el darrer).
    pub stack: Option<Vec<String>>,
    pub r: String,
}

fn word(w: &[String]) -> String {
    if w.is_empty() {
        "λ".into()
    } else {
        w.concat()
    }
}

/// `(n, α1, i1, ..., αk, ik, [variables simbol], [p], r)` amb λ per a la paraula buida.
impl fmt::Display for Config {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({}", self.n)?;
        for t in &self.tapes {
            if t.fixed {
                write!(f, ", {}", t.read())?;
            } else {
                write!(f, ", {}, {}", word(&t.cells), t.ptr)?;
            }
        }
        if let Some(p) = &self.stack {
            write!(f, ", {}", word(p))?;
        }
        write!(f, ", {})", self.r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    Accepted,
    Rejected,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd {
    Halted(Status),
    StepLimit,
    Loop,
}

pub struct Machine {
    pub prog: Compiled,
    pub config: Config,
    // ponytail: història sencera per desfer, O(passos × mida); guardar només diferències si cal.
    pub history: Vec<Config>,
}

/// Configuració inicial `(1, w1, 1, ..., λ, 1, 0)`. `inputs[j]` és la paraula del vector
/// d'entrada j-èsim, un símbol per caràcter.
pub fn initial(prog: &Compiled, inputs: &[&str]) -> Result<Config, String> {
    if inputs.len() != prog.n_inputs {
        return Err(format!("El programa té {} vectors d'entrada, però s'han donat {}", prog.n_inputs, inputs.len()));
    }
    let mut tapes = Vec::new();
    for (j, w) in inputs.iter().enumerate() {
        if let Some(c) = w.chars().find(|c| c.to_string() == BLANK || c.is_whitespace()) {
            return Err(format!("L'entrada de '{}' no pot contenir '{c}'", prog.vectors[j]));
        }
        tapes.push(Tape { cells: w.chars().map(String::from).collect(), ptr: 1, fixed: false });
    }
    for v in prog.n_inputs..prog.vectors.len() {
        tapes.push(Tape { cells: vec![], ptr: 1, fixed: prog.is_symbol(v) });
    }
    let stack = prog.stack.as_ref().map(|_| vec![]);
    Ok(Config { n: 1, tapes, stack, r: "0".into() })
}

pub fn status(prog: &Compiled, c: &Config) -> Status {
    match prog.lines[c.n - 1] {
        Line::End => match c.r.as_str() {
            "1" => Status::Accepted,
            ERROR => Status::Error,
            _ => Status::Rejected,
        },
        _ => Status::Running,
    }
}

/// Totes les C' amb C ⊢ C': cap a `fi`, m a `ramificar` (tema 3), una a la resta.
pub fn successors(prog: &Compiled, c: &Config) -> Vec<Config> {
    match &prog.lines[c.n - 1] {
        Line::End => return vec![],
        Line::Branch { starts } => {
            return starts.iter().map(|&n| Config { n, ..c.clone() }).collect();
        }
        _ => {}
    }
    let mut c = c.clone();
    let mut next = c.n + 1;
    let n_f = prog.n_f();
    // Error (esquerra a la casella 0, o pila buida): (nF, ..., e).
    let mut fail = |c: &mut Config| {
        c.r = ERROR.into();
        next = n_f;
    };
    match &prog.lines[c.n - 1] {
        Line::Right(v) => c.tapes[*v].ptr += 1,
        Line::Left(v) => {
            if c.tapes[*v].ptr == 0 {
                fail(&mut c);
            } else {
                c.tapes[*v].ptr -= 1;
            }
        }
        Line::Write(target, t) => match (eval(&c, t), target) {
            (None, _) => fail(&mut c),
            (Some(val), None) => c.r = val,
            (Some(val), Some(v)) => c.tapes[*v].write(&val),
        },
        Line::If { cond, on_false } | Line::While { cond, on_false } => match holds(&c, cond) {
            None => fail(&mut c),
            Some(false) => next = *on_false,
            Some(true) => {}
        },
        Line::Push(t) => match eval(&c, t) {
            None => fail(&mut c),
            Some(val) => c.stack.as_mut().unwrap().push(val),
        },
        Line::Pop => {
            if c.stack.as_mut().unwrap().pop().is_none() {
                fail(&mut c);
            }
        }
        Line::PushWord(w) => c.stack.as_mut().unwrap().extend(w.iter().rev().cloned()),
        Line::Else { to } | Line::EndWhile { to } | Line::Amb { to } => next = *to,
        Line::EndIf | Line::EndBranch => {}
        Line::End | Line::Branch { .. } => unreachable!(),
    }
    c.n = next;
    vec![c]
}

impl Machine {
    /// Màquina determinista. Per a programes amb `ramificar`, vegeu `nondet::Tree`.
    pub fn new(prog: Compiled, inputs: &[&str]) -> Result<Self, String> {
        if prog.is_nondeterministic() {
            return Err("El programa és indeterminista (té ramificar)".into());
        }
        let config = initial(&prog, inputs)?;
        Ok(Machine { prog, config, history: vec![] })
    }

    pub fn status(&self) -> Status {
        status(&self.prog, &self.config)
    }

    /// Un pas C ⊢ C'. Retorna `false` si ja estava aturat (a `fi` no hi ha C').
    pub fn step(&mut self) -> bool {
        let Some(next) = successors(&self.prog, &self.config).pop() else { return false };
        self.history.push(std::mem::replace(&mut self.config, next));
        true
    }

    pub fn undo(&mut self) -> bool {
        self.history.pop().map(|c| self.config = c).is_some()
    }

    /// Executa fins a aturar-se, `max_steps` passos, o una configuració repetida (bucle segur).
    pub fn run(&mut self, max_steps: usize) -> RunEnd {
        let mut seen = HashSet::new();
        for _ in 0..max_steps {
            if !seen.insert(self.config.clone()) {
                return RunEnd::Loop;
            }
            if !self.step() {
                return RunEnd::Halted(self.status());
            }
        }
        match self.status() {
            Status::Running => RunEnd::StepLimit,
            s => RunEnd::Halted(s),
        }
    }
}

/// `None` si cal `cim` d'una pila buida (error).
fn eval(c: &Config, t: &CTerm) -> Option<String> {
    Some(match t {
        CTerm::Sym(s) => s.clone(),
        CTerm::Read(v) => c.tapes[*v].read().to_string(),
        CTerm::ReadAccept => c.r.clone(),
        CTerm::Top => c.stack.as_ref()?.last()?.clone(),
    })
}

/// `None` si cal `cim` d'una pila buida (error). `i`/`o` en curtcircuit d'esquerra a dreta:
/// els apunts escriuen `mentre no buida(pila) i cim(pila) = llegir(ent)` (rec_w2wt), que
/// sense curtcircuit donaria error cada vegada que la pila es buida.
fn holds(c: &Config, k: &CCond) -> Option<bool> {
    Some(match k {
        CCond::Cmp { left, negated, right } => (eval(c, left)? == eval(c, right)?) != *negated,
        CCond::Empty => c.stack.as_ref()?.is_empty(),
        CCond::In(t, set) => set.contains(&eval(c, t)?),
        CCond::Not(x) => !holds(c, x)?,
        CCond::And(l, r) => holds(c, l)? && holds(c, r)?,
        CCond::Or(l, r) => holds(c, l)? || holds(c, r)?,
    })
}
