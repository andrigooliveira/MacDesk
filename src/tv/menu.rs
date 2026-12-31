//! Os menus do MacTV, no menu de todos.
use crate::janela::Fazer;
pub use crate::menu::{Item, foto, risco};
use crate::tv::janela::{CORES, ICONES};

#[derive(Clone)]
pub enum Icone { Cenario(usize, usize), Desenho(&'static str) }
pub fn item(icone: Icone, texto: impl Into<String>, marcado: bool) -> Item {
    match icone {
        Icone::Desenho(d) => crate::menu::item(d, texto, marcado, Fazer::Nada),
        Icone::Cenario(i, c) => Item { azulejo: Some((CORES[c], ICONES[i])), ..crate::menu::item("", texto, marcado, Fazer::Nada) },
    }
}
/// O numero da linha escolhida, contando os riscos.
pub unsafe fn escolher(itens: Vec<Item>) -> Option<usize> {
    let v = itens.into_iter().enumerate().map(|(n, i)| Item { acao: Fazer::Escolha(n), ..i }).collect();
    match unsafe { crate::menu::escolher(v) } { Fazer::Escolha(n) => Some(n), _ => None }
}
