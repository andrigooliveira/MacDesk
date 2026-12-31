//! Icones e miniaturas, carregados fora da tela. O pedido mais novo sai primeiro: e o que a pessoa esta vendo.
use super::icones;
use super::pasta::Item;
use crate::casco;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::{Condvar, Mutex};

pub struct Foto { pub w: u32, pub h: u32, pub pontos: Vec<u8>, pub retrato: bool }
/// O que desenhar: um dos nossos desenhos ou uma imagem, com o nome dela.
pub enum Qual { Nosso(&'static str), Foto(String, Rc<Foto>) }
#[derive(Clone, Copy, PartialEq)]
enum Como { Icone, Tipo, Retrato, SoGuardado }
struct Tarefa { chave: String, caminho: String, px: i32, como: Como }
const PROPRIO: [&str; 11] = ["exe", "lnk", "ico", "url", "cur", "ani", "scr", "msi", "appref-ms", "library-ms", "cpl"];
const RETRATO: [&str; 47] = ["png", "jpg", "jpeg", "jfif", "gif", "bmp", "webp", "tif", "tiff", "heic", "heif", "avif", "jxl", "svg", "psd", "ai", "eps", "raw", "cr2", "cr3", "nef", "arw", "dng", "mp4", "mov", "mkv", "avi", "webm", "wmv", "m4v", "pdf", "docx", "xlsx", "pptx", "mp3", "flac", "m4a", "blend", "stl", "3mf", "fig", "sketch", "html", "m2ts", "ts", "epub", "odt"];
/// Pelo tamanho, e nao so pela quantidade: mil fotos grandes passariam de um gigabyte.
const MAXIMO: usize = 72 << 20;

static FILA: (Mutex<Vec<Tarefa>>, Condvar) = (Mutex::new(vec![]), Condvar::new());
#[derive(Default)]
struct Guarda { fotos: HashMap<String, Option<Rc<Foto>>>, ordem: VecDeque<String>, pedidas: HashSet<String>, peso: usize, ligada: bool }
thread_local! { static GUARDA: RefCell<Guarda> = RefCell::default(); }

fn medida(p: f32) -> i32 { [20, 32, 48, 96, 160, 256].into_iter().find(|m| p <= *m as f32).unwrap_or(512) }
/// A melhor imagem que ja existe; pede a certa se faltar.
pub fn pegar(i: &Item, tam: f32, k: f32) -> Qual {
    if i.disco() { return Qual::Nosso(icones::DISCO); }
    if i.pasta && (!i.enfeitada() || i.no_zip) { return Qual::Nosso(icones::PASTA); }
    let (px, ext) = (medida(tam * k), i.ext());
    let proprio = i.pasta || !i.no_zip && PROPRIO.contains(&ext.as_str());
    if !i.pasta && !i.no_zip && tam >= 28.0 && RETRATO.contains(&ext.as_str()) { if let Some(q) = achar(format!("t|{}|{}|{px}", i.caminho, i.quando), &i.caminho, px, if i.nuvem() { Como::SoGuardado } else { Como::Retrato }) { return q; } }
    let q = if proprio { achar(format!("i|{}|{px}", i.caminho), &i.caminho, px, Como::Icone) } else { achar(format!("e|{ext}|{px}"), if i.no_zip { "" } else { &i.caminho }, px, Como::Tipo) };
    q.unwrap_or(Qual::Nosso(if i.pasta { icones::PASTA } else { icones::DOCUMENTO }))
}
fn achar(chave: String, caminho: &str, px: i32, como: Como) -> Option<Qual> {
    GUARDA.with_borrow_mut(|g| {
        if let Some(f) = g.fotos.get(&chave) { return f.clone().map(|f| Qual::Foto(chave, f)); }
        if !g.ligada || !g.pedidas.insert(chave.clone()) { return None; }
        FILA.0.lock().unwrap().push(Tarefa { chave, caminho: caminho.into(), px, como });
        FILA.1.notify_one();
        None
    })
}
/// `entregar` leva o que chegou a linha das janelas; la, `chegou`.
pub fn ligar(entregar: fn(Box<dyn FnOnce() + Send>) -> bool) {
    if GUARDA.with_borrow_mut(|g| std::mem::replace(&mut g.ligada, true)) { return; }
    for _ in 0..(std::thread::available_parallelism().map_or(2, |n| n.get()) / 4).clamp(2, 4) {
        casco::em_outra_linha(move || {
            unsafe { use windows::Win32::System::Threading::*; let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
            loop {
                let t = { let mut f = FILA.0.lock().unwrap(); loop { if let Some(t) = f.pop() { break t; } f = FILA.1.wait(f).unwrap(); } };
                let f = fazer(&t);
                if !entregar(Box::new(move || chegou(t.chave, f))) { return; }
            }
        });
    }
}
fn fazer(t: &Tarefa) -> Option<Foto> {
    let r = match t.como { Como::Icone => casco::so_icone(&t.caminho, t.px), Como::Tipo => (!t.caminho.is_empty()).then(|| casco::so_icone(&t.caminho, t.px)).flatten().or_else(|| casco::icone_do_tipo(t.chave.split('|').nth(1).unwrap_or(""), t.px)), Como::Retrato => casco::retrato(&t.caminho, t.px, false), Como::SoGuardado => casco::retrato(&t.caminho, t.px, true) };
    r.filter(|r| r.0 > 0).map(|(w, h, pontos)| Foto { w, h, pontos, retrato: matches!(t.como, Como::Retrato | Como::SoGuardado) })
}
fn chegou(chave: String, f: Option<Foto>) {
    GUARDA.with_borrow_mut(|g| {
        g.pedidas.remove(&chave);
        g.peso += f.as_ref().map_or(0, |f| f.pontos.len());
        g.ordem.push_back(chave.clone());
        g.fotos.insert(chave, f.map(Rc::new));
        while g.peso > MAXIMO && g.ordem.len() > 1 { let v = g.ordem.pop_front().unwrap(); if let Some(Some(f)) = g.fotos.remove(&v) { g.peso -= f.pontos.len().min(g.peso); } }
    });
    super::janela::redesenhar_todas();
}
/// Mudou de pasta: o que ainda nao comecou nao interessa mais.
pub fn esquecer() { let v = std::mem::take(&mut *FILA.0.lock().unwrap()); GUARDA.with_borrow_mut(|g| for t in v { g.pedidas.remove(&t.chave); }); }
/// Sem janela aberta, devolve a memoria.
pub fn soltar() { GUARDA.with_borrow_mut(|g| { g.fotos.clear(); g.ordem.clear(); g.peso = 0; }); }
/// Para as fotos: carrega na hora o que esta lista pediria.
pub fn ja(v: &[Item], tam: f32, k: f32) {
    GUARDA.with_borrow_mut(|g| g.ligada = true);
    for _ in 0..2 { for i in v { pegar(i, tam, k); } for t in std::mem::take(&mut *FILA.0.lock().unwrap()) { let f = fazer(&t); GUARDA.with_borrow_mut(|g| { g.pedidas.remove(&t.chave); g.fotos.insert(t.chave, f.map(Rc::new)); }); } }
}
