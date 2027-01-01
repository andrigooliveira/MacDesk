//! A janela do MacView: o que esta aberto, o mouse, o teclado e o menu. Cada janela tem a sua linha de execucao.
use super::ajustes::Ajustes;
use super::arquivos::{self, Chegou, Leitor, Quer, nome, video};
use super::desenho::TOPO;
use super::icones as ic;
use super::placa::{Filme, Placa};
use super::video::{self as filme, Recado, Tocador, relogio};
use super::vista::Vista;
use crate::ajustes::{TESTE, largo};
use crate::janela::Fazer;
use crate::menu::{self, Item, item, pai, risco};
use crate::tela::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::Ordering::SeqCst;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Acao { Barra, Abrir, Anterior, Proxima, Menos, Mais, Zoom, Caber, Esq, Dir, Cheia, Copiar, Pasta, Propriedades, Apagar, Opcoes, Tocador, Tocar, Mudo, Tempo, Volume, Fita(usize), Padrao, NaoPergunte, Dispensar, Sim, Nao, Minimizar, Maximizar, Fechar }
#[derive(Clone, PartialEq)]
pub enum Folha { Apagar(String), Atalhos }
/// O que so pode ser feito com o estado solto: abre outras janelas ou muda esta.
enum Depois { Abrir, AbrirCom(String), Copiar(String, bool), Pasta(String), Propriedades(String), Apagar(String), Menu, Padrao, Cheia, Minimizar, Maximizar, Fechar }
pub struct Retrato { pub imagem: ID2D1Bitmap, w: u32, h: u32, pw: u32, cheia: bool }
#[derive(Clone, Copy, Default)]
pub struct Forca { pub agora: f32, pub alvo: f32 }
impl Forca { fn andar(&mut self, q: f32) -> bool { if self.agora == self.alvo { return false; } self.agora = if self.agora < self.alvo { (self.agora + q).min(self.alvo) } else { (self.agora - q).max(self.alvo) }; true } }
#[derive(Clone, Copy)]
enum Arrasto { Foto { mx: f64, my: f64, x: f64, y: f64 }, Trilho(Acao) }

pub struct Estado {
    h: isize, placa: Option<Placa>, avulsa: Option<Tela>, pub aj: Ajustes, pub t: Tema, pub claro: bool, pub k: f32, pub w: f32, pub a: f32,
    pub arquivos: Vec<String>, pub atual: Option<usize>, pub na_tela: Option<String>, pub retratos: HashMap<String, Retrato>, pub minis: HashMap<String, Option<ID2D1Bitmap>>, pedidas: HashSet<String>,
    pub vista: Vista, pub erro: Option<String>, pub info: String, leitor: Option<Leitor>,
    vez: usize, tocador: Option<Tocador>, pronto: bool, pub filme: Option<Filme>, pub tocando: bool, pub mudo: bool, pub dura: f64, pub onde: f64,
    pub cheia: bool, pub maxima: bool, antes: WINDOWPLACEMENT, pub barras: Forca, pub controles: Forca, pub torrada: (Forca, String), passo: Instant,
    pub folha: Option<Folha>, pub pergunta: bool, esperando: bool, pub alvos: Vec<(Area, Acao)>, pub sobre: Option<Acao>, pub dica: Option<Acao>, arrasto: Option<Arrasto>, apertou: Option<(f64, f64)>, rato: POINT, depois: Vec<Depois>,
}

const CHEGOU: u32 = WM_APP + 1; const FILME: u32 = WM_APP + 2; const COPIOU: u32 = WM_APP + 3; const RELER: u32 = WM_APP + 4;
const ANIMA: usize = 1; const TORRADA: usize = 2; const CONTROLES: usize = 3; const QUIETO: usize = 4; const RELOGIO: usize = 5; const DICA: usize = 6;
static JANELAS: Mutex<Vec<isize>> = Mutex::new(vec![]);
/// As escolhas mudaram nos Ajustes.
pub fn reler() { for h in JANELAS.lock().unwrap().iter() { unsafe { let _ = PostMessageW(Some(HWND(*h as *mut _)), RELER, WPARAM(0), LPARAM(0)); } } }
pub fn fechar() { for h in JANELAS.lock().unwrap().iter() { unsafe { let _ = PostMessageW(Some(HWND(*h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)); } } }

impl Estado {
    fn novo(aj: Ajustes) -> Estado {
        Estado { h: 0, placa: None, avulsa: None, t: tema(aj.claro()), claro: aj.claro(), aj, k: 1.0, w: 1100.0, a: 740.0, arquivos: vec![], atual: None, na_tela: None, retratos: HashMap::new(), minis: HashMap::new(), pedidas: HashSet::new(),
            vista: Vista::default(), erro: None, info: String::new(), leitor: None, vez: 0, tocador: None, pronto: false, filme: None, tocando: false, mudo: false, dura: 0.0, onde: 0.0, cheia: false, maxima: false, antes: WINDOWPLACEMENT::default(),
            barras: Forca { agora: 1.0, alvo: 1.0 }, controles: Forca::default(), torrada: Default::default(), passo: Instant::now(), folha: None, pergunta: false, esperando: false, alvos: vec![], sobre: None, dica: None, arrasto: None, apertou: None, rato: POINT::default(), depois: vec![] }
    }
    fn alca(&self) -> HWND { HWND(self.h as *mut _) }
    fn marcar(&self, qual: usize, ms: u32) { if self.h != 0 { unsafe { SetTimer(Some(self.alca()), qual, ms, None); } } }
    fn desmarcar(&self, qual: usize) { if self.h != 0 { unsafe { let _ = KillTimer(Some(self.alca()), qual); } } }
    fn redesenhar(&self) { if self.h != 0 { unsafe { let _ = InvalidateRect(Some(self.alca()), None, false); } } }
    fn imagem(&self, w: u32, h: u32, p: &[u8]) -> Option<ID2D1Bitmap> { self.placa.as_ref().map(|p| &p.tela).or(self.avulsa.as_ref())?.imagem(w, h, p) }
    fn caminho(&self) -> Option<&String> { self.atual.and_then(|i| self.arquivos.get(i)) }

    // ---- Abrir e mudar de arquivo ----

    fn abrir(&mut self, c: &str) {
        let (v, i) = arquivos::listar(c);
        self.arquivos = v;
        self.retratos.clear(); self.minis.clear(); self.pedidas.clear();
        self.na_tela = None;
        self.atual = i;
        self.mostrar();
    }
    fn andar(&mut self, d: isize) { let n = self.arquivos.len() as isize; if n > 1 { self.ir((self.atual.unwrap_or(0) as isize + d).rem_euclid(n) as usize); } }
    fn ir(&mut self, i: usize) { if !self.arquivos.is_empty() { self.atual = Some(i.min(self.arquivos.len() - 1)); self.mostrar(); } }
    /// A foto da vez e as vizinhas: as que ficam decodificadas.
    fn vizinhas(&self) -> Vec<String> {
        let (Some(i), n) = (self.atual, self.arquivos.len() as isize) else { return vec![] };
        let mut v: Vec<String> = vec![];
        for d in [0, 1, -1, 2] { let c = &self.arquivos[(i as isize + d).rem_euclid(n) as usize]; if !v.contains(c) && !video(c) { v.push(c.clone()); } }
        v
    }
    /// O maior tamanho que vale decodificar para caber na janela: o da tela.
    fn limite(&self) -> (u32, u32) {
        if self.h == 0 { return (2560, 1440); }
        unsafe { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(MonitorFromWindow(self.alca(), MONITOR_DEFAULTTONEAREST), &mut i); let r = i.rcMonitor; ((r.right - r.left).max(640) as u32, (r.bottom - r.top).max(480) as u32) }
    }
    fn mostrar(&mut self) {
        self.fechar_filme();
        self.erro = None;
        self.dica = None;
        let Some(c) = self.caminho().cloned() else { self.na_tela = None; self.contar(); return };
        if video(&c) {
            self.na_tela = None;
            filme::abrir(self.h, FILME, self.vez, c.clone(), filme::ganho(self.aj.volume), self.mudo);
        } else if self.retratos.contains_key(&c) { self.por_na_tela(&c); }
        // Enquanto a nova nao chega, a anterior continua: sem piscar.
        self.pedir();
        self.contar();
    }
    fn pedir(&mut self) {
        let (ficam, limite) = (self.vizinhas(), self.limite());
        let na_tela = self.na_tela.clone();
        self.retratos.retain(|c, _| ficam.contains(c) || na_tela.as_ref() == Some(c));
        let Some(l) = &self.leitor else { return };
        let quer = ficam.into_iter().filter(|c| !self.retratos.contains_key(c)).map(|caminho| Quer { caminho, limite }).collect();
        let antes = self.atual.map(|i| arquivos::em_volta(self.arquivos.len(), i)).unwrap_or_default().into_iter().map(|i| self.arquivos[i].clone()).filter(|c| !video(c)).collect();
        l.pedir(quer, antes);
        self.pedir_minis();
    }
    /// As miniaturas que faltam na fita, da vez para fora.
    fn pedir_minis(&mut self) {
        let Some(l) = &self.leitor else { return };
        if !self.tem_fita() { return; }
        let (primeiro, n) = self.na_fita();
        let vista: Vec<String> = self.arquivos[primeiro..primeiro + n].to_vec();
        if self.minis.len() > 200 { self.minis.retain(|c, _| vista.contains(c)); }
        let vez = self.atual.unwrap_or(0);
        let mut i: Vec<usize> = (primeiro..primeiro + n).filter(|i| !self.minis.contains_key(&self.arquivos[*i])).collect();
        i.sort_by_key(|i| i.abs_diff(vez));
        l.pedir_minis(i.into_iter().map(|i| self.arquivos[i].clone()).collect());
    }
    fn por_na_tela(&mut self, c: &str) {
        let Some(r) = self.retratos.get(c) else { return };
        self.vista = Vista { w: r.w as f64, h: r.h as f64, ..Vista::default() };
        self.na_tela = Some(c.into());
        self.erro = None;
        self.acertar();
    }
    /// O lugar da foto mudou.
    fn acertar(&mut self) { let l = self.lugar(); self.vista.filme = self.filme.is_some(); self.vista.caber_em(l.w as f64, l.h as f64, self.k as f64, if self.cheia { 0.0 } else { 16.0 }); }
    fn chegou(&mut self, c: Chegou) {
        match c {
            Chegou::Mini { caminho, figura } => { let b = figura.and_then(|f| self.imagem(f.0, f.1, &f.2)); self.minis.insert(caminho, b); }
            Chegou::Foto { caminho, limite, foto } => {
                let vez = self.caminho() == Some(&caminho);
                match foto {
                    Ok(f) => {
                        if self.retratos.get(&caminho).is_some_and(|r| r.cheia) || !(vez || self.vizinhas().contains(&caminho)) { return; }
                        let Some(imagem) = self.imagem(f.pw, f.ph, &f.pontos) else { return };
                        let ja = self.na_tela.as_ref() == Some(&caminho);
                        self.retratos.insert(caminho.clone(), Retrato { imagem, w: f.w, h: f.h, pw: f.pw, cheia: f.cheia });
                        if vez && !ja { self.por_na_tela(&caminho); self.contar(); }
                    }
                    Err(e) if vez && limite != (0, 0) => { self.na_tela = None; self.erro = Some(e); self.contar(); }
                    Err(_) => return,
                }
            }
        }
        self.redesenhar();
    }
    /// Perto demais para a versao do tamanho da tela: pede a inteira.
    fn detalhar(&mut self) {
        let Some((c, r)) = self.na_tela.as_ref().and_then(|c| Some((c, self.retratos.get(c)?))) else { return };
        let larga = if r.w > 0 { self.vista.escala * r.w as f64 } else { 0.0 };
        if !r.cheia && larga > r.pw as f64 * 1.05 { if let Some(l) = &self.leitor { l.urgente(Quer { caminho: c.clone(), limite: (0, 0) }); } }
    }
    fn contar(&mut self) {
        let mut p = vec![];
        if let (Some(i), Some(c)) = (self.atual, self.caminho()) {
            use std::os::windows::fs::MetadataExt;
            if self.arquivos.len() > 1 { p.push(format!("{} de {}", i + 1, self.arquivos.len())); }
            if self.filme.is_some() { p.push(relogio(self.dura)); }
            if self.filme.is_some() || (self.na_tela.as_ref() == Some(c) && self.erro.is_none()) { p.push(format!("{} × {} px", self.vista.w, self.vista.h)); }
            if let Ok(m) = std::fs::metadata(c) { p.push(crate::info::curto(m.len())); p.extend(crate::info::data_curta(m.last_write_time())); }
        }
        self.info = p.join("  ·  ");
        if self.h != 0 { let t = self.caminho().map_or("MacView".into(), |c| format!("{} - MacView", nome(c))); unsafe { let _ = SetWindowTextW(self.alca(), PCWSTR(largo(&t).as_ptr())); } }
        self.redesenhar();
    }
    /// Saiu da pasta: mostra a seguinte.
    fn tirar(&mut self, c: &str) {
        let Some(i) = self.arquivos.iter().position(|a| a == c) else { return };
        self.arquivos.remove(i);
        self.retratos.remove(c);
        if let Some(l) = &self.leitor { l.esquecer(c); }
        let n = self.arquivos.len();
        self.atual = self.atual.map(|a| if a > i { a - 1 } else { a }).filter(|_| n > 0).map(|a| if a >= n { 0 } else { a });
        self.mostrar();
    }

    // ---- Video ----

    fn fechar_filme(&mut self) {
        self.vez += 1;
        (self.tocador, self.filme, self.pronto) = (None, None, false);
        if self.tocando { self.tocando = false; filme::acordada(false); }
        self.desmarcar(RELOGIO);
    }
    fn recado(&mut self, vez: usize, r: Recado) {
        if vez != self.vez { return; }
        match r {
            Recado::Tocador(t) => { self.tocador = Some(t); self.comecar(); }
            Recado::Pronto => { self.pronto = true; self.comecar(); }
            Recado::Quadro => { if let (Some(t), Some(f)) = (&self.tocador, &self.filme) { t.quadro(f); self.redesenhar(); } }
            Recado::Fim => { self.tocar(false); if let Some(t) = &self.tocador { t.ir(0.0); } self.onde = 0.0; self.redesenhar(); }
            Recado::Falha(c) => self.falhou(c),
        }
    }
    fn falhou(&mut self, codigo: i32) {
        self.fechar_filme();
        let existe = self.caminho().is_some_and(|c| std::path::Path::new(c).exists());
        self.erro = Some(if !existe { "O arquivo não existe mais.".into() } else { format!("O Windows não tem o codec deste vídeo, ou o arquivo está danificado.{}", if codigo != 0 { format!(" ({codigo:#010X})") } else { String::new() }) });
        self.contar();
    }
    /// O tocador e o aviso de que o video abriu chegam em qualquer ordem.
    fn comecar(&mut self) {
        let Some(t) = self.tocador.as_ref().filter(|_| self.pronto && self.filme.is_none()) else { return };
        let (w, h) = t.medida();
        let f = if w > 0 && h > 0 { self.placa.as_ref().and_then(|p| p.filme(w, h).ok()) } else { None };
        let Some(f) = f else { self.falhou(0); return };
        (self.dura, self.onde, self.filme) = (t.duracao(), 0.0, Some(f));
        self.vista = Vista { w: w as f64, h: h as f64, ..Vista::default() };
        self.na_tela = self.caminho().cloned();
        self.acertar();
        self.tocar(true);
        self.contar();
    }
    fn tocar(&mut self, sim: bool) {
        if self.filme.is_none() { return; }
        self.tocando = sim;
        if let Some(t) = &self.tocador { t.tocar(sim); }
        filme::acordada(sim);
        if sim { self.marcar(RELOGIO, 200); } else { self.desmarcar(RELOGIO); }
        self.aparecer();
    }
    fn pular_para(&mut self, s: f64) { if self.filme.is_none() { return; } self.onde = s.clamp(0.0, self.dura); if let Some(t) = &self.tocador { t.ir(self.onde); } self.redesenhar(); }
    fn volume(&mut self, v: i32, avisa: bool) {
        (self.aj.volume, self.mudo) = (v.clamp(0, 100) as u32, false);
        self.som();
        if avisa { self.aj.guardar(); self.avisar(format!("Volume {}%", self.aj.volume)); }
    }
    fn som(&self) { if let Some(t) = &self.tocador { t.volume(filme::ganho(self.aj.volume), self.mudo); } self.redesenhar(); }

    // ---- O que aparece e some ----

    fn animar(&mut self) { self.passo = Instant::now(); self.marcar(ANIMA, 10); }
    fn avisar(&mut self, t: impl Into<String>) { self.torrada.1 = t.into(); self.torrada.0 = Forca { agora: 1.0, alvo: 1.0 }; self.marcar(TORRADA, 1100); self.redesenhar(); }
    fn aparecer(&mut self) { if self.arquivos.len() > 1 || self.filme.is_some() { if self.controles.alvo != 1.0 { self.controles.alvo = 1.0; self.animar(); } self.marcar(CONTROLES, 2000); self.redesenhar(); } }
    fn sumir(&mut self) { if (self.filme.is_none() || self.tocando) && self.arrasto.is_none() { self.controles.alvo = 0.0; self.animar(); self.desmarcar(CONTROLES); } }
    fn nas_barras(&self) -> bool { matches!(self.sobre, Some(Acao::Anterior | Acao::Proxima | Acao::Tocador | Acao::Tocar | Acao::Mudo | Acao::Tempo | Acao::Volume)) }
    fn aquietar(&mut self, sim: bool) { self.barras.alvo = if sim { 0.0 } else { 1.0 }; self.animar(); }
    fn relogio(&mut self, qual: usize) {
        match qual {
            ANIMA => {
                let q = self.passo.elapsed().as_secs_f32() / 0.16;
                self.passo = Instant::now();
                let anda = [&mut self.barras, &mut self.controles, &mut self.torrada.0].into_iter().fold(false, |a, f| f.andar(q) || a);
                if anda { self.redesenhar(); } else { self.desmarcar(ANIMA); }
            }
            TORRADA => { self.desmarcar(TORRADA); self.torrada.0.alvo = 0.0; self.animar(); }
            CONTROLES => if !self.nas_barras() { self.sumir(); },
            QUIETO => if self.cheia && !matches!(self.sobre, Some(Acao::Barra | Acao::Fita(_))) && self.folha.is_none() { self.desmarcar(QUIETO); self.dica = None; self.aquietar(true); unsafe { let _ = SetCursor(None); } },
            RELOGIO => if !matches!(self.arrasto, Some(Arrasto::Trilho(Acao::Tempo))) { if let Some(t) = &self.tocador { self.onde = t.onde(); } if self.controles.agora > 0.0 { self.redesenhar(); } },
            DICA => { self.desmarcar(DICA); if self.sobre.is_some() && self.arrasto.is_none() { self.dica = self.sobre; self.redesenhar(); } }
            _ => {}
        }
    }

    // ---- Acoes ----

    fn zoom(&mut self, f: impl FnOnce(&mut Vista)) { if self.na_tela.is_none() || self.erro.is_some() { return; } f(&mut self.vista); self.detalhar(); self.avisar(self.vista.nome()); }
    fn meio(&self) -> (f64, f64) { (self.vista.vw / 2.0, self.vista.vh / 2.0) }
    /// Do ponto da janela para o ponto do lugar da foto.
    fn dentro(&self, x: f32, y: f32) -> (f64, f64) { let l = self.lugar(); ((x - l.x) as f64, (y - l.y) as f64) }
    pub fn fazer(&mut self, q: Acao) {
        let c = self.caminho().cloned();
        let (mx, my) = self.meio();
        match q {
            Acao::Barra | Acao::Tocador | Acao::Tempo | Acao::Volume => {}
            Acao::Abrir => self.depois.push(Depois::Abrir),
            Acao::Anterior => self.andar(-1), Acao::Proxima => self.andar(1), Acao::Fita(i) => self.ir(i),
            Acao::Menos => self.zoom(|v| v.vezes(0.8, mx, my)), Acao::Mais => self.zoom(|v| v.vezes(1.25, mx, my)),
            Acao::Zoom => self.zoom(|v| v.trocar(mx, my)), Acao::Caber => self.zoom(|v| v.ajustar()),
            Acao::Esq | Acao::Dir => if self.na_tela.is_some() { self.vista.girar(if q == Acao::Dir { 90 } else { -90 }); self.detalhar(); self.redesenhar(); },
            Acao::Cheia => self.depois.push(Depois::Cheia),
            Acao::Copiar => if let Some(c) = c.filter(|_| self.erro.is_none()) { self.depois.push(Depois::Copiar(c, self.filme.is_some())); },
            Acao::Pasta => self.depois.extend(c.map(Depois::Pasta)), Acao::Propriedades => self.depois.extend(c.map(Depois::Propriedades)),
            Acao::Apagar => if let Some(c) = c { if self.tocando { self.tocar(false); } self.folha = Some(Folha::Apagar(c)); },
            Acao::Opcoes => self.depois.push(Depois::Menu),
            Acao::Tocar => self.tocar(!self.tocando),
            Acao::Mudo => if self.filme.is_some() { self.mudo = !self.mudo; self.som(); },
            Acao::Padrao => { self.esperando = true; self.depois.push(Depois::Padrao); }
            Acao::NaoPergunte => { self.pergunta = false; self.aj.sem_pergunta = true; self.aj.guardar(); }
            Acao::Dispensar => self.pergunta = false,
            Acao::Nao => self.folha = None,
            Acao::Sim => if let Some(Folha::Apagar(c)) = self.folha.take() { self.depois.push(Depois::Apagar(c)); },
            Acao::Minimizar => self.depois.push(Depois::Minimizar), Acao::Maximizar => self.depois.push(if self.cheia { Depois::Cheia } else { Depois::Maximizar }), Acao::Fechar => self.depois.push(Depois::Fechar),
        }
        self.redesenhar();
    }
    fn trocar_fita(&mut self) { self.aj.fita = !self.aj.fita; self.aj.guardar(); self.acertar(); self.pedir_minis(); self.redesenhar(); }
    fn vestir(&mut self) {
        self.claro = self.aj.claro();
        self.t = tema(self.claro);
        let escuro = windows::core::BOOL::from(!self.claro);
        unsafe { let _ = DwmSetWindowAttribute(self.alca(), DWMWA_USE_IMMERSIVE_DARK_MODE, &escuro as *const _ as *const _, 4); }
        self.redesenhar();
    }
    fn tecla(&mut self, t: VIRTUAL_KEY, ctrl: bool, alt: bool) -> bool {
        if self.folha.is_some() { match t { VK_ESCAPE => self.fazer(Acao::Nao), VK_RETURN => self.fazer(Acao::Sim), _ => {} } return true; }
        self.dica = None;
        let (mx, my) = self.meio();
        match t {
            VK_LEFT | VK_PRIOR | VK_BROWSER_BACK => self.andar(-1), VK_RIGHT | VK_NEXT | VK_BROWSER_FORWARD => self.andar(1),
            VK_HOME => self.ir(0), VK_END => self.ir(usize::MAX),
            VK_ADD | VK_OEM_PLUS => self.fazer(Acao::Mais), VK_SUBTRACT | VK_OEM_MINUS => self.fazer(Acao::Menos),
            VK_0 | VK_NUMPAD0 if ctrl => self.fazer(Acao::Caber), VK_1 | VK_NUMPAD1 if ctrl => self.zoom(|v| v.para(1.0, mx, my)),
            VK_OEM_PERIOD if ctrl => self.fazer(Acao::Dir), VK_OEM_COMMA if ctrl => self.fazer(Acao::Esq),
            VK_DELETE => self.fazer(Acao::Apagar), VK_O if ctrl => self.fazer(Acao::Abrir), VK_C if ctrl => self.fazer(Acao::Copiar), VK_RETURN if alt => self.fazer(Acao::Propriedades),
            VK_SPACE if self.filme.is_some() => self.fazer(Acao::Tocar), VK_M if self.filme.is_some() && !ctrl => self.fazer(Acao::Mudo),
            VK_J | VK_L if self.filme.is_some() => { self.pular_para(self.onde + if t == VK_J { -5.0 } else { 5.0 }); self.avisar(relogio(self.onde)); }
            VK_UP | VK_DOWN if self.filme.is_some() => self.volume(self.aj.volume as i32 + if t == VK_UP { 5 } else { -5 }, true),
            VK_T if !ctrl && !alt => self.trocar_fita(),
            VK_F1 => { self.folha = Some(Folha::Atalhos); self.redesenhar(); }
            VK_F11 => self.fazer(Acao::Cheia), VK_ESCAPE if self.cheia => self.fazer(Acao::Cheia),
            _ => return false,
        }
        true
    }
    fn achar(&self, x: f32, y: f32) -> Option<Acao> { self.alvos.iter().rev().find(|a| a.0.tem(x, y)).map(|a| a.1) }
    fn no_trilho_ir(&mut self, q: Acao, x: f32) { if let Some(p) = self.no_trilho(q, x) { if q == Acao::Tempo { self.pular_para(p as f64 * self.dura); } else { self.volume((p * 100.0).round() as i32, false); } } }
    fn pintar(&mut self) {
        let Some(p) = self.placa.take() else { return };
        let r = p.pintar(self.k, self.fundo(), |d| self.desenhar(d));
        self.placa = Some(p);
        if r.is_err() { self.refazer(); }
    }
    fn fundo(&self) -> Tinta { tinta(if self.claro { 0xFFFFFFFF } else { 0xFF1E1E20 }) }
    /// A placa de video reiniciou: tudo o que estava nela se perdeu.
    fn refazer(&mut self) {
        (self.placa, self.filme) = (None, None);
        self.retratos.clear(); self.minis.clear();
        unsafe {
            let mut r = RECT::default();
            let _ = GetClientRect(self.alca(), &mut r);
            self.placa = Placa::nova(self.alca(), r.right as u32, r.bottom as u32, false).ok();
        }
        if self.placa.is_some() { self.mostrar(); } else { self.marcar(ANIMA, 1000); }
    }
}

// ---- A janela ----

unsafe fn da<'a>(h: HWND) -> Option<&'a mut Estado> { unsafe { (GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Estado).as_mut() } }
/// Uma janela nova, com o seu laco de mensagens. `fora`: longe da tela, para os testes.
pub fn abrir(caminho: Option<String>, fora: bool) -> Result<()> {
    unsafe {
        let eu = GetModuleHandleW(None)?;
        let teste = TESTE.load(SeqCst);
        let classe = if teste { w!("MacView.Teste") } else { w!("MacView") };
        let icone = LoadIconW(Some(eu.into()), PCWSTR(4 as *const u16)).unwrap_or_default();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icone, hIconSm: icone, lpszClassName: classe, ..Default::default() });
        let mut e = Box::new(Estado::novo(Ajustes::abrir()));
        e.pergunta = !teste && !e.aj.sem_pergunta && !super::padrao::e_o_padrao();
        let h = CreateWindowExW(WS_EX_ACCEPTFILES, classe, w!("MacView"), WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, None, None, Some(eu.into()), None)?;
        e.h = h.0 as isize;
        crate::tela::sem_borda(h);
        SetWindowLongPtrW(h, GWLP_USERDATA, Box::into_raw(e) as isize);
        let quantas = { let mut j = JANELAS.lock().unwrap(); j.push(h.0 as isize); j.len() as i32 - 1 };
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let (k, t) = (dx as f32 / 96.0, i.rcWork);
        let (w, a) = (((1100.0 * k) as i32).min(t.right - t.left - 24), ((740.0 * k) as i32).min(t.bottom - t.top - 24));
        // Uma sobre a outra, cada nova um pouco para baixo.
        let desce = quantas % 6 * (28.0 * k) as i32;
        let (x, y) = if fora { (-20000, -20000) } else { ((t.left + (t.right - t.left - w) / 2 + desce).min(t.right - w), (t.top + (t.bottom - t.top - a) / 2 + desce).min(t.bottom - a)) };
        let _ = SetWindowPos(h, None, x, y, w, a, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let placa = Placa::nova(h, r.right as u32, r.bottom as u32, false);
        let pronta = placa.is_ok();
        if let Some(e) = da(h) {
            e.placa = placa.ok();
            e.leitor = Some(Leitor::novo(e.h, CHEGOU));
            e.vestir();
            medir(e, r.right, r.bottom);
            if let Some(c) = &caminho { e.abrir(c); }
        }
        if !pronta { let _ = DestroyWindow(h); return Ok(()); }
        let _ = ShowWindow(h, if fora { SW_SHOWNOACTIVATE } else { SW_SHOW });
        if !fora { crate::files::alheias::na_frente(h.0 as isize); }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        Ok(())
    }
}
unsafe fn medir(e: &mut Estado, w: i32, a: i32) {
    unsafe { e.k = GetDpiForWindow(e.alca()) as f32 / 96.0; }
    (e.w, e.a) = (w as f32 / e.k, a as f32 / e.k);
    if e.placa.as_ref().is_some_and(|p| p.medir(w as u32, a as u32).is_err()) { e.refazer(); }
    e.acertar();
    e.pedir_minis();
}
unsafe fn cumprir(h: HWND) {
    unsafe {
        while let Some(d) = da(h).and_then(|e| if e.depois.is_empty() { None } else { Some(e.depois.remove(0)) }) {
            match d {
                Depois::Abrir => { let atual = da(h).and_then(|e| e.caminho().cloned()); if let (Some(c), Some(e)) = (perguntar_arquivo(h, atual), da(h)) { e.abrir(&c); } }
                Depois::AbrirCom(c) => crate::casco::abrir_com(&c),
                Depois::Copiar(c, so_arquivo) => {
                    let dados = da(h).and_then(|e| e.leitor.as_ref().and_then(|l| if so_arquivo { None } else { l.dados(&c).ok() }));
                    let j = h.0 as isize;
                    crate::casa::linha("view", move || {
                        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                        let foto = dados.and_then(|d| arquivos::decodificar(&d, (0, 0)).ok());
                        let r = (so_arquivo || foto.is_some()) && copiar(j, &c, foto);
                        let _ = PostMessageW(Some(HWND(j as *mut _)), COPIOU, WPARAM(r as usize), LPARAM(so_arquivo as isize));
                    });
                }
                Depois::Pasta(c) if crate::sozinho::so() => crate::casa::pasta_de_dentro(&c),
                Depois::Pasta(c) => { let _ = std::process::Command::new("explorer.exe").arg("/select,").arg(&c).spawn(); }
                Depois::Propriedades(c) => crate::info::abrir(vec![c]),
                Depois::Apagar(c) => {
                    // O tocador segura o arquivo aberto.
                    if let Some(e) = da(h) { e.fechar_filme(); }
                    let j = crate::andamento::comecar(crate::obra::Obra::Lixeira, vec![c.clone()], false);
                    if j != 0 { crate::andamento::esperar(j); }
                    if let Some(e) = da(h) { if std::path::Path::new(&c).exists() { e.avisar("O arquivo continua aqui"); if video(&c) { e.mostrar(); } } else { e.tirar(&c); } }
                }
                Depois::Menu => menu_dela(h),
                Depois::Padrao => { let ok = super::padrao::escolher(); if let Some(e) = da(h).filter(|_| !ok) { e.avisar("Não deu para registrar o MacView"); } }
                Depois::Cheia => tela_inteira(h),
                Depois::Minimizar => { let _ = ShowWindow(h, SW_MINIMIZE); }
                Depois::Maximizar => { let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }
                Depois::Fechar => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); }
            }
        }
    }
}
unsafe fn tela_inteira(h: HWND) {
    unsafe {
        let Some(e) = da(h) else { return };
        e.cheia = !e.cheia;
        let sim = e.cheia;
        if sim {
            e.antes = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(h, &mut e.antes);
            let _ = GetCursorPos(&mut e.rato);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
            let r = i.rcMonitor;
            SetWindowLongPtrW(h, GWL_STYLE, (WS_POPUP | WS_VISIBLE).0 as isize);
            let _ = SetWindowPos(h, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED);
        } else {
            let antes = e.antes;
            SetWindowLongPtrW(h, GWL_STYLE, (WS_OVERLAPPEDWINDOW | WS_VISIBLE).0 as isize);
            let _ = SetWindowPlacement(h, &antes);
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER);
        }
        if let Some(e) = da(h) { e.acertar(); e.desmarcar(QUIETO); e.barras.agora = if sim { 0.0 } else { 1.0 }; e.aquietar(sim); if sim && e.filme.is_none() { e.sumir(); } e.redesenhar(); }
    }
}
unsafe fn perguntar_arquivo(h: HWND, atual: Option<String>) -> Option<String> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let junta = |v: &[&str]| largo(&v.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";"));
        let (f, v) = (junta(&arquivos::FOTOS), junta(&arquivos::VIDEOS));
        let tudo = largo(&format!("{};{}", crate::ajustes::de_largo(&f), crate::ajustes::de_largo(&v)));
        let _ = d.SetFileTypes(&[(w!("Imagens e vídeos"), PCWSTR(tudo.as_ptr())), (w!("Imagens"), PCWSTR(f.as_ptr())), (w!("Vídeos"), PCWSTR(v.as_ptr())), (w!("Todos os arquivos"), w!("*.*"))].map(|(n, s)| COMDLG_FILTERSPEC { pszName: n, pszSpec: s }));
        if let Some(p) = atual.as_ref().and_then(|c| std::path::Path::new(c).parent()).and_then(|p| crate::casco::item(&p.display().to_string()).ok()) { let _ = d.SetFolder(&p); }
        d.Show(Some(h)).ok()?;
        let n = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = n.to_string().ok();
        CoTaskMemFree(Some(n.0 as *const _));
        s
    }
}
/// O arquivo, para colar numa pasta, e a imagem, para colar num texto.
fn copiar(h: isize, c: &str, foto: Option<arquivos::Foto>) -> bool {
    unsafe {
        let entregar = |formato: u32, b: &[u8]| -> bool {
            let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return false };
            let p = GlobalLock(g) as *mut u8;
            if p.is_null() { let _ = GlobalFree(Some(g)); return false; }
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            let _ = GlobalUnlock(g);
            // Aceito, passa a ser do Windows.
            SetClipboardData(formato, Some(HANDLE(g.0))).is_ok() || { let _ = GlobalFree(Some(g)); false }
        };
        // Outro programa pode estar com ela aberta neste instante.
        if !(0..10).any(|i| { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(30)); } OpenClipboard(Some(HWND(h as *mut _))).is_ok() }) { return false; }
        let _ = EmptyClipboard();
        // CF_HDROP: um DROPFILES de nomes largos, com dois zeros no fim.
        let mut b = vec![0u8; 20];
        (b[0], b[16]) = (20, 1);
        b.extend(c.encode_utf16().chain([0, 0]).flat_map(|c| c.to_le_bytes()));
        let mut ok = entregar(15, &b);
        if let Some(f) = foto {
            let linha = f.pw as usize * 4;
            let mut b = Vec::with_capacity(40 + f.pontos.len());
            for v in [40u32, f.pw, f.ph] { b.extend(v.to_le_bytes()); }
            b.extend([1, 0, 32, 0]); b.extend([0; 24]);
            // De baixo para cima e sobre branco: quem cola nao sabe de transparencia.
            for l in f.pontos.chunks_exact(linha).rev() { for p in l.chunks_exact(4) { let s = 255 - p[3]; b.extend([p[0].saturating_add(s), p[1].saturating_add(s), p[2].saturating_add(s), 255]); } }
            ok &= entregar(8, &b);
        }
        let _ = CloseClipboard();
        ok
    }
}
fn itens(e: &Estado) -> Vec<Item> {
    let (tem, foto, aj) = (e.atual.is_some(), e.na_tela.is_some() && e.erro.is_none(), e.aj);
    let i = |icone, texto: &str, ponta: &str, n: usize, vale: bool| Item { ponta: ponta.into(), inativo: !vale, ..item(icone, texto, false, Fazer::Escolha(n)) };
    vec![i(ic::FOTO, "Abrir arquivo…", "Ctrl+O", 1, true), i(ic::ABRIR, "Abrir com outro aplicativo…", "", 2, tem), risco(),
        i(ic::COPIAR, "Copiar", "Ctrl+C", 3, foto), i(ic::PASTA, "Mostrar na pasta", "", 4, tem), i(ic::INFO, "Propriedades", "Alt+Enter", 5, tem), i(ic::LIXO, "Excluir", "Del", 6, tem), risco(),
        i(ic::CHEIA, if e.cheia { "Sair da tela inteira" } else { "Tela inteira" }, "F11", 7, true), i(ic::FILME, if aj.fita { "Esconder miniaturas" } else { "Mostrar miniaturas" }, "T", 8, true),
        pai(ic::LUA, "Aparência", Rc::new(move || ["Igual ao Windows", "Clara", "Escura"].iter().enumerate().map(|(n, t)| item("", *t, aj.tema == n as u32, Fazer::Escolha(20 + n))).collect())), risco(),
        i(ic::CERTO, "Definir como aplicativo padrão…", "", 9, true), i(ic::TECLADO, "Atalhos do teclado", "F1", 10, true)]
}
unsafe fn menu_dela(h: HWND) {
    unsafe {
        let Some(v) = da(h).map(|e| itens(e)) else { return };
        let Fazer::Escolha(n) = menu::escolher(v) else { return };
        let Some(e) = da(h) else { return };
        match n {
            1 => e.fazer(Acao::Abrir), 2 => { let c = e.caminho().cloned(); e.depois.extend(c.map(Depois::AbrirCom)); }
            3 => e.fazer(Acao::Copiar), 4 => e.fazer(Acao::Pasta), 5 => e.fazer(Acao::Propriedades), 6 => e.fazer(Acao::Apagar), 7 => e.fazer(Acao::Cheia), 8 => e.trocar_fita(),
            9 => e.fazer(Acao::Padrao), 10 => { e.folha = Some(Folha::Atalhos); e.redesenhar(); }
            20..=22 => { e.aj.tema = n as u32 - 20; e.aj.guardar(); e.vestir(); }
            _ => {}
        }
    }
}

unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        // A janela toda e nossa: some a barra de titulo, ficam a sombra, os cantos e as bordas.
        if m == WM_NCCALCSIZE && w.0 != 0 {
            if da(h).is_some_and(|e| e.cheia) { return LRESULT(0); }
            let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
            let topo = p.rgrc[0].top;
            let r = DefWindowProcW(h, m, w, l);
            let dpi = GetDpiForWindow(h);
            p.rgrc[0].top = topo + if IsZoomed(h).as_bool() { GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) } else { 0 };
            return r;
        }
        let r = tratar(h, m, w, l);
        cumprir(h);
        r.unwrap_or_else(|| DefWindowProcW(h, m, w, l))
    }
}
/// None deixa a mensagem para o Windows, ja sem o estado emprestado.
unsafe fn tratar(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    unsafe {
        let e = da(h)?;
        let (px, py) = ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32);
        let (x, y) = (px as f32 / e.k, py as f32 / e.k);
        let na_tela = |e: &Estado| { let mut p = POINT { x: px, y: py }; let _ = ScreenToClient(h, &mut p); (p.x as f32 / e.k, p.y as f32 / e.k) };
        match m {
            WM_PAINT => { let _ = ValidateRect(Some(h), None); e.pintar(); }
            WM_ERASEBKGND => return Some(LRESULT(1)),
            CHEGOU => { let c = *Box::from_raw(l.0 as *mut Chegou); e.chegou(c); }
            FILME => { let r = *Box::from_raw(l.0 as *mut Recado); e.recado(w.0, r); }
            RELER => {
                let antes = std::mem::replace(&mut e.aj, super::ajustes::Ajustes::abrir());
                if e.aj.tema != antes.tema { e.vestir(); }
                if e.aj.fita != antes.fita { e.acertar(); e.pedir_minis(); }
                e.som();
            }
            COPIOU => e.avisar(match (w.0, l.0) { (0, _) => "Não foi possível copiar", (_, 1) => "Vídeo copiado", _ => "Copiado" }),
            WM_TIMER => if e.placa.is_none() { e.desmarcar(ANIMA); e.refazer(); } else { e.relogio(w.0) },
            WM_SIZE => {
                e.maxima = w.0 == SIZE_MAXIMIZED as usize;
                if w.0 != SIZE_MINIMIZED as usize { medir(e, px & 0xFFFF, py & 0xFFFF); e.pintar(); }
            }
            WM_DPICHANGED => { let r = *(l.0 as *const RECT); if !e.cheia { e.k = (w.0 & 0xFFFF) as f32 / 96.0; let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); } }
            WM_GETMINMAXINFO => { let i = &mut *(l.0 as *mut MINMAXINFO); let k = GetDpiForWindow(h) as f32 / 96.0; i.ptMinTrackSize = POINT { x: (640.0 * k) as i32, y: (400.0 * k) as i32 }; }
            WM_SETTINGCHANGE => { e.vestir(); return None; }
            WM_ACTIVATE => {
                if w.0 & 0xFFFF != 0 && e.esperando && super::padrao::e_o_padrao() { (e.esperando, e.pergunta) = (false, false); e.avisar("Pronto! Agora as fotos abrem aqui"); }
                return None;
            }
            WM_DROPFILES => {
                let d = HDROP(w.0 as *mut _);
                let mut b = vec![0u16; DragQueryFileW(d, 0, None) as usize + 1];
                DragQueryFileW(d, 0, Some(&mut b));
                DragFinish(d);
                e.abrir(&crate::ajustes::de_largo(&b));
                let _ = SetForegroundWindow(h);
            }
            WM_NCHITTEST => {
                if e.cheia { return Some(LRESULT(HTCLIENT as isize)); }
                let r = DefWindowProcW(h, m, w, l);
                if r.0 != HTCLIENT as isize { return Some(r); }
                let (x, y) = na_tela(e);
                if e.folha.is_some() { return Some(LRESULT(HTCLIENT as isize)); }
                if !IsZoomed(h).as_bool() && y < 5.0 { return Some(LRESULT(HTTOP as isize)); }
                // O Windows precisa saber qual e o de maximizar, para oferecer as divisoes da tela.
                let q = e.achar(x, y);
                return Some(LRESULT(if q == Some(Acao::Maximizar) { HTMAXBUTTON } else if y < TOPO && q == Some(Acao::Barra) { HTCAPTION } else { HTCLIENT } as isize));
            }
            WM_NCMOUSEMOVE => {
                let q = (w.0 as u32 == HTMAXBUTTON).then_some(Acao::Maximizar);
                if q != e.sobre { e.sobre = q; e.dica = None; e.redesenhar(); }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 });
                return None;
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if w.0 as u32 == HTMAXBUTTON => {}
            WM_NCLBUTTONUP if w.0 as u32 == HTMAXBUTTON => e.fazer(Acao::Maximizar),
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => { e.sobre = None; e.dica = None; e.desmarcar(DICA); if m == WM_MOUSELEAVE { e.sumir(); } e.redesenhar(); }
            WM_SETCURSOR if l.0 as u32 & 0xFFFF == HTCLIENT => {
                let livre = e.sobre.is_none() && e.folha.is_none();
                let c = if e.cheia && e.barras.alvo == 0.0 { None } else { Some(if matches!(e.arrasto, Some(Arrasto::Foto { .. })) { IDC_SIZEALL } else if livre && e.na_tela.is_some() && e.vista.maior_que_o_lugar() { IDC_HAND } else { IDC_ARROW }) };
                SetCursor(c.and_then(|c| LoadCursorW(None, c).ok()));
                return Some(LRESULT(1));
            }
            WM_MOUSEMOVE => {
                match e.arrasto {
                    Some(Arrasto::Foto { mx, my, x: ax, y: ay }) => { let p = e.dentro(x, y); (e.vista.x, e.vista.y) = (ax + p.0 - mx, ay + p.1 - my); e.vista.prender(); e.redesenhar(); return Some(LRESULT(0)); }
                    Some(Arrasto::Trilho(q)) => { e.no_trilho_ir(q, x); return Some(LRESULT(0)); }
                    None => {}
                }
                // O Windows tambem avisa quando so a janela mudou, com o mouse parado.
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let andou = (p.x - e.rato.x).abs() + (p.y - e.rato.y).abs() > 3;
                if e.cheia && andou { e.rato = p; if e.barras.alvo == 0.0 { e.aquietar(false); } e.marcar(QUIETO, 2000); }
                let q = e.achar(x, y);
                if q != e.sobre { e.sobre = q; e.dica = None; if q.is_some_and(|q| super::desenho::dica(q, e).is_some()) { e.marcar(DICA, 600); } else { e.desmarcar(DICA); } e.redesenhar(); }
                if (andou || !e.cheia) && e.lugar().tem(x, y) && !matches!(q, Some(Acao::Barra | Acao::Fita(_))) && e.folha.is_none() { e.aparecer(); }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                e.dica = None;
                match e.achar(x, y) {
                    Some(q @ (Acao::Tempo | Acao::Volume)) => { e.arrasto = Some(Arrasto::Trilho(q)); SetCapture(h); e.no_trilho_ir(q, x); }
                    Some(q) => e.fazer(q),
                    None if e.na_tela.is_none() || e.erro.is_some() => {}
                    None => {
                        let (mx, my) = e.dentro(x, y);
                        if m == WM_LBUTTONDBLCLK {
                            e.apertou = None;
                            // O primeiro clique pausou: desfaz.
                            if e.filme.is_some() { e.fazer(Acao::Tocar); e.fazer(Acao::Cheia); } else { e.zoom(|v| v.trocar(mx, my)); }
                        } else {
                            e.apertou = e.filme.is_some().then_some((mx, my));
                            if e.vista.maior_que_o_lugar() { e.arrasto = Some(Arrasto::Foto { mx, my, x: e.vista.x, y: e.vista.y }); }
                            SetCapture(h);
                        }
                    }
                }
            }
            WM_LBUTTONUP => {
                let (mx, my) = e.dentro(x, y);
                let clique = e.apertou.take().is_some_and(|p| (p.0 - mx).hypot(p.1 - my) < 4.0);
                if matches!(e.arrasto.take(), Some(Arrasto::Trilho(Acao::Volume))) { e.aj.guardar(); }
                if clique { e.fazer(Acao::Tocar); }
                let _ = ReleaseCapture();
            }
            WM_CAPTURECHANGED => { e.arrasto = None; e.apertou = None; }
            WM_RBUTTONUP => if e.folha.is_none() { e.fazer(Acao::Opcoes); },
            WM_XBUTTONDOWN => { e.andar(if w.0 >> 16 == 1 { -1 } else { 1 }); return Some(LRESULT(1)); }
            WM_MOUSEWHEEL => if e.folha.is_none() {
                let ((x, y), voltas) = (na_tela(e), (w.0 >> 16) as i16 as f64 / 120.0);
                let na_fita = e.tem_fita() && !(e.cheia && e.barras.alvo == 0.0) && y >= e.a - super::desenho::FITA;
                if na_fita { let i = e.atual.unwrap_or(0) as isize - voltas.signum() as isize; e.ir(i.max(0) as usize); }
                else { let (mx, my) = e.dentro(x, y); e.zoom(|v| v.vezes(1.2f64.powf(voltas), mx, my)); }
            },
            WM_KEYDOWN | WM_SYSKEYDOWN => return e.tecla(VIRTUAL_KEY(w.0 as u16), GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_MENU.0 as i32) < 0).then_some(LRESULT(0)),
            // Alt+Enter nao precisa do aviso sonoro.
            WM_SYSCHAR if w.0 == 13 => {}
            WM_DESTROY => {
                e.fechar_filme();
                let p = e as *mut Estado;
                SetWindowLongPtrW(h, GWLP_USERDATA, 0);
                drop(Box::from_raw(p));
                JANELAS.lock().unwrap().retain(|j| *j != h.0 as isize);
                PostQuitMessage(0);
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

/// O desenho em imagens, sem janela: --foto-view destino tema arquivo [caso]...
pub fn fotos(destino: &str, claro: bool, caminho: &str, casos: &[&str]) -> Result<()> {
    for caso in casos {
        let mut e = Estado::novo(Ajustes { tema: if claro { 1 } else { 2 }, fita: true, volume: 80, sem_pergunta: true });
        e.avulsa = Some(Tela::nova(false)?);
        e.k = 1.25;
        if *caso == "estreita" { (e.w, e.a) = (640.0, 460.0); }
        if *caso != "vazia" {
            (e.arquivos, e.atual) = arquivos::listar(caminho);
            for c in e.arquivos.clone() {
                let ver = |lim| std::fs::read(&c).ok().and_then(|b| arquivos::decodificar(&b, lim).ok());
                let mini = if video(&c) { crate::casco::so_miniatura(&c, 160) } else { ver((160, 160)).map(|f| (f.pw, f.ph, f.pontos)) };
                e.minis.insert(c.clone(), mini.and_then(|f| e.imagem(f.0, f.1, &f.2)));
                if e.caminho() == Some(&c) { match ver((2560, 1440)) { Some(f) => { if let Some(imagem) = e.imagem(f.pw, f.ph, &f.pontos) { e.retratos.insert(c.clone(), Retrato { imagem, w: f.w, h: f.h, pw: f.pw, cheia: f.cheia }); e.por_na_tela(&c); } } None => e.erro = Some("O arquivo está danificado ou incompleto.".into()) } }
            }
        }
        match *caso { "zoom" => e.zoom(|v| v.para(1.0, 300.0, 200.0)), "giro" => e.vista.girar(90), "apagar" => e.folha = e.caminho().cloned().map(Folha::Apagar), "atalhos" => e.folha = Some(Folha::Atalhos), "padrao" => e.pergunta = true, "cheia" => { e.cheia = true; e.acertar(); } "dica" => e.dica = Some(Acao::Dir), _ => {} }
        if *caso == "controles" { e.controles = Forca { agora: 1.0, alvo: 1.0 }; e.sobre = Some(Acao::Proxima); }
        e.contar();
        let (w, h) = ((e.w * e.k) as i32, (e.a * e.k) as i32);
        let d = e.avulsa.take().unwrap();
        foto_bmp(&format!("{destino}/{caso}{}.bmp", if claro { "-claro" } else { "" }), w, h, |dc, w, h| { let (k, f) = (e.k, e.fundo()); let _ = d.pintar(dc, w, h, k, f, || e.desenhar(&d)); let _ = d.pintar(dc, w, h, k, f, || e.desenhar(&d)); })?;
        if *caso == "menu" { menu::foto(&format!("{destino}/menu-lista.bmp"), &Tela::nova(true)?, &itens(&e), claro)?; }
    }
    Ok(())
}
