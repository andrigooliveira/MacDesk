#![windows_subsystem = "windows"]
//! MacDesk: a area de trabalho no visual dos apps Mac. Cobre a do Windows, que segue inteira por baixo.
mod ajustar; mod ajustes; mod andamento; mod atualizar; mod aviso; mod instalador; mod instalar; mod bar; mod casa; mod central; mod centro; mod casco; mod com_qual; mod config; mod executar; mod files; mod task; mod tecla; mod grade; mod idioma; mod sistema;
mod sozinho; mod info; mod itens; mod janela; mod menu; mod obra; mod papel; mod json; mod snap; mod solto; mod tela; mod telas; mod tv; mod view;
use casa::{Pedido, Task};
use janela::Pedido as Area;
use snap::app::Pedido as Snap;
use tv::janela::Pedido as Tv;
use std::sync::atomic::Ordering::SeqCst;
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
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    // Aberto de novo depois de uma queda.
    if a.first().is_some_and(|s| s == "--voltar") && a.len() > 1 { casa::esperar_sair(&a[1]); a.drain(..2); }
    idioma::ligar();
    let teste = || { ajustes::TESTE.store(true, SeqCst); tv::telas::TESTE.store(true, SeqCst); };
    /// O que se pode pedir ao MacTV: um cenario, pelo numero, ou uma das janelas.
    fn da_tv(a: &[&str]) -> Option<Tv> { match a { ["--tv"] => Some(Tv::Mostrar), ["--cenario", n] => n.parse().ok().map(Tv::Ir), ["--cenarios"] => Some(Tv::Cenarios), ["--widget"] => Some(Tv::Widget), _ => None } }
    match a.iter().map(|s| s.as_str()).collect::<Vec<_>>()[..] {
        // Baixado como MacDesk-Instalador.exe, ele se apresenta como instalador.
        [] if std::env::current_exe().is_ok_and(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("instalador"))) => instalador::abrir(false),
        ["--remover"] => instalador::abrir(true),
        // O que o instalador pede ao programa ja no lugar dele.
        ["--estrear"] => instalar::estrear(),
        ["--esquecer"] => instalar::esquecer(),
        ["--foto-instalador", destino] => instalador::fotos(destino),
        [] | ["--ligar"] => casa::abrir(Pedido::Area(Area::Ligar), None),
        // Junto com o Windows: so o que a pessoa deixou ligado.
        ["--iniciar"] => casa::abrir(Pedido::Tudo, None),
        // No lugar do Explorer, aberto pelo proprio Windows.
        ["--no-lugar"] => { casa::NO_LUGAR.store(true, SeqCst); casa::abrir(Pedido::Tudo, None); }
        // Com o programa ja aberto: fecha ou reabre o Explorer.
        ["--sem-explorer"] => casa::abrir(Pedido::Explorer(false), None),
        ["--com-explorer"] => casa::abrir(Pedido::Explorer(true), None),
        ["--desligar"] => casa::abrir(Pedido::Area(Area::Desligar), None),
        // Fecha tudo, sem mudar o que a pessoa deixou ligado.
        ["--sair"] => casa::abrir(Pedido::Sair, None),
        ["--teste", "--sair"] => { teste(); casa::abrir(Pedido::Sair, None) }
        // So com o MacDesk ja ligado.
        ["--executar"] => casa::abrir(Pedido::Area(Area::Executar), None),
        // Ajustes a parte e uma pasta no lugar da area de trabalho, em janelas do tamanho pedido.
        ["--teste", "--desligar"] => { teste(); casa::abrir(Pedido::Area(Area::Desligar), None) }
        ["--task"] => casa::abrir(Pedido::Task(Task::Mostrar), None),
        // O MacTask reaberto como administrador: so ele, em um processo a parte, porque o resto nao deve ter esse poder.
        ["--trocar", p] => { let _ = task::janela::abrir(false, false, p.parse().ok(), true, false); }
        ["--teste", "--task", ref resto @ ..] => { teste(); casa::abrir(Pedido::Task(match resto { ["fora"] => Task::Fora, ["fundo"] => Task::Fundo, _ => Task::Mostrar }), None) }
        ["--snap"] => casa::abrir(Pedido::Snap(Snap::Mostrar), None),
        // O Win+Shift+S. Ponha o que puser depois, nada mais e lido: o endereco pode vir de qualquer pagina.
        ["--recorte", ..] => casa::abrir(Pedido::Snap(Snap::Recorte), None),
        ["--teste", "--snap", ref resto @ ..] => { teste(); casa::abrir(Pedido::Snap(match resto { ["ajustes"] => Snap::Ajustes, ["recorte"] => Snap::Recorte, ["inicial"] => Snap::Mostrar, _ => Snap::Fundo }), None) }
        ["--foto-ajustes", destino, k, ref apps @ ..] => { teste(); unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } if let Err(e) = central::fotos(destino, apps, k.parse().unwrap_or(1.0)) { println!("{e:?}"); } }
        ["--teste", "--ajustes", ref app @ ..] => { teste(); casa::abrir(Pedido::Ajustes(app.first().and_then(|a| a.parse().ok()).unwrap_or(0), None), None) }
        ["--foto-snap", destino, tema, k] => { teste(); snap::fotos(destino, tema == "claro", k.parse().unwrap_or(1.0)); }
        ["--foto-files", destino, tema, k] => { teste(); if let Err(e) = files::fotos(destino, tema == "claro", k.parse().unwrap_or(1.0)) { println!("{e:?}"); } }
        ["--foto-bar", destino, tema, k] => { teste(); if let Err(e) = bar::fotos(destino, tema == "claro", k.parse().unwrap_or(1.0)) { println!("{e:?}"); } }
        ["--foto-aviso", destino, tema, k] => { teste(); if let Err(e) = aviso::fotos(destino, tema == "claro", k.parse().unwrap_or(1.0)) { println!("{e:?}"); } }
        // So espera o programa terminar para devolver a barra do Windows.
        ["--soltar-vigia", ref resto @ ..] => bar::original::soltar_vigia(resto),
        ["--vigia", n, ref resto @ ..] => { if *resto == ["teste"] { teste(); } bar::original::vigiar(n); }
        ["--teste", "--bar"] => { teste(); casa::bar(); }
        ["--files"] | ["--pasta"] => casa::pasta(""),
        ["--pasta", c] => casa::pasta(c),
        ["--teste", "--files", ref resto @ ..] => { teste(); casa::pasta(resto.first().unwrap_or(&"")); }
        // Troca de verdade as janelas do Explorer ou de um programa, mas so as deste nome.
        ["--teste", "--files-troca", so] => { teste(); let _ = files::ENSAIO.set(so.into()); casa::pasta(""); }
        ["--ver"] => casa::ver(""),
        ["--ver", c] => casa::ver(c),
        ["--teste", "--ver", c] => { teste(); casa::FORA.store(true, SeqCst); casa::ver(c); }
        ["--foto-view", destino, tema, c, ref casos @ ..] => { let _ = view::janela::fotos(destino, tema == "claro", c, casos); }
        // O MacTV de ensaio: as trocas sao so de faz de conta.
        ["--teste", ref resto @ ..] if da_tv(resto).is_some() => { teste(); if let Some(p) = da_tv(resto) { casa::abrir(Pedido::Tv(p), None); } }
        ["--teste", pasta, ref resto @ ..] => { teste(); casa::abrir(Pedido::Tudo, Some((pasta.into(), telas(resto)))) }
        // So olha: nenhuma tela muda e nada e guardado.
        ["--telas"] => println!("{}som={:?}\nsaidas={:?}", tv::telas::relatorio(&tv::ajustes::Ajustes::abrir()), tv::som::atual(), tv::som::saidas()),
        ["--foto-task", pasta, tema, ref paginas @ ..] => { let _ = task::janela::foto(pasta, tema == "claro", paginas); }
        ["--foto-tv", pasta] => { let _ = tv::janela::fotos(pasta); }
        // A janela de Propriedades destes arquivos, em uma imagem.
        ["--foto-info", destino, modo, ref c @ ..] => { let _ = info::foto(destino, &c.iter().map(|c| c.to_string()).collect::<Vec<_>>(), modo.contains('c'), modo.contains('a')); }
        ["--foto", pasta, destino, ref resto @ ..] => { teste(); let _ = janela::fotos(pasta, destino, telas(resto)); }
        ref resto => if let Some(p) = da_tv(resto) { casa::abrir(Pedido::Tv(p), None); },
    }
}
