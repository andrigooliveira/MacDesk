//! Timer e pomodoro: um por vez, comecado pela busca e mostrado na ilha. Vive na linha das janelas da barra.
use crate::idioma::{tr, trf};
use super::busca::{Achado, Tipo};
use super::nomes::simples;
use std::cell::Cell;
use std::time::{Duration, Instant};

const FOCO: u64 = 25; const PAUSA: u64 = 5; const LONGA: u64 = 15; const VOLTAS: u32 = 4;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Conta { fim: Instant, /** Parado: quanto falta. */ parado: Option<Duration>, pub pomodoro: bool, pub descanso: bool, volta: u32 }
thread_local! { static AGORA: Cell<Option<Conta>> = const { Cell::new(None) }; }
pub fn agora() -> Option<Conta> { AGORA.get() }
impl Conta {
    fn nova(min: Duration, pomodoro: bool) -> Conta { Conta { fim: Instant::now() + min, parado: None, pomodoro, descanso: false, volta: 1 } }
    pub fn falta(&self) -> Duration { self.parado.unwrap_or_else(|| self.fim.saturating_duration_since(Instant::now())) }
    pub fn pausado(&self) -> bool { self.parado.is_some() }
    pub fn nome(&self) -> &'static str { if !self.pomodoro { tr("Timer") } else if self.descanso { tr("Pausa") } else { tr("Foco") } }
    /// A etapa seguinte do pomodoro: a cada quatro focos a pausa e maior.
    fn proxima(mut self) -> Conta {
        if self.descanso { self.volta = self.volta % VOLTAS + 1; }
        self.descanso = !self.descanso;
        self.fim = Instant::now() + minutos(if !self.descanso { FOCO } else if self.volta == VOLTAS { LONGA } else { PAUSA });
        self
    }
}
fn minutos(n: u64) -> Duration { Duration::from_secs(n * 60) }
/// Arredonda para cima: comeca no tempo pedido e so chega a zero no fim.
pub fn escrito(t: Duration) -> String { let s = (t.as_secs_f64() - 0.05).ceil().max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
fn por(c: Option<Conta>) { AGORA.set(c); super::topo::contar(); }
pub fn pausar() { if let Some(mut c) = agora() { match c.parado.take() { Some(f) => c.fim = Instant::now() + f, None => c.parado = Some(c.falta()) } por(Some(c)); } }
pub fn cancelar() { por(None); }
/// Quanto esperar ate o proximo segundo virar. Nada se nao ha o que contar.
pub fn espera() -> Option<u32> { agora().filter(|c| !c.pausado()).map(|c| c.falta().subsec_millis() + 5) }
/// O que dizer quando acaba. No pomodoro, a etapa seguinte ja comecou.
pub fn acabou() -> Option<&'static str> {
    let c = agora().filter(|c| !c.pausado() && c.falta().is_zero())?;
    AGORA.set(c.pomodoro.then(|| c.proxima()));
    Some(if !c.pomodoro { tr("O tempo acabou") } else if c.descanso { tr("Hora do foco") } else { tr("Hora da pausa") })
}
/// Para as fotos: parado, sem avisar ninguem.
pub fn de_mentira(c: bool) { AGORA.set(c.then(|| Conta { parado: Some(Duration::from_secs(1122)), ..Conta::nova(minutos(1), true) })); }

// ---- Busca ----

/// A palavra inteira: "timers" ou um programa parecido nao conta.
fn tem(t: &str, p: &str) -> bool { t.split(|c: char| !c.is_alphabetic()).any(|x| x == p) }
/// "25 min", "1h30", "1:30", "90 s". So o numero sao minutos.
fn ler(t: &str) -> Option<u64> {
    let t = t.trim();
    let s = if t.contains(':') {
        let v: Vec<u64> = t.split(':').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
        match v[..] { [a, b] => (a.checked_mul(60)?.checked_add(b)?) as f64, [a, b, c] => a.checked_mul(3600)?.checked_add(b.checked_mul(60)?)?.checked_add(c)? as f64, _ => return None }
    } else {
        let (mut total, mut r) = (0.0, t);
        while let Some(i) = r.find(|c: char| c.is_ascii_digit()) {
            r = &r[i..];
            let f = r.find(|c: char| !c.is_ascii_digit() && c != ',' && c != '.').unwrap_or(r.len());
            let n: f64 = r[..f].trim_end_matches([',', '.']).replace(',', ".").parse().ok()?;
            r = r[f..].trim_start();
            total += n * match r.chars().next() { Some('h' | 'ч' | '时' | '時') => 3600.0, Some('s' | 'с' | '秒') => 1.0, _ => 60.0 };
            r = r.trim_start_matches(|c: char| c.is_alphabetic());
        }
        total
    }.round();
    (1.0..=86400.0).contains(&s).then_some(s as u64)
}
fn achado(chave: String, nome: String, detalhe: String) -> Achado { Achado { tipo: Tipo::Timer, chave, nome, detalhe } }
pub fn achar(texto: &str) -> Vec<Achado> {
    let q = simples(texto);
    let mut v = vec![];
    if tem(&q, "pomodoro") { v.push(achado("pomodoro".into(), tr("Começar pomodoro").into(), trf("{0} min de foco e {1} de pausa, em ciclos", &[&FOCO.to_string(), &PAUSA.to_string()]))); }
    else {
        let Some(p) = ["temporizador", "cronometro", "countdown", "contagem", "timer", "minuteur", "таимер", "таймер", "タイマー", "计时器"].into_iter().find(|p| tem(&q, p)) else { return v };
        let resto = q.replace(p, " ");
        let um = |s: u64| achado(s.to_string(), trf("Começar timer de {0}", &[&escrito(Duration::from_secs(s))]), tr("Conta na ilha e avisa no fim").into());
        if let Some(s) = ler(&resto) { v.push(um(s)); } else if !resto.contains(|c: char| c.is_ascii_digit()) { v.extend([5, 10, 25].map(|m| um(m * 60))); }
    }
    if let Some(c) = agora() { v.push(achado("cancelar".into(), tr("Cancelar o timer").into(), trf("Faltam {0}", &[&escrito(c.falta())]))); }
    v
}
pub fn fazer(chave: &str) { match chave { "pomodoro" => por(Some(Conta::nova(minutos(FOCO), true))), "cancelar" => cancelar(), s => if let Ok(s) = s.parse() { por(Some(Conta::nova(Duration::from_secs(s), false))); } } }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn entende_o_tempo() {
        for (t, r) in [("25 min", Some(1500)), ("1h30", Some(5400)), ("1:30", Some(90)), ("1:00:05", Some(3605)), ("90 s", Some(90)), ("1,5 h", Some(5400)), ("10", Some(600)), ("de 2 horas e 5 minutos", Some(7500)), ("", None), ("0", None), ("25h", None), ("1:x", None), ("99999999999999999999:1", None)] { assert_eq!(ler(t), r, "{t}"); }
        let c = |t: &str| achar(t).into_iter().map(|a| a.chave).collect::<Vec<_>>();
        assert_eq!((c("timer 25 min"), c("Cronômetro"), c("timers 5"), c("pomodoro"), c("10 min timer")), (vec!["1500".to_string()], vec!["300".into(), "600".into(), "1500".into()], vec![], vec!["pomodoro".into()], vec!["600".into()]));
        assert_eq!([escrito(Duration::from_millis(59_970)), escrito(Duration::from_secs(3725)), escrito(Duration::ZERO)], ["1:00", "1:02:05", "0:00"]);
    }
    #[test] fn o_ciclo_do_pomodoro() {
        let mut c = Conta::nova(minutos(FOCO), true);
        let v: Vec<(bool, u64)> = (0..8).map(|_| { c = c.proxima(); (c.descanso, (c.falta().as_secs() + 30) / 60) }).collect();
        assert_eq!(v, [(true, 5), (false, 25), (true, 5), (false, 25), (true, 5), (false, 25), (true, 15), (false, 25)]);
    }
    #[test] fn acaba_uma_vez_so() {
        AGORA.set(Some(Conta::nova(Duration::ZERO, false)));
        assert_eq!((acabou(), acabou()), (Some("O tempo acabou"), None));
        AGORA.set(Some(Conta::nova(Duration::ZERO, true)));
        assert_eq!((acabou(), agora().map(|c| c.nome())), (Some("Hora da pausa"), Some("Pausa")));
        AGORA.set(None);
    }
}
