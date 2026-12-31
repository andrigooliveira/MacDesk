//! Receber o que e solto na area de trabalho. O que cai em uma pasta, na Lixeira, em um programa ou no fundo
//! segue as regras do Windows, mas quem copia, move e pergunta somos nos; mudar um icone de lugar e so nosso.
use crate::andamento;
use crate::casco;
use crate::itens::LIXEIRA;
use crate::obra::Obra;
use crate::janela::{Sobre, da};
use std::cell::RefCell;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::*;
use windows::core::{Ref, Result, implement};

#[derive(Default)]
struct Dentro { dados: Option<IDataObject>, sobre: Option<Sobre>, alvo: Option<IDropTarget>, ajuda: Option<IDropTargetHelper>, direito: bool }
#[implement(IDropTarget)]
pub struct Solto { h: isize, d: RefCell<Dentro> }
impl Solto { pub fn novo(h: HWND) -> IDropTarget { Solto { h: h.0 as isize, d: RefCell::default() }.into() } }

impl Solto_Impl {
    /// Quem esta embaixo do mouse decide o que pode ser feito.
    unsafe fn decidir(&self, teclas: MODIFIERKEYS_FLAGS, p: &POINTL, efeito: *mut DROPEFFECT) {
        unsafe {
            let Some(e) = da() else { *efeito = DROPEFFECT_NONE; return };
            let agora = e.sob_o_arrasto(self.h, POINT { x: p.x, y: p.y });
            let (dados, mudou) = { let d = self.d.borrow(); (d.dados.clone(), d.sobre.as_ref() != Some(&agora)) };
            if mudou {
                let velho = self.d.borrow_mut().alvo.take();
                if let Some(v) = velho { let _ = v.DragLeave(); }
                let (mut alvo, mut realce) = (None, None);
                if let Sobre::Item(chave, caminho) = &agora { alvo = casco::alvo(caminho).ok(); if alvo.is_some() { realce = Some(chave.clone()); } }
                // Um texto nao recebe nada: vale o fundo.
                if alvo.is_none() && !e.arrastando { alvo = casco::alvo(&e.pastas[0]).ok(); }
                let permitido = *efeito;
                if let Some(a) = &alvo { if a.DragEnter(dados.as_ref(), teclas, *p, efeito).is_err() { alvo = None; *efeito = permitido; } }
                e.realcar(realce);
                let mut d = self.d.borrow_mut();
                (d.alvo, d.sobre) = (alvo, Some(agora));
                if d.alvo.is_none() { *efeito = Self::do_fundo(e.arrastando && !e.aj.pilhas); }
                return;
            }
            let alvo = self.d.borrow().alvo.clone();
            match alvo { Some(a) => { let _ = a.DragOver(teclas, *p, efeito); } None => *efeito = Self::do_fundo(e.arrastando && !e.aj.pilhas) }
        }
    }
    /// O que fazer com o que foi solto, se for nosso: arquivos de verdade em uma pasta ou na Lixeira.
    unsafe fn nossa(&self, dados: &Ref<IDataObject>, efeito: DROPEFFECT) -> Option<(Obra, Vec<String>)> {
        let e = unsafe { da() }?;
        let d = self.d.borrow();
        if d.direito { return None; }
        let onde = match d.sobre.as_ref()? { Sobre::Item(_, c) if e.realce.is_some() => c.clone(), _ => e.pastas[0].clone() };
        let v = casco::caminhos_de(dados.as_ref()?)?;
        if onde.eq_ignore_ascii_case(LIXEIRA) { return Some((Obra::Lixeira, v)); }
        if !std::fs::metadata(&onde).is_ok_and(|m| m.is_dir()) { return None; }
        match efeito { DROPEFFECT_COPY => Some((Obra::Copiar(onde), v)), DROPEFFECT_MOVE => Some((Obra::Mover(onde), v)), _ => None }
    }
    fn do_fundo(pode: bool) -> DROPEFFECT { if pode { DROPEFFECT_MOVE } else { DROPEFFECT_NONE } }
    fn ajuda(&self) -> Option<IDropTargetHelper> { self.d.borrow().ajuda.clone() }
    fn limpar(&self) { *self.d.borrow_mut() = Dentro::default(); if let Some(e) = unsafe { da() } { e.realcar(None); } }
}

impl IDropTarget_Impl for Solto_Impl {
    fn DragEnter(&self, dados: Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, p: &POINTL, efeito: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *self.d.borrow_mut() = Dentro { dados: dados.cloned(), ajuda: CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_ALL).ok(), direito: teclas.contains(MK_RBUTTON), ..Default::default() };
            self.decidir(teclas, p, efeito);
            if let Some(a) = self.ajuda() { let _ = a.DragEnter(HWND(self.h as *mut _), dados.as_ref(), &POINT { x: p.x, y: p.y }, *efeito); }
        }
        Ok(())
    }
    fn DragOver(&self, teclas: MODIFIERKEYS_FLAGS, p: &POINTL, efeito: *mut DROPEFFECT) -> Result<()> {
        unsafe { self.decidir(teclas, p, efeito); if let Some(a) = self.ajuda() { let _ = a.DragOver(&POINT { x: p.x, y: p.y }, *efeito); } }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        let alvo = self.d.borrow().alvo.clone();
        unsafe { if let Some(a) = alvo { let _ = a.DragLeave(); } if let Some(a) = self.ajuda() { let _ = a.DragLeave(); } }
        self.limpar();
        Ok(())
    }
    fn Drop(&self, dados: Ref<IDataObject>, teclas: MODIFIERKEYS_FLAGS, p: &POINTL, efeito: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let permitido = *efeito;
            self.decidir(teclas, p, efeito);
            if let Some(a) = self.ajuda() { let _ = a.Drop(dados.as_ref(), &POINT { x: p.x, y: p.y }, *efeito); }
            let (alvo, sobre) = { let d = self.d.borrow(); (d.alvo.clone(), d.sobre.clone()) };
            let ponto = POINT { x: p.x, y: p.y };
            if let Some(a) = alvo {
                let nossa = self.nossa(&dados, *efeito);
                // O que chega de fora fica perto de onde foi solto.
                if let Some(e) = da() { if !e.arrastando && e.realce.is_none() { e.pousar(self.h, ponto); } }
                if let Some((obra, v)) = nossa {
                    let _ = a.DragLeave();
                    // Compactadores soltam copias de passagem e as apagam na volta: ai e preciso terminar antes.
                    let passagem = std::env::temp_dir().display().to_string().to_lowercase();
                    let espera = da().is_some_and(|e| !e.arrastando) && v.iter().any(|c| c.to_lowercase().starts_with(&passagem));
                    // Quem arrastou nao tem o que apagar: o mover e todo nosso.
                    *efeito = if matches!(obra, Obra::Copiar(_)) { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
                    self.limpar();
                    let h = andamento::comecar(obra, v, false);
                    if espera { andamento::esperar(h); }
                    return Ok(());
                }
                *efeito = permitido;
                let _ = a.Drop(dados.as_ref(), teclas, *p, efeito);
            } else {
                if let (Some(e), Some(Sobre::Fundo | Sobre::Item(..))) = (da(), sobre) { if e.arrastando && !e.aj.pilhas { e.mudar_de_lugar(self.h, ponto); } }
                // Nenhum arquivo saiu do lugar: quem arrastou nao tem o que apagar.
                *efeito = DROPEFFECT_NONE;
            }
        }
        self.limpar();
        Ok(())
    }
}
