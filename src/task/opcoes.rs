//! Os Ajustes do MacTask, na janela de `central.rs`. Cada mudanca vai para o arquivo, e a janela dele, se aberta, le de novo.
use crate::idioma::tr;
use super::comum::Ajustes;
use super::janela::{self, PAGINAS};
use crate::ajustes::TESTE;
use crate::central::{self, LINHA, Secao, TOPO};
use crate::snap::icones::AJUSTE;
use crate::snap::peca::*;
use crate::tela::*;
use crate::tv::menu::{self, Icone, item};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

const RITMOS: [(&str, u32); 4] = [("Pausada", 0), ("Baixa", 4000), ("Normal", 1000), ("Alta", 500)];
const SOBRE: &str = "B|M12,2A10,10 0 1 1 11.99,2Z;W|M12,6A1.5,1.5 0 1 1 11.99,6Z;W~2.4|M12,11.5V17";
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { Junto, Fundo, Esconder, Topo, Agrupar, Pagina, Ritmo(usize), Admin }
struct Opcoes { aba: usize, aj: Ajustes, junto: bool, bot: Botoes<Ac> }
/// A pagina escolhida no menu.
static ESCOLHA: AtomicUsize = AtomicUsize::new(0);
const ESCOLHEU: usize = 2;
fn ler() -> Ajustes { Ajustes::abrir(TESTE.load(SeqCst)) }
pub fn nova() -> impl central::Pagina { Opcoes { aba: 0, aj: ler(), junto: crate::casa::com_windows("task"), bot: Botoes::default() } }
impl central::Pagina for Opcoes {
    fn secoes(&self) -> Vec<Secao> { vec![central::secao(tr("Geral"), AJUSTE), central::secao(tr("Sobre"), SOBRE)] }
    fn aba(&self) -> usize { self.aba }
    fn ir(&mut self, _: Jan, n: usize) { self.aba = n; }
}
impl Opcoes {
    /// So o que mudou: o resto do arquivo pode ser mais novo que o daqui.
    fn mudar(&mut self, f: impl FnOnce(&mut Ajustes)) { self.aj = ler(); f(&mut self.aj); self.aj.guardar(TESTE.load(SeqCst)); janela::reler(); }
    fn fazer(&mut self, j: Jan, a: Ac) {
        match a {
            Ac::Junto => { crate::casa::ligar_com_windows("task", !self.junto); self.junto = crate::casa::com_windows("task"); janela::reler(); }
            Ac::Fundo => self.mudar(|a| a.fundo = !a.fundo),
            Ac::Esconder => self.mudar(|a| a.esconder = !a.esconder),
            Ac::Topo => self.mudar(|a| a.topo = !a.topo),
            Ac::Agrupar => self.mudar(|a| a.agrupar = !a.agrupar),
            Ac::Ritmo(n) => self.mudar(|a| a.ritmo = RITMOS[n].1),
            Ac::Pagina => { let p = self.aj.pagina; adiar(move || if let Some(i) = modal(|| unsafe { menu::escolher((0..6).map(|n| item(Icone::Desenho(""), tr(PAGINAS[n]).to_string(), n == p)).collect()) }) { ESCOLHA.store(i, SeqCst); j.avisar(ESCOLHEU); }); }
            Ac::Admin => janela::como_admin(),
        }
    }
}
impl Peca for Opcoes {
    fn pintar(&mut self, d: &Tela, w: f32, _: f32) {
        let (t, s) = (central::tema(), self.bot.sobre);
        let (x, dir) = central::margens(w);
        let mut v = vec![];
        let grupo = |y: f32, n: usize| { let a = area(x, y, dir - x, n as f32 * LINHA + 4.0); central::cartao(d, &t, a); a };
        let liga = |v: &mut Vec<_>, a: Area, n: usize, nome: &str, on: bool, ac: Ac| { let (dir, meio) = central::linha(d, &t, a, n, nome); let q = area(dir - 38.0, meio - 11.0, 38.0, 22.0); chave(d, &t, q, on); v.push((q.folga(4.0), ac, "")); };
        let botao = |v: &mut Vec<_>, dir: f32, meio: f32, n: &str, ac: Ac| { let l = d.medida(n, 12.5, false).ceil() + 26.0; let q = area(dir - l, meio - 14.0, l, 28.0); d.cheio(q, 8.0, if s == Some(ac) { t.aberto } else { t.sobre }); d.texto(n, q, 12.5, false, Lado::Meio, t.texto); v.push((q, ac, "")); };
        if self.aba == 0 {
            central::nome_da_pagina(d, &t, tr("Geral"));
            let a = grupo(TOPO, 4);
            liga(&mut v, a, 0, tr("Iniciar com o Windows"), self.junto, Ac::Junto);
            liga(&mut v, a, 1, tr("Continuar perto do relógio ao fechar"), self.aj.fundo, Ac::Fundo);
            liga(&mut v, a, 2, tr("Esconder ao minimizar"), self.aj.esconder, Ac::Esconder);
            liga(&mut v, a, 3, tr("Sempre visível"), self.aj.topo, Ac::Topo);
            let mut y = a.y + a.h + 14.0;
            central::titulo(d, &t, tr("Conteúdo"), x, &mut y);
            let a = grupo(y, 3);
            let (dir, meio) = central::linha(d, &t, a, 0, tr("Abrir mostrando"));
            botao(&mut v, dir, meio, &format!("{}  ⌄", tr(PAGINAS[self.aj.pagina])), Ac::Pagina);
            let (dir, meio) = central::linha(d, &t, a, 1, tr("Velocidade dos números"));
            let em = if let Some(Ac::Ritmo(n)) = s { Some(n) } else { None };
            for (n, q) in segmentos(d, &t, dir, meio, &RITMOS.map(|r| tr(r.0)), RITMOS.iter().position(|r| r.1 == self.aj.ritmo), em).into_iter().enumerate() { v.push((q, Ac::Ritmo(n), "")); }
            liga(&mut v, a, 2, tr("Separar processos por tipo"), self.aj.agrupar, Ac::Agrupar);
        } else {
            central::nome_da_pagina(d, &t, tr("Sobre"));
            let a = grupo(TOPO, 2);
            let fraco = |dir: f32, meio: f32, n: &str| d.texto(n, area(dir - 200.0, meio - 14.0, 200.0, 28.0), 13.0, false, Lado::Dir, t.fraco);
            let (dir, meio) = central::linha(d, &t, a, 0, tr("Administrador"));
            if janela::admin() { fraco(dir, meio, tr("Ligado")); } else { botao(&mut v, dir, meio, tr("Abrir como admin"), Ac::Admin); }
            let (dir, meio) = central::linha(d, &t, a, 1, tr("Versão"));
            fraco(dir, meio, env!("CARGO_PKG_VERSION"));
        }
        self.bot.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => if !self.bot.mover(x, y) { return true; },
            E::Saiu => if !self.bot.sair() { return true; },
            E::Desce(x, y, _) => { self.bot.descer(x, y); }
            E::Sobe(x, y) => if let Some(a) = self.bot.subir(x, y) { self.fazer(j, a); },
            E::Tecla(VK_ESCAPE) => j.fechar(),
            E::Tempo(ESCOLHEU) => { let p = ESCOLHA.load(SeqCst); self.mudar(|a| a.pagina = p); }
            E::Foco(true) | E::Tempo(central::MUDOU) => { self.aj = ler(); self.junto = crate::casa::com_windows("task"); }
            E::Medida | E::Tema => {}
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { central::no_topo(y, self.bot.em(x, y).is_none()) }
    fn cursor(&self) -> PCWSTR { if self.bot.sobre.is_some() { IDC_HAND } else { IDC_ARROW } }
}
