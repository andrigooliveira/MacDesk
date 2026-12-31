//! O pouco de JSON que os ajustes antigos usam.
#[derive(Clone, PartialEq, Debug)]
pub enum J { Nada, Sim(bool), Num(f64), Txt(String), Lista(Vec<J>), Obj(Vec<(String, J)>) }
impl J {
    pub fn em(&self, chave: &str) -> Option<&J> { if let J::Obj(v) = self { v.iter().find(|c| c.0 == chave).map(|c| &c.1) } else { None } }
    pub fn txt(&self) -> Option<&str> { if let J::Txt(t) = self { Some(t) } else { None } }
    pub fn sim(&self) -> bool { *self == J::Sim(true) }
    pub fn num(&self) -> Option<f64> { if let J::Num(n) = self { Some(*n) } else { None } }
    pub fn escrever(&self) -> String { let mut s = String::new(); por(self, &mut s, 0); s }
}
pub fn ler(t: &str) -> Option<J> {
    let v: Vec<char> = t.trim_start_matches('\u{FEFF}').chars().collect();
    let mut i = 0;
    let r = valor(&v, &mut i, 0)?;
    pular(&v, &mut i);
    (i == v.len()).then_some(r)
}
fn pular(v: &[char], i: &mut usize) { while v.get(*i).is_some_and(|c| c.is_whitespace()) { *i += 1; } }
fn valor(v: &[char], i: &mut usize, fundo: u32) -> Option<J> {
    if fundo > 40 { return None; }
    pular(v, i);
    let palavra = |i: &mut usize, t: &str, j: J| { let n = t.chars().count(); (v.get(*i..*i + n)?.iter().copied().eq(t.chars())).then(|| { *i += n; j }) };
    match *v.get(*i)? {
        '"' => texto(v, i).map(J::Txt),
        't' => palavra(i, "true", J::Sim(true)), 'f' => palavra(i, "false", J::Sim(false)), 'n' => palavra(i, "null", J::Nada),
        a @ ('[' | '{') => {
            *i += 1;
            let (fim, mut l, mut o) = (if a == '[' { ']' } else { '}' }, vec![], vec![]);
            pular(v, i);
            if *v.get(*i)? == fim { *i += 1; } else {
                loop {
                    pular(v, i);
                    if a == '[' { l.push(valor(v, i, fundo + 1)?); } else { let c = texto(v, i)?; pular(v, i); if *v.get(*i)? != ':' { return None; } *i += 1; o.push((c, valor(v, i, fundo + 1)?)); }
                    pular(v, i);
                    let c = *v.get(*i)?;
                    *i += 1;
                    if c == fim { break; } else if c != ',' { return None; }
                }
            }
            Some(if a == '[' { J::Lista(l) } else { J::Obj(o) })
        }
        _ => { let de = *i; while v.get(*i).is_some_and(|c| c.is_ascii_digit() || "+-.eE".contains(*c)) { *i += 1; } v[de..*i].iter().collect::<String>().parse().ok().filter(|n: &f64| n.is_finite()).map(J::Num) }
    }
}
fn texto(v: &[char], i: &mut usize) -> Option<String> {
    if *v.get(*i)? != '"' { return None; }
    *i += 1;
    let mut u: Vec<u16> = vec![];
    loop {
        let c = *v.get(*i)?;
        *i += 1;
        match c {
            '"' => return Some(String::from_utf16_lossy(&u)),
            '\\' => { let e = *v.get(*i)?; *i += 1; u.push(match e { 'n' => 10, 't' => 9, 'r' => 13, 'b' => 8, 'f' => 12, 'u' => { let h: String = v.get(*i..*i + 4)?.iter().collect(); *i += 4; u16::from_str_radix(&h, 16).ok()? } e => e as u16 }); }
            c => u.extend(c.encode_utf16(&mut [0; 2]).iter()),
        }
    }
}
fn por(j: &J, s: &mut String, recuo: usize) {
    let nova = |s: &mut String, n: usize| { s.push('\n'); s.push_str(&"  ".repeat(n)); };
    let aspas = |s: &mut String, t: &str| { s.push('"'); for c in t.chars() { match c { '"' => s.push_str("\\\""), '\\' => s.push_str("\\\\"), c if (c as u32) < 32 => s.push_str(&format!("\\u{:04x}", c as u32)), c => s.push(c) } } s.push('"'); };
    match j {
        J::Nada => s.push_str("null"), J::Sim(b) => s.push_str(if *b { "true" } else { "false" }), J::Num(n) => s.push_str(&n.to_string()), J::Txt(t) => aspas(s, t),
        J::Lista(v) => { s.push('['); for (n, x) in v.iter().enumerate() { if n > 0 { s.push(','); } nova(s, recuo + 1); por(x, s, recuo + 1); } if !v.is_empty() { nova(s, recuo); } s.push(']'); }
        J::Obj(v) => { s.push('{'); for (n, (c, x)) in v.iter().enumerate() { if n > 0 { s.push(','); } nova(s, recuo + 1); aspas(s, c); s.push_str(": "); por(x, s, recuo + 1); } if !v.is_empty() { nova(s, recuo); } s.push('}'); }
    }
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn vai_e_volta() {
        let t = r#"{"a":"C:\\x \"y\" \u00e9","b":[1,-2.5,true,null,{}],"c":{"d":[]},"e":0.02}"#;
        let j = ler(t).unwrap();
        assert_eq!(j.em("a").and_then(J::txt), Some("C:\\x \"y\" é"));
        assert_eq!(ler(&j.escrever()).unwrap(), j);
        for ruim in ["", "{", "[1,]", "{\"a\"}", "1 2", "tru", "\"\\u12\""] { assert_eq!(ler(ruim), None, "{ruim}"); }
    }
}
