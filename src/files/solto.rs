//! Receber o que e solto na janela: na lista, em uma pasta, no caminho ou na barra lateral.
use super::acoes;
use super::janela::{Sob, com};
use crate::andamento;
use crate::casco;
use crate::obra::Obra;
use crate::snap::peca::Jan;
use std::cell::RefCell;
use std::path::Path;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::*;
use windows::Win32::UI::Shell::*;
use windows::core::{Ref, Result, implement};

#[derive(Default)]
struct Dentro { v: Vec<String>, dados: Option<IDataObject>, ajuda: Option<IDropTargetHelper>, pastas: bool, zip: bool }
#[implement(IDropTarget)]
struct Solto { j: Jan, d: RefCell<Dentro> }
pub fn por(j: Jan) { unsafe { let _ = RegisterDragDrop(j.h(), &IDropTarget::from(Solto { j, d: RefCell::default() })); } }
pub fn tirar(j: Jan) { unsafe { let _ = RevokeDragDrop(j.h()); } }

fn pasta_de(s: &Sob) -> Option<&String> { match s { Sob::Pasta(c) | Sob::DoLado(_, c) | Sob::Migalha(_, c) | Sob::Item(_, c) => Some(c), _ => None } }
/// Vale soltar isto aqui? Nao onde ja esta, nem uma pasta dentro dela mesma.
fn cabe(v: &[String], onde: &str, copia: bool) -> bool {
    let limpo = |c: &str| c.trim_end_matches('\\').to_lowercase();
    let o = limpo(onde);
    v.iter().all(|c| { let c = limpo(c); o != c && !o.starts_with(&format!("{c}\\")) && (copia || Path::new(&c).parent().is_none_or(|p| limpo(&p.display().to_string()) != o)) })
}
/// No mesmo disco move; entre discos, copia. Ctrl e Shift decidem por conta da pessoa.
fn efeito(v: &[String], s: &Sob, ctrl: bool, shift: bool) -> DROPEFFECT {
    let Some(onde) = pasta_de(s) else { return DROPEFFECT_NONE };
    let raiz = |c: &str| c.get(..2).unwrap_or(c).to_lowercase();
    // A barra lateral e so um caminho mais curto: mover sem querer dali seria dificil de notar.
    let copia = !shift && (ctrl || matches!(s, Sob::DoLado(..)) || v.iter().any(|c| raiz(c) != raiz(onde)));
    if v.is_empty() { DROPEFFECT_COPY } else if !cabe(v, onde, copia) { DROPEFFECT_NONE } else if copia { DROPEFFECT_COPY } else { DROPEFFECT_MOVE }
}
impl Solto_Impl {
    unsafe fn decidir(&self, t: MODIFIERKEYS_FLAGS, p: &POINTL, pode: DROPEFFECT) -> (Sob, DROPEFFECT) {
        let d = self.d.borrow();
        let (mut q, k) = (POINT { x: p.x, y: p.y }, self.j.k());
        unsafe { let _ = ScreenToClient(self.j.h(), &mut q); }
        let s = com(self.j, |n| n.achar_sob(q.x as f32 / k, q.y as f32 / k, d.pastas)).unwrap_or(Sob::Nada);
        let e = if let Sob::Vao(_) = s { DROPEFFECT_LINK } else if d.zip { if pasta_de(&s).is_some() { DROPEFFECT_COPY } else { DROPEFFECT_NONE } } else { efeito(&d.v, &s, t.contains(MK_CONTROL), t.contains(MK_SHIFT)) };
        // Quem arrasta pode nao aceitar: vale o que ele deixar.
        let e = if e == DROPEFFECT_NONE || pode.0 & e.0 != 0 { e } else if matches!(s, Sob::Vao(_)) || pode.0 & DROPEFFECT_COPY.0 != 0 { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
        com(self.j, |n| n.por_sob(if e == DROPEFFECT_NONE { Sob::Nada } else { s.clone() }));
        (s, e)
    }
    fn ajuda(&self) -> Option<IDropTargetHelper> { self.d.borrow().ajuda.clone() }
    fn limpar(&self) { *self.d.borrow_mut() = Dentro::default(); com(self.j, |n| n.por_sob(Sob::Nada)); }
}
impl IDropTarget_Impl for Solto_Impl {
    fn DragEnter(&self, dados: Ref<IDataObject>, t: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let do_zip = acoes::levando_do_zip();
            let v = if do_zip.is_empty() { dados.as_ref().and_then(casco::caminhos_de).unwrap_or_default() } else { do_zip.clone() };
            // Uma janela de escolha so mostra arquivos: nada se move nela.
            let livre = com(self.j, |n| n.escolha.is_none()) == Some(true);
            *self.d.borrow_mut() = Dentro { pastas: livre && do_zip.is_empty() && !v.is_empty() && v.iter().all(|c| Path::new(c).is_dir()), zip: !do_zip.is_empty(), v, dados: dados.cloned().filter(|_| livre), ajuda: CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_ALL).ok() };
            *e = if livre { self.decidir(t, p, *e).1 } else { DROPEFFECT_NONE };
            if let Some(a) = self.ajuda() { let _ = a.DragEnter(self.j.h(), dados.as_ref(), &POINT { x: p.x, y: p.y }, *e); }
        }
        Ok(())
    }
    fn DragOver(&self, t: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe { *e = if self.d.borrow().dados.is_some() { self.decidir(t, p, *e).1 } else { DROPEFFECT_NONE }; if let Some(a) = self.ajuda() { let _ = a.DragOver(&POINT { x: p.x, y: p.y }, *e); } }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> { if let Some(a) = self.ajuda() { unsafe { let _ = a.DragLeave(); } } self.limpar(); Ok(()) }
    fn Drop(&self, dados: Ref<IDataObject>, t: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let (s, fica) = if self.d.borrow().dados.is_some() { self.decidir(t, p, *e) } else { (Sob::Nada, DROPEFFECT_NONE) };
            if let Some(a) = self.ajuda() { let _ = a.Drop(dados.as_ref(), &POINT { x: p.x, y: p.y }, fica); }
            let Dentro { v, zip, .. } = self.d.take();
            self.limpar();
            // Quem arrastou nao tem o que apagar: o mover e todo nosso.
            *e = if fica == DROPEFFECT_MOVE { DROPEFFECT_NONE } else { fica };
            if fica == DROPEFFECT_NONE { return Ok(()); }
            let j = self.j;
            if let Sob::Vao(n) = s { crate::snap::peca::adiar(move || acoes::fixar_em(n, v)); return Ok(()); }
            let Some(onde) = pasta_de(&s).cloned() else { return Ok(()) };
            if zip { crate::snap::peca::adiar(move || acoes::tirar_para(j, v, onde)); return Ok(()); }
            if v.is_empty() { if let Some(d) = dados.as_ref() { let _ = casco::entregar(d, &onde, false); } return Ok(()); }
            // Compactadores soltam copias de passagem e as apagam na volta: ai e preciso terminar antes.
            let passagem = std::env::temp_dir().display().to_string().to_lowercase();
            let espera = v.iter().any(|c| c.to_lowercase().starts_with(&passagem));
            let h = andamento::comecar(if fica == DROPEFFECT_COPY { Obra::Copiar(onde) } else { Obra::Mover(onde) }, v, false);
            if espera { andamento::esperar(h); }
        }
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn move_ou_copia() {
        let v = vec!["C:\\a\\b.txt".to_string()];
        let p = |c: &str| Sob::Pasta(c.into());
        assert_eq!(efeito(&v, &p("C:\\outra"), false, false), DROPEFFECT_MOVE);
        assert_eq!(efeito(&v, &p("C:\\outra"), true, false), DROPEFFECT_COPY);
        assert_eq!(efeito(&v, &p("D:\\outra"), false, false), DROPEFFECT_COPY);
        assert_eq!(efeito(&v, &p("D:\\outra"), false, true), DROPEFFECT_MOVE);
        assert_eq!(efeito(&v, &p("C:\\A\\"), false, false), DROPEFFECT_NONE);
        assert_eq!(efeito(&v, &p("C:\\a"), true, false), DROPEFFECT_COPY);
        assert_eq!(efeito(&v, &Sob::DoLado(0, "C:\\outra".into()), false, false), DROPEFFECT_COPY);
        assert_eq!(efeito(&["C:\\a".into()], &p("C:\\a\\dentro"), true, false), DROPEFFECT_NONE);
        assert_eq!(efeito(&["C:\\a".into()], &p("C:\\ab"), false, false), DROPEFFECT_MOVE);
        assert_eq!(efeito(&["C:\\b.txt".into()], &p("C:\\"), false, false), DROPEFFECT_NONE);
    }
}
