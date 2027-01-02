//! O nosso aviso, no lugar da caixa de erro do Windows: um cartao no meio do monitor principal, com icone, titulo, uma frase e botoes.
use crate::idioma::tr;
use crate::bar::{self, CASA, ajustes, dock};
use crate::casco;
use crate::snap::peca::{self, Botoes, E, HALO, Jan, Molde, Peca};
use crate::snap::tomada::{Monitor, alt, larg};
use crate::tela::*;
use std::collections::VecDeque;
use std::sync::Mutex;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const LARGO: f32 = 328.0; const MARGEM: f32 = 20.0; const DENTRO: f32 = LARGO - MARGEM * 2.0;
const ICONE: f32 = 52.0; const DO_TITULO: f32 = 20.0; const DO_TEXTO: f32 = 17.0; const BOTAO: f32 = 32.0; const VAO: f32 = 8.0;
const CUIDADO: &str = "Y|M10.1,3.5A2.2,2.2 0 0 1 13.9,3.5L22.3,18.1A2.2,2.2 0 0 1 20.4,21.4H3.6A2.2,2.2 0 0 1 1.7,18.1Z;M~2.3|M12,8.6V13.6;M|M12,16.2A1.35,1.35 0 1 1 11.99,16.2Z";

pub struct Botao { texto: &'static str, acao: Option<Box<dyn FnOnce() + Send>> }
/// So fecha o aviso.
pub fn fecha(texto: &'static str) -> Botao { Botao { texto, acao: None } }
/// Fecha e faz, em outra linha.
pub fn faz(texto: &'static str, f: impl FnOnce() + Send + 'static) -> Botao { Botao { texto, acao: Some(Box::new(f)) } }

struct Pedido { titulo: String, texto: String, botoes: Vec<Botao> }
impl Pedido { fn e(&self, t: &(String, String)) -> bool { self.titulo == t.0 && self.texto == t.1 } }
struct Estado { viva: bool, janela: isize, agora: Option<(String, String)>, fila: VecDeque<Pedido> }
static ESTADO: Mutex<Estado> = Mutex::new(Estado { viva: false, janela: 0, agora: None, fila: VecDeque::new() });
/// Quantos esperam a vez. Muitos erros juntos nao viram uma fila sem fim.
const ESPERAM: usize = 3;

/// De qualquer linha, sem esperar. O primeiro botao e o principal; sem nenhum, "OK". O mesmo aviso so volta para a frente.
pub fn mostrar(titulo: &str, texto: &str, botoes: Vec<Botao>) {
    let p = Pedido { titulo: titulo.into(), texto: texto.into(), botoes: if botoes.is_empty() { vec![fecha("OK")] } else { botoes } };
    let mut e = ESTADO.lock().unwrap();
    if e.agora.as_ref().is_some_and(|a| p.e(a)) { let j = e.janela; if j == 0 || peca::entregar_a(j, Box::new(move || { crate::janela::bipe(); Jan(j).mostrar(true); })) { return; } }
    if e.fila.len() >= ESPERAM || e.fila.iter().any(|f| f.titulo == p.titulo && f.texto == p.texto) { return; }
    e.fila.push_back(p);
    if !std::mem::replace(&mut e.viva, true) { casco::em_outra_linha(rodar); }
}
/// Um de cada vez, ate a fila acabar.
fn rodar() {
    loop {
        let p = {
            let mut e = ESTADO.lock().unwrap();
            (e.janela, e.agora) = (0, None);
            let Some(p) = e.fila.pop_front() else { e.viva = false; return };
            e.agora = Some((p.titulo.clone(), p.texto.clone()));
            p
        };
        let (Some(m), Ok(c)) = (dock::principal(), Cartao::novo(p)) else { continue };
        let (onde, k) = lugar(&m, c.alto);
        let Ok(j) = peca::abrir(Molde { titulo: c.nome.clone(), onde, k, foco: true, oculta: false, casa: CASA, ..Default::default() }, c) else { continue };
        ESTADO.lock().unwrap().janela = j.0;
        j.pintar_ja();
        crate::janela::bipe();
        j.mostrar(true);
        unsafe { let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); peca::drenar(); } }
    }
}
/// No meio do monitor; numa tela pequena, encolhe para caber inteiro.
fn lugar(m: &Monitor, alto: f32) -> (RECT, f32) {
    let (w, h) = (LARGO + HALO * 2.0, alto + HALO * 2.0);
    let k = m.k.min(larg(m.area) as f32 / w).min(alt(m.area) as f32 / h);
    let (l, a) = ((w * k).ceil() as i32, (h * k).ceil() as i32);
    let (x, y) = (m.area.left + (larg(m.area) - l) / 2, m.area.top + (alt(m.area) - a) / 2);
    (RECT { left: x, top: y, right: x + l, bottom: y + a }, k)
}
/// Um nome comprido perde o meio: o comeco e a terminacao ficam.
pub fn encurtar(n: &str) -> String {
    let l: Vec<char> = n.chars().collect();
    if l.len() <= 64 { return n.into(); }
    format!("{}…{}", l[..40].iter().collect::<String>().trim_end(), l[l.len() - 20..].iter().collect::<String>().trim_start())
}

struct Cartao { nome: String, titulo: Vec<String>, texto: Vec<String>, botoes: Vec<Botao>, /** Um embaixo do outro, quando nao cabem lado a lado. */ pilha: bool, alto: f32, qual: usize, /** O Enter que abriu o arquivo ainda pode estar apertado: ele nao fecha o aviso. */ solto: bool, b: Botoes<usize> }
pub fn soltas() -> bool { unsafe { GetAsyncKeyState(VK_RETURN.0 as i32) >= 0 && GetAsyncKeyState(VK_SPACE.0 as i32) >= 0 } }
impl Cartao {
    fn novo(p: Pedido) -> windows::core::Result<Cartao> {
        let d = Tela::nova(false)?;
        let titulo = d.quebrar_de(&p.titulo, DENTRO - 2.0, 15.0, 5, true);
        let texto = if p.texto.is_empty() { vec![] } else { d.quebrar_em(&p.texto, DENTRO - 2.0, 12.5, 6) };
        let n = p.botoes.len();
        let cada = (DENTRO - VAO * (n - 1) as f32) / n as f32;
        let pilha = n > 2 || p.botoes.iter().any(|b| d.medida(b.texto, 13.0, false) + 24.0 > cada);
        let filas = if pilha { n } else { 1 } as f32;
        let alto = MARGEM + ICONE + 12.0 + titulo.len() as f32 * DO_TITULO + if texto.is_empty() { 0.0 } else { 6.0 + texto.len() as f32 * DO_TEXTO } + 18.0 + filas * BOTAO + (filas - 1.0) * VAO + MARGEM;
        Ok(Cartao { nome: p.titulo, titulo, texto, botoes: p.botoes, pilha, alto, qual: 0, solto: soltas(), b: Default::default() })
    }
    fn usar(&mut self, j: Jan, i: usize) { let f = self.botoes[i].acao.take(); j.fechar(); if let Some(f) = f { casco::em_outra_linha(f); } }
}
impl Peca for Cartao {
    fn pintar(&mut self, d: &Tela, _: f32, _: f32) {
        let t = ajustes::tema();
        let c = area(HALO, HALO, LARGO, self.alto);
        bar::fundo(d, c, 20.0);
        d.colorido(CUIDADO, area(c.x + (LARGO - ICONE) / 2.0, c.y + MARGEM, ICONE, ICONE));
        let (x, mut y) = (c.x + MARGEM, c.y + MARGEM + ICONE + 12.0);
        for l in &self.titulo { d.texto(l, area(x, y, DENTRO, DO_TITULO), 15.0, true, Lado::Meio, t.texto); y += DO_TITULO; }
        y += 6.0;
        for l in &self.texto { d.texto(l, area(x, y, DENTRO, DO_TEXTO), 12.5, false, Lado::Meio, t.fraco); y += DO_TEXTO; }
        self.b.v.clear();
        let n = self.botoes.len();
        let cada = if self.pilha { DENTRO } else { (DENTRO - VAO * (n - 1) as f32) / n as f32 };
        let base = c.y + c.h - MARGEM - BOTAO;
        for (i, b) in self.botoes.iter().enumerate() {
            // O principal: a direita ou, na pilha, em cima.
            let volta = (n - 1 - i) as f32;
            let a = if self.pilha { area(x, base - volta * (BOTAO + VAO), cada, BOTAO) } else { area(x + volta * (cada + VAO), base, cada, BOTAO) };
            peca::pilula(d, &t, a, b.texto, (i == self.qual).then_some(t.destaque), self.b.sobre == Some(i), true);
            self.b.v.push((a, i, ""));
        }
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => if !self.b.mover(x, y) { return true; },
            E::Saiu => if !self.b.sair() { return true; },
            E::Desce(x, y, _) => { self.b.descer(x, y); return true; }
            E::Sobe(x, y) => { if let Some(i) = self.b.subir(x, y) { self.usar(j, i); } return true; }
            E::Tecla(k @ (VK_TAB | VK_LEFT | VK_RIGHT)) => {
                // Lado a lado, o principal e o da direita: a seta da esquerda segue a ordem.
                let n = self.botoes.len();
                let volta = k == VK_RIGHT || k == VK_TAB && peca::apertada(VK_SHIFT);
                self.qual = (self.qual + if volta { n - 1 } else { 1 }) % n;
            }
            E::Tecla(VK_RETURN | VK_SPACE) => { if self.solto { self.usar(j, self.qual); } return true; }
            E::Solta(VK_RETURN | VK_SPACE) => { self.solto = true; return true; }
            E::Foco(true) => { self.solto = soltas(); return true; }
            E::Tecla(VK_ESCAPE) | E::Fechar => { j.fechar(); return true; }
            E::Cru(WM_DISPLAYCHANGE, ..) => if let Some(m) = dock::principal() { let (r, k) = lugar(&m, self.alto); j.escala(k); j.por(r); },
            E::Cru(WM_DESTROY, ..) => { unsafe { PostQuitMessage(0); } return true; }
            E::Tema => {}
            _ => return false,
        }
        j.redesenhar();
        true
    }
}

pub fn fotos(destino: &str, claro: bool, k: f32) -> windows::core::Result<()> {
    ajustes::SO_LER.store(true, std::sync::atomic::Ordering::SeqCst);
    ajustes::abrir();
    ajustes::mudar("Theme", crate::json::J::Txt(if claro { "Light" } else { "Dark" }.into()));
    let _ = std::fs::create_dir_all(destino);
    let sumiu = tr("O arquivo foi movido, renomeado ou apagado.");
    let longo = "Fotos da viagem de família para a praia no verão de 2026 com todos os primos reunidos (cópia 3).jpg";
    let junto = "IMG_20261231_235959_HDR_PANORAMA_EDITADA_FINAL_VERSAO_DEFINITIVA_AGORA_VAI_0001.jpeg";
    for (caso, nome, texto, botoes) in [
        ("curto", "foto.jpg", sumiu, vec![]), ("longo", longo, sumiu, vec![]), ("junto", junto, tr("Você não tem permissão para abrir este arquivo."), vec![]),
        ("dois", "planilha.xlsx", "O sistema não pode acessar o arquivo porque ele já está sendo usado por outro processo.", vec![fecha("OK"), fecha(tr("Abrir com…"))]),
        ("tres", "notas.txt", sumiu, vec![fecha(tr("Abrir")), fecha("Escolher outro programa"), fecha(tr("Cancelar"))]),
    ] {
        let mut c = Cartao::novo(Pedido { titulo: casco::nao_abriu(nome), texto: texto.into(), botoes: if botoes.is_empty() { vec![fecha("OK")] } else { botoes } })?;
        let (w, h) = (LARGO + HALO * 2.0, c.alto + HALO * 2.0);
        peca::foto(&format!("{destino}\\aviso-{caso}-{}-{k}.bmp", if claro { "claro" } else { "escuro" }), &mut c, w, h, k, if claro { 0xFF9AA5B1 } else { 0xFF10202E })?;
    }
    let p = crate::ajustes::PERGUNTA;
    let mut c = Cartao::novo(Pedido { titulo: tr(p.0).into(), texto: tr(p.1).into(), botoes: vec![fecha(tr("Abrir junto")), fecha(tr("Agora não"))] })?;
    let alto = c.alto + HALO * 2.0;
    peca::foto(&format!("{destino}\\aviso-inicio-{}-{k}.bmp", if claro { "claro" } else { "escuro" }), &mut c, LARGO + HALO * 2.0, alto, k, if claro { 0xFF9AA5B1 } else { 0xFF10202E })?;
    crate::com_qual::fotos(destino, claro, k)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn o_nome_perde_o_meio() {
        assert_eq!(encurtar("foto.jpg"), "foto.jpg");
        let n = encurtar(&format!("{}.jpeg", "é".repeat(200)));
        assert!(n.chars().count() == 61 && n.contains('…') && n.ends_with(".jpeg"));
    }
    #[test] fn sempre_no_meio_e_inteiro() {
        let m = |w, h, k| { let area = RECT { left: 0, top: 0, right: w, bottom: h }; Monitor { h: 0, area, livre: area, k } };
        let (r, k) = lugar(&m(1920, 1080, 1.5), 240.0);
        assert_eq!((k, r.left + r.right, r.top + r.bottom), (1.5, 1920, 1080));
        let (r, k) = lugar(&m(800, 400, 2.0), 300.0);
        assert!(k < 2.0 && r.top >= 0 && r.bottom <= 400 && r.left >= 0);
    }
}
