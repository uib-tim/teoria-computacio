use turing::automata::*;
use turing::machine::{Machine, RunEnd, Status};
use turing::regex::{self, Re};

/// Conté alguna b (AFD complet).
const A: &str = "automat A\ninicials: q0\nfinals: q1\nq0 a -> q0\nq0 b -> q1\nq1 a,b -> q1";
/// Acaba en aa (AFN del tema 7, Σ*aa).
const B: &str = "automat B\ninicials: q0\nfinals: q2\nq0 a,b -> q0\nq0 a -> q1\nq1 a -> q2";
/// a* amb estat pou implícit (AFD parcial del tema 5).
const C: &str = "automat C\nalfabet: a b\ninicials: q0\nfinals: q0\nq0 a -> q0";

fn fa(src: &str) -> Fa {
    parse(src).unwrap().remove(0)
}

fn words(max: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = vec![String::new()];
    for _ in 0..max {
        last = last.iter().flat_map(|w| [format!("{w}a"), format!("{w}b")]).collect();
        all.extend(last.clone());
    }
    all
}

fn same_language(x: &Fa, oracle: impl Fn(&str) -> bool, what: &str) {
    for w in words(7) {
        assert_eq!(x.accepts(&w), oracle(&w), "{what}: '{w}'");
    }
}

/// w ∈ L1·L2 per força bruta.
fn split_any(w: &str, l1: impl Fn(&str) -> bool, l2: impl Fn(&str) -> bool) -> bool {
    (0..=w.len()).any(|i| l1(&w[..i]) && l2(&w[i..]))
}

/// w ∈ L+ per força bruta.
fn plus_oracle(w: &str, l: &dyn Fn(&str) -> bool) -> bool {
    (1..=w.len()).any(|i| l(&w[..i]) && (i == w.len() || plus_oracle(&w[i..], l))) || (w.is_empty() && l(""))
}

/// Pertinença a una expressió regular, directament de la definició (oracle independent).
fn matches(re: &Re, w: &str) -> bool {
    match re {
        Re::Empty => false,
        Re::Eps => w.is_empty(),
        Re::Sym(c) => w.len() == 1 && w.starts_with(*c),
        Re::Union(v) => v.iter().any(|r| matches(r, w)),
        Re::Concat(v) => match v.split_first() {
            None => w.is_empty(),
            Some((h, t)) => {
                let rest = Re::Concat(t.to_vec());
                (0..=w.len()).any(|i| matches(h, &w[..i]) && matches(&rest, &w[i..]))
            }
        },
        Re::Star(r) => w.is_empty() || (1..=w.len()).any(|i| matches(r, &w[..i]) && matches(re, &w[i..])),
    }
}

#[test]
fn determinize_keeps_language() {
    let b = fa(B);
    let d = determinize(&b, "D");
    assert!(!b.is_deterministic() && d.is_deterministic() && d.is_complete());
    same_language(&d, |w| b.accepts(w), "det(B)");
    assert_eq!(d.states, ["{q0}", "{q0,q1}", "{q0,q1,q2}"]);
}

#[test]
fn complement_needs_dfa_and_adds_pou() {
    let b = fa(B);
    assert!(complement(&b, "X").is_err());
    let c = fa(C);
    let cc = complement(&c, "cC").unwrap();
    assert!(cc.states.contains(&"pou".to_string()));
    same_language(&cc, |w| !c.accepts(w), "comp(C)");
    let d = complement(&determinize(&b, "D"), "X").unwrap();
    same_language(&d, |w| !b.accepts(w), "comp(det(B))");
}

#[test]
fn binary_constructions() {
    let (a, b) = (fa(A), fa(B));
    same_language(&union(&a, &b, "U"), |w| a.accepts(w) || b.accepts(w), "A ∪ B");
    same_language(&intersection(&a, &b, "I"), |w| a.accepts(w) && b.accepts(w), "A ∩ B");
    same_language(&concat(&a, &b, "C"), |w| split_any(w, |x| a.accepts(x), |y| b.accepts(y)), "A · B");
    same_language(&concat(&b, &a, "C"), |w| split_any(w, |x| b.accepts(x), |y| a.accepts(y)), "B · A");
    // λ ∈ L(C): la concatenació ha de començar també a A.
    let c = fa(C);
    same_language(&concat(&c, &b, "C"), |w| split_any(w, |x| c.accepts(x), |y| b.accepts(y)), "C · B");
    same_language(&concat(&b, &c, "C"), |w| split_any(w, |x| b.accepts(x), |y| c.accepts(y)), "B · C");
    // Noms d'estat repetits: els del segon es reanomenen.
    assert!(union(&a, &b, "U").states.contains(&"q0'".to_string()));
}

#[test]
fn star_plus_and_transpose() {
    let a = fa("automat A\ninicials: q0\nfinals: q1\nq0 a -> q1\nq1 b -> q1");
    let l = |w: &str| a.accepts(w);
    same_language(&plus(&a, "P"), |w| !w.is_empty() && plus_oracle(w, &l), "A+");
    same_language(&star(&a, "S"), |w| w.is_empty() || plus_oracle(w, &l), "A*");
    let b = fa(B);
    same_language(&transpose(&b, "T"), |w| b.accepts(&w.chars().rev().collect::<String>()), "B^t");
}

#[test]
fn regex_to_automaton() {
    for src in ["ab(aa + bb)*", "(a + b)*aa", "λ", "∅", "a*b*", "(ab + λ)*b", "∅* + a∅"] {
        let re = regex::parse(src).unwrap();
        same_language(&from_regex(&re, "E"), |w| matches(&re, w), src);
    }
}

#[test]
fn automaton_to_regex_roundtrip() {
    for src in [A, B, C] {
        let x = fa(src);
        let (_, re) = to_regex(&x);
        same_language(&from_regex(&re, "R"), |w| x.accepts(w), &format!("{} → {re}", x.name));
        let d = determinize(&x, "D");
        let (_, re) = to_regex(&d);
        same_language(&from_regex(&re, "R"), |w| x.accepts(w), &format!("det({}) → {re}", x.name));
    }
}

#[test]
fn equations_like_slides() {
    // Exemple del tema 8: ℓ0 = ℓ0a + ℓ2b + λ, ℓ1 = ℓ1a + ℓ0b, ℓ2 = ℓ2a + ℓ1b
    let x = fa("inicials: 0\nfinals: 1\n0 a -> 0\n0 b -> 1\n1 a -> 1\n1 b -> 2\n2 a -> 2\n2 b -> 0");
    let (eqs, re) = to_regex(&x);
    assert_eq!(eqs, ["ℓ0 = ℓ0a + ℓ2b + λ", "ℓ1 = ℓ0b + ℓ1a", "ℓ2 = ℓ1b + ℓ2a"]);
    same_language(&from_regex(&re, "R"), |w| x.accepts(w), "ℓ1");
}

#[test]
fn dfa_exported_as_program_recognizes_the_same() {
    for src in [A, C, B] {
        let x = fa(src);
        let d = if x.is_deterministic() { x.clone() } else { determinize(&x, "D") };
        assert!(to_program(&x).is_ok() == x.is_deterministic());
        let code = to_program(&d).unwrap();
        let prog = turing::load(&code).unwrap_or_else(|e| panic!("{e}\n{code}"));
        for w in words(5) {
            let mut m = Machine::new(prog.clone(), &[&w]).unwrap();
            let ok = m.run(100_000) == RunEnd::Halted(Status::Accepted);
            assert_eq!(ok, x.accepts(&w), "{}: '{w}'\n{code}", x.name);
        }
    }
}
