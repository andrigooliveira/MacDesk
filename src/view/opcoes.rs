//! Os Ajustes do MacView, na janela de `central.rs`. As escolhas moram no registro; as fotos abertas leem de novo a cada mudanca.
use crate::idioma::tr;
use super::ajustes::Ajustes;
use super::desenho::ATALHOS;
use super::{janela, padrao};
use crate::central::{self, LINHA, Secao, TOPO};
use crate::snap::icones::{AJUSTE, TECLADO};
use crate::snap::peca::*;
use crate::tela::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { Tema(usize), Fita, Volume, Padrao }
struct Opcoes { aba: usize, rolou: f32, sobra: f32, aj: Ajustes, padrao: bool, bot: Botoes<Ac>, puxa: Option<Area> }
pub fn nova() -> impl central::Pagina { Opcoes { aba: 0, rolou: 0.0, sobra: 0.0, aj: Ajustes::abrir(), padrao: padrao::e_o_padrao(), bot: Botoes::default(), puxa: None } }
impl central::Pagina for Opcoes {
    fn secoes(&self) -> Vec<Secao> { vec![central::secao(tr("Geral"), AJUSTE), central::secao(tr("Atalhos"), TECLADO)] }
    fn aba(&self) -> usize { self.aba }
    fn rolar_para(&mut self, y: f32) { self.rolou = y.clamp(0.0, self.sobra); }
    fn ir(&mut self, _: Jan, n: usize) { (self.aba, self.rolou) = (n, 0.0); }
}
impl Opcoes {
    fn mudar(&mut self, f: impl FnOnce(&mut Ajustes)) { self.aj = Ajustes::abrir(); f(&mut self.aj); self.aj.guardar(); janela::reler(); }
    fn arrastar(&mut self, x: f32) { if let Some(a) = self.puxa { self.aj.volume = (parte_em(a, x) * 100.0).round() as u32; } }
    fn fazer(&mut self, a: Ac) {
        match a {
            Ac::Tema(n) => self.mudar(|a| a.tema = n as u32),
            Ac::Fita => self.mudar(|a| a.fita = !a.fita),
            Ac::Padrao => { padrao::escolher(); }
            Ac::Volume => {}
        }
    }
}
impl Peca for Opcoes {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let (t, s) = (central::tema(), self.bot.sobre);
        let (x, dir) = central::margens(w);
        let mut v = vec![];
        if self.aba == 0 {
            self.sobra = 0.0;
            central::nome_da_pagina(d, &t, tr("Geral"));
            let a = area(x, TOPO, dir - x, 4.0 * LINHA + 4.0);
            central::cartao(d, &t, a);
            let (dir, meio) = central::linha(d, &t, a, 0, tr("Aparência"));
            let em = if let Some(Ac::Tema(n)) = s { Some(n) } else { None };
            for (n, q) in segmentos(d, &t, dir, meio, &["Automática", "Clara", "Escura"].map(tr), Some(self.aj.tema as usize), em).into_iter().enumerate() { v.push((q, Ac::Tema(n), "")); }
            let (dir, meio) = central::linha(d, &t, a, 1, tr("Mostrar miniaturas"));
            let q = area(dir - 38.0, meio - 11.0, 38.0, 22.0);
            chave(d, &t, q, self.aj.fita);
            v.push((q.folga(4.0), Ac::Fita, ""));
            let (dir, meio) = central::linha(d, &t, a, 2, tr("Volume dos vídeos"));
            d.texto(&format!("{}%", self.aj.volume), area(dir - 52.0, meio - 14.0, 52.0, 28.0), 12.0, false, Lado::Dir, t.fraco);
            let q = area(dir - 58.0 - 186.0, meio - 12.0, 186.0, 24.0);
            trilho(d, &t, q, self.aj.volume as f32 / 100.0);
            v.push((q, Ac::Volume, ""));
            let (dir, meio) = central::linha(d, &t, a, 3, tr("Abrir fotos e vídeos com o MacView"));
            if self.padrao { d.texto(tr("Ligado"), area(dir - 200.0, meio - 14.0, 200.0, 28.0), 13.0, false, Lado::Dir, t.fraco); }
            else { let n = tr("Definir…"); let l = d.medida(n, 12.5, false).ceil() + 26.0; let q = area(dir - l, meio - 14.0, l, 28.0); d.cheio(q, 8.0, if s == Some(Ac::Padrao) { t.aberto } else { t.sobre }); d.texto(n, q, 12.5, false, Lado::Meio, t.texto); v.push((q, Ac::Padrao, "")); }
        } else {
            let y = TOPO - self.rolou;
            d.cortar(area(x - 4.0, TOPO, dir - x + 8.0, h - TOPO), || {
                let a = area(x, y, dir - x, ATALHOS.len() as f32 * LINHA + 4.0);
                central::cartao(d, &t, a);
                for (n, (teclas, nome)) in ATALHOS.iter().enumerate() {
                    let (mut dir, meio) = central::linha(d, &t, a, n, tr(nome));
                    for k in teclas.split('|').rev().map(tr) { let l = (d.medida(k, 12.0, false).ceil() + 16.0).max(26.0); let q = area(dir - l, meio - 11.5, l, 23.0); d.cheio(q, 6.0, t.sobre); d.texto(k, q, 12.0, false, Lado::Meio, t.texto); dir -= l + 6.0; }
                }
            });
            self.sobra = (TOPO + ATALHOS.len() as f32 * LINHA + 24.0 - h).max(0.0);
            self.rolou = self.rolou.min(self.sobra);
            central::rolagem(d, &t, w, h, self.rolou, self.sobra);
            central::nome_da_pagina(d, &t, tr("Atalhos"));
        }
        self.bot.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Move(x, y) => if self.puxa.is_some() { self.arrastar(x); } else if !self.bot.mover(x, y) { return true; },
            E::Saiu => if !self.bot.sair() { return true; },
            E::Desce(x, y, _) => if let Some(Ac::Volume) = self.bot.descer(x, y) { self.puxa = self.bot.onde(Ac::Volume); self.bot.preso = None; self.arrastar(x); },
            E::Sobe(x, y) => if self.puxa.take().is_some() { let v = self.aj.volume; self.mudar(|a| a.volume = v); } else if let Some(a) = self.bot.subir(x, y) { self.fazer(a); },
            E::Roda(n, ..) => self.rolou = (self.rolou - n * 60.0).clamp(0.0, self.sobra),
            E::Tecla(VK_ESCAPE) => j.fechar(),
            E::Foco(true) | E::Tempo(central::MUDOU) => if self.puxa.is_none() { self.aj = Ajustes::abrir(); self.padrao = padrao::e_o_padrao(); },
            E::Medida | E::Tema => {}
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { central::no_topo(y, self.bot.em(x, y).is_none()) }
    fn cursor(&self) -> PCWSTR { if self.bot.sobre.is_some() { IDC_HAND } else { IDC_ARROW } }
}
