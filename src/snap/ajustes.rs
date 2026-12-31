//! Os ajustes do MacSnap, no mesmo arquivo do app separado. O que este nao conhece fica como estava.
use crate::ajustes::TESTE;
use crate::json::{self, J};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::Ordering::SeqCst;

static AJ: Mutex<Vec<(String, J)>> = Mutex::new(vec![]);
fn padrao(n: &str) -> J {
    let t = |t: &str| J::Txt(t.into());
    match n {
        "Theme" => t("Auto"), "Accent" => t("#0A84FF"), "Format" => t("Png"), "Movie" => t("Mp4"), "Corner" => t("BottomRight"), "Backdrop" => t("Blur"), "KeyPrint" => t("Off"), "InkColor" => t("#FF453A"),
        "KeyArea" => t("5,52"), "KeyScreen" => t("5,51"), "KeyBar" => t("5,53"), "KeyRecord" => t("5,54"), "KeyText" => t("5,50"), "KeyWindow" | "KeyScroll" | "KeyRepeat" => t("0,0"),
        "AutoSave" | "AutoCopy" | "Sound" | "WindowShadow" | "Magnifier" | "RecordSound" | "RecordCursor" | "ShowCard" | "Outline" => J::Sim(true), "Cursor" | "RecordMic" | "Welcomed" => J::Sim(false),
        "Delay" => J::Num(0.0), "Fps" => J::Num(30.0), "Ink" => J::Num(4.0), "Seconds" => J::Num(5.0), "Scale" => J::Num(1.0), "Rounding" => J::Num(14.0), "GlassTint" => J::Num(0.2), "Frost" => J::Num(24.0), "GlassBlur" => J::Num(6.0), "GlassDepth" => J::Num(90.0), "GlassBezel" => J::Num(16.0), "GlassDispersion" => J::Num(0.02), "Look" => J::Num(2.0), _ => t(""),
    }
}
fn limites(n: &str) -> (f64, f64) { match n { "Delay" => (0.0, 30.0), "Ink" => (1.0, 20.0), "Seconds" => (0.0, 120.0), "Scale" => (0.7, 1.6), "Rounding" => (0.0, 30.0), "GlassTint" => (0.0, 0.9), "Frost" => (4.0, 60.0), "GlassBlur" => (0.0, 30.0), "GlassDepth" => (0.0, 160.0), "GlassBezel" => (4.0, 40.0), "GlassDispersion" => (0.0, 0.1), _ => (0.0, 1e6) } }

pub fn pasta() -> PathBuf { if TESTE.load(SeqCst) { crate::ajustes::Ajustes::pasta().join("snap") } else { PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".macsnap") } }
fn arquivo() -> PathBuf { pasta().join("settings.json") }
pub fn abrir() {
    let t = std::fs::read_to_string(arquivo()).unwrap_or_default();
    let v = match json::ler(&t) { Some(J::Obj(v)) => v, _ => { if !t.is_empty() { let _ = std::fs::write(arquivo().with_extension("json.invalido"), &t); } vec![] } };
    *AJ.lock().unwrap() = v;
}
fn valor(n: &str) -> J { let p = padrao(n); AJ.lock().unwrap().iter().find(|c| c.0 == n).map(|c| c.1.clone()).filter(|v| std::mem::discriminant(v) == std::mem::discriminant(&p)).unwrap_or(p) }
pub fn sim(n: &str) -> bool { valor(n).sim() }
pub fn num(n: &str) -> f64 { let (a, b) = limites(n); valor(n).num().unwrap_or(0.0).clamp(a, b) }
pub fn txt(n: &str) -> String { valor(n).txt().unwrap_or("").into() }
/// Muda sem gravar: a barra deslizante grava ao ser solta.
pub fn mudar(n: &str, v: J) { let mut a = AJ.lock().unwrap(); match a.iter_mut().find(|c| c.0 == n) { Some(c) => c.1 = v, None => a.push((n.into(), v)) } }
pub fn por(n: &str, v: J) { mudar(n, v); guardar(); }
pub fn guardar() {
    let t = J::Obj(AJ.lock().unwrap().clone()).escrever();
    let _ = std::fs::create_dir_all(pasta());
    if std::fs::write(arquivo().with_extension("novo"), t).is_ok() { let _ = std::fs::rename(arquivo().with_extension("novo"), arquivo()); }
}
pub fn claro() -> bool { match txt("Theme").as_str() { "Light" => true, "Dark" => false, _ => crate::ajustes::tema_claro() } }
/// "#RRGGBB" para 0xFFRRGGBB.
pub fn cor(t: &str) -> u32 { t.strip_prefix('#').filter(|t| t.len() == 6).and_then(|t| u32::from_str_radix(t, 16).ok()).map_or(0xFF0A84FF, |c| 0xFF000000 | c) }
/// As cores dos paineis com o destaque escolhido.
pub fn tema() -> crate::tela::Tema { crate::tela::Tema { destaque: crate::tela::tinta(cor(&txt("Accent"))), ..crate::tela::tema(claro()) } }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn valores_estranhos_viram_o_padrao() {
        *AJ.lock().unwrap() = vec![("Seconds".into(), J::Txt("x".into())), ("Scale".into(), J::Num(9.0)), ("Sound".into(), J::Sim(false)), ("Novo".into(), J::Num(3.0))];
        assert_eq!((num("Seconds"), num("Scale"), sim("Sound"), sim("AutoCopy")), (5.0, 1.6, false, true));
        assert_eq!(cor("#FF453A"), 0xFFFF453A);
        assert_eq!(cor("#é5"), 0xFF0A84FF);
        assert!(AJ.lock().unwrap().iter().any(|c| c.0 == "Novo"));
    }
}
