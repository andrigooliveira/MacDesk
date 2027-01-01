//! As Configuracoes: o papel de parede, com galeria, as telas, com o mapa dos monitores, e as paginas em lista de `config.rs`.
use crate::ajustes::{TESTE, tema_claro};
use crate::casco;
use crate::files::campo::{Campo, Fez};
use crate::config::{self, Fim, PAGINAS, Pagina};
use crate::janela::{self, Fazer, PASTA, em_paginas, provar};
use crate::menu::{self, HALO, entregar_desenho, item, moldura};
use crate::papel::{self, Escolha, Monitor};
use crate::tela::*;
use crate::telas::{self, Ajuste, Caixa, Muda};
use std::cell::{Cell, RefCell};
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
const CHEGOU: u32 = WM_APP + 3;
const ICONE: u32 = WM_APP + 4;
const VIVA: usize = 2;
const RELER: usize = 1;
const BRANCO: Tinta = tinta(0xFFFFFFFF);
const CORES: [u32; 8] = [0x000000, 0x2B2B2E, 0xFFFFFF, 0x1E3A5F, 0x0A64C8, 0x0E7C7B, 0x5B3A9E, 0x8A2438];
const TEMPOS: [(u32, &str); 7] = [(0, "Desligado"), (60_000, "A cada minuto"), (600_000, "A cada 10 minutos"), (1_800_000, "A cada 30 minutos"), (3_600_000, "A cada hora"), (21_600_000, "A cada 6 horas"), (86_400_000, "Uma vez por dia")];
const GIROS: [&str; 4] = ["Paisagem", "Retrato", "Paisagem invertida", "Retrato invertido"];

#[derive(Clone, PartialEq, Debug)]
enum Toque { Fechar, Pag(Pagina), Alvo(Option<usize>), Encaixe, Cor(usize), Tempo, Embaralhar, Subir, Ir(String), Pasta(usize), Imagem(usize), Monitor(usize), Resolucao, Frequencia, Escala, Giro, Principal, Identificar, Cenarios, Cfg(config::Ordem) }
impl Toque { fn abre_lista(&self) -> bool { matches!(self, Toque::Encaixe | Toque::Tempo | Toque::Resolucao | Toque::Frequencia | Toque::Escala | Toque::Giro) || matches!(self, Toque::Cfg(o) if o.abre_lista()) } }
struct Arrasto { n: usize, de: (f32, f32), agora: (i32, i32), k: f32 }

struct Painel {
    h: isize, tela: Tela, claro: bool, k: f32, pag: Pagina, sobre: Option<Toque>, nota: String,
    mons: Vec<Monitor>, papeis: Vec<String>, medidas: HashMap<String, (f64, f64)>, modo: usize, cor: u32, tempo: u32, embaralha: bool, alvo: Option<usize>,
    pasta: String, pastas: Vec<String>, imagens: Vec<String>, rola: f32,
    figs: HashMap<String, Option<ID2D1Bitmap>>, pedidas: RefCell<HashSet<String>>, oficina: Option<Sender<casco::Pedido>>,
    telas: Vec<telas::Tela>, qual: usize, arrasto: Option<Arrasto>,
    d: config::Dados, desce: f32, alto: Cell<f32>, lendo: Option<Pagina>, barra: Option<(config::Ordem, Area)>, retratos: RefCell<HashMap<usize, Option<ID2D1Bitmap>>>, ultimo: Option<f32>, /** O que se digita: a senha da rede ou o filtro dos aplicativos. */ campo: RefCell<Campo>, /** O que foi pedido terminou: a proxima leitura ja vale. */ feito: bool, /** Quantas batidas do relogio desde que a pagina abriu. */ batida: u32,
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
        let mut p = Painel { h, tela: Tela::nova(true)?, claro: tema_claro(), k, pag, sobre: None, nota: String::new(), mons: vec![], papeis: vec![], medidas: HashMap::new(), modo: 0, cor: 0, tempo: 0, embaralha: false, alvo: None, pasta: String::new(), pastas: vec![], imagens: vec![], rola: 0.0, figs: HashMap::new(), pedidas: Default::default(), oficina: None, telas: vec![], qual: 0, arrasto: None, d: Default::default(), desce: 0.0, alto: Cell::new(0.0), lendo: None, barra: None, retratos: Default::default(), ultimo: None, campo: Default::default(), feito: false, batida: 0 };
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
        self.mons = papel::monitores();
        if self.alvo.is_some_and(|n| n >= self.mons.len()) { self.alvo = None; }
        self.reler_papel();
    }
    fn reler_papel(&mut self) {
        let d = Escolha::abrir();
        self.papeis = self.mons.iter().map(|m| d.de(&m.id).to_string()).collect();
        for c in &self.papeis { if !c.is_empty() && !self.medidas.contains_key(c) { if let Some(m) = papel::medida(c) { self.medidas.insert(c.clone(), m); } } }
        self.modo = papel::MODOS.iter().position(|x| x.0 == d.modo()).unwrap_or(0);
        (self.cor, self.tempo, self.embaralha) = (d.cor, d.tempo, d.embaralha);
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
            d.texto("Configurações", area(HALO + 22.0, HALO + 22.0, LATERAL - 40.0, 26.0), 16.0, true, Lado::Esq, t.texto);
        }
        for (i, (p, texto, simbolo, cores)) in PAGINAS.into_iter().enumerate() {
            let a = area(HALO + 12.0, HALO + 64.0 + i as f32 * 40.0, LATERAL - 24.0, 36.0);
            if pinta {
                let aqui = self.pag == p;
                if aqui { d.cheio(a, 9.0, t.destaque); } else if em(&Toque::Pag(p)) { d.cheio(a, 9.0, t.sobre); }
                d.azulejo(area(a.x + 9.0, a.y + 7.0, 22.0, 22.0), cores, simbolo);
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
            d.texto(self.pag.nome(), area(x, y + 20.0, 300.0, 30.0), 20.0, true, Lado::Esq, t.texto);
            if !self.nota.is_empty() { d.texto(&self.nota, area(x + 200.0, y + 20.0, w - 250.0, 30.0), 12.0, false, Lado::Dir, tinta(if self.claro { 0xFFC42B1C } else { 0xFFFF8A80 })); }
        }
        r.push((f, Toque::Fechar));
        if self.pag.em_lista() { self.em_lista(pinta, &mut r); return r; }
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
        botao(&mut r, area(x + 198.0, y, 170.0, 32.0), "Cenários de telas…", false, Toque::Cenarios);
        r
    }
    /// Onde rolam as paginas em lista.
    fn vista(&self) -> Area { let topo = if self.pag == Pagina::Apps { 106.0 } else { 62.0 }; area(HALO + LATERAL + 24.0, HALO + topo, LARGO - LATERAL - 48.0, ALTO - topo - 14.0) }
    fn descer(&mut self, d: f32) { self.desce = (self.desce + d).clamp(0.0, (self.alto.get() - self.vista().h).max(0.0)); }
    /// Uma pagina de `config.rs`: cartoes com linhas.
    fn em_lista(&self, pinta: bool, r: &mut Vec<(Area, Toque)>) {
        let (d, t, g) = (&self.tela, tema(self.claro), self.vista());
        let em = |q: &config::Ordem| matches!(&self.sobre, Some(Toque::Cfg(o)) if o == q);
        let cartao = tinta(if self.claro { 0xB0FFFFFF } else { 0x12FFFFFF });
        let trilho = tinta(if self.claro { 0x30000000 } else { 0x40FFFFFF });
        if self.pag == Pagina::Apps && pinta {
            let a = area(g.x, HALO + 62.0, g.w, 32.0);
            d.cheio(a, 9.0, cartao);
            d.simbolo("\u{E721}", area(a.x + 8.0, a.y, 18.0, a.h), 12.0, t.fraco);
            let c = area(a.x + 32.0, a.y, a.w - 184.0, a.h);
            if self.d.filtro.is_empty() { d.texto("Digite para procurar", area(c.x + 3.0, c.y, c.w, c.h), LETRA, false, Lado::Esq, t.fraco); }
            self.em_dia().pintar(d, &t, c, LETRA, true, true, false);
            if !self.d.apps.is_empty() { d.texto(&match config::filtrados(&self.d).len() { 1 => "1 aplicativo".into(), n => format!("{n} aplicativos") }, area(a.x + a.w - 150.0, a.y, 138.0, a.h), 11.5, false, Lado::Dir, t.fraco); }
        }
        // O mesmo botao em centenas de linhas: mede uma vez so.
        let mut medido = (String::new(), 0.0);
        let mut corpo = || {
            let mut y = g.y + 2.0 - self.desce;
            for b in config::montar(self.pag, &self.d) {
                if !b.titulo.is_empty() {
                    if pinta { d.texto(&b.titulo, area(g.x + 2.0, y, g.w, 24.0), 13.0, true, Lado::Esq, t.texto); }
                    if let Some((s, o)) = &b.ponta {
                        let a = area(g.x + g.w - 34.0, y - 2.0, 26.0, 26.0);
                        let q = o.clone().map(Toque::Cfg);
                        if pinta {
                            if o.as_ref().is_some_and(em) { d.bola(a.x + 13.0, a.y + 13.0, 13.0, t.sobre); }
                            if q.is_none() { d.texto("Procurando…", area(a.x - 110.0, y, 104.0, 24.0), 11.5, false, Lado::Dir, t.fraco); }
                            d.simbolo(s, a, 13.0, if q.is_some() { t.texto } else { t.fraco });
                        }
                        if let Some(q) = q { r.push((a, q)); }
                    }
                    y += 28.0;
                }
                let alta = |l: &config::Linha| if l.nota.is_empty() { LINHA } else { 50.0 };
                if !b.linhas.is_empty() && pinta { d.cheio(area(g.x, y, g.w, b.linhas.iter().map(alta).sum()), 10.0, cartao); }
                for (i, l) in b.linhas.iter().enumerate() {
                    let a = area(g.x, y, g.w, alta(l));
                    y += a.h;
                    let pega = match (&l.fim, &l.ordem) {
                        // So o botao responde: a linha inteira desinstalaria sem querer.
                        (Fim::Botao(n), Some(_)) => { if medido.0 != *n { medido = (n.to_string(), d.medida(n, LETRA, false).ceil() + 26.0); } let w = medido.1; area(a.x + a.w - w - 10.0, a.y + (a.h - 26.0) / 2.0, w, 26.0) }
                        (Fim::Senha, Some(_)) => area(a.x + a.w - 96.0, a.y + 6.0, 86.0, 26.0),
                        (Fim::Barra(..), Some(_)) => area(a.x + a.w * 0.42, a.y, a.w * 0.58 - 62.0, a.h),
                        _ => a,
                    };
                    let do_simbolo = area(a.x + 6.0, a.y + (a.h - 30.0) / 2.0, 30.0, 30.0);
                    if let Some(o) = &l.do_simbolo { r.push((do_simbolo, Toque::Cfg(o.clone()))); }
                    if let Some(o) = &l.ordem { r.push((pega, Toque::Cfg(o.clone()))); }
                    // Fora da vista nada se desenha: sao centenas de aplicativos.
                    if !pinta || a.y + a.h < g.y || a.y > g.y + g.h { continue; }
                    let e = l.ordem.as_ref().is_some_and(em);
                    if e && pega.w == a.w { d.cheio(a, 10.0, t.sobre); } else if i > 0 { d.linha(a.x + 12.0, a.y, a.w - 24.0, t.sobre); }
                    let mut tx = a.x + 14.0;
                    if l.do_simbolo.as_ref().is_some_and(em) { d.cheio(do_simbolo, 8.0, t.sobre); }
                    if let Some(f) = l.figura.as_ref().filter(|_| !matches!(l.fim, Fim::Barra(_, true))) {
                        let mut v = self.retratos.borrow_mut();
                        if let Some(b) = v.entry(f.id).or_insert_with(|| d.imagem(f.w, f.h, &(f.pontos)())) { d.por(b, area(a.x + 11.0, a.y + (a.h - 22.0) / 2.0, 22.0, 22.0), 1.0); }
                        tx = a.x + 44.0;
                    } else if !l.simbolo.is_empty() { d.simbolo(l.simbolo, area(a.x + 11.0, a.y, 22.0, a.h), 15.0, t.texto); tx = a.x + 44.0; }
                    let fim = match &l.fim { Fim::Barra(..) | Fim::Botao(_) => pega.x - 12.0, Fim::Valor(v) | Fim::Lista(v) => a.x + a.w - (d.medida(v, LETRA, false).ceil() + 44.0).min(a.w * 0.72), _ => a.x + a.w - 60.0 };
                    let (ny, nh) = if l.nota.is_empty() { (a.y, a.h) } else { (a.y + 7.0, 19.0) };
                    d.texto(&l.nome, area(tx, ny, (fim - tx).max(20.0), nh), LETRA, false, Lado::Esq, t.texto);
                    if let Some(c) = l.luz { d.bola(tx + 4.0, a.y + 34.5, 3.5, tinta(c)); tx += 13.0; }
                    if !l.nota.is_empty() { d.texto(&l.nota, area(tx, a.y + 26.0, (fim - tx).max(20.0), 16.0), 11.0, false, Lado::Esq, t.fraco); }
                    let dir = a.x + a.w;
                    match &l.fim {
                        Fim::Nada => {}
                        Fim::Valor(v) => d.texto(v, area(fim, a.y, dir - fim - 14.0, a.h), LETRA, false, Lado::Dir, t.fraco),
                        Fim::Lista(v) => { d.simbolo("\u{E70D}", area(dir - 24.0, a.y, 12.0, a.h), 8.0, t.fraco); d.texto(v, area(fim, a.y, dir - fim - 32.0, a.h), LETRA, false, Lado::Dir, t.fraco); }
                        Fim::Fora => d.simbolo("\u{E8A7}", area(dir - 30.0, a.y, 16.0, a.h), 11.0, t.fraco),
                        Fim::Marca(sim) => if *sim { d.simbolo("\u{E73E}", area(dir - 32.0, a.y, 18.0, a.h), 13.0, t.destaque); },
                        Fim::Chave(sim) => { let p = area(dir - 48.0, a.y + (a.h - 20.0) / 2.0, 36.0, 20.0); d.cheio(p, 10.0, if *sim { t.destaque } else { trilho }); d.bola(p.x + if *sim { 26.0 } else { 10.0 }, p.y + 10.0, 8.0, BRANCO); }
                        Fim::Botao(n) => { d.cheio(pega, 8.0, t.sobre); if e { d.cheio(pega, 8.0, t.sobre); } d.texto(n, pega, LETRA, false, Lado::Meio, t.texto); }
                        Fim::Senha => {
                            let c = area(tx, a.y + 6.0, pega.x - tx - 10.0, 26.0);
                            d.contorno(c, 7.0, t.destaque, 1.5);
                            let c = area(c.x + 10.0, c.y, c.w - 20.0, c.h);
                            if self.d.senha.as_ref().is_none_or(|s| s.1.is_empty()) { d.texto("Digite a senha da rede", area(c.x + 3.0, c.y, c.w, c.h), LETRA, false, Lado::Esq, t.fraco); }
                            self.em_dia().pintar(d, &t, c, LETRA, true, true, false);
                            d.cheio(pega, 8.0, t.destaque);
                            d.texto("Conectar", pega, LETRA, false, Lado::Meio, BRANCO);
                        }
                        Fim::Barra(v, mudo) => {
                            let (m, w) = (pega.y + pega.h / 2.0, pega.w - 16.0);
                            let v = v.clamp(0.0, 1.0);
                            d.cheio(area(pega.x + 8.0, m - 2.0, w, 4.0), 2.0, trilho);
                            d.cheio(area(pega.x + 8.0, m - 2.0, w * v, 4.0), 2.0, if *mudo { t.fraco } else { t.destaque });
                            d.bola(pega.x + 8.0 + w * v, m, if e { 9.0 } else { 8.0 }, tinta(0x30000000));
                            d.bola(pega.x + 8.0 + w * v, m, if e { 8.0 } else { 7.0 }, BRANCO);
                            d.texto(&if *mudo { "Mudo".to_string() } else { format!("{:.0}%", v * 100.0) }, area(dir - 56.0, a.y, 44.0, a.h), 11.5, false, Lado::Dir, t.fraco);
                        }
                    }
                }
                if !b.nota.is_empty() { for n in d.quebrar(&b.nota, g.w - 8.0, 11.5) { if pinta { d.texto(&n, area(g.x + 2.0, y + 6.0, g.w - 4.0, 18.0), 11.5, false, Lado::Esq, t.fraco); } y += 18.0; } y += 6.0; }
                y += 14.0;
            }
            self.alto.set(y + self.desce - g.y);
        };
        if pinta { d.cortar(area(g.x - 4.0, g.y, g.w + 8.0, g.h), &mut corpo); } else { corpo(); }
        let total = self.alto.get();
        if pinta && total > g.h { let h = (g.h * g.h / total).max(30.0); d.cheio(area(g.x + g.w + 8.0, g.y + (g.h - h) * self.desce / (total - g.h), 5.0, h), 2.5, tinta(if self.claro { 0x40000000 } else { 0x50FFFFFF })); }
    }
    /// Le a pagina em outra linha; a resposta chega por mensagem.
    fn ler(&mut self) { self.ler_e(true); }
    fn ler_e(&mut self, procura: bool) {
        if self.h == 0 || !self.pag.em_lista() || self.pag == Pagina::Windows || self.lendo.is_some() { return; }
        let (h, p) = (self.h, self.pag);
        self.lendo = Some(p);
        casco::em_outra_linha(move || {
            if procura && p == Pagina::Rede { crate::bar::redes::procurar(); }
            mandar(h, CHEGOU, Box::new((p, config::ler(p))));
        });
    }
    fn ir_para(&mut self, x: Pagina) { if self.pag != x { self.pag = x; self.batida = 0; self.d.buscando = false; self.desce = 0.0; self.d.senha = None; self.d.filtro.clear(); self.nota.clear(); self.d.tirar = None; crate::bar::redes::parar_de_procurar(); } self.sobre = None; self.ler(); }
    /// Faz fora daqui e le de novo no fim.
    fn mandar_fazer(&mut self, f: config::Chegada2) {
        let (h, p) = (self.h, self.pag);
        if h == 0 || TESTE.load(SeqCst) { return; }
        casco::em_outra_linha(move || { let r = f(); mandar(h, FEITO, Box::new(r)); mandar(h, CHEGOU, Box::new((p, config::ler(p)))); });
    }
    fn por_barra(&mut self, x: f32) {
        let Some((o, a)) = self.barra.clone() else { return };
        // Sem som novo a cada ponto: de 1 em 1%.
        let v = (((x - a.x - 8.0) / (a.w - 16.0)).clamp(0.0, 1.0) * 100.0).round() / 100.0;
        if let Some(f) = config::arrastar(&o, v, &mut self.d) { if !TESTE.load(SeqCst) && self.ultimo != Some(v) { self.ultimo = Some(v); casco::em_outra_linha(f); } }
    }
    /// Os icones dos aplicativos chegam aos poucos.
    fn pedir_icones(&self) {
        let (h, v) = (self.h, self.d.apps.iter().map(|a| a.chave.clone()).filter(|c| !self.d.icones.contains_key(c)).collect::<Vec<_>>());
        if h == 0 || v.is_empty() { return; }
        casco::em_outra_linha(move || for lote in v.chunks(12) {
            if PAINEL.load(SeqCst) == 0 { return; }
            let achados: Vec<_> = lote.iter().filter_map(|c| Some((c.clone(), config::icone(c)?))).collect();
            mandar(h, ICONE, Box::new(achados));
        });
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
    fn digita(&self) -> bool { self.d.senha.is_some() || self.pag == Pagina::Apps }
    /// O campo com o que vale agora: a senha e o filtro tambem se apagam por fora.
    fn em_dia(&self) -> std::cell::RefMut<'_, Campo> {
        let (t, segredo) = match &self.d.senha { Some(s) => (&s.1, true), None => (&self.d.filtro, false) };
        let mut c = self.campo.borrow_mut();
        if c.segredo != segredo || c.texto() != *t { c.segredo = segredo; c.por(t); }
        c
    }
    fn no_campo(&mut self, f: impl FnOnce(&mut Campo) -> Fez) {
        let mut c = self.em_dia();
        let fez = f(&mut c);
        // A maior senha de Wi-Fi tem 63 letras.
        let t: String = c.texto().chars().take(63).collect();
        drop(c);
        if fez != Fez::Mudou { return; }
        if let Some(s) = &mut self.d.senha { s.1 = t; } else { self.d.filtro = t; self.desce = 0.0; }
    }
    fn achar(&self, l: LPARAM) -> (Option<Toque>, (f32, f32)) {
        let p = ((l.0 as i16) as f32 / self.k, ((l.0 >> 16) as i16) as f32 / self.k);
        // O que rolou para fora da vista nao responde.
        let v = self.vista();
        (self.montar(false).into_iter().find(|a| a.0.tem(p.0, p.1) && (!matches!(a.1, Toque::Cfg(_)) || v.tem(p.0, p.1))).map(|a| a.1), p)
    }
    /// As opcoes de uma linha que abre lista.
    fn lista(&self, q: &Toque) -> Vec<menu::Item> {
        let i = |texto: String, marcado, n| item("", texto, marcado, Fazer::Escolha(n));
        match q {
            // Sao mais de cem: os de perto, e o resto em grupos que cabem na tela.
            Toque::Cfg(o @ config::Ordem::Fuso) => {
                let v = config::lista(o, &self.d).0;
                let mut r: Vec<menu::Item> = v.iter().take(10).enumerate().map(|(n, t)| i(t.clone(), n == 0, n)).collect();
                r.push(menu::risco());
                let mut resto: Vec<(usize, String)> = v.into_iter().enumerate().skip(10).collect();
                resto.sort_by_key(|x| (crate::sistema::horas(&x.1), x.0));
                for g in resto.chunks(20) { let (g, de) = (g.to_vec(), |x: &(usize, String)| x.1.split(')').next().unwrap_or("").trim_start_matches('(').to_string()); r.push(menu::pai("", format!("{} a {}", de(&g[0]), de(g.last().unwrap())), std::rc::Rc::new(move || g.iter().map(|(n, t)| item("", t.clone(), false, Fazer::Escolha(*n))).collect()))); }
                r
            }
            Toque::Cfg(o) => { let (v, atual) = config::lista(o, &self.d); v.into_iter().enumerate().map(|(n, t)| i(t, atual == Some(n), n)).collect() }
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
    /// No ensaio, a escolha vai para a pasta do ensaio e nao chega ao Windows.
    fn no_papel(&mut self, muda: impl FnOnce(&mut Escolha)) {
        // Parte do arquivo: a troca sozinha pode ter andado desde a ultima leitura.
        let mut d = Escolha::abrir();
        muda(&mut d);
        self.nota = if d.guardar() { String::new() } else { "Não consegui guardar essa escolha.".into() };
        papel::espelhar(d);
        self.reler_papel();
        janela::papel_mudou();
    }
}

/// Abre nesta pagina, ou traz para ela a que ja estava aberta.
pub unsafe fn abrir(pag: Pagina) {
    unsafe {
        if let Some(p) = dele() { p.ir_para(pag); pintar(p, None); let _ = ShowWindow(alca(p.h), SW_SHOW); let _ = SetForegroundWindow(alca(p.h)); return; }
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
        let Ok(j) = CreateWindowExW(WS_EX_APPWINDOW | WS_EX_LAYERED, classe, w!("Configurações"), WS_POPUP | WS_SYSMENU, onde.x, onde.y, w, h, None, None, Some(eu.into()), None) else { return };
        let Ok(mut p) = Painel::novo(j.0 as isize, k, pag) else { let _ = DestroyWindow(j); return };
        p.oficina = Some(casco::oficina(j, IMAGEM));
        PAINEL.store(Box::into_raw(Box::new(p)) as isize, SeqCst);
        if let Some(p) = dele() { p.ler(); }
        SetTimer(Some(j), VIVA, 2500, None);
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

const FEITO: u32 = WM_APP + 5;
fn mandar<T: Send>(h: isize, m: u32, o: Box<T>) { let p = Box::into_raw(o); unsafe { if PostMessageW(Some(alca(h)), m, WPARAM(0), LPARAM(p as isize)).is_err() { drop(Box::from_raw(p)); } } }
unsafe fn cumprir(o: config::Ordem) {
    unsafe {
        let Some(p) = dele() else { return };
        match &o {
            config::Ordem::DoWindows(q) => { casco::abrir_no_windows(&format!("ms-settings:{}", q.trim_start_matches('\0'))); return; }
            config::Ordem::Copiar => { crate::task::acoes::copiar(alca(p.h), &config::informacoes(&p.d)); p.nota = "Copiado.".into(); }
            config::Ordem::Desinstalar(c) => {
                let Some(nome) = p.d.apps.iter().find(|a| a.chave == *c).map(|a| a.nome.clone()) else { return };
                // Nenhuma resposta vem marcada: um Enter distraido nao remove nada.
                let v = vec![menu::Item { inativo: true, ..item(crate::janela::LIXO_CHEIO, format!("Desinstalar {nome}?"), false, Fazer::Nada) }, menu::risco(), item("", "Desinstalar", false, Fazer::Sim), item("", "Cancelar", false, Fazer::Nada)];
                if !matches!(menu::escolher(v), Fazer::Sim) { return; }
                let Some(p) = dele() else { return };
                if let Some(f) = config::tocar(o, &mut p.d) { p.mandar_fazer(f); }
            }
            _ => { if let Some(f) = config::tocar(o, &mut p.d) { p.mandar_fazer(f); } }
        }
        if let Some(p) = dele() { pintar(p, None); }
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
                Toque::Cfg(o) => if let Some(f) = config::escolher(&o, n, &mut p.d) { p.mandar_fazer(f); },
                Toque::Encaixe => { p.modo = n; p.no_papel(|d| d.modo = papel::MODOS[n].0.0); }
                Toque::Tempo => { p.tempo = TEMPOS[n].0; let (tempo, pasta) = (p.tempo, p.pasta.clone());
                    if tempo > 0 && p.imagens.len() < 2 { p.reler_papel(); p.nota = "Escolha antes uma pasta com imagens.".into(); }
                    else { p.no_papel(|d| { (d.tempo, d.desde) = (tempo, 0); if tempo > 0 { d.pasta = pasta; } }); } }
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
            Toque::Pag(x) => p.ir_para(x),
            Toque::Cfg(o) => return cumprir(o),
            Toque::Alvo(x) => p.alvo = if p.alvo == x { None } else { x },
            Toque::Cor(i) => { p.cor = CORES[i]; p.no_papel(|d| d.cor = CORES[i]); }
            Toque::Embaralhar => { p.embaralha = !p.embaralha; let e = p.embaralha; p.no_papel(|d| d.embaralha = e); }
            Toque::Subir => if let Some(c) = Path::new(&p.pasta).parent().map(|c| c.display().to_string()) { p.ir(c); },
            Toque::Ir(c) => p.ir(c),
            Toque::Pasta(n) => { let c = p.pastas[n].clone(); p.ir(c); }
            Toque::Imagem(n) => {
                let (c, id) = (p.imagens[n].clone(), p.alvo.map(|n| p.mons[n].id.clone()));
                let Some(m) = papel::medida(&c) else { p.nota = "Não consegui abrir essa imagem.".into(); pintar(p, None); return };
                p.medidas.insert(c.clone(), m);
                for (i, a) in p.papeis.iter_mut().enumerate() { if p.alvo.is_none_or(|x| x == i) { *a = c.clone(); } }
                p.no_papel(|d| d.por(&c, id.as_deref()));
            }
            Toque::Principal => { let a = Ajuste { aparelho: p.telas[p.qual].aparelho.clone(), muda: Muda::Principal }; mudar(move || telas::mudar(&a, false), true); }
            Toque::Identificar => for (n, t) in p.telas.iter().enumerate() { numero(n + 1, t); },
            Toque::Cenarios => { crate::casa::pedir_tv(crate::tv::janela::Pedido::Cenarios); }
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
            CHEGOU => {
                let (q, f) = *Box::from_raw(l.0 as *mut (Pagina, config::Chegada));
                if p.lendo == Some(q) { p.lendo = None; }
                // Enquanto a pessoa arrasta uma barra, vale o que ela esta fazendo.
                if p.barra.is_none() {
                    f(&mut p.d);
                    if !p.d.lidas.contains(&q) { p.d.lidas.push(q); }
                    if std::mem::take(&mut p.feito) { p.d.mexendo = None; }
                    if q == Pagina::Apps { p.pedir_icones(); }
                    if q == p.pag { p.descer(0.0); pintar(p, None); }
                }
                // Trocou de pagina no meio da leitura.
                if q != p.pag && !p.d.lidas.contains(&p.pag) { p.ler(); }
            }
            FEITO => { p.nota = *Box::from_raw(l.0 as *mut String); p.d.ligando.clear(); p.feito = true; p.batida = if std::mem::take(&mut p.d.buscando) { 1 } else { 3 }; pintar(p, None); }
            ICONE => { p.d.icones.extend(*Box::from_raw(l.0 as *mut Vec<(String, std::sync::Arc<crate::task::icones::Icone>)>)); if p.pag == Pagina::Apps { pintar(p, None); } }
            WM_TIMER if w.0 == VIVA => if p.pag.viva() && p.barra.is_none() && !IsIconic(h).as_bool() {
                p.batida += 1;
                // As redes a cada 10 segundos: pede a busca numa batida e le na seguinte, quando a placa ja respondeu. O resto, sempre.
                match config::vez(p.pag, p.batida) { config::Vez::Procura => casco::em_outra_linha(crate::bar::redes::procurar), config::Vez::Le => p.ler_e(false), config::Vez::Nada => {} }
            },
            WM_CHAR => {
                let c = char::from_u32(w.0 as u32).unwrap_or('\0');
                if c.is_control() || !p.digita() { return LRESULT(0); }
                p.no_campo(|x| x.letra(c));
                pintar(p, None);
            }
            WM_MOUSEMOVE => {
                let (q, onde) = p.achar(l);
                if p.barra.is_some() { p.por_barra(onde.0); pintar(p, None); return LRESULT(0); }
                if let Some(a) = &mut p.arrasto { if let Some(t) = p.telas.get(a.n) { a.agora = (t.x + ((onde.0 - a.de.0) / a.k) as i32, t.y + ((onde.1 - a.de.1) / a.k) as i32); pintar(p, None); } return LRESULT(0); }
                if p.digita() && p.campo.get_mut().puxar(onde.0) { pintar(p, None); }
                if q != p.sobre { p.sobre = q; pintar(p, None); }
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
            WM_MOUSELEAVE => if p.arrasto.is_none() && p.sobre.take().is_some() { pintar(p, None); },
            WM_LBUTTONDOWN => match p.achar(l) {
                (Some(Toque::Cfg(o)), de) if o.barra() => {
                    let Some(a) = p.montar(false).into_iter().find(|a| a.1 == Toque::Cfg(o.clone())).map(|a| a.0) else { return LRESULT(0) };
                    p.barra = Some((o, a)); p.ultimo = None;
                    SetCapture(h);
                    p.por_barra(de.0);
                    pintar(p, None);
                }
                (Some(Toque::Monitor(n)), de) => {
                    p.qual = n;
                    let k = no_mapa(&p.caixas(), area(0.0, 0.0, LARGO - LATERAL - 48.0 - 120.0, 250.0 - 56.0)).1;
                    if p.telas.len() > 1 { p.arrasto = Some(Arrasto { n, de, agora: (p.telas[n].x, p.telas[n].y), k }); SetCapture(h); }
                    pintar(p, None);
                }
                (None, (x, y)) if p.digita() && p.campo.get_mut().tem(x, y) => { p.campo.get_mut().apertar(x, false, GetKeyState(VK_SHIFT.0 as i32) < 0); SetCapture(h); pintar(p, None); }
                // Fora dos botoes, a janela inteira serve para arrastar.
                (None, _) => { let _ = ReleaseCapture(); SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0))); }
                _ => {}
            },
            WM_CAPTURECHANGED => { p.barra = None; p.campo.get_mut().soltar(); }
            WM_LBUTTONUP if p.barra.is_none() && p.arrasto.is_none() && GetCapture() == h => { let _ = ReleaseCapture(); }
            WM_LBUTTONUP => if p.barra.is_some() { p.ultimo = None; p.por_barra(p.achar(l).1.0); p.barra = None; let _ = ReleaseCapture(); pintar(p, None); } else if p.arrasto.is_some() { let _ = ReleaseCapture(); let _ = PostMessageW(Some(h), FAZER, WPARAM(1), LPARAM(0)); } else if let (Some(q), _) = p.achar(l) { if !matches!(q, Toque::Monitor(_)) { tocar(q); } },
            WM_MOUSEWHEEL => if p.pag.em_lista() { p.descer(-((w.0 >> 16) as i16) as f32 / 120.0 * 90.0); p.sobre = None; pintar(p, None); } else if p.pag == Pagina::Papel { p.rolar(-((w.0 >> 16) as i16) as f32 / 120.0 * 90.0); p.sobre = None; pintar(p, None); },
            WM_KEYDOWN => {
                let atras = GetKeyState(VK_SHIFT.0 as i32) < 0;
                let (k, ctrl) = (VIRTUAL_KEY(w.0 as u16), GetKeyState(VK_CONTROL.0 as i32) < 0 && GetKeyState(VK_MENU.0 as i32) >= 0);
                if p.digita() && Campo::quer(k, ctrl) { p.no_campo(|c| c.tecla(k, ctrl, atras)); pintar(p, None); return LRESULT(0); }
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE if p.d.senha.take().is_some() || !std::mem::take(&mut p.d.filtro).is_empty() => pintar(p, None),
                    VK_ESCAPE => if p.arrasto.take().is_some() { let _ = ReleaseCapture(); pintar(p, None); } else { tocar(Toque::Fechar); },
                    VK_W if GetKeyState(VK_CONTROL.0 as i32) < 0 => tocar(Toque::Fechar),
                    VK_RETURN if p.d.senha.is_some() => tocar(Toque::Cfg(config::Ordem::Entrar)),
                    // O espaco e uma letra para quem digita.
                    VK_SPACE if p.d.senha.is_some() || p.pag == Pagina::Apps => {}
                    t @ (VK_LEFT | VK_RIGHT) => if let Some(Toque::Cfg(o)) = p.sobre.clone().filter(|q| matches!(q, Toque::Cfg(o) if o.barra())) {
                        let v = config::valor(&o, &p.d);
                        if let Some(f) = v.and_then(|v| config::arrastar(&o, (v + if t == VK_LEFT { -config::passo(&o) } else { config::passo(&o) }).clamp(0.0, 1.0), &mut p.d)) { if !TESTE.load(SeqCst) { casco::em_outra_linha(f); } pintar(p, None); }
                    },
                    VK_RETURN | VK_SPACE => if let Some(q) = p.sobre.clone() { if let Toque::Monitor(n) = q { p.qual = n; pintar(p, None); } else { tocar(q); } },
                    VK_NEXT if p.pag.em_lista() => { p.descer(p.vista().h * 0.9); pintar(p, None); }
                    VK_PRIOR if p.pag.em_lista() => { p.descer(-p.vista().h * 0.9); pintar(p, None); }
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
                        // A linha escolhida vem para a vista.
                        if matches!(v[n].1, Toque::Cfg(_)) { let (a, g) = (v[n].0, p.vista()); if a.y < g.y { p.descer(a.y - g.y - 12.0); } else if a.y + a.h > g.y + g.h { p.descer(a.y + a.h - g.y - g.h + 12.0); } }
                        pintar(p, None);
                    }
                    _ => {}
                }
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => { SetTimer(Some(h), RELER, 500, None); }
            WM_TIMER if w.0 == RELER => { let _ = KillTimer(Some(h), RELER); p.reler(); ajeitar(p); }
            WM_SETTINGCHANGE => { let c = tema_claro(); if c != p.claro { p.claro = c; pintar(p, None); } if w.0 as u32 == SPI_SETDESKWALLPAPER.0 { SetTimer(Some(h), RELER, 500, None); } }
            WM_CLOSE => { let _ = DestroyWindow(h); }
            WM_NCDESTROY => { crate::bar::redes::parar_de_procurar(); let p = PAINEL.swap(0, SeqCst) as *mut Painel; if !p.is_null() { drop(Box::from_raw(p)); } }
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
    if pag.em_lista() { config::ler(pag)(&mut p.d); p.d.lidas.push(pag); if pag == Pagina::Apps { for a in p.d.apps.iter().take(14) { if let Some(i) = config::icone(&a.chave) { p.d.icones.insert(a.chave.clone(), i); } } } }
    for c in p.papeis.iter().chain(p.imagens.iter().take(16)).cloned().collect::<HashSet<_>>() { let b = casco::miniatura(&c, 320).and_then(|(w, h, v)| p.tela.imagem(w, h, &v)); p.figs.insert(c, b); }
    let (w, h) = medida(1.4);
    foto_bmp(arquivo, w, h, |dc, a, b| { let _ = p.tela.pintar(dc, a, b, 1.4, tinta(0xFF5B7C99), || { p.montar(true); }); })
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn ctrl_a_escolhe_tudo() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let mut p = Painel::novo(0, 1.0, Pagina::Apps).unwrap();
        for c in "nota".chars() { p.no_campo(|x| x.letra(c)); }
        assert_eq!(p.d.filtro, "nota");
        p.no_campo(|x| x.tecla(VK_A, true, false)); p.no_campo(|x| x.letra('z'));
        assert_eq!(p.d.filtro, "z");
        // A senha comeca vazia e escondida, mesmo com o filtro escrito.
        p.d.senha = Some(("Casa".into(), String::new()));
        for c in "segredo1".chars() { p.no_campo(|x| x.letra(c)); }
        assert!(p.d.senha.as_ref().unwrap().1 == "segredo1" && p.em_dia().segredo && p.d.filtro == "z");
        p.no_campo(|x| x.tecla(VK_A, true, false)); p.no_campo(|x| x.tecla(VK_DELETE, false, false));
        assert!(p.d.senha.take().unwrap().1.is_empty() && !p.em_dia().segredo && p.em_dia().texto() == "z");
        p.ir_para(Pagina::Som); assert!(!p.digita() && p.em_dia().vazio());
    }
    /// O clique de verdade, com a escolha na pasta do ensaio: nada passa pelo Windows.
    #[test] fn clicar_na_imagem_troca_o_papel() {
        TESTE.store(true, SeqCst);
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            let mut p = Box::new(Painel::novo(0, 1.0, Pagina::Papel).unwrap());
            p.ir(r"C:\Windows\Web\Screen".into());
            if p.imagens.len() < 2 || p.mons.is_empty() { return; }
            let (v, ids): (Vec<String>, Vec<String>) = (p.imagens.clone(), p.mons.iter().map(|m| m.id.clone()).collect());
            PAINEL.store(Box::into_raw(p) as isize, SeqCst);
            let na_tela = |id: &str| { let m = papel::monitores().into_iter().find(|m| m.id == id).unwrap(); papel::do_monitor(&Escolha::abrir(), &m, m.area).imagem.is_some() };
            tocar(Toque::Imagem(0));
            assert!(dele().unwrap().nota.is_empty() && ids.iter().all(|i| Escolha::abrir().de(i) == v[0] && na_tela(i)));
            dele().unwrap().alvo = Some(ids.len() - 1);
            tocar(Toque::Imagem(1));
            assert_eq!(Escolha::abrir().de(ids.last().unwrap()), v[1]);
            if ids.len() > 1 { assert_eq!(Escolha::abrir().de(&ids[0]), v[0]); }
            tocar(Toque::Cor(4)); tocar(Toque::Embaralhar);
            let e = Escolha::abrir();
            assert!(e.cor == CORES[4] && e.embaralha && dele().unwrap().papeis.last() == Some(&v[1]));
            dele().unwrap().imagens[0] = r"C:\Windows\win.ini".into();
            tocar(Toque::Imagem(0));
            assert!(!dele().unwrap().nota.is_empty() && Escolha::abrir() == e);
            drop(Box::from_raw(PAINEL.swap(0, SeqCst) as *mut Painel));
            let _ = std::fs::remove_file(crate::ajustes::Ajustes::pasta().join("papel.txt"));
        }
    }
}
