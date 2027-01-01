//! Os ajustes do MacBar, no mesmo arquivo do app separado. O que este nao conhece fica como estava.
use crate::ajustes::{TESTE, numero};
use crate::json::{self, J};
use crate::tela::{Tema, Tinta, tinta};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

static AJ: Mutex<Vec<(String, J)>> = Mutex::new(vec![]);
/// Nas fotos: le o que e da pessoa, sem gravar nada.
pub static SO_LER: AtomicBool = AtomicBool::new(false);
/// O valor de fabrica e, nos numeros, ate onde vao.
const DE_FABRICA: &[(&str, &str, f64, f64)] = &[
    ("Theme", "Auto", 0.0, 0.0), ("DockHiding", "Smart", 0.0, 0.0), ("IconSize", "50", 28.0, 96.0), ("Magnification", "0.6", 0.0, 1.5), ("HideInFullscreen", "true", 0.0, 0.0),
    ("Spacing", "10", 0.0, 30.0), ("Thickness", "72", 58.0, 100.0), ("EndSpace", "28", 6.0, 80.0), ("EdgeGap", "6", 0.0, 40.0), ("CornerRadius", "20", 0.0, 50.0), ("Alignment", "Center", 0.0, 0.0), ("Reach", "150", 60.0, 320.0),
    ("Blur", "true", 0.0, 0.0), ("ShelfOpacity", "0.47", 0.0, 1.0), ("ShelfColor", "Auto", 0.0, 0.0), ("ShowShelfBorder", "true", 0.0, 0.0), ("Indicator", "Dot", 0.0, 0.0), ("IndicatorColor", "Auto", 0.0, 0.0),
    ("IconPack", "true", 0.0, 0.0), ("IconPlate", "false", 0.0, 0.0), ("DimClosed", "false", 0.0, 0.0), ("ShowStart", "false", 0.0, 0.0), ("ShowTrash", "false", 0.0, 0.0), ("ShowRunning", "true", 0.0, 0.0), ("ShowDivider", "true", 0.0, 0.0),
    ("ShowNames", "true", 0.0, 0.0), ("ShowBadges", "true", 0.0, 0.0), ("SlideTime", "220", 0.0, 800.0), ("HideDelay", "0", 0.0, 3000.0), ("ClickActive", "Minimize", 0.0, 0.0), ("MiddleClickOpens", "true", 0.0, 0.0), ("Bounce", "true", 0.0, 0.0), ("LockDock", "false", 0.0, 0.0),
    ("WindowPreviews", "true", 0.0, 0.0), ("PreviewDelay", "350", 0.0, 1500.0), ("WindowPeek", "true", 0.0, 0.0), ("PeekDelay", "200", 0.0, 1500.0),
    ("HideBar", "false", 0.0, 0.0), ("CloseExplorer", "true", 0.0, 0.0), ("ShowSeconds", "false", 0.0, 0.0), ("ShowMediaTitle", "true", 0.0, 0.0), ("ShowTray", "true", 0.0, 0.0), ("ShowSearch", "true", 0.0, 0.0), ("ShowBluetooth", "true", 0.0, 0.0), ("ShowControlCenter", "true", 0.0, 0.0), ("TrayExpanded", "true", 0.0, 0.0),
    ("BarHeight", "28", 22.0, 48.0), ("BarScale", "1", 0.8, 1.6), ("BarSpacing", "8", 2.0, 20.0), ("BarEnds", "8", 0.0, 80.0), ("BarColor", "Auto", 0.0, 0.0), ("BarOpacity", "0.55", 0.0, 1.0), ("BarLine", "false", 0.0, 0.0), ("BarInk", "Auto", 0.0, 0.0),
    ("BarSystem", "true", 0.0, 0.0), ("BarAppName", "true", 0.0, 0.0), ("BarEditMenu", "true", 0.0, 0.0), ("BarGoMenu", "true", 0.0, 0.0), ("BarWindowMenu", "true", 0.0, 0.0), ("BarNetwork", "true", 0.0, 0.0), ("BarVolume", "true", 0.0, 0.0), ("BarBattery", "true", 0.0, 0.0), ("BarMedia", "true", 0.0, 0.0),
    ("ShowWithStart", "true", 0.0, 0.0), ("SearchHotkey", "3,32", 0.0, 0.0), ("MissionHotkey", "8,114", 0.0, 0.0), ("OwnStart", "true", 0.0, 0.0), ("StartPlace", "Center", 0.0, 0.0), ("StartPage", "Pinned", 0.0, 0.0), ("StartList", "Grid", 0.0, 0.0), ("StartFade", "Fast", 0.0, 0.0),
    ("StartColumns", "6", 4.0, 10.0), ("StartHeight", "432", 240.0, 900.0), ("StartIcon", "48", 28.0, 80.0), ("StartSpacing", "56", 24.0, 90.0), ("StartNames", "true", 0.0, 0.0), ("StartText", "12", 10.0, 16.0), ("StartColor", "Auto", 0.0, 0.0), ("StartOpacity", "0.97", 0.4, 1.0), ("StartCorner", "18", 0.0, 36.0),
    ("StartRecents", "true", 0.0, 0.0), ("StartRecentCount", "6", 2.0, 12.0), ("StartAccount", "true", 0.0, 0.0), ("StartHome", "true", 0.0, 0.0), ("StartDocuments", "false", 0.0, 0.0), ("StartDownloads", "false", 0.0, 0.0), ("StartGear", "true", 0.0, 0.0), ("StartPower", "true", 0.0, 0.0),
    ("DockEverywhere", "false", 0.0, 0.0), ("Genie", "true", 0.0, 0.0), ("GenieOpenTime", "300", 80.0, 1000.0), ("GenieMinimizeTime", "300", 80.0, 1000.0), ("GenieCloseTime", "300", 80.0, 1000.0),
    ("BarBlur", "true", 0.0, 0.0), ("MergeAppMenus", "true", 0.0, 0.0), ("Glass", "false", 0.0, 0.0), ("GlassDock", "true", 0.0, 0.0), ("GlassBar", "true", 0.0, 0.0), ("GlassPanels", "true", 0.0, 0.0), ("GlassSearch", "true", 0.0, 0.0), ("GlassStart", "true", 0.0, 0.0), ("GlassMenus", "true", 0.0, 0.0), ("GlassPreviews", "true", 0.0, 0.0),
    ("GlassTint", "0.2", 0.0, 0.9), ("GlassBlur", "6", 0.0, 30.0), ("GlassDepth", "90", 0.0, 160.0), ("GlassBezel", "16", 4.0, 40.0), ("GlassDispersion", "0.02", 0.0, 0.1),
    ("MediaHover", "true", 0.0, 0.0), ("ShowScenes", "true", 0.0, 0.0), ("IslandNotices", "true", 0.0, 0.0), ("IslandMic", "true", 0.0, 0.0), ("ToastBanners", "true", 0.0, 0.0), ("MediaChars", "15", 10.0, 80.0), ("BarDate", "Full", 0.0, 0.0), ("Clock12", "false", 0.0, 0.0),
];
pub fn do_texto(t: &str) -> J { match t { "true" => J::Sim(true), "false" => J::Sim(false), t => t.parse().map_or_else(|_| J::Txt(t.into()), J::Num) } }
fn padrao(n: &str) -> J { do_texto(DE_FABRICA.iter().find(|p| p.0 == n).map_or("", |p| p.1)) }
pub fn pasta() -> PathBuf { if TESTE.load(SeqCst) && !SO_LER.load(SeqCst) { crate::ajustes::Ajustes::pasta().join("bar") } else { PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".macbar") } }
/// Le um arquivo nosso. Um quebrado nao se perde: fica ao lado.
pub fn ler(nome: &str) -> Option<J> {
    let t = std::fs::read_to_string(pasta().join(nome)).ok()?;
    let j = json::ler(t.trim_start_matches('\u{FEFF}'));
    if j.is_none() && !t.is_empty() && !SO_LER.load(SeqCst) { let _ = std::fs::write(pasta().join(format!("{nome}.invalido")), &t); }
    j
}
pub fn gravar(nome: &str, j: &J) {
    if SO_LER.load(SeqCst) { return; }
    let (a, n) = (pasta().join(nome), pasta().join(format!("{nome}.tmp")));
    let _ = std::fs::create_dir_all(pasta());
    if std::fs::write(&n, j.escrever()).is_ok() { let _ = std::fs::rename(n, a); }
}
pub fn abrir() { *AJ.lock().unwrap() = match ler("settings.json") { Some(J::Obj(v)) => v, _ => vec![] }; }
fn valor(n: &str) -> J { let p = padrao(n); AJ.lock().unwrap().iter().find(|c| c.0 == n).map(|c| c.1.clone()).filter(|v| std::mem::discriminant(v) == std::mem::discriminant(&p)).unwrap_or(p) }
pub fn sim(n: &str) -> bool { valor(n).sim() }
pub fn num(n: &str) -> f32 { let v = valor(n).num().unwrap_or(0.0); DE_FABRICA.iter().find(|p| p.0 == n && p.3 > 0.0).map_or(v, |p| v.clamp(p.2, p.3)) as f32 }
pub fn txt(n: &str) -> String { valor(n).txt().unwrap_or("").into() }
pub fn lista(n: &str) -> Vec<String> { match AJ.lock().unwrap().iter().find(|c| c.0 == n) { Some((_, J::Lista(v))) => v.iter().filter_map(|j| j.txt().map(String::from)).collect(), _ => vec![] } }
pub fn mudar(n: &str, v: J) { let mut a = AJ.lock().unwrap(); match a.iter_mut().find(|c| c.0 == n) { Some(c) => c.1 = v, None => a.push((n.into(), v)) } }
pub fn por(n: &str, v: J) { mudar(n, v); guardar(); }
/// Grava o que `mudar` deixou so na memoria.
pub fn guardar() { let j = J::Obj(AJ.lock().unwrap().clone()); gravar("settings.json", &j); }
/// Volta ao de fabrica.
pub fn zerar(ns: &[&str]) { AJ.lock().unwrap().retain(|c| !ns.contains(&c.0.as_str())); }
pub fn limites(n: &str) -> (f32, f32) { DE_FABRICA.iter().find(|p| p.0 == n).map_or((0.0, 1.0), |p| (p.2 as f32, p.3 as f32)) }
#[cfg(test)]
pub fn de_fabrica(n: &str) -> Option<J> { DE_FABRICA.iter().any(|p| p.0 == n).then(|| padrao(n)) }
/// Segue a cor da barra do Windows, e nao a dos programas.
pub fn claro() -> bool { match txt("Theme").as_str() { "Light" => true, "Dark" => false, _ => numero(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme") == Some(1) } }
pub fn tema() -> Tema { crate::tela::tema(claro()) }
/// "#RRGGBB", "#AARRGGBB" ou nada, quando segue o tema.
pub fn cor(n: &str) -> Option<u32> { let t = txt(n); let h = t.strip_prefix('#')?; let v = u32::from_str_radix(h, 16).ok()?; match h.len() { 6 => Some(0xFF000000 | v), 8 => Some(v), _ => None } }
pub fn com_forca(c: u32, f: f32) -> Tinta { tinta(c & 0xFFFFFF | ((f.clamp(0.0, 1.0) * 255.0) as u32) << 24) }

/// Um programa fixado na dock.
#[derive(Clone, PartialEq, Debug)]
pub struct Fixo { pub chave: String, pub nome: String }
pub fn fixos() -> Vec<Fixo> { fixos_de("dock.json").unwrap_or_default() }
/// Nada quando o arquivo ainda nao existe.
pub fn fixos_de(arquivo: &str) -> Option<Vec<Fixo>> { let Some(J::Lista(v)) = ler(arquivo) else { return None }; Some(v.iter().filter_map(|j| Some(Fixo { chave: j.em("Key")?.txt()?.into(), nome: j.em("Name").and_then(|n| n.txt()).unwrap_or("").into() })).collect()) }
pub fn por_fixos(v: &[Fixo]) { por_fixos_em("dock.json", v); }
pub fn por_fixos_em(arquivo: &str, v: &[Fixo]) { gravar(arquivo, &J::Lista(v.iter().map(|f| J::Obj(vec![("Key".into(), J::Txt(f.chave.clone())), ("Name".into(), J::Txt(f.nome.clone()))])).collect())); }
/// As pastas na ponta da dock, com o que mais houver de cada uma.
pub fn pastas() -> Vec<J> { match ler("pastas.json") { Some(J::Lista(v)) => v.into_iter().filter(|j| j.em("Path").and_then(|p| p.txt()).is_some_and(|p| !p.is_empty())).collect(), _ => vec![] } }
pub fn por_pastas(v: Vec<J>) { gravar("pastas.json", &J::Lista(v)); }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn fabrica_e_limites() {
        mudar("Reach", J::Num(9999.0)); assert_eq!(num("Reach"), 320.0);
        mudar("Bounce", J::Txt("x".into())); assert!(sim("Bounce"));
        mudar("ShelfColor", J::Txt("#0A84FF".into())); assert_eq!(cor("ShelfColor"), Some(0xFF0A84FF));
        assert_eq!(cor("IndicatorColor"), None);
    }
}
