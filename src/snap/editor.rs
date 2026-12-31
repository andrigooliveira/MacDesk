//! A janela de edicao: ferramentas em cima, o que cada uma ajusta logo abaixo, e a mesa.
use super::ajustes::{self, num, por, sim, txt};
use super::galeria::{self, Tiro};
use super::icones::*;
use super::imagem::{Copia, Imagem, copiar, copiar_pronto, preparar};
use super::marcas::*;
use super::paineis::{avisar, fixar, perguntar};
use super::peca::*;
use super::tomada::{self, alt, larg};
use super::veu::{alcas, entre, esticar, ponteiro_da_alca};
use super::leitor;
use crate::json::J;
use crate::tela::*;
use std::rc::Rc;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

const FERS: [(Fer, &str, &str, char); 12] = [(Fer::Ponteiro, CURSOR, "Selecionar  V", 'V'), (Fer::Seta, SETA, "Seta  A", 'A'), (Fer::Linha, LINHA, "Linha  L", 'L'), (Fer::Caixa, CAIXA, "Retângulo  R", 'R'), (Fer::Elipse, ELIPSE, "Elipse  O", 'O'), (Fer::Lapis, LAPIS, "Lápis  P", 'P'), (Fer::Marcador, MARCADOR, "Marca-texto  H", 'H'), (Fer::Texto, TEXTO, "Texto  T", 'T'), (Fer::Numero, NUMERO, "Número  N", 'N'), (Fer::Esconder, ESCONDER, "Esconder  B", 'B'), (Fer::Recortar, RECORTAR, "Recortar  C", 'C'), (Fer::Fundo, FUNDO, "Fundo  F", 'F')];
const TINTAS: [&str; 8] = ["#FF453A", "#FF9F0A", "#FFD60A", "#30D158", "#0A84FF", "#BF5AF2", "#FFFFFF", "#1D1D1F"];
const TOPO: f32 = 96.0;
const BRANCO: Tinta = tinta(0xFFFFFFFF);
#[derive(Clone, Copy, PartialEq)]
enum Ac { Fer(Fer), Desfazer, Refazer, Ler, Fixar, Copiar, Salvar, Min, Max, Fechar, Inteira, Estilo(Option<usize>), Cor(usize), Cobre(Cobre), Margem, Cantos, Tamanho }
/// De fora para a janela, depois de uma pergunta ou de gravar.
const SALVAR: usize = 1; const EM_OUTRO: usize = 2; const FALHOU: usize = 3; const PISCAR: usize = 4;
/// O texto em digitacao. `qual`: uma marca que ja existia.
struct Digita { m: Marca, qual: Option<usize>, v: Vec<char>, pos: usize, ancora: usize, aceso: bool }
impl Digita {
    fn texto(&self) -> String { self.v.iter().collect() }
    fn em16(&self, n: usize) -> u32 { self.v[..n].iter().map(|c| c.len_utf16() as u32).sum() }
    fn de16(&self, n: u32) -> usize { let mut s = 0; self.v.iter().position(|c| { let foi = s >= n; s += c.len_utf16() as u32; foi }).unwrap_or(self.v.len()) }
    fn faixa(&self) -> (usize, usize) { (self.pos.min(self.ancora), self.pos.max(self.ancora)) }
    fn escrever(&mut self, t: &str) { let (a, b) = self.faixa(); let n: Vec<char> = t.chars().filter(|c| *c == '\n' || !c.is_control()).collect(); self.pos = a + n.len(); self.v.splice(a..b, n); (self.ancora, self.aceso) = (self.pos, true); }
    fn layout(&self) -> Option<IDWriteTextLayout> { letras(&self.texto(), self.m.letra()) }
    /// Onde um caractere fica: x, y e altura, a partir do comeco do texto.
    fn lugar(&self, n: usize) -> (f32, f32, f32) { let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default()); if let Some(l) = self.layout() { unsafe { let _ = l.HitTestTextPosition(self.em16(n), false, &mut x, &mut y, &mut m); } } (x, y, m.height.max(self.m.letra() * 1.2)) }
    fn em(&self, x: f32, y: f32) -> usize { let Some(l) = self.layout() else { return 0 }; let (mut fim, mut dentro, mut m) = Default::default(); unsafe { let _ = l.HitTestPoint(x, y, &mut fim, &mut dentro, &mut m); } self.de16(m.textPosition + if fim.as_bool() { m.length } else { 0 }) }
    fn ir(&mut self, n: usize, seleciona: bool) { self.pos = n.min(self.v.len()); if !seleciona { self.ancora = self.pos; } self.aceso = true; }
}
pub struct Editor { j: Jan, tiro: Tiro, mat: Materia, doc: Doc, passado: Vec<Doc>, futuro: Vec<Doc>, fer: Fer, sel: Option<usize>, cor: u32, tam: f32, cobre: Cobre, zoom: f32, justo: bool, rolou: P, medida: (f32, f32),
    /// De 0 a 7: alca; 8: mover; 9: desenhando; 10: seleciona o texto; 11: leva a mesa.
    alca: Option<usize>, de: P, ultimo: P, corte_antes: Area, guardou: bool, serie: &'static str, digita: Option<Digita>, copiou: bool, sujo: bool, gravando: bool, bot: Botoes<Ac>, puxa: Option<(Ac, Area)>, mouse: P, espaco: bool }

pub fn abrir(tiro: Tiro, foto: Rc<Imagem>) {
    let (m, nome) = (tomada::sob_o_mouse(), tiro.nome());
    let (lw, lh) = (larg(m.livre) as f32 / m.k, alt(m.livre) as f32 / m.k);
    let min = (990.0f32.min(lw), 420.0f32.min(lh));
    let (w, h) = ((foto.w as f32 / tiro.k + 90.0).clamp(min.0, (lw * 0.88).max(min.0)), (foto.h as f32 / tiro.k + 210.0).clamp(520.0f32.min(lh), (lh * 0.88).max(520.0f32.min(lh))));
    let (l, a) = ((w * m.k) as i32, (h * m.k) as i32);
    let (x, y) = (m.livre.left + (larg(m.livre) - l) / 2, m.livre.top + (alt(m.livre) - a) / 2);
    if let Ok(j) = super::peca::abrir(Molde { titulo: nome, onde: RECT { left: x, top: y, right: x + l, bottom: y + a }, comum: true, modo: Modo::Placa, oculta: false, minimo: min, ..Default::default() }, Editor::novo(tiro, foto)) { j.mostrar(true); }
}
impl Editor {
    fn novo(tiro: Tiro, foto: Rc<Imagem>) -> Editor {
        let mat = Materia::nova(foto, tiro.k);
        let doc = Doc { marcas: vec![], corte: mat.tudo(), cena: None };
        Editor { j: Jan(0), tiro, mat, doc, passado: vec![], futuro: vec![], fer: Fer::Seta, sel: None, cor: ajustes::cor(&txt("InkColor")), tam: num("Ink") as f32, cobre: Cobre::Blocos, zoom: 1.0, justo: true, rolou: (0.0, 0.0), medida: (990.0, 600.0), alca: None, de: (0.0, 0.0), ultimo: (0.0, 0.0), corte_antes: area(0.0, 0.0, 0.0, 0.0), guardou: false, serie: "", digita: None, copiou: false, sujo: false, gravando: false, bot: Botoes::default(), puxa: None, mouse: (0.0, 0.0), espaco: false }
    }
    fn recorta(&self) -> bool { self.fer == Fer::Recortar }
    fn saida(&self) -> P { self.doc.medida(&self.mat, self.recorta()) }
    fn mesa(&self) -> Area { area(0.0, TOPO, self.medida.0, (self.medida.1 - TOPO).max(1.0)) }
    /// A imagem inteira na janela, sem passar do tamanho real.
    fn justar(&mut self) { let (m, s) = (self.mesa(), self.saida()); self.zoom = (1.0 / self.mat.unid).min((m.w - 58.0).max(20.0) / s.0).min((m.h - 58.0).max(20.0) / s.1); self.rolou = (0.0, 0.0); }
    fn sobra(&self) -> P { let (m, s) = (self.mesa(), self.saida()); ((s.0 * self.zoom + 56.0 - m.w).max(0.0), (s.1 * self.zoom + 56.0 - m.h).max(0.0)) }
    fn rolar(&mut self, x: f32, y: f32) { let s = self.sobra(); self.rolou = ((self.rolou.0 + x).clamp(0.0, s.0), (self.rolou.1 + y).clamp(0.0, s.1)); }
    fn canto(&self) -> P { let (m, s, f) = (self.mesa(), self.saida(), self.sobra()); let e = |l: f32, t: f32, sobra: f32, r: f32| if sobra > 0.0 { 28.0 - r } else { (l - t * self.zoom) / 2.0 }; ((m.x + e(m.w, s.0, f.0, self.rolou.0)).round(), (m.y + e(m.h, s.1, f.1, self.rolou.1)).round()) }
    /// Quanto a imagem esta deslocada dentro da saida.
    fn desvio(&self) -> P { if self.recorta() { (0.0, 0.0) } else { let f = self.doc.margem(self.mat.unid); (f - self.doc.corte.x, f - self.doc.corte.y) } }
    fn vista(&self, p: P) -> P { let (c, d) = (self.canto(), self.desvio()); (c.0 + (p.0 + d.0) * self.zoom, c.1 + (p.1 + d.1) * self.zoom) }
    fn na_imagem(&self, p: P) -> P { let (c, d) = (self.canto(), self.desvio()); ((p.0 - c.0) / self.zoom - d.0, (p.1 - c.1) / self.zoom - d.1) }
    fn vista_de(&self, a: Area) -> Area { let p = self.vista((a.x, a.y)); area(p.0, p.1, a.w * self.zoom, a.h * self.zoom) }
    fn aproximar(&mut self, z: f32, x: f32, y: f32) { let antes = self.na_imagem((x, y)); self.justo = false; self.zoom = z.clamp(0.05, 8.0); let v = self.vista(antes); self.rolar(v.0 - x, v.1 - y); }

    // ---- Desfazer ----

    /// Guarda como estava antes de mudar. Mudancas seguidas com o mesmo nome contam como uma.
    fn lembrar(&mut self, serie: &'static str) { self.copiou = false; if !serie.is_empty() && serie == self.serie { return; } self.serie = serie; self.passado.push(self.doc.clone()); self.futuro.clear(); self.sujo = true; }
    fn voltar(&mut self, refaz: bool) {
        self.fim_do_texto();
        let Some(d) = (if refaz { self.futuro.pop() } else { self.passado.pop() }) else { return };
        let agora = std::mem::replace(&mut self.doc, d);
        if refaz { self.passado.push(agora) } else { self.futuro.push(agora) }
        (self.sel, self.serie, self.sujo, self.copiou) = (None, "", !self.passado.is_empty(), false);
    }

    // ---- O que a barra muda ----

    fn usar(&mut self, f: Fer) {
        self.fim_do_texto();
        self.fer = f;
        if f != Fer::Ponteiro { self.sel = None; }
        if f == Fer::Fundo && self.doc.cena.is_none() { self.lembrar(""); self.doc.cena = Some(Cena::ler(&txt("Scene"))); }
    }
    fn por_cena(&mut self, c: Option<Cena>, serie: &'static str) { if self.doc.cena == c { return; } self.lembrar(serie); self.doc.cena = c; if let Some(c) = c { ajustes::mudar("Scene", J::Txt(c.escrever())); if serie.is_empty() { ajustes::guardar(); } } }
    fn vestir(&mut self, serie: &'static str, f: impl Fn(&mut Marca)) { if let Some(d) = &mut self.digita { f(&mut d.m); return; } if let Some(n) = self.sel { self.lembrar(serie); f(&mut self.doc.marcas[n]); } }
    fn apagar(&mut self) { if let Some(n) = self.sel.take() { self.lembrar(""); self.doc.marcas.remove(n); } }
    fn arrastar_trilho(&mut self, x: f32) {
        let Some((q, a)) = self.puxa else { return };
        let v = |de: f32, ate: f32| (de + (ate - de) * parte_em(a, x)).round();
        match q {
            Ac::Tamanho => { let t = v(1.0, 20.0); if t != self.tam || self.sel.is_some() { self.tam = t; self.vestir("tamanho", |m| m.tam = t); ajustes::mudar("Ink", J::Num(t as f64)); } }
            Ac::Margem => if let Some(c) = self.doc.cena { self.por_cena(Some(Cena { margem: v(8.0, 160.0), ..c }), "margem"); },
            Ac::Cantos => if let Some(c) = self.doc.cena { self.por_cena(Some(Cena { cantos: v(0.0, 40.0), ..c }), "cantos"); },
            _ => {}
        }
    }
    fn fazer(&mut self, a: Ac) {
        let j = self.j;
        match a {
            Ac::Fer(f) => self.usar(f),
            Ac::Desfazer => self.voltar(false), Ac::Refazer => self.voltar(true),
            Ac::Ler => { if let Some(i) = self.pronta() { crate::casa::linha("snap", move || { let t = leitor::ler(&i); na_linha(move || match t { None => avisar(ATENCAO, "O Windows não tem o leitor de texto do seu idioma", "Ele vem com o pacote de idioma, nas Configurações do Windows.", None), Some(t) if t.is_empty() => avisar(LER, "Nenhum texto encontrado", "", None), Some(t) => { copiar(apoio(), Copia::Texto(&t)); avisar(CERTO, "Texto copiado", &t.chars().take(200).collect::<String>(), None) } }); }); } }
            Ac::Fixar => if let Some(i) = self.pronta() { let t = self.tiro.clone(); adiar(move || fixar(t, tomada::sob_o_mouse(), Some(Rc::new(i)))); },
            Ac::Copiar => if let Some(i) = self.pronta() { self.copiou = true; crate::casa::linha("snap", move || { let p = preparar(Copia::Foto(&i), None); na_linha(move || if copiar_pronto(apoio(), &p) { avisar(CERTO, "Captura copiada", "", None) } else { avisar(ATENCAO, "Outro programa está usando a área de transferência", "", None) }); }); },
            Ac::Salvar => self.salvar(None),
            Ac::Min => adiar(move || unsafe { let _ = ShowWindow(j.h(), SW_MINIMIZE); }),
            Ac::Max => {}
            Ac::Fechar => self.fechar(),
            Ac::Inteira => { self.lembrar(""); self.doc.corte = self.mat.tudo(); }
            Ac::Estilo(None) => self.por_cena(None, ""),
            Ac::Estilo(Some(e)) => { let c = self.doc.cena.unwrap_or_else(|| Cena::ler(&txt("Scene"))); self.por_cena(Some(Cena { estilo: e, ..c }), ""); }
            Ac::Cor(n) => { let c = ajustes::cor(TINTAS[n]); self.cor = c; self.vestir("", |m| m.cor = c); por("InkColor", J::Txt(TINTAS[n].into())); }
            Ac::Cobre(c) => { self.cobre = c; self.vestir("", |m| m.cobre = c); }
            Ac::Margem | Ac::Cantos | Ac::Tamanho => {}
        }
        if self.justo { self.justar(); }
        j.redesenhar();
    }

    // ---- Salvar ----

    fn pronta(&mut self) -> Option<Imagem> { self.fim_do_texto(); self.doc.pronta(&self.mat) }
    /// Sem caminho, no proprio arquivo da captura.
    fn salvar(&mut self, outro: Option<String>) {
        if self.gravando { return; }
        let Some(i) = self.pronta() else { return };
        self.gravando = true;
        let (j, t) = (self.j, self.tiro.clone());
        crate::casa::linha("snap", move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
            let r = match &outro { Some(c) => i.gravar(c).map(|_| String::new()), None => galeria::trocar(&t, &i).and_then(|_| galeria::salvar(&t)).map(|t| t.nome()) };
            let p = (outro.is_none() && r.is_ok() && sim("AutoCopy")).then(|| preparar(Copia::Foto(&i), None));
            na_linha(move || match r { Ok(n) => { if let Some(p) = p { copiar_pronto(apoio(), &p); } j.fechar(); avisar(CERTO, "Captura guardada", &n, None); } Err(e) => { FALHA.set(e.to_string()); j.avisar(FALHOU); } });
        });
    }
    fn fechar(&mut self) {
        self.fim_do_texto();
        let j = self.j;
        if !self.sujo || self.copiou { return j.fechar(); }
        let nome = self.tiro.nome();
        adiar(move || perguntar(j, FOTO, "Quer salvar o que você mudou?", &nome, &["Salvar", "Não salvar", "Cancelar"], move |n| match n { 0 => j.avisar(SALVAR), 1 => j.fechar(), _ => {} }));
    }

    // ---- Texto ----

    fn digitar(&mut self, m: Marca, qual: Option<usize>) { let v: Vec<char> = m.texto.chars().collect(); let n = v.len(); self.sel = qual; self.digita = Some(Digita { m, qual, v, pos: n, ancora: 0, aceso: true }); self.j.tempo(PISCAR, 530); }
    fn fim_do_texto(&mut self) {
        let Some(mut d) = self.digita.take() else { return };
        self.j.parar(PISCAR);
        d.m.texto = d.texto();
        let vazio = d.m.texto.trim().is_empty();
        match d.qual {
            None if vazio => {}
            None => { self.lembrar(""); self.doc.marcas.push(d.m); self.sel = Some(self.doc.marcas.len() - 1); }
            Some(n) if self.doc.marcas[n] == d.m => {}
            Some(n) => { self.lembrar(""); if vazio { self.doc.marcas.remove(n); self.sel = None; } else { self.doc.marcas[n] = d.m; self.sel = Some(n); } }
        }
    }
    fn tecla_no_texto(&mut self, t: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if t == VK_ESCAPE || ctrl && t == VK_RETURN { self.fim_do_texto(); return true; }
        let Some(d) = &mut self.digita else { return false };
        let (a, b) = d.faixa();
        match t {
            VK_LEFT => { let n = if a != b && !shift { a } else { d.pos.saturating_sub(1) }; d.ir(n, shift) }
            VK_RIGHT => { let n = if a != b && !shift { b } else { d.pos + 1 }; d.ir(n, shift) }
            VK_UP | VK_DOWN => { let (x, y, h) = d.lugar(d.pos); let n = d.em(x, if t == VK_UP { y - h * 0.5 } else { y + h * 1.5 }); d.ir(n, shift) }
            VK_HOME => { let n = d.v[..d.pos].iter().rposition(|c| *c == '\n').map_or(0, |n| n + 1); d.ir(n, shift) }
            VK_END => { let n = d.v[d.pos..].iter().position(|c| *c == '\n').map_or(d.v.len(), |n| d.pos + n); d.ir(n, shift) }
            VK_BACK => { if a == b { d.ancora = d.pos.saturating_sub(1); } d.escrever(""); }
            VK_DELETE => { if a == b { d.ancora = (d.pos + 1).min(d.v.len()); } d.escrever(""); }
            VK_RETURN => d.escrever("\n"),
            VK_A if ctrl => { d.ancora = 0; d.pos = d.v.len(); }
            VK_C | VK_X if ctrl => if a != b { copiar(self.j.0, Copia::Texto(&d.v[a..b].iter().collect::<String>())); if t == VK_X { d.escrever(""); } },
            VK_V if ctrl => { let c = crate::task::acoes::colar(self.j.h()); d.escrever(&c); }
            _ => return false,
        }
        true
    }

    // ---- Mouse ----

    fn alca_em(&self, p: P) -> Option<usize> {
        let perto = |v: &[P]| v.iter().position(|a| dist(*a, p) < 11.0);
        if self.recorta() { return perto(&alcas(self.vista_de(self.doc.corte))); }
        let m = &self.doc.marcas[self.sel?];
        if m.duas_pontas() { return perto(&[self.vista(m.pontos[0]), self.vista(m.pontos[1])]); }
        if m.em_caixa() { perto(&alcas(self.vista_de(m.quadro()))) } else { None }
    }
    fn achar(&self, p: P) -> Option<usize> { let f = 6.0 / self.zoom; let v = &self.doc.marcas; v.iter().rposition(|m| m.acerta(p, f, false)).or_else(|| v.iter().rposition(|m| m.acerta(p, f, true))) }
    fn apertar(&mut self, v: P, dupla: bool) {
        let p = self.na_imagem(v);
        (self.de, self.ultimo, self.guardou, self.serie) = (p, p, false, "");
        if self.espaco { self.alca = Some(11); self.ultimo = v; return; }
        if let Some(d) = &mut self.digita {
            let (o, l) = (d.m.pontos[0], d.m.clone());
            if (Marca { texto: d.texto(), ..l }).limites().folga(8.0 / self.zoom).tem(p.0, p.1) { let n = d.em(p.0 - o.0, p.1 - o.1); d.ir(n, false); if dupla { d.ancora = 0; d.pos = d.v.len(); } self.alca = Some(10); return; }
            // Clicar fora so termina a digitacao.
            self.fim_do_texto();
            return;
        }
        self.alca = self.alca_em(v);
        if self.recorta() {
            self.corte_antes = self.doc.corte;
            if self.alca.is_none() { self.alca = Some(if self.doc.corte.tem(p.0, p.1) && self.doc.corte != self.mat.tudo() { 8 } else { 9 }); }
            return;
        }
        if self.alca.is_some() { return; }
        let sob = self.achar(p);
        let texto = sob.filter(|n| self.doc.marcas[*n].tipo == Fer::Texto);
        if matches!(self.fer, Fer::Ponteiro | Fer::Fundo) || self.fer == Fer::Texto && texto.is_some() {
            self.sel = sob;
            if let Some(n) = texto.filter(|_| dupla || self.fer == Fer::Texto) { return self.digitar(self.doc.marcas[n].clone(), Some(n)); }
            if sob.is_some() { self.alca = Some(8); }
            return;
        }
        let mut m = Marca { tipo: self.fer, pontos: vec![p], cor: self.cor, tam: self.tam, unid: self.mat.unid, texto: String::new(), numero: 0, cobre: self.cobre };
        if self.fer == Fer::Texto { return self.digitar(m, None); }
        if self.fer == Fer::Numero { m.numero = self.doc.marcas.iter().filter(|m| m.tipo == Fer::Numero).map(|m| m.numero).max().unwrap_or(0) + 1; } else if !matches!(self.fer, Fer::Lapis | Fer::Marcador) { m.pontos.push(p); }
        self.lembrar("");
        self.guardou = true;
        self.doc.marcas.push(m);
        (self.sel, self.alca) = (Some(self.doc.marcas.len() - 1), Some(9));
    }
    fn puxar(&mut self, v: P, reto: bool) {
        let Some(q) = self.alca else { return };
        if q == 11 { self.rolar(self.ultimo.0 - v.0, self.ultimo.1 - v.1); self.ultimo = v; return; }
        let p = self.na_imagem(v);
        if q == 10 { if let Some(d) = &mut self.digita { let o = d.m.pontos[0]; let n = d.em(p.0 - o.0, p.1 - o.1); d.ir(n, true); } return; }
        let (dx, dy) = (p.0 - self.de.0, p.1 - self.de.1);
        if self.recorta() {
            if !self.guardou { self.lembrar(""); self.guardou = true; }
            let (t, c) = (self.mat.tudo(), self.corte_antes);
            let r = match q { 9 => entre(self.de, p), 8 => area((c.x + dx).clamp(0.0, t.w - c.w), (c.y + dy).clamp(0.0, t.h - c.h), c.w, c.h), q => esticar(c, q, (dx, dy), 8.0) };
            let (x, y, d, b) = (r.x.max(0.0).round(), r.y.max(0.0).round(), (r.x + r.w).min(t.w).round(), (r.y + r.h).min(t.h).round());
            if d - x >= 8.0 && b - y >= 8.0 { self.doc.corte = area(x, y, d - x, b - y); }
            return;
        }
        let Some(n) = self.sel else { return };
        if !self.guardou { self.lembrar(""); self.guardou = true; }
        let (z, u) = (self.zoom, self.ultimo);
        let m = &mut self.doc.marcas[n];
        if q == 8 || q == 9 && m.tipo == Fer::Numero { m.mover((p.0 - u.0, p.1 - u.1)); }
        else if m.duas_pontas() { let i = if q == 9 { 1 } else { q.min(1) }; m.pontos[i] = if reto { alinhar(m.pontos[1 - i], p) } else { p }; }
        else if q == 9 && m.em_caixa() { m.pontos[1] = if reto { quadrado(m.pontos[0], p) } else { p }; }
        else if q == 9 { if reto { let a = m.pontos[0]; m.pontos.truncate(1); m.pontos.push(alinhar(a, p)); } else if dist(p, *m.pontos.last().unwrap()) * z > 2.0 { m.pontos.push(p); } }
        else { let r = esticar(m.quadro(), q, (p.0 - u.0, p.1 - u.1), 6.0); m.pontos = vec![(r.x, r.y), (r.x + r.w, r.y + r.h)]; }
        self.ultimo = p;
    }
    fn soltar(&mut self) {
        if self.alca.take() == Some(9) && !self.recorta() { if let Some(n) = self.sel {
            if self.doc.marcas[n].vazia() { self.doc.marcas.remove(n); self.passado.pop(); self.sel = None; self.sujo = !self.passado.is_empty(); }
            // O proximo traco comeca limpo.
            else if matches!(self.doc.marcas[n].tipo, Fer::Lapis | Fer::Marcador) { self.sel = None; }
        } }
        if self.justo { self.justar(); }
    }
    fn tecla(&mut self, t: VIRTUAL_KEY) -> bool {
        let (ctrl, shift, alt_) = teclas();
        if ctrl && t == VK_S { if shift { self.j.avisar(EM_OUTRO); } else { self.salvar(None); } return true; }
        if self.digita.is_some() { return self.tecla_no_texto(t, ctrl, shift); }
        let p = if shift { 10.0 } else { 1.0 };
        let empurra = |e: &mut Editor, d: P| if let Some(n) = e.sel { e.lembrar("empurrar"); e.doc.marcas[n].mover(d); };
        match t {
            VK_Z if ctrl => self.voltar(shift), VK_Y if ctrl => self.voltar(true),
            VK_C if ctrl => self.fazer(Ac::Copiar),
            VK_0 | VK_NUMPAD0 if ctrl => self.justo = true,
            VK_1 | VK_NUMPAD1 if ctrl => { let m = self.mesa(); self.aproximar(1.0 / self.mat.unid, m.w / 2.0, m.y + m.h / 2.0); }
            VK_W if ctrl => self.fechar(),
            VK_DELETE | VK_BACK => self.apagar(),
            VK_LEFT => empurra(self, (-p, 0.0)), VK_RIGHT => empurra(self, (p, 0.0)), VK_UP => empurra(self, (0.0, -p)), VK_DOWN => empurra(self, (0.0, p)),
            VK_SPACE => self.espaco = true,
            VK_RETURN if self.recorta() => self.usar(Fer::Ponteiro),
            VK_ESCAPE => if self.sel.take().is_none() { if self.recorta() { self.usar(Fer::Ponteiro) } else { self.fechar() } },
            _ if !ctrl && !alt_ => match FERS.iter().find(|f| f.3 as u16 == t.0) { Some(f) => self.usar(f.0), None => return false },
            _ => return false,
        }
        if self.justo { self.justar(); }
        true
    }

    // ---- Desenho ----

    fn cabeca(&mut self, d: &Tela, t: &Tema, w: f32) {
        let mut v = vec![];
        d.cheio(area(0.0, 0.0, w, TOPO), 0.0, t.lado);
        d.linha(0.0, TOPO - 1.0, w, t.sobre);
        let sobre = self.bot.sobre;
        let mut plana = |x: f32, i: &str, a: Ac, n: &'static str, vale: bool| { let q = area(x, 13.0, 36.0, 34.0); if sobre == Some(a) && vale { d.cheio(q, 9.0, t.sobre); } let f = || d.colorido(i, area(q.x + 7.5, q.y + 6.5, 21.0, 21.0)); f(); if !vale { d.cheio(q, 9.0, Tinta { a: 0.68, ..t.lado }); } v.push((q, a, n)); };
        plana(12.0, DESFAZER, Ac::Desfazer, "Desfazer  Ctrl+Z", !self.passado.is_empty());
        plana(50.0, REFAZER, Ac::Refazer, "Refazer  Ctrl+Y", !self.futuro.is_empty());
        // Os botoes do Windows, no lugar em que a mao ja os procura.
        let ls = d.medida("Salvar", 13.0, false).ceil() + 32.0;
        let xs = w - 138.0 - 12.0 - ls;
        plana(xs - 122.0, LER, Ac::Ler, "Copiar o texto da imagem", true);
        plana(xs - 84.0, FIXAR, Ac::Fixar, "Fixar na tela", true);
        plana(xs - 46.0, COPIAR, Ac::Copiar, "Copiar  Ctrl+C", true);
        let q = area(xs, 14.0, ls, 32.0);
        pilula(d, t, q, "Salvar", Some(t.destaque), sobre == Some(Ac::Salvar), !self.gravando);
        v.push((q, Ac::Salvar, "Ctrl+S"));
        let cheia = unsafe { IsZoomed(self.j.h()).as_bool() };
        for (n, (s, a, nome)) in [("\u{E921}", Ac::Min, "Minimizar"), (if cheia { "\u{E923}" } else { "\u{E922}" }, Ac::Max, ""), ("\u{E8BB}", Ac::Fechar, "Fechar")].into_iter().enumerate() {
            let q = area(w - 138.0 + n as f32 * 46.0, 0.0, 46.0, 32.0);
            let em = sobre == Some(a);
            if em { d.cheio(q, 0.0, if a == Ac::Fechar { tinta(0xFFC42B1C) } else { t.sobre }); }
            d.simbolo(s, q, 10.0, if em && a == Ac::Fechar { BRANCO } else { t.texto });
            v.push((q, a, nome));
        }
        // As ferramentas ficam no meio enquanto ha espaco; sem ele, cedem para a esquerda.
        let l = 38.0 * 12.0 + 8.0;
        let g = area(((w - l) / 2.0).min(xs - 134.0 - l).max(96.0).round(), 9.0, l, 42.0);
        d.cheio(g, 13.0, t.cartao);
        d.contorno(g, 13.0, t.borda, 1.0);
        for (n, (f, i, nome, _)) in FERS.into_iter().enumerate() { let q = area(g.x + 4.0 + n as f32 * 38.0, g.y + 4.0, 38.0, 34.0); ferramenta(d, t, area(q.x + 1.0, q.y, 36.0, 34.0), i, 22.0, self.fer == f, sobre == Some(Ac::Fer(f))); v.push((q, Ac::Fer(f), nome)); }
        self.ajustes_da_vez(d, t, w, &mut v);
        self.bot.v = v;
    }
    /// A segunda linha: o que a ferramenta em uso ajusta.
    fn ajustes_da_vez(&self, d: &Tela, t: &Tema, w: f32, v: &mut Vec<(Area, Ac, &'static str)>) {
        enum Op { Dica(&'static str), Botao(&'static str, Ac), Bola(Option<(u32, u32)>, bool, Ac, &'static str), Nomes, Trilho(&'static str, f32, Ac), Vao }
        let (y, m) = (56.0, self.sel.and_then(|n| self.doc.marcas.get(n)).or(self.digita.as_ref().map(|d| &d.m)));
        let (tipo, cor, cobre, tam) = m.map_or((self.fer, self.cor, self.cobre, self.tam), |m| (m.tipo, m.cor, m.cobre, m.tam));
        let mut o = vec![];
        match tipo {
            Fer::Ponteiro => o.push(Op::Dica("Clique em uma marca para mover, mudar ou apagar")),
            Fer::Recortar => o.extend([Op::Dica("Arraste para recortar"), Op::Vao, Op::Botao("Imagem inteira", Ac::Inteira)]),
            Fer::Fundo => {
                let c = self.doc.cena;
                o.push(Op::Bola(None, c.is_none(), Ac::Estilo(None), "Sem fundo"));
                for (n, e) in ESTILOS.iter().enumerate() { o.push(Op::Bola(Some(*e), c.is_some_and(|c| c.estilo == n), Ac::Estilo(Some(n)), "")); }
                if let Some(c) = c { o.extend([Op::Trilho("Margem", (c.margem - 8.0) / 152.0, Ac::Margem), Op::Trilho("Cantos", c.cantos / 40.0, Ac::Cantos)]); }
            }
            _ => {
                if tipo == Fer::Esconder { o.push(Op::Nomes); }
                if tipo != Fer::Esconder || cobre == Cobre::Tarja { if tipo == Fer::Esconder { o.push(Op::Vao); } for (n, c) in TINTAS.iter().enumerate() { let c = ajustes::cor(c); o.push(Op::Bola(Some((c, c)), c == cor, Ac::Cor(n), "")); } }
                if tipo != Fer::Esconder { o.push(Op::Trilho("Tamanho", (tam - 1.0) / 19.0, Ac::Tamanho)); }
            }
        }
        const COBRES: [&str; 3] = ["Blocos", "Desfoque", "Tarja"];
        let nomes: f32 = COBRES.iter().map(|n| d.medida(n, 12.5, false).ceil() + 24.0).sum::<f32>() + 4.0;
        let l = |o: &Op| match o { Op::Dica(s) => d.medida(s, 12.5, false).ceil() + 2.0, Op::Botao(s, _) => d.medida(s, 12.5, false).ceil() + 26.0, Op::Bola(..) => 30.0, Op::Nomes => nomes, Op::Trilho(s, ..) => 16.0 + d.medida(s, 12.0, false).ceil() + 8.0 + 120.0, Op::Vao => 14.0 };
        let mut x = ((w - o.iter().map(l).sum::<f32>()) / 2.0).round();
        for q in &o {
            let lq = l(q);
            match q {
                Op::Dica(s) => d.texto(s, area(x, y, lq, 34.0), 12.5, false, Lado::Esq, t.fraco),
                Op::Botao(s, a) => { let r = area(x, y + 3.0, lq, 28.0); pilula(d, t, r, s, None, self.bot.sobre == Some(*a), true); v.push((r, *a, "")); }
                Op::Bola(c, on, a, nome) => {
                    let (mx, my) = (x + 15.0, y + 17.0);
                    if *on { elipse(d, area(mx - 12.0, my - 12.0, 24.0, 24.0), None, Some((t.destaque, 2.0))); }
                    let r = area(mx - 8.5, my - 8.5, 17.0, 17.0);
                    match c { Some(c) => degrade(d, r, 8.5, *c), None => unsafe { d.rt.DrawLine(windows_numerics::Vector2 { X: mx - 5.0, Y: my + 5.0 }, windows_numerics::Vector2 { X: mx + 5.0, Y: my - 5.0 }, d.cor(tinta(0xFFFF453A)), 1.6, None) } }
                    elipse(d, r, None, Some((t.trilho, 1.0)));
                    v.push((area(x, y + 2.0, 30.0, 30.0), *a, nome));
                }
                Op::Nomes => { let c = [Cobre::Blocos, Cobre::Desfoque, Cobre::Tarja]; let i = |b: Option<Cobre>| b.and_then(|b| c.iter().position(|c| *c == b)); let s = if let Some(Ac::Cobre(c)) = self.bot.sobre { Some(c) } else { None }; for (n, a) in segmentos(d, t, x + lq, y + 17.0, &COBRES, i(Some(cobre)), i(s)).into_iter().enumerate() { v.push((a, Ac::Cobre(c[n]), "")); } }
                Op::Trilho(s, p, a) => { let n = d.medida(s, 12.0, false).ceil(); d.texto(s, area(x + 16.0, y, n + 2.0, 34.0), 12.0, false, Lado::Esq, t.fraco); let r = area(x + 24.0 + n, y + 5.0, 120.0, 24.0); trilho(d, t, r, p.clamp(0.0, 1.0)); v.push((r, *a, "")); }
                Op::Vao => {}
            }
            x += lq;
        }
    }
    fn na_mesa(&self, d: &Tela, t: &Tema) {
        let (c, s, z) = (self.canto(), self.saida(), self.zoom);
        let a = area(c.0, c.1, s.0 * z, s.1 * z);
        for i in 0..12 { let f = 16.0 - i as f32 * 1.4; d.cheio(area(a.x - f, a.y - f + 5.0, a.w + f * 2.0, a.h + f * 2.0 - 2.0), f, tinta(0x07000000)); }
        d.em(c.0, c.1, z, || self.doc.pintar(d, &self.mat, self.recorta(), self.digita.as_ref().and_then(|d| d.qual)));
        let bola = |p: P| elipse(d, area(p.0 - 5.0, p.1 - 5.0, 10.0, 10.0), Some(BRANCO), Some((t.destaque, 1.6)));
        if self.recorta() {
            let r = self.vista_de(self.doc.corte);
            for b in [area(a.x, a.y, a.w, r.y - a.y), area(a.x, r.y + r.h, a.w, a.y + a.h - r.y - r.h), area(a.x, r.y, r.x - a.x, r.h), area(r.x + r.w, r.y, a.x + a.w - r.x - r.w, r.h)] { if b.w > 0.0 && b.h > 0.0 { d.cheio(b, 0.0, tinta(0x90000000)); } }
            d.contorno(r.folga(0.75), 0.0, BRANCO, 1.5);
            for i in 1..3 { let f = i as f32 / 3.0; d.cheio(area(r.x + r.w * f, r.y, 0.75, r.h), 0.0, tinta(0x70FFFFFF)); d.cheio(area(r.x, r.y + r.h * f, r.w, 0.75), 0.0, tinta(0x70FFFFFF)); }
            for p in alcas(r) { bola(p); }
        } else if let Some(q) = &self.digita {
            let (p, v) = (self.vista(q.m.pontos[0]), &q.v);
            if let Some(l) = q.layout() {
                let (s, e) = q.faixa();
                if s != e { let mut m = vec![DWRITE_HIT_TEST_METRICS::default(); v.len() + 2]; let mut n = 0; unsafe { if l.HitTestTextRange(q.em16(s), q.em16(e) - q.em16(s), 0.0, 0.0, Some(&mut m), &mut n).is_ok() { for m in &m[..n as usize] { d.cheio(area(p.0 + m.left * z, p.1 + m.top * z, m.width.max(3.0) * z, m.height * z), 2.0, Tinta { a: 0.4, ..t.destaque }); } } } }
                d.em(p.0, p.1, z, || unsafe { d.rt.DrawTextLayout(Default::default(), &l, d.cor(tinta(q.m.cor)), windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_NONE) });
            }
            let (x, y, h) = q.lugar(q.pos);
            if q.aceso { d.cheio(area(p.0 + x * z - 0.75, p.1 + y * z, 1.8, h * z), 0.9, tinta(q.m.cor)); }
        } else if let Some(m) = self.sel.and_then(|n| self.doc.marcas.get(n)) {
            if m.duas_pontas() { bola(self.vista(m.pontos[0])); bola(self.vista(m.pontos[1])); return; }
            let r = self.vista_de(m.limites());
            d.contorno(r.folga(4.6), 3.0, t.destaque, 1.2);
            if m.em_caixa() { for p in alcas(r) { bola(p); } }
        }
    }
}
thread_local! { static FALHA: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }
impl Peca for Editor {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        self.medida = (w, h);
        if self.justo { self.justar(); }
        let (t, m) = (ajustes::tema(), self.mesa());
        d.cheio(area(0.0, 0.0, w, h), 0.0, t.fundo);
        d.cortar(m, || self.na_mesa(d, &t));
        // Onde se esta, quando a imagem passa da janela.
        let (s, f) = (self.saida(), self.sobra());
        if f.1 > 0.0 { let l = m.h * m.h / (s.1 * self.zoom + 56.0); d.cheio(area(w - 9.0, m.y + (m.h - l) * self.rolou.1 / f.1, 5.0, l), 2.5, t.trilho); }
        if f.0 > 0.0 { let l = m.w * m.w / (s.0 * self.zoom + 56.0); d.cheio(area((m.w - l) * self.rolou.0 / f.0, h - 9.0, l, 5.0), 2.5, t.trilho); }
        let i = format!("{:.0} × {:.0}   {:.0}%", s.0, s.1, self.zoom * self.mat.unid * 100.0);
        let l = d.medida(&i, 12.0, false).ceil() + 20.0;
        let q = area(w - 14.0 - l, h - 36.0, l, 24.0);
        d.cheio(q, 12.0, Tinta { a: 0.8, ..t.lado });
        d.texto(&i, q, 12.0, false, Lado::Meio, t.fraco);
        self.cabeca(d, &t, w);
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Placa => { self.j = j; self.mat = self.mat.outra(); return true; }
            E::Move(x, y) => { self.mouse = (x, y); if self.puxa.is_some() { self.arrastar_trilho(x); } else if self.alca.is_some() { self.puxar((x, y), teclas().1); } else if !self.bot.mover(x, y) { return true; } }
            E::Saiu => { if !self.bot.sair() { return true; } }
            E::Desce(x, y, dupla) => {
                if y < TOPO { if let Some(a @ (Ac::Margem | Ac::Cantos | Ac::Tamanho)) = self.bot.descer(x, y) { self.serie = ""; self.puxa = self.bot.onde(a).map(|q| (a, q)); self.bot.preso = None; self.arrastar_trilho(x); } }
                else { self.apertar((x, y), dupla); }
            }
            E::Sobe(x, y) => { if self.puxa.take().is_some() { ajustes::guardar(); self.serie = ""; if self.justo { self.justar(); } } else if let Some(a) = self.bot.subir(x, y) { self.fazer(a); } else { self.soltar(); } }
            E::Roda(n, x, y) => { let (c, s, _) = teclas(); if c { self.aproximar(self.zoom * 1.15f32.powf(n), x, y); } else if s { self.rolar(-n * 60.0, 0.0); } else { self.rolar(0.0, -n * 60.0); } }
            E::Tecla(t) => if !self.tecla(t) { return false; },
            E::Solta(VK_SPACE) => self.espaco = false,
            E::Letra(c) => if let Some(d) = self.digita.as_mut().filter(|_| !c.is_control()) { d.escrever(&c.to_string()); },
            E::Tempo(PISCAR) => if let Some(d) = &mut self.digita { d.aceso = !d.aceso; },
            E::Tempo(SALVAR) => self.salvar(None),
            E::Tempo(EM_OUTRO) => { let n = self.tiro.nome(); adiar(move || if let Some(c) = modal(|| onde_salvar(j, &n)) { OUTRO.set(Some(c)); j.avisar(5); }); }
            E::Tempo(5) => if let Some(c) = OUTRO.take() { self.salvar(Some(c)); },
            E::Tempo(FALHOU) => { self.gravando = false; let f = FALHA.take(); adiar(move || perguntar(j, ATENCAO, "Não deu certo", &f, &["OK"], |_| {})); }
            E::Fechar => self.fechar(),
            E::Medida | E::Tema => if self.justo { self.justar(); } else { self.rolar(0.0, 0.0); },
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { if self.alca.is_some() || self.puxa.is_some() { return Zona::Dentro; } match self.bot.em(x, y) { Some(Ac::Max) => Zona::Maximizar, Some(_) => Zona::Dentro, None if y < 54.0 => Zona::Titulo, None => Zona::Dentro } }
    fn cursor(&self) -> PCWSTR {
        if self.mouse.1 < TOPO && self.alca.is_none() { return IDC_ARROW; }
        if self.espaco { return IDC_SIZEALL; }
        if self.digita.is_some() { return IDC_IBEAM; }
        if let Some(a) = self.alca.or_else(|| self.alca_em(self.mouse)).filter(|a| *a < 9) { return if !self.recorta() && self.sel.is_some_and(|n| self.doc.marcas[n].duas_pontas()) { IDC_SIZEALL } else { ponteiro_da_alca(a) }; }
        match self.fer { Fer::Ponteiro | Fer::Fundo => if self.achar(self.na_imagem(self.mouse)).is_some() { IDC_SIZEALL } else { IDC_ARROW }, Fer::Texto => IDC_IBEAM, _ => IDC_CROSS }
    }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica() }
}
thread_local! { static OUTRO: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) }; }
fn onde_salvar(j: Jan, nome: &str) -> Option<String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, FileSaveDialog, IFileSaveDialog, SIGDN_FILESYSPATH};
    use windows::core::w;
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("PNG"), pszSpec: w!("*.png") }, COMDLG_FILTERSPEC { pszName: w!("JPG"), pszSpec: w!("*.jpg") }]);
        let _ = d.SetDefaultExtension(w!("png"));
        let n = std::path::Path::new(nome).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let _ = d.SetFileName(&windows::core::HSTRING::from(n));
        if let Ok(p) = crate::casco::item(&galeria::pasta()) { let _ = d.SetFolder(&p); }
        d.Show(Some(j.h())).ok()?;
        let n = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = n.to_string().ok();
        CoTaskMemFree(Some(n.0 as *const _));
        s
    }
}

pub fn fotos(destino: &str, foto_: Imagem, k: f32) -> windows::core::Result<()> {
    let f = Rc::new(foto_);
    for caso in ["marcas", "recorte", "fundo", "texto"] {
        let mut e = Editor::novo(Tiro { k: 1.0, ..Tiro::de_mentira() }, f.clone());
        let m = |t, p: Vec<P>, cor| Marca { tipo: t, pontos: p, cor, tam: 5.0, unid: 1.0, texto: String::new(), numero: 1, cobre: Cobre::Blocos };
        e.doc.marcas = vec![m(Fer::Seta, vec![(120.0, 420.0), (380.0, 220.0)], 0xFFFF453A), m(Fer::Caixa, vec![(420.0, 120.0), (760.0, 300.0)], 0xFFFF9F0A), m(Fer::Elipse, vec![(800.0, 120.0), (1000.0, 280.0)], 0xFF30D158), m(Fer::Marcador, vec![(420.0, 380.0), (560.0, 384.0), (760.0, 380.0)], 0xFFFFD60A), m(Fer::Numero, vec![(860.0, 420.0)], 0xFF0A84FF), Marca { texto: "Olhe aqui\nnesta linha".into(), ..m(Fer::Texto, vec![(120.0, 440.0)], 0xFFFFFFFF) }, m(Fer::Esconder, vec![(420.0, 440.0), (760.0, 560.0)], 0xFF000000), m(Fer::Lapis, vec![(820.0, 520.0), (880.0, 480.0), (940.0, 560.0), (1000.0, 500.0)], 0xFFBF5AF2), m(Fer::Linha, vec![(100.0, 60.0), (300.0, 60.0)], 0xFF1D1D1F)];
        match caso { "recorte" => { e.fer = Fer::Recortar; e.doc.corte = area(200.0, 80.0, 700.0, 420.0); } "fundo" => { e.fer = Fer::Fundo; e.doc.cena = Some(Cena { estilo: 1, margem: 56.0, cantos: 14.0 }); } "texto" => { let q = e.doc.marcas[5].clone(); e.digitar(q, Some(5)); e.fer = Fer::Texto; } _ => { e.fer = Fer::Ponteiro; e.sel = Some(1); e.passado.push(e.doc.clone()); } }
        super::peca::foto(&format!("{destino}\\editor-{caso}.bmp"), &mut e, 1120.0, 760.0, k, 0xFF000000)?;
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    fn e() -> Editor { let mut e = Editor::novo(Tiro { k: 1.0, ..Tiro::de_mentira() }, Rc::new(Imagem { w: 400, h: 300, alfa: false, p: vec![90; 400 * 300 * 4] })); e.medida = (1000.0, 700.0); e.justar(); e }
    fn traco(e: &mut Editor, a: P, b: P) { let (a, b) = (e.vista(a), e.vista(b)); e.apertar(a, false); e.puxar(b, false); e.soltar(); }
    #[test] fn desenha_move_e_desfaz() {
        let mut e = e();
        assert_eq!(e.zoom, 1.0);
        traco(&mut e, (50.0, 50.0), (150.0, 100.0));
        assert_eq!((e.doc.marcas.len(), e.sel, e.sujo), (1, Some(0), true));
        assert_eq!(e.doc.marcas[0].pontos, [(50.0, 50.0), (150.0, 100.0)]);
        // Um clique sem arrastar nao deixa nada.
        traco(&mut e, (300.0, 200.0), (300.0, 200.0));
        assert_eq!(e.doc.marcas.len(), 1);
        e.usar(Fer::Ponteiro);
        traco(&mut e, (100.0, 75.0), (110.0, 95.0));
        assert_eq!(e.doc.marcas[0].pontos[0], (60.0, 70.0));
        e.voltar(false);
        assert_eq!(e.doc.marcas[0].pontos[0], (50.0, 50.0));
        e.voltar(false);
        assert!(e.doc.marcas.is_empty() && !e.sujo);
        e.voltar(true);
        assert_eq!(e.doc.marcas.len(), 1);
    }
    #[test] fn recorta_e_as_marcas_acompanham() {
        let mut e = e();
        traco(&mut e, (100.0, 100.0), (200.0, 150.0));
        e.usar(Fer::Recortar);
        traco(&mut e, (50.0, 60.0), (350.0, 260.0));
        assert_eq!(e.doc.corte, area(50.0, 60.0, 300.0, 200.0));
        e.usar(Fer::Ponteiro);
        e.justar();
        let v = e.vista((100.0, 100.0));
        assert_eq!(e.na_imagem(v), (100.0, 100.0));
        let i = e.doc.pronta(&e.mat).unwrap();
        assert_eq!((i.w, i.h), (300, 200));
    }
    #[test] fn escreve_e_reabre_o_texto() {
        let mut e = e();
        e.usar(Fer::Texto);
        let v = e.vista((40.0, 40.0));
        e.apertar(v, false);
        for c in "Olá é".chars() { e.digita.as_mut().unwrap().escrever(&c.to_string()); }
        e.tecla_no_texto(VK_BACK, false, false);
        e.tecla_no_texto(VK_HOME, false, false);
        e.digita.as_mut().unwrap().escrever("¡");
        e.fim_do_texto();
        assert_eq!(e.doc.marcas[0].texto, "¡Olá ");
        e.apertar(v, false);
        assert!(e.digita.is_some());
        // Reaberto, vem todo selecionado: escrever troca.
        e.digita.as_mut().unwrap().escrever("");
        e.fim_do_texto();
        assert!(e.doc.marcas.is_empty());
    }
    #[test] fn numeros_seguem_a_conta() { let mut e = e(); e.usar(Fer::Numero); for x in [50.0, 150.0, 250.0] { traco(&mut e, (x, 60.0), (x, 60.0)); } assert_eq!(e.doc.marcas.iter().map(|m| m.numero).collect::<Vec<_>>(), [1, 2, 3]); }
}
