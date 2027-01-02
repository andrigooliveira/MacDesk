//! Os textos da tela em outras linguas. O codigo fica em portugues, e cada texto passa por `tr`; as tabelas estao em `idiomas/`.
use crate::ajustes::{Ajustes, TESTE};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

/// A sigla e o nome de cada uma nela mesma, na ordem das colunas das tabelas.
pub const LINGUAS: [(&str, &str); 7] = [("pt", "Português"), ("en", "English"), ("es", "Español"), ("fr", "Français"), ("zh", "简体中文"), ("ja", "日本語"), ("ru", "Русский")];
const TABELAS: [&str; 7] = [include_str!("../idiomas/desk.txt"), include_str!("../idiomas/config.txt"), include_str!("../idiomas/bar.txt"), include_str!("../idiomas/bar_ajustes.txt"), include_str!("../idiomas/files.txt"), include_str!("../idiomas/snap.txt"), include_str!("../idiomas/task.txt")];
static AGORA: AtomicUsize = AtomicUsize::new(0);

fn tabela() -> &'static HashMap<&'static str, [&'static str; 6]> {
    static T: OnceLock<HashMap<&'static str, [&'static str; 6]>> = OnceLock::new();
    T.get_or_init(|| { let mut m = HashMap::new(); for (k, v) in TABELAS.iter().flat_map(|t| t.lines()).filter_map(linha) { m.entry(k).or_insert(v); } m })
}
fn linha(l: &'static str) -> Option<(&'static str, [&'static str; 6])> {
    if l.starts_with('#') { return None; }
    let mut c = l.split(" | ").map(str::trim);
    let k = c.next().filter(|k| !k.is_empty())?;
    let v: Vec<_> = c.collect();
    Some((k, v.try_into().ok()?))
}
/// O texto na lingua de agora. Sem traducao, em portugues. Uma palavra de dois sentidos leva o sentido depois de "§", que nao aparece.
pub fn tr(t: &'static str) -> &'static str {
    let n = AGORA.load(SeqCst);
    if n > 0 && let Some(v) = tabela().get(t).map(|v| v[n - 1]).filter(|v| !v.is_empty()) { return v; }
    t.split('§').next().unwrap_or(t)
}
/// O mesmo, com {0}, {1}… trocados pelos valores.
pub fn trf(t: &'static str, v: &[&str]) -> String { preencher(tr(t), v) }
/// De uma vez so: um valor com "{1}" dentro, como um nome de arquivo, fica como esta.
fn preencher(t: &str, v: &[&str]) -> String {
    let (mut r, mut t) = (String::new(), t);
    while let Some(i) = t.find('{') {
        r += &t[..i];
        let f = t[i..].find('}').map(|f| i + f);
        match f.and_then(|f| Some((f, v.get(t[i + 1..f].parse::<usize>().ok()?)?))) { Some((f, x)) => { r += x; t = &t[f + 1..]; } None => { r.push('{'); t = &t[i + 1..]; } }
    }
    r + t
}

// ---- A escolha ----

fn arquivo() -> std::path::PathBuf { Ajustes::pasta().join("idioma.txt") }
/// Nada: a do Windows.
pub fn escolhida() -> Option<usize> { let t = std::fs::read_to_string(arquivo()).ok()?; LINGUAS.iter().position(|l| l.0 == t.trim()) }
fn do_windows(id: u16) -> usize { match id & 0x3FF { 0x16 => 0, 0x0A => 2, 0x0C => 3, 0x04 => 4, 0x11 => 5, 0x19 => 6, _ => 1 } }
/// Ao abrir o programa. Nos testes ninguem chama: fica em portugues.
pub fn ligar() {
    let do_ensaio = std::env::var("MACDESK_IDIOMA").ok().and_then(|s| LINGUAS.iter().position(|l| l.0 == s));
    AGORA.store(do_ensaio.or_else(escolhida).unwrap_or_else(|| do_windows(unsafe { GetUserDefaultUILanguage() })), SeqCst);
}
pub fn escolher(n: Option<usize>) {
    if !TESTE.load(SeqCst) { match n.and_then(|n| LINGUAS.get(n)) { Some(l) => { let _ = std::fs::create_dir_all(Ajustes::pasta()); let _ = std::fs::write(arquivo(), l.0); } None => { let _ = std::fs::remove_file(arquivo()); } } }
    ligar();
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn valores_no_lugar() { assert_eq!(preencher("{1} de {0} {x}", &["a{1}", "b"]), "b de a{1} {x}"); assert_eq!(preencher("{5} {", &[]), "{5} {"); }
    #[test] fn sentido_nao_aparece() { assert_eq!([tr("Gravação§disco"), tr("Gravação")], ["Gravação", "Gravação"]); }
    #[test] fn lingua_do_windows() { assert_eq!([0x0416, 0x0409, 0x0C0A, 0x0804, 0x0411, 0x0419, 0x0407].map(do_windows), [0, 1, 2, 4, 5, 6, 1]); }
    #[test] fn tabelas_inteiras() { for l in TABELAS.iter().flat_map(|t| t.lines()).filter(|l| !l.is_empty() && !l.starts_with('#')) { assert!(linha(l).is_some_and(|(_, v)| v.iter().all(|v| !v.is_empty())), "{l}"); } }
}
