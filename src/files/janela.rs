//! A janela do MacFiles: barra lateral, guias, caminho, busca, a lista e o rodape. O que cada escolha faz esta em `acoes`.
use super::acoes::{self, Acao};
use super::campo::{Campo, Fez};
use super::figuras::{self, Qual};
use super::guia::{Guia, mesma, titulo};
use super::lista::{Diz, Modo};
use super::lugares::{self, Lugar};
use super::pasta::{self, COMPUTADOR, Item, Por, tamanho};
use super::{CASA, ajustes, icones};
use crate::ajustes::largo;
use crate::json::J;
use crate::snap::peca::*;
use crate::tela::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

pub const LADO: f32 = 204.0; const GUIAS: f32 = 40.0; const BARRA: f32 = 48.0; pub const TOPO: f32 = GUIAS + BARRA; pub const PE: f32 = 32.0;
const ANDAR: usize = 1; const PISCAR: usize = 2; const SUMIR: usize = 3;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum B { Voltar, Avancar, Caminho, Migalha(usize), Busca, Limpar, Pasta, Ordem, Vista, Extrair, Guia(u32), FecharGuia(u32), Mais, Min, Max, Fechar, Secao(usize), Lugar(usize), Ajustes, Zoom, Rolagem, Parar }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Onde { Lista, Caminho, Busca, Nome }
/// O que esta embaixo do que vem arrastado.
#[derive(Clone, PartialEq, Debug)]
pub enum Sob { Nada, Pasta(String), DoLado(usize, String), Migalha(usize, String), Item(usize, String), Vao(usize) }
const SECOES: [&str; 6] = ["Favoritos", "Galeria", "Fixados", "Recentes", "Nuvem", "Locais"];
enum Que { Cabeca(usize), Lugar(usize), Aviso }
struct Linha { chave: String, y: f32, h: f32, que: Que }
#[derive(Default)]
pub struct Lateral { pub fixados: Vec<Lugar>, pub recentes: Vec<Lugar>, pub nuvens: Vec<Lugar>, pub discos: Vec<Lugar>,
    /// Todos os que aparecem agora, na ordem, e quais deles sao fixados.
    todos: Vec<(Lugar, Option<usize>)>, rolou: f32, fim: f32, ys: HashMap<String, f32>, linhas: Vec<Linha> }
struct Pego { n: usize, de: f32, y: f32, andou: bool }
/// Algo demorado, com barra e Cancelar. So aparece se passar de meio segundo.
pub struct Trabalho { pub texto: String, pub parte: f32, pub parar: Arc<AtomicBool>, pub desde: Instant }
/// Quanto pesa o que esta escolhido.
#[derive(Default)]
struct Peso { de: Vec<String>, texto: String, parar: Arc<AtomicBool>, somando: bool, de_novo: bool }

pub struct Janela {
    pub j: Jan, pub guias: Vec<Guia>, pub atual: usize, pub fechadas: Vec<String>, pub onde: Onde, caminho: Campo, busca: Campo, pub nome: Campo, pub nomeando: Option<Item>,
    pub lado: Lateral, b: Botoes<B>, migalhas: Vec<(Area, String)>, pego: Option<Pego>, pub sob: Sob, peso: Peso, pub trabalho: Option<Trabalho>, pub aviso: Option<String>,
    pub espiada: Option<super::espiar::Aberta>, imagens: HashMap<String, ID2D1Bitmap>, medida: (f32, f32), viva: bool, piscou: Instant, quadro: Instant, andando: bool, rolagem: Option<f32>, titulo: String, pub escolha: Option<super::escolher::Escolha>,
}
thread_local! { static JANELAS: RefCell<Vec<(Jan, Rc<RefCell<Janela>>)>> = const { RefCell::new(vec![]) }; }
struct Casca(Rc<RefCell<Janela>>);

/// Usa a janela, se ela ainda existir e ninguem estiver nela.
pub fn com<T>(j: Jan, f: impl FnOnce(&mut Janela) -> T) -> Option<T> { let n = JANELAS.with_borrow(|v| v.iter().find(|n| n.0 == j).map(|n| n.1.clone()))?; let mut n = n.try_borrow_mut().ok()?; Some(f(&mut n)) }
pub fn todas() -> Vec<Jan> { JANELAS.with_borrow(|v| v.iter().map(|n| n.0).collect()) }
pub fn em_todas(mut f: impl FnMut(&mut Janela)) { for j in todas() { com(j, |n| { f(n); j.redesenhar(); }); } }
pub fn redesenhar_todas() { for j in todas() { j.redesenhar(); } super::espiar::redesenhar(); }
/// O que chega de fora da linha vai para a guia, esteja em que janela estiver.
pub fn na_guia(id: u32, f: impl FnOnce(&mut Guia)) {
    for j in todas() { if com(j, |n| n.guias.iter().any(|g| g.id == id)) == Some(true) { com(j, |n| { let g = n.guias.iter().position(|g| g.id == id).unwrap(); f(&mut n.guias[g]); if g == n.atual { n.mudou(); } j.redesenhar(); }); return; } }
}

impl Janela {
    pub fn nova(j: Jan) -> Janela {
        Janela { j, guias: vec![], atual: 0, fechadas: vec![], onde: Onde::Lista, caminho: Campo::default(), busca: Campo::default(), nome: Campo::default(), nomeando: None, lado: Lateral::default(), b: Botoes::default(), migalhas: vec![], pego: None, sob: Sob::Nada, peso: Peso::default(), trabalho: None, aviso: None, espiada: None, imagens: HashMap::new(), medida: (1080.0, 680.0), viva: true, piscou: Instant::now(), quadro: Instant::now(), andando: false, rolagem: None, titulo: String::new(), escolha: None }
    }
    pub fn guia(&mut self) -> &mut Guia { &mut self.guias[self.atual] }
    pub fn aqui(&self) -> &Guia { &self.guias[self.atual] }
    pub fn escolhidos(&self) -> Vec<String> { self.aqui().lista.escolhidos().map(|i| i.caminho.clone()).collect() }

    // ---- Guias ----

    pub fn abrir_guia(&mut self, c: &str, escolher: Option<String>) {
        let mut g = Guia::nova(c);
        if let Some(e) = &self.escolha { g.lista.varios = e.varios(); g.filtro = e.filtro(); }
        g.ir(c, escolher, false);
        self.guias.push(g);
        self.mostrar_guia(self.guias.len() - 1);
    }
    pub fn mostrar_guia(&mut self, n: usize) {
        if n >= self.guias.len() { return; }
        self.atual = n;
        let t = self.aqui().busca.clone();
        self.busca.por(&t);
        (self.onde, self.nomeando) = (Onde::Lista, None);
        self.mudou();
    }
    pub fn fechar_guia(&mut self, id: u32) {
        let Some(n) = self.guias.iter().position(|g| g.id == id) else { return };
        if self.guias.len() == 1 { self.j.fechar(); return; }
        let g = self.guias.remove(n);
        self.fechadas.push(g.caminho.clone());
        if n == self.atual { self.mostrar_guia(n.min(self.guias.len() - 1)); } else if n < self.atual { self.atual -= 1; }
        self.j.redesenhar();
    }
    pub fn ir(&mut self, c: &str, escolher: Option<String>) { self.busca.por(""); self.onde = Onde::Lista; self.guia().ir(c, escolher, true); self.mudou(); }
    /// A guia da frente mudou de pasta, de itens ou de escolha.
    pub fn mudou(&mut self) {
        if self.aqui().busca.is_empty() && !self.busca.vazio() && self.onde != Onde::Busca { self.busca.por(""); }
        let t = match &self.escolha { Some(e) => e.titulo.clone(), None => self.aqui().titulo.clone() };
        if t != self.titulo && self.j.0 != 0 { let l = largo(&t); unsafe { let _ = SetWindowTextW(self.j.h(), PCWSTR(l.as_ptr())); } }
        self.titulo = t;
        if self.aqui().nomear && self.aqui().achou() { self.guia().nomear = false; self.nomear(); }
        self.pesar();
        self.escolheu();
        self.andar();
        if self.j.0 != 0 { self.j.redesenhar(); }
    }
    /// A espiada e a janela de escolha acompanham o que esta escolhido.
    fn escolheu(&mut self) {
        if self.espiada.is_some() { let i = self.aqui().lista.focado().cloned(); let j = self.j; adiar(move || super::espiar::trocar(j, i)); }
        let v: Vec<Item> = if self.escolha.is_some() { self.aqui().lista.escolhidos().cloned().collect() } else { vec![] };
        if let Some(e) = &mut self.escolha { e.mudou(&v); }
    }

    // ---- Peso da selecao ----

    fn pesar(&mut self) {
        let v: Vec<Item> = self.aqui().lista.escolhidos().cloned().collect();
        let p = &mut self.peso;
        if v.is_empty() || v.iter().all(|i| !i.pasta || i.disco()) {
            p.parar.store(true, SeqCst);
            *p = Peso { texto: if v.is_empty() { String::new() } else if v.iter().all(|i| i.disco()) { format!("{} livres de {}", tamanho(v.iter().map(|i| i.livre).sum()), tamanho(v.iter().map(|i| i.tamanho).sum())) } else { tamanho(v.iter().map(|i| i.tamanho).sum()) }, ..Default::default() };
            return;
        }
        let de: Vec<String> = v.iter().map(|i| i.caminho.clone()).collect();
        // A mesma selecao, com a pasta relida: o valor de antes fica ate o novo chegar.
        let novo = de != p.de;
        if !novo && p.somando { p.de_novo = true; return; }
        if super::apoio() == 0 { return; }
        if novo { p.parar.store(true, SeqCst); *p = Peso { de, texto: "…".into(), ..Default::default() }; }
        (p.somando, p.de_novo) = (true, false);
        let (parar, j) = (p.parar.clone(), self.j);
        crate::casa::linha("files", move || {
            // Quem passa por varias pastas com a seta nao soma todas.
            std::thread::sleep(Duration::from_millis(if novo { 120 } else { 1500 }));
            if parar.load(SeqCst) { return; }
            let dizer = |t: String, fim: bool| { let parar = parar.clone(); super::entregar(Box::new(move || { com(j, |n| if !parar.load(SeqCst) { n.peso.texto = t; if fim { n.peso.somando = false; if n.peso.de_novo { n.pesar(); } } j.redesenhar(); }); })); };
            if let Some(t) = pasta::pesar(&v, &parar, &mut |t| if novo { dizer(tamanho(t) + "…", false); }) { dizer(tamanho(t), true); }
        });
    }
    fn contagem(&self) -> String {
        let (l, g) = (&self.aqui().lista, self.aqui());
        let mil = |n: usize| { let s = n.to_string(); s.bytes().enumerate().flat_map(|(i, b)| ((s.len() - i).is_multiple_of(3) && i > 0).then_some('.').into_iter().chain([b as char])).collect::<String>() };
        let mut t = match l.quantos() { 0 if l.itens.len() == 1 => "1 item".into(), 0 => format!("{} itens", mil(l.itens.len())), n => format!("{} de {} selecionados{}{}", mil(n), mil(l.itens.len()), if self.peso.texto.is_empty() { "" } else { " · " }, self.peso.texto) };
        if !g.busca.is_empty() && g.ocupada { t += " · procurando…"; }
        t
    }

    // ---- Trocar o nome ----

    pub fn nomear(&mut self) {
        let Some(i) = self.aqui().lista.focado().filter(|i| !i.disco() && !i.no_zip).cloned() else { return };
        self.nome.por(&i.nome);
        let fim = if i.pasta { i.nome.chars().count() } else { i.nome.rfind('.').filter(|p| *p > 0).map_or(i.nome.chars().count(), |p| i.nome[..p].chars().count()) };
        self.nome.escolher(fim);
        (self.nomeando, self.onde) = (Some(i), Onde::Nome);
        self.acender();
    }
    pub fn fim_do_nome(&mut self, vale: bool) {
        let Some(i) = self.nomeando.take() else { return };
        if self.onde == Onde::Nome { self.onde = Onde::Lista; }
        let n = self.nome.texto().trim().trim_end_matches('.').to_string();
        if !vale || n.is_empty() || n == i.nome { return; }
        if n.contains(['<', '>', ':', '"', '|', '?', '*', '/', '\\']) { crate::janela::bipe(); self.aviso = Some("Um nome não pode ter  \\ / : * ? \" < > |".into()); self.j.tempo(SUMIR, 5000); return; }
        let para = format!("{}\\{n}", pasta::acima(&i.caminho).unwrap_or_default().trim_end_matches('\\'));
        self.guia().escolher(&para, false);
        adiar(move || unsafe { crate::andamento::comecar(crate::obra::Obra::Renomear(n), vec![i.caminho], false); });
    }

    // ---- Caminho e busca ----

    pub fn editar_caminho(&mut self) { let c = self.aqui().caminho.clone(); self.caminho.por(if c == COMPUTADOR { "" } else { &c }); self.caminho.todo(); self.onde = Onde::Caminho; self.acender(); }
    pub fn editar_busca(&mut self) { self.busca.todo(); self.onde = Onde::Busca; self.acender(); }
    fn acender(&mut self) { self.piscou = Instant::now(); if self.j.0 != 0 { self.j.tempo(PISCAR, 530); self.j.redesenhar(); } }
    pub fn avisar(&mut self, t: &str) { self.aviso = Some(t.into()); self.j.tempo(SUMIR, 6000); self.j.redesenhar(); }

    // ---- Barra lateral ----

    /// Mostra o que ja se sabe e pergunta o resto; cada parte entra quando chega.
    pub fn encher_lado(&mut self) {
        let j = self.j;
        if super::apoio() == 0 { let l = &mut self.lado; (l.fixados, l.recentes, l.nuvens, l.discos) = (lugares::fixados(), lugares::recentes(), lugares::nuvens(), lugares::discos()); return; }
        fn pedir(j: Jan, ler: fn() -> Vec<Lugar>, por: fn(&mut Lateral, Vec<Lugar>)) { crate::casco::em_outra_linha(move || { let v = ler(); super::entregar(Box::new(move || { com(j, |n| { por(&mut n.lado, v); n.andar(); }); j.redesenhar(); })); }); }
        pedir(j, lugares::nuvens, |l, v| l.nuvens = v);
        pedir(j, lugares::discos, |l, v| l.discos = v);
        pedir(j, lugares::fixados, |l, v| l.fixados = v);
        pedir(j, lugares::recentes, |l, v| l.recentes = v);
    }
    /// Onde fica cada linha, em repouso.
    fn montar_lado(&mut self) {
        let vao = if let Sob::Vao(n) = self.sob { Some(n) } else { None };
        let troca = self.pego.as_ref().filter(|p| p.andou).map(|p| (p.n, self.lugar_do_pego(p)));
        let l = &self.lado;
        let (mut y, mut todos, mut linhas) = (4.0, vec![], vec![]);
        for (n, nome) in SECOES.iter().enumerate() {
            let v: Vec<Lugar> = match n { 0 => lugares::topo(), 1 => lugares::galeria(), 2 => l.fixados.clone(), 3 => l.recentes.clone(), 4 => l.nuvens.clone(), _ => [lugares::computador()].into_iter().chain(l.discos.iter().cloned()).collect() };
            if v.is_empty() && (n == 3 || n == 4) { continue; }
            linhas.push(Linha { chave: format!("#{nome}"), y: y + 10.0, h: 16.0, que: Que::Cabeca(n) });
            y += 30.0;
            if ajustes::recolhida(nome) { continue; }
            if v.is_empty() && n == 2 { linhas.push(Linha { chave: "#aviso".into(), y, h: 20.0, que: Que::Aviso }); y += 24.0; }
            for (k, p) in v.into_iter().enumerate() {
                let h = if p.cheio.is_some() { 35.0 } else { 28.0 };
                let mut em = y;
                if n == 2 { if vao.is_some_and(|q| k >= q) { em += 9.0; } if let Some((de, ate)) = troca { if k > de && k <= ate { em -= h; } else if k < de && k >= ate { em += h; } } }
                linhas.push(Linha { chave: format!("{nome}|{}", p.caminho), y: em, h, que: Que::Lugar(todos.len()) });
                todos.push((p, (n == 2).then_some(k)));
                y += h;
            }
            if n == 2 && vao.is_some() { y += 9.0; }
        }
        let l = &mut self.lado;
        (l.fim, l.todos, l.linhas) = (y + 10.0, todos, linhas);
    }
    fn dos_fixados(&self) -> Vec<&Linha> { self.lado.linhas.iter().filter(|l| matches!(l.que, Que::Lugar(n) if self.lado.todos[n].1.is_some())).collect() }
    /// Para onde o fixado que esta sendo levado iria.
    fn lugar_do_pego(&self, p: &Pego) -> usize { ((p.n as f32 + (p.y - p.de) / 28.0).round().max(0.0) as usize).min(self.lado.fixados.len().saturating_sub(1)) }
    /// Em que lugar dos fixados o que esta nesta altura entraria. Nada: em cima de uma pasta ou fora da secao.
    pub fn vao_em(&self, y: f32) -> Option<usize> {
        let y = y - 14.0 + self.lado.rolou;
        let c = self.lado.linhas.iter().find(|l| l.chave == "#Fixados")?;
        if y < c.y { return None; }
        if y < c.y + 24.0 { return Some(0); }
        let v = self.dos_fixados();
        let folga = |n: usize| if matches!(self.sob, Sob::Vao(q) if n >= q) { 9.0 } else { 0.0 };
        for (n, l) in v.iter().enumerate() { let t = l.y - folga(n); if y < t + l.h * 0.28 { return Some(n); } if y < t + l.h * 0.72 { return None; } }
        (y < v.last().map_or(c.y + 54.0, |l| l.y + l.h) + 10.0).then_some(v.len())
    }

    // ---- O que esta embaixo do que vem arrastado ----

    pub fn achar_sob(&mut self, x: f32, y: f32, pastas: bool) -> Sob {
        if x < LADO {
            if pastas { if let Some(n) = self.vao_em(y) { return Sob::Vao(n); } }
            if let Some(B::Lugar(n)) = self.b.em(x, y) { let l = &self.lado.todos[n].0; if !l.arquivo && l.caminho != COMPUTADOR { return Sob::DoLado(n, l.caminho.clone()); } }
            return Sob::Nada;
        }
        match self.b.em(x, y) {
            Some(B::Guia(id) | B::FecharGuia(id)) => { let n = self.guias.iter().position(|g| g.id == id).unwrap(); if n != self.atual { self.mostrar_guia(n); } return Sob::Nada; }
            Some(B::Migalha(n)) => { let c = self.migalhas[n].1.clone(); return if c == COMPUTADOR || super::zip::partir(&c).is_some() { Sob::Nada } else { Sob::Migalha(n, c) }; }
            _ => {}
        }
        let (_, h) = self.medida;
        if y < TOPO || y > h - PE { return Sob::Nada; }
        let g = self.aqui();
        if let Some(i) = g.lista.em(x - LADO, y - TOPO).filter(|i| g.lista.itens[*i].pasta && !g.lista.itens[*i].no_zip) { return Sob::Item(i, g.lista.itens[i].caminho.clone()); }
        if g.de_verdade() && g.busca.is_empty() { Sob::Pasta(g.caminho.clone()) } else { Sob::Nada }
    }
    pub fn por_sob(&mut self, s: Sob) { if s == self.sob { return; } self.guia().lista.solta = if let Sob::Item(i, _) = &s { Some(*i) } else { None }; self.sob = s; self.andar(); self.j.redesenhar(); }

    // ---- Movimento ----

    pub fn andar(&mut self) { if self.j.0 != 0 && !self.andando { self.andando = true; self.quadro = Instant::now(); self.j.tempo(ANDAR, 10); } }
    /// Um quadro. Falso quando tudo chegou ao lugar.
    fn passo(&mut self, s: f32) -> bool {
        let mut segue = self.guia().lista.deslizar(s);
        self.montar_lado();
        let (f, anda) = (1.0 - (-s.min(0.05) * 18.0).exp(), ajustes::sim("Animate"));
        let l = &mut self.lado;
        l.ys.retain(|c, _| l.linhas.iter().any(|x| x.chave == *c));
        for x in &l.linhas { let y = l.ys.entry(x.chave.clone()).or_insert(x.y); *y += (x.y - *y) * if anda { f } else { 1.0 }; if (*y - x.y).abs() < 0.4 { *y = x.y; } else { segue = true; } }
        segue || self.trabalho.is_some()
    }

    // ---- Visualizacao ----

    pub fn zoom(&mut self, px: f32, grava: bool) { let px = px.clamp(48.0, 220.0).round(); ajustes::mudar("IconSize", J::Num(px as f64)); if grava { ajustes::guardar(); } for g in &mut self.guias { g.lista.icone = px; g.lista.arrumar(); } }
    fn com_a_roda(&mut self, sobe: bool) {
        let (m, px) = (self.aqui().lista.modo, self.aqui().lista.icone);
        // Diminuir alem do menor icone vira detalhes; aumentar volta aos icones.
        if m != Modo::Icones { if sobe { self.zoom(48.0, false); self.por_modo(Modo::Icones); } else { self.por_modo(Modo::Detalhes); } } else if !sobe && px <= 48.0 { self.por_modo(Modo::Detalhes); } else { self.zoom(px * if sobe { 1.18 } else { 1.0 / 1.18 }, true); }
    }
    pub fn por_modo(&mut self, m: Modo) { ajustes::por_modo(m); for g in &mut self.guias { g.olhar(); } self.fim_do_nome(true); }

    // ---- Desenho ----

    fn desenhar(&mut self, d: &Tela, w: f32, h: f32) {
        self.medida = (w, h);
        let t = ajustes::tema();
        let pe = self.escolha.as_ref().map_or(PE, |e| e.altura());
        self.b.v.clear();
        d.cheio(area(0.0, 0.0, w, h), 0.0, t.fundo);
        d.cheio(area(0.0, 0.0, LADO, h), 0.0, t.lado);
        self.desenhar_lado(d, &t, h);
        self.desenhar_guias(d, &t, w);
        self.desenhar_barra(d, &t, w);
        // A lista.
        let (lw, lh) = ((w - LADO).max(0.0), (h - TOPO - pe).max(0.0));
        let l = &mut self.guias[self.atual].lista;
        if l.medida != (lw, lh) { l.medida = (lw, lh); l.arrumar(); }
        let viva = self.viva && self.onde == Onde::Lista;
        let imagens = &mut self.imagens;
        if imagens.len() > 900 { imagens.clear(); }
        let l = &self.guias[self.atual].lista;
        d.em(LADO, TOPO, 1.0, || l.pintar(d, &t, viva, &mut |d, i, a| figura(d, &t, imagens, i, a, if i.oculto() || l.cortados.contains(&i.caminho) { 0.45 } else { 1.0 })));
        let g = &self.guias[self.atual];
        let vazio = if !g.problema.is_empty() { g.problema.as_str() } else if !g.lista.itens.is_empty() || g.ocupada { "" } else if !g.busca.is_empty() { "Nada encontrado" } else { "Pasta vazia" };
        if !vazio.is_empty() { d.texto(vazio, area(LADO, TOPO, lw, lh), 13.0, false, Lado::Meio, t.fraco); }
        if let Sob::Pasta(_) = self.sob { d.contorno(area(LADO + 3.0, TOPO + 1.0, lw - 6.0, lh - 4.0), 8.0, t.destaque, 2.0); }
        // A barra de rolagem.
        let sobra = g.lista.sobra();
        if sobra > 1.0 { let a = area(w - 13.0, TOPO + 2.0, 13.0, lh - 4.0); let (p, q) = polegar(a, sobra, lh, g.lista.rolou); let largo = self.b.sobre == Some(B::Rolagem) || self.rolagem.is_some(); let l = if largo { 7.0 } else { 4.0 }; d.cheio(area(w - 3.0 - l, p, l, q), l / 2.0, t.trilho); self.b.v.push((a, B::Rolagem, "")); }
        let modo = g.lista.modo;
        self.desenhar_nome(d, &t);
        // O rodape.
        let y = h - pe;
        d.linha(LADO, y, w - LADO, t.borda);
        let conta = self.contagem();
        if let Some(mut e) = self.escolha.take() { e.pintar(d, &t, area(LADO, y, lw, pe), self.viva); self.escolha = Some(e); }
        else {
            let a = area(w - 38.0, y + 3.0, 30.0, 26.0);
            ferramenta(d, &t, a, icones::AJUSTE, 16.0, false, self.b.sobre == Some(B::Ajustes));
            self.b.v.push((a, B::Ajustes, "Ajustes  Ctrl+,"));
            if modo == Modo::Icones && lw > 420.0 { let a = area(w - 162.0, y, 116.0, PE); d.em(a.x, a.y, 1.0, || {}); trilho_miudo(d, &t, a, (self.guias[self.atual].lista.icone - 48.0) / 172.0); self.b.v.push((a, B::Zoom, "Tamanho dos ícones")); }
            d.texto(&conta, area(LADO + 16.0, y, lw - 190.0, PE), 12.0, false, Lado::Esq, t.fraco);
        }
        self.desenhar_cartao(d, &t, w, y);
    }
    fn desenhar_lado(&mut self, d: &Tela, t: &Tema, h: f32) {
        self.montar_lado();
        let aqui = self.aqui().caminho.clone();
        let l = &mut self.lado;
        l.rolou = l.rolou.clamp(0.0, (l.fim - (h - 14.0)).max(0.0));
        // De fora do estado enquanto desenha, para o resto dele poder ser lido.
        let mut guardadas = std::mem::take(&mut self.imagens);
        let l = &self.lado;
        let (sobre, imagens) = (self.b.sobre, &mut guardadas);
        let mut botoes = vec![];
        d.cortar(area(0.0, 10.0, LADO, h - 10.0), || {
            for passo in 0..2 { for x in &l.linhas {
                let pego = self.pego.as_ref().filter(|p| p.andou && matches!(x.que, Que::Lugar(n) if l.todos[n].1 == Some(p.n)));
                // O que esta na mao fica por cima dos outros.
                if pego.is_some() != (passo == 1) { continue; }
                let y = 14.0 - l.rolou + match pego { Some(p) => { let n = l.fixados.len() as f32; x.y + (p.y - p.de).clamp(-(p.n as f32) * 28.0 - 6.0, (n - 1.0 - p.n as f32) * 28.0 + 6.0) } None => *l.ys.get(&x.chave).unwrap_or(&x.y) };
                if y > h || y + x.h < 0.0 { continue; }
                match x.que {
                    Que::Aviso => d.texto("Arraste uma pasta para cá", area(19.0, y, LADO - 30.0, x.h), 11.5, false, Lado::Esq, t.fraco),
                    Que::Cabeca(n) => {
                        let fechada = ajustes::recolhida(SECOES[n]);
                        d.texto(SECOES[n], area(19.0, y, LADO - 50.0, x.h), 11.0, true, Lado::Esq, t.fraco);
                        if fechada || sobre == Some(B::Secao(n)) { d.simbolo(if fechada { "\u{E76C}" } else { "\u{E70D}" }, area(LADO - 32.0, y, 16.0, x.h), 8.0, t.fraco); }
                        botoes.push((area(10.0, y - 4.0, LADO - 20.0, x.h + 6.0), B::Secao(n), ""));
                    }
                    Que::Lugar(n) => {
                        let p = &l.todos[n].0;
                        let a = area(10.0, y, LADO - 20.0, x.h - 1.0);
                        if pego.is_some() { d.cheio(a, 7.0, t.menu); d.contorno(a, 7.0, t.borda, 1.0); }
                        else if matches!(&self.sob, Sob::DoLado(q, _) if *q == n) { d.cheio(a, 7.0, t.destaque); }
                        else if mesma(&p.caminho, &aqui) { d.cheio(a, 7.0, t.aberto); }
                        else if sobre == Some(B::Lugar(n)) { d.cheio(a, 7.0, t.sobre); }
                        let i = area(a.x + 9.0, a.y + if p.cheio.is_some() { 8.0 } else { 5.0 }, 17.0, 17.0);
                        match &p.foto { Some(f) => { if !imagens.contains_key(&x.chave) { if let Some(b) = d.imagem(f.w, f.h, &f.pontos) { imagens.insert(x.chave.clone(), b); } } if let Some(b) = imagens.get(&x.chave) { d.por(b, i, 1.0); } } None => d.colorido(p.icone, i) }
                        d.texto(&p.nome, area(a.x + 34.0, a.y + if p.cheio.is_some() { 3.0 } else { 0.0 }, a.w - 40.0, if p.cheio.is_some() { 20.0 } else { a.h }), 12.5, false, Lado::Esq, t.texto);
                        if let Some(c) = p.cheio { let r = area(a.x + 34.0, a.y + 25.0, a.w - 44.0, 3.0); d.cheio(r, 1.5, t.trilho); d.cheio(area(r.x, r.y, (r.w * c).max(3.0), 3.0), 1.5, if c > 0.9 { tinta(0xFFFF453A) } else { t.destaque }); }
                        botoes.push((a, B::Lugar(n), ""));
                    }
                }
            } }
            if let Sob::Vao(n) = self.sob { let v = self.dos_fixados(); let c = l.linhas.iter().find(|x| x.chave == "#Fixados"); let y = match (v.get(n), v.last(), c) { (Some(x), _, _) => x.y - 9.0, (_, Some(x), _) => x.y + x.h, (_, _, Some(c)) => c.y + 20.0, _ => 0.0 }; d.cheio(area(18.0, 14.0 - l.rolou + y + 3.0, LADO - 36.0, 3.0), 1.5, t.destaque); }
        });
        self.imagens = guardadas;
        self.b.v.extend(botoes);
    }
    fn desenhar_guias(&mut self, d: &Tela, t: &Tema, w: f32) {
        let cheia = self.j.0 != 0 && unsafe { IsZoomed(self.j.h()).as_bool() };
        let botoes: &[(&str, B)] = if self.escolha.is_some() { &[("\u{E8BB}", B::Fechar)] } else { &[("\u{E921}", B::Min), (if cheia { "\u{E923}" } else { "\u{E922}" }, B::Max), ("\u{E8BB}", B::Fechar)] };
        for (n, (s, b)) in botoes.iter().rev().enumerate() {
            let a = area(w - 46.0 * (n + 1) as f32, 0.0, 46.0, 32.0);
            let sobre = self.b.sobre == Some(*b);
            if sobre { d.cheio(a, 0.0, if *b == B::Fechar { tinta(0xFFE81123) } else { t.sobre }); }
            d.simbolo(s, a, 10.0, if sobre && *b == B::Fechar { tinta(0xFFFFFFFF) } else { t.texto });
            self.b.v.push((a, *b, ""));
        }
        if self.escolha.is_some() { d.texto(&self.titulo, area(LADO + 16.0, 8.0, w - LADO - 80.0, 28.0), 13.0, true, Lado::Esq, t.texto); return; }
        let l = ((w - LADO - 200.0) / self.guias.len() as f32 - 4.0).clamp(64.0, 200.0);
        let mut x = LADO + 10.0;
        for (n, g) in self.guias.iter().enumerate() {
            let (a, aqui) = (area(x, 8.0, l, 32.0), n == self.atual);
            let sobre = matches!(self.b.sobre, Some(B::Guia(i) | B::FecharGuia(i)) if i == g.id);
            if aqui { d.cheio(a, 9.0, t.aberto); } else if sobre { d.cheio(a, 9.0, t.sobre); }
            d.colorido(if g.caminho == COMPUTADOR { icones::COMPUTADOR } else if g.caminho.len() <= 3 { icones::DISCO } else { icones::PASTA }, area(x + 10.0, 16.5, 15.0, 15.0));
            let fecha = aqui || l > 110.0;
            d.texto(&g.titulo, area(x + 32.0, 8.0, l - if fecha { 60.0 } else { 40.0 }, 32.0), 12.0, aqui, Lado::Esq, t.texto);
            self.b.v.push((a, B::Guia(g.id), ""));
            if fecha { let f = area(x + l - 26.0, 14.0, 20.0, 20.0); if self.b.sobre == Some(B::FecharGuia(g.id)) { d.cheio(f, 10.0, t.sobre); } d.simbolo("\u{E8BB}", f, 8.0, t.fraco); self.b.v.push((f, B::FecharGuia(g.id), "Fechar guia  Ctrl+W")); }
            x += l + 4.0;
        }
        let a = area(x + 2.0, 10.0, 28.0, 28.0);
        if self.b.sobre == Some(B::Mais) { d.cheio(a, 14.0, t.sobre); }
        d.simbolo("\u{E710}", a, 11.0, t.texto);
        self.b.v.push((a, B::Mais, "Nova guia  Ctrl+T"));
    }
    fn desenhar_barra(&mut self, d: &Tela, t: &Tema, w: f32) {
        let y = GUIAS + 8.0;
        let (sobre, vai, volta, no_zip) = (self.b.sobre, self.aqui().vai(), self.aqui().volta(), self.aqui().no_zip && self.escolha.is_none());
        let mut bot = |s: &str, x: f32, tam: f32, b: B, vale: bool, dica: &'static str| { let a = area(x, y, 34.0, 32.0); if vale && sobre == Some(b) { d.cheio(a, 9.0, t.sobre); } d.simbolo(s, a, tam, if vale { t.texto } else { Tinta { a: t.fraco.a * 0.5, ..t.fraco } }); if vale { self.b.v.push((a, b, dica)); } };
        bot("\u{E76B}", LADO + 8.0, 12.0, B::Voltar, volta, "Voltar  Alt+←");
        bot("\u{E76C}", LADO + 42.0, 12.0, B::Avancar, vai, "Avançar  Alt+→");
        let mut dir = w - 10.0;
        let lb = if w - LADO < 480.0 { 110.0 } else { 170.0 };
        let busca = area(dir - lb, y, lb, 32.0);
        dir -= lb + 4.0;
        let cara = match self.guias[self.atual].lista.modo { Modo::Icones => "\u{F0E2}", Modo::Compacta => "\u{E71D}", Modo::Lado => "\u{ECA5}", Modo::Conteudo => "\u{E8A1}", Modo::Detalhes => "\u{E8FD}" };
        for (s, b, dica) in [(cara, B::Vista, "Visualização"), ("\u{E8CB}", B::Ordem, "Ordenar e agrupar"), ("\u{E8F4}", B::Pasta, "Nova pasta  Ctrl+Shift+N")] { dir -= 34.0; bot(s, dir, 14.0, b, true, dica); }
        if no_zip { let a = area(dir - 104.0, y + 1.0, 100.0, 30.0); pilula(d, t, a, "Extrair tudo", Some(t.destaque), sobre == Some(B::Extrair), true); self.b.v.push((a, B::Extrair, "")); dir -= 108.0; }
        // A busca.
        d.cheio(busca, 9.0, t.sobre);
        d.colorido(icones::BUSCA, area(busca.x + 9.0, busca.y + 8.5, 15.0, 15.0));
        let (viva, aceso) = (self.viva, self.piscou.elapsed().as_millis() % 1060 < 530);
        let com = !self.busca.vazio();
        let a = area(busca.x + 31.0, busca.y, busca.w - 40.0 - if com { 18.0 } else { 0.0 }, 32.0);
        self.b.v.push((busca, B::Busca, ""));
        if !com { d.texto("Buscar", a, 12.5, false, Lado::Esq, t.fraco); }
        self.busca.pintar(d, t, a, 12.5, viva && self.onde == Onde::Busca, aceso, false);
        if com { let f = area(busca.x + busca.w - 25.0, busca.y + 6.0, 20.0, 20.0); if sobre == Some(B::Limpar) { d.cheio(f, 10.0, t.sobre); } d.simbolo("\u{E8BB}", f, 8.0, t.fraco); self.b.v.push((f, B::Limpar, "Limpar")); }
        // O caminho.
        let c = area(LADO + 82.0, y, (dir - LADO - 88.0).max(40.0), 32.0);
        d.cheio(c, 9.0, t.sobre);
        self.b.v.push((c, B::Caminho, ""));
        self.migalhas.clear();
        if self.onde == Onde::Caminho { d.contorno(c, 9.0, t.destaque, 1.5); self.caminho.pintar(d, t, area(c.x + 10.0, c.y, c.w - 20.0, 32.0), 12.5, viva, aceso, false); return; }
        let mut partes = vec![self.aqui().caminho.clone()];
        while let Some(p) = pasta::acima(partes.last().unwrap()).filter(|p| p != COMPUTADOR) { partes.push(p); }
        partes.reverse();
        let nomes: Vec<(String, f32)> = partes.iter().enumerate().map(|(n, p)| { let s = if p.len() <= 3 { p.trim_end_matches('\\').to_string() } else { titulo(p) }; let l = d.medida(&s, 12.5, n + 1 == partes.len()).ceil().min(220.0) + 11.0; (s, l) }).collect();
        // Caminho fundo: ficam as ultimas pastas, as que importam, ate onde couber.
        let mut de = partes.len().saturating_sub(4);
        while de + 1 < partes.len() && nomes[de..].iter().map(|n| n.1 + 15.0).sum::<f32>() - 15.0 > c.w - 18.0 { de += 1; }
        let mut x = c.x + 6.0;
        for (n, (s, l)) in nomes.iter().enumerate().skip(de) {
            if n > de { d.simbolo("\u{E76C}", area(x, c.y + 1.0, 15.0, 32.0), 8.0, t.fraco); x += 15.0; }
            let (a, k) = (area(x, c.y + 4.0, l.min(c.x + c.w - 6.0 - x), 24.0), self.migalhas.len());
            let solta = matches!(&self.sob, Sob::Migalha(q, _) if *q == k);
            if solta { d.cheio(a, 6.0, t.destaque); } else if sobre == Some(B::Migalha(k)) { d.cheio(a, 6.0, t.sobre); }
            d.texto(s, area(a.x + 5.0, a.y, a.w - 6.0, a.h), 12.5, n + 1 == partes.len(), Lado::Esq, if solta { tinta(0xFFFFFFFF) } else { t.texto });
            self.b.v.push((a, B::Migalha(k), ""));
            self.migalhas.push((a, partes[n].clone()));
            x += l;
        }
    }
    fn lugar_da_caixa(&self) -> Option<Area> {
        let (i, l) = (self.nomeando.as_ref()?, &self.aqui().lista);
        let n = l.itens.iter().position(|x| x.caminho == i.caminho)?;
        let a = l.lugar_do_nome(n);
        Some(area(a.x + LADO, a.y + TOPO - 1.0, a.w.min(420.0), a.h))
    }
    fn desenhar_nome(&mut self, d: &Tela, t: &Tema) {
        let Some(a) = self.lugar_da_caixa() else { return };
        let (viva, aceso, meio) = (self.viva, self.piscou.elapsed().as_millis() % 1060 < 530, self.aqui().lista.modo == Modo::Icones);
        d.cheio(a, 6.0, t.menu);
        d.contorno(a, 6.0, t.destaque, 1.5);
        self.nome.pintar(d, t, area(a.x + 6.0, a.y, a.w - 12.0, a.h), 12.5, viva && self.onde == Onde::Nome, aceso, meio);
    }
    /// Por cima da lista: o que esta em andamento ou um aviso.
    fn desenhar_cartao(&mut self, d: &Tela, t: &Tema, w: f32, y: f32) {
        let andando = self.trabalho.as_ref().filter(|k| k.desde.elapsed().as_millis() > 500);
        let Some(texto) = andando.map(|k| k.texto.clone()).or(self.aviso.clone()) else { return };
        let l = if andando.is_some() { 360.0 } else { (d.medida(&texto, 12.5, false) + 32.0).min(w - LADO - 40.0) };
        let h = if andando.is_some() { 62.0 } else { 36.0 };
        let a = area(LADO + (w - LADO - l) / 2.0, y - h - 14.0, l, h);
        for i in 0..8 { let f = 10.0 - i as f32; d.cheio(area(a.x - f, a.y - f + 4.0, a.w + f * 2.0, a.h + f * 2.0 - 3.0), 12.0 + f, tinta(0x0A000000)); }
        d.cheio(a, 12.0, t.menu); d.contorno(a, 12.0, t.borda, 1.0);
        let Some(k) = andando else { d.texto(&texto, area(a.x + 16.0, a.y, a.w - 32.0, a.h), 12.5, false, Lado::Esq, t.texto); return };
        d.texto(&texto, area(a.x + 16.0, a.y + 8.0, a.w - 120.0, 24.0), 12.5, false, Lado::Esq, t.texto);
        let r = area(a.x + 16.0, a.y + 42.0, a.w - 32.0, 6.0);
        d.cheio(r, 3.0, t.trilho); d.cheio(area(r.x, r.y, (r.w * k.parte).max(6.0), 6.0), 3.0, t.destaque);
        let p = area(a.x + a.w - 96.0, a.y + 8.0, 82.0, 26.0);
        pilula(d, t, p, "Cancelar", None, self.b.sobre == Some(B::Parar), true);
        self.b.v.push((p, B::Parar, ""));
    }

    // ---- Mouse ----

    fn na_lista(&self, x: f32, y: f32) -> bool { x >= LADO && y >= TOPO && y < self.medida.1 - self.escolha.as_ref().map_or(PE, |e| e.altura()) }
    fn dizer(&mut self, r: Diz) {
        let j = self.j;
        match r {
            Diz::Nada => return,
            Diz::Mudou => self.mudou(),
            Diz::Abrir(i) => { let i = self.aqui().lista.itens[i].clone(); acoes::pedir(j, Acao::Item(i)); }
            Diz::AoLado(i) => { let i = &self.aqui().lista.itens[i]; if self.escolha.is_none() && !i.no_zip && (i.pasta || i.ext() == "zip") { let c = i.caminho.clone(); acoes::pedir(j, Acao::NovaGuia(c)); } }
            Diz::Ordenar(p) => { let desce = if ajustes::ordem() == p { !ajustes::sim("Descending") } else { matches!(p, Por::Data | Por::Tamanho) }; acoes::pedir(j, Acao::Ordem(p, desce)); }
            Diz::Arrastar => adiar(move || acoes::arrastar(j)),
            Diz::Menu(i) => { self.mudou(); adiar(move || acoes::menu_da_lista(j, i.is_some())); }
        }
        j.redesenhar();
    }
    fn desce(&mut self, x: f32, y: f32, dupla: bool) {
        let (ctrl, shift, _) = teclas();
        if self.nomeando.is_some() { if let Some(a) = self.lugar_da_caixa().filter(|a| a.tem(x, y)) { let _ = a; self.nome.apertar(x, dupla, shift); self.acender(); return; } self.fim_do_nome(true); }
        self.aviso = None;
        if let Some(e) = &mut self.escolha { if e.desce(x, y, dupla, shift) { self.onde = Onde::Lista; self.acender(); return; } }
        let b = self.b.descer(x, y);
        if !matches!(b, Some(B::Caminho | B::Busca)) && self.onde != Onde::Lista { self.onde = Onde::Lista; }
        match b {
            Some(B::Guia(id)) => { if let Some(n) = self.guias.iter().position(|g| g.id == id).filter(|n| *n != self.atual) { self.mostrar_guia(n); } }
            Some(B::Caminho) => if self.onde == Onde::Caminho { self.caminho.apertar(x, dupla, shift); self.acender(); } else { self.editar_caminho(); },
            Some(B::Busca) => { let ja = self.onde == Onde::Busca; self.onde = Onde::Busca; if ja || self.busca.vazio() { self.busca.apertar(x, dupla, shift); } else { self.busca.todo(); } self.acender(); }
            Some(B::Lugar(n)) => if let Some(k) = self.lado.todos[n].1 { self.pego = Some(Pego { n: k, de: y, y, andou: false }); },
            Some(B::Zoom) => self.puxar_zoom(x),
            Some(B::Rolagem) => { let a = self.b.onde(B::Rolagem).unwrap(); let l = &self.aqui().lista; let (p, q) = polegar(a, l.sobra(), l.medida.1, l.rolou); self.rolagem = Some(if y >= p && y < p + q { y - p } else { q / 2.0 }); self.puxar_rolagem(y); }
            None if self.na_lista(x, y) => { let r = self.guia().lista.apertar(x - LADO, y - TOPO, dupla, ctrl, shift); self.dizer(r); }
            _ => {}
        }
        self.j.redesenhar();
    }
    fn puxar_zoom(&mut self, x: f32) { if let Some(a) = self.b.onde(B::Zoom) { self.zoom(48.0 + parte_em(a, x) * 172.0, false); self.j.redesenhar(); } }
    fn puxar_rolagem(&mut self, y: f32) { let (Some(g), Some(a)) = (self.rolagem, self.b.onde(B::Rolagem)) else { return }; let l = &mut self.guia().lista; let q = polegar(a, l.sobra(), l.medida.1, 0.0).1; let r = (y - g - a.y) / (a.h - q).max(1.0) * l.sobra(); l.rolar_para(r, false); self.fim_do_nome(true); self.j.redesenhar(); }
    fn move_(&mut self, x: f32, y: f32) {
        let j = self.j;
        if let Some(e) = &mut self.escolha { if e.move_(x, y) { j.redesenhar(); } }
        if self.rolagem.is_some() { return self.puxar_rolagem(y); }
        if self.b.preso == Some(B::Zoom) { return self.puxar_zoom(x); }
        if self.nome.puxar(x) || self.caminho.puxar(x) || self.busca.puxar(x) { return self.acender(); }
        if let Some(p) = &mut self.pego { if p.andou || (y - p.de).abs() > 5.0 { (p.andou, p.y) = (true, y); self.andar(); j.redesenhar(); } return; }
        if self.b.mover(x, y) { j.redesenhar(); }
        // Na caixa do caminho e na lista, cada um cuida do seu.
        let r = if self.b.sobre.is_none() && self.na_lista(x, y) || self.b.preso.is_none() && apertada(VK_LBUTTON) { self.guia().lista.mover(x - LADO, y - TOPO) } else { self.guia().lista.sair() };
        if r == Diz::Mudou { if apertada(VK_LBUTTON) { self.pesar(); self.escolheu(); } self.andar(); j.redesenhar(); } else { self.dizer(r); }
    }
    fn sobe(&mut self, x: f32, y: f32) {
        let j = self.j;
        for c in [&mut self.nome, &mut self.caminho, &mut self.busca] { c.soltar(); }
        if self.rolagem.take().is_some() { self.b.preso = None; j.redesenhar(); return; }
        if let Some(p) = self.pego.take() { if p.andou { self.b.preso = None; let para = self.lugar_do_pego(&p); if para != p.n { let mut v = ajustes::fixados().unwrap_or_default(); if p.n < v.len() { let c = v.remove(p.n); v.insert(para.min(v.len()), c); acoes::por_fixados(v); let l = self.lado.fixados.remove(p.n); self.lado.fixados.insert(para, l); } } self.andar(); j.redesenhar(); return; } }
        if let Some(e) = &mut self.escolha { if let Some(a) = e.sobe(x, y) { adiar(move || super::escolher::fazer(j, a)); return; } }
        let (ctrl, shift, _) = teclas();
        let preso = self.b.preso;
        if let Some(b) = self.b.subir(x, y) { self.clicou(b); } else if preso.is_none() { let r = self.guia().lista.soltar(ctrl, shift); if r == Diz::Mudou { self.mudou(); } }
        if preso == Some(B::Zoom) { ajustes::guardar(); }
        j.redesenhar();
    }
    fn clicou(&mut self, b: B) {
        let j = self.j;
        match b {
            B::Voltar => { self.guia().voltar(); self.mudou(); }
            B::Avancar => { self.guia().avancar(); self.mudou(); }
            B::Migalha(n) => { let c = self.migalhas[n].1.clone(); if c == self.aqui().caminho { self.editar_caminho(); } else { self.ir(&c, None); } }
            B::Limpar => { self.busca.por(""); self.guia().procurar(""); self.onde = Onde::Lista; self.mudou(); }
            B::Pasta => acoes::pedir(j, Acao::NovaPasta),
            B::Ordem => adiar(move || acoes::menu_de_ordem(j)),
            B::Vista => adiar(move || acoes::menu_de_vista(j)),
            B::Extrair => acoes::pedir(j, Acao::ExtrairTudo(false)),
            B::FecharGuia(id) => self.fechar_guia(id),
            B::Mais => self.abrir_guia(COMPUTADOR, None),
            B::Min => adiar(move || unsafe { let _ = ShowWindow(j.h(), SW_MINIMIZE); }),
            B::Fechar => adiar(move || unsafe { let _ = PostMessageW(Some(j.h()), WM_CLOSE, WPARAM(0), LPARAM(0)); }),
            B::Secao(n) => { let f = ajustes::recolhida(SECOES[n]); ajustes::recolher(SECOES[n], !f); adiar(|| em_todas(|n| n.andar())); }
            B::Lugar(n) => { let l = self.lado.todos[n].0.clone(); acoes::pedir(j, Acao::Lugar(l.caminho, l.arquivo)); }
            B::Ajustes => adiar(super::opcoes::abrir),
            B::Parar => if let Some(t) = &self.trabalho { t.parar.store(true, SeqCst); },
            _ => {}
        }
        j.redesenhar();
    }
    fn direito(&mut self, x: f32, y: f32) {
        let j = self.j;
        self.fim_do_nome(true);
        match self.b.em(x, y) {
            Some(B::Lugar(n)) => { let l = self.lado.todos[n].0.clone(); adiar(move || acoes::menu_do_lugar(j, l)); }
            Some(B::Guia(id) | B::FecharGuia(id)) => adiar(move || acoes::menu_da_guia(j, id)),
            None if self.na_lista(x, y) => { self.onde = Onde::Lista; let r = self.guia().lista.direito(x - LADO, y - TOPO); self.dizer(r); }
            _ => {}
        }
    }
    fn meio(&mut self, x: f32, y: f32) {
        if self.escolha.is_some() { return; }
        match self.b.em(x, y) {
            Some(B::Lugar(n)) => { let l = self.lado.todos[n].0.clone(); if !l.arquivo { self.abrir_guia(&l.caminho, None); } }
            Some(B::Guia(id) | B::FecharGuia(id)) => self.fechar_guia(id),
            Some(B::Migalha(n)) => { let c = self.migalhas[n].1.clone(); self.abrir_guia(&c, None); }
            None if self.na_lista(x, y) => { let r = self.guia().lista.do_meio(x - LADO, y - TOPO); self.dizer(r); }
            _ => {}
        }
    }

    // ---- Teclado ----

    fn escreveu(&mut self, f: Fez) {
        match (self.onde, f) {
            (_, Fez::Nada) => return,
            (Onde::Nome, Fez::Enter | Fez::Esc) => self.fim_do_nome(f == Fez::Enter),
            (Onde::Caminho, Fez::Enter) => { let t = self.caminho.texto(); self.onde = Onde::Lista; acoes::pedir(self.j, Acao::Visitar(t)); }
            (Onde::Caminho, Fez::Esc) => self.onde = Onde::Lista,
            (Onde::Busca, Fez::Esc) => { self.busca.por(""); self.guia().procurar(""); self.onde = Onde::Lista; self.mudou(); }
            (Onde::Busca, Fez::Enter) => { self.onde = Onde::Lista; let l = &mut self.guia().lista; if l.foco.is_none() && !l.itens.is_empty() { l.escolher(0, true); } self.mudou(); }
            (Onde::Busca, Fez::Mudou) => { let t = self.busca.texto(); self.guia().procurar(&t); self.mudou(); }
            _ => {}
        }
        self.acender();
    }
    fn tecla(&mut self, k: VIRTUAL_KEY) -> bool {
        let (ctrl, shift, alt) = teclas();
        let j = self.j;
        if let Some(a) = self.atalho(k, ctrl, shift, alt) { acoes::pedir(j, a); return true; }
        if alt && !ctrl { return false; }
        if self.onde == Onde::Lista { if let Some(e) = self.escolha.as_mut().filter(|e| e.escrevendo()) { let r = e.tecla(k, ctrl, shift); self.acender(); if let Some(a) = r { adiar(move || super::escolher::fazer(j, a)); } return true; } }
        match self.onde {
            Onde::Caminho => { let f = self.caminho.tecla(k, ctrl, shift); self.escreveu(f); }
            Onde::Busca if k == VK_DOWN => self.escreveu(Fez::Enter),
            Onde::Busca => { let f = self.busca.tecla(k, ctrl, shift); self.escreveu(f); }
            Onde::Nome => { let f = self.nome.tecla(k, ctrl, shift); self.escreveu(f); }
            Onde::Lista => if !ctrl && self.guia().lista.tecla(k, shift) { self.mudou(); } else { return false; },
        }
        true
    }
    /// O que cada atalho faz agora.
    fn atalho(&self, k: VIRTUAL_KEY, ctrl: bool, shift: bool, alt: bool) -> Option<Acao> {
        let anda = self.escolha.is_none();
        let r = match (ctrl, shift, alt, k) {
            (true, false, false, VK_T) if anda => Acao::NovaGuia(COMPUTADOR.into()),
            (true, true, false, VK_T) if anda && !self.fechadas.is_empty() => Acao::Reabrir,
            (true, false, false, VK_W) if anda => Acao::FecharGuia(self.aqui().id),
            (true, false, false, VK_N) if anda => Acao::NovaJanela,
            (true, _, false, VK_TAB) if self.guias.len() > 1 => Acao::OutraGuia(!shift),
            (true, false, false, VK_F) => Acao::Buscar,
            (true, false, false, VK_L) | (false, false, true, VK_D) => Acao::EditarCaminho,
            (true, true, false, VK_N) => Acao::NovaPasta,
            (true, false, false, VK_H) => Acao::Ocultos,
            (true, false, false, VK_OEM_COMMA) => Acao::Ajustes,
            (true, false, false, VK_1) => Acao::Vista(Modo::Icones), (true, false, false, VK_2) => Acao::Vista(Modo::Detalhes), (true, false, false, VK_3) => Acao::Vista(Modo::Compacta), (true, false, false, VK_4) => Acao::Vista(Modo::Lado), (true, false, false, VK_5) => Acao::Vista(Modo::Conteudo),
            (false, false, true, VK_LEFT) => Acao::Voltar, (false, false, true, VK_RIGHT) => Acao::Avancar, (false, false, true, VK_UP) => Acao::Subir,
            (false, false, false, VK_F5) => Acao::Atualizar,
            _ => Acao::Nada,
        };
        if !matches!(r, Acao::Nada) { return Some(r); }
        if self.onde != Onde::Lista || self.escolha.as_ref().is_some_and(|e| e.escrevendo()) { return None; }
        Some(match (ctrl, shift, alt, k) {
            (false, false, false, VK_ESCAPE) if self.espiada.is_some() => Acao::Espiar,
            (false, false, false, VK_ESCAPE) if self.escolha.is_some() => Acao::Fechar,
            (false, false, false, VK_SPACE) if !self.aqui().lista.escrevendo() => Acao::Espiar,
            (false, false, false, VK_BACK) => Acao::Voltar,
            (false, false, false, VK_F2) => Acao::Renomear,
            (false, false, false, VK_RETURN) => Acao::Abrir,
            (false, false, true, VK_RETURN) => Acao::Propriedades,
            (false, _, false, VK_DELETE) => Acao::Apagar(shift),
            (true, false, false, VK_A) => Acao::Tudo, (true, false, false, VK_C) => Acao::Copiar(false), (true, true, false, VK_C) => Acao::CopiarCaminho, (true, false, false, VK_X) => Acao::Copiar(true), (true, false, false, VK_V) => Acao::Colar, (true, false, false, VK_D) => Acao::Duplicar, (true, false, false, VK_Z) => Acao::Desfazer,
            _ => return None,
        })
    }
    fn letra(&mut self, c: char) {
        if c.is_control() { return; }
        match self.onde {
            Onde::Caminho => { let f = self.caminho.letra(c); self.escreveu(f); }
            Onde::Busca => { let f = self.busca.letra(c); self.escreveu(f); }
            Onde::Nome => { let f = self.nome.letra(c); self.escreveu(f); }
            Onde::Lista => if let Some(e) = self.escolha.as_mut().filter(|e| e.escrevendo()) { e.letra(c); self.acender(); } else if self.guia().lista.letra(c, Instant::now()) { self.mudou(); },
        }
    }
}
/// Onde comeca e que altura tem o polegar da barra de rolagem.
fn polegar(a: Area, sobra: f32, vista: f32, rolou: f32) -> (f32, f32) { let q = (a.h * vista / (vista + sobra)).max(32.0).min(a.h); (a.y + (a.h - q) * (rolou / sobra.max(1.0)).clamp(0.0, 1.0), q) }
fn trilho_miudo(d: &Tela, t: &Tema, a: Area, parte: f32) { let (y, l) = (a.y + a.h / 2.0, a.w - 16.0); d.cheio(area(a.x + 8.0, y - 1.5, l, 3.0), 1.5, t.trilho); d.cheio(area(a.x + 8.0, y - 1.5, l * parte, 3.0), 1.5, t.destaque); let x = a.x + 8.0 + l * parte; d.bola(x, y + 0.6, 6.5, tinta(0x30000000)); d.bola(x, y, 6.0, tinta(0xFFFFFFFF)); }
/// O icone ou a miniatura de um item, no lugar dele.
pub fn figura(d: &Tela, t: &Tema, imagens: &mut HashMap<String, ID2D1Bitmap>, i: &Item, a: Area, forca: f32) {
    match figuras::pegar(i, a.w, d.escala()) {
        Qual::Nosso(s) => { d.colorido(s, a); if forca < 1.0 { d.cheio(a, 0.0, Tinta { a: 0.5, ..t.fundo }); } }
        Qual::Foto(chave, f) => {
            if !imagens.contains_key(&chave) { let Some(b) = d.imagem(f.w, f.h, &f.pontos) else { return }; imagens.insert(chave.clone(), b); }
            let b = &imagens[&chave];
            let k = (a.w / f.w as f32).min(a.h / f.h as f32).min(if f.retrato { f32::MAX } else { 1.0f32.max(a.w / f.w as f32) });
            let (w, h) = (f.w as f32 * k, f.h as f32 * k);
            let r = area(a.x + (a.w - w) / 2.0, a.y + (a.h - h) / 2.0, w, h);
            if f.retrato { let raio = (a.w * 0.06).clamp(2.0, 8.0); d.retrato(b, r, raio, forca); d.contorno(r, raio, t.borda, 1.0); } else { d.por(b, r, forca); }
        }
    }
}

impl Peca for Casca {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) { if let Ok(mut n) = self.0.try_borrow_mut() { n.desenhar(d, w, h); } }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        let Ok(mut n) = self.0.try_borrow_mut() else { return false };
        match e {
            E::Move(x, y) => n.move_(x, y),
            E::Desce(x, y, d) => n.desce(x, y, d),
            E::Sobe(x, y) => n.sobe(x, y),
            E::Direito(x, y) => n.direito(x, y),
            E::Meio(x, y) => n.meio(x, y),
            E::Lateral(vai) => acoes::pedir(j, if vai { Acao::Avancar } else { Acao::Voltar }),
            E::Saiu => { let a = n.b.sair(); if n.guia().lista.sair() == Diz::Mudou || a { j.redesenhar(); } }
            E::Roda(q, x, y) => {
                if x < LADO { n.lado.rolou -= q * 60.0; j.redesenhar(); }
                else if apertada(VK_CONTROL) { n.com_a_roda(q > 0.0); j.redesenhar(); }
                else { let _ = y; n.fim_do_nome(true); n.guia().lista.roda(q); if !ajustes::sim("Animate") { n.guia().lista.deslizar(9.0); } n.andar(); j.redesenhar(); }
            }
            E::Tecla(k) => { let r = n.tecla(k); j.redesenhar(); return r; }
            E::Letra(c) => { n.letra(c); j.redesenhar(); }
            E::Tempo(ANDAR) => { let s = n.quadro.elapsed().as_secs_f32(); n.quadro = Instant::now(); if !n.passo(s) { n.andando = false; j.parar(ANDAR); } j.redesenhar(); }
            E::Tempo(PISCAR) => if n.onde == Onde::Lista && !n.escolha.as_ref().is_some_and(|e| e.escrevendo()) { j.parar(PISCAR); } else { j.redesenhar(); },
            E::Tempo(SUMIR) => { j.parar(SUMIR); n.aviso = None; j.redesenhar(); }
            E::Foco(sim) => { n.viva = sim; if !sim { n.fim_do_nome(true); if n.onde == Onde::Caminho { n.onde = Onde::Lista; } n.pego = None; adiar(move || super::espiar::perdeu_foco(j)); } j.redesenhar(); }
            E::Placa => n.imagens.clear(),
            E::Medida => n.fim_do_nome(true),
            E::Tema => j.redesenhar(),
            E::Fechar => {
                if n.escolha.is_none() && unsafe { !IsZoomed(j.h()).as_bool() && !IsIconic(j.h()).as_bool() } { let r = j.lugar(); ajustes::mudar("Width", J::Num(((r.right - r.left) as f32 / j.k()) as f64)); ajustes::por("Height", J::Num(((r.bottom - r.top) as f32 / j.k()) as f64)); }
                if let Some(t) = &n.trabalho { t.parar.store(true, SeqCst); }
                return false;
            }
            E::Cru(WM_DESTROY, ..) => { n.peso.parar.store(true, SeqCst); drop(n); super::solto::tirar(j); super::espiar::fechar(j); adiar(move || { super::escolher::fechou(j); JANELAS.with_borrow_mut(|v| v.retain(|n| n.0 != j)); super::fechou(); }); }
            _ => return false,
        }
        true
    }
    fn cursor(&self) -> PCWSTR { self.0.try_borrow().map_or(IDC_ARROW, |n| match n.b.sobre { Some(B::Caminho | B::Busca) => IDC_IBEAM, _ => IDC_ARROW }) }
    fn dica(&self) -> Option<(String, Area)> {
        let n = self.0.try_borrow().ok()?;
        match n.b.sobre? {
            B::Lugar(i) => { let l = &n.lado.todos.get(i)?.0; if l.dica.is_empty() || n.pego.is_some() { None } else { Some((l.dica.clone(), n.b.onde(B::Lugar(i))?)) } }
            B::Guia(id) => { let g = n.guias.iter().find(|g| g.id == id)?; if g.caminho == COMPUTADOR { None } else { Some((g.caminho.clone(), n.b.onde(B::Guia(id))?)) } }
            _ => n.b.dica(),
        }
    }
    fn zona(&self, x: f32, y: f32) -> Zona {
        let Ok(n) = self.0.try_borrow() else { return Zona::Dentro };
        match n.b.em(x, y) { Some(B::Max) => Zona::Maximizar, None if y < TOPO && (x >= LADO || y < 14.0) => Zona::Titulo, _ => Zona::Dentro }
    }
}

// ---- Abrir ----

/// Uma janela nova, ainda escondida.
pub fn criar(c: &str, escolher: Option<String>, e: Option<super::escolher::Escolha>, onde: Option<RECT>) -> Option<Jan> {
    let m = crate::snap::tomada::sob_o_mouse();
    let (w, h) = if e.is_some() { (900.0, 580.0) } else { (ajustes::num("Width") as f32, ajustes::num("Height") as f32) };
    let (l, a) = (((w * m.k) as i32).min(m.livre.right - m.livre.left), ((h * m.k) as i32).min(m.livre.bottom - m.livre.top));
    // Cada uma um pouco abaixo da outra, para nao se esconderem.
    let passo = (todas().len() as i32 % 6) * (28.0 * m.k) as i32;
    let x = (m.livre.left + (m.livre.right - m.livre.left - l) / 2 + passo).min(m.livre.right - l);
    let y = (m.livre.top + (m.livre.bottom - m.livre.top - a) / 2 + passo).min(m.livre.bottom - a);
    let r = onde.unwrap_or(RECT { left: x, top: y, right: x + l, bottom: y + a });
    let minimo = if e.is_some() { (640.0, 420.0) } else { (520.0, 340.0) };
    let n = Rc::new(RefCell::new(Janela::nova(Jan(0))));
    let j = abrir(Molde { titulo: "MacFiles".into(), onde: r, modo: Modo_::Placa, comum: true, foco: true, oculta: false, minimo, casa: CASA, ..Default::default() }, Casca(n.clone())).ok()?;
    { let mut n = n.borrow_mut(); (n.j, n.escolha) = (j, e); n.encher_lado(); n.abrir_guia(c, escolher); }
    JANELAS.with_borrow_mut(|v| v.push((j, n)));
    super::solto::por(j);
    Some(j)
}
use crate::snap::peca::Modo as Modo_;
/// Mostra a pasta: na janela que ja a tem aberta ou em uma nova.
pub fn mostrar(c: &str, escolher: Option<String>) {
    let c = super::guia::acertar(c);
    if c != COMPUTADOR { for j in todas() {
        let achou = com(j, |n| { if n.escolha.is_some() { return false; } let Some(g) = n.guias.iter().position(|g| g.busca.is_empty() && mesma(&g.caminho, &c)) else { return false }; if g != n.atual { n.mostrar_guia(g); } if let Some(e) = &escolher { n.guia().escolher(e, false); n.mudou(); } true });
        if achou == Some(true) { trazer(j); return; }
    } }
    if let Some(j) = criar(&c, escolher, None, None) { trazer(j); }
}
pub fn trazer(j: Jan) { unsafe { if IsIconic(j.h()).as_bool() { let _ = ShowWindow(j.h(), SW_RESTORE); } } j.mostrar(true); }

// ---- Fotos, sem janela ----

pub fn fotos(destino: &str, claro: bool, k: f32, pasta: &str) -> windows::core::Result<()> {
    ajustes::mudar("Theme", J::Txt(if claro { "Light" } else { "Dark" }.into()));
    let tom = if claro { "claro" } else { "escuro" };
    let tirar = |nome: &str, w: f32, h: f32, f: &dyn Fn(&mut Janela)| {
        let mut n = Janela::nova(Jan(0));
        n.encher_lado();
        n.abrir_guia(pasta, None);
        f(&mut n);
        let (tam, v) = (match n.aqui().lista.modo { Modo::Icones => n.aqui().lista.icone, Modo::Lado => 48.0, Modo::Conteudo => 40.0, _ => 20.0 }, n.aqui().lista.itens.iter().take(60).cloned().collect::<Vec<_>>());
        figuras::ja(&v, tam, k);
        let c = Rc::new(RefCell::new(n));
        let mut p = Casca(c.clone());
        // Na primeira vez se aprende onde fica cada coisa.
        foto(&format!("{destino}\\{nome}-{tom}.bmp"), &mut p, w, h, k, 0xFF000000)?;
        // As imagens sao da tela de cada foto.
        c.borrow_mut().imagens.clear();
        foto(&format!("{destino}\\{nome}-{tom}.bmp"), &mut p, w, h, k, 0xFF000000)
    };
    let modo = |m: Modo| move |n: &mut Janela| n.por_modo(m);
    tirar("janela-icones", 1080.0, 680.0, &|n| { modo(Modo::Icones)(n); n.zoom(84.0, false); n.guia().lista.escolher(1, false); n.mudou(); })?;
    tirar("janela-detalhes", 1080.0, 680.0, &|n| { modo(Modo::Detalhes)(n); n.guia().lista.escolher(3, false); n.abrir_guia(COMPUTADOR, None); n.mostrar_guia(0); n.b.sobre = Some(B::Lugar(1)); })?;
    tirar("janela-nome", 1080.0, 680.0, &|n| { modo(Modo::Icones)(n); n.guia().lista.escolher(2, false); n.nomear(); n.trabalho = Some(Trabalho { texto: "Extraindo fotos.zip…".into(), parte: 0.4, parar: Default::default(), desde: Instant::now() - Duration::from_secs(2) }); })?;
    tirar("janela-caminho", 760.0, 460.0, &|n| { modo(Modo::Detalhes)(n); n.editar_caminho(); n.sob = Sob::Vao(1); n.avisar_sem_janela("Um aviso curto."); })?;
    tirar("janela-computador", 1080.0, 520.0, &|n| { modo(Modo::Icones)(n); n.ir(COMPUTADOR, None); })?;
    tirar("janela-busca", 900.0, 460.0, &|n| { modo(Modo::Conteudo)(n); n.busca.por("a"); n.onde = Onde::Busca; n.guia().procurar("a"); })?;
    tirar("escolher-abrir", 900.0, 580.0, &|n| { let mut e = super::escolher::Escolha { titulo: "Abrir".into(), muitos: true, filtros: vec![("Imagens (*.png;*.jpg)".into(), vec!["*.png".into()]), ("Todos (*.*)".into(), vec![])], do_windows: Some(Box::new(|| {})), ..Default::default() }; e.mudou(&[]); n.escolha = Some(e); modo(Modo::Icones)(n); n.mudou(); })?;
    tirar("escolher-salvar", 900.0, 580.0, &|n| { n.escolha = Some(super::escolher::Escolha { titulo: "Salvar como".into(), que: super::escolher::Que::Salvar, inicial: "nota.txt".into(), ..Default::default() }); modo(Modo::Detalhes)(n); n.mudou(); })?;
    Ok(())
}
impl Janela { fn avisar_sem_janela(&mut self, t: &str) { self.aviso = Some(t.into()); } }
