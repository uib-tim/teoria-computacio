//! Autòmats finits (temes 5–8): AFN A = (Q, Σ, δ, I, F) sense transicions λ, com als apunts.
//! Un AFD és un AFN amb un sol inicial i |δ(q, a)| ≤ 1 (transició absent = estat pou implícit).

use crate::regex::{is_reserved, Re};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;

pub type Set = BTreeSet<usize>;

#[derive(Debug, Clone)]
pub struct Fa {
    pub name: String,
    pub states: Vec<String>,
    pub alphabet: Vec<char>,
    pub initials: Set,
    pub finals: Set,
    pub delta: BTreeMap<(usize, char), Set>,
}

impl Fa {
    fn new(name: &str) -> Fa {
        Fa { name: name.into(), states: vec![], alphabet: vec![], initials: Set::new(), finals: Set::new(), delta: BTreeMap::new() }
    }

    fn state(&mut self, s: &str) -> usize {
        self.states.iter().position(|x| x == s).unwrap_or_else(|| {
            self.states.push(s.into());
            self.states.len() - 1
        })
    }

    fn add_symbol(&mut self, c: char) {
        if !self.alphabet.contains(&c) {
            self.alphabet.push(c);
        }
    }

    fn add(&mut self, p: usize, a: char, q: usize) {
        self.delta.entry((p, a)).or_default().insert(q);
    }

    pub fn next(&self, p: usize, a: char) -> Set {
        self.delta.get(&(p, a)).cloned().unwrap_or_default()
    }

    fn step_set(&self, s: &Set, a: char) -> Set {
        s.iter().flat_map(|&p| self.next(p, a)).collect()
    }

    pub fn is_deterministic(&self) -> bool {
        self.initials.len() == 1 && self.delta.values().all(|t| t.len() <= 1)
    }

    pub fn is_complete(&self) -> bool {
        (0..self.states.len()).all(|p| self.alphabet.iter().all(|&a| !self.next(p, a).is_empty()))
    }

    pub fn accepts(&self, w: &str) -> bool {
        let mut s = self.initials.clone();
        for a in w.chars() {
            s = self.step_set(&s, a);
        }
        !s.is_disjoint(&self.finals)
    }

    /// Simulació: a cada pas, el conjunt d'estats actius i el que queda per llegir.
    /// En un AFD és la seqüència de configuracions (q, w) ⊢ (p, w').
    pub fn trace(&self, w: &str) -> Vec<(Set, String)> {
        let chars: Vec<char> = w.chars().collect();
        let mut s = self.initials.clone();
        let mut out = vec![(s.clone(), w.to_string())];
        for (i, &a) in chars.iter().enumerate() {
            s = self.step_set(&s, a);
            out.push((s.clone(), chars[i + 1..].iter().collect()));
            if s.is_empty() {
                break;
            }
        }
        out
    }

    pub fn set_name(&self, s: &Set) -> String {
        if s.is_empty() {
            return "∅".into();
        }
        let mut v: Vec<&str> = s.iter().map(|&i| self.states[i].as_str()).collect();
        v.sort();
        format!("{{{}}}", v.join(","))
    }
}

// ── Format de text ────────────────────────────────────────────────────────

/// ```text
/// automat A
/// estats: q0 q1 q2        -- opcional (si no, per ordre d'aparició)
/// alfabet: a b            -- opcional
/// inicials: q0            -- més d'un ⇒ AFN
/// finals: q2
/// q0 a -> q0
/// q0 a,b -> q1 q2         -- més d'un destí ⇒ AFN
/// ```
pub fn parse(src: &str) -> Result<Vec<Fa>, String> {
    let mut out: Vec<(Fa, usize)> = Vec::new();
    for (idx, raw) in src.lines().enumerate() {
        let line = idx + 1;
        let text = raw.split("--").next().unwrap().trim();
        if text.is_empty() {
            continue;
        }
        let err = |m: &str| format!("Línia {line}: {m}");
        if let Some(name) = text.strip_prefix("automat") {
            let name = name.trim();
            if name.is_empty() || name.contains(char::is_whitespace) {
                return Err(err("s'esperava 'automat NOM' (un nom sense espais)"));
            }
            if out.iter().any(|(f, _)| f.name == name) {
                return Err(err(&format!("ja hi ha un autòmat anomenat '{name}'")));
            }
            out.push((Fa::new(name), line));
            continue;
        }
        if out.is_empty() {
            out.push((Fa::new("A"), line));
        }
        let fa = &mut out.last_mut().unwrap().0;
        if let Some((key, rest)) = text.split_once(':') {
            // Els noms d'estat poden tenir comes ({q0,q1}, (p,q)): només els símbols es separen per comes.
            let items: Vec<&str> = rest.split_whitespace().collect();
            match key.trim() {
                "estats" => {
                    for s in items {
                        fa.state(s);
                    }
                }
                "alfabet" => {
                    for s in items.iter().flat_map(|s| s.split(',')).filter(|s| !s.is_empty()) {
                        let c = symbol(s).map_err(|m| err(&m))?;
                        fa.add_symbol(c);
                    }
                }
                "inicial" | "inicials" => {
                    for s in items {
                        let q = fa.state(s);
                        fa.initials.insert(q);
                    }
                }
                "final" | "finals" => {
                    for s in items {
                        let q = fa.state(s);
                        fa.finals.insert(q);
                    }
                }
                k => return Err(err(&format!("clau desconeguda '{k}' (estats, alfabet, inicials, finals)"))),
            }
            continue;
        }
        let Some((lhs, rhs)) = text.split_once("->") else {
            return Err(err("s'esperava una transició 'p a -> q'"));
        };
        let mut lhs = lhs.split_whitespace();
        let (Some(p), Some(syms), None) = (lhs.next(), lhs.next(), lhs.next()) else {
            return Err(err("la transició ha de ser 'estat símbols -> estats'"));
        };
        let targets: Vec<&str> = rhs.split_whitespace().collect();
        if targets.is_empty() {
            return Err(err("falta l'estat de destí"));
        }
        let p = fa.state(p);
        for s in syms.split(',').filter(|s| !s.is_empty()) {
            if s == "λ" || s == "ε" {
                return Err(err("els autòmats dels apunts no tenen transicions λ"));
            }
            let a = symbol(s).map_err(|m| err(&m))?;
            fa.add_symbol(a);
            for t in &targets {
                let q = fa.state(t);
                fa.add(p, a, q);
            }
        }
    }
    let mut res = Vec::new();
    for (fa, line) in out {
        if fa.initials.is_empty() {
            return Err(format!("Línia {line}: l'autòmat '{}' no té cap estat inicial", fa.name));
        }
        res.push(fa);
    }
    if res.is_empty() {
        return Err("No hi ha cap autòmat".into());
    }
    Ok(res)
}

fn symbol(s: &str) -> Result<char, String> {
    let mut it = s.chars();
    match (it.next(), it.next()) {
        (Some(c), None) if !is_reserved(c) && c != '#' && c != ',' => Ok(c),
        _ => Err(format!("'{s}' no és un símbol vàlid (un sol caràcter, no reservat)")),
    }
}

pub fn print(fa: &Fa) -> String {
    let names = |s: &Set| s.iter().map(|&i| fa.states[i].clone()).collect::<Vec<_>>().join(" ");
    let mut out = format!("automat {}\n", fa.name);
    let _ = writeln!(out, "estats: {}", fa.states.join(" "));
    let _ = writeln!(out, "alfabet: {}", fa.alphabet.iter().map(char::to_string).collect::<Vec<_>>().join(" "));
    let _ = writeln!(out, "inicials: {}", names(&fa.initials));
    let _ = writeln!(out, "finals: {}", names(&fa.finals));
    // Agrupa per (origen, destins): `p a,b -> q`.
    let mut groups: BTreeMap<(usize, Set), Vec<char>> = BTreeMap::new();
    for p in 0..fa.states.len() {
        for &a in &fa.alphabet {
            let t = fa.next(p, a);
            if !t.is_empty() {
                groups.entry((p, t)).or_default().push(a);
            }
        }
    }
    for ((p, t), syms) in groups {
        let s: Vec<String> = syms.iter().map(char::to_string).collect();
        let _ = writeln!(out, "{} {} -> {}", fa.states[p], s.join(","), names(&t));
    }
    out
}

// ── Construccions (temes 6 i 7) ───────────────────────────────────────────

fn alphabet_union(a: &Fa, b: &Fa) -> Vec<char> {
    let mut v = a.alphabet.clone();
    for &c in &b.alphabet {
        if !v.contains(&c) {
            v.push(c);
        }
    }
    v
}

/// Determinització pel mètode dels subconjunts (només els accessibles des de I).
pub fn determinize(a: &Fa, name: &str) -> Fa {
    let mut r = Fa::new(name);
    r.alphabet = a.alphabet.clone();
    let mut seen: Vec<Set> = vec![a.initials.clone()];
    let mut queue = VecDeque::from([0]);
    r.state(&a.set_name(&a.initials));
    r.initials.insert(0);
    while let Some(i) = queue.pop_front() {
        let s = seen[i].clone();
        if !s.is_disjoint(&a.finals) {
            r.finals.insert(i);
        }
        for &c in &a.alphabet {
            let t = a.step_set(&s, c);
            let j = seen.iter().position(|x| *x == t).unwrap_or_else(|| {
                seen.push(t.clone());
                queue.push_back(seen.len() - 1);
                r.state(&a.set_name(&t))
            });
            r.add(i, c, j);
        }
    }
    r
}

/// Complementari: sobre un AFD complet, F passa a ser Q − F (s'hi afegeix un estat pou si cal).
pub fn complement(a: &Fa, name: &str) -> Result<Fa, String> {
    if !a.is_deterministic() {
        return Err(format!("El complementari es fa sobre un AFD: determinitza '{}' primer", a.name));
    }
    let mut r = a.clone();
    r.name = name.into();
    if !r.is_complete() {
        let pou = fresh(&r.states, "pou");
        let p = r.state(&pou);
        for q in 0..r.states.len() {
            for &c in &a.alphabet {
                if r.next(q, c).is_empty() {
                    r.add(q, c, p);
                }
            }
        }
    }
    r.finals = (0..r.states.len()).filter(|q| !r.finals.contains(q)).collect();
    Ok(r)
}

/// Producte: Q1 × Q2, I1 × I2, F1 × F2, δ((p,q),a) = δ1(p,a) × δ2(q,a).
pub fn intersection(a: &Fa, b: &Fa, name: &str) -> Fa {
    let mut r = Fa::new(name);
    r.alphabet = a.alphabet.iter().copied().filter(|c| b.alphabet.contains(c)).collect();
    let idx = |p: usize, q: usize| p * b.states.len() + q;
    for p in &a.states {
        for q in &b.states {
            r.states.push(format!("({p},{q})"));
        }
    }
    for p in 0..a.states.len() {
        for q in 0..b.states.len() {
            if a.initials.contains(&p) && b.initials.contains(&q) {
                r.initials.insert(idx(p, q));
            }
            if a.finals.contains(&p) && b.finals.contains(&q) {
                r.finals.insert(idx(p, q));
            }
            for &c in &r.alphabet.clone() {
                for p2 in a.next(p, c) {
                    for q2 in b.next(q, c) {
                        r.add(idx(p, q), c, idx(p2, q2));
                    }
                }
            }
        }
    }
    trim(&r)
}

/// Copia els estats de `b` dins `r` amb noms que no xoquin (q0 → q0'). Retorna el desplaçament.
fn disjoint_into(r: &mut Fa, b: &Fa) -> usize {
    let off = r.states.len();
    for s in &b.states {
        let mut n = s.clone();
        while r.states.contains(&n) || (n != *s && b.states.contains(&n)) {
            n.push('\'');
        }
        r.states.push(n);
    }
    for (&(p, c), t) in &b.delta {
        for &q in t {
            r.add(p + off, c, q + off);
        }
    }
    off
}

/// Unió: els dos diagrames junts (Q1 ∪ Q2, δ1 ∪ δ2, I1 ∪ I2, F1 ∪ F2).
pub fn union(a: &Fa, b: &Fa, name: &str) -> Fa {
    let mut r = a.clone();
    r.name = name.into();
    r.alphabet = alphabet_union(a, b);
    let off = disjoint_into(&mut r, b);
    r.initials.extend(b.initials.iter().map(|q| q + off));
    r.finals.extend(b.finals.iter().map(|q| q + off));
    r
}

/// Concatenació: F = F2; I = I1 (∪ I2 si λ ∈ L(A1)); δ1(q,a) ∪ I2 si δ1(q,a) toca F1.
pub fn concat(a: &Fa, b: &Fa, name: &str) -> Fa {
    let mut r = a.clone();
    r.name = name.into();
    r.alphabet = alphabet_union(a, b);
    let off = disjoint_into(&mut r, b);
    let i2: Set = b.initials.iter().map(|q| q + off).collect();
    for (&(p, c), t) in &a.delta {
        if !t.is_disjoint(&a.finals) {
            r.delta.get_mut(&(p, c)).unwrap().extend(&i2);
        }
    }
    if !a.initials.is_disjoint(&a.finals) {
        r.initials.extend(&i2);
    }
    r.finals = b.finals.iter().map(|q| q + off).collect();
    r
}

/// L+: des d'un estat final es pot continuar com des d'un inicial.
pub fn plus(a: &Fa, name: &str) -> Fa {
    let mut r = a.clone();
    r.name = name.into();
    for &f in &a.finals {
        for &c in &a.alphabet {
            let extra = a.step_set(&a.initials, c);
            if !extra.is_empty() {
                r.delta.entry((f, c)).or_default().extend(extra);
            }
        }
    }
    r
}

/// L* = L+ ∪ {λ}: a L+ s'hi afegeix un estat **nou** inicial i final (no se'n pot reutilitzar cap).
pub fn star(a: &Fa, name: &str) -> Fa {
    let mut r = plus(a, name);
    let n = fresh(&r.states, "q_λ");
    let q = r.state(&n);
    r.initials.insert(q);
    r.finals.insert(q);
    r
}

/// Transposat: fletxes girades, inicials ↔ finals. Reconeix les paraules girades.
pub fn transpose(a: &Fa, name: &str) -> Fa {
    let mut r = Fa::new(name);
    r.states = a.states.clone();
    r.alphabet = a.alphabet.clone();
    r.initials = a.finals.clone();
    r.finals = a.initials.clone();
    for (&(p, c), t) in &a.delta {
        for &q in t {
            r.add(q, c, p);
        }
    }
    r
}

/// Deixa només els estats accessibles des de I, i els renumera.
fn trim(a: &Fa) -> Fa {
    let mut seen: Vec<usize> = a.initials.iter().copied().collect();
    let mut i = 0;
    while i < seen.len() {
        for &c in &a.alphabet {
            for q in a.next(seen[i], c) {
                if !seen.contains(&q) {
                    seen.push(q);
                }
            }
        }
        i += 1;
    }
    seen.sort();
    let mut r = Fa::new(&a.name);
    r.alphabet = a.alphabet.clone();
    let map = |q: usize| seen.iter().position(|&x| x == q).unwrap();
    r.states = seen.iter().map(|&q| a.states[q].clone()).collect();
    r.initials = a.initials.iter().map(|&q| map(q)).collect();
    r.finals = a.finals.iter().filter(|q| seen.contains(q)).map(|&q| map(q)).collect();
    for (&(p, c), t) in &a.delta {
        if seen.contains(&p) {
            for &q in t {
                r.add(map(p), c, map(q));
            }
        }
    }
    r
}

pub fn fresh(taken: &[String], base: &str) -> String {
    let mut n = base.to_string();
    let mut k = 2;
    while taken.contains(&n) {
        n = format!("{base}_{k}");
        k += 1;
    }
    n
}

// ── Expressions regulars (tema 8) ─────────────────────────────────────────

/// Expressió → AFN, amb els autòmats bàsics (λ, ∅, a) i les construccions de la unió, la
/// concatenació i l'estrella. Els estats es reanomenen q0, q1, ... al final.
pub fn from_regex(re: &Re, name: &str) -> Fa {
    fn build(re: &Re) -> Fa {
        match re {
            Re::Eps => {
                let mut f = Fa::new("");
                f.state("q0");
                f.initials.insert(0);
                f.finals.insert(0);
                f
            }
            Re::Empty => {
                let mut f = Fa::new("");
                f.state("q0");
                f.initials.insert(0);
                f
            }
            Re::Sym(c) => {
                let mut f = Fa::new("");
                let (p, q) = (f.state("q0"), f.state("q1"));
                f.alphabet.push(*c);
                f.add(p, *c, q);
                f.initials.insert(p);
                f.finals.insert(q);
                f
            }
            Re::Union(v) => v.iter().map(build).reduce(|a, b| union(&a, &b, "")).unwrap(),
            Re::Concat(v) => v.iter().map(build).reduce(|a, b| concat(&a, &b, "")).unwrap(),
            Re::Star(r) => star(&build(r), ""),
        }
    }
    let mut f = trim(&build(re));
    f.name = name.into();
    f.states = (0..f.states.len()).map(|i| format!("q{i}")).collect();
    f
}

/// AFN → expressió: sistema d'equacions dels significats per l'esquerra
/// ℓq = Σ ℓp·a (per a cada q ∈ δ(p,a)) + λ (si q ∈ I), resolt amb el lema d'Arden
/// (X = XA + B ⇒ X = BA*). L(A) = Σ ℓq per a q ∈ F. Retorna les equacions i l'expressió.
pub fn to_regex(a: &Fa) -> (Vec<String>, Re) {
    let n = a.states.len();
    // eq[q] = (coeficients[p], constant): ℓq = Σ ℓp·coef[p] + cst
    let mut eq: Vec<(Vec<Re>, Re)> = (0..n)
        .map(|q| {
            let coef = (0..n)
                .map(|p| Re::union(a.alphabet.iter().filter(|&&c| a.next(p, c).contains(&q)).map(|&c| Re::Sym(c)).collect()))
                .collect();
            (coef, if a.initials.contains(&q) { Re::Eps } else { Re::Empty })
        })
        .collect();
    let show = |q: usize, e: &(Vec<Re>, Re)| {
        let mut terms: Vec<String> = (0..n)
            .filter(|&p| e.0[p] != Re::Empty)
            .map(|p| match &e.0[p] {
                Re::Union(_) => format!("ℓ{}({})", a.states[p], e.0[p]),
                c => format!("ℓ{}{}", a.states[p], c),
            })
            .collect();
        if e.1 != Re::Empty {
            terms.push(e.1.to_string());
        }
        format!("ℓ{} = {}", a.states[q], if terms.is_empty() { "∅".into() } else { terms.join(" + ") })
    };
    let equations = (0..n).map(|q| show(q, &eq[q])).collect();
    for k in (0..n).rev() {
        // Arden a l'equació k: ℓk = ℓk·A + resta ⇒ ℓk = resta·A*
        let s = Re::star(std::mem::replace(&mut eq[k].0[k], Re::Empty));
        for c in eq[k].0.iter_mut() {
            *c = Re::concat(vec![c.clone(), s.clone()]);
        }
        eq[k].1 = Re::concat(vec![eq[k].1.clone(), s]);
        // Substitució de ℓk a les altres equacions.
        let ek = eq[k].clone();
        for (i, e) in eq.iter_mut().enumerate() {
            if i == k {
                continue;
            }
            let c = std::mem::replace(&mut e.0[k], Re::Empty);
            if c == Re::Empty {
                continue;
            }
            for p in 0..n {
                e.0[p] = Re::union(vec![e.0[p].clone(), Re::concat(vec![ek.0[p].clone(), c.clone()])]);
            }
            e.1 = Re::union(vec![e.1.clone(), Re::concat(vec![ek.1.clone(), c])]);
        }
    }
    // Ara cada ℓk és una constant (les altres variables ja s'han substituït).
    let re = Re::union(a.finals.iter().map(|&q| eq[q].1.clone()).collect());
    (equations, re)
}

// ── Pont amb els programes (tema 5) ───────────────────────────────────────

/// Genera `estat_seg` + `rec_NOM` com al tema 5, amb l'estat en una variable `simbol`.
pub fn to_program(a: &Fa) -> Result<String, String> {
    if !a.is_deterministic() {
        return Err(format!("Per generar el programa cal un AFD: determinitza '{}' primer", a.name));
    }
    if let Some(c) = a.alphabet.iter().find(|c| !(c.is_alphanumeric() || "$&*[]@!?<>|%^~;'\"".contains(**c))) {
        return Err(format!("El símbol '{c}' no es pot fer servir en un programa"));
    }
    let ident = |s: &str| {
        s.chars().next().is_some_and(|c| c.is_alphabetic())
            && s.chars().all(|c| c.is_alphanumeric() || c == '_')
            && !["si", "fi", "amb", "fer", "pila", "cim", "buida", "i", "o", "no", "dins"].contains(&s)
    };
    let rename = !a.states.iter().all(|s| ident(s));
    let names: Vec<String> = (0..a.states.len()).map(|i| if rename { format!("e{i}") } else { a.states[i].clone() }).collect();
    let pou = fresh(&names, "pou");
    let mut o = String::new();
    let _ = writeln!(o, "-- Generat a partir de l'AFD '{}' (tema 5). Transició absent = estat {pou}.", a.name);
    if rename {
        for (i, s) in a.states.iter().enumerate() {
            let _ = writeln!(o, "--   {} = {s}", names[i]);
        }
    }
    let _ = writeln!(o, "programa estat_seg(estat, sigma)");
    let mut depth = 1;
    let ind = |d: usize| "  ".repeat(d);
    let mut closes = 0;
    for (p, name) in names.iter().enumerate() {
        let _ = writeln!(o, "{}si llegir(estat) = {name} llavors", ind(depth));
        let mut inner = 0;
        for &c in &a.alphabet {
            let t = a.next(p, c);
            let Some(&q) = t.iter().next() else { continue };
            let _ = writeln!(o, "{}si llegir(sigma) = {c} llavors", ind(depth + 1 + inner));
            let _ = writeln!(o, "{}escriure(estat, {})", ind(depth + 2 + inner), names[q]);
            let _ = writeln!(o, "{}si_no", ind(depth + 1 + inner));
            inner += 1;
        }
        let _ = writeln!(o, "{}escriure(estat, {pou})", ind(depth + 1 + inner));
        for k in (0..inner).rev() {
            let _ = writeln!(o, "{}fsi", ind(depth + 1 + k));
        }
        let _ = writeln!(o, "{}si_no", ind(depth));
        depth += 1;
        closes += 1;
    }
    let _ = writeln!(o, "{}escriure(estat, {pou})", ind(depth));
    for k in (0..closes).rev() {
        let _ = writeln!(o, "{}fsi", ind(k + 1));
    }
    let _ = writeln!(o, "fi\n");
    let init = names[*a.initials.iter().next().unwrap()].clone();
    let finals: Vec<&str> = a.finals.iter().map(|&q| names[q].as_str()).collect();
    let _ = writeln!(o, "programa rec_{}(ent)", if ident(&a.name) { a.name.clone() } else { "afd".into() });
    let _ = writeln!(o, "estat : simbol");
    let _ = writeln!(o, "  escriure(estat, {init})");
    let _ = writeln!(o, "  mentre llegir(ent) /= # fer");
    let _ = writeln!(o, "    estat_seg(estat, llegir(ent))");
    let _ = writeln!(o, "    dreta(ent)");
    let _ = writeln!(o, "  fmentre");
    if !finals.is_empty() {
        let _ = writeln!(o, "  si llegir(estat) dins {{{}}} llavors", finals.join(", "));
        let _ = writeln!(o, "    escriure(accepta, 1)");
        let _ = writeln!(o, "  fsi");
    }
    let _ = writeln!(o, "fi");
    Ok(o)
}

// ── Diagrama SVG ──────────────────────────────────────────────────────────

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Diagrama de transició: estats en cercle, inicials amb fletxa, finals amb doble cercle.
/// Cada estat és `<g class="fa-st" data-i="k">` perquè la pàgina el pugui ressaltar.
pub fn svg(a: &Fa) -> String {
    let n = a.states.len();
    // Radi per estat segons la llargària del nom.
    let rs: Vec<f64> = a.states.iter().map(|s| (6.0 + 3.6 * s.chars().count() as f64).max(20.0)).collect();
    let around: f64 = rs.iter().map(|r| 2.0 * r + 40.0).sum();
    let big = if n <= 1 { 0.0 } else { (around / (2.0 * std::f64::consts::PI)).max(90.0) };
    let size = 2.0 * big + 140.0;
    let c = size / 2.0;
    let pos: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let t = std::f64::consts::PI + 2.0 * std::f64::consts::PI * i as f64 / n.max(1) as f64;
            (c + big * t.cos(), c + big * t.sin())
        })
        .collect();
    let mut o = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size:.0} {size:.0}" class="fa-svg"><defs><marker id="arr" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" class="fa-arrow"/></marker></defs>"#
    );
    let mut labels: BTreeMap<(usize, usize), Vec<char>> = BTreeMap::new();
    for (&(p, ch), t) in &a.delta {
        for &q in t {
            labels.entry((p, q)).or_default().push(ch);
        }
    }
    for (&(p, q), chs) in &labels {
        let text = esc(&chs.iter().map(char::to_string).collect::<Vec<_>>().join(", "));
        let (x1, y1) = pos[p];
        let r = rs[p];
        if p == q {
            // Bucle cap a fora del cercle.
            let (dx, dy) = if n == 1 { (0.0, -1.0) } else { ((x1 - c) / big, (y1 - c) / big) };
            let (px, py) = (-dy, dx);
            let (ax, ay) = (x1 + dx * r + px * 8.0, y1 + dy * r + py * 8.0);
            let (bx, by) = (x1 + dx * r - px * 8.0, y1 + dy * r - py * 8.0);
            let (k1x, k1y) = (x1 + dx * 60.0 + px * 30.0, y1 + dy * 60.0 + py * 30.0);
            let (k2x, k2y) = (x1 + dx * 60.0 - px * 30.0, y1 + dy * 60.0 - py * 30.0);
            let _ = write!(
                o,
                r#"<path d="M{ax:.1},{ay:.1} C{k1x:.1},{k1y:.1} {k2x:.1},{k2y:.1} {bx:.1},{by:.1}" class="fa-edge" marker-end="url(#arr)"/><text x="{:.1}" y="{:.1}" class="fa-label">{text}</text>"#,
                x1 + dx * 58.0,
                y1 + dy * 58.0 + 4.0
            );
            continue;
        }
        let (x2, y2) = pos[q];
        let (dx, dy) = (x2 - x1, y2 - y1);
        let len = (dx * dx + dy * dy).sqrt();
        let (ux, uy) = (dx / len, dy / len);
        // Si també hi ha q → p, les dues fletxes es corben.
        let bend = if labels.contains_key(&(q, p)) { 22.0 } else { 0.0 };
        let (nx, ny) = (-uy, ux);
        let (mx, my) = ((x1 + x2) / 2.0 + nx * bend, (y1 + y2) / 2.0 + ny * bend);
        let (sx, sy) = (x1 + ux * r + nx * bend * 0.3, y1 + uy * r + ny * bend * 0.3);
        let (ex, ey) = (x2 - ux * rs[q] + nx * bend * 0.3, y2 - uy * rs[q] + ny * bend * 0.3);
        let _ = write!(
            o,
            r#"<path d="M{sx:.1},{sy:.1} Q{mx:.1},{my:.1} {ex:.1},{ey:.1}" class="fa-edge" marker-end="url(#arr)"/><text x="{:.1}" y="{:.1}" class="fa-label">{text}</text>"#,
            mx + nx * 10.0,
            my + ny * 10.0 + 4.0
        );
    }
    for (i, &(x, y)) in pos.iter().enumerate() {
        let r = rs[i];
        let _ = write!(o, r#"<g class="fa-st" data-i="{i}">"#);
        if a.initials.contains(&i) {
            let (dx, dy) = if n == 1 { (-1.0, 0.0) } else { ((x - c) / big, (y - c) / big) };
            let _ = write!(
                o,
                r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" class="fa-edge" marker-end="url(#arr)"/>"#,
                x + dx * (r + 30.0),
                y + dy * (r + 30.0),
                x + dx * r,
                y + dy * r
            );
        }
        let _ = write!(o, r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r}" class="fa-node"/>"#);
        if a.finals.contains(&i) {
            let _ = write!(o, r#"<circle cx="{x:.1}" cy="{y:.1}" r="{}" class="fa-node fa-final"/>"#, r - 4.0);
        }
        let _ = write!(o, r#"<text x="{x:.1}" y="{:.1}" class="fa-name">{}</text></g>"#, y + 4.0, esc(&a.states[i]));
    }
    o.push_str("</svg>");
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "automat A\ninicials: q0\nfinals: q1\nq0 a -> q0\nq0 b -> q1\nq1 a,b -> q1\n";

    #[test]
    fn parse_print_roundtrip() {
        let fa = &parse(A).unwrap()[0];
        assert!(fa.is_deterministic() && fa.is_complete());
        let again = &parse(&print(fa)).unwrap()[0];
        assert_eq!(print(fa), print(again));
        assert_eq!(print(fa), "automat A\nestats: q0 q1\nalfabet: a b\ninicials: q0\nfinals: q1\nq0 a -> q0\nq0 b -> q1\nq1 a,b -> q1\n");
    }

    #[test]
    fn generated_state_names_survive_roundtrip() {
        let fa = &parse("inicials: q0\nfinals: q1\nq0 a -> q0 q1").unwrap()[0];
        for g in [determinize(fa, "D"), intersection(fa, fa, "I")] {
            let back = &parse(&print(&g)).unwrap()[0];
            assert_eq!(back.states, g.states);
            assert_eq!(print(back), print(&g));
        }
    }

    #[test]
    fn parse_errors() {
        assert!(parse("q0 a -> q1").unwrap_err().contains("no té cap estat inicial"));
        assert!(parse("inicials: q0\nq0 λ -> q1").unwrap_err().contains("transicions λ"));
        assert!(parse("inicials: q0\nq0 ab -> q1").unwrap_err().contains("'ab' no és un símbol vàlid"));
        assert!(parse("inicials: q0\nq0 a q1").unwrap_err().starts_with("Línia 2:"));
    }

    #[test]
    fn trace_dfa() {
        let fa = &parse(A).unwrap()[0];
        let t: Vec<String> = fa.trace("aba").iter().map(|(s, w)| format!("({}, {w})", fa.set_name(s))).collect();
        assert_eq!(t, ["({q0}, aba)", "({q0}, ba)", "({q1}, a)", "({q1}, )"]);
    }

    #[test]
    fn svg_has_one_group_per_state() {
        let fa = &parse(A).unwrap()[0];
        let s = svg(fa);
        assert_eq!(s.matches("class=\"fa-st\"").count(), 2);
        assert_eq!(s.matches("fa-final").count(), 1);
    }
}
