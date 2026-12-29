use turing::machine::{Machine, RunEnd, Status};

fn example(name: &str) -> String {
    std::fs::read_to_string(format!("www/examples/{name}.tc")).unwrap()
}

fn accepts(src: &str, w: &str) -> bool {
    let mut m = Machine::new(turing::load(src).unwrap(), &[w]).unwrap();
    match m.run(100_000) {
        RunEnd::Halted(s) => s == Status::Accepted,
        e => panic!("{w}: {e:?}"),
    }
}

fn check(name: &str, yes: &[&str], no: &[&str]) {
    let src = example(name);
    let c = turing::load(&src).unwrap();
    assert!(c.warnings.is_empty(), "{name}: {:?}", c.warnings);
    for w in yes {
        assert!(accepts(&src, w), "{name} hauria d'acceptar '{w}'");
    }
    for w in no {
        assert!(!accepts(&src, w), "{name} no hauria d'acceptar '{w}'");
    }
}

fn derivation(src: &str, w: &str) -> String {
    let mut m = Machine::new(turing::load(src).unwrap(), &[w]).unwrap();
    let mut v = vec![m.config.to_string()];
    while m.step() {
        v.push(m.config.to_string());
    }
    v.join(" ⊢ ")
}

#[test]
fn rec_anbn() {
    check("rec_anbn", &["", "ab", "aabb", "aaabbb"], &["a", "b", "aab", "abb", "ba", "abab"]);
}

#[test]
fn rec_w2wt_needs_short_circuit_and() {
    check("rec_w2wt", &["2", "020", "01210", "1102011"], &["", "01", "0120", "21", "0122"]);
}

#[test]
fn rec_expressio_ll1() {
    check(
        "recExpressio",
        &["0", "1", "0*1", "[0]", "[0*1]", "[0]*1*[1*[0]]"],
        &["", "*", "0*", "[0", "0]", "01", "[]", "]"],
    );
}

#[test]
fn rec_l_intersection_with_dfa_state_variable() {
    check("rec_L", &["2", "11211", "00200", "011021100"], &["1210", "00201", "112", "1121", "0", "22"]);
    let c = turing::load(&example("rec_L")).unwrap();
    assert_eq!(c.vectors, ["ent", "estat"]);
    assert!(c.text.contains(&"    mentre no buida(pila) i (llegir(ent) = 0 o llegir(ent) = 1) fer".to_string()));
    assert_eq!(turing::compile::header(&c), ["programa rec_L(ent)", "estat: simbol", "pila: tipus_pila"]);
}

#[test]
fn push_word_like_slides() {
    // Transparència «Exemple» del tema 10: (n, abcde, 3, Zhg, 0) ⊢* (n+1, abcde, 3, Zhgcba, 0)
    // ⊢* (n+2, abcde, 3, Zhgcb, 0).
    let src = "programa p(ent)\npila:tipus_pila\n dreta(ent)\n dreta(ent)\n empilar(pila, Z)\n \
               empilar(pila, h)\n empilar(pila, g)\n empilar_par(pila, abc)\n desempilar(pila)\nfi";
    let d = derivation(src, "abcde");
    assert!(d.contains("(6, abcde, 3, Zhg, 0) ⊢ (7, abcde, 3, Zhgcba, 0) ⊢ (8, abcde, 3, Zhgcb, 0)"), "{d}");
}

#[test]
fn empty_stack_errors() {
    let src = "programa p(ent)\npila:tipus_pila\n desempilar(pila)\n escriure(accepta,1)\nfi";
    assert_eq!(derivation(src, "a"), "(1, a, 1, λ, 0) ⊢ (3, a, 1, λ, e)");
    let src = "programa p(ent)\npila:tipus_pila\n si cim(pila) = a llavors\n fsi\nfi";
    assert_eq!(derivation(src, ""), "(1, λ, 1, λ, 0) ⊢ (3, λ, 1, λ, e)");
}

#[test]
fn conditions_precedence_and_dins() {
    let src = "programa p(ent)\n si no llegir(ent) = a o llegir(ent) dins {b, $} i llegir(ent) /= # llavors\n \
               escriure(accepta,1)\n fsi\nfi";
    // no > i > o: (no a) o (dins i /= #)
    for (w, ok) in [("a", false), ("b", true), ("$", true), ("c", true)] {
        assert_eq!(accepts(src, w), ok, "{w}");
    }
    let c = turing::load(src).unwrap();
    assert_eq!(c.text[0], "  si no llegir(ent) = a o llegir(ent) dins {b, $} i llegir(ent) /= # llavors");
}

#[test]
fn simbol_variables() {
    let src = "programa p(ent)\nx, y: simbol\n escriure(x, llegir(ent))\n escriure(y, q_10)\n \
               si llegir(x) = 1 llavors\n escriure(accepta, llegir(y))\n fsi\nfi";
    assert_eq!(derivation(src, "1"), "(1, 1, 1, #, #, 0) ⊢ (2, 1, 1, 1, #, 0) ⊢ (3, 1, 1, 1, q_10, 0) ⊢ (4, 1, 1, 1, q_10, 0) ⊢ (5, 1, 1, 1, q_10, q_10) ⊢ (6, 1, 1, 1, q_10, q_10)");
    let e = turing::load("programa p(ent)\nx: simbol\n dreta(x)\nfi").unwrap_err();
    assert_eq!(e, "Línia 3: 'x' és una variable simbol, no té punter");
}

#[test]
fn stack_declaration_errors() {
    let err = |s: &str| turing::load(s).unwrap_err();
    assert!(err("programa p(ent)\n empilar(pila, a)\nfi").contains("'pila' no està declarat"));
    assert!(err("programa p(ent)\np, q: tipus_pila\nfi").contains("només es pot declarar una pila"));
    assert!(err("programa p(ent)\npila: tipus_pila\n dreta(pila)\nfi").contains("'pila' és la pila"));
    assert!(err("programa p(ent)\nv: vector\n empilar(v, a)\nfi").contains("'v' no és una pila declarada"));
}

#[test]
fn pda_restrictions_are_warnings() {
    let c = turing::load("programa p(ent, w)\nv: vector\npila:tipus_pila\n esquerra(ent)\n escriure(ent, 1)\nfi").unwrap();
    assert_eq!(
        c.warnings,
        [
            "Un autòmat amb pila té un sol vector d'entrada",
            "Un autòmat amb pila no té vectors interns (v)",
            "Línia 4: un autòmat amb pila no pot fer esquerra sobre l'entrada",
            "Línia 5: un autòmat amb pila no pot fer escriure sobre l'entrada",
        ]
    );
}

#[test]
fn routine_stack_is_the_program_stack() {
    let src = "programa posa(x)\np: tipus_pila\n empilar(p, llegir(x))\nfi\n\
               programa main(ent)\npila: tipus_pila\n posa(ent)\n si cim(pila) = a llavors\n escriure(accepta, 1)\n fsi\nfi";
    assert!(accepts(src, "a"));
    assert_eq!(turing::load(src).unwrap().text[0], "  empilar(pila, llegir(ent))");
}
