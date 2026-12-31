#![windows_subsystem = "windows"]
//! MacDesk: a area de trabalho no visual dos apps Mac. Cobre a do Windows, que segue inteira por baixo.
mod ajustar; mod ajustes; mod andamento; mod casco; mod executar; mod tecla; mod grade; mod info; mod itens; mod janela; mod menu; mod obra; mod papel; mod solto; mod tela; mod telas;
use janela::Pedido;
use windows::Win32::Foundation::RECT;

/// "x,y,largura,altura", um por monitor de faz de conta.
fn telas(v: &[&str]) -> Vec<RECT> {
    v.iter().filter_map(|t| { let n: Vec<i32> = t.split(',').filter_map(|n| n.parse().ok()).collect(); if let [x, y, w, h] = n[..] { Some(RECT { left: x, top: y, right: x + w, bottom: y + h }) } else { None } }).collect()
}

fn main() {
    unsafe {
        // Nenhuma biblioteca e procurada na pasta de onde o app foi aberto.
        let _ = windows::Win32::System::LibraryLoader::SetDllDirectoryW(windows::core::w!(""));
        let _ = windows::Win32::System::Ole::OleInitialize(None);
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let _ = match a.iter().map(|s| s.as_str()).collect::<Vec<_>>()[..] {
        [] | ["--ligar"] => janela::abrir(Pedido::Ligar, None),
        // Junto com o Windows: so se a pessoa deixou ligada.
        ["--iniciar"] => janela::abrir(Pedido::Iniciar, None),
        ["--desligar"] => janela::abrir(Pedido::Desligar, None),
        // So com o MacDesk ja ligado.
        ["--executar"] => janela::abrir(Pedido::Executar, None),
        // Ajustes a parte e uma pasta no lugar da area de trabalho, em janelas do tamanho pedido.
        ["--teste", "--desligar"] => { ajustes::TESTE.store(true, std::sync::atomic::Ordering::SeqCst); janela::abrir(Pedido::Desligar, None) }
        ["--teste", pasta, ref resto @ ..] => { ajustes::TESTE.store(true, std::sync::atomic::Ordering::SeqCst); janela::abrir(Pedido::Iniciar, Some((pasta.into(), telas(resto)))) }
        // A janela de Propriedades destes arquivos, em uma imagem.
        ["--foto-info", destino, modo, ref c @ ..] => { let _ = info::foto(destino, &c.iter().map(|c| c.to_string()).collect::<Vec<_>>(), modo.contains('c'), modo.contains('a')); Ok(()) }
        ["--foto", pasta, destino, ref resto @ ..] => { ajustes::TESTE.store(true, std::sync::atomic::Ordering::SeqCst); janela::fotos(pasta, destino, telas(resto)) }
        _ => Ok(()),
    };
}
