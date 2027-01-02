//! Os avisos que estao na central do Windows, e o mes do calendario.
use crate::idioma::{tr, trf};
use super::icones::{self, Icone};
use std::sync::Arc;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;
use windows::core::Result;

#[derive(Clone)]
pub struct Aviso { pub id: u32, pub app: String, pub nome: String, pub titulo: String, pub corpo: String, /** Do relogio do Windows, em decimos de microssegundo. */ pub quando: i64, pub icone: Option<Arc<Icone>> }

fn um(n: &UserNotification) -> Result<Option<Aviso>> {
    let textos: Vec<String> = n.Notification().and_then(|x| x.Visual()).and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?)).and_then(|b| b.GetTextElements()).map(|v| v.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().trim().to_string()).filter(|t| !t.is_empty()).collect()).unwrap_or_default();
    // Alguns programas nao se identificam.
    let i = n.AppInfo();
    let app = i.as_ref().ok().and_then(|i| i.AppUserModelId().ok()).unwrap_or_default().to_string();
    let nome = i.ok().and_then(|i| i.DisplayInfo().ok()).and_then(|d| d.DisplayName().ok()).unwrap_or_default().to_string();
    if textos.is_empty() && nome.is_empty() { return Ok(None); }
    let mut t = textos.into_iter();
    Ok(Some(Aviso { id: n.Id()?, app, nome: if nome.is_empty() { tr("Outros").into() } else { nome }, titulo: t.next().unwrap_or(tr("Nova notificação").into()), corpo: t.collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(600).collect(), quando: n.CreationTime()?.UniversalTime, icone: None }))
}
/// Do mais novo para o mais velho. Nada quando o Windows nao deixa ler. `sabidos`: para nao ler os icones de novo.
pub fn ler(sabidos: &[Aviso]) -> Option<Vec<Aviso>> {
    let l = UserNotificationListener::Current().ok()?;
    let pode = |s| s == UserNotificationListenerAccessStatus::Allowed;
    if !l.GetAccessStatus().is_ok_and(pode) && !l.RequestAccessAsync().and_then(|a| a.join()).is_ok_and(pode) { return None; }
    let mut v: Vec<Aviso> = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()).ok()?.into_iter().filter_map(|n| um(&n).ok().flatten()).collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.quando));
    let mut lidos: Vec<(String, Option<Arc<Icone>>)> = sabidos.iter().map(|a| (a.app.clone(), a.icone.clone())).collect();
    for a in v.iter_mut().filter(|a| !a.app.is_empty()) { a.icone = match lidos.iter().find(|l| l.0 == a.app) { Some(l) => l.1.clone(), None => { let i = icones::ler(&a.app, &a.nome, 64); lidos.push((a.app.clone(), i.clone())); i } }; }
    Some(v)
}
pub type Marca = [(u64, std::time::SystemTime); 2];
pub fn marca() -> Option<Marca> {
    let p = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Microsoft\\Windows\\Notifications");
    let um = |n: &str| { let m = std::fs::metadata(p.join(n)).ok()?; Some((m.len(), m.modified().ok()?)) };
    Some([um("wpndatabase.db")?, um("wpndatabase.db-wal")?])
}
/// So de quem e e quando chegou: o programa, o nome dele e a hora. Vazio sem permissao, que e pedida uma vez.
pub fn resumo() -> Vec<(String, String, i64)> {
    static PEDIU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let ler = || -> Result<Vec<(String, String, i64)>> {
        let l = UserNotificationListener::Current()?;
        let mut s = l.GetAccessStatus()?;
        if s == UserNotificationListenerAccessStatus::Unspecified && !PEDIU.swap(true, std::sync::atomic::Ordering::SeqCst) { s = l.RequestAccessAsync()?.join()?; }
        if s != UserNotificationListenerAccessStatus::Allowed { return Ok(vec![]); }
        // Alguns programas nao se identificam.
        let um = |n: UserNotification| -> Result<(String, String, i64)> { let i = n.AppInfo()?; Ok((i.AppUserModelId()?.to_string(), i.DisplayInfo()?.DisplayName()?.to_string(), n.CreationTime()?.UniversalTime)) };
        Ok(l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?.into_iter().filter_map(|n| um(n).ok()).collect())
    };
    // Perguntar custa dezenas de milissegundos. O Windows anota cada aviso neste arquivo: igual a antes, nada chegou nem saiu. De minuto em minuto pergunta de qualquer jeito.
    type Lido = (Option<Marca>, std::time::Instant, Vec<(String, String, i64)>);
    static LIDO: std::sync::Mutex<Option<Lido>> = std::sync::Mutex::new(None);
    let m = marca();
    if let Some(l) = LIDO.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|l| m.is_some() && l.0 == m && l.1.elapsed().as_secs() < 60) { return l.2.clone(); }
    let v = ler().unwrap_or_default();
    *LIDO.lock().unwrap_or_else(|e| e.into_inner()) = Some((m, std::time::Instant::now(), v.clone()));
    v
}
/// Tira da central do Windows tambem. Sempre um por um: limpar tudo de uma vez falha em programas de fora da loja.
pub fn tirar(ids: &[u32]) { if let Ok(l) = UserNotificationListener::Current() { for i in ids { let _ = l.RemoveNotification(*i); } } }
/// Ha quanto tempo, em segundos ate agora.
pub fn faz(agora: i64, quando: i64) -> String { let s = (agora - quando).max(0) / 10_000_000; match s { 0..60 => tr("agora").into(), 60..3600 => trf("{0} min", &[&(s / 60).to_string()]), 3600..86400 => trf("{0} h", &[&(s / 3600).to_string()]), _ => trf("{0} d", &[&(s / 86400).to_string()]) } }

// ---- O calendario ----

pub const MESES: [&str; 12] = ["Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro"];
/// O dia da semana; domingo e 0.
fn semana(a: i32, m: u32, d: u32) -> u32 { let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4]; let y = if m < 3 { a - 1 } else { a }; (y + y / 4 - y / 100 + y / 400 + t[m as usize - 1] + d as i32).rem_euclid(7) as u32 }
fn dias(a: i32, m: u32) -> u32 { match m { 2 => if a % 4 == 0 && a % 100 != 0 || a % 400 == 0 { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 } }
pub fn andar((a, m): (i32, u32), n: i32) -> (i32, u32) { let t = a * 12 + m as i32 - 1 + n; (t.div_euclid(12), t.rem_euclid(12) as u32 + 1) }
/// As 42 casas do mes, comecando no domingo: o dia, e se e deste mes.
pub fn casas((a, m): (i32, u32)) -> Vec<(u32, bool)> {
    let (antes, n) = (semana(a, m, 1), dias(a, m));
    let p = andar((a, m), -1);
    let ult = dias(p.0, p.1);
    (0..42).map(|i| if i < antes { (ult - antes + 1 + i, false) } else if i < antes + n { (i - antes + 1, true) } else { (i - antes - n + 1, false) }).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn o_mes_no_calendario() {
        // 1 de dezembro de 2026 foi uma terca.
        let c = casas((2026, 12));
        assert_eq!((c[0], c[1], c[2], c[32], c[33]), ((29, false), (30, false), (1, true), (31, true), (1, false)));
        assert_eq!((casas((2026, 2))[0], casas((2028, 2)).iter().filter(|c| c.1).count()), ((1, true), 29));
        assert_eq!((andar((2026, 12), 1), andar((2026, 1), -1), andar((2026, 5), -17)), ((2027, 1), (2025, 12), (2024, 12)));
    }
    #[test] fn ha_quanto_tempo() { let s = 10_000_000; assert_eq!([30, 600, 7200, 200000].map(|n| faz(n * s, 0)), ["agora", "10 min", "2 h", "2 d"]); }
    /// So le, e nao mostra o conteudo de ninguem.
    #[test] fn le_deste_computador() { println!("avisos: {:?} {}", ler(&[]).map(|v| v.len()), resumo().len()); }
}
