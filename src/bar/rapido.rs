//! O nosso Win+X: as ferramentas do sistema num menu.
use crate::idioma::tr;
use super::desenhos;
use crate::janela::Fazer;
use crate::menu::{Filhos, Item, item, pai, risco};
use crate::snap::peca;
use std::rc::Rc;

const DE: [(&str, &str, &str); 12] = [
    ("gear", "Configurações", "ms-settings:"), ("apps", "Aplicativos instalados", "ms-settings:appsfeatures"), ("battery", "Energia", "ms-settings:powersleep"), ("info", "Este computador", "ms-settings:about"), ("", "", ""),
    ("plate", "Gerenciador de Dispositivos", "devmgmt.msc"), ("layers", "Gerenciamento de Disco", "diskmgmt.msc"), ("clock", "Visualizador de Eventos", "eventvwr.msc"), ("tag", "Serviços", "services.msc"), ("", "", ""),
    ("terminal", "Terminal", "wt.exe"), ("lock", "Terminal como administrador", "\0wt.exe"),
];
const FORA: usize = 100;
fn itens() -> Vec<Item> {
    let l = |d: &str, t: &str, n| item(desenhos::de(d), t, false, Fazer::Escolha(n));
    let mut v: Vec<Item> = DE.iter().enumerate().map(|(n, (d, t, _))| if t.is_empty() { risco() } else { l(d, tr(*t), n) }).collect();
    let sair: Filhos = Rc::new(move || vec![l("lock", tr("Bloquear Tela"), FORA), l("moon", tr("Repouso"), FORA + 1), risco(), l("restart", tr("Reiniciar…"), FORA + 2), l("power", tr("Desligar…"), FORA + 3), risco(), l("signout", tr("Finalizar Sessão…"), FORA + 4)]);
    v.extend([risco(), Item { ponta: "Win+E".into(), ..l("folder", "MacFiles", 50) }, l("tasks", "MacTask", 51), Item { ponta: "Win+S".into(), ..l("search", tr("Buscar"), 52) }, Item { ponta: "Win+R".into(), ..l("run", tr("Executar…"), 53) }, risco(), Item { ponta: "Win+D".into(), ..l("desktop", tr("Mostrar a área de trabalho"), 54) }, pai(desenhos::de("power"), tr("Desligar ou sair"), sair)]);
    v
}
pub fn abrir() {
    super::iniciar::fechar(); super::painel::fechar();
    peca::adiar(|| match peca::menu(itens()) {
        Some(50) => crate::casa::pedir_pasta(""), Some(51) => crate::casa::pedir_task(), Some(52) => super::iniciar::alternar(false), Some(53) => { crate::casa::pedir_executar(); } Some(54) => super::atalhos::area(),
        Some(n) if n >= FORA => super::topo::energia(n - FORA),
        Some(n) => if let Some((_, _, c)) = DE.get(n) { match c.strip_prefix('\0') { Some(c) => como_administrador(c), None => crate::casco::abrir(c) } },
        None => {}
    });
}
/// Quem pergunta se pode e o proprio Windows.
fn como_administrador(c: &'static str) {
    use windows::{Win32::UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL}, core::{PCWSTR, w}};
    crate::casco::em_outra_linha(move || unsafe { 
        let l = crate::ajustes::largo(c);
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpVerb: w!("runas"), lpFile: PCWSTR(l.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
        if let Err(e) = ShellExecuteExW(&mut i) { crate::casco::avisar_falha(c, &e); }
    });
}
pub fn fotos(destino: &str, tom: &str) -> windows::core::Result<()> { crate::menu::foto(&format!("{destino}\\rapido-{tom}.bmp"), &crate::tela::Tela::nova(true)?, &itens(), tom == "claro") }

#[cfg(test)]
mod testes { #[test] fn todos_tem_desenho() { let v = super::itens(); assert!(v.iter().all(|i| i.texto.is_empty() || !i.icone.is_empty()), "{:?}", v.iter().filter(|i| i.icone.is_empty()).map(|i| i.texto.clone()).collect::<Vec<_>>()); } }
