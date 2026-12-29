use turing::batch::{all_words, run, worst};
use turing::machine::{Machine, RunEnd, Status};

fn example(name: &str) -> String {
    std::fs::read_to_string(format!("www/examples/{name}.tc")).unwrap()
}

fn sigma(s: &str) -> Vec<String> {
    s.split(' ').map(String::from).collect()
}

#[test]
fn successor_worst_case_is_linear() {
    // Tema 4: el pitjor cas de longitud n és 1^n, amb 7n + 8 passos ⊢ (7n + 9 comptant fi).
    let p = turing::load(&example("successor")).unwrap();
    let runs: Vec<_> = all_words(&sigma("0 1"), 1, 8).unwrap().iter().map(|w| run(&p, &[&w[0]], 100_000).unwrap()).collect();
    let t = worst(&runs);
    assert_eq!(t.len(), 9);
    for (n, steps) in t {
        assert_eq!(steps, Some(7 * n + 8), "t({n})");
    }
}

#[test]
fn batch_agrees_with_step_by_step_machine() {
    let p = turing::load(&example("zeroperun")).unwrap();
    for w in all_words(&sigma("0 1"), 1, 6).unwrap() {
        let r = run(&p, &[&w[0]], 2000).unwrap();
        let mut m = Machine::new(p.clone(), &[&w[0]]).unwrap();
        match m.run(2000) {
            RunEnd::Halted(s) => assert_eq!((r.steps, r.result), (Some(m.history.len()), s), "{}", w[0]),
            _ => assert_eq!((r.steps, r.result), (None, Status::Running), "{}", w[0]),
        }
    }
}

#[test]
fn nondeterministic_time_counts_every_thread() {
    // recL1 no s'atura mai si hi ha un 0: el temps és infinit encara que l'altra branca accepti.
    let p = turing::load(&example("rec_unio")).unwrap();
    let r = run(&p, &["01"], 5000).unwrap();
    assert_eq!((r.steps, r.result), (None, Status::Accepted));
    // Un programa on cada fil s'atura: el temps és la derivació més llarga.
    let src = "programa p(ent)\n ramificar\n dreta(ent)\n dreta(ent)\n amb\n escriure(accepta,1)\n framificar\nfi";
    let r = run(&turing::load(src).unwrap(), &["1"], 100).unwrap();
    assert_eq!((r.steps, r.result), (Some(5), Status::Accepted));
}

#[test]
fn several_inputs() {
    let src = "programa p(x,y)\n mentre llegir(x)/=# fer\n dreta(x)\n fmentre\nfi";
    let p = turing::load(src).unwrap();
    let w = all_words(&sigma("a b"), 2, 3).unwrap();
    // Tuples (x, y) amb |x| + |y| ≤ 3 sobre {a,b}: Σ_{n=0..3} (n+1)·2^n = 1 + 4 + 12 + 32.
    assert_eq!(w.len(), 49);
    let runs: Vec<_> = w.iter().map(|t| run(&p, &[&t[0], &t[1]], 100).unwrap()).collect();
    // El temps depèn només de |x|: el pitjor cas de longitud total n és |x| = n.
    assert_eq!(worst(&runs).iter().map(|p| p.1.unwrap()).collect::<Vec<_>>(), [1, 4, 7, 10]); // 3|x| + 1
}

#[test]
fn session_batch_json() {
    let src = example("successor");
    let v: serde_json::Value = serde_json::from_str(&turing::wasm::batch(&src, "", true, "", "0 1", 3, 1000)).unwrap();
    assert_eq!(v["rows"].as_array().unwrap().len(), 15);
    assert_eq!(v["rows"][0]["inputs"], "λ");
    assert_eq!(v["worst"][3]["steps"], 29);
    let v: serde_json::Value = serde_json::from_str(&turing::wasm::batch(&src, "", false, "111\nλ", "", 0, 1000)).unwrap();
    assert_eq!(v["rows"][0]["steps"], 29);
    assert_eq!(v["rows"][1]["len"], 0);
    let v: serde_json::Value = serde_json::from_str(&turing::wasm::batch(&src, "", true, "", "0 #", 2, 1000)).unwrap();
    assert!(v["error"].as_str().unwrap().contains("'#'"));
    let v: serde_json::Value = serde_json::from_str(&turing::wasm::batch(&src, "", true, "", " ", 2, 1000)).unwrap();
    assert!(v["error"].as_str().unwrap().contains("buit"));
}
