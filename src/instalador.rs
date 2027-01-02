//! A janela do instalador, no jeito dos outros apps: inicio, opcoes e progresso.
use crate::idioma::{tr, trf};
use crate::central::{self, cartao, tema};
use crate::instalar::*;
use crate::snap::peca::{self, *};
use crate::snap::tomada;
use crate::tela::*;
use std::path::PathBuf;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const LARGO: f32 = 640.0; const ALTO: f32 = 460.0;
const CASA: Casa = Casa { classe: "MacDesk.Instalador", icone: 1, claro: crate::ajustes::tema_claro, tema };
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pagina { Inicio, Opcoes, Fazendo, Fim }
#[derive(Clone, Copy, PartialEq, Debug)]
enum A { Instalar, Remover, Voltar, Ir, Pasta, Atalho, Fechar, Abrir }
struct Instalador { lugares: Lugares, pagina: Pagina, tirando: bool, instalado: bool, pasta: PathBuf, atalho: bool, feito: f32, texto: String, erro: Option<String>, sobra: Option<PathBuf>, b: Botoes<A>, foco: Option<A>, logo: Option<(f32, windows::Win32::Graphics::Direct2D::ID2D1Bitmap)> }
enum Passo { Conta(f32, String), Fim(Result<Option<PathBuf>, String>) }
static CHEGOU: std::sync::Mutex<Vec<Passo>> = std::sync::Mutex::new(vec![]);
const CHEGA: usize = 1;

impl Instalador {
    fn novo(tirando: bool) -> Instalador {
        let lugares = Lugares::daqui();
        let onde = lugares.instalado();
        let tirando = tirando && onde.is_some();
        Instalador { pagina: if tirando { Pagina::Opcoes } else { Pagina::Inicio }, tirando, instalado: onde.is_some(), atalho: lugares.tem_atalho(), pasta: onde.unwrap_or(lugares.padrao.clone()), lugares, feito: 0.0, texto: String::new(), erro: None, sobra: None, b: Botoes::default(), foco: None, logo: None }
    }
    fn fazer(&mut self, a: A, j: Jan) {
        match a {
            A::Instalar | A::Remover => (self.tirando, self.pagina) = (a == A::Remover, Pagina::Opcoes),
            A::Voltar => { self.erro = None; self.pagina = if self.pagina == Pagina::Fim { Pagina::Opcoes } else { Pagina::Inicio }; }
            A::Atalho => self.atalho ^= true,
            A::Pasta => { let h = j.0; peca::adiar(move || if let Some(p) = peca::modal(|| escolher_pasta(Jan(h).h())) { *ESCOLHIDA.lock().unwrap() = Some(p); Jan(h).avisar(CHEGA); }) }
            A::Ir => {
                (self.feito, self.texto, self.erro, self.pagina) = (0.0, tr("Começando…").into(), None, Pagina::Fazendo);
                let (l, p, atalho, tira) = (self.lugares.clone(), self.pasta.clone(), self.atalho, self.tirando);
                j.tempo(CHEGA, 60);
                crate::casco::em_outra_linha(move || {
                    let conta = |f: f32, t: &str| CHEGOU.lock().unwrap().push(Passo::Conta(f, t.into()));
                    let r = if tira { l.remover(&p, &conta) } else { l.instalar(&p, atalho, &conta).map(|_| None) };
                    CHEGOU.lock().unwrap().push(Passo::Fim(r));
                });
            }
            A::Fechar => j.fechar(),
            A::Abrir => { self.lugares.abrir_app(&self.pasta); j.fechar(); }
        }
        self.foco = None;
        j.redesenhar();
    }
    fn logo(&mut self, d: &Tela, x: f32, y: f32, l: f32) {
        let px = (l * d.escala()).round();
        if self.logo.as_ref().is_none_or(|g| g.0 != px) { self.logo = central::figura(1, px as i32).and_then(|p| d.imagem(px as u32, px as u32, &p)).map(|b| (px, b)); }
        if let Some((_, b)) = &self.logo { d.por(b, area(x, y, l, l), 1.0); }
    }
}
static ESCOLHIDA: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
impl Peca for Instalador {
    fn pintar(&mut self, d: &Tela, _: f32, _: f32) {
        let t = tema();
        let meio = LARGO / 2.0;
        let (sobre, tira, tem) = (self.b.sobre, self.tirando, self.instalado);
        let mut v: Vec<(Area, A, &'static str)> = vec![];
        let mut botao = |a: Area, s: &str, forte: bool, q: A| { pilula(d, &t, a, s, forte.then_some(t.destaque), sobre == Some(q), true); v.push((a, q, "")); };
        let linha = |s: &str, y: f32, tam: f32, forte: bool, c: Tinta| d.texto(s, area(30.0, y, LARGO - 60.0, tam * 1.5), tam, forte, Lado::Meio, c);
        let acao = if tira { tr("Desinstalar") } else if tem { tr("Atualizar") } else { tr("Instalar") };
        match self.pagina {
            Pagina::Inicio => {
                linha("MacDesk", 176.0, 32.0, true, t.texto);
                linha(&trf("Versão {0}", &[env!("CARGO_PKG_VERSION")]), 226.0, 13.0, false, t.fraco);
                if tem { botao(area(meio - 162.0, 292.0, 156.0, 36.0), tr("Desinstalar"), false, A::Remover); botao(area(meio + 6.0, 292.0, 156.0, 36.0), tr("Atualizar"), true, A::Instalar); } else { botao(area(meio - 78.0, 292.0, 156.0, 36.0), tr("Instalar"), true, A::Instalar); }
            }
            Pagina::Opcoes => {
                let (x, w) = (46.0, LARGO - 92.0);
                d.texto(if tira { tr("Desinstalar o MacDesk") } else if tem { tr("Atualizar o MacDesk") } else { tr("Instalar o MacDesk") }, area(x, 40.0, w, 34.0), 24.0, true, Lado::Esq, t.texto);
                d.texto(if tira { tr("O Windows volta a ser como era. Seus ajustes ficam guardados.") } else { tr("Barra, dock, arquivos e área de trabalho em um programa só.") }, area(x, 76.0, w, 22.0), 13.5, false, Lado::Esq, t.fraco);
                let c = area(x, 120.0, w, 62.0);
                cartao(d, &t, c);
                let muda = !tira && !tem;
                d.texto(tr("Pasta"), area(x + 16.0, 130.0, 200.0, 20.0), 13.5, false, Lado::Esq, t.texto);
                d.texto(&self.pasta.to_string_lossy(), area(x + 16.0, 151.0, w - if muda { 150.0 } else { 32.0 }, 18.0), 12.0, false, Lado::Esq, t.fraco);
                if muda { botao(area(x + w - 112.0, 136.0, 96.0, 30.0), tr("Alterar…"), false, A::Pasta); }
                if !tira { let c = area(x, 194.0, w, 46.0); cartao(d, &t, c); d.texto(tr("Atalho na área de trabalho"), area(x + 16.0, 194.0, w - 90.0, 46.0), 13.5, false, Lado::Esq, t.texto); chave(d, &t, area(x + w - 54.0, 206.0, 38.0, 22.0), self.atalho); }
                botao(area(x, 394.0, 120.0, 36.0), tr("Voltar"), false, A::Voltar);
                botao(area(x + w - 156.0, 394.0, 156.0, 36.0), acao, true, A::Ir);
                if !tira { v.push((area(x, 194.0, w, 46.0), A::Atalho, "")); }
            }
            Pagina::Fazendo => {
                linha(if tira { tr("Desinstalando") } else if tem { tr("Atualizando") } else { tr("Instalando") }, 196.0, 24.0, true, t.texto);
                linha(&self.texto, 234.0, 13.5, false, t.fraco);
                let b = area(meio - 190.0, 278.0, 380.0, 6.0);
                d.cheio(b, 3.0, t.trilho);
                d.cheio(Area { w: (b.w * self.feito).max(6.0), ..b }, 3.0, t.destaque);
            }
            Pagina::Fim => {
                let falhou = self.erro.is_some();
                linha(if falhou { tr("Não deu certo") } else if tira { tr("MacDesk desinstalado") } else { tr("Tudo pronto") }, 200.0, 24.0, true, t.texto);
                let s = self.erro.clone().or_else(|| self.sobra.as_ref().map(|s| trf("Falta só apagar este arquivo: {0}", &[&s.display().to_string()])));
                if let Some(s) = s { for (i, l) in d.quebrar_em(&s, LARGO - 120.0, 13.5, 3).iter().enumerate() { linha(l, 242.0 + i as f32 * 20.0, 13.5, false, t.fraco); } }
                if tira && !falhou { botao(area(meio - 78.0, 394.0, 156.0, 36.0), tr("Fechar"), true, A::Fechar); }
                else { botao(area(meio - 162.0, 394.0, 156.0, 36.0), tr("Fechar"), false, A::Fechar); if falhou { botao(area(meio + 6.0, 394.0, 156.0, 36.0), tr("Voltar"), true, A::Voltar); } else { botao(area(meio + 6.0, 394.0, 156.0, 36.0), tr("Abrir o MacDesk"), true, A::Abrir); } }
            }
        }
        if let Some(a) = self.foco.and_then(|f| v.iter().find(|b| b.1 == f)).map(|b| b.0) { d.contorno(a.folga(3.0), a.h.min(36.0) / 2.0 + 3.0, t.destaque, 2.0); }
        self.b.v = v;
        match self.pagina { Pagina::Inicio => self.logo(d, meio - 60.0, 44.0, 120.0), Pagina::Opcoes => {} _ => self.logo(d, meio - 54.0, 66.0, 108.0) }
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => if self.b.mover(x, y) { j.redesenhar(); },
            E::Saiu => if self.b.sair() { j.redesenhar(); },
            E::Desce(x, y, _) => { self.b.descer(x, y); }
            E::Sobe(x, y) => if let Some(a) = self.b.subir(x, y) { self.fazer(a, j); },
            E::Tecla(VK_TAB) if !self.b.v.is_empty() => { let n = self.b.v.len(); let i = self.foco.and_then(|f| self.b.v.iter().position(|b| b.1 == f)); let i = match i { None => 0, Some(i) => (i + if apertada(VK_SHIFT) { n - 1 } else { 1 }) % n }; self.foco = Some(self.b.v[i].1); j.redesenhar(); }
            E::Tecla(VK_RETURN | VK_SPACE) => if let Some(a) = self.foco { self.fazer(a, j); },
            // No meio, sobraria um programa pela metade.
            E::Tecla(VK_ESCAPE) | E::Fechar => if self.pagina != Pagina::Fazendo { j.fechar(); },
            E::Tempo(CHEGA) => {
                if let Some(p) = ESCOLHIDA.lock().unwrap().take() { self.pasta = self.lugares.ajeitar(p); }
                for p in std::mem::take(&mut *CHEGOU.lock().unwrap()) { match p {
                    Passo::Conta(f, t) => (self.feito, self.texto) = (f, t),
                    Passo::Fim(r) => { match r { Ok(s) => (self.feito, self.sobra) = (1.0, s), Err(e) => self.erro = Some(e) } self.pagina = Pagina::Fim; j.parar(CHEGA); }
                } }
                j.redesenhar();
            }
            E::Placa => self.logo = None,
            E::Tema => j.redesenhar(),
            E::Cru(WM_DESTROY, ..) => unsafe { PostQuitMessage(0); },
            _ => return false,
        }
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { if y < 40.0 && self.b.em(x, y).is_none() { Zona::Titulo } else { Zona::Dentro } }
}
pub fn abrir(tirar: bool) {
    unsafe {
        use windows::Win32::UI::HiDpi::*;
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if let Ok(h) = FindWindowW(windows::core::w!("MacDesk.Instalador"), None) { let _ = SetForegroundWindow(h); return; }
        let m = tomada::principal();
        let d = (m.k * 96.0) as u32;
        let b = GetSystemMetricsForDpi(SM_CXFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d);
        let (l, a) = ((LARGO * m.k) as i32 + b * 2, (ALTO * m.k) as i32 + b);
        let (x, y) = tomada::no_meio(m.livre, l, a, 0);
        let Ok(j) = peca::abrir(Molde { titulo: tr("Instalador do MacDesk").into(), onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, k: m.k, comum: true, fixa: true, modo: Modo::Placa, leve: true, oculta: false, casa: CASA, ..Default::default() }, Instalador::novo(tirar)) else { return };
        drenar();
        j.mostrar(true);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); drenar(); }
    }
}
/// As telas em BMP, sem abrir nada.
pub fn fotos(pasta: &str) {
    for (claro, tom) in [(1, "claro"), (2, "escuro")] {
        crate::ajustes::TOM.store(claro, std::sync::atomic::Ordering::SeqCst);
        for (n, p, tira) in [("inicio", Pagina::Inicio, false), ("opcoes", Pagina::Opcoes, false), ("remover", Pagina::Opcoes, true), ("fazendo", Pagina::Fazendo, false), ("fim", Pagina::Fim, false), ("erro", Pagina::Fim, false)] {
            let mut i = Instalador::novo(false);
            (i.pagina, i.tirando, i.instalado, i.pasta, i.feito, i.texto) = (p, tira, tira, r"C:\Users\Pessoa\AppData\Local\Programs\MacDesk".into(), 0.4, tr("Copiando…").into());
            if n == "erro" { i.erro = Some(tr("O MacDesk ainda está aberto. Tente de novo.").into()); }
            let _ = foto(&format!("{pasta}\\instalador-{n}-{tom}.bmp"), &mut i, LARGO, ALTO, 1.5, if claro == 1 { 0xFFEBEBEE } else { 0xFF252527 });
        }
    }
}
