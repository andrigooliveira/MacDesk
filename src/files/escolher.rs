//! A janela no papel de "Abrir", "Salvar como" ou "Selecionar pasta": o rodape vira nome, tipo e botoes.
use crate::idioma::tr;
use super::acoes::{self, Acao};
use super::campo::{Campo, Fez};
use super::icones;
use super::janela::{self, com};
use super::pasta::{COMPUTADOR, Item};
use crate::janela::{Fazer, bipe};
use crate::menu;
use crate::snap::peca::*;
use crate::tela::*;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Que { #[default] Abrir, Salvar, Pasta }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum A { Ok, Cancelar, Tipos, DoWindows, /** Enter no nome. */ Digitado }
type Fim = Box<dyn FnOnce(Vec<String>)>;
#[derive(Default)]
pub struct Escolha {
    pub titulo: String, pub que: Que, pub muitos: bool, pub ok: String,
    /// O nome de cada tipo e os padroes dele, como "*.png". Sem padroes, serve tudo.
    pub filtros: Vec<(String, Vec<String>)>, pub indice: usize, pub inicial: String,
    pub feito: Option<Fim>, /** No lugar de fechar e responder: a janela pode precisar voltar. */ pub fica: Option<Rc<dyn Fn(Jan, Vec<String>)>>, pub filtrou: Option<Box<dyn Fn(usize)>>,
    /// Fechou sem escolher.
    pub desistiu: Option<Box<dyn FnOnce()>>, pub do_windows: Option<Box<dyn FnOnce()>>,
    pub(super) nome: Campo, pub(super) no_nome: bool, pub(super) vistos: Vec<Item>, pub(super) b: Botoes<A>, pub(super) caixa: Area, pub(super) dono: isize, pub(super) pronta: bool, pub(super) desde: Option<Instant>,
}
/// "*.png" e parecidos, sem diferenca de maiusculas.
fn combina(p: &str, n: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (p.to_lowercase().chars().collect(), n.to_lowercase().chars().collect());
    if p == ['*', '.', '*'] { return true; }
    let (mut i, mut k, mut volta) = (0, 0, None);
    while k < n.len() {
        if i < p.len() && p[i] == '*' { volta = Some((i, k)); i += 1; }
        else if i < p.len() && (p[i] == '?' || p[i] == n[k]) { (i, k) = (i + 1, k + 1); }
        else if let Some((a, b)) = volta { volta = Some((a, b + 1)); (i, k) = (a + 1, b + 1); } else { return false; }
    }
    p[i..].iter().all(|c| *c == '*')
}
impl Escolha {
    pub fn de_pasta(titulo: &str, ok: &str) -> Escolha { Escolha { titulo: titulo.into(), que: Que::Pasta, ok: ok.into(), ..Default::default() } }
    pub fn de_arquivo(titulo: &str, ok: &str, tipo: &str, padroes: &[&str]) -> Escolha { Escolha { titulo: titulo.into(), ok: ok.into(), filtros: vec![(tipo.into(), padroes.iter().map(|p| p.to_string()).collect())], ..Default::default() } }
    pub fn para_salvar(titulo: &str, nome: &str, tipo: &str, padroes: &[&str]) -> Escolha { Escolha { que: Que::Salvar, inicial: nome.into(), ..Escolha::de_arquivo(titulo, "", tipo, padroes) } }
    pub fn varios(&self) -> bool { self.muitos && self.que == Que::Abrir }
    pub fn altura(&self) -> f32 { 54.0 }
    pub fn escrevendo(&self) -> bool { self.no_nome }
    pub fn filtro(&self) -> Option<Arc<dyn Fn(&Item) -> bool + Send + Sync>> {
        if self.que == Que::Pasta { return Some(Arc::new(|i| i.pasta)); }
        let p = self.filtros.get(self.indice).map(|f| f.1.clone()).filter(|p| !p.is_empty())?;
        Some(Arc::new(move |i| i.pasta || p.iter().any(|p| combina(p, &i.nome))))
    }
    fn preparar(&mut self) {
        if std::mem::replace(&mut self.pronta, true) { return; }
        self.nome.por(&self.inicial.clone());
        if self.que == Que::Salvar { self.no_nome = true; let n = self.inicial.rfind('.').filter(|p| *p > 0).map_or(self.inicial.chars().count(), |p| self.inicial[..p].chars().count()); self.nome.escolher(n); }
    }
    pub fn mudou(&mut self, v: &[Item]) {
        self.vistos = v.to_vec();
        let n: Vec<&str> = v.iter().filter(|i| i.pasta == (self.que == Que::Pasta)).map(|i| i.nome.as_str()).collect();
        match n[..] { [] => if self.que != Que::Salvar { self.nome.por(""); }, [n] => self.nome.por(n), _ => self.nome.por(&n.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(" ")) }
    }
    pub fn pintar(&mut self, d: &Tela, t: &Tema, a: Area, viva: bool) {
        self.preparar();
        let (sobre, y) = (self.b.sobre, a.y + 12.0);
        let mut v = vec![];
        let mut dir = a.x + a.w - 14.0;
        let mut por = |texto: &str, cheia: Option<Tinta>, qual: A, dir: &mut f32| { let l = (d.medida(texto, 12.5, false) + 30.0).min(200.0); let r = area(*dir - l, y, l, 30.0); pilula(d, t, r, texto, cheia, sobre == Some(qual), true); v.push((r, qual, "")); *dir -= l + 8.0; };
        por(if !self.ok.is_empty() { &self.ok } else { match self.que { Que::Abrir => tr("Abrir"), Que::Salvar => tr("Salvar"), Que::Pasta => tr("Selecionar pasta") } }, Some(t.destaque), A::Ok, &mut dir);
        por(tr("Cancelar"), None, A::Cancelar, &mut dir);
        if let Some(f) = self.filtros.get(self.indice) { por(f.0.split(" (").next().unwrap_or(&f.0), None, A::Tipos, &mut dir); }
        let mut x = a.x + 14.0;
        if self.do_windows.is_some() { let r = area(x, y, 30.0, 30.0); ferramenta(d, t, r, icones::JANELA, 17.0, false, sobre == Some(A::DoWindows)); v.push((r, A::DoWindows, tr("Usar a janela do Windows desta vez"))); x += 38.0; }
        self.caixa = area(x, y, (dir - x).max(60.0), 30.0);
        d.cheio(self.caixa, 9.0, t.sobre);
        if self.no_nome { d.contorno(self.caixa, 9.0, t.destaque, 1.5); }
        let aceso = self.desde.is_none_or(|q| q.elapsed().as_millis() % 1060 < 530);
        self.nome.pintar(d, t, area(self.caixa.x + 10.0, y, self.caixa.w - 20.0, 30.0), 12.5, viva && self.no_nome, aceso, false);
        self.b.v = v;
    }
    /// Verdadeiro se o clique foi aqui.
    pub fn desce(&mut self, x: f32, y: f32, dupla: bool, shift: bool) -> bool {
        self.no_nome = self.caixa.tem(x, y);
        self.desde = Some(Instant::now());
        if self.no_nome { self.nome.apertar(x, dupla, shift); return true; }
        self.b.descer(x, y).is_some()
    }
    pub fn move_(&mut self, x: f32, y: f32) -> bool { self.nome.puxar(x) | self.b.mover(x, y) }
    pub fn sobe(&mut self, x: f32, y: f32) -> Option<A> { self.nome.soltar(); self.b.subir(x, y) }
    pub fn tecla(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Option<A> {
        self.desde = Some(Instant::now());
        if k == VK_TAB { self.no_nome = false; return None; }
        match self.nome.tecla(k, ctrl, shift) { Fez::Enter => Some(A::Digitado), Fez::Esc => Some(A::Cancelar), _ => None }
    }
    pub fn letra(&mut self, c: char) { self.desde = Some(Instant::now()); self.nome.letra(c); }
    /// O que sai daqui: os caminhos, uma pasta em que entrar, ou nada que sirva.
    fn resposta(&self, aqui: &str, digitado: bool) -> Resposta {
        let t = acoes::abrir_variaveis(self.nome.texto().trim());
        let limpo = t.trim_matches('"').to_string();
        let base = if aqui == COMPUTADOR { "" } else { aqui };
        // Um caminho inteiro no nome vale por si.
        let cheio = |n: &str| Path::new(base).join(n).display().to_string();
        let na_pasta = self.vistos.iter().find(|i| i.pasta);
        if self.que == Que::Pasta {
            let c = if digitado && !limpo.is_empty() { cheio(&limpo) } else { na_pasta.map(|i| i.caminho.clone()).unwrap_or(if limpo.is_empty() { aqui.into() } else { cheio(&limpo) }) };
            return if Path::new(&c).is_dir() { Resposta::Estes(vec![c]) } else { Resposta::Nao };
        }
        if digitado && !limpo.is_empty() && Path::new(&cheio(&limpo)).is_dir() { return Resposta::Entrar(cheio(&limpo)); }
        if self.que == Que::Salvar {
            if let (false, false, [i]) = (digitado, self.no_nome, &self.vistos[..]) { if i.pasta { return Resposta::Entrar(i.caminho.clone()); } }
            return if limpo.is_empty() || base.is_empty() && !Path::new(&limpo).is_absolute() { Resposta::Nao } else { Resposta::Estes(vec![cheio(&limpo)]) };
        }
        let v: Vec<String> = self.vistos.iter().filter(|i| !i.pasta).map(|i| i.caminho.clone()).collect();
        // O que foi digitado por cima da escolha vale mais do que ela.
        let mudou = digitado && !(v.len() > 1 && t.starts_with('"')) && v.first().is_none_or(|c| crate::obra::nome(c) != limpo);
        if !v.is_empty() && !mudou { return Resposta::Estes(v); }
        if let (false, Some(i)) = (digitado, na_pasta) { return Resposta::Entrar(i.caminho.clone()); }
        if limpo.is_empty() { Resposta::Nao } else { Resposta::Estes(vec![if limpo.contains("://") { limpo } else { cheio(&limpo) }]) }
    }
}
#[derive(PartialEq, Debug)]
enum Resposta { Estes(Vec<String>), Entrar(String), Nao }

/// O botao de confirmar, ou o duplo clique em um arquivo.
pub fn aceitar(j: Jan) { fazer(j, A::Ok); }
pub fn fazer(j: Jan, a: A) {
    match a {
        A::Cancelar => acoes::fazer(j, Acao::Fechar),
        A::DoWindows => { let f = com(j, |n| n.escolha.as_mut().and_then(|e| { let f = e.do_windows.take(); e.desistiu = None; f })).flatten(); if let Some(f) = f { f(); } j.fechar(); }
        A::Tipos => {
            let Some(Some((v, q))) = com(j, |n| n.escolha.as_ref().map(|e| (e.filtros.iter().map(|f| f.0.clone()).collect::<Vec<_>>(), e.indice))) else { return };
            let v = v.iter().enumerate().map(|(n, t)| menu::item("", t, n == q, Fazer::Escolha(n))).collect();
            let Some(n) = menu(v) else { return };
            com(j, |w| { let Some(e) = &mut w.escolha else { return }; e.indice = n; if let Some(f) = &e.filtrou { f(n); } let f = e.filtro(); w.guia().filtrar(f); w.mudou(); });
        }
        A::Ok | A::Digitado => match com(j, |n| { let c = n.aqui().caminho.clone(); n.escolha.as_ref().map(|e| e.resposta(&c, a == A::Digitado)) }).flatten() {
            Some(Resposta::Estes(v)) => {
                if let Some(f) = com(j, |n| n.escolha.as_ref().and_then(|e| e.fica.clone())).flatten() { return f(j, v); }
                let f = com(j, |n| n.escolha.as_mut().and_then(|e| { e.desistiu = None; e.feito.take() })).flatten(); j.fechar(); if let Some(f) = f { adiar(move || f(v)); } }
            Some(Resposta::Entrar(c)) => { com(j, |n| { n.ir(&c, None); if let Some(e) = &mut n.escolha { let t = if e.que == Que::Salvar { e.inicial.clone() } else { String::new() }; e.nome.por(&t); } }); }
            _ => bipe(),
        },
    }
}
/// Antes de a janela sumir: quem a abriu volta a valer.
pub fn fechou(j: Jan) {
    let Some(Some((d, f))) = com(j, |n| n.escolha.as_mut().map(|e| (Jan(e.dono), e.desistiu.take()))) else { return };
    if d.viva() { unsafe { let _ = EnableWindow(d.h(), true); let _ = SetForegroundWindow(d.h()); } }
    if let Some(f) = f { f(); }
}
/// Pergunta por cima de uma janela nossa, que espera.
pub fn abrir(dono: Jan, c: &str, e: Escolha, f: impl FnOnce(Vec<String>) + 'static) { abrir_sobre(dono, dono.lugar(), dono.k(), c, e, f) }
/// O dono pode ser de outra linha: o lugar e a escala dele vem prontos.
pub fn abrir_sobre(dono: Jan, r: RECT, k: f32, c: &str, e: Escolha, f: impl FnOnce(Vec<String>) + 'static) {
    let (w, h) = ((900.0 * k) as i32, (580.0 * k) as i32);
    let (x, y) = ((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2);
    let Some(j) = janela::criar(c, None, Some(Escolha { feito: Some(Box::new(f)), dono: dono.0, ..e }), Some(RECT { left: x, top: y.max(0), right: x + w, bottom: y.max(0) + h })) else { return };
    unsafe { por_cima(j.h(), dono.h()); let _ = EnableWindow(dono.h(), false); }
    j.mostrar(true);
}
/// Ter dono nao basta quando ele fica sempre por cima: a janela tem de ficar tambem.
unsafe fn por_cima(j: HWND, dono: HWND) {
    unsafe {
        SetWindowLongPtrW(j, GWLP_HWNDPARENT, dono.0 as isize);
        if GetWindowLongPtrW(dono, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 { let _ = SetWindowPos(j, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn item(n: &str, pasta: bool) -> Item { Item { nome: n.into(), caminho: format!("C:\\Windows\\{n}"), pasta, ..Default::default() } }
    #[test] fn fica_na_frente_de_quem_perguntou() {
        unsafe {
            let nova = |ex| CreateWindowExW(ex, windows::core::w!("STATIC"), None, WS_POPUP, 0, 0, 9, 9, None, None, None, None).unwrap();
            for (ex, sim) in [(WS_EX_TOPMOST, true), (WINDOW_EX_STYLE(0), false)] {
                let (d, j) = (nova(ex), nova(WINDOW_EX_STYLE(0)));
                por_cima(j, d);
                assert_eq!(GetWindowLongPtrW(j, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0, sim);
                // Da frente para tras, a janela vem antes do dono.
                let (mut n, mut achou) = (Some(j), false);
                while let Some(w) = n { if w == d { achou = true; break; } n = GetWindow(w, GW_HWNDNEXT).ok(); }
                assert!(achou);
                let _ = DestroyWindow(j); let _ = DestroyWindow(d);
            }
        }
    }
    #[test] fn padroes() {
        assert!(combina("*.png", "Foto.PNG") && combina("*", "x") && combina("*.*", "sem") && combina("a?c*", "abcd") && combina("*.tar.*", "a.tar.gz"));
        assert!(!combina("*.png", "png") && !combina("*.png", "a.png.txt") && !combina("a?", "a"));
    }
    #[test] fn o_que_sai() {
        let estes = |v: &[&str]| Resposta::Estes(v.iter().map(|s| s.to_string()).collect());
        let mut e = Escolha { inicial: "nota.txt".into(), que: Que::Salvar, ..Default::default() };
        e.preparar();
        assert!(e.escrevendo());
        assert_eq!(e.resposta("C:\\Windows", true), estes(&["C:\\Windows\\nota.txt"]));
        assert_eq!(e.resposta(COMPUTADOR, true), Resposta::Nao);
        e.nome.por("System32");
        assert_eq!(e.resposta("C:\\Windows", true), Resposta::Entrar("C:\\Windows\\System32".into()));
        let mut e = Escolha { muitos: true, ..Default::default() };
        assert_eq!(e.resposta("C:\\Windows", false), Resposta::Nao);
        e.mudou(&[item("a.txt", false), item("b.txt", false)]);
        assert_eq!(e.nome.texto(), "\"a.txt\" \"b.txt\"");
        assert_eq!(e.resposta("C:\\Windows", true), estes(&["C:\\Windows\\a.txt", "C:\\Windows\\b.txt"]));
        e.nome.por("c.txt");
        assert_eq!(e.resposta("C:\\Windows", true), estes(&["C:\\Windows\\c.txt"]));
        e.mudou(&[item("System32", true)]);
        assert_eq!(e.resposta("C:\\Windows", false), Resposta::Entrar("C:\\Windows\\System32".into()));
        let mut e = Escolha::de_pasta("", "");
        assert_eq!(e.resposta("C:\\Windows", false), estes(&["C:\\Windows"]));
        e.mudou(&[item("System32", true)]);
        assert_eq!(e.resposta("C:\\Windows", false), estes(&["C:\\Windows\\System32"]));
        assert!(!e.filtro().unwrap()(&item("a", false)));
    }
}
