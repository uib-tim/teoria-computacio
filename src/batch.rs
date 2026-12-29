//! Mode lot (tema 4): executar un programa sobre moltes entrades i mesurar-ne el temps.
//! El temps d'una entrada és el nombre de passos ⊢ de la derivació més llarga entre
//! **tots** els fils d'execució; t(n) és el màxim per a les entrades de longitud n.

use crate::compile::Compiled;
use crate::machine::{initial, status, successors, Status};
use std::collections::HashSet;
use std::fmt::Write;

/// Nombre màxim d'execucions d'un lot, perquè la pàgina no es pengi.
pub const MAX_RUNS: usize = 10_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub inputs: Vec<String>,
    /// Suma de les longituds de les entrades.
    pub len: usize,
    /// `None`: s'ha arribat al límit abans que s'aturassin tots els fils.
    pub steps: Option<usize>,
    pub result: Status,
}

/// Executa per nivells (amplada): a cada nivell, totes les configuracions distintes que
/// encara no s'han aturat fan un pas. En un programa determinista hi ha una sola
/// configuració per nivell. `budget`: nombre màxim de configuracions a expandir.
pub fn run(prog: &Compiled, inputs: &[&str], budget: usize) -> Result<Run, String> {
    let mut level = vec![initial(prog, inputs)?];
    let (mut steps, mut used) = (0, 0);
    let (mut accepted, mut rejected) = (false, false);
    loop {
        let mut next = HashSet::new();
        for c in &level {
            match status(prog, c) {
                Status::Running => next.extend(successors(prog, c)),
                s => {
                    accepted |= s == Status::Accepted;
                    rejected |= s == Status::Rejected;
                }
            }
        }
        used += level.len();
        if next.is_empty() {
            break;
        }
        if used >= budget {
            let result = if accepted { Status::Accepted } else { Status::Running };
            return Ok(Run { inputs: own(inputs), len: total(inputs), steps: None, result });
        }
        steps += 1;
        level = next.into_iter().collect();
    }
    let result = match (accepted, rejected) {
        (true, _) => Status::Accepted,
        (false, true) => Status::Rejected,
        (false, false) => Status::Error,
    };
    Ok(Run { inputs: own(inputs), len: total(inputs), steps: Some(steps), result })
}

fn own(inputs: &[&str]) -> Vec<String> {
    inputs.iter().map(|s| s.to_string()).collect()
}

fn total(inputs: &[&str]) -> usize {
    inputs.iter().map(|s| s.chars().count()).sum()
}

/// Llista d'entrades: una execució per línia; dins la línia, una paraula per vector
/// d'entrada separades per comes. `λ` o res és la paraula buida. Les línies buides i els
/// comentaris `--` s'ignoren (en un programa d'un vector, `λ` sol és una entrada).
pub fn parse_list(text: &str, n_inputs: usize) -> Result<Vec<Vec<String>>, String> {
    let mut out = vec![];
    for (i, line) in text.lines().enumerate() {
        let line = line.split("--").next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<String> = line.split(',').map(|w| w.trim().replace('λ', "")).collect();
        if words.len() != n_inputs {
            return Err(format!("Línia {}: hi ha {} paraules, però el programa té {} vectors d'entrada", i + 1, words.len(), n_inputs));
        }
        out.push(words);
    }
    if out.len() > MAX_RUNS {
        return Err(format!("Massa entrades ({}); el màxim és {MAX_RUNS}", out.len()));
    }
    Ok(out)
}

/// Totes les tuples de `k` paraules sobre `alphabet` amb longitud total ≤ `max_len`,
/// ordenades per longitud total i, dins cada longitud, lexicogràficament.
pub fn all_words(alphabet: &[String], k: usize, max_len: usize) -> Result<Vec<Vec<String>>, String> {
    if alphabet.is_empty() {
        return Err("L'alfabet és buit".into());
    }
    if let Some(s) = alphabet.iter().find(|s| s.chars().count() != 1 || s.as_str() == "#") {
        return Err(format!("'{s}' no és un símbol vàlid de l'alfabet (un caràcter, no '#')"));
    }
    let mut out: Vec<Vec<String>> = vec![];
    let mut by_len: Vec<Vec<Vec<String>>> = vec![vec![vec![String::new(); k]]];
    out.extend(by_len[0].clone());
    for n in 1..=max_len {
        let mut cur = vec![];
        // Cada tupla de longitud n s'obté afegint un símbol al final d'una de les k paraules
        // d'una tupla de longitud n-1; per evitar repetits, només a la darrera no buida o després.
        for t in &by_len[n - 1] {
            let last = t.iter().rposition(|w| !w.is_empty()).unwrap_or(0);
            for j in last..k {
                for a in alphabet {
                    let mut u = t.clone();
                    u[j].push_str(a);
                    cur.push(u);
                }
            }
        }
        cur.sort();
        if out.len() + cur.len() > MAX_RUNS {
            return Err(format!("Massa entrades amb longitud ≤ {max_len} (més de {MAX_RUNS}); redueix n"));
        }
        out.extend(cur.iter().cloned());
        by_len.push(cur);
    }
    Ok(out)
}

/// t(n): per a cada longitud, el màxim de passos (`None` si alguna entrada no s'ha aturat).
pub fn worst(runs: &[Run]) -> Vec<(usize, Option<usize>)> {
    let max_len = runs.iter().map(|r| r.len).max().unwrap_or(0);
    (0..=max_len)
        .filter_map(|n| {
            let of_n: Vec<&Run> = runs.iter().filter(|r| r.len == n).collect();
            if of_n.is_empty() {
                return None;
            }
            let t = of_n.iter().map(|r| r.steps).try_fold(0, |m, s| s.map(|s| m.max(s)));
            Some((n, t))
        })
        .collect()
}

/// Gràfic SVG de t(n). Els punts que no s'aturen es dibuixen a dalt de tot, en vermell.
pub fn chart(points: &[(usize, Option<usize>)]) -> String {
    let (w, h, l, b, t, r) = (520.0, 240.0, 56.0, 30.0, 14.0, 14.0);
    let max_n = points.iter().map(|p| p.0).max().unwrap_or(0).max(1) as f64;
    let min_n = points.iter().map(|p| p.0).min().unwrap_or(0) as f64;
    let max_t = points.iter().filter_map(|p| p.1).max().unwrap_or(0).max(1) as f64;
    let span_n = (max_n - min_n).max(1.0);
    let x = |n: usize| l + (n as f64 - min_n) / span_n * (w - l - r);
    let y = |s: Option<usize>| s.map_or(t - 6.0, |s| h - b - s as f64 / max_t * (h - b - t));
    let mut o = String::new();
    let _ = write!(o, r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" class="tn-svg">"#);
    let _ = write!(o, r#"<path d="M{l},{t} V{} H{}" class="tn-axis"/>"#, h - b, w - r);
    for (v, label) in [(0.0, "0".to_string()), (max_t, format!("{max_t}"))] {
        let yy = h - b - v / max_t * (h - b - t);
        let _ = write!(o, r#"<text x="{}" y="{}" class="tn-tick" text-anchor="end">{label}</text>"#, l - 6.0, yy + 4.0);
    }
    let step = ((span_n / 10.0).ceil() as usize).max(1);
    for (n, _) in points.iter().filter(|p| (p.0 - min_n as usize).is_multiple_of(step)) {
        let _ = write!(o, r#"<text x="{}" y="{}" class="tn-tick" text-anchor="middle">{n}</text>"#, x(*n), h - b + 16.0);
    }
    let _ = write!(o, r#"<text x="{}" y="{}" class="tn-tick" text-anchor="end">n</text>"#, w - r, h - 2.0);
    let _ = write!(o, r#"<text x="{}" y="{}" class="tn-tick">t(n)</text>"#, l + 6.0, t + 4.0);
    let line: Vec<String> = points.iter().filter(|p| p.1.is_some()).map(|&(n, s)| format!("{:.1},{:.1}", x(n), y(s))).collect();
    let _ = write!(o, r#"<polyline points="{}" class="tn-line"/>"#, line.join(" "));
    for &(n, s) in points {
        let cls = if s.is_some() { "tn-pt" } else { "tn-pt tn-inf" };
        let label = s.map_or("∞".into(), |s| s.to_string());
        let _ = write!(o, r#"<circle cx="{:.1}" cy="{:.1}" r="3.5" class="{cls}"><title>t({n}) = {label}</title></circle>"#, x(n), y(s));
    }
    o.push_str("</svg>");
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn words_by_length() {
        let w = all_words(&s(&["0", "1"]), 1, 2).unwrap();
        let w: Vec<&str> = w.iter().map(|t| t[0].as_str()).collect();
        assert_eq!(w, ["", "0", "1", "00", "01", "10", "11"]);
    }

    #[test]
    fn tuples_without_repeats() {
        // Dues paraules sobre {a} amb longitud total ≤ 2: (λ,λ) (a,λ) (λ,a) (aa,λ) (a,a) (λ,aa).
        let w = all_words(&s(&["a"]), 2, 2).unwrap();
        assert_eq!(w.len(), 6);
        let set: HashSet<_> = w.iter().collect();
        assert_eq!(set.len(), 6);
    }

    #[test]
    fn list_parsing() {
        assert_eq!(parse_list("101\nλ\n -- res\n\n11", 1).unwrap(), vec![s(&["101"]), s(&[""]), s(&["11"])]);
        assert_eq!(parse_list("1, λ", 2).unwrap(), vec![s(&["1", ""])]);
        assert!(parse_list("1,0", 1).unwrap_err().contains("Línia 1"));
    }

    #[test]
    fn worst_case() {
        let r = |len, steps| Run { inputs: vec![], len, steps, result: Status::Accepted };
        let w = worst(&[r(0, Some(3)), r(1, Some(5)), r(1, Some(9)), r(2, None)]);
        assert_eq!(w, vec![(0, Some(3)), (1, Some(9)), (2, None)]);
        assert!(chart(&w).contains("tn-inf"));
    }
}
