//! Rola a pagina sozinho e junta tudo em uma imagem alta. Mexer no mouse ou apertar Esc encerra com o que ja tem.
use super::emenda::Emenda;
use super::imagem::Imagem;
use super::tomada::{Monitor, alt, larg, mouse, pegar};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::Duration;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

const MAXIMO: usize = 30000;
#[derive(Default)]
pub struct Rolagem { pub parar: AtomicBool, pub altura: AtomicUsize, pub acabou: AtomicBool }
fn girar(n: i32) { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { mouseData: (-120 * n) as u32, dwFlags: MOUSEEVENTF_WHEEL, ..Default::default() } } }; unsafe { SendInput(&[i], size_of::<INPUT>() as i32); } }

pub fn rodar(r: RECT, m: Monitor, s: &Rolagem) -> Option<Imagem> {
    let (w, h, x, y) = (larg(r) as usize, alt(r) as usize, (r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let dormir = |ms| std::thread::sleep(Duration::from_millis(ms));
    let casa = mouse();
    unsafe { let _ = SetCursorPos(x, y); }
    // O veu sai da tela e o que reage ao mouse assenta.
    dormir(250);
    let mut e = Emenda::nova(w, h);
    let mut agora = pegar(r, false)?.p;
    e.por(&agora, 0);
    let (mut parado, mut giros, mut falhas, mut cada) = (0, 1i32, 0, 0.0f64);
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32); }
    while !s.parar.load(SeqCst) && parado < 2 && e.altura < MAXIMO {
        girar(giros);
        // Espera a rolagem suave parar: dois quadros iguais seguidos.
        dormir(70);
        agora = pegar(r, false)?.p;
        for _ in 0..24 { dormir(35); let n = pegar(r, false)?.p; let igual = n == agora; agora = n; if igual { break; } }
        let p = mouse();
        if unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } as u16 & 0x8001 != 0 || ((p.x - x).abs() + (p.y - y).abs()) as f32 > 12.0 * m.k { s.parar.store(true, SeqCst); }
        let antes = e.altura;
        if e.por(&agora, if cada > 0.0 { (cada * giros as f64 * 1.5) as usize + 8 } else { 0 }) {
            parado = 0;
            // Mais rapido quando cada giro anda pouco, sempre com folga para encaixar.
            cada = (e.altura as f64 - antes as f64) / giros as f64;
            if antes > h && cada > 0.0 { giros = ((h as f64 * 0.55 / cada) as i32).clamp(1, 10); }
            s.altura.store(e.altura, SeqCst);
        } else { parado += 1; if parado == 2 && giros > 1 && falhas < 2 { (parado, giros) = (0, 1); falhas += 1; } }
    }
    let p = mouse();
    if (p.x - x).abs() + (p.y - y).abs() < 4 { unsafe { let _ = SetCursorPos(casa.x, casa.y); } }
    let (altura, p) = e.terminar();
    Some(Imagem { w: w as u32, h: altura as u32, alfa: false, p })
}
