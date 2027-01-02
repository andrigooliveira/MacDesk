//! A area de trabalho: uma janela por monitor, atras de todas as outras e por cima da do Windows.
//! Nada do Windows e escondido nem mudado: se este programa sair ou cair, a area dele reaparece na hora.
use crate::idioma::{tr, trf};
use crate::ajustes::{self, Ajustes, Guardado, TAMANHOS, TESTE, largo, tema_claro};
use crate::casco::{Cru, Nativo, self, Chegada};
use crate::grade::{self, Lugar, Malha};
use crate::itens::{self, Coisa, Item, LIXEIRA, Ordem, Tipo};
use crate::menu::{self, item, limpar, pai, risco};
use std::rc::Rc;
use crate::papel::{self, Escolha, Monitor, Papel};
use crate::solto::Solto;
use crate::tela::*;
use crate::telas;
use crate::ajustar;
use crate::andamento;
use crate::obra::Obra;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};
use windows_numerics::Matrix3x2;

const PEDIDO: u32 = WM_APP + 1; const IMAGEM: u32 = WM_APP + 2; const MUDOU: u32 = WM_APP + 3; const LIXO: u32 = WM_APP + 4; const NOMEAR: u32 = WM_APP + 5; const DESCEU: u32 = WM_APP + 6;
const RELER: usize = 1; const REFAZER: usize = 2; const ANDAR: usize = 3; const PAPEL: usize = 4; const DESCER: usize = 5; const FRENTE: usize = 6; const AQUECER: usize = 7; const RODAR: usize = 8;
const FAIXA: usize = 256;
const BRANCO: Tinta = tinta(0xFFFFFFFF);
const MARGEM: f32 = 12.0;
const LINHA: f32 = 16.0;
const LETRA: f32 = 12.5;
const VOLTA: f32 = 0.22;

pub const PASTA: &str = "H|M4,4.2H9.3A2,2 0 0 1 10.8,4.9L12.2,6.4H20A2,2 0 0 1 22,8.4V11H2V6.2A2,2 0 0 1 4,4.2Z;F|M3.4,8.2H20.6A1.4,1.4 0 0 1 22,9.6V17.8A2.2,2.2 0 0 1 19.8,20H4.2A2.2,2.2 0 0 1 2,17.8V9.6A1.4,1.4 0 0 1 3.4,8.2Z";
pub const LIXO_VAZIO: &str = "N|M5,7H19L17.8,20A2.2,2.2 0 0 1 15.6,22H8.4A2.2,2.2 0 0 1 6.2,20Z;M|M9,2.5H15A1,1 0 0 1 16,3.5V4.5H20A1,1 0 0 1 21,5.5V7H3V5.5A1,1 0 0 1 4,4.5H8V3.5A1,1 0 0 1 9,2.5Z;M~1.5|M10,11V18M14,11V18";
/// Com papeis de fora e sem a tampa.
pub const LIXO_CHEIO: &str = "S|M7,8L8.6,2.6L14,4.2L13,8Z;Y|M12,8L14.6,3.4L18.4,5.6L17,8Z;N|M5,7H19L17.8,20A2.2,2.2 0 0 1 15.6,22H8.4A2.2,2.2 0 0 1 6.2,20Z;M|M4,6.4H20A1,1 0 0 1 21,7.4V8.6H3V7.4A1,1 0 0 1 4,6.4Z;M~1.5|M10,12V18M14,12V18";
const ABRIR: &str = "S|M4.5,5H16.5A2.5,2.5 0 0 1 19,7.5V19.5A2.5,2.5 0 0 1 16.5,22H4.5A2.5,2.5 0 0 1 2,19.5V7.5A2.5,2.5 0 0 1 4.5,5Z;O~2.8|M9.5,14.5L20.3,3.7M13.2,3.4H20.6V10.8";
pub const PROGRAMAS: &str = "B|M4.5,3H9.5A1.5,1.5 0 0 1 11,4.5V9.5A1.5,1.5 0 0 1 9.5,11H4.5A1.5,1.5 0 0 1 3,9.5V4.5A1.5,1.5 0 0 1 4.5,3Z;P|M17.2,2.4L21.6,6.8L17.2,11.2L12.8,6.8Z;G|M4.5,13H9.5A1.5,1.5 0 0 1 11,14.5V19.5A1.5,1.5 0 0 1 9.5,21H4.5A1.5,1.5 0 0 1 3,19.5V14.5A1.5,1.5 0 0 1 4.5,13Z;O|M14.5,13H19.5A1.5,1.5 0 0 1 21,14.5V19.5A1.5,1.5 0 0 1 19.5,21H14.5A1.5,1.5 0 0 1 13,19.5V14.5A1.5,1.5 0 0 1 14.5,13Z";
pub const CORTAR: &str = "T~2.9|M7,2.4V15A2,2 0 0 0 9,17H21.6;D~2.9|M2.4,7H15A2,2 0 0 1 17,9V21.6";
const TAREFAS: &str = "B|M3,5 A2,2 0 0 1 5,3 H19 A2,2 0 0 1 21,5 V19 A2,2 0 0 1 19,21 H5 A2,2 0 0 1 3,19 Z;W~1.9|M5.5,12.5 H8.5 L10.5,7.5 L13.5,16.5 L15.5,12.5 H18.5";
pub const COPIAR: &str = "D|M5.6,2H13A2.6,2.6 0 0 1 15.6,4.6V13.8A2.6,2.6 0 0 1 13,16.4H5.6A2.6,2.6 0 0 1 3,13.8V4.6A2.6,2.6 0 0 1 5.6,2Z;S|M10.6,6.6H18.4A2.6,2.6 0 0 1 21,9.2V19.4A2.6,2.6 0 0 1 18.4,22H10.6A2.6,2.6 0 0 1 8,19.4V9.2A2.6,2.6 0 0 1 10.6,6.6Z;D~1.6|M11.4,11.4H17.6M11.4,14.6H17.6M11.4,17.8H15";
const TEXTO: &str = "P|M7.5,2.5H16.5A5,5 0 0 1 21.5,7.5V16.5A5,5 0 0 1 16.5,21.5H7.5A5,5 0 0 1 2.5,16.5V7.5A5,5 0 0 1 7.5,2.5Z;W~2.4|M7.4,8.8V7.4H16.6V8.8M12,7.4V16.6M10.2,16.6H13.8";
pub const LAPIS: &str = "O|M4,20L5.2,14.8L15.4,4.6L19.4,8.6L9.2,18.8Z;R|M16.4,3.6L17.8,2.2L21.8,6.2L20.4,7.6Z";
pub const INFO: &str = "B|M12,2A10,10 0 1 1 11.99,2Z;W|M12,6A1.5,1.5 0 1 1 11.99,6Z;W~2.4|M12,11.5V17";
pub const CAMADAS: &str = "D|M12,11.5L22,16.5L12,21.5L2,16.5Z;B|M12,7L22,12L12,17L2,12Z;S|M12,2.5L22,7.5L12,12.5L2,7.5Z";
const REGUAS: &str = "N~2.4|M3,7H21M3,17H21;B|M8,3.6A3.4,3.4 0 1 1 7.99,3.6Z;O|M16,13.6A3.4,3.4 0 1 1 15.99,13.6Z";
const MEDIDA: &str = "S|M5.5,2.5H18.5A3,3 0 0 1 21.5,5.5V18.5A3,3 0 0 1 18.5,21.5H5.5A3,3 0 0 1 2.5,18.5V5.5A3,3 0 0 1 5.5,2.5Z;D|M4.5,11.5H10.5A2,2 0 0 1 12.5,13.5V19.5H6.5A2,2 0 0 1 4.5,17.5Z;O~2|M13.2,10.8L18,6M14.2,5.8H18.2V9.8";
pub const FIGURA: &str = "S|M5,3H19A3,3 0 0 1 22,6V18A3,3 0 0 1 19,21H5A3,3 0 0 1 2,18V6A3,3 0 0 1 5,3Z;Y|M8,6.6A2.1,2.1 0 1 1 7.99,6.6Z;G|M2,17.2L7.6,12L16.5,21H5A3,3 0 0 1 2,18Z;D|M9.8,14.2L15.6,9L22,15V18A3,3 0 0 1 19,21H16.5Z";
pub const TELA: &str = "N|M9.5,16H14.5V20H17V22H7V20H9.5Z;D|M4,2.5H20A2,2 0 0 1 22,4.5V15.5A2,2 0 0 1 20,17.5H4A2,2 0 0 1 2,15.5V4.5A2,2 0 0 1 4,2.5Z;S|M4,4.5H20V15.5H4Z";
pub const ATALHO: &str = "S|M5,2.5H19A2.5,2.5 0 0 1 21.5,5V19A2.5,2.5 0 0 1 19,21.5H5A2.5,2.5 0 0 1 2.5,19V5A2.5,2.5 0 0 1 5,2.5Z;D|M9.5,7H17V14.5L14.4,11.9L8.4,17.9L6.1,15.6L12.1,9.6Z";
pub const FOLHA: &str = "W|M6,2H14L20,8V20A2,2 0 0 1 18,22H6A2,2 0 0 1 4,20V4A2,2 0 0 1 6,2Z;S|M14,2L20,8H15.5A1.5,1.5 0 0 1 14,6.5Z;G|M11,11H13V13.5H15.5V15.5H13V18H11V15.5H8.5V13.5H11Z";
pub const ENVIAR: &str = "B|M2,11.2L21,3.2C21.7,2.9 22.2,3.5 22,4.1L16.2,20.6C15.9,21.3 15.1,21.4 14.7,20.8L10.8,14.2Z;S|M22,3.6L10.8,14.2L2,11.2L21,3.2Z";
pub const GIRAR: &str = "G|M12,3A9,9 0 0 1 19.5,7L21.5,5V11.5H15L17.3,9.2A6,6 0 1 0 17.6,14.2L20.4,15.3A9,9 0 1 1 12,3Z";
const IMPRESSORA: &str = "W|M7,2.5H17V8H7Z;M|M4.5,7H19.5A2.5,2.5 0 0 1 22,9.5V16A1.5,1.5 0 0 1 20.5,17.5H3.5A1.5,1.5 0 0 1 2,16V9.5A2.5,2.5 0 0 1 4.5,7Z;W|M6.5,13H17.5V21.5H6.5Z;G|M18,9.4A1.2,1.2 0 1 1 17.99,9.4Z";
pub const JANELA: &str = "S|M4.5,3H19.5A2.5,2.5 0 0 1 22,5.5V18.5A2.5,2.5 0 0 1 19.5,21H4.5A2.5,2.5 0 0 1 2,18.5V5.5A2.5,2.5 0 0 1 4.5,3Z;D|M4.5,3H19.5A2.5,2.5 0 0 1 22,5.5V8.5H2V5.5A2.5,2.5 0 0 1 4.5,3Z";
pub const DESFAZER: &str = "O~2.8|M8.4,4.6L4,9L8.4,13.4M4.4,9H14.5A5,5 0 0 1 14.5,19H9";

static ESTADO: AtomicIsize = AtomicIsize::new(0);
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pedido { Ligar, Iniciar, Desligar, Executar, Configurar }

/// O que esta debaixo do mouse enquanto se arrasta: a chave e o caminho de um item, ou o fundo.
#[derive(Clone, PartialEq)]
pub enum Sobre { Fundo, Item(String, String) }
struct Visto { coisa: Coisa, chave: String, lugar: Lugar, de: Option<(f32, f32)>, linhas: Vec<String> }
struct Janela { h: isize, mon: Monitor, tela: Tela, papel: Papel, cols: i32, lins: i32, imagens: HashMap<String, (Option<ID2D1Bitmap>, bool)>, pedidas: RefCell<HashSet<String>> }
struct Laco { n: usize, de: (f32, f32), ate: (f32, f32), antes: HashSet<String> }
struct Aperto { chave: String, de: (i32, i32), so_este: bool }

pub struct Estado {
    h: isize, pub aj: Ajustes, pub pastas: Vec<String>, itens: Vec<Item>, vistos: Vec<Visto>, janelas: Vec<Janela>,
    sel: HashSet<String>, foco: Option<String>, pub realce: Option<String>, aberta: Option<Tipo>, laco: Option<Laco>, aperto: Option<Aperto>,
    /// Onde, na casa do icone, o mouse o segura.
    pega: (f32, f32), pub arrastando: bool,
    andando: Option<Instant>, pouso: Option<(Lugar, Instant)>,
    /// Pasta que acabou de ser criada: ganha o nome assim que aparecer.
    nascendo: Option<String>,
    ativa: bool, cheia: bool, oficina: Option<Sender<casco::Pedido>>,
    /// A caixa de renomear e de quem.
    caixa: isize, letra: isize, nomeando: Option<String>, digitado: (String, Option<Instant>), ensaio: Vec<RECT>, saindo: bool, subindo: bool, vestida: Option<Escolha>,
}
pub unsafe fn da<'a>() -> Option<&'a mut Estado> { unsafe { (ESTADO.load(SeqCst) as *mut Estado).as_mut() } }
fn alca(h: isize) -> HWND { HWND(h as *mut _) }
fn classes() -> (PCWSTR, PCWSTR) { if TESTE.load(SeqCst) { (w!("MacDesk.Teste"), w!("MacDesk.Area.Teste")) } else { (w!("MacDesk"), w!("MacDesk.Area")) } }
fn classe_de(h: HWND) -> String { let mut b = [0u16; 64]; let n = unsafe { GetClassNameW(h, &mut b) } as usize; String::from_utf16_lossy(&b[..n]) }
fn do_windows(h: HWND) -> bool { matches!(classe_de(h).as_str(), "Progman" | "WorkerW") }
fn tecla(v: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(v.0 as i32) < 0 } }
fn no_ponto(l: LPARAM) -> (i32, i32) { (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32) }

impl Janela {
    fn nova(h: isize, mon: Monitor, escolha: &Escolha, todos: RECT) -> windows::core::Result<Janela> {
        let tela = Tela::nova(true)?;
        let papel = papel::do_monitor(escolha, &mon, todos);
        Ok(Janela { h, mon, tela, papel, cols: 1, lins: 1, imagens: HashMap::new(), pedidas: RefCell::default() })
    }
    /// A parte livre de barras, em pontos do desenho, contada do canto da janela.
    fn livre(&self) -> Area { let (m, k) = (&self.mon, self.mon.k); area((m.livre.left - m.area.left) as f32 / k, (m.livre.top - m.area.top) as f32 / k, (m.livre.right - m.livre.left) as f32 / k, (m.livre.bottom - m.livre.top) as f32 / k) }
    fn dividir(&mut self, (cw, ch): (f32, f32)) { let l = self.livre(); self.cols = (((l.w - MARGEM * 2.0) / cw) as i32).max(1); self.lins = (((l.h - MARGEM * 2.0) / ch) as i32).max(1); }
    fn sujar(&self, a: Area) {
        if self.h == 0 { return; }
        let k = self.mon.k;
        let r = RECT { left: (a.x * k).floor() as i32 - 1, top: (a.y * k).floor() as i32 - 1, right: ((a.x + a.w) * k).ceil() as i32 + 1, bottom: ((a.y + a.h) * k).ceil() as i32 + 1 };
        unsafe { let _ = InvalidateRect(Some(alca(self.h)), Some(&r), false); }
    }
}

impl Estado {
    fn novo(aj: Ajustes, pastas: Vec<String>, ensaio: Vec<RECT>) -> Estado {
        Estado { h: 0, aj, pastas, itens: vec![], vistos: vec![], janelas: vec![], sel: HashSet::new(), foco: None, realce: None, aberta: None, laco: None, aperto: None, pega: (0.0, 0.0), arrastando: false, andando: None, pouso: None, nascendo: None,
            ativa: false, cheia: casco::lixeira_cheia(), oficina: None, caixa: 0, letra: 0, nomeando: None, digitado: (String::new(), None), ensaio, saindo: false, subindo: false, vestida: None }
    }
    /// Poe em cada monitor o papel escolhido, se mudou: ler a imagem de novo custa.
    fn vestir(&mut self) {
        let agora = Escolha::abrir().a_vista();
        // A imagem que nao abriu, num disco que ainda nao tinha acordado, merece outra vez.
        if self.vestida.as_ref() == Some(&agora) && self.janelas.iter().all(|j| j.papel.imagem.is_some() || agora.de(&j.mon.id).is_empty()) { return; }
        let t = todos(&self.janelas.iter().map(|j| j.mon.clone()).collect::<Vec<_>>());
        for j in &mut self.janelas { j.papel = papel::do_monitor(&agora, &j.mon, t); }
        self.vestida = Some(agora);
        self.sujar_tudo();
    }
    fn icone(&self) -> f32 { self.aj.tamanho as f32 }
    fn casa(&self) -> (f32, f32) { ((self.icone() + 44.0).max(104.0), self.icone() + 56.0) }
    /// A casa neste monitor: o que sobra da divisao se reparte, para as bordas ficarem iguais.
    fn casa_no(&self, mon: usize) -> (f32, f32) { let (j, c) = (&self.janelas[mon], self.casa()); let a = j.livre(); (((a.w - MARGEM * 2.0) / j.cols.max(1) as f32).max(c.0), ((a.h - MARGEM * 2.0) / j.lins.max(1) as f32).max(c.1)) }
    fn canto(&self, l: Lugar) -> (f32, f32) { let (a, (cw, ch)) = (self.janelas[l.mon].livre(), self.casa_no(l.mon)); (a.x + a.w - MARGEM - (l.col + 1) as f32 * cw, a.y + MARGEM + l.lin as f32 * ch) }
    /// Onde esta agora, ate no meio do caminho.
    fn onde(&self, v: &Visto) -> (f32, f32) {
        let fim = self.canto(v.lugar);
        let (Some(de), Some(t)) = (v.de, self.andando) else { return fim };
        let r = 1.0 - (t.elapsed().as_secs_f32() / VOLTA).min(1.0);
        (fim.0 + (de.0 - fim.0) * r * r * r, fim.1 + (de.1 - fim.1) * r * r * r)
    }
    fn quadro(&self, v: &Visto) -> Area { let ((x, y), (cw, ch)) = (self.onde(v), self.casa_no(v.lugar.mon)); area(x, y, cw, ch) }
    fn figura(&self, q: Area) -> Area { let s = self.icone(); area(q.x + (q.w - s) / 2.0, q.y + 6.0, s, s) }
    fn nome(&self, q: Area, v: &Visto) -> Area { let f = self.figura(q); area(q.x + 2.0, f.y + f.h + 7.0, q.w - 4.0, v.linhas.len() as f32 * LINHA) }
    fn janela_de(&self, h: isize) -> Option<usize> { self.janelas.iter().position(|j| j.h == h) }
    fn visto(&self, chave: &str) -> Option<&Visto> { self.vistos.iter().find(|v| v.chave == chave) }
    fn item(&self, chave: &str) -> Option<&Item> { self.itens.iter().find(|i| i.chave == chave) }
    fn achar(&self, n: usize, x: f32, y: f32) -> Option<&Visto> {
        self.vistos.iter().rev().filter(|v| v.lugar.mon == n).find(|v| { let q = self.quadro(v); self.figura(q).folga(5.0).tem(x, y) || self.nome(q, v).tem(x, y) })
    }
    fn sujar_este(&self, chave: &str) { if let Some(v) = self.visto(chave) { self.janelas[v.lugar.mon].sujar(self.quadro(v)); } }
    fn sujar_tudo(&self) { for j in &self.janelas { if j.h != 0 { unsafe { let _ = InvalidateRect(Some(alca(j.h)), None, false); } } } }

    // ---- O que aparece e onde ----

    pub fn reler(&mut self) {
        self.itens = itens::ler(&self.pastas);
        itens::ordenar(&mut self.itens, self.aj.ordem);
        self.sel.retain(|k| self.itens.iter().any(|i| i.chave == *k));
        // Imagens de quem saiu ou mudou nao voltam a ser usadas.
        let vivas: HashSet<String> = self.itens.iter().map(|i| format!("{}|{}|", i.chave, i.quando)).collect();
        for j in &mut self.janelas { j.imagens.retain(|k, _| k.rfind('|').is_some_and(|p| vivas.contains(&k[..=p]))); }
        self.dispor(true);
        if let Some(c) = self.nascendo.take() { if self.item(&c).is_some() { self.escolher([c.clone()].into(), Some(c)); self.nomear(); } else { self.nascendo = Some(c); } }
    }
    /// Uma barra abriu, fechou ou mudou de tamanho: a grade inteira anda.
    fn livres(&mut self, v: Vec<Monitor>) {
        for (m, j) in v.into_iter().zip(&mut self.janelas) { j.mon = m; }
        self.dispor(false);
        // O lugar antigo ja nao se sabe: a medida mudou junto.
        self.sujar_tudo();
    }
    fn malhas(&self) -> Vec<Malha> { self.janelas.iter().map(|j| Malha { id: j.mon.id.clone(), cols: j.cols, lins: j.lins, principal: j.mon.principal }).collect() }
    /// O widget do MacTV: icone novo nao nasce embaixo dele.
    fn widget(&self) -> Option<RECT> {
        if TESTE.load(SeqCst) { return None; }
        crate::tv::janela::no_lugar()
    }
    fn dispor(&mut self, anda: bool) {
        if self.janelas.is_empty() { return; }
        let casa = self.casa();
        for j in &mut self.janelas { j.dividir(casa); }
        let malhas = self.malhas();
        let chave = |c: &Coisa| match c { Coisa::Item(i) => self.itens[*i].chave.clone(), Coisa::Pilha(t) => format!("pilha:{t:?}") };
        let coisas = if self.aj.pilhas { itens::empilhar(&self.itens, self.aberta) } else { (0..self.itens.len()).map(Coisa::Item).collect() };
        let chaves: Vec<String> = coisas.iter().map(chave).collect();
        let w = self.widget();
        let tomada = |l: Lugar| w.is_some_and(|w| {
            let (j, (x, y)) = (&self.janelas[l.mon], self.canto(l));
            let k = j.mon.k;
            area(j.mon.area.left as f32 + x * k, j.mon.area.top as f32 + y * k, casa.0 * k, casa.1 * k).cruza(area(w.left as f32, w.top as f32, (w.right - w.left) as f32, (w.bottom - w.top) as f32))
        });
        let refs: Vec<&str> = chaves.iter().map(|k| k.as_str()).collect();
        let pouso = self.pouso.filter(|p| p.1.elapsed() < Duration::from_secs(90)).map(|p| p.0);
        let mut guardados = if self.aj.pilhas { HashMap::new() } else { self.aj.lugares.clone() };
        let lugares = grade::arrumar(&refs, &mut guardados, &malhas, &tomada, pouso);
        let antes: HashMap<String, (usize, (f32, f32))> = self.vistos.iter().map(|v| (v.chave.clone(), (v.lugar.mon, self.onde(v)))).collect();
        let velhos: Vec<(usize, Area)> = self.vistos.iter().map(|v| (v.lugar.mon, self.quadro(v))).collect();
        // O que abre de uma pilha sai de dentro dela.
        let pilha = self.aberta.and_then(|t| { let i = coisas.iter().position(|c| *c == Coisa::Pilha(t))?; Some((t, lugares[i])) });
        let d = &self.janelas[0].tela;
        let vistos: Vec<Visto> = coisas.iter().zip(chaves).zip(&lugares).map(|((c, chave), l)| {
            let linhas = match c { Coisa::Item(i) => d.quebrar(&self.itens[*i].nome, casa.0 - 14.0, LETRA), Coisa::Pilha(t) => vec![t.nome().into(), trf("{0} itens", &[&self.itens.iter().filter(|i| i.tipo == *t).count().to_string()])] };
            let de = antes.get(&chave).filter(|a| a.0 == l.mon).map(|a| a.1).or_else(|| match c { Coisa::Item(i) => pilha.filter(|p| p.0 == self.itens[*i].tipo && p.1.mon == l.mon).map(|p| self.canto(p.1)), _ => None });
            Visto { coisa: *c, chave, lugar: *l, de: de.filter(|a| anda && *a != self.canto(*l)), linhas }
        }).collect();
        drop(malhas);
        if !self.aj.pilhas && guardados != self.aj.lugares { self.aj.lugares = guardados; self.aj.guardar(); }
        self.vistos = vistos;
        let anima = self.h != 0 && self.vistos.iter().any(|v| v.de.is_some());
        self.andando = anima.then(Instant::now);
        if anima { unsafe { SetTimer(Some(alca(self.h)), ANDAR, 10, None); } }
        for (n, a) in velhos { if let Some(j) = self.janelas.get(n) { j.sujar(a); } }
        for v in &self.vistos { self.janelas[v.lugar.mon].sujar(self.quadro(v)); }
    }
    fn andar(&mut self) {
        let acabou = self.andando.is_none_or(|t| t.elapsed().as_secs_f32() >= VOLTA);
        // A area que os icones ja cruzaram e a que falta.
        for (n, j) in self.janelas.iter().enumerate() {
            let mut a: Option<Area> = None;
            for v in self.vistos.iter().filter(|v| v.lugar.mon == n) { let (Some(de), (cw, ch), (x, y)) = (v.de, self.casa_no(n), self.canto(v.lugar)) else { continue }; let t = area(de.0, de.1, cw, ch).junto(area(x, y, cw, ch)); a = Some(a.map_or(t, |a| a.junto(t))); }
            if let Some(a) = a { j.sujar(a); }
        }
        if acabou { self.andando = None; for v in &mut self.vistos { v.de = None; } unsafe { let _ = KillTimer(Some(alca(self.h)), ANDAR); } }
    }

    // ---- Desenho ----

    fn chave_da_imagem(&self, i: &Item, j: &Janela) -> (String, i32) { let px = (self.icone() * j.mon.k).round() as i32; (format!("{}|{}|{px}", i.chave, i.quando), px) }
    fn desenhar_icone(&self, j: &Janela, i: &Item, a: Area) {
        let d = &j.tela;
        let forca = if i.oculto { 0.5 } else { 1.0 };
        if i.caminho == LIXEIRA { d.colorido(if self.cheia { LIXO_CHEIO } else { LIXO_VAZIO }, a); return; }
        if i.tipo == Tipo::Pasta && !i.enfeitada { d.colorido(PASTA, a.folga(a.w * 0.06)); return; }
        let (chave, px) = self.chave_da_imagem(i, j);
        match j.imagens.get(&chave) {
            Some((Some(b), retrato)) => {
                let t = unsafe { b.GetSize() };
                let r = (a.w / t.width).min(a.h / t.height);
                let c = area((a.x + (a.w - t.width * r) / 2.0).round(), (a.y + (a.h - t.height * r) / 2.0).round(), t.width * r, t.height * r);
                if !*retrato { d.por(b, c, forca); return; }
                for n in 1..4 { d.cheio(area(c.x - n as f32, c.y - n as f32 + 1.5, c.w + n as f32 * 2.0, c.h + n as f32 * 2.0), 5.0 + n as f32, tinta(0x14000000)); }
                d.retrato(b, c, 5.0, forca);
            }
            Some((None, _)) => if i.tipo == Tipo::Pasta { d.colorido(PASTA, a) } else { d.azulejo(a.folga(-a.w * 0.12), (0xFFA6A6AD, 0xFF6C6C73), "\u{E8A5}") },
            None => if j.pedidas.borrow_mut().insert(chave.clone()) { if let Some(o) = &self.oficina { let _ = o.send(casco::Pedido { janela: j.h, chave, caminho: i.caminho.clone(), px, miniatura: i.ilustrado(), nuvem: i.nuvem }); } },
        }
    }
    fn desenhar_visto(&self, j: &Janela, v: &Visto) {
        let (d, q) = (&j.tela, self.quadro(v));
        let (f, n) = (self.figura(q), self.nome(q, v));
        let (escolhido, realce) = (self.sel.contains(&v.chave), self.realce.as_ref() == Some(&v.chave));
        if escolhido || realce { d.cheio(f.folga(5.0), 10.0, tinta(0x50000000)); d.contorno(f.folga(5.0), 10.0, tinta(0x50FFFFFF), 1.0); }
        match v.coisa {
            Coisa::Item(i) => self.desenhar_icone(j, &self.itens[i], f),
            Coisa::Pilha(t) if self.aberta == Some(t) => { let r = f.w * 0.36; d.bola(f.x + f.w / 2.0, f.y + f.h / 2.0, r, tinta(0x70000000)); d.contorno(area(f.x + f.w / 2.0 - r, f.y + f.h / 2.0 - r, r * 2.0, r * 2.0), r, tinta(0x60FFFFFF), 1.5); d.simbolo("\u{E70D}", f, f.w * 0.3, BRANCO); }
            Coisa::Pilha(t) => {
                let s = f.w * 0.8;
                let folga = f.w - s;
                for (n, i) in self.itens.iter().filter(|i| i.tipo == t).take(3).enumerate().collect::<Vec<_>>().into_iter().rev() { let p = n as f32 / 2.0 * folga; self.desenhar_icone(j, i, area(f.x + p, f.y + folga - p, s, s)); }
            }
        }
        if self.nomeando.as_ref() == Some(&v.chave) { return; }
        if escolhido { let w = v.linhas.iter().map(|l| d.medida(l, LETRA, false)).fold(0.0, f32::max).min(n.w - 10.0) + 12.0; d.cheio(area(n.x + (n.w - w) / 2.0, n.y - 1.0, w, n.h + 2.0), 6.0, if self.ativa { tinta(0xFF0A5CFF) } else { tinta(0x90606066) }); }
        for (i, l) in v.linhas.iter().enumerate() {
            let a = area(n.x + 4.0, n.y + i as f32 * LINHA, n.w - 8.0, LINHA);
            // Sombra: o nome se le ate em papel de parede claro.
            if !escolhido { for (x, y, c) in [(0.0, 1.0, 0x90000000), (0.9, 0.6, 0x48000000), (-0.9, 0.6, 0x48000000), (0.0, 2.0, 0x38000000), (0.0, -0.7, 0x30000000)] { d.texto(l, area(a.x + x, a.y + y, a.w, a.h), LETRA, false, Lado::Meio, tinta(c)); } }
            d.texto(l, a, LETRA, false, Lado::Meio, if i == 1 && matches!(v.coisa, Coisa::Pilha(_)) { tinta(0xC8FFFFFF) } else { BRANCO });
        }
    }
    /// So o pedaco que mudou, em pontos de tela.
    fn desenhar(&self, n: usize, dc: HDC, r: RECT) -> windows::core::Result<()> {
        let j = &self.janelas[n];
        let (k, rt) = (j.mon.k, &j.tela.rt);
        let mudar = Matrix3x2::translation(-r.left as f32, -r.top as f32);
        unsafe {
            j.tela.prender(dc, &RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top })?;
            rt.BeginDraw();
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            rt.SetTransform(&mudar);
            rt.Clear(Some(&j.papel.cor));
            j.papel.pintar(&j.tela, r);
            rt.SetTransform(&(Matrix3x2::scale(k, k) * mudar));
            let sujo = area(r.left as f32 / k, r.top as f32 / k, (r.right - r.left) as f32 / k, (r.bottom - r.top) as f32 / k);
            for v in self.vistos.iter().filter(|v| v.lugar.mon == n) { if self.quadro(v).cruza(sujo) { self.desenhar_visto(j, v); } }
            if let Some(l) = self.laco.as_ref().filter(|l| l.n == n) { let a = entre(l.de, l.ate); j.tela.cheio(a, 4.0, tinta(0x30FFFFFF)); j.tela.contorno(a, 4.0, tinta(0xA0FFFFFF), 1.0); }
            rt.EndDraw(None, None)
        }
    }
    fn chegou(&mut self, c: Chegada) {
        let Some(j) = self.janelas.iter_mut().find(|j| j.h == c.janela) else { return };
        j.pedidas.borrow_mut().remove(&c.chave);
        let b = if c.w > 0 { j.tela.imagem(c.w, c.h, &c.pontos) } else { None };
        let dono = c.chave.split('|').next().unwrap_or("").to_string();
        j.imagens.insert(c.chave, (b, c.retrato));
        self.sujar_este(&dono);
        if let Some(t) = self.item(&dono).map(|i| i.tipo) { self.sujar_este(&format!("pilha:{t:?}")); }
    }

    // ---- Escolher ----

    fn escolher(&mut self, novos: HashSet<String>, foco: Option<String>) {
        let mudou: Vec<String> = self.sel.symmetric_difference(&novos).cloned().collect();
        self.sel = novos;
        if foco.is_some() { self.foco = foco; }
        for k in mudou { self.sujar_este(&k); }
    }
    /// Os escolhidos, com o que tem o foco na frente.
    fn escolhidos(&self) -> Vec<String> {
        let mut v: Vec<&Item> = self.itens.iter().filter(|i| self.sel.contains(&i.chave)).collect();
        v.sort_by_key(|i| Some(&i.chave) != self.foco.as_ref());
        v.into_iter().map(|i| i.caminho.clone()).collect()
    }
    fn laçar(&mut self, x: f32, y: f32) {
        let Some(l) = &mut self.laco else { return };
        let velha = entre(l.de, l.ate);
        l.ate = (x, y);
        let (a, n, mut sel) = (entre(l.de, l.ate), l.n, l.antes.clone());
        for v in self.vistos.iter().filter(|v| v.lugar.mon == n && matches!(v.coisa, Coisa::Item(_))) { let q = self.quadro(v); if self.figura(q).cruza(a) || self.nome(q, v).cruza(a) { sel.insert(v.chave.clone()); } }
        self.janelas[n].sujar(velha.junto(a).folga(2.0));
        self.escolher(sel, None);
    }
    /// O vizinho mais perto para aquele lado, sem sair do monitor.
    fn vizinho(&self, dx: i32, dy: i32) -> Option<String> {
        let Some(v) = self.foco.as_ref().and_then(|f| self.visto(f)) else { return self.vistos.first().map(|v| v.chave.clone()) };
        let (x, y) = self.canto(v.lugar);
        self.vistos.iter().filter(|o| o.lugar.mon == v.lugar.mon && o.chave != v.chave).filter_map(|o| {
            let (a, b) = self.canto(o.lugar);
            let (frente, lado) = if dx != 0 { ((a - x) * dx as f32, (b - y).abs()) } else { ((b - y) * dy as f32, (a - x).abs()) };
            (frente > 1.0).then(|| (frente + lado * 3.0, o.chave.clone()))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|v| v.1)
    }
    fn digitar(&mut self, c: char) {
        let agora = Instant::now();
        if self.digitado.1.is_none_or(|t| agora - t > Duration::from_millis(900)) { self.digitado.0.clear(); }
        self.digitado.0.extend(c.to_lowercase());
        self.digitado.1 = Some(agora);
        let t = &self.digitado.0;
        if let Some(k) = self.vistos.iter().find(|v| matches!(v.coisa, Coisa::Item(i) if self.itens[i].nome.to_lowercase().starts_with(t.as_str()))).map(|v| v.chave.clone()) { self.escolher([k.clone()].into(), Some(k)); }
    }

    // ---- Arrastar ----

    /// A casa em que o icone cairia, pelo meio dele e nao pelo mouse.
    fn casa_em(&self, n: usize, x: f32, y: f32) -> Lugar {
        let (a, (cw, ch), j) = (self.janelas[n].livre(), self.casa_no(n), &self.janelas[n]);
        Lugar { mon: n, col: (((a.x + a.w - MARGEM - x) / cw).floor() as i32).clamp(0, j.cols - 1), lin: (((y - a.y - MARGEM) / ch).floor() as i32).clamp(0, j.lins - 1) }
    }
    fn aqui(&self, h: isize, p: POINT) -> Option<(usize, f32, f32)> { let n = self.janela_de(h)?; let m = &self.janelas[n].mon; Some((n, (p.x - m.area.left) as f32 / m.k, (p.y - m.area.top) as f32 / m.k)) }
    pub fn sob_o_arrasto(&self, h: isize, p: POINT) -> Sobre {
        let Some((n, x, y)) = self.aqui(h, p) else { return Sobre::Fundo };
        match self.achar(n, x, y) { Some(Visto { coisa: Coisa::Item(i), chave, .. }) if !(self.arrastando && self.sel.contains(chave)) => Sobre::Item(chave.clone(), self.itens[*i].caminho.clone()), _ => Sobre::Fundo }
    }
    pub fn realcar(&mut self, chave: Option<String>) { if self.realce == chave { return; } let velho = std::mem::replace(&mut self.realce, chave); for k in [velho, self.realce.clone()].into_iter().flatten() { self.sujar_este(&k); } }
    pub fn pousar(&mut self, h: isize, p: POINT) { if let Some((n, x, y)) = self.aqui(h, p) { self.pouso = Some((self.casa_em(n, x, y), Instant::now())); } }
    pub fn mudar_de_lugar(&mut self, h: isize, p: POINT) {
        let Some((n, x, y)) = self.aqui(h, p) else { return };
        let (cw, ch) = self.casa_no(n);
        let para = self.casa_em(n, x - self.pega.0 + cw / 2.0, y - self.pega.1 + ch / 2.0);
        let (vao, ficam): (Vec<&Visto>, Vec<&Visto>) = self.vistos.iter().partition(|v| self.sel.contains(&v.chave));
        let Some(pego) = vao.iter().position(|v| Some(&v.chave) == self.foco.as_ref()) else { return };
        let malhas = self.malhas();
        let novos = grade::levar(&vao.iter().map(|v| v.lugar).collect::<Vec<_>>(), pego, para, &ficam.iter().map(|v| v.lugar).collect(), &malhas);
        let pares: Vec<(String, Guardado)> = vao.iter().zip(novos).map(|(v, l)| (v.chave.clone(), Guardado { monitor: malhas[l.mon].id.clone(), col: l.col, lin: l.lin })).collect();
        self.aj.lugares.extend(pares);
        self.aj.guardar();
        self.dispor(true);
    }

    // ---- Acoes ----

    fn abrir_escolhidos(&mut self) {
        if let Some(Visto { coisa: Coisa::Pilha(t), .. }) = self.foco.as_ref().filter(|_| self.sel.is_empty()).and_then(|f| self.visto(f)) { let t = *t; self.alternar(t); return; }
        for c in self.escolhidos().into_iter().take(15) { casco::abrir(&c); }
    }
    fn alternar(&mut self, t: Tipo) { self.aberta = if self.aberta == Some(t) { None } else { Some(t) }; self.dispor(true); }
    /// Todos de volta a grade, em ordem, no monitor principal.
    fn organizar(&mut self, por: Ordem) { self.aj.ordem = por; self.aj.lugares.clear(); self.pouso = None; itens::ordenar(&mut self.itens, por); self.dispor(true); self.aj.guardar(); }
    fn nova_pasta(&mut self) {
        let base = std::path::Path::new(&self.pastas[0]);
        let p = (1..).map(|n| base.join(if n == 1 { tr("Nova pasta").to_string() } else { trf("Nova pasta {0}", &[&n.to_string()]) })).find(|p| !p.exists()).unwrap();
        if std::fs::create_dir(&p).is_ok() { self.nascendo = Some(p.display().to_string().to_lowercase()); self.reler(); }
    }
    fn nomear(&mut self) {
        let Some(chave) = self.foco.clone().filter(|_| self.sel.len() == 1) else { return };
        let (Some(i), Some(v)) = (self.item(&chave), self.visto(&chave)) else { return };
        if i.sistema() || self.h == 0 { return; }
        let (j, q) = (&self.janelas[v.lugar.mon], self.quadro(v));
        let (n, k) = (self.nome(q, v), j.mon.k);
        let (inteiro, corte) = (i.nome.clone(), if i.tipo == Tipo::Pasta || i.nome != i.inteiro || i.ext.is_empty() { -1 } else { i.nome.encode_utf16().count() as i32 - i.ext.encode_utf16().count() as i32 - 1 });
        let dono = alca(j.h);
        unsafe {
            let Ok(c) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), PCWSTR(largo(&inteiro).as_ptr()), WS_CHILD | WS_BORDER | WINDOW_STYLE(0x81), ((n.x - 6.0) * k) as i32, ((n.y - 2.0) * k) as i32, ((n.w + 12.0) * k) as i32, (22.0 * k) as i32, Some(dono), None, None, None) else { return };
            let l = CreateFontW(-(LETRA * k).round() as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI Variable Text"));
            SendMessageW(c, WM_SETFONT, Some(WPARAM(l.0 as usize)), Some(LPARAM(1)));
            (self.caixa, self.letra, self.nomeando) = (c.0 as isize, l.0 as isize, Some(chave.clone()));
            let _ = SetWindowSubclass(c, Some(caixa), 1, 0);
            let _ = ShowWindow(c, SW_SHOW);
            let _ = SetFocus(Some(c));
            // EM_SETSEL: o final do arquivo fica de fora.
            SendMessageW(c, 0xB1, Some(WPARAM(0)), Some(LPARAM(corte as isize)));
        }
        self.sujar_este(&chave);
    }
    unsafe fn nomeou(&mut self, vale: bool) {
        unsafe {
            let (Some(chave), c) = (self.nomeando.take(), alca(self.caixa)) else { return };
            let mut b = [0u16; 512];
            let n = GetWindowTextW(c, &mut b) as usize;
            let novo = String::from_utf16_lossy(&b[..n]).trim().to_string();
            self.caixa = 0;
            let _ = DestroyWindow(c);
            let _ = DeleteObject(HGDIOBJ(self.letra as *mut _));
            self.sujar_este(&chave);
            let Some((nome, era, caminho)) = self.item(&chave).map(|i| (i.nome.clone(), i.inteiro.clone(), i.caminho.clone())) else { return };
            if !vale || novo.is_empty() || novo == nome { return; }
            if novo.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) { bipe(); return; }
            // O atalho aparece sem o final, mas continua com ele.
            let inteiro = if nome != era { format!("{novo}{}", &era[nome.len()..]) } else { novo };
            // Com outro nome, segue no mesmo lugar.
            if let (Some(l), Some(p)) = (self.aj.lugares.get(&chave).cloned(), std::path::Path::new(&caminho).parent()) { self.aj.lugares.insert(p.join(&inteiro).display().to_string().to_lowercase(), l); }
            andamento::comecar(Obra::Renomear(inteiro), vec![caminho], false);
        }
    }
}
pub fn bipe() { unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONWARNING); } }
fn entre(a: (f32, f32), b: (f32, f32)) -> Area { area(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()) }

/// Enter guarda, Esc desiste, e clicar fora guarda.
unsafe extern "system" fn caixa(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        let fim = match m { WM_KEYDOWN if w.0 == VK_RETURN.0 as usize => Some(1), WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => Some(0), WM_KILLFOCUS => Some(1), WM_CHAR if w.0 == 13 || w.0 == 27 => return LRESULT(0), _ => None };
        if let (Some(f), Some(e)) = (fim, da()) { let _ = PostMessageW(Some(alca(e.h)), NOMEAR, WPARAM(f), LPARAM(h.0 as isize)); }
        DefSubclassProc(h, m, w, l)
    }
}

/// O Windows roda o arrasto por dentro: ninguem pode estar usando o estado.
unsafe fn arrastar(h: HWND) {
    unsafe {
        let Some(e) = da() else { return };
        let caminhos = e.escolhidos();
        let (Some(n), Some(foco), Ok(d)) = (e.janela_de(h.0 as isize), e.foco.clone(), casco::dados(&caminhos)) else { return };
        let (s, k, pega) = (e.icone(), e.janelas[n].mon.k, e.pega);
        let lado = ((s + 24.0) * k) as i32;
        let meio = POINT { x: ((pega.0 - (e.casa_no(n).0 - s) / 2.0 + 4.0) * k) as i32, y: ((pega.1 - 6.0 + 16.0) * k) as i32 };
        casco::figura(&d, lado, lado, meio, |dc| {
            let t = &e.janelas[n].tela;
            let _ = t.pintar(dc, lado, lado, k, tinta(0), || {
                let mut v: Vec<&Item> = e.itens.iter().filter(|i| e.sel.contains(&i.chave)).collect();
                v.sort_by_key(|i| i.chave != foco);
                for (p, i) in v.iter().take(3).enumerate().collect::<Vec<_>>().into_iter().rev() { let p = p as f32 * 5.0; e.desenhar_icone(&e.janelas[n], i, area(4.0 + p, 16.0 - p, s, s)); }
                if v.len() > 1 { let c = v.len().to_string(); let w = (t.medida(&c, 12.0, true) + 12.0).max(20.0); let a = area(s + 14.0 - w + 8.0, 0.0, w, 20.0); t.cheio(a, 10.0, tinta(0xFFFF3B30)); t.texto(&c, a, 12.0, true, Lado::Meio, BRANCO); }
            });
        });
        e.arrastando = true;
        let _ = SHDoDragDrop(Some(h), &d, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK);
        if let Some(e) = da() { e.arrastando = false; e.realcar(None); }
    }
}

// ---- O menu ----

#[derive(Clone)]
pub enum Fazer { Nada, Abrir, AbrirCom, Recortar, Copiar, Caminho, Renomear, Apagar, Esvaziar, Desfazer, Propriedades, NovaPasta, Colar, Reler, Pilhas, Sim, VerNoView, Papel, Telas, Executar, Tarefas, Escolha(usize), Widget, Voltar, Ordem(Ordem), Tamanho(u32), DoPrograma(u32), Criar(u32) }

/// Uma opcao do Windows ou de outro programa, no nosso desenho.
pub fn de_fora(n: &Rc<Nativo>, c: Cru, acao: fn(u32) -> Fazer) -> menu::Item {
    let filhos = c.sub.map(|r| { let n = n.clone(); Rc::new(move || n.de_dentro(r).into_iter().map(|c| de_fora(&n, c, acao)).collect()) as menu::Filhos });
    menu::Item { icone: "", azulejo: None, figura: c.figura.map(Rc::new), luz: None, texto: c.texto, ponta: c.ponta, marcado: c.marcado, inativo: c.inativo, filhos, acao: acao(c.id) }
}
/// As de fora, separadas: abrir com, enviar para e novo tem lugar certo; as dos programas ficam a vista; o resto, em "Mais opções".
#[derive(Default)]
pub struct DeFora { pub abrir_com: Option<menu::Filhos>, pub enviar: Option<menu::Filhos>, pub novo: Option<menu::Filhos>, pub atalho: Option<menu::Item>, pub vista: Vec<menu::Item>, pub resto: Vec<menu::Item> }
const A_VISTA: usize = 7;
pub fn separar(n: &Rc<Nativo>) -> DeFora {
    // As que o nosso menu ja tem.
    const NOSSAS: [&str; 10] = ["open", "openas", "cut", "copy", "paste", "delete", "rename", "properties", "copyaspath", "empty"];
    let mut r = DeFora::default();
    let v = n.itens();
    // O Windows cerca "Enviar para" com dois riscos numerados; o texto muda com o idioma.
    let enviar = v.windows(3).position(|t| t[0].id == 32765 && t[1].sub.is_some() && t[2].id == 32764).map(|i| i + 1);
    for (i, c) in v.into_iter().enumerate() {
        if c.texto.is_empty() { r.resto.push(risco()); continue; }
        if NOSSAS.contains(&c.verbo.as_str()) { continue; }
        if Some(i) == enviar { r.enviar = de_fora(n, c, Fazer::DoPrograma).filhos; continue; }
        // Os do proprio Windows nao tem imagem: so olhando dentro se sabe qual e.
        if let Some(d) = c.sub.filter(|_| c.figura.is_none()) {
            let dentro = n.de_dentro(d);
            if dentro.iter().any(|d| d.verbo == "openas") { let n = n.clone(); r.abrir_com = Some(Rc::new(move || dentro.iter().map(|c| if c.verbo == "openas" { menu::Item { icone: PROGRAMAS, figura: None, texto: tr("Outro programa…").into(), ..de_fora(&n, c.clone(), |_| Fazer::AbrirCom) } } else { de_fora(&n, c.clone(), Fazer::DoPrograma) }).collect())); continue; }
            if dentro.iter().any(|d| d.verbo == "newfolder") { let n = n.clone(); r.novo = Some(Rc::new(move || dentro.iter().filter(|c| c.verbo != "newfolder").map(|c| de_fora(&n, c.clone(), Fazer::Criar)).collect())); continue; }
        }
        let icone = match c.verbo.as_str() { "edit" => LAPIS, "print" => IMPRESSORA, "extract" => ABRIR, "opencontaining" => PASTA, "setdesktopwallpaper" => FIGURA, _ => "" };
        let (verbo, imagem, inativo) = (c.verbo.clone(), c.figura.is_some(), c.inativo);
        let mut m = de_fora(n, c, Fazer::DoPrograma);
        if verbo == "link" { m.icone = ATALHO; r.atalho = Some(m); continue; }
        if !icone.is_empty() { (m.icone, m.figura) = (icone, None); }
        if !inativo && (imagem || !icone.is_empty()) && r.vista.len() < A_VISTA { r.vista.push(m); } else { r.resto.push(m); }
    }
    r
}
/// Um menu nao pode ser mais alto que a tela: o que passa vai para dentro de "Mais".
pub fn em_paginas(mut v: Vec<menu::Item>, cabem: usize) -> Vec<menu::Item> {
    if v.len() <= cabem + 1 { return v; }
    let resto = v.split_off(cabem);
    v.push(pai(JANELA, trf("Mais {0}", &[&resto.len().to_string()]), Rc::new(move || em_paginas(resto.clone(), cabem))));
    v
}
/// Muda, pergunta e, sem resposta, desfaz. Ninguem pode estar usando o estado: as janelas se refazem no meio. Falso: o Windows recusou.
pub unsafe fn provar(muda: impl FnOnce() -> Option<telas::Antes>, grava: bool) -> bool {
    // No ensaio, nenhuma tela muda.
    if TESTE.load(SeqCst) { return true; }
    let Some(antes) = muda() else { bipe(); return false };
    // A imagem leva um instante para voltar.
    std::thread::sleep(Duration::from_millis(1200));
    if unsafe { menu::confirmar(TELA, tr("Manter a tela assim?"), tr("Manter"), tr("Voltar como estava"), 15) } { !grava || telas::firmar() } else { telas::voltar(&antes) }
}
/// De qualquer linha.
pub fn papel_mudou() { let h = CONTROLE.load(SeqCst); if h != 0 { unsafe { let _ = PostMessageW(Some(alca(h)), MUDOU, WPARAM(usize::MAX), LPARAM(0)); } } }
static CONTROLE: AtomicIsize = AtomicIsize::new(0);
/// O widget foi para o fundo, e a area precisa ficar embaixo dele.
pub fn fechar() { if aberta() { unsafe { let _ = PostMessageW(Some(alca(CONTROLE.load(SeqCst))), WM_CLOSE, WPARAM(0), LPARAM(0)); } } }
pub fn aberta() -> bool { CONTROLE.load(SeqCst) != 0 }
pub fn widget_desceu() { let h = CONTROLE.load(SeqCst); if h != 0 { unsafe { let _ = PostMessageW(Some(alca(h)), DESCEU, WPARAM(0), LPARAM(0)); } } }
fn itens_do_menu(e: &Estado, n: Option<&Rc<Nativo>>) -> Vec<menu::Item> {
    let i = |icone, texto: &str, ponta: &str, f| menu::Item { ponta: ponta.into(), ..item(icone, texto, false, f) };
    let f = n.map(separar).unwrap_or_default();
    let resto = limpar(f.resto);
    let mais = (!resto.is_empty()).then(|| pai(JANELA, tr("Mais opções"), Rc::new(move || resto.clone())));
    if !e.sel.is_empty() {
        let (um, sistema) = (e.sel.len() == 1, e.itens.iter().any(|i| i.sistema() && e.sel.contains(&i.chave)));
        let pasta = e.itens.iter().any(|i| i.tipo == Tipo::Pasta && e.sel.contains(&i.chave));
        let mut v = vec![i(ABRIR, tr("Abrir"), "Enter", Fazer::Abrir)];
        if um && !pasta && e.itens.iter().any(|i| e.sel.contains(&i.chave) && crate::view::arquivos::serve(&i.caminho)) { v.push(i(crate::view::icones::FOTO, tr("Ver no MacView"), "", Fazer::VerNoView)); }
        match f.abrir_com { Some(a) => v.push(pai(PROGRAMAS, tr("Abrir com"), a)), None if um && !pasta && !sistema => v.push(i(PROGRAMAS, tr("Abrir com…"), "", Fazer::AbrirCom)), _ => {} }
        if um && e.cheia && e.sel.contains(&LIXEIRA.to_lowercase()) { v.push(i(LIXO_VAZIO, tr("Esvaziar a Lixeira…"), "", Fazer::Esvaziar)); }
        v.push(risco());
        v.extend(f.vista);
        v.push(risco());
        if !sistema {
            v.extend([i(CORTAR, tr("Recortar"), "Ctrl+X", Fazer::Recortar), i(COPIAR, tr("Copiar"), "Ctrl+C", Fazer::Copiar), i(TEXTO, tr("Copiar caminho"), "Ctrl+Shift+C", Fazer::Caminho), risco()]);
            if um { v.push(i(LAPIS, tr("Renomear"), "F2", Fazer::Renomear)); }
            v.extend(f.atalho);
            v.extend(f.enviar.map(|a| pai(ENVIAR, tr("Enviar para"), a)));
            v.extend([i(LIXO_VAZIO, tr("Mover para a Lixeira"), "Del", Fazer::Apagar), risco()]);
        }
        v.push(i(INFO, tr("Propriedades"), "Alt+Enter", Fazer::Propriedades));
        v.extend(mais);
        return limpar(v);
    }
    let pasta = i(PASTA, tr("Nova pasta"), "Ctrl+Shift+N", Fazer::NovaPasta);
    let (ordem, tamanho) = (itens_de_ordem(e), itens_de_tamanho(e));
    let mut v = vec![pasta];
    v.extend(f.novo.map(|a| pai(FOLHA, tr("Novo arquivo"), a)));
    v.push(i(COPIAR, tr("Colar"), "Ctrl+V", Fazer::Colar));
    v.extend(andamento::a_desfazer().map(|n| i(DESFAZER, &trf("Desfazer {0}", &[n]), "Ctrl+Z", Fazer::Desfazer)));
    v.extend([risco(), item(CAMADAS, tr("Usar pilhas"), e.aj.pilhas, Fazer::Pilhas), pai(REGUAS, tr("Organizar por"), Rc::new(move || ordem.clone())), pai(MEDIDA, tr("Tamanho dos ícones"), Rc::new(move || tamanho.clone())), /* Outra chave: "Atualizar" e tambem trocar a versao, com outra palavra em muitas linguas. */ i(GIRAR, &trf("Atualizar{0}", &[""]), "F5", Fazer::Reler), risco()]);
    v.extend(f.vista);
    v.extend([risco(), i(FIGURA, tr("Papel de parede…"), "", Fazer::Papel), i(TELA, tr("Telas…"), "", Fazer::Telas), i(ABRIR, tr("Executar…"), "Win+R", Fazer::Executar), i(TAREFAS, tr("Gerenciador de tarefas"), "", Fazer::Tarefas)]);
    v.push(i(PROGRAMAS, if crate::tv::janela::aberto() { tr("Personalizar widget…") } else { tr("Widget de telas…") }, "", Fazer::Widget));
    v.push(risco());
    v.extend(mais);
    v.push(i(DESFAZER, tr("Voltar à área do Windows"), "", Fazer::Voltar));
    limpar(v)
}
fn itens_de_ordem(e: &Estado) -> Vec<menu::Item> { [(Ordem::Nome, tr("Nome"), TEXTO), (Ordem::Tipo, tr("Tipo"), CAMADAS), (Ordem::Data, tr("Data"), INFO), (Ordem::Tamanho, tr("Tamanho"), MEDIDA)].into_iter().map(|(o, t, d)| item(d, t, e.aj.pilhas && e.aj.ordem == o, Fazer::Ordem(o))).collect() }
fn itens_de_tamanho(e: &Estado) -> Vec<menu::Item> { TAMANHOS.iter().map(|t| item(MEDIDA, tr(t.1), e.aj.tamanho == t.0, Fazer::Tamanho(t.0))).collect() }

/// O que os outros programas oferecem para o que esta escolhido, ou para o fundo.
pub fn ler_de_fora(h: HWND, caminhos: &[String], pasta: &str) -> Option<Rc<Nativo>> {
    let m = if caminhos.is_empty() { casco::menu_do_fundo(h, pasta) } else if casco::grupos(caminhos).len() == 1 { casco::menu_de(caminhos) } else { return None };
    Nativo::novo(m.ok()?).map(Rc::new)
}
static LENDO: AtomicBool = AtomicBool::new(false);
unsafe fn abrir_menu(h: HWND) {
    unsafe {
        // Os programas rodam codigo deles aqui, e um segundo clique pode chegar no meio.
        if LENDO.swap(true, SeqCst) { return; }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let Some((caminhos, pasta)) = da().map(|e| (e.escolhidos(), e.pastas[0].clone())) else { LENDO.store(false, SeqCst); return };
        let n = ler_de_fora(h, &caminhos, &pasta);
        let v = da().map(|e| itens_do_menu(e, n.as_ref()));
        LENDO.store(false, SeqCst);
        let Some(v) = v else { return };
        let f = menu::escolher(v);
        let _ = SetForegroundWindow(h);
        match (f, n) {
            (Fazer::DoPrograma(id), Some(n)) => n.rodar(id, h, p),
            (Fazer::Criar(id), Some(n)) => criar(&n, id, h, p, &pasta),
            (f, _) => fazer(h, f, p),
        }
    }
}
/// Um arquivo novo pelo modelo do Windows; ele nasce onde foi o clique e ja pedindo o nome.
unsafe fn criar(n: &Nativo, id: u32, h: HWND, p: POINT, pasta: &str) {
    let lista = || -> HashSet<std::path::PathBuf> { std::fs::read_dir(pasta).into_iter().flatten().flatten().map(|a| a.path()).collect() };
    let antes = lista();
    if let Some(e) = unsafe { da() } { e.pousar(h.0 as isize, p); }
    n.rodar(id, h, p);
    let novo = lista().into_iter().find(|a| !antes.contains(a));
    if let (Some(e), Some(a)) = (unsafe { da() }, novo) { e.nascendo = Some(a.display().to_string().to_lowercase()); e.reler(); }
}
unsafe fn fazer(h: HWND, f: Fazer, p: POINT) {
    unsafe {
        let Some(e) = da() else { return };
        let (caminhos, pasta) = (e.escolhidos(), e.pastas[0].clone());
        let por = |recorta| if !caminhos.is_empty() { let _ = casco::copiar(&caminhos, recorta); };
        match f {
            Fazer::Nada | Fazer::Sim | Fazer::Escolha(_) | Fazer::DoPrograma(_) | Fazer::Criar(_) => {}
            Fazer::Abrir => e.abrir_escolhidos(),
            Fazer::AbrirCom => if let Some(c) = caminhos.first() { casco::abrir_com(c); },
            Fazer::Recortar => por(true),
            Fazer::Copiar => por(false),
            // Com Shift, apaga de vez, e ai pergunta.
            Fazer::Apagar => { let v: Vec<String> = caminhos.into_iter().filter(|c| !c.starts_with("::")).collect(); if !v.is_empty() { andamento::comecar(if tecla(VK_SHIFT) { Obra::Apagar } else { Obra::Lixeira }, v, false); } }
            Fazer::Propriedades => crate::info::abrir(caminhos),
            Fazer::Caminho => copiar_texto(h, &caminhos.join("\r\n")),
            Fazer::Esvaziar => { andamento::comecar(Obra::Esvaziar, vec![], false); }
            Fazer::Desfazer => if !andamento::desfazer() { bipe(); },
            Fazer::Renomear => e.nomear(),
            Fazer::NovaPasta => e.nova_pasta(),
            Fazer::Colar => { if let Some(n) = e.janela_de(h.0 as isize) { let m = &e.janelas[n].mon; if PtInRect(&m.area, p).as_bool() { e.pousar(h.0 as isize, p); } } if casco::colar(&pasta).is_err() { bipe(); } }
            Fazer::Pilhas => { e.aj.pilhas = !e.aj.pilhas; e.aberta = None; e.aj.guardar(); e.dispor(true); }
            Fazer::Ordem(o) => e.organizar(o),
            Fazer::Tamanho(t) => { e.aj.tamanho = t; e.aj.guardar(); e.dispor(false); e.sujar_tudo(); }
            Fazer::Executar => crate::executar::abrir(),
            Fazer::VerNoView => if let Some(c) = caminhos.first() { crate::casa::ver(c); },
            Fazer::Tarefas => crate::casa::pedir_task(),
            Fazer::Papel => ajustar::abrir(crate::config::Pagina::Papel),
            Fazer::Telas => ajustar::abrir(crate::config::Pagina::Telas),
            Fazer::Widget => crate::tv::editor::abrir(Some(crate::tv::editor::WIDGET)),
            Fazer::Reler => e.reler(),
            Fazer::Voltar => desligar(e),
        }
    }
}
pub unsafe fn copiar_texto(h: HWND, t: &str) {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    unsafe {
        if OpenClipboard(Some(h)).is_err() { return; }
        let _ = EmptyClipboard();
        let l = largo(t);
        if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, l.len() * 2) { let p = GlobalLock(g) as *mut u16; if !p.is_null() { std::ptr::copy_nonoverlapping(l.as_ptr(), p, l.len()); let _ = GlobalUnlock(g); let _ = SetClipboardData(13, Some(HANDLE(g.0))); } }
        let _ = CloseClipboard();
    }
}

// ---- As janelas ----

fn ligar(e: &mut Estado) { e.aj.ligada = true; e.aj.guardar(); ajustes::abrir_junto(true); }
/// A area do Windows ja esta embaixo: basta sair.
fn desligar(e: &mut Estado) { e.aj.ligada = false; e.aj.guardar(); ajustes::abrir_junto(crate::casa::algum()); unsafe { let _ = PostMessageW(Some(alca(e.h)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }

fn monitores(e: &Estado) -> Vec<Monitor> {
    let v = papel::monitores();
    if e.ensaio.is_empty() { return v; }
    let base = v.iter().find(|m| m.principal).or(v.first()).map(|m| (m.id.clone(), m.k)).unwrap_or_default();
    e.ensaio.iter().enumerate().map(|(i, r)| Monitor { id: if i == 0 { base.0.clone() } else { format!("ensaio{i}") }, area: *r, livre: *r, k: if base.1 > 0.0 { base.1 } else { 1.0 }, principal: i == 0 }).collect()
}
pub fn todos(v: &[Monitor]) -> RECT { v.iter().fold(RECT { left: i32::MAX, top: i32::MAX, right: i32::MIN, bottom: i32::MIN }, |t, m| RECT { left: t.left.min(m.area.left), top: t.top.min(m.area.top), right: t.right.max(m.area.right), bottom: t.bottom.max(m.area.bottom) }) }

/// Uma janela por monitor. As novas aparecem antes de as velhas sairem.
unsafe fn refazer() {
    unsafe {
        let Some(e) = da() else { return };
        let depois = |e: &Estado| { SetTimer(Some(alca(e.h)), REFAZER, 1500, None); };
        // O Explorer ainda esta abrindo, ou caiu e volta ja.
        if !crate::sozinho::so() && FindWindowW(w!("Progman"), None).is_err() { depois(e); return; }
        let v = monitores(e);
        if v.is_empty() { depois(e); return; }
        let iguais = v.len() == e.janelas.len() && v.iter().zip(&e.janelas).all(|(m, j)| j.h != 0 && IsWindow(Some(alca(j.h))).as_bool() && Monitor { livre: m.livre, ..j.mon.clone() } == *m);
        if iguais {
            if v.iter().zip(&e.janelas).all(|(m, j)| j.mon == *m) { return; }
            e.livres(v);
            return;
        }
        if e.nomeando.is_some() { e.nomeou(false); }
        let (t, escolha) = (todos(&v), Escolha::abrir().a_vista());
        let mut novas = vec![];
        for m in v {
            let (r, eu) = (m.area, GetModuleHandleW(None).unwrap_or_default());
            let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, classes().1, &HSTRING::from(tr("Área de trabalho")), WS_POPUP | WS_CLIPCHILDREN, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(eu.into()), None) else { continue };
            // Do tamanho do monitor, mas nao e tela cheia: as barras e os avisos seguem aparecendo.
            let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as *mut _)));
            let _ = RegisterDragDrop(h, &Solto::novo(h));
            match Janela::nova(h.0 as isize, m, &escolha, t) { Ok(j) => novas.push(j), Err(_) => { let _ = DestroyWindow(h); } }
        }
        let velhas = std::mem::replace(&mut e.janelas, novas);
        e.vestida = Some(escolha);
        (e.laco, e.aperto, e.andando) = (None, None, None);
        e.vistos.clear();
        e.dispor(false);
        for j in &e.janelas { let h = alca(j.h); let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); let _ = UpdateWindow(h); }
        for j in velhas { if IsWindow(Some(alca(j.h))).as_bool() { let _ = DestroyWindow(alca(j.h)); } }
    }
}

pub fn abrir(pedido: Pedido, ensaio: Option<(String, Vec<RECT>)>) -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let (controle, da_area) = classes();
        // Ja aberta: um recado basta.
        if let Ok(h) = FindWindowW(controle, None) { let _ = AllowSetForegroundWindow(ASFW_ANY); let _ = PostMessageW(Some(h), PEDIDO, WPARAM(pedido as usize), LPARAM(0)); return Ok(()); }
        let aj = Ajustes::abrir();
        let mut e = Box::new(Estado::novo(aj, ensaio.as_ref().map_or_else(casco::pastas, |x| vec![x.0.clone()]), ensaio.as_ref().map_or(vec![], |x| x.1.clone())));
        match pedido {
            Pedido::Desligar => { e.aj.ligada = false; e.aj.guardar(); ajustes::abrir_junto(crate::casa::algum()); return Ok(()); }
            Pedido::Executar | Pedido::Configurar => return Ok(()),
            Pedido::Iniciar if !e.aj.ligada && ensaio.is_none() => return Ok(()),
            Pedido::Ligar => ligar(&mut e),
            _ => {}
        }
        if e.pastas.is_empty() { return Ok(()); }
        let eu = GetModuleHandleW(None)?;
        let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(da_janela), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: da_area, ..Default::default() };
        RegisterClassExW(&c);
        RegisterClassExW(&WNDCLASSEXW { style: Default::default(), lpfnWndProc: Some(do_controle), lpszClassName: controle, ..c });
        // Nunca aparece; recebe os avisos do Windows, e nao depende do Explorer.
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, controle, w!("MacDesk"), WS_POPUP, 0, 0, 0, 0, None, None, Some(eu.into()), None)?;
        e.h = h.0 as isize;
        CONTROLE.store(e.h, SeqCst);
        if !TESTE.load(SeqCst) { crate::tecla::escutar(h, PEDIDO, 3); }
        e.oficina = Some(casco::oficina(h, IMAGEM));
        let mut vigiadas = e.pastas.clone();
        // E aqui que o Windows guarda o papel de parede em uso, ate quando ele troca sozinho.
        vigiadas.push(format!(r"{}\Microsoft\Windows\Themes", std::env::var("APPDATA").unwrap_or_default()));
        casco::vigiar(h, MUDOU, vigiadas);
        casco::vigiar_lixeira(h, LIXO);
        e.itens = itens::ler(&e.pastas);
        let ordem = e.aj.ordem;
        itens::ordenar(&mut e.itens, ordem);
        ESTADO.store(Box::into_raw(e) as isize, SeqCst);
        refazer();
        SetTimer(da().map(|e| alca(e.h)), AQUECER, 4000, None);
        papel_mudou();
        let ganchos = [(EVENT_SYSTEM_FOREGROUND, 0), (EVENT_OBJECT_REORDER, 1)].map(|(v, _)| SetWinEventHook(v, v, None, Some(aviso), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        // Uma copia em andamento termina antes de sair.
        andamento::esperar(0);
        for g in ganchos { let _ = UnhookWinEvent(g); }
        Ok(())
    }
}

/// Outra janela foi para o fundo, ou o Windows mostrou a area dele (Win+D).
unsafe extern "system" fn aviso(_: HWINEVENTHOOK, evento: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    unsafe {
        let Some(e) = da() else { return };
        if evento == EVENT_OBJECT_REORDER { if h == GetDesktopWindow() { SetTimer(Some(alca(e.h)), DESCER, 40, None); } }
        else if do_windows(h) { SetTimer(Some(alca(e.h)), FRENTE, 10, None); }
    }
}
/// Onde uma janela nossa entra na pilha: logo acima da area do Windows. None quando ja esta la.
/// Ela nao e a dona das nossas: o Windows lembraria a nossa como a ultima ativa, daria a frente a ela
/// no Win+D, se perderia e nao traria as janelas de volta.
unsafe fn assento(h: HWND) -> Option<HWND> {
    unsafe {
        let Ok(p) = FindWindowW(w!("Progman"), None) else { return Some(HWND_BOTTOM) };
        match GetWindow(p, GW_HWNDPREV) { Ok(x) if x == h => None, Ok(x) => Some(x), Err(_) => Some(HWND_TOP) }
    }
}
unsafe fn assentar(h: HWND) { unsafe { if let Some(x) = assento(h) { let _ = SetWindowPos(h, Some(x), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }
/// Um widget que se poe no fundo cai atras de nos: descemos para baixo dele.
unsafe fn descer(e: &Estado) {
    unsafe {
        for j in &e.janelas {
            let (mut p, mut a) = (GetWindow(alca(j.h), GW_HWNDPREV), false);
            while let Ok(h) = p { if IsWindowVisible(h).as_bool() && do_windows(h) { a = true; break; } p = GetWindow(h, GW_HWNDPREV); }
            p = GetWindow(alca(j.h), GW_HWNDNEXT);
            while let Ok(h) = p {
                let mut r = RECT::default();
                let mut x = RECT::default();
                if IsWindowVisible(h).as_bool() && !do_windows(h) && e.janela_de(h.0 as isize).is_none() && GetWindowRect(h, &mut r).is_ok() && IntersectRect(&mut x, &r, &j.mon.area).as_bool() { a = true; break; }
                p = GetWindow(h, GW_HWNDNEXT);
            }
            if a { assentar(alca(j.h)); }
        }
    }
}
/// A area do Windows veio para a frente: a nossa sobe para logo acima dela e fica com o teclado,
/// para uma tecla nunca chegar a um icone que ninguem esta vendo.
unsafe fn subir(e: &mut Estado) {
    unsafe {
        let f = GetForegroundWindow();
        if !do_windows(f) { return; }
        e.subindo = true;
        for j in &e.janelas {
            assentar(alca(j.h));
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let n = e.janelas.iter().position(|j| PtInRect(&j.mon.area, p).as_bool()).unwrap_or(0);
        if let Some(j) = e.janelas.get(n) {
            // Sem um clique em nos, o Windows so deixa trocar a frente a quem divide o teclado com ela.
            let (eu, dela) = (windows::Win32::System::Threading::GetCurrentThreadId(), GetWindowThreadProcessId(f, None));
            if !SetForegroundWindow(alca(j.h)).as_bool() || GetForegroundWindow() == f {
                let junto = windows::Win32::System::Threading::AttachThreadInput(eu, dela, true).as_bool();
                let _ = SetForegroundWindow(alca(j.h));
                if junto { let _ = windows::Win32::System::Threading::AttachThreadInput(eu, dela, false); }
            }
        }
        if let Some(e) = da() { e.subindo = false; }
    }
}

unsafe extern "system" fn do_controle(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let Some(e) = da() else { return DefWindowProcW(h, m, w, l) };
        let parar = |t: usize| { let _ = KillTimer(Some(h), t); };
        match m {
            PEDIDO => match w.0 { 0 => ligar(e), 2 => desligar(e), 3 => crate::executar::abrir(), _ => {} },
            IMAGEM => { let c = Box::from_raw(l.0 as *mut Chegada); e.chegou(*c); }
            MUDOU => { SetTimer(Some(h), if w.0 < e.pastas.len() { RELER } else { PAPEL }, if w.0 < e.pastas.len() { 120 } else { 700 }, None); }
            LIXO => { casco::LIXEIRA_MUDOU.fetch_add(1, SeqCst); let c = casco::lixeira_cheia(); if c != e.cheia { e.cheia = c; e.sujar_este(&LIXEIRA.to_lowercase()); } }
            DESCEU => { SetTimer(Some(h), DESCER, 40, None); }
            NOMEAR => if e.caixa == l.0 { e.nomeou(w.0 == 1); },
            WM_TIMER => match w.0 {
                RELER => { parar(RELER); e.reler(); }
                REFAZER => { parar(REFAZER); refazer(); }
                ANDAR => e.andar(),
                DESCER => { parar(DESCER); descer(e); }
                FRENTE => { parar(FRENTE); subir(e); }
                // Na primeira pergunta os programas ainda carregam, e alguns nem respondem: que nao seja a do primeiro clique.
                AQUECER => {
                    parar(AQUECER);
                    let (pasta, um) = (e.pastas[0].clone(), e.itens.iter().find(|i| !i.sistema()).map(|i| i.caminho.clone()));
                    if !LENDO.swap(true, SeqCst) {
                        for c in [vec![], um.into_iter().collect::<Vec<_>>()] { if let Some(n) = ler_de_fora(h, &c, &pasta) { let _ = separar(&n); } }
                        LENDO.store(false, SeqCst);
                    }
                }
                PAPEL => {
                    parar(PAPEL);
                    papel::acompanhar();
                    e.vestir();
                    SetTimer(Some(h), RODAR, 1000, None);
                }
                RODAR => {
                    parar(RODAR);
                    let (trocou, espera) = papel::rodar(&e.janelas.iter().map(|j| j.mon.id.clone()).collect::<Vec<_>>());
                    if trocou { e.vestir(); }
                    if let Some(t) = espera { SetTimer(Some(h), RODAR, t, None); }
                }
                _ => {}
            },
            // As telas ainda se acomodam por um instante.
            WM_DISPLAYCHANGE => { SetTimer(Some(h), REFAZER, 500, None); }
            WM_SETTINGCHANGE => { if w.0 == SPI_SETDESKWALLPAPER.0 as usize { SetTimer(Some(h), PAPEL, 400, None); } else { SetTimer(Some(h), REFAZER, 400, None); SetTimer(Some(h), RELER, 500, None); } }
            // Um Alt+F4 perdido: esta janela nao se ve.
            WM_SYSCOMMAND if w.0 as u32 & 0xFFF0 == SC_CLOSE => {}
            WM_CLOSE => { let _ = DestroyWindow(h); }
            WM_DESTROY => {
                CONTROLE.store(0, SeqCst);
                e.saindo = true;
                let v: Vec<isize> = e.janelas.iter().map(|j| j.h).collect();
                for j in v { let _ = RevokeDragDrop(alca(j)); let _ = DestroyWindow(alca(j)); }
                drop(Box::from_raw(ESTADO.swap(0, SeqCst) as *mut Estado));
                PostQuitMessage(0);
            }
            _ if m == barra_nova() => { SetTimer(Some(h), REFAZER, 800, None); SetTimer(Some(h), PAPEL, 3000, None); }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
fn barra_nova() -> u32 { static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); *M.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }) }

unsafe extern "system" fn da_janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let padrao = || DefWindowProcW(h, m, w, l);
        let Some(e) = da() else { return padrao() };
        let Some(n) = e.janela_de(h.0 as isize) else { return padrao() };
        let k = e.janelas[n].mon.k;
        let (px, py) = no_ponto(l);
        let (x, y) = (px as f32 / k, py as f32 / k);
        match m {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                // Em faixas: o desenho guarda para sempre um rascunho do maior pedaco que ja pintou, e um da tela inteira sao 14 MB por monitor.
                let lw = p.rcPaint.right - p.rcPaint.left;
                for y in (p.rcPaint.top..p.rcPaint.bottom).step_by(FAIXA).take_while(|_| lw > 0) {
                    let r = RECT { top: y, bottom: p.rcPaint.bottom.min(y + FAIXA as i32), ..p.rcPaint };
                    let lh = r.bottom - r.top;
                    let mem = CreateCompatibleDC(Some(dc));
                    let b = CreateCompatibleBitmap(dc, lw, lh);
                    let antes = SelectObject(mem, b.into());
                    if e.desenhar(n, mem, r).is_ok() { let _ = BitBlt(dc, r.left, r.top, lw, lh, Some(mem), 0, 0, SRCCOPY); }
                    SelectObject(mem, antes);
                    let _ = DeleteObject(b.into());
                    let _ = DeleteDC(mem);
                }
                if p.rcPaint.bottom - p.rcPaint.top > FAIXA as i32 { e.janelas[n].papel.soltar(); }
                let _ = EndPaint(h, &p);
            }
            WM_WINDOWPOSCHANGING => { let p = &mut *(l.0 as *mut WINDOWPOS); if !e.subindo && !p.flags.contains(SWP_NOZORDER) { match assento(h) { Some(x) => p.hwndInsertAfter = x, None => p.flags |= SWP_NOZORDER } } }
            WM_ACTIVATE => { e.ativa = w.0 & 0xFFFF != 0; let v: Vec<String> = e.sel.iter().cloned().collect(); for s in v { e.sujar_este(&s); } return padrao(); }
            WM_LBUTTONDOWN => {
                let _ = SetFocus(Some(h));
                let junto = tecla(VK_CONTROL) || tecla(VK_SHIFT);
                let achado = e.achar(n, x, y).map(|v| (v.chave.clone(), matches!(v.coisa, Coisa::Item(_)), e.onde(v)));
                SetCapture(h);
                match achado {
                    Some((c, false, _)) => { e.escolher(HashSet::new(), Some(c.clone())); e.aperto = Some(Aperto { chave: c, de: (px, py), so_este: false }); }
                    Some((c, true, o)) => {
                        let ja = e.sel.contains(&c);
                        let mut s = e.sel.clone();
                        if junto { if !s.remove(&c) { s.insert(c.clone()); } } else if !ja { s = [c.clone()].into(); }
                        e.pega = (x - o.0, y - o.1);
                        e.escolher(s, Some(c.clone()));
                        e.aperto = Some(Aperto { chave: c, de: (px, py), so_este: ja && !junto });
                    }
                    None => { if !junto { e.escolher(HashSet::new(), None); } e.laco = Some(Laco { n, de: (x, y), ate: (x, y), antes: e.sel.clone() }); }
                }
            }
            WM_MOUSEMOVE => {
                if e.laco.is_some() { e.laçar(x, y); }
                else if let Some(a) = &e.aperto {
                    let saiu = (px - a.de.0).abs() > GetSystemMetrics(SM_CXDRAG).max(4) || (py - a.de.1).abs() > GetSystemMetrics(SM_CYDRAG).max(4);
                    if saiu && e.sel.contains(&a.chave) { e.aperto = None; let _ = ReleaseCapture(); arrastar(h); }
                }
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                if let Some(l) = e.laco.take() { e.janelas[n].sujar(entre(l.de, l.ate).folga(2.0)); }
                if let Some(a) = e.aperto.take() {
                    let pilha = e.visto(&a.chave).and_then(|v| if let Coisa::Pilha(t) = v.coisa { Some(t) } else { None });
                    if let Some(t) = pilha { e.alternar(t); } else if a.so_este { e.escolher([a.chave.clone()].into(), Some(a.chave)); }
                }
            }
            WM_CAPTURECHANGED => { if let Some(l) = e.laco.take() { e.janelas[n].sujar(entre(l.de, l.ate).folga(2.0)); } }
            WM_LBUTTONDBLCLK => { e.aperto = None; if let Some(Coisa::Item(i)) = e.achar(n, x, y).map(|v| v.coisa) { casco::abrir(&e.itens[i].caminho); } }
            WM_RBUTTONDOWN => { let _ = SetFocus(Some(h)); match e.achar(n, x, y).map(|v| (v.chave.clone(), v.coisa)) { Some((c, Coisa::Item(_))) => { if !e.sel.contains(&c) { e.escolher([c.clone()].into(), Some(c)); } else { e.foco = Some(c); } } _ => e.escolher(HashSet::new(), None) } }
            WM_RBUTTONUP => abrir_menu(h),
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let (ctrl, shift, alt) = (tecla(VK_CONTROL), tecla(VK_SHIFT), tecla(VK_MENU));
                let mut p = POINT { x: i32::MIN, y: 0 };
                let f = match (VIRTUAL_KEY(w.0 as u16), ctrl, shift, alt) {
                    // Nao fecha a area de trabalho: pergunta o que fazer com o computador.
                    (VK_F4, _, _, true) => { crate::bar::entregar(Box::new(crate::bar::sair::alternar)); Fazer::Nada }
                    (VK_RETURN, _, _, true) => Fazer::Propriedades,
                    (VK_RETURN, ..) => Fazer::Abrir,
                    (VK_F2, ..) => Fazer::Renomear,
                    (VK_DELETE, ..) => Fazer::Apagar,
                    (VK_X, true, ..) => Fazer::Recortar,
                    (VK_Z, true, ..) => Fazer::Desfazer,
                    (VK_C, true, true, _) => Fazer::Caminho,
                    (VK_C, true, ..) => Fazer::Copiar,
                    (VK_V, true, ..) => { let _ = GetCursorPos(&mut p); Fazer::Colar }
                    (VK_N, true, true, _) => Fazer::NovaPasta,
                    (VK_A, true, ..) => { let t = e.itens.iter().filter(|i| e.visto(&i.chave).is_some()).map(|i| i.chave.clone()).collect(); e.escolher(t, None); Fazer::Nada }
                    (VK_ESCAPE, ..) => { e.escolher(HashSet::new(), None); Fazer::Nada }
                    (VK_F5, ..) => Fazer::Reler,
                    (VK_APPS, ..) => { abrir_menu(h); return LRESULT(0) }
                    (t @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN), _, _, false) => {
                        let (dx, dy) = match t { VK_LEFT => (-1, 0), VK_RIGHT => (1, 0), VK_UP => (0, -1), _ => (0, 1) };
                        if let Some(c) = e.vizinho(dx, dy) {
                            let mut s = if shift { e.sel.clone() } else { HashSet::new() };
                            if e.item(&c).is_some() { s.insert(c.clone()); }
                            e.escolher(s, Some(c));
                        }
                        Fazer::Nada
                    }
                    _ => return padrao(),
                };
                fazer(h, f, p);
            }
            WM_CHAR => if let Some(c) = char::from_u32(w.0 as u32).filter(|c| !c.is_control() && !(c.is_whitespace() && e.digitado.0.is_empty())) { e.digitar(c); },
            WM_CLOSE => {}
            // O Explorer caiu e levou a janela junto: volta quando ele voltar.
            WM_DESTROY => if !e.saindo { let _ = RevokeDragDrop(h); SetTimer(Some(alca(e.h)), REFAZER, 1500, None); },
            _ => return padrao(),
        }
        LRESULT(0)
    }
}

/// A area de uma pasta, com e sem pilhas, e os menus, direto para arquivos. Nenhuma janela abre.
pub fn fotos(pasta: &str, destino: &str, telas: Vec<RECT>) -> windows::core::Result<()> {
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let mut e = Estado::novo(Ajustes::default(), vec![pasta.into()], telas);
    let v = monitores(&e);
    let t = todos(&v);
    let escolha = Escolha::abrir();
    for m in v { e.janelas.push(Janela::nova(0, m, &escolha, t)?); }
    e.reler();
    let foto = |e: &mut Estado, nome: &str| -> windows::core::Result<()> {
        for n in 0..e.janelas.len() {
            let faltam: Vec<casco::Pedido> = e.itens.iter().map(|i| { let (chave, px) = e.chave_da_imagem(i, &e.janelas[n]); casco::Pedido { janela: 0, chave, caminho: i.caminho.clone(), px, miniatura: i.ilustrado(), nuvem: false } }).filter(|p| !e.janelas[n].imagens.contains_key(&p.chave)).collect();
            for p in faltam { let c = casco::na_hora(p); let j = &mut e.janelas[n]; let b = if c.w > 0 { j.tela.imagem(c.w, c.h, &c.pontos) } else { None }; j.imagens.insert(c.chave, (b, c.retrato)); }
            let a = e.janelas[n].mon.area;
            let (w, h) = (a.right - a.left, a.bottom - a.top);
            foto_bmp(&format!("{destino}/{nome}-{n}.bmp"), w, h, |dc, _, _| { let _ = e.desenhar(n, dc, RECT { left: 0, top: 0, right: w, bottom: h }); })?;
        }
        Ok(())
    };
    foto(&mut e, "area")?;
    let d = Tela::nova(true)?;
    let menu = |v: Vec<menu::Item>, nome: &str, claro| -> windows::core::Result<()> {
        menu::foto(&format!("{destino}/menu-{nome}.bmp"), &d, &v, claro)?;
        for (n, f) in v.iter().filter_map(|i| i.filhos.clone()).enumerate() { menu::foto(&format!("{destino}/menu-{nome}-{n}.bmp"), &d, &limpar(f()), claro)?; }
        Ok(())
    };
    menu(itens_do_menu(&e, ler_de_fora(HWND::default(), &[], pasta).as_ref()), "fundo", tema_claro())?;
    menu(vec![menu::Item { inativo: true, ..item(TELA, tr("Manter a tela assim?"), false, Fazer::Nada) }, risco(), menu::Item { ponta: "Enter".into(), ..item("", tr("Manter"), false, Fazer::Sim) }, menu::Item { ponta: "15 s".into(), ..item("", tr("Voltar como estava"), false, Fazer::Nada) }], "manter", false)?;
    for (n, (q, erro)) in [("", ""), ("ser", ""), (r"%SystemRoot%\Sys", ""), ("fotoxop", "Não achei “fotoxop”. Confira se o nome está certo.")].into_iter().enumerate() { crate::executar::foto(&format!("{destino}/executar-{n}.bmp"), q, erro, n == 1)?; }
    if let [a, b, ..] = &e.itens.iter().filter(|i| i.tipo != Tipo::Pasta && !i.sistema()).map(|i| i.caminho.clone()).collect::<Vec<_>>()[..] { andamento::fotos(destino, a, b)?; }
    e.ativa = true;
    if let Some(k) = e.itens.iter().rev().find(|i| !i.sistema()).map(|i| i.chave.clone()) { e.escolher([k.clone()].into(), Some(k)); }
    menu(itens_do_menu(&e, ler_de_fora(HWND::default(), &e.escolhidos(), pasta).as_ref()), "item", false)?;
    e.laco = Some(Laco { n: 0, de: (60.0, 60.0), ate: (260.0, 180.0), antes: HashSet::new() });
    foto(&mut e, "escolhido")?;
    (e.laco, e.aj.pilhas) = (None, true);
    e.dispor(false);
    foto(&mut e, "pilhas")?;
    e.aberta = Some(Tipo::Imagens);
    (e.aj.tamanho, e.cheia) = (80, true);
    e.dispor(false);
    foto(&mut e, "aberta")
}

#[cfg(test)]
mod testes {
    use super::*;
    /// Abre a pergunta de verdade por dois segundos: sem resposta, vale voltar.
    #[test] #[ignore] fn sem_resposta_volta() { let t = Instant::now(); assert!(!unsafe { menu::confirmar(TELA, "Prova: some sozinha", "Manter", "Voltar", 2) }); assert!((1500..4000).contains(&t.elapsed().as_millis())); }
    use windows::Win32::System::SystemServices::*;
    fn esperar(ms: u64, pronto: impl Fn() -> bool) -> bool {
        let t = Instant::now();
        let mut m = MSG::default();
        while t.elapsed() < Duration::from_millis(ms) { unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } } if pronto() { return true; } std::thread::sleep(Duration::from_millis(20)); }
        false
    }
    /// A barra que abre depois da area empurra os icones: nada pode sobrar onde eles estavam.
    #[test] fn barra_que_abre_nao_deixa_resto() {
        unsafe {
            let eu = GetModuleHandleW(None).unwrap();
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!(""), WS_POPUP, -20000, -20000, 1000, 800, None, None, Some(eu.into()), None).unwrap();
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let mut e = Estado::novo(Ajustes::default(), vec![], vec![]);
            let tudo = RECT { left: 0, top: 0, right: 1000, bottom: 800 };
            let m = Monitor { id: "m".into(), area: tudo, livre: tudo, k: 1.0, principal: true };
            e.janelas.push(Janela::nova(h.0 as isize, m.clone(), &Escolha::default(), tudo).unwrap());
            e.itens = vec![Item { nome: "a".into(), inteiro: "a".into(), caminho: "a".into(), chave: "a".into(), ext: String::new(), tipo: Tipo::Outros, tamanho: 0, quando: 0, oculto: false, nuvem: false, enfeitada: false }];
            e.aj.lugares.insert("a".into(), crate::ajustes::Guardado { monitor: "m".into(), col: 0, lin: 0 });
            e.dispor(false);
            let velho = e.quadro(&e.vistos[0]);
            let _ = ValidateRect(Some(h), None);
            e.livres(vec![Monitor { livre: RECT { top: 28, ..tudo }, ..m }]);
            assert!(e.quadro(&e.vistos[0]).y > velho.y);
            let mut r = RECT::default();
            let _ = GetUpdateRect(h, Some(&mut r), false);
            let _ = DestroyWindow(h);
            assert!(r.top as f32 <= velho.y && r.bottom as f32 >= velho.y + velho.h && r.left as f32 <= velho.x, "sobrou resto: {r:?}, antes em {}", velho.y);
        }
    }
    /// Um so teste: o estado da janela e um so.
    #[test] fn soltar_renomear_e_criar() {
        TESTE.store(true, SeqCst);
        let base = std::env::temp_dir().join(format!("MacDesk-soltar-{}", std::process::id()));
        let (mesa, fora) = (base.join("mesa"), base.join("fora"));
        std::fs::create_dir_all(mesa.join("Pasta")).unwrap();
        std::fs::create_dir_all(&fora).unwrap();
        for f in [mesa.join("a.txt"), mesa.join("b.txt"), mesa.join("c.zzz"), fora.join("d.txt"), fora.join("e.txt")] { std::fs::write(f, "x").unwrap(); }
        unsafe {
            OleInitialize(None).unwrap();
            let mut e = Box::new(Estado::novo(Ajustes::default(), vec![mesa.display().to_string()], vec![]));
            let m = Monitor { id: "m".into(), area: RECT { left: 100, top: 50, right: 1100, bottom: 850 }, livre: RECT { left: 100, top: 50, right: 1100, bottom: 850 }, k: 1.0, principal: true };
            e.janelas.push(Janela::nova(0, m, &Escolha::default(), RECT::default()).unwrap());
            e.reler();
            ESTADO.store(Box::into_raw(e) as isize, SeqCst);
            let e = da().unwrap();
            let chave = |p: &std::path::Path| p.display().to_string().to_lowercase();
            let meio = |k: &str| { let e = da().unwrap(); let (x, y) = e.canto(e.visto(k).unwrap().lugar); let (cw, _) = e.casa_no(0); POINTL { x: 100 + (x + cw / 2.0) as i32, y: 50 + (y + 30.0) as i32 } };
            let alvo = Solto::novo(HWND::default());
            let soltar = |de: &std::path::Path, em: POINTL| {
                let d = casco::dados(&[de.display().to_string()]).unwrap();
                let mut f = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
                alvo.DragEnter(&d, MK_LBUTTON, em, &mut f).unwrap();
                let mostrou = f;
                f = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
                alvo.DragOver(MK_LBUTTON, em, &mut f).unwrap();
                f = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
                alvo.Drop(&d, MODIFIERKEYS_FLAGS(0), em, &mut f).unwrap();
                mostrou
            };
            // De fora para o fundo: move, por ser o mesmo disco, e pousa onde foi solto.
            assert_eq!(soltar(&fora.join("d.txt"), POINTL { x: 400, y: 500 }), DROPEFFECT_MOVE);
            assert!(esperar(8000, || mesa.join("d.txt").exists()), "nao chegou");
            e.reler();
            assert_eq!(e.visto(&chave(&mesa.join("d.txt"))).unwrap().lugar, e.casa_em(0, 300.0, 450.0));
            // Dentro de uma pasta.
            soltar(&fora.join("e.txt"), meio(&chave(&mesa.join("Pasta"))));
            assert!(esperar(8000, || mesa.join("Pasta").join("e.txt").exists()), "nao entrou na pasta");
            // Um icone nosso para uma casa vazia: nenhum arquivo se mexe.
            let a = mesa.join("a.txt");
            e.pega = (52.0, 30.0);
            e.escolher([chave(&a)].into(), Some(chave(&a)));
            e.arrastando = true;
            assert_eq!(soltar(&a, POINTL { x: 180, y: 120 }), DROPEFFECT_MOVE);
            assert!(a.exists());
            assert_eq!(e.visto(&chave(&a)).unwrap().lugar, e.casa_em(0, 80.0, 70.0));
            // Em cima de quem nao recebe nada, a casa vizinha.
            soltar(&a, meio(&chave(&mesa.join("c.zzz"))));
            assert_ne!(e.visto(&chave(&a)).unwrap().lugar, e.visto(&chave(&mesa.join("c.zzz"))).unwrap().lugar);
            assert!(a.exists());
            // Um icone nosso para dentro de uma pasta nossa.
            soltar(&a, meio(&chave(&mesa.join("Pasta"))));
            assert!(esperar(8000, || mesa.join("Pasta").join("a.txt").exists() && !a.exists()), "a.txt nao entrou");
            e.arrastando = false;
            // Renomear, e a pasta nova sem repetir nome.
            andamento::comecar(Obra::Renomear("bê 2.txt".into()), vec![mesa.join("b.txt").display().to_string()], false);
            assert!(esperar(8000, || mesa.join("bê 2.txt").exists() && !mesa.join("b.txt").exists()));
            e.nova_pasta(); e.nova_pasta();
            assert!(mesa.join("Nova pasta").is_dir() && mesa.join("Nova pasta 2").is_dir());
            assert!(e.sel.contains(&chave(&mesa.join("Nova pasta 2"))));
            // As opcoes do Windows que os nossos menus chamam existem.
            let juntos = [mesa.join("c.zzz"), mesa.join("Pasta"), fora.clone()].map(|p| p.display().to_string());
            assert!(casco::dados(&juntos).is_ok(), "arrastar de duas pastas");
            assert_eq!(casco::grupos(&juntos).iter().map(|g| g.len()).collect::<Vec<_>>(), [2, 1]);
            let v = casco::verbos(&casco::menu_de(&casco::grupos(&juntos)[0]).unwrap());
            for q in ["delete", "properties"] { assert!(v.iter().any(|x| x == q), "falta {q}: {v:?}"); }
            assert!(!casco::verbos(&casco::menu_do_fundo(HWND::default(), &mesa.display().to_string()).unwrap()).is_empty());
            // Colar: copiar deixa o original, recortar nao.
            std::fs::write(fora.join("f.txt"), "x").unwrap();
            for recorta in [false, true] {
                casco::entregar(&casco::dados(&[fora.join("f.txt").display().to_string()]).unwrap(), &mesa.display().to_string(), recorta).unwrap();
                assert!(esperar(8000, || mesa.join("f.txt").exists() && fora.join("f.txt").exists() != recorta), "colar {recorta}");
                let _ = std::fs::remove_file(mesa.join("f.txt"));
            }
            // O nosso menu: tudo no lugar, sem repetir, e o arquivo novo nasce por ele.
            e.escolher([chave(&mesa.join("c.zzz"))].into(), Some(chave(&mesa.join("c.zzz"))));
            let n = ler_de_fora(HWND::default(), &e.escolhidos(), &e.pastas[0]).unwrap();
            let v = itens_do_menu(e, Some(&n));
            let nomes: Vec<&str> = v.iter().map(|i| i.texto.as_str()).filter(|t| !t.is_empty()).collect();
            for q in ["Abrir", "Enviar para", "Renomear", "Propriedades", "Mais opções"] { assert_eq!(nomes.iter().filter(|n| **n == q).count(), 1, "{q}: {nomes:?}"); }
            let dentro = |v: &[menu::Item], q: &str| v.iter().find(|i| i.texto == q).and_then(|i| i.filhos.clone()).map(|f| f()).unwrap_or_default();
            assert!(dentro(&v, "Enviar para").len() > 1 && !dentro(&v, "Mais opções").is_empty());
            e.escolher(HashSet::new(), None);
            let n = ler_de_fora(HWND::default(), &[], &e.pastas[0]).unwrap();
            let v = itens_do_menu(e, Some(&n));
            assert_eq!(dentro(&v, "Organizar por").len(), 4);
            let txt = n.itens().into_iter().filter_map(|c| c.sub).flat_map(|r| n.de_dentro(r)).find(|c| c.verbo == ".txt").expect("sem .txt");
            assert!(dentro(&v, "Novo arquivo").iter().any(|i| matches!(i.acao, Fazer::Criar(k) if k == txt.id)));
            let quantos = || std::fs::read_dir(&mesa).unwrap().count();
            let antes = quantos();
            criar(&n, txt.id, HWND::default(), POINT::default(), &e.pastas[0].clone());
            assert!(esperar(5000, || quantos() == antes + 1), "nao criou");
            assert!(e.sel.iter().any(|s| s.ends_with(".txt")), "nao ficou escolhido: {:?}", e.sel);
            drop(Box::from_raw(ESTADO.swap(0, SeqCst) as *mut Estado));
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
