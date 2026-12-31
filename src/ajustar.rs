//! A janela de ajustes: o papel de parede, com galeria, e as telas, com o mapa dos monitores.
use crate::ajustes::{TESTE, tema_claro};
use crate::casco;
use crate::janela::{self, FIGURA, Fazer, PASTA, TELA, em_paginas, provar};
use crate::menu::{self, HALO, entregar_desenho, item, moldura};
use crate::papel::{self, Monitor};
use crate::tela::*;
use crate::telas::{self, Ajuste, Caixa, Muda};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const LARGO: f32 = 880.0;
const ALTO: f32 = 690.0;
const LATERAL: f32 = 196.0;
const LETRA: f32 = 12.5;
const LINHA: f32 = 38.0;
const COLUNAS: usize = 4;
const VAO: f32 = 12.0;
const IMAGEM: u32 = WM_APP + 1;
const FAZER: u32 = WM_APP + 2;
const RELER: usize = 1;
const BRANCO: Tinta = tinta(0xFFFFFFFF);
const CORES: [u32; 8] = [0x000000, 0x2B2B2E, 0xFFFFFF, 0x1E3A5F, 0x0A64C8, 0x0E7C7B, 0x5B3A9E, 0x8A2438];
const TEMPOS: [(u32, &str); 7] = [(0, "Desligado"), (60_000, "A cada minuto"), (600_000, "A cada 10 minutos"), (1_800_000, "A cada 30 minutos"), (3_600_000, "A cada hora"), (21_600_000, "A cada 6 horas"), (86_400_000, "Uma vez por dia")];
const GIROS: [&str; 4] = ["Paisagem", "Retrato", "Paisagem invertida", "Retrato invertido"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pagina { Papel, Telas }
#[derive(Clone, PartialEq, Debug)]
enum Toque { Fechar, Pag(Pagina), Alvo(Option<usize>), Encaixe, Cor(usize), Tempo, Embaralhar, Subir, Ir(String), Pasta(usize), Imagem(usize), Monitor(usize), Resolucao, Frequencia, Escala, Giro, Principal, Identificar, Cenarios }
impl Toque { fn abre_lista(&self) -> bool { matches!(self, Toque::Encaixe | Toque::Tempo | Toque::Resolucao | Toque::Frequencia | Toque::Escala | Toque::Giro) } }
struct Arrasto { n: usize, de: (f32, f32), agora: (i32, i32), k: f32 }

struct Painel {
    h: isize, tela: Tela, claro: bool, k: f32, pag: Pagina, sobre: Option<Toque>, nota: String,
    fonte: Option<IDesktopWallpaper>, mons: Vec<Monitor>, papeis: Vec<String>, medidas: HashMap<String, (f64, f64)>, modo: usize, cor: u32, tempo: u32, embaralha: bool, alvo: Option<usize>,
    pasta: String, pastas: Vec<String>, imagens: Vec<String>, rola: f32,
    figs: HashMap<String, Option<ID2D1Bitmap>>, pedidas: RefCell<HashSet<String>>, oficina: Option<Sender<casco::Pedido>>,
    telas: Vec<telas::Tela>, qual: usize, arrasto: Option<Arrasto>,
}
static PAINEL: AtomicIsize = AtomicIsize::new(0);
fn alca(h: isize) -> HWND { HWND(h as *mut _) }
unsafe fn dele<'a>() -> Option<&'a mut Painel> { unsafe { (PAINEL.load(SeqCst) as *mut Painel).as_mut() } }
fn nome(c: &str) -> String { Path::new(c).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| c.into()) }
fn nome_da_pasta(c: &str) -> String { casco::nome_de(c).unwrap_or_else(|| c.into()) }

/// Onde cada caixa cai dentro deste quadro, todas na mesma escala.
fn no_mapa(v: &[Caixa], q: Area) -> (Vec<Area>, f32) {
    let (x, y) = (v.iter().map(|c| c.0).min().unwrap_or(0), v.iter().map(|c| c.1).min().unwrap_or(0));
    let (l, a) = (v.iter().map(|c| c.0 + c.2).max().unwrap_or(1) - x, v.iter().map(|c| c.1 + c.3).max().unwrap_or(1) - y);
    let k = (q.w / l.max(1) as f32).min(q.h / a.max(1) as f32);
    let (ox, oy) = (q.x + (q.w - l as f32 * k) / 2.0, q.y + (q.h - a as f32 * k) / 2.0);
    (v.iter().map(|c| area(ox + (c.0 - x) as f32 * k, oy + (c.1 - y) as f32 * k, c.2 as f32 * k, c.3 as f32 * k)).collect(), k)
}

impl Painel {
    fn novo(h: isize, k: f32, pag: Pagina) -> windows::core::Result<Painel> {
        let mut p = Painel { h, tela: Tela::nova(true)?, claro: tema_claro(), k, pag, sobre: None, nota: String::new(), fonte: papel::fonte(), mons: vec![], papeis: vec![], medidas: HashMap::new(), modo: 0, cor: 0, tempo: 0, embaralha: false, alvo: None, pasta: String::new(), pastas: vec![], imagens: vec![], rola: 0.0, figs: HashMap::new(), pedidas: Default::default(), oficina: None, telas: vec![], qual: 0, arrasto: None };
        p.reler();
        // Comeca na pasta da imagem em uso.
        let daqui = p.papeis.iter().filter_map(|c| Path::new(c).parent()).find(|c| c.is_dir()).map(|c| c.display().to_string());
        // A copia que o Windows guarda nao e uma pasta de imagens.
        let daqui = daqui.filter(|c| !c.to_lowercase().contains(r"\microsoft\windows\themes")).or_else(|| casco::pastas_de_imagens().into_iter().next()).unwrap_or_default();
        p.ir(daqui);
        Ok(p)
    }
    fn reler(&mut self) {
        let antes = self.telas.get(self.qual).map(|t| t.aparelho.clone());
        self.telas = telas::telas();
        self.qual = self.telas.iter().position(|t| Some(&t.aparelho) == antes.as_ref()).unwrap_or(0);
        self.arrasto = None;
        self.mons = papel::monitores(self.fonte.as_ref());
        if self.alvo.is_some_and(|n| n >= self.mons.len()) { self.alvo = None; }
        self.reler_papel();
    }
    fn reler_papel(&mut self) {
        let Some(d) = &self.fonte else { return };
        self.papeis = self.mons.iter().map(|m| papel::atual(d, &m.id).unwrap_or_default()).collect();
        for c in &self.papeis { if !c.is_empty() && !self.medidas.contains_key(c) { if let Some(m) = papel::medida(c) { self.medidas.insert(c.clone(), m); } } }
        let m = papel::modo(d);
        self.modo = papel::MODOS.iter().position(|x| x.0 == m).unwrap_or(0);
        self.cor = papel::cor(d);
        (self.tempo, self.embaralha) = papel::rodizio(d);
    }
    fn ir(&mut self, pasta: String) {
        (self.pastas, self.imagens) = papel::imagens(&pasta);
        self.pasta = pasta;
        self.rola = 0.0;
        let em_uso: HashSet<&String> = self.papeis.iter().collect();
        self.figs.retain(|c, _| em_uso.contains(c));
        self.pedidas.borrow_mut().retain(|c| em_uso.contains(c));
    }
    fn caixas(&self) -> Vec<Caixa> { self.telas.iter().map(|t| (t.x, t.y, t.w as i32, t.h as i32)).collect() }
    fn nome_do_monitor(&self, n: usize) -> String { let a = self.mons[n].area; self.telas.iter().find(|t| (t.x, t.y) == (a.left, a.top)).map_or_else(|| format!("Monitor {}", n + 1), |t| t.nome.clone()) }
    /// Pede a miniatura na primeira vez que ela aparece.
    fn fig(&self, c: &str) -> Option<&ID2D1Bitmap> {
        if let Some(f) = self.figs.get(c) { return f.as_ref(); }
        if let Some(o) = &self.oficina {
            if !c.is_empty() && self.pedidas.borrow_mut().insert(c.into()) {
                let nuvem = std::fs::metadata(c).is_ok_and(|m| m.file_attributes() & 0x441000 != 0);
                let _ = o.send(casco::Pedido { janela: self.h, chave: c.into(), caminho: c.into(), px: 320, miniatura: true, nuvem });
            }
        }
        None
    }
    fn galeria(&self) -> Area { area(HALO + LATERAL + 24.0, HALO + 312.0, LARGO - LATERAL - 48.0, ALTO - 312.0 - 14.0) }
    fn casa(&self) -> (f32, f32) { let w = (self.galeria().w - VAO * (COLUNAS - 1) as f32) / COLUNAS as f32; (w, w * 0.6 + 24.0) }
    fn fundo(&self) -> f32 { let n = (self.pastas.len() + self.imagens.len()).div_ceil(COLUNAS) as f32; (n * (self.casa().1 + VAO) - VAO - self.galeria().h).max(0.0) }
    fn rolar(&mut self, d: f32) { self.rola = (self.rola + d).clamp(0.0, self.fundo()); }

    /// Desenha, se `pinta`, e devolve onde se pode tocar.
    fn montar(&self, pinta: bool) -> Vec<(Area, Toque)> {
        let (d, t) = (&self.tela, tema(self.claro));
        let mut r = vec![];
        let em = |q: &Toque| self.sobre.as_ref() == Some(q);
        let cartao = tinta(if self.claro { 0xB0FFFFFF } else { 0x12FFFFFF });
        if pinta {
            moldura(d, LARGO + HALO * 2.0, ALTO + HALO * 2.0, self.claro);
            d.cortar(area(HALO, HALO, LATERAL, ALTO), || d.cheio(area(HALO + 1.0, HALO + 1.0, LATERAL + 20.0, ALTO - 2.0), 11.0, tinta(if self.claro { 0x0C000000 } else { 0x0AFFFFFF })));
            d.texto("Ajustes", area(HALO + 22.0, HALO + 22.0, LATERAL - 40.0, 26.0), 16.0, true, Lado::Esq, t.texto);
        }
        for (i, (p, texto, icone)) in [(Pagina::Papel, "Papel de parede", FIGURA), (Pagina::Telas, "Telas", TELA)].into_iter().enumerate() {
            let a = area(HALO + 12.0, HALO + 64.0 + i as f32 * 40.0, LATERAL - 24.0, 36.0);
            if pinta {
                let aqui = self.pag == p;
                if aqui { d.cheio(a, 9.0, t.destaque); } else if em(&Toque::Pag(p)) { d.cheio(a, 9.0, t.sobre); }
                d.colorido(icone, area(a.x + 10.0, a.y + 8.0, 20.0, 20.0));
                d.texto(texto, area(a.x + 40.0, a.y, a.w - 48.0, a.h), 13.0, false, Lado::Esq, if aqui { BRANCO } else { t.texto });
            }
            r.push((a, Toque::Pag(p)));
        }
        let (x, w, y) = (HALO + LATERAL + 24.0, LARGO - LATERAL - 48.0, HALO);
        let f = area(HALO + LARGO - 42.0, HALO + 14.0, 28.0, 28.0);
        if pinta {
            let e = em(&Toque::Fechar);
            if e { d.cheio(f, 14.0, tinta(0xFFC42B1C)); }
            d.simbolo("\u{E8BB}", f, 10.0, if e { BRANCO } else { t.fraco });
            d.texto(if self.pag == Pagina::Papel { "Papel de parede" } else { "Telas" }, area(x, y + 20.0, 300.0, 30.0), 20.0, true, Lado::Esq, t.texto);
            if !self.nota.is_empty() { d.texto(&self.nota, area(x + 200.0, y + 20.0, w - 250.0, 30.0), 12.0, false, Lado::Dir, tinta(if self.claro { 0xFFC42B1C } else { 0xFFFF8A80 })); }
        }
        r.push((f, Toque::Fechar));
        // Uma linha de cartao: nome a esquerda e o valor, com a seta de quem abre uma lista.
        let linha = |r: &mut Vec<(Area, Toque)>, a: Area, i: usize, nome: &str, valor: &str, q: Option<Toque>| {
            if pinta {
                let e = q.as_ref().is_some_and(em);
                if e { d.cheio(a, 10.0, t.sobre); } else if i > 0 { d.linha(a.x + 12.0, a.y, a.w - 24.0, t.sobre); }
                d.texto(nome, area(a.x + 12.0, a.y, 150.0, a.h), LETRA, false, Lado::Esq, t.texto);
                if q.as_ref().is_some_and(|q| q.abre_lista()) { d.simbolo("\u{E70D}", area(a.x + a.w - 24.0, a.y, 12.0, a.h), 8.0, t.fraco); d.texto(valor, area(a.x + 120.0, a.y, a.w - 120.0 - 32.0, a.h), LETRA, false, Lado::Dir, t.fraco); }
            }
            if let Some(q) = q { r.push((a, q)); }
        };
        let chave = |a: Area, ligada: bool, serve: bool| if pinta {
            let p = area(a.x + a.w - 48.0, a.y + (a.h - 20.0) / 2.0, 36.0, 20.0);
            let c = if ligada { t.destaque } else { tinta(if self.claro { 0x30000000 } else { 0x40FFFFFF }) };
            d.cheio(p, 10.0, if serve { c } else { Tinta { a: c.a * 0.5, ..c } });
            d.bola(p.x + if ligada { 26.0 } else { 10.0 }, p.y + 10.0, 8.0, BRANCO);
        };
        let botao = |r: &mut Vec<(Area, Toque)>, a: Area, nome: &str, aceso: bool, q: Toque| {
            if pinta { let e = em(&q); d.cheio(a, 8.0, if aceso { t.destaque } else { t.sobre }); if e && !aceso { d.cheio(a, 8.0, t.sobre); } d.texto(nome, area(a.x + 8.0, a.y, a.w - 16.0, a.h), LETRA, false, Lado::Meio, if aceso { BRANCO } else { t.texto }); }
            r.push((a, q));
        };
        if self.pag == Pagina::Papel {
            // Os monitores, com o papel de cada um do jeito que ele aparece.
            let q = area(x, y + 64.0, 270.0, LINHA * 4.0);
            let v: Vec<Caixa> = self.mons.iter().map(|m| (m.area.left, m.area.top, m.area.right - m.area.left, m.area.bottom - m.area.top)).collect();
            if pinta { d.cheio(q, 10.0, cartao); }
            let (areas, k) = no_mapa(&v, q.folga(-14.0));
            let todos = janela::todos(&self.mons);
            for (n, a) in areas.iter().enumerate() {
                let a = a.folga(-1.5);
                if pinta { self.previa(n, a, k, todos); d.contorno(a.folga(1.5), 4.0, if self.alvo.is_none_or(|x| x == n) { t.destaque } else { tinta(0x50808080) }, if self.alvo.is_none_or(|x| x == n) { 2.0 } else { 1.0 }); }
                r.push((a, Toque::Alvo(Some(n))));
            }
            let c = area(q.x + q.w + 12.0, q.y, w - q.w - 12.0, q.h);
            if pinta { d.cheio(c, 10.0, cartao); }
            let l = |i: usize| area(c.x, c.y + i as f32 * LINHA, c.w, LINHA);
            linha(&mut r, l(0), 0, "Encaixe", papel::MODOS[self.modo].1, Some(Toque::Encaixe));
            linha(&mut r, l(1), 1, "Cor do fundo", "", None);
            for (i, cor) in CORES.iter().enumerate() {
                let a = area(c.x + c.w - 12.0 - (CORES.len() - i) as f32 * 25.0 + 3.0, c.y + LINHA + 8.0, 22.0, 22.0);
                if pinta {
                    if self.cor == *cor || em(&Toque::Cor(i)) { d.contorno(a, 11.0, if self.cor == *cor { t.destaque } else { t.fraco }, 2.0); }
                    d.cheio(a.folga(-3.5), 7.5, tinta(0xFF000000 | cor));
                    d.contorno(a.folga(-3.5), 7.5, tinta(0x60808080), 1.0);
                }
                r.push((a, Toque::Cor(i)));
            }
            linha(&mut r, l(2), 2, "Trocar sozinho", TEMPOS.iter().find(|x| x.0 == self.tempo).map_or("Outro intervalo", |x| x.1), Some(Toque::Tempo));
            linha(&mut r, l(3), 3, "Em ordem aleatória", "", (self.tempo > 0).then_some(Toque::Embaralhar));
            chave(l(3), self.embaralha && self.tempo > 0, self.tempo > 0);
            // Para quem vale a proxima imagem.
            let mut bx = x;
            let y = y + 228.0;
            if self.mons.len() > 1 {
                for (texto, a) in std::iter::once(("Todos os monitores".to_string(), None)).chain((0..self.mons.len()).map(|n| (self.nome_do_monitor(n), Some(n)))) {
                    let bw = d.medida(&texto, LETRA, false).ceil().min(170.0) + 26.0;
                    if bx + bw > x + w { break; }
                    botao(&mut r, area(bx, y, bw, 28.0), &texto, self.alvo == a, Toque::Alvo(a));
                    bx += bw + 8.0;
                }
            }
            // A galeria: onde se esta, para onde ir e as imagens.
            let y = y + 42.0;
            let sobe = Path::new(&self.pasta).parent().is_some();
            if sobe { let a = area(x, y, 28.0, 28.0); if pinta { d.cheio(a, 8.0, t.sobre); if em(&Toque::Subir) { d.cheio(a, 8.0, t.sobre); } d.simbolo("\u{E74A}", a, 11.0, t.texto); } r.push((a, Toque::Subir)); }
            let mut bx = x + w;
            let mut idas: Vec<String> = casco::pastas_de_imagens();
            idas.push(format!(r"{}\Web\Wallpaper", std::env::var("SystemRoot").unwrap_or_default()));
            for (i, p) in idas.into_iter().enumerate().rev() {
                let texto = if i == 2 { "Do Windows".to_string() } else { nome_da_pasta(&p) };
                let bw = d.medida(&texto, LETRA, false).ceil() + 26.0;
                bx -= bw;
                botao(&mut r, area(bx, y, bw, 28.0), &texto, self.pasta.eq_ignore_ascii_case(&p), Toque::Ir(p));
                bx -= 8.0;
            }
            if pinta { let tx = if sobe { x + 38.0 } else { x }; d.texto(&nome_da_pasta(&self.pasta), area(tx, y, bx - tx - 8.0, 28.0), 14.0, true, Lado::Esq, t.texto); }
            let g = self.galeria();
            let (cw, ch) = self.casa();
            let casas = |r: &mut Vec<(Area, Toque)>| for n in 0..self.pastas.len() + self.imagens.len() {
                let a = area(g.x + (n % COLUNAS) as f32 * (cw + VAO), g.y + (n / COLUNAS) as f32 * (ch + VAO) - self.rola, cw, ch);
                if a.y + a.h < g.y || a.y > g.y + g.h { continue; }
                let (caminho, q) = if n < self.pastas.len() { (&self.pastas[n], Toque::Pasta(n)) } else { let i = n - self.pastas.len(); (&self.imagens[i], Toque::Imagem(i)) };
                if pinta {
                    let m = area(a.x, a.y, a.w, a.h - 24.0);
                    let e = em(&q);
                    if n < self.pastas.len() { d.cheio(m, 9.0, if e { t.sobre } else { cartao }); d.colorido(PASTA, area(m.x + (m.w - 46.0) / 2.0, m.y + (m.h - 46.0) / 2.0, 46.0, 46.0)); }
                    else {
                        match self.fig(caminho) { Some(b) => d.preencher(b, m, 9.0), None => d.cheio(m, 9.0, cartao) }
                        let uso = match self.alvo { Some(k) => self.papeis.get(k).is_some_and(|p| p.eq_ignore_ascii_case(caminho)), None => self.papeis.iter().any(|p| p.eq_ignore_ascii_case(caminho)) };
                        if uso { d.contorno(m.folga(1.0), 10.0, t.destaque, 3.0); d.bola(m.x + m.w - 15.0, m.y + 15.0, 9.0, t.destaque); d.simbolo("\u{E73E}", area(m.x + m.w - 24.0, m.y + 6.0, 18.0, 18.0), 10.0, BRANCO); }
                        else if e { d.contorno(m.folga(1.0), 10.0, t.fraco, 2.0); }
                    }
                    d.texto(&if n < self.pastas.len() { nome_da_pasta(caminho) } else { nome(caminho) }, area(a.x + 2.0, m.y + m.h + 3.0, a.w - 4.0, 18.0), 11.5, false, Lado::Meio, if e { t.texto } else { t.fraco });
                }
                // So a parte a vista responde ao mouse.
                let (cima, baixo) = (a.y.max(g.y), (a.y + a.h).min(g.y + g.h));
                r.push((area(a.x, cima, a.w, baixo - cima), q));
            };
            if pinta {
                d.cortar(g.folga(2.0), || casas(&mut r));
                if self.pastas.is_empty() && self.imagens.is_empty() { d.texto("Nenhuma imagem nesta pasta", area(g.x, g.y, g.w, 120.0), 13.0, false, Lado::Meio, t.fraco); }
                let f = self.fundo();
                if f > 0.0 { let h = (g.h * g.h / (g.h + f)).max(30.0); d.cheio(area(g.x + g.w + 8.0, g.y + (g.h - h) * self.rola / f, 5.0, h), 2.5, tinta(if self.claro { 0x40000000 } else { 0x50FFFFFF })); }
            } else { casas(&mut r); }
            return r;
        }
        let q = area(x, y + 64.0, w, 250.0);
        if pinta { d.cheio(q, 10.0, cartao); if self.telas.len() > 1 { d.texto("Arraste um monitor para mudar a posição dele", area(q.x, q.y + q.h - 26.0, q.w, 20.0), 11.5, false, Lado::Meio, t.fraco); } }
        let (mut areas, k) = no_mapa(&self.caixas(), area(q.x + 60.0, q.y + 22.0, q.w - 120.0, q.h - 56.0));
        if let Some(a) = &self.arrasto { if let (Some(c), Some(t)) = (areas.get_mut(a.n), self.telas.get(a.n)) { c.x += (a.agora.0 - t.x) as f32 * k; c.y += (a.agora.1 - t.y) as f32 * k; c.x = c.x.clamp(q.x, (q.x + q.w - c.w).max(q.x)); c.y = c.y.clamp(q.y, (q.y + q.h - c.h).max(q.y)); } }
        // O escolhido por cima, tambem para o mouse.
        let ordem: Vec<usize> = (0..self.telas.len()).filter(|n| *n != self.qual).chain((self.qual < self.telas.len()).then_some(self.qual)).collect();
        if pinta { for n in &ordem {
            let (a, m, aqui) = (areas[*n].folga(-1.5), &self.telas[*n], *n == self.qual);
            d.ladrilho(a, 6.0, if aqui { (0xFF3D9BFF, 0xFF0A6FE0) } else if self.claro { (0xFFB9C0CA, 0xFF9AA3B0) } else { (0xFF5A616C, 0xFF444A54) });
            if em(&Toque::Monitor(*n)) && !aqui { d.contorno(a, 6.0, t.fraco, 1.5); }
            // A barra do principal, como no Mac.
            if m.principal { d.cheio(area(a.x + 6.0, a.y + 5.0, a.w - 12.0, 4.0), 2.0, tinta(0xE0FFFFFF)); }
            let meio = a.y + a.h / 2.0;
            d.texto(&(n + 1).to_string(), area(a.x, meio - 30.0, a.w, 28.0), 22.0, true, Lado::Meio, BRANCO);
            d.texto(&m.nome, area(a.x + 3.0, meio, a.w - 6.0, 16.0), 11.0, false, Lado::Meio, BRANCO);
            d.texto(&format!("{} × {}", m.w, m.h), area(a.x + 3.0, meio + 15.0, a.w - 6.0, 15.0), 10.5, false, Lado::Meio, tinta(0xC0FFFFFF));
        } }
        for n in ordem.iter().rev() { r.push((areas[*n], Toque::Monitor(*n))); }
        let Some(m) = self.telas.get(self.qual) else { return r };
        let y = q.y + q.h + 14.0;
        if pinta { d.texto(&format!("{}. {}", self.qual + 1, m.nome), area(x + 2.0, y, w, 24.0), 14.0, true, Lado::Esq, t.texto); }
        let c = area(x, y + 30.0, w, LINHA * 5.0);
        if pinta { d.cheio(c, 10.0, cartao); }
        let l = |i: usize| area(c.x, c.y + i as f32 * LINHA, c.w, LINHA);
        let maior = m.resolucoes().first() == Some(&(m.w, m.h));
        linha(&mut r, l(0), 0, "Resolução", &format!("{} × {}{}", m.w, m.h, if maior { " (a maior)" } else { "" }), Some(Toque::Resolucao));
        linha(&mut r, l(1), 1, "Frequência", &format!("{} Hz", m.hz), Some(Toque::Frequencia));
        let e = m.escalas.iter().find(|e| e.0 == m.escala);
        linha(&mut r, l(2), 2, "Escala do texto e dos apps", "", None);
        linha(&mut r, l(2), 2, "", &e.map_or("Não disponível".into(), |e| format!("{}%{}", e.1, if e.0 == 0 { " (recomendada)" } else { "" })), Some(Toque::Escala));
        linha(&mut r, l(3), 3, "Orientação", GIROS.get(m.giro as usize).unwrap_or(&""), Some(Toque::Giro));
        linha(&mut r, l(4), 4, "Monitor principal", "", (!m.principal).then_some(Toque::Principal));
        chave(l(4), m.principal, !m.principal);
        let y = c.y + c.h + 14.0;
        botao(&mut r, area(x, y, 190.0, 32.0), "Identificar os monitores", false, Toque::Identificar);
        if unsafe { FindWindowW(w!("MacTV"), None) }.is_ok() { botao(&mut r, area(x + 198.0, y, 170.0, 32.0), "Cenários de telas…", false, Toque::Cenarios); }
        r
    }
    /// O papel deste monitor em miniatura, encaixado como na tela de verdade.
    fn previa(&self, n: usize, a: Area, k: f32, todos: RECT) {
        let d = &self.tela;
        d.cheio(a, 3.0, tinta(0xFF000000 | self.cor));
        let Some(c) = self.papeis.get(n) else { return };
        let (Some(b), Some(m)) = (self.fig(c), self.medidas.get(c)) else { return };
        let (de, para) = papel::encaixe(papel::MODOS[self.modo].0, m.0, m.1, self.mons[n].area, todos);
        let t = unsafe { b.GetSize() };
        let (sx, sy) = (t.width / m.0 as f32, t.height / m.1 as f32);
        let de = area(de.0 as f32 * sx, de.1 as f32 * sy, de.2 as f32 * sx, de.3 as f32 * sy);
        let p = area(a.x + para.0 as f32 * k, a.y + para.1 as f32 * k, para.2 as f32 * k, para.3 as f32 * k);
        d.cortar(a, || {
            if papel::MODOS[self.modo].0 != DWPOS_TILE { d.pedaco(b, de, p); return; }
            let (nx, ny) = ((a.w / p.w.max(4.0)).ceil() as i32, (a.h / p.h.max(4.0)).ceil() as i32);
            for i in 0..nx.min(20) { for j in 0..ny.min(20) { d.pedaco(b, de, area(p.x + i as f32 * p.w, p.y + j as f32 * p.h, p.w, p.h)); } }
        });
    }
    fn achar(&self, l: LPARAM) -> (Option<Toque>, (f32, f32)) {
        let p = ((l.0 as i16) as f32 / self.k, ((l.0 >> 16) as i16) as f32 / self.k);
        (self.montar(false).into_iter().find(|a| a.0.tem(p.0, p.1)).map(|a| a.1), p)
    }
    /// As opcoes de uma linha que abre lista.
    fn lista(&self, q: &Toque) -> Vec<menu::Item> {
        let i = |texto: String, marcado, n| item("", texto, marcado, Fazer::Escolha(n));
        match q {
            Toque::Encaixe => papel::MODOS.iter().enumerate().map(|(n, m)| i(m.1.into(), n == self.modo, n)).collect(),
            Toque::Tempo => TEMPOS.iter().enumerate().map(|(n, m)| i(m.1.into(), m.0 == self.tempo, n)).collect(),
            _ => {
                let Some(m) = self.telas.get(self.qual) else { return vec![] };
                match q {
                    Toque::Resolucao => em_paginas(m.resolucoes().iter().enumerate().map(|(n, r)| i(format!("{} × {}", r.0, r.1), *r == (m.w, m.h), n)).collect(), 12),
                    Toque::Frequencia => m.frequencias().iter().enumerate().map(|(n, h)| i(format!("{h} Hz"), *h == m.hz, n)).collect(),
                    Toque::Escala => m.escalas.iter().enumerate().map(|(n, e)| menu::Item { ponta: if e.0 == 0 { "Recomendada".into() } else { String::new() }, ..i(format!("{}%", e.1), e.0 == m.escala, n) }).collect(),
                    Toque::Giro => GIROS.iter().enumerate().map(|(n, g)| i(g.to_string(), n as u32 == m.giro, n)).collect(),
                    _ => vec![],
                }
            }
        }
    }
    /// No ensaio, so o desenho muda: o papel de parede de verdade fica como esta.
    fn no_papel(&mut self, muda: impl FnOnce(&IDesktopWallpaper) -> bool) {
        if TESTE.load(SeqCst) { return; }
        let Some(d) = self.fonte.clone() else { return };
        self.nota = if muda(&d) { String::new() } else { "O Windows não aceitou essa mudança.".into() };
        self.reler_papel();
        janela::papel_mudou();
    }
}

/// Abre nesta pagina, ou traz para ela a que ja estava aberta.
pub unsafe fn abrir(pag: Pagina) {
    unsafe {
        if let Some(p) = dele() { p.pag = pag; p.sobre = None; pintar(p, None); let _ = SetForegroundWindow(alca(p.h)); return; }
        let Ok(eu) = GetModuleHandleW(None) else { return };
        let classe = if TESTE.load(SeqCst) { w!("MacDesk.Ajustes.Teste") } else { w!("MacDesk.Ajustes") };
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(mensagens), hInstance: eu.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: classe, ..Default::default() });
        let mut c = POINT::default();
        let _ = GetCursorPos(&mut c);
        let m = MonitorFromPoint(c, MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let k = cabe(dx as f32 / 96.0, i.rcWork);
        let (w, h) = medida(k);
        let onde = POINT { x: i.rcWork.left + (i.rcWork.right - i.rcWork.left - w) / 2, y: i.rcWork.top + (i.rcWork.bottom - i.rcWork.top - h) / 2 };
        let Ok(j) = CreateWindowExW(WS_EX_APPWINDOW | WS_EX_LAYERED, classe, w!("Ajustes da área de trabalho"), WS_POPUP | WS_SYSMENU, onde.x, onde.y, w, h, None, None, Some(eu.into()), None) else { return };
        let Ok(mut p) = Painel::novo(j.0 as isize, k, pag) else { let _ = DestroyWindow(j); return };
        p.oficina = Some(casco::oficina(j, IMAGEM));
        PAINEL.store(Box::into_raw(Box::new(p)) as isize, SeqCst);
        if let Some(p) = dele() { pintar(p, Some(onde)); }
        let _ = ShowWindow(j, SW_SHOW);
        let _ = SetForegroundWindow(j);
    }
}
fn medida(k: f32) -> (i32, i32) { (((LARGO + HALO * 2.0) * k).ceil() as i32, ((ALTO + HALO * 2.0) * k).ceil() as i32) }
/// Numa tela pequena ou de pe, a janela inteira encolhe.
fn cabe(k: f32, t: RECT) -> f32 { k.min((t.right - t.left) as f32 / (LARGO + 8.0)).min((t.bottom - t.top) as f32 / (ALTO + 8.0)) }
unsafe fn pintar(p: &Painel, onde: Option<POINT>) { let (w, h) = medida(p.k); unsafe { entregar_desenho(alca(p.h), &p.tela, w, h, p.k, onde, || { p.montar(true); }); } }
/// As telas mudaram: a janela segue inteira na que ela esta.
unsafe fn ajeitar(p: &mut Painel) {
    unsafe {
        let h = alca(p.h);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
        p.k = cabe(GetDpiForWindow(h) as f32 / 96.0, i.rcWork);
        let (t, (w, a), mut r) = (i.rcWork, medida(p.k), RECT::default());
        let _ = GetWindowRect(h, &mut r);
        pintar(p, Some(POINT { x: r.left.min(t.right - w).max(t.left - (HALO * p.k) as i32), y: r.top.min(t.bottom - a).max(t.top - (HALO * p.k) as i32) }));
    }
}

/// Listas e perguntas rodam as mensagens por dentro: o painel nao pode estar em uso enquanto isso, e pode ter fechado depois.
unsafe fn tocar(q: Toque) {
    unsafe {
        let Some(p) = dele() else { return };
        let h = alca(p.h);
        p.nota.clear();
        if q.abre_lista() {
            let v = p.lista(&q);
            if v.is_empty() { return; }
            let r = menu::escolher(v);
            let Some(p) = dele() else { return };
            let _ = SetForegroundWindow(h);
            let Fazer::Escolha(n) = r else { return };
            match q {
                Toque::Encaixe => { p.modo = n; p.no_papel(|d| papel::trocar_modo(d, papel::MODOS[n].0)); }
                Toque::Tempo => { p.tempo = TEMPOS[n].0; let (tempo, emb, pasta, agora) = (p.tempo, p.embaralha, p.pasta.clone(), p.mons.iter().map(|m| m.id.clone()).zip(p.papeis.clone()).collect::<Vec<_>>());
                    if tempo > 0 && p.imagens.len() < 2 && p.pastas.is_empty() { p.reler_papel(); p.nota = "Escolha antes uma pasta com imagens.".into(); }
                    else { p.no_papel(|d| if tempo > 0 { papel::ligar_rodizio(d, &pasta, tempo, emb) } else { agora.iter().fold(true, |r, (id, c)| papel::trocar(d, c, Some(id)) && r) }); } }
                _ => {
                    let Some(m) = p.telas.get(p.qual) else { return };
                    let muda = match q { Toque::Resolucao => m.resolucoes().get(n).map(|r| Muda::Modo(r.0, r.1)), Toque::Frequencia => m.frequencias().get(n).map(|h| Muda::Hz(*h)), Toque::Escala => m.escalas.get(n).map(|e| Muda::Escala(e.0)), _ => Some(Muda::Giro(n as u32)) };
                    let igual = match muda { Some(Muda::Modo(a, b)) => (a, b) == (m.w, m.h), Some(Muda::Hz(h)) => h == m.hz, Some(Muda::Escala(e)) => e == m.escala, Some(Muda::Giro(g)) => g == m.giro, _ => true };
                    if let Some(muda) = muda.filter(|_| !igual) { let a = Ajuste { aparelho: m.aparelho.clone(), muda }; mudar(move || telas::mudar(&a, false), !matches!(muda, Muda::Escala(_))); }
                }
            }
            if let Some(p) = dele() { pintar(p, None); }
            return;
        }
        match q {
            Toque::Fechar => { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); return; }
            Toque::Pag(x) => p.pag = x,
            Toque::Alvo(x) => p.alvo = if p.alvo == x { None } else { x },
            Toque::Cor(i) => { p.cor = CORES[i]; p.no_papel(|d| papel::por_cor(d, CORES[i])); }
            Toque::Embaralhar => { p.embaralha = !p.embaralha; let (t, e) = (p.tempo, p.embaralha); p.no_papel(|d| papel::ajustar_rodizio(d, t, e)); }
            Toque::Subir => if let Some(c) = Path::new(&p.pasta).parent().map(|c| c.display().to_string()) { p.ir(c); },
            Toque::Ir(c) => p.ir(c),
            Toque::Pasta(n) => { let c = p.pastas[n].clone(); p.ir(c); }
            Toque::Imagem(n) => {
                let (c, id) = (p.imagens[n].clone(), p.alvo.map(|n| p.mons[n].id.clone()));
                if let Some(m) = papel::medida(&c) { p.medidas.insert(c.clone(), m); }
                for (i, a) in p.papeis.iter_mut().enumerate() { if p.alvo.is_none_or(|x| x == i) { *a = c.clone(); } }
                p.no_papel(|d| papel::trocar(d, &c, id.as_deref()));
            }
            Toque::Principal => { let a = Ajuste { aparelho: p.telas[p.qual].aparelho.clone(), muda: Muda::Principal }; mudar(move || telas::mudar(&a, false), true); }
            Toque::Identificar => for (n, t) in p.telas.iter().enumerate() { numero(n + 1, t); },
            Toque::Cenarios => { janela::no_mactv(2); }
            _ => {}
        }
        if let Some(p) = dele() { p.sobre = None; pintar(p, None); }
    }
}
unsafe fn mudar(f: impl FnOnce() -> Option<telas::Antes>, grava: bool) {
    unsafe {
        let ok = provar(f, grava);
        if let Some(p) = dele() { p.reler(); if !ok { p.nota = "O Windows não aceitou essa mudança.".into(); } ajeitar(p); }
    }
}
/// O monitor foi solto em outro lugar.
unsafe fn soltar() {
    unsafe {
        let Some(p) = dele() else { return };
        let Some(a) = p.arrasto.take() else { return };
        let v = p.caixas();
        let novas = telas::encaixar(&v, a.n, a.agora, p.telas.iter().position(|t| t.principal).unwrap_or(0));
        if novas == v || a.n >= v.len() { pintar(p, None); return; }
        let lugares: Vec<(String, i32, i32)> = p.telas.iter().zip(&novas).map(|(t, c)| (t.aparelho.clone(), c.0, c.1)).collect();
        for (t, c) in p.telas.iter_mut().zip(&novas) { (t.x, t.y) = (c.0, c.1); }
        pintar(p, None);
        if TESTE.load(SeqCst) { return; }
        mudar(move || telas::arrumar(&lugares, false), true);
    }
}

unsafe extern "system" fn mensagens(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let Some(p) = dele().filter(|p| p.h == h.0 as isize) else { return DefWindowProcW(h, m, w, l) };
        match m {
            IMAGEM => { let c = Box::from_raw(l.0 as *mut casco::Chegada); let b = if c.w > 0 { p.tela.imagem(c.w, c.h, &c.pontos) } else { None }; p.figs.insert(c.chave, b); pintar(p, None); }
            FAZER => if w.0 == 1 { soltar() },
            WM_MOUSEMOVE => {
                let (q, onde) = p.achar(l);
                if let Some(a) = &mut p.arrasto { if let Some(t) = p.telas.get(a.n) { a.agora = (t.x + ((onde.0 - a.de.0) / a.k) as i32, t.y + ((onde.1 - a.de.1) / a.k) as i32); pintar(p, None); } return LRESULT(0); }
                if q != p.sobre { p.sobre = q; pintar(p, None); }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            WM_MOUSELEAVE => if p.arrasto.is_none() && p.sobre.take().is_some() { pintar(p, None); },
            WM_LBUTTONDOWN => match p.achar(l) {
                (Some(Toque::Monitor(n)), de) => {
                    p.qual = n;
                    let k = no_mapa(&p.caixas(), area(0.0, 0.0, LARGO - LATERAL - 48.0 - 120.0, 250.0 - 56.0)).1;
                    if p.telas.len() > 1 { p.arrasto = Some(Arrasto { n, de, agora: (p.telas[n].x, p.telas[n].y), k }); SetCapture(h); }
                    pintar(p, None);
                }
                // Fora dos botoes, a janela inteira serve para arrastar.
                (None, _) => { let _ = ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); }
                _ => {}
            },
            WM_LBUTTONUP => if p.arrasto.is_some() { let _ = ReleaseCapture(); let _ = PostMessageW(Some(h), FAZER, WPARAM(1), LPARAM(0)); } else if let (Some(q), _) = p.achar(l) { if !matches!(q, Toque::Monitor(_)) { tocar(q); } },
            WM_MOUSEWHEEL => if p.pag == Pagina::Papel { p.rolar(-((w.0 >> 16) as i16) as f32 / 120.0 * 90.0); p.sobre = None; pintar(p, None); },
            WM_KEYDOWN => {
                let atras = GetKeyState(VK_SHIFT.0 as i32) < 0;
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE => if p.arrasto.take().is_some() { let _ = ReleaseCapture(); pintar(p, None); } else { tocar(Toque::Fechar); },
                    VK_W if GetKeyState(VK_CONTROL.0 as i32) < 0 => tocar(Toque::Fechar),
                    VK_RETURN | VK_SPACE => if let Some(q) = p.sobre.clone() { if let Toque::Monitor(n) = q { p.qual = n; pintar(p, None); } else { tocar(q); } },
                    VK_NEXT => { p.rolar(p.galeria().h * 0.9); pintar(p, None); }
                    VK_PRIOR => { p.rolar(-p.galeria().h * 0.9); pintar(p, None); }
                    t @ (VK_TAB | VK_DOWN | VK_UP) => {
                        let v = p.montar(false);
                        let atras = t == VK_UP || (t == VK_TAB && atras);
                        let agora = v.iter().position(|a| Some(&a.1) == p.sobre.as_ref());
                        // Perto da borda da galeria, ela rola para mostrar a seguinte.
                        if let Some(Toque::Pasta(_) | Toque::Imagem(_)) = agora.map(|n| &v[n].1) { let g = p.galeria(); let a = v[agora.unwrap_or(0)].0; if !atras && a.y + a.h > g.y + g.h - 40.0 { p.rolar(p.casa().1 + VAO); } else if atras && a.y < g.y + 20.0 { p.rolar(-(p.casa().1 + VAO)); } }
                        let v = p.montar(false);
                        let agora = v.iter().position(|a| Some(&a.1) == p.sobre.as_ref());
                        let n = match agora { None if atras => v.len() - 1, None => 0, Some(n) => (n + if atras { v.len() - 1 } else { 1 }) % v.len() };
                        p.sobre = Some(v[n].1.clone());
                        pintar(p, None);
                    }
                    _ => {}
                }
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => { SetTimer(Some(h), RELER, 500, None); }
            WM_TIMER if w.0 == RELER => { let _ = KillTimer(Some(h), RELER); p.reler(); ajeitar(p); }
            WM_SETTINGCHANGE => { let c = tema_claro(); if c != p.claro { p.claro = c; pintar(p, None); } if w.0 as u32 == SPI_SETDESKWALLPAPER.0 { SetTimer(Some(h), RELER, 500, None); } }
            WM_CLOSE => { let _ = DestroyWindow(h); }
            WM_NCDESTROY => { let p = PAINEL.swap(0, SeqCst) as *mut Painel; if !p.is_null() { drop(Box::from_raw(p)); } }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

// ---- O numero grande em cada monitor ----
unsafe extern "system" fn do_numero(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { if m == WM_TIMER || m == WM_LBUTTONDOWN { let _ = DestroyWindow(h); return LRESULT(0); } DefWindowProcW(h, m, w, l) } }
unsafe fn numero(n: usize, t: &telas::Tela) {
    unsafe {
        let Ok(eu) = GetModuleHandleW(None) else { return };
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(do_numero), hInstance: eu.into(), lpszClassName: w!("MacDesk.Numero"), ..Default::default() });
        let k = (t.h.min(t.w) as f32 / 1080.0).max(1.0);
        let (w, a) = ((300.0 * k) as i32, (210.0 * k) as i32);
        let onde = POINT { x: t.x + (t.w as i32 - w) / 2, y: t.y + (t.h as i32 - a) / 2 };
        let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("MacDesk.Numero"), w!(""), WS_POPUP, onde.x, onde.y, w, a, None, None, Some(eu.into()), None) else { return };
        let Ok(d) = Tela::nova(true) else { return };
        entregar_desenho(h, &d, w, a, k, Some(onde), || {
            d.cheio(area(0.0, 0.0, 300.0, 210.0), 24.0, tinta(0xE6202023));
            d.texto(&n.to_string(), area(0.0, 18.0, 300.0, 120.0), 96.0, true, Lado::Meio, BRANCO);
            d.texto(&t.nome, area(16.0, 146.0, 268.0, 30.0), 18.0, false, Lado::Meio, tinta(0xC0FFFFFF));
        });
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(Some(h), 1, 2500, None);
    }
}

/// Para as fotos: a pagina com todas as miniaturas prontas.
pub fn foto(arquivo: &str, pag: Pagina, claro: bool) -> windows::core::Result<()> {
    let mut p = Painel::novo(0, 1.0, pag)?;
    p.claro = claro;
    for c in p.papeis.iter().chain(p.imagens.iter().take(16)).cloned().collect::<HashSet<_>>() { let b = casco::miniatura(&c, 320).and_then(|(w, h, v)| p.tela.imagem(w, h, &v)); p.figs.insert(c, b); }
    let (w, h) = medida(1.4);
    foto_bmp(arquivo, w, h, |dc, a, b| { let _ = p.tela.pintar(dc, a, b, 1.4, tinta(0xFF5B7C99), || { p.montar(true); }); })
}
