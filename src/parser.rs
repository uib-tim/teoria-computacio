//! Sintaxi: `programa nom(v1,...) [w1,...: vector]* Bloc fi`, un o més per fitxer.

use crate::lexer::{tokenize, Tok, Token};

const KEYWORDS: &[&str] = &[
    "programa", "fi", "dreta", "esquerra", "escriure", "llegir", "accepta", "si", "llavors",
    "si_no", "fsi", "mentre", "fer", "fmentre", "ramificar", "amb", "framificar", "vector",
    "simbol", "tipus_pila", "empilar", "desempilar", "empilar_par", "cim", "buida",
];
// `i`, `o`, `no`, `dins` no són reservades: el tema 4 té `i:vector`. Es reconeixen pel context.

#[derive(Debug, Clone, PartialEq)]
pub enum Var {
    Accept,
    Vec(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Term {
    Sym(String),
    Read(Var),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cond {
    pub left: Term,
    pub negated: bool,
    pub right: Term,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Right { vec: String, line: usize },
    Left { vec: String, line: usize },
    Write { target: Var, term: Term, line: usize },
    If { cond: Cond, then: Vec<Stmt>, els: Option<(usize, Vec<Stmt>)>, line: usize, end_line: usize },
    While { cond: Cond, body: Vec<Stmt>, line: usize, end_line: usize },
    /// `rutina(v1, ..., vh)`: s'expandeix abans d'executar (vegeu expand.rs).
    Call { name: String, args: Vec<Arg>, line: usize },
}

#[derive(Debug, Clone)]
pub enum Arg {
    Vec(String),
    /// `llegir(...)` o un símbol: el tema 5 passa `estat_seg(estat, llegir(ent))`.
    Term(Term),
}

#[derive(Debug, Clone)]
pub struct Program {
    pub name: String,
    pub inputs: Vec<String>,
    pub locals: Vec<String>,
    pub body: Vec<Stmt>,
    pub end_line: usize,
}

pub fn parse(src: &str) -> Result<Vec<Program>, String> {
    let mut p = Parser { toks: tokenize(src), pos: 0 };
    let mut progs = vec![p.program()?];
    while p.peek() != &Tok::Eof {
        progs.push(p.program()?);
    }
    Ok(progs)
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
}

fn show(t: &Tok) -> String {
    match t {
        Tok::Ident(s) | Tok::Sym(s) => format!("'{s}'"),
        Tok::LParen => "'('".into(),
        Tok::RParen => "')'".into(),
        Tok::Comma => "','".into(),
        Tok::Colon => "':'".into(),
        Tok::Eq => "'='".into(),
        Tok::Neq => "'/='".into(),
        Tok::LBrace => "'{'".into(),
        Tok::RBrace => "'}'".into(),
        Tok::Eof => "el final del fitxer".into(),
    }
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }
    fn peek_at(&self, k: usize) -> &Tok {
        &self.toks[(self.pos + k).min(self.toks.len() - 1)].tok
    }
    fn line(&self) -> usize {
        self.toks[self.pos].line
    }
    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s == kw)
    }
    fn err<T>(&self, expected: &str) -> Result<T, String> {
        Err(format!("Línia {}: s'esperava {expected}, però s'ha trobat {}", self.line(), show(self.peek())))
    }
    fn expect(&mut self, t: Tok, what: &str) -> Result<(), String> {
        if *self.peek() == t {
            self.pos += 1;
            Ok(())
        } else {
            self.err(what)
        }
    }
    fn kw(&mut self, kw: &str) -> Result<usize, String> {
        let line = self.line();
        if self.is_kw(kw) {
            self.pos += 1;
            Ok(line)
        } else {
            self.err(&format!("'{kw}'"))
        }
    }
    /// Nom (de programa o de vector): identificador que no és paraula clau.
    fn name(&mut self) -> Result<String, String> {
        match self.peek().clone() {
            Tok::Ident(s) if !KEYWORDS.contains(&s.as_str()) => {
                self.pos += 1;
                Ok(s)
            }
            _ => self.err("un nom"),
        }
    }
    fn names(&mut self) -> Result<Vec<String>, String> {
        let mut v = vec![self.name()?];
        while *self.peek() == Tok::Comma {
            self.pos += 1;
            v.push(self.name()?);
        }
        Ok(v)
    }

    fn program(&mut self) -> Result<Program, String> {
        self.kw("programa")?;
        let name = self.name()?;
        self.expect(Tok::LParen, "'('")?;
        let inputs = if *self.peek() == Tok::RParen { vec![] } else { self.names()? };
        self.expect(Tok::RParen, "')'")?;
        // Declaracions `w1, w2: vector`: noms separats per comes seguits de ':'.
        let mut locals = Vec::new();
        loop {
            let mut k = 0;
            while matches!(self.peek_at(k), Tok::Ident(_)) && matches!(self.peek_at(k + 1), Tok::Comma) {
                k += 2;
            }
            if !(matches!(self.peek_at(k), Tok::Ident(_)) && *self.peek_at(k + 1) == Tok::Colon) {
                break;
            }
            locals.extend(self.names()?);
            self.expect(Tok::Colon, "':'")?;
            self.kw("vector")?;
        }
        let body = self.block()?;
        let end_line = self.kw("fi")?;
        Ok(Program { name, inputs, locals, body, end_line })
    }

    fn block(&mut self) -> Result<Vec<Stmt>, String> {
        let mut v = Vec::new();
        while !(self.is_kw("fi") || self.is_kw("si_no") || self.is_kw("fsi") || self.is_kw("fmentre"))
            && *self.peek() != Tok::Eof
        {
            v.push(self.stmt()?);
        }
        Ok(v)
    }

    fn paren_name(&mut self) -> Result<String, String> {
        self.expect(Tok::LParen, "'('")?;
        let n = self.name()?;
        self.expect(Tok::RParen, "')'")?;
        Ok(n)
    }

    fn var(&mut self) -> Result<Var, String> {
        if self.is_kw("accepta") {
            self.pos += 1;
            Ok(Var::Accept)
        } else {
            Ok(Var::Vec(self.name()?))
        }
    }

    fn stmt(&mut self) -> Result<Stmt, String> {
        let line = self.line();
        let Tok::Ident(word) = self.peek().clone() else { return self.err("una instrucció") };
        self.pos += 1;
        Ok(match word.as_str() {
            "dreta" => Stmt::Right { vec: self.paren_name()?, line },
            "esquerra" => Stmt::Left { vec: self.paren_name()?, line },
            "escriure" => {
                self.expect(Tok::LParen, "'('")?;
                let target = self.var()?;
                self.expect(Tok::Comma, "','")?;
                let term = self.term()?;
                self.expect(Tok::RParen, "')'")?;
                Stmt::Write { target, term, line }
            }
            "si" => {
                let cond = self.cond()?;
                self.kw("llavors")?;
                let then = self.block()?;
                let els = if self.is_kw("si_no") {
                    let l = self.kw("si_no")?;
                    Some((l, self.block()?))
                } else {
                    None
                };
                let end_line = self.kw("fsi")?;
                Stmt::If { cond, then, els, line, end_line }
            }
            "mentre" => {
                let cond = self.cond()?;
                self.kw("fer")?;
                let body = self.block()?;
                let end_line = self.kw("fmentre")?;
                Stmt::While { cond, body, line, end_line }
            }
            name if !KEYWORDS.contains(&name) && *self.peek() == Tok::LParen => {
                self.pos += 1;
                let mut args = Vec::new();
                if *self.peek() != Tok::RParen {
                    args.push(self.arg()?);
                    while *self.peek() == Tok::Comma {
                        self.pos += 1;
                        args.push(self.arg()?);
                    }
                }
                self.expect(Tok::RParen, "')'")?;
                Stmt::Call { name: word.clone(), args, line }
            }
            _ => {
                self.pos -= 1;
                return self.err("una instrucció");
            }
        })
    }

    fn arg(&mut self) -> Result<Arg, String> {
        match self.peek() {
            Tok::Ident(s) if s != "llegir" => Ok(Arg::Vec(self.name()?)),
            _ => Ok(Arg::Term(self.term()?)),
        }
    }

    fn cond(&mut self) -> Result<Cond, String> {
        let left = self.term()?;
        let negated = match self.peek() {
            Tok::Eq => false,
            Tok::Neq => true,
            _ => return self.err("'=' o '/='"),
        };
        self.pos += 1;
        let right = self.term()?;
        Ok(Cond { left, negated, right })
    }

    fn term(&mut self) -> Result<Term, String> {
        match self.peek().clone() {
            Tok::Ident(s) if s == "llegir" => {
                self.pos += 1;
                self.expect(Tok::LParen, "'('")?;
                let v = self.var()?;
                self.expect(Tok::RParen, "')'")?;
                Ok(Term::Read(v))
            }
            Tok::Ident(s) if KEYWORDS.contains(&s.as_str()) => self.err("un símbol o llegir(...)"),
            // Un identificador en posició de terme és un símbol (p0, S, a...).
            Tok::Ident(s) | Tok::Sym(s) => {
                self.pos += 1;
                Ok(Term::Sym(s))
            }
            _ => self.err("un símbol o llegir(...)"),
        }
    }
}
