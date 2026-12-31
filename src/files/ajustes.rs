//! Os ajustes do MacFiles, no mesmo arquivo do app separado. O que este nao conhece fica como estava.
use super::lista::Modo;
use super::pasta::{COMPUTADOR, Junta, Por};
use crate::ajustes::TESTE;
use crate::json::{self, J};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::Ordering::SeqCst;

static AJ: Mutex<Vec<(String, J)>> = Mutex::new(vec![]);
fn padrao(n: &str) -> J {
    match n {
        "Theme" => J::Txt("Auto".into()), "Accent" => J::Txt("#0A84FF".into()), "Sort" => J::Txt("Name".into()), "Group" => J::Txt("None".into()),
        "Grid" | "Animate" | "Recents" | "Dialogs" | "Explorer" => J::Sim(true), "ShowHidden" | "Descending" => J::Sim(false),
        "IconSize" => J::Num(84.0), "Width" => J::Num(1080.0), "Height" => J::Num(680.0), "Closed" | "KeepDialogs" => J::Lista(vec![]), "FolderGroups" => J::Obj(vec![]), _ => J::Txt(String::new()),
    }
}
pub fn pasta() -> PathBuf { if TESTE.load(SeqCst) { crate::ajustes::Ajustes::pasta().join("files") } else { PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".macfiles") } }
fn arquivo() -> PathBuf { pasta().join("settings.json") }
pub fn abrir() {
    let t = std::fs::read_to_string(arquivo()).unwrap_or_default();
    // Um arquivo quebrado nao se perde: fica ao lado.
    let v = match json::ler(&t) { Some(J::Obj(v)) => v, _ => { if !t.is_empty() { let _ = std::fs::write(arquivo().with_extension("json.invalido"), &t); } vec![] } };
    *AJ.lock().unwrap() = v;
}
fn cru(n: &str) -> Option<J> { AJ.lock().unwrap().iter().find(|c| c.0 == n).map(|c| c.1.clone()) }
fn valor(n: &str) -> J { let p = padrao(n); cru(n).filter(|v| std::mem::discriminant(v) == std::mem::discriminant(&p)).unwrap_or(p) }
pub fn sim(n: &str) -> bool { valor(n).sim() }
pub fn num(n: &str) -> f64 { let v = valor(n).num().unwrap_or(0.0); let (a, b) = match n { "IconSize" => (48.0, 220.0), "Width" => (520.0, 20000.0), "Height" => (340.0, 20000.0), _ => (0.0, 1e6) }; v.clamp(a, b) }
pub fn txt(n: &str) -> String { valor(n).txt().unwrap_or("").into() }
fn textos(v: &J) -> Vec<String> { if let J::Lista(l) = v { l.iter().filter_map(|t| t.txt().map(Into::into)).collect() } else { vec![] } }
pub fn lista(n: &str) -> Vec<String> { textos(&valor(n)) }
/// Muda sem gravar: a barra deslizante grava ao ser solta.
pub fn mudar(n: &str, v: J) { let mut a = AJ.lock().unwrap(); match a.iter_mut().find(|c| c.0 == n) { Some(c) => c.1 = v, None => a.push((n.into(), v)) } }
pub fn por(n: &str, v: J) { mudar(n, v); guardar(); }
pub fn por_lista(n: &str, v: &[String]) { por(n, J::Lista(v.iter().map(|t| J::Txt(t.clone())).collect())); }
pub fn guardar() {
    let t = J::Obj(AJ.lock().unwrap().clone()).escrever();
    let _ = std::fs::create_dir_all(pasta());
    if std::fs::write(arquivo().with_extension("novo"), t).is_ok() { let _ = std::fs::rename(arquivo().with_extension("novo"), arquivo()); }
}
pub fn claro() -> bool { match txt("Theme").as_str() { "Light" => true, "Dark" => false, _ => crate::ajustes::tema_claro() } }
pub fn tema() -> crate::tela::Tema { crate::tela::Tema { destaque: crate::tela::tinta(crate::snap::ajustes::cor(&txt("Accent"))), ..crate::tela::tema(claro()) } }

const MODOS: [(&str, Modo); 5] = [("Icons", Modo::Icones), ("Details", Modo::Detalhes), ("Compact", Modo::Compacta), ("Tiles", Modo::Lado), ("Content", Modo::Conteudo)];
/// Ate a 0.2.0 do app so havia icones ou lista, em "Grid".
pub fn modo() -> Modo { let v = txt("View"); MODOS.iter().find(|m| m.0 == v).map_or(if sim("Grid") { Modo::Icones } else { Modo::Detalhes }, |m| m.1) }
pub fn por_modo(m: Modo) { mudar("View", J::Txt(MODOS.iter().find(|x| x.1 == m).unwrap().0.into())); por("Grid", J::Sim(m == Modo::Icones)); }
const ORDENS: [(&str, Por); 4] = [("Name", Por::Nome), ("Date", Por::Data), ("Kind", Por::Tipo), ("Size", Por::Tamanho)];
pub fn ordem() -> Por { let v = txt("Sort"); ORDENS.iter().find(|m| m.0 == v).map_or(Por::Nome, |m| m.1) }
pub fn por_ordem(p: Por, desce: bool) { mudar("Sort", J::Txt(ORDENS.iter().find(|x| x.1 == p).unwrap().0.into())); por("Descending", J::Sim(desce)); }
const JUNTAS: [(&str, Junta); 5] = [("None", Junta::Nada), ("Name", Junta::Nome), ("Date", Junta::Data), ("Kind", Junta::Tipo), ("Size", Junta::Tamanho)];
pub fn junta(t: &str) -> Junta { JUNTAS.iter().find(|m| m.0 == t).map_or(Junta::Nada, |m| m.1) }
/// Cada pasta pode ter o seu agrupamento; as outras usam o geral.
pub fn junta_de(c: &str) -> Junta { if c == COMPUTADOR { return Junta::Nada; } valor("FolderGroups").em(&c.to_lowercase()).and_then(|j| j.txt()).map_or_else(|| junta(&txt("Group")), junta) }
pub fn por_junta(c: &str, j: Junta) {
    let (c, geral) = (c.to_lowercase(), junta(&txt("Group")));
    let mut v = if let J::Obj(v) = valor("FolderGroups") { v } else { vec![] };
    v.retain(|x| x.0 != c);
    if j != geral { v.push((c, J::Txt(JUNTAS.iter().find(|x| x.1 == j).unwrap().0.into()))); }
    por("FolderGroups", J::Obj(v));
}
/// Nada: ainda nao trouxe as pastas do Acesso rapido do Windows.
pub fn fixados() -> Option<Vec<String>> { cru("Pins").filter(|j| matches!(j, J::Lista(_))).map(|j| textos(&j)) }
pub fn fixado(c: &str) -> bool { fixados().is_some_and(|v| v.iter().any(|p| p.eq_ignore_ascii_case(c))) }
pub fn por_fixados(v: &[String]) { por_lista("Pins", v); }
/// Uma secao recolhida da barra lateral.
pub fn recolhida(s: &str) -> bool { lista("Closed").iter().any(|c| c == s) }
pub fn recolher(s: &str, sim: bool) { let mut v = lista("Closed"); v.retain(|c| c != s); if sim { v.push(s.into()); } por_lista("Closed", &v); }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn entende_o_arquivo_do_app_separado() {
        TESTE.store(true, SeqCst);
        let Some(J::Obj(v)) = json::ler(r#"{"Theme":"Dark","Grid":false,"View":null,"IconSize":999,"Sort":"Date","Group":"Kind","FolderGroups":{"c:\\x":"None"},"Pins":null,"Closed":["Nuvem"],"AutoUpdate":true}"#) else { panic!() };
        *AJ.lock().unwrap() = v;
        assert_eq!((modo(), num("IconSize"), ordem(), junta_de("C:\\X"), junta_de("C:\\y"), junta_de(COMPUTADOR), fixados()), (Modo::Detalhes, 220.0, Por::Data, Junta::Nada, Junta::Tipo, Junta::Nada, None));
        mudar("View", J::Txt("Tiles".into()));
        assert_eq!(modo(), Modo::Lado);
        assert!(recolhida("Nuvem") && !recolhida("Locais") && AJ.lock().unwrap().iter().any(|c| c.0 == "AutoUpdate"));
    }
}
