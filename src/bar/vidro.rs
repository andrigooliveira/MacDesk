//! O vidro das pecas da barra: o desfoque do proprio Windows e o vidro liquido, que ve o que ha atras sem ver as nossas janelas.
//! No liquido, uma janela oculta espelha as dos outros programas, e a imagem dela, reduzida, vira o fundo. Assim a dock e a barra
//! continuam aparecendo nas capturas de tela da pessoa.
use super::{CASA, ajustes, previas, programas};
use crate::files::alheias::{self, classe, h};
use crate::snap::grafica::{Grafica, Olho};
use crate::snap::imagem::Imagem;
use crate::snap::peca::{self, Jan, Modo, Molde, Peca};
use crate::snap::tomada::{alt, cruzar, larg, monitores};
use crate::snap::vidro::{Receita, da_metade};
use crate::tela::*;
use std::cell::{Cell, RefCell};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, Result};
use windows_numerics::Vector2;

// ---- O desfoque comum ----

#[repr(C)] struct Jeito { estado: i32, marcas: i32, cor: u32, anima: i32 }
#[repr(C)] struct Pedido { qual: i32, valor: *mut Jeito, tamanho: i32 }
/// Funcao nao documentada do Windows: se ela sumir, resta so a cor. Cobre a janela inteira.
pub fn borrar(j: Jan, sim: bool) {
    windows_core::link!("user32.dll" "system" fn SetWindowCompositionAttribute(j: isize, p: *mut Pedido) -> i32);
    let mut q = Jeito { estado: if sim { 4 } else { 0 }, marcas: 0, cor: if ajustes::claro() { 0x40F5F5F5 } else { 0x40201E1E }, anima: 0 };
    unsafe { SetWindowCompositionAttribute(j.0, &mut Pedido { qual: 19, valor: &mut q, tamanho: size_of::<Jeito>() as i32 }); }
}

thread_local! { static FILA: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) }; }
struct Nada;
impl Peca for Nada { fn pintar(&mut self, _: &Tela, _: f32, _: f32) {} }
/// O desfoque da dock: uma janela a parte, porque a dela e bem maior que a prateleira, feita pelo compositor, que recorta em qualquer curva.
pub struct Fosco { pub j: Jan, c: Compositor, _alvo: DesktopWindowTarget, raiz: ContainerVisual, forma: CompositionRoundedRectangleGeometry, tinta: CompositionColorBrush, onde: Cell<(RECT, i32, bool)> }
impl Drop for Fosco { fn drop(&mut self) { let _ = self.c.Close(); self.j.fechar(); } }
impl Fosco {
    pub fn novo() -> Result<Fosco> {
        let j = peca::abrir(Molde { titulo: "MacBar Vidro".into(), passa: true, oculta: false, casa: CASA, ..Default::default() }, Nada)?;
        Fosco::em(j).inspect_err(|_| j.fechar())
    }
    fn em(j: Jan) -> Result<Fosco> {
        unsafe {
            let sim = windows::core::BOOL::from(true);
            DwmSetWindowAttribute(j.h(), DWMWA_USE_HOSTBACKDROPBRUSH, &sim as *const _ as *const _, 4)?;
            // O compositor precisa de uma fila nesta linha; uma vale para todos.
            if FILA.with_borrow(|f| f.is_none()) { let f = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?; FILA.set(Some(f)); }
            let c = Compositor::new()?;
            let alvo = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(j.h(), true)?;
            let (raiz, forma, tinta) = (c.CreateContainerVisual()?, c.CreateRoundedRectangleGeometry()?, c.CreateColorBrush()?);
            raiz.SetClip(&c.CreateGeometricClipWithGeometry(&forma)?)?;
            for p in [c.CreateHostBackdropBrush()?.cast::<CompositionBrush>()?, tinta.cast()?] { let v = c.CreateSpriteVisual()?; v.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?; v.SetBrush(&p)?; raiz.Children()?.InsertAtTop(&v)?; }
            alvo.SetRoot(&raiz)?;
            Ok(Fosco { j, c, _alvo: alvo, raiz, forma, tinta, onde: Default::default() })
        }
    }
    /// Logo atras da janela dada, em pontos da tela.
    pub fn situar(&self, dona: Jan, r: RECT, raio: f32) {
        let novo = (r, (raio * 4.0) as i32, ajustes::claro());
        if self.onde.replace(novo) == novo { return; }
        let t = Vector2 { X: larg(r) as f32, Y: alt(r) as f32 };
        let c = if novo.2 { windows::UI::Color { A: 0x40, R: 0xF5, G: 0xF5, B: 0xF5 } } else { windows::UI::Color { A: 0x40, R: 0x1E, G: 0x1E, B: 0x20 } };
        let _ = self.tinta.SetColor(c);
        let _ = (self.raiz.SetSize(t), self.forma.SetSize(t), self.forma.SetCornerRadius(Vector2 { X: raio, Y: raio }));
        unsafe { let _ = SetWindowPos(self.j.h(), Some(dona.h()), r.left, r.top, larg(r), alt(r), SWP_NOACTIVATE | SWP_SHOWWINDOW); }
        self.j.redesenhar();
    }
    pub fn esconder(&self) { if self.onde.take().0 != RECT::default() { unsafe { let _ = ShowWindow(self.j.h(), SW_HIDE); } } }
}

// ---- O vidro liquido ----

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Papel { Painel, Busca, Inicio, Dock, Barra, Previa }
const FOLGA: i32 = 48; const PASSO: u32 = 33;
thread_local! { static PLACAS: RefCell<Vec<Placa>> = const { RefCell::new(vec![]) }; static GRAFICA: RefCell<Option<Grafica>> = const { RefCell::new(None) }; static FALHAS: Cell<u32> = const { Cell::new(0) }; }
struct Olhar { j: Jan, olho: Olho, espelhos: Vec<Espelho>, regiao: RECT, visto: Option<Vec<u8>>, ordem: Vec<isize> }
struct Espelho { n: isize, e: isize, w: i32, a: i32, onde: RECT }
struct Placa { j: Jan, papel: Papel, /** Na tela, com o raio em pontos dela. */ onde: RECT, raio: f32, k: f32, usada: bool, parada: u32, olhar: Option<Olhar>, feita: Option<(RECT, Receita)>, pronta: Option<Imagem>, figura: Option<ID2D1Bitmap> }
impl Drop for Olhar { fn drop(&mut self) { for e in &self.espelhos { previas::soltar(e.e); } self.j.fechar(); } }

/// Depois de falhar algumas vezes seguidas, volta o visual comum ate reabrir.
pub fn ligado(p: Papel) -> bool { FALHAS.get() < 5 && ajustes::sim("Glass") && ajustes::sim(match p { Papel::Painel => "GlassPanels", Papel::Busca => "GlassSearch", Papel::Inicio => "GlassStart", Papel::Dock => "GlassDock", Papel::Barra => "GlassBar", Papel::Previa => "GlassPreviews" }) }
/// Poe o vidro atras do que a janela vai desenhar. Falso enquanto nao ha o que mostrar: vale a cor de sempre. `a` na medida da janela.
pub fn fundo(d: &Tela, a: Area, raio: f32, papel: Papel) -> bool {
    let Some(j) = peca::pintando().filter(|_| ligado(papel)) else { return false };
    let (r, k) = (j.lugar(), j.k());
    let onde = RECT { left: r.left + (a.x * k).round() as i32, top: r.top + (a.y * k).round() as i32, right: r.left + ((a.x + a.w) * k).round() as i32, bottom: r.top + ((a.y + a.h) * k).round() as i32 };
    PLACAS.with_borrow_mut(|v| {
        let i = v.iter().position(|p| p.j == j && p.papel == papel).unwrap_or_else(|| { v.push(Placa { j, papel, onde, raio, k, usada: true, parada: 0, olhar: None, feita: None, pronta: None, figura: None }); peca::adiar(|| super::pulsar(true)); v.len() - 1 });
        let p = &mut v[i];
        (p.usada, p.k, p.raio) = (true, k, raio * k);
        if p.onde != onde { p.onde = onde; p.fazer(); }
        if let Some(q) = p.pronta.take() { p.figura = d.imagem(q.w, q.h, &q.p); }
        let Some(b) = &p.figura else { return false };
        d.por(b, a, 1.0);
        true
    })
}
/// Confere o que ha atras de cada peca. Chega algumas dezenas de vezes por segundo enquanto houver vidro a vista.
pub fn olhar() {
    let v = PLACAS.with_borrow_mut(|v| {
        v.retain(|p| p.j.viva() && ligado(p.papel));
        for p in v.iter_mut() { if unsafe { IsWindowVisible(p.j.h()).as_bool() } { if p.ver().is_err() { p.olhar = None; FALHAS.set(FALHAS.get() + 1); GRAFICA.set(None); } } else { p.olhar = None; } }
        if v.is_empty() { GRAFICA.set(None); }
        !v.is_empty()
    });
    if !v { super::pulsar(false); }
}
impl Placa {
    fn ver(&mut self) -> Result<()> {
        // Nada anda ha um segundo: olha mais devagar.
        self.parada += 1;
        if self.parada > 30 && self.parada % 3 != 0 { return Ok(()); }
        let r = self.j.lugar();
        let Some(m) = monitores().into_iter().find(|m| { let c = cruzar(m.area, r); larg(c) > 0 && alt(c) > 0 }) else { return Ok(()) };
        let q = cruzar(RECT { left: r.left - FOLGA, top: r.top - FOLGA, right: r.right + FOLGA, bottom: r.bottom + FOLGA }, m.area);
        if self.olhar.as_ref().is_none_or(|o| o.regiao != q) { self.olhar = Some(Olhar::novo(q)?); }
        let o = self.olhar.as_mut().unwrap();
        let andou = o.acompanhar();
        let novo = o.quadro()?;
        if andou || novo { self.parada = 0; }
        if novo || self.feita.is_some_and(|f| f.1 != self.receita()) { self.fazer(); self.j.redesenhar(); FALHAS.set(0); }
        Ok(())
    }
    fn receita(&self) -> Receita {
        let n = ajustes::num;
        let (barra, solto) = (self.papel == Papel::Barra, !matches!(self.papel, Papel::Dock | Papel::Barra));
        let c = match self.papel { Papel::Dock => ajustes::cor("ShelfColor"), Papel::Barra => ajustes::cor("BarColor"), Papel::Inicio => ajustes::cor("StartColor"), _ => None }.unwrap_or(if ajustes::claro() { 0xFFFFFF } else { 0x18181C });
        // Paineis tem texto pequeno: precisam de mais cor para dar leitura. Na barra, baixa, a curva cheia buscaria cor longe demais.
        Receita { liquido: true, cor: [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0), tinta: if solto { 0.55 + 0.45 * n("GlassTint") } else { n("GlassTint") }, borrao: n("GlassBlur"), fundura: n("GlassDepth") * if barra { 0.3 } else { 1.0 }, borda: n("GlassBezel"), cores: n("GlassDispersion"), brilho: true }
    }
    fn fazer(&mut self) {
        let Some((o, p)) = self.olhar.as_ref().and_then(|o| Some((o, o.visto.as_ref()?))) else { return };
        let (w, a) = (larg(self.onde), alt(self.onde));
        if w < 2 || a < 2 { return; }
        // As bordas de cima e dos lados da barra ficam fora da tela: so a de baixo aparece.
        let s = if self.papel == Papel::Barra { 100 } else { 0 };
        let q = self.receita();
        let i = Imagem { w: (larg(o.regiao) / 2) as u32, h: (alt(o.regiao) / 2) as u32, alfa: false, p: p.clone() };
        let v = da_metade(i, ((self.onde.left - o.regiao.left - s) as f32, (self.onde.top - o.regiao.top - s) as f32), (w + 2 * s) as u32, (a + s) as u32, self.raio, self.k, q);
        self.pronta = Some(if s > 0 { v.recortar(s, s, w, a) } else { v });
        self.feita = Some((self.onde, q));
    }
}
impl Olhar {
    fn novo(regiao: RECT) -> Result<Olhar> {
        let (w, a) = ((larg(regiao) / 2).max(1), (alt(regiao) / 2).max(1));
        let j = peca::abrir(Molde { titulo: "MacBar Olho".into(), onde: RECT { left: 0, top: 0, right: w, bottom: a }, modo: Modo::Nada, passa: true, oculta: false, casa: CASA, ..Default::default() }, Nada)?;
        // O Windows continua a desenha-la, mas ninguem a ve nem clica nela.
        j.cloaca(true);
        j.mostrar(false);
        let olho = GRAFICA.with_borrow_mut(|g| { if g.is_none() { *g = Some(Grafica::nova()?); } Olho::janela(g.as_ref().unwrap(), j.0) }).inspect_err(|_| j.fechar())?;
        let mut o = Olhar { j, olho, espelhos: vec![], regiao, visto: None, ordem: vec![] };
        o.acompanhar();
        Ok(o)
    }
    /// As janelas que abriram, fecharam, andaram ou trocaram de ordem.
    fn acompanhar(&mut self) -> bool {
        let g = self.regiao;
        let v: Vec<(isize, RECT)> = atras().into_iter().filter(|x| programas::encosta(x.1, g)).collect();
        let ordem: Vec<isize> = v.iter().map(|x| x.0).collect();
        let mut mudou = ordem != self.ordem;
        if mudou {
            // Os novos entram por cima antes de os velhos sairem, para o fundo nao piscar.
            let novos = v.iter().filter_map(|x| previas::espelhar(self.j, x.0).map(|(e, w, a)| Espelho { n: x.0, e, w, a, onde: RECT::default() })).collect();
            for e in std::mem::replace(&mut self.espelhos, novos) { previas::soltar(e.e); }
            self.ordem = ordem;
        }
        for e in &mut self.espelhos {
            let Some((_, r)) = v.iter().find(|x| x.0 == e.n) else { continue };
            let (r, fx, fy) = previas::medir(e.n, e.w, e.a, *r);
            if r == e.onde { continue; }
            e.onde = r; mudou = true;
            // So o pedaco que cai na regiao: uma que comeca fora da janela some quando o Windows redesenha parte dela.
            let c = cruzar(r, g);
            let em = |x: i32, y: i32, z: i32, w: i32| RECT { left: x, top: y, right: z, bottom: w };
            let p = |v: i32, f: f32| (v as f32 * f) as i32;
            previas::situar(e.e, em((c.left - g.left) / 2, (c.top - g.top) / 2, (c.right - g.left) / 2, (c.bottom - g.top) / 2), Some(em(p(c.left - r.left, fx), p(c.top - r.top, fy), p(c.right - r.left, fx), p(c.bottom - r.top, fy))), 255);
        }
        mudou
    }
    /// O Windows avisa tambem quando muda algo que outra janela cobre: a imagem e a mesma, nao ha o que refazer.
    fn quadro(&mut self) -> Result<bool> {
        let Some(q) = self.olho.quadro() else { return Ok(false) };
        let (w, a) = ((larg(self.regiao) / 2) as u32, (alt(self.regiao) / 2) as u32);
        let t = q.ContentSize()?;
        if (t.Width as u32, t.Height as u32) != (w, a) { let _ = q.Close(); return Ok(false); }
        let p = GRAFICA.with_borrow(|g| g.as_ref().map(|g| g.ler(&q.Surface()?, w, a)).transpose())?;
        let _ = q.Close();
        let Some(p) = p.filter(|p| self.visto.as_ref() != Some(p)) else { return Ok(false) };
        self.visto = Some(p);
        Ok(true)
    }
}
/// Da mais ao fundo para a mais a frente, sem as nossas pecas: elas ficam por cima de tudo.
fn atras() -> Vec<(isize, RECT)> {
    let eu = std::process::id();
    let mut v: Vec<(isize, RECT)> = alheias::de_cima().into_iter().filter_map(|n| unsafe {
        if !IsWindowVisible(h(n)).as_bool() || programas::minimizada(n) || programas::coberta(n) { return None; }
        let mut p = 0;
        GetWindowThreadProcessId(h(n), Some(&mut p));
        if p == eu && GetWindowLongPtrW(h(n), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 || classe(n).starts_with("MacBar") { return None; }
        let mut r = RECT::default();
        GetWindowRect(h(n), &mut r).ok()?;
        (larg(r) > 0 && alt(r) > 0).then_some((n, r))
    }).collect();
    v.reverse();
    v
}
pub const TEMPO: u32 = PASSO;
