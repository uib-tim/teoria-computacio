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
}

impl Tape {
    fn read(&self) -> &str {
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
    pub r: String,
}

/// `(n, α1, i1, ..., αk, ik, r)` amb λ per a la paraula buida.
impl fmt::Display for Config {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({}", self.n)?;
        for t in &self.tapes {
            let a = if t.cells.is_empty() { "λ".to_string() } else { t.cells.concat() };
            write!(f, ", {a}, {}", t.ptr)?;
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

impl Machine {
    /// `inputs[j]` és la paraula del vector d'entrada j-èsim, un símbol per caràcter.
    pub fn new(prog: Compiled, inputs: &[&str]) -> Result<Self, String> {
        if inputs.len() != prog.n_inputs {
            return Err(format!("El programa té {} vectors d'entrada, però s'han donat {}", prog.n_inputs, inputs.len()));
        }
        let mut tapes = Vec::new();
        for (j, w) in inputs.iter().enumerate() {
            if let Some(c) = w.chars().find(|c| c.to_string() == BLANK || c.is_whitespace()) {
                return Err(format!("L'entrada de '{}' no pot contenir '{c}'", prog.vectors[j]));
            }
            tapes.push(Tape { cells: w.chars().map(String::from).collect(), ptr: 1 });
        }
        tapes.resize(prog.vectors.len(), Tape { cells: vec![], ptr: 1 });
        let config = Config { n: 1, tapes, r: "0".into() };
        Ok(Machine { prog, config, history: vec![] })
    }

    pub fn status(&self) -> Status {
        match self.prog.lines[self.config.n - 1] {
            Line::End => match self.config.r.as_str() {
                "1" => Status::Accepted,
                ERROR => Status::Error,
                _ => Status::Rejected,
            },
            _ => Status::Running,
        }
    }

    /// Un pas C ⊢ C'. Retorna `false` si ja estava aturat (a `fi` no hi ha C').
    pub fn step(&mut self) -> bool {
        if self.status() != Status::Running {
            return false;
        }
        self.history.push(self.config.clone());
        let n_f = self.prog.n_f();
        let c = &mut self.config;
        let mut next = c.n + 1;
        match &self.prog.lines[c.n - 1] {
            Line::Right(v) => c.tapes[*v].ptr += 1,
            Line::Left(v) => {
                if c.tapes[*v].ptr == 0 {
                    c.r = ERROR.into();
                    next = n_f;
                } else {
                    c.tapes[*v].ptr -= 1;
                }
            }
            Line::Write(target, t) => {
                let val = eval(c, t);
                match target {
                    None => c.r = val,
                    Some(v) => c.tapes[*v].write(&val),
                }
            }
            Line::If { cond, on_false } | Line::While { cond, on_false } => {
                if !holds(c, cond) {
                    next = *on_false;
                }
            }
            Line::Else { to } | Line::EndWhile { to } => next = *to,
            Line::EndIf => {}
            Line::End => unreachable!(),
        }
        c.n = next;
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

fn eval(c: &Config, t: &CTerm) -> String {
    match t {
        CTerm::Sym(s) => s.clone(),
        CTerm::Read(v) => c.tapes[*v].read().to_string(),
        CTerm::ReadAccept => c.r.clone(),
    }
}

fn holds(c: &Config, k: &CCond) -> bool {
    (eval(c, &k.left) == eval(c, &k.right)) != k.negated
}
