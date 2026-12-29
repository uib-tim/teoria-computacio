//! Codificació dels naturals (tema 2): `<n>` és el binari de `n` amb el bit menys
//! significatiu primer (`<54> = 011011`, `<0> = λ`). Els zeros a la dreta no compten:
//! tota paraula sobre {0, 1} és el codi d'algun natural. Precisió arbitrària (dígits decimals).

use crate::compile::Compiled;
use crate::machine::Config;

/// Decimal → `<n>`, sense zeros espuris.
pub fn encode(dec: &str) -> Result<String, String> {
    let dec = dec.trim();
    if dec.is_empty() || !dec.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("'{dec}' no és un nombre natural en decimal"));
    }
    let mut digits: Vec<u8> = dec.bytes().map(|b| b - b'0').collect();
    let mut code = String::new();
    while digits.iter().any(|&d| d != 0) {
        let mut rem = 0;
        for d in digits.iter_mut() {
            let cur = rem * 10 + *d;
            *d = cur / 2;
            rem = cur % 2;
        }
        code.push(if rem == 1 { '1' } else { '0' });
    }
    Ok(code)
}

/// `<n>` → decimal; `None` si la paraula no és sobre {0, 1}.
pub fn decode(code: &str) -> Option<String> {
    if !code.chars().all(|c| c == '0' || c == '1') {
        return None;
    }
    let mut digits = vec![0u8]; // menys significatiu primer
    for bit in code.chars().rev() {
        let mut carry = (bit == '1') as u8;
        for d in digits.iter_mut() {
            let cur = *d * 2 + carry;
            *d = cur % 10;
            carry = cur / 10;
        }
        if carry > 0 {
            digits.push(carry);
        }
    }
    Some(digits.iter().rev().map(|d| (b'0' + d) as char).collect())
}

/// Aplicació computada: si `start` i `end` són la configuració inicial i una d'aturada d'un
/// programa amb entrades binàries, diu què computa. P computa f(x1, ..., xh) = y quan
/// `(1, <x1>, 1, ..., 0) ⊢* (nF, <y>, 1, ..., 1)`: accepta i el punter del primer vector
/// és aparcat. `None` si alguna entrada o el primer vector no és una paraula sobre {0, 1}.
pub fn computed(prog: &Compiled, start: &Config, end: &Config) -> Option<String> {
    if prog.n_inputs == 0 {
        return None;
    }
    let word = |c: &Config, j: usize| c.tapes[j].cells.concat();
    let xs: Option<Vec<String>> = (0..prog.n_inputs).map(|j| decode(&word(start, j))).collect();
    let x = xs?.join(", ");
    let y = decode(&word(end, 0))?;
    let ptr = end.tapes[0].ptr;
    Some(if end.r != "1" {
        format!("no accepta: f({x}) no està definida")
    } else if ptr != 1 {
        format!("el primer vector conté <{y}>, però el punter no és aparcat (i = {ptr}): f({x}) no està definida")
    } else {
        format!("f({x}) = {y}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_from_notes() {
        assert_eq!(encode("54").unwrap(), "011011");
        assert_eq!(encode("0").unwrap(), "");
        assert_eq!(encode(" 007 ").unwrap(), "111");
        assert_eq!(decode("011011000").unwrap(), "54"); // els zeros a la dreta no compten
        assert_eq!(decode("").unwrap(), "0");
        assert_eq!(decode("01#"), None);
        assert!(encode("-3").unwrap_err().contains("'-3'"));
    }

    #[test]
    fn roundtrip_big_numbers() {
        let n = "123456789012345678901234567890";
        assert_eq!(decode(&encode(n).unwrap()).unwrap(), n);
        for k in 0..300u32 {
            assert_eq!(decode(&encode(&k.to_string()).unwrap()).unwrap(), k.to_string());
        }
    }
}
