//! Expressions regulars (tema 8): `λ ∅ a + · *`, amb concatenació implícita.
//! Precedència: `*` > `·` > `+`.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Re {
    Empty,
    Eps,
    Sym(char),
    Union(Vec<Re>),
    Concat(Vec<Re>),
    Star(Box<Re>),
}

impl Re {
    /// Unió simplificada: treu ∅, aplana, ordena i elimina repetits.
    pub fn union(items: Vec<Re>) -> Re {
        let mut v = Vec::new();
        for r in items {
            match r {
                Re::Empty => {}
                Re::Union(xs) => v.extend(xs),
                r => v.push(r),
            }
        }
        v.sort();
        v.dedup();
        // λ + x* = x*
        if v.contains(&Re::Eps) && v.iter().any(|r| matches!(r, Re::Star(_))) {
            v.retain(|r| *r != Re::Eps);
        }
        match v.len() {
            0 => Re::Empty,
            1 => v.pop().unwrap(),
            _ => Re::Union(v),
        }
    }

    /// Concatenació simplificada: ∅ absorbeix, λ és neutre.
    pub fn concat(items: Vec<Re>) -> Re {
        let mut v = Vec::new();
        for r in items {
            match r {
                Re::Empty => return Re::Empty,
                Re::Eps => {}
                Re::Concat(xs) => v.extend(xs),
                r => v.push(r),
            }
        }
        match v.len() {
            0 => Re::Eps,
            1 => v.pop().unwrap(),
            _ => Re::Concat(v),
        }
    }

    pub fn star(r: Re) -> Re {
        match r {
            Re::Empty | Re::Eps => Re::Eps,
            Re::Star(x) => Re::Star(x),
            // (λ + x)* = x*
            Re::Union(v) if v.contains(&Re::Eps) => {
                Re::star(Re::union(v.into_iter().filter(|x| *x != Re::Eps).collect()))
            }
            r => Re::Star(Box::new(r)),
        }
    }

    fn prec(&self) -> u8 {
        match self {
            Re::Union(_) => 1,
            Re::Concat(_) => 2,
            _ => 3,
        }
    }
}

impl fmt::Display for Re {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let wrap = |f: &mut fmt::Formatter, r: &Re, min: u8| {
            if r.prec() < min {
                write!(f, "({r})")
            } else {
                write!(f, "{r}")
            }
        };
        match self {
            Re::Empty => write!(f, "∅"),
            Re::Eps => write!(f, "λ"),
            Re::Sym(c) => write!(f, "{c}"),
            Re::Union(v) => {
                for (i, r) in v.iter().enumerate() {
                    if i > 0 {
                        write!(f, " + ")?;
                    }
                    wrap(f, r, 1)?;
                }
                Ok(())
            }
            Re::Concat(v) => v.iter().try_for_each(|r| wrap(f, r, 3)),
            Re::Star(r) => {
                wrap(f, r, 3)?;
                write!(f, "*")
            }
        }
    }
}

/// Caràcters que no poden ser símbols de l'alfabet.
pub fn is_reserved(c: char) -> bool {
    "()+·.*λε∅".contains(c) || c.is_whitespace()
}

pub fn parse(src: &str) -> Result<Re, String> {
    let chars: Vec<char> = src.chars().filter(|c| !c.is_whitespace()).collect();
    if chars.is_empty() {
        return Err("L'expressió és buida".into());
    }
    let mut p = P { c: chars, i: 0 };
    let r = p.union()?;
    if p.i < p.c.len() {
        return Err(format!("Símbol inesperat '{}' a la posició {}", p.c[p.i], p.i + 1));
    }
    Ok(r)
}

struct P {
    c: Vec<char>,
    i: usize,
}

impl P {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn union(&mut self) -> Result<Re, String> {
        let mut v = vec![self.concat()?];
        while self.peek() == Some('+') {
            self.i += 1;
            v.push(self.concat()?);
        }
        Ok(if v.len() == 1 { v.pop().unwrap() } else { Re::Union(v) })
    }
    fn concat(&mut self) -> Result<Re, String> {
        let mut v = vec![self.star()?];
        loop {
            match self.peek() {
                Some('·' | '.') => {
                    self.i += 1;
                    v.push(self.star()?);
                }
                Some(c) if c == '(' || !is_reserved(c) || "λε∅".contains(c) => v.push(self.star()?),
                _ => break,
            }
        }
        Ok(if v.len() == 1 { v.pop().unwrap() } else { Re::Concat(v) })
    }
    fn star(&mut self) -> Result<Re, String> {
        let mut r = self.atom()?;
        while self.peek() == Some('*') {
            self.i += 1;
            r = Re::Star(Box::new(r));
        }
        Ok(r)
    }
    fn atom(&mut self) -> Result<Re, String> {
        let pos = self.i + 1;
        match self.peek() {
            Some('(') => {
                self.i += 1;
                let r = self.union()?;
                if self.peek() != Some(')') {
                    return Err(format!("Falta ')' a la posició {}", self.i + 1));
                }
                self.i += 1;
                Ok(r)
            }
            Some('λ' | 'ε') => {
                self.i += 1;
                Ok(Re::Eps)
            }
            Some('∅') => {
                self.i += 1;
                Ok(Re::Empty)
            }
            Some(c) if !is_reserved(c) => {
                self.i += 1;
                Ok(Re::Sym(c))
            }
            Some(c) => Err(format!("Símbol inesperat '{c}' a la posició {pos}")),
            None => Err("L'expressió acaba abans d'hora".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_print() {
        let r = parse("ab(aa + bb)*").unwrap();
        assert_eq!(r.to_string(), "ab(aa + bb)*");
        assert_eq!(parse("((a · (a)*) + b)").unwrap().to_string(), "aa* + b");
        assert_eq!(parse("λ + ∅a").unwrap().to_string(), "λ + ∅a");
        assert!(parse("a+").is_err());
        assert!(parse("(a").is_err());
    }

    #[test]
    fn simplification() {
        let a = Re::Sym('a');
        assert_eq!(Re::union(vec![Re::Empty, a.clone(), a.clone()]), a);
        assert_eq!(Re::concat(vec![Re::Eps, a.clone(), Re::Eps]), a);
        assert_eq!(Re::concat(vec![a.clone(), Re::Empty]), Re::Empty);
        assert_eq!(Re::star(Re::star(a.clone())), Re::star(a.clone()));
        assert_eq!(Re::star(Re::union(vec![Re::Eps, a.clone()])), Re::star(a));
    }
}
