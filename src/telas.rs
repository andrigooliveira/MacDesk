//! Os ajustes de cada monitor. Toda mudanca comeca provisoria: so fica gravada quando a pessoa confirma.
use crate::ajustes::{de_largo, largo};
use crate::idioma::tr;
use std::mem::size_of;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::core::PCWSTR;

type Rotas = (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>);
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Muda { Modo(u32, u32), Hz(u32), Giro(u32), Escala(i32), Principal }
#[derive(Clone, Debug)]
pub struct Ajuste { pub aparelho: String, pub muda: Muda }
#[derive(Clone, Debug)]
pub struct Tela { pub aparelho: String, pub nome: String, pub x: i32, pub y: i32, pub w: u32, pub h: u32, pub hz: u32, pub giro: u32, pub principal: bool, pub modos: Vec<(u32, u32, u32)>, pub escala: i32, pub escalas: Vec<(i32, u32)> }
impl Tela {
    /// As maiores primeiro.
    pub fn resolucoes(&self) -> Vec<(u32, u32)> { let mut v: Vec<_> = self.modos.iter().map(|m| (m.0, m.1)).filter(|m| m.0.min(m.1) >= 600).collect(); v.sort_by_key(|m| std::cmp::Reverse((m.0 * m.1, m.0))); v.dedup(); v }
    pub fn frequencias(&self) -> Vec<u32> { let mut v: Vec<_> = self.modos.iter().filter(|m| (m.0, m.1) == (self.w, self.h)).map(|m| m.2).collect(); v.sort_by_key(|h| std::cmp::Reverse(*h)); v.dedup(); v }
}
/// Para desfazer.
pub struct Antes { rotas: Rotas, escala: Option<(LUID, u32, i32)> }

fn consultar() -> Option<Rotas> {
    unsafe {
        // As telas podem mudar entre uma pergunta e outra.
        for _ in 0..5 {
            let (mut n, mut m) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m) != ERROR_SUCCESS { return None; }
            let (mut p, mut s) = (vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize]);
            let r = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, p.as_mut_ptr(), &mut m, s.as_mut_ptr(), None);
            if r == ERROR_INSUFFICIENT_BUFFER { continue; }
            p.truncate(n as usize);
            s.truncate(m as usize);
            return (r == ERROR_SUCCESS).then_some((p, s));
        }
        None
    }
}
fn cabeca<T>(tipo: DISPLAYCONFIG_DEVICE_INFO_TYPE, placa: LUID, id: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER { DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: tipo, size: size_of::<T>() as u32, adapterId: placa, id } }
fn aparelho_de(r: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut n = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
    n.header = cabeca::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, r.sourceInfo.adapterId, r.sourceInfo.id);
    if unsafe { DisplayConfigGetDeviceInfo(&mut n.header) } != 0 { return String::new(); }
    de_largo(&n.viewGdiDeviceName)
}
fn nome_de(r: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut n = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    n.header = cabeca::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, r.targetInfo.adapterId, r.targetInfo.id);
    let t = if unsafe { DisplayConfigGetDeviceInfo(&mut n.header) } == 0 { de_largo(&n.monitorFriendlyDeviceName) } else { String::new() };
    if t.is_empty() { tr("Monitor").into() } else { t }
}

// A escala nao tem funcao publica: estes dois pedidos sao os que a propria pagina de Configuracoes faz.
#[repr(C)]
struct LerEscala { header: DISPLAYCONFIG_DEVICE_INFO_HEADER, min: i32, atual: i32, max: i32 }
#[repr(C)]
struct PorEscala { header: DISPLAYCONFIG_DEVICE_INFO_HEADER, atual: i32 }
const ESCALAS: [u32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];
/// Os passos contam a partir da recomendada, que e o zero.
fn passos(min: i32, max: i32) -> Vec<(i32, u32)> { (min..=max).filter_map(|p| Some((p, *ESCALAS.get(usize::try_from(p - min).ok()?)?))).collect() }
fn ler_escala(placa: LUID, id: u32) -> Option<(i32, i32, i32)> {
    let mut e = LerEscala { header: cabeca::<LerEscala>(DISPLAYCONFIG_DEVICE_INFO_TYPE(-3), placa, id), min: 0, atual: 0, max: 0 };
    (unsafe { DisplayConfigGetDeviceInfo(&mut e.header) } == 0 && e.min <= 0 && e.max >= 0).then_some((e.min, e.atual.clamp(e.min, e.max), e.max))
}
fn por_escala(placa: LUID, id: u32, passo: i32) -> bool {
    let e = PorEscala { header: cabeca::<PorEscala>(DISPLAYCONFIG_DEVICE_INFO_TYPE(-4), placa, id), atual: passo };
    unsafe { DisplayConfigSetDeviceInfo(&e.header) == 0 }
}

fn modo_atual(aparelho: &[u16]) -> Option<DEVMODEW> {
    let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(PCWSTR(aparelho.as_ptr()), ENUM_CURRENT_SETTINGS, &mut m) }.as_bool().then_some(m)
}
fn giro(m: &DEVMODEW) -> u32 { unsafe { m.Anonymous1.Anonymous2.dmDisplayOrientation.0 } }
pub fn telas() -> Vec<Tela> {
    let Some((rotas, _)) = consultar() else { return vec![] };
    let mut v: Vec<Tela> = rotas.iter().filter_map(|r| {
        let aparelho = aparelho_de(r);
        let l = largo(&aparelho);
        let m = modo_atual(&l)?;
        let mut modos = vec![];
        let mut n = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        for i in 0.. { if !unsafe { EnumDisplaySettingsW(PCWSTR(l.as_ptr()), ENUM_DISPLAY_SETTINGS_MODE(i), &mut n) }.as_bool() { break; } if n.dmBitsPerPel == m.dmBitsPerPel { modos.push((n.dmPelsWidth, n.dmPelsHeight, n.dmDisplayFrequency)); } }
        let (min, atual, max) = ler_escala(r.sourceInfo.adapterId, r.sourceInfo.id).unwrap_or_default();
        let p = unsafe { m.Anonymous1.Anonymous2.dmPosition };
        Some(Tela { nome: nome_de(r), aparelho, x: p.x, y: p.y, w: m.dmPelsWidth, h: m.dmPelsHeight, hz: m.dmDisplayFrequency, giro: giro(&m), principal: p.x == 0 && p.y == 0, modos, escala: atual, escalas: if min == max { vec![] } else { passos(min, max) } })
    }).collect();
    v.sort_by_key(|t| !t.principal);
    v
}

/// O modo pedido, com a frequencia mais alta que ele aceita quando a atual nao serve.
fn escolher_hz(modos: &[(u32, u32, u32)], w: u32, h: u32, hz: u32) -> Option<u32> { let v: Vec<u32> = modos.iter().filter(|m| (m.0, m.1) == (w, h)).map(|m| m.2).collect(); v.iter().find(|f| **f == hz).or(v.iter().max()).copied() }
fn aplicar(r: &Rotas, como: SET_DISPLAY_CONFIG_FLAGS) -> bool { unsafe { SetDisplayConfig(Some(&r.0), Some(&r.1), SDC_USE_SUPPLIED_DISPLAY_CONFIG | como) == 0 } }
/// Todas andam juntas ate esta ficar na origem.
fn com_principal(r: &mut Rotas, aparelho: &str) -> bool {
    let Some(alvo) = r.0.iter().find(|p| aparelho_de(p) == aparelho).map(|p| (p.sourceInfo.adapterId, p.sourceInfo.id)) else { return false };
    let eh = |m: &DISPLAYCONFIG_MODE_INFO| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE;
    let Some(o) = r.1.iter().find(|m| eh(m) && (m.adapterId, m.id) == alvo).map(|m| unsafe { m.Anonymous.sourceMode.position }) else { return false };
    for m in r.1.iter_mut().filter(|m| eh(m)) { unsafe { m.Anonymous.sourceMode.position.x -= o.x; m.Anonymous.sourceMode.position.y -= o.y; } }
    true
}
/// Muda por enquanto, sem gravar. `so_ver`: apenas pergunta ao Windows se daria.
pub fn mudar(a: &Ajuste, so_ver: bool) -> Option<Antes> {
    let rotas = consultar()?;
    let r = *rotas.0.iter().find(|r| aparelho_de(r) == a.aparelho)?;
    let mut antes = Antes { rotas, escala: None };
    let l = largo(&a.aparelho);
    let t = telas().into_iter().find(|t| t.aparelho == a.aparelho)?;
    let mut m = modo_atual(&l)?;
    match a.muda {
        Muda::Escala(p) => {
            let (placa, id) = (r.sourceInfo.adapterId, r.sourceInfo.id);
            let (min, atual, max) = ler_escala(placa, id)?;
            if !(min..=max).contains(&p) { return None; }
            antes.escala = Some((placa, id, atual));
            return (so_ver || por_escala(placa, id, p)).then_some(antes);
        }
        Muda::Principal => {
            let mut novas = antes.rotas.clone();
            return (com_principal(&mut novas, &a.aparelho) && aplicar(&novas, if so_ver { SDC_VALIDATE } else { SDC_APPLY | SDC_ALLOW_CHANGES })).then_some(antes);
        }
        Muda::Modo(w, h) => { (m.dmPelsWidth, m.dmPelsHeight) = (w, h); m.dmDisplayFrequency = escolher_hz(&t.modos, w, h, t.hz)?; m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY; }
        Muda::Hz(hz) => { m.dmDisplayFrequency = hz; m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY; }
        Muda::Giro(g) => {
            if (g ^ giro(&m)) & 1 == 1 { (m.dmPelsWidth, m.dmPelsHeight) = (m.dmPelsHeight, m.dmPelsWidth); }
            m.Anonymous1.Anonymous2.dmDisplayOrientation = DEVMODE_DISPLAY_ORIENTATION(g);
            m.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYORIENTATION;
        }
    }
    let mudou = |como| unsafe { ChangeDisplaySettingsExW(PCWSTR(l.as_ptr()), Some(&m), None, como, None) == DISP_CHANGE_SUCCESSFUL };
    (mudou(CDS_TEST) && (so_ver || mudou(CDS_TYPE(0)))).then_some(antes)
}
pub type Caixa = (i32, i32, i32, i32);
fn encosta(a: Caixa, b: Caixa) -> bool {
    let (x, y) = ((a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0), (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1));
    (x == 0 && y > 0) || (y == 0 && x > 0)
}
fn sobrepoe(a: Caixa, b: Caixa) -> bool { a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3 }
/// A principal vai para 0,0 e as outras encostam: o Windows nao aceita buraco entre telas.
pub fn juntar(mut v: Vec<Caixa>, principal: usize) -> Vec<Caixa> {
    if v.is_empty() { return v; }
    let (x, y, ..) = v[principal];
    for c in &mut v { c.0 -= x; c.1 -= y; }
    let mut postas = vec![principal];
    while postas.len() < v.len() {
        let longe = |a: Caixa, b: Caixa| ((b.0 - a.0 - a.2).max(a.0 - b.0 - b.2).max(0), (b.1 - a.1 - a.3).max(a.1 - b.1 - b.3).max(0));
        let Some((i, p)) = (0..v.len()).filter(|i| !postas.contains(i)).flat_map(|i| postas.iter().map(move |p| (i, *p))).min_by_key(|(i, p)| { let d = longe(v[*i], v[*p]); (!encosta(v[*i], v[*p]), d.0 + d.1) }) else { break };
        let (mut c, b) = (v[i], v[p]);
        if !postas.iter().any(|q| encosta(c, v[*q])) {
            let d = longe(c, b);
            if d.0 >= d.1 { c.0 = if c.0 + c.2 / 2 < b.0 + b.2 / 2 { b.0 - c.2 } else { b.0 + b.2 }; c.1 = c.1.clamp(b.1 - c.3 + 100, b.1 + b.3 - 100); }
            else { c.1 = if c.1 + c.3 / 2 < b.1 + b.3 / 2 { b.1 - c.3 } else { b.1 + b.3 }; c.0 = c.0.clamp(b.0 - c.2 + 100, b.0 + b.2 - 100); }
        }
        // Sem lugar ali: vai para a direita de todas.
        if postas.iter().any(|q| sobrepoe(c, v[*q])) { c.0 = postas.iter().map(|q| v[*q].0 + v[*q].2).max().unwrap_or(0); c.1 = 0; }
        v[i] = c;
        postas.push(i);
    }
    v
}
/// Encosta a caixa solta na vizinha mais perto, alinhando as bordas quando falta pouco, e junta as que ficaram para tras.
pub fn encaixar(v: &[Caixa], n: usize, solta: (i32, i32), principal: usize) -> Vec<Caixa> {
    let mut v = v.to_vec();
    if n >= v.len() { return v; }
    let (x, y, w, h) = (solta.0, solta.1, v[n].2, v[n].3);
    // Pelo menos um pedaco de borda em comum, para o mouse poder passar.
    let correr = |p: i32, t: i32, q: i32, l: i32| [q, q + l - t, q + (l - t) / 2].into_iter().find(|a| (a - p).abs() < 160).unwrap_or(p).clamp(q - t + 100, q + l - 100);
    let outras: Vec<Caixa> = v.iter().enumerate().filter(|(i, _)| *i != n).map(|(_, c)| *c).collect();
    let melhor = outras.iter().flat_map(|b| [(b.0 - w, correr(y, h, b.1, b.3)), (b.0 + b.2, correr(y, h, b.1, b.3)), (correr(x, w, b.0, b.2), b.1 - h), (correr(x, w, b.0, b.2), b.1 + b.3)])
        .filter(|p| !outras.iter().any(|b| sobrepoe((p.0, p.1, w, h), *b)))
        .min_by_key(|p| (p.0 - x).pow(2) as i64 + (p.1 - y).pow(2) as i64);
    if let Some(p) = melhor { (v[n].0, v[n].1) = p; }
    juntar(v, principal)
}
/// Todas nos lugares novos, sem gravar.
pub fn arrumar(lugares: &[(String, i32, i32)], so_ver: bool) -> Option<Antes> {
    let rotas = consultar()?;
    let mut novas = rotas.clone();
    for p in &rotas.0 {
        let (nome, alvo) = (aparelho_de(p), (p.sourceInfo.adapterId, p.sourceInfo.id));
        let l = lugares.iter().find(|l| l.0 == nome)?;
        for m in novas.1.iter_mut().filter(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE && (m.adapterId, m.id) == alvo) { m.Anonymous.sourceMode.position = POINTL { x: l.1, y: l.2 }; }
    }
    aplicar(&novas, if so_ver { SDC_VALIDATE } else { SDC_APPLY | SDC_ALLOW_CHANGES }).then_some(Antes { rotas, escala: None })
}
pub fn voltar(a: &Antes) -> bool {
    if let Some((placa, id, passo)) = a.escala { return por_escala(placa, id, passo); }
    aplicar(&a.rotas, SDC_APPLY | SDC_ALLOW_CHANGES)
}
/// O arranjo de agora passa a valer tambem depois de reiniciar.
pub fn firmar() -> bool { consultar().is_some_and(|r| aplicar(&r, SDC_APPLY | SDC_SAVE_TO_DATABASE | SDC_ALLOW_CHANGES)) }

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn escalas_e_modos() {
        assert_eq!(passos(-2, 1), [(-2, 100), (-1, 125), (0, 150), (1, 175)]);
        let modos = [(1920, 1080, 60), (1920, 1080, 144), (1280, 720, 60)];
        assert_eq!(escolher_hz(&modos, 1920, 1080, 60), Some(60));
        assert_eq!(escolher_hz(&modos, 1920, 1080, 75), Some(144));
        assert_eq!(escolher_hz(&modos, 640, 480, 60), None);
    }
    #[test] fn arrastar_um_monitor() {
        let v = [(0, 0, 2560, 1440), (2560, -500, 1080, 2560)];
        // Solto perto de onde estava, com as bordas de cima quase juntas: alinha.
        assert_eq!(encaixar(&v, 1, (2600, 40), 0), [(0, 0, 2560, 1440), (2560, 0, 1080, 2560)]);
        // Para a esquerda.
        assert_eq!(encaixar(&v, 1, (-1500, -600), 0)[1], (-1080, -560, 1080, 2560));
        // O principal continua em 0,0 quando e ele que anda.
        let r = encaixar(&v, 0, (3800, 0), 0);
        assert_eq!((r[0], r[1].0), ((0, 0, 2560, 1440), -1080));
        // Tirar o do meio nao deixa buraco.
        let r = encaixar(&[(0, 0, 100, 100), (100, 0, 100, 100), (200, 0, 100, 100)].map(|c| (c.0 * 20, c.1, c.2 * 20, c.3 * 20)), 1, (6100, 0), 0);
        assert!(r.iter().enumerate().all(|(i, a)| r.iter().enumerate().any(|(j, b)| i != j && encosta(*a, *b)) && !r.iter().enumerate().any(|(j, b)| i != j && sobrepoe(*a, *b))), "{r:?}");
    }
    #[test] fn o_windows_aceitaria_outro_lugar() {
        let t = telas();
        if t.len() < 2 { return; }
        let v: Vec<Caixa> = t.iter().map(|t| (t.x, t.y, t.w as i32, t.h as i32)).collect();
        for p in [(v[1].0, v[1].1), (-9000, 0)] { let n = encaixar(&v, 1, p, 0); assert!(arrumar(&t.iter().zip(&n).map(|(t, c)| (t.aparelho.clone(), c.0, c.1)).collect::<Vec<_>>(), true).is_some(), "{n:?}"); }
    }
    /// So pergunta: nenhuma tela muda.
    #[test] fn o_windows_aceitaria() {
        for t in telas() {
            assert!(t.modos.contains(&(t.w, t.h, t.hz)), "{t:?}");
            let ve = |muda| mudar(&Ajuste { aparelho: t.aparelho.clone(), muda }, true).is_some();
            assert!(ve(Muda::Modo(t.w, t.h)) && ve(Muda::Hz(t.hz)) && ve(Muda::Giro(t.giro)) && ve(Muda::Principal), "{}", t.nome);
            assert!(t.escalas.is_empty() || (ve(Muda::Escala(t.escala)) && t.escalas.iter().any(|e| e.0 == t.escala)));
            println!("{} {}x{} {} Hz, giro {}, escala {:?} de {:?}, principal {}; {:?}; {:?}", t.nome, t.w, t.h, t.hz, t.giro, t.escalas.iter().find(|e| e.0 == t.escala), t.escalas, t.principal, t.resolucoes(), t.frequencias());
        }
    }
}
