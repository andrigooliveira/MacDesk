//! As telas ligadas ao PC e a troca entre elas, pela mesma funcao que as Configuracoes do Windows usam.
use crate::idioma::{tr, trf};
use crate::ajustes::de_largo;
use crate::tv::ajustes::{Ajustes, Cenario};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;

/// Nos testes nada e aplicado: so se pergunta ao Windows.
pub static TESTE: AtomicBool = AtomicBool::new(false);

/// Um monitor conectado, ligado ou nao.
#[derive(Clone, PartialEq, Debug)]
pub struct Tela { pub nome: String, pub caminho: String, pub ativa: bool, placa: LUID, id: u32 }
/// Como um monitor estava: posicao, giro, resolucao e taxa.
#[derive(Clone)]
pub struct Registro { pub caminho: String, rota: DISPLAYCONFIG_PATH_INFO, imagem: DISPLAYCONFIG_MODE_INFO, sinal: DISPLAYCONFIG_MODE_INFO }

const SEM_MODO: u32 = 0xFFFF_FFFF;
const LIGADA: u32 = 1;
type Rotas = (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>);

fn consultar(quais: QUERY_DISPLAY_CONFIG_FLAGS) -> Result<Rotas, String> {
    unsafe {
        // As telas podem mudar entre uma pergunta e outra.
        for _ in 0..5 {
            let (mut n, mut m) = (0, 0);
            let r = GetDisplayConfigBufferSizes(quais, &mut n, &mut m);
            if r != ERROR_SUCCESS { return Err(erro(r.0 as i32)); }
            let (mut p, mut s) = (vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize]);
            let r = QueryDisplayConfig(quais, &mut n, p.as_mut_ptr(), &mut m, s.as_mut_ptr(), None);
            if r == ERROR_INSUFFICIENT_BUFFER { continue; }
            if r != ERROR_SUCCESS { return Err(erro(r.0 as i32)); }
            p.truncate(n as usize); s.truncate(m as usize);
            return Ok((p, s));
        }
        Err(tr("As telas não param de mudar").into())
    }
}
fn erro(n: i32) -> String { windows::core::Error::from(WIN32_ERROR(n as u32).to_hresult()).message() }

fn nome_de(placa: LUID, id: u32) -> Option<(String, String)> {
    let mut n = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    n.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32, adapterId: placa, id };
    if unsafe { DisplayConfigGetDeviceInfo(&mut n.header) } != 0 { return None; }
    let caminho = de_largo(&n.monitorDevicePath);
    if caminho.is_empty() { return None; }
    let nome = de_largo(&n.monitorFriendlyDeviceName);
    Some((if nome.is_empty() { "Monitor".into() } else { nome }, caminho))
}

fn das_rotas(rotas: &[DISPLAYCONFIG_PATH_INFO]) -> Vec<Tela> {
    let mut v: Vec<Tela> = vec![];
    for r in rotas.iter().filter(|r| r.targetInfo.targetAvailable.as_bool()) {
        let t = &r.targetInfo;
        let ligada = r.flags & LIGADA != 0;
        if let Some(e) = v.iter_mut().find(|e| e.placa == t.adapterId && e.id == t.id) { e.ativa |= ligada; continue; }
        if let Some((nome, caminho)) = nome_de(t.adapterId, t.id) { v.push(Tela { nome, caminho, ativa: ligada, placa: t.adapterId, id: t.id }); }
    }
    v
}
pub fn telas() -> Result<Vec<Tela>, String> { Ok(das_rotas(&consultar(QDC_ALL_PATHS)?.0)) }

/// A que se chama TV, para os cenarios do primeiro uso.
pub fn tv(telas: &[Tela]) -> Option<&Tela> { telas.iter().find(|t| t.nome.to_uppercase().split(|c: char| !c.is_alphanumeric()).any(|p| p == "TV")) }

/// O arranjo de agora, para poder voltar a ele.
pub fn fotografar() -> Result<Vec<Registro>, String> {
    let (rotas, modos) = consultar(QDC_ONLY_ACTIVE_PATHS)?;
    Ok(rotas.iter().filter_map(|r| unsafe {
        let (_, caminho) = nome_de(r.targetInfo.adapterId, r.targetInfo.id)?;
        Some(Registro { caminho, rota: *r, imagem: *modos.get(r.sourceInfo.Anonymous.modeInfoIdx as usize)?, sinal: *modos.get(r.targetInfo.Anonymous.modeInfoIdx as usize)? })
    }).collect())
}

fn bytes<T: Copy>(v: &T) -> String { unsafe { std::slice::from_raw_parts(v as *const T as *const u8, size_of::<T>()) }.iter().map(|b| format!("{b:02x}")).collect() }
fn de_bytes<T: Copy>(t: &str) -> Option<T> {
    if t.len() != size_of::<T>() * 2 || !t.is_ascii() { return None; }
    let b: Vec<u8> = (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16)).collect::<Result<_, _>>().ok()?;
    // So numeros la dentro: qualquer valor e valido, e o Windows confere antes de aplicar.
    Some(unsafe { std::ptr::read_unaligned(b.as_ptr() as *const T) })
}
impl Registro {
    pub fn texto(&self) -> String { format!("{}|{}|{}|{}", self.caminho, bytes(&self.rota), bytes(&self.imagem), bytes(&self.sinal)) }
    pub fn ler(t: &str) -> Option<Registro> {
        let p: Vec<&str> = t.split('|').collect();
        let [c, r, i, s] = p[..] else { return None };
        let r = Registro { caminho: c.into(), rota: de_bytes(r)?, imagem: de_bytes(i)?, sinal: de_bytes(s)? };
        (r.imagem.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE && r.sinal.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_TARGET).then_some(r)
    }
    pub fn area(&self) -> (i32, i32, i32, i32) { 
        let s = unsafe { self.imagem.Anonymous.sourceMode };
        let (w, h) = (s.width as i32, s.height as i32);
        // De pe, a largura guardada ainda e a do monitor deitado.
        let de_pe = [DISPLAYCONFIG_ROTATION_ROTATE90, DISPLAYCONFIG_ROTATION_ROTATE270].contains(&self.rota.targetInfo.rotation);
        if de_pe { (s.position.x, s.position.y, h, w) } else { (s.position.x, s.position.y, w, h) }
    }
    fn mover(&mut self, x: i32, y: i32) { self.imagem.Anonymous.sourceMode.position = POINTL { x, y }; }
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

/// Os registros destas telas: os do proprio cenario; senao, os de outro que tenha todas juntas; senao, um de cada lugar.
fn arranjar(c: &Cenario, quais: &[String], aj: &Ajustes) -> Vec<Option<Registro>> {
    let de = |r: &[Registro]| -> Vec<Option<Registro>> { quais.iter().map(|q| r.iter().find(|r| r.caminho == *q).cloned()).collect() };
    let fontes = || std::iter::once(&c.arranjo).chain(aj.cenarios.iter().map(|c| &c.arranjo));
    if let Some(v) = fontes().map(|f| de(f)).find(|v| v.iter().all(|r| r.is_some())) { return v; }
    // Vindas de arranjos diferentes, as posicoes nao conversam: ficam em fila.
    let mut x = 0;
    quais.iter().map(|q| {
        let mut r = fontes().flat_map(|f| f.iter()).find(|r| r.caminho == *q).cloned()?;
        r.mover(x, 0);
        x += r.area().2;
        Some(r)
    }).collect()
}
fn principal(c: &Cenario, quais: &[String], caixas: &[Caixa]) -> usize {
    quais.iter().position(|q| *q == c.principal).or(caixas.iter().position(|a| a.0 == 0 && a.1 == 0)).unwrap_or(0)
}
/// Onde cada tela aparece no desenho. Tela nunca vista ganha um tamanho comum.
pub fn mapa(c: &Cenario, quais: &[String], aj: &Ajustes) -> Vec<Caixa> {
    let v = arranjar(c, quais, aj);
    let mut fim = v.iter().flatten().map(|r| r.area().0 + r.area().2).max().unwrap_or(0);
    let caixas: Vec<Caixa> = v.iter().map(|r| r.as_ref().map_or_else(|| { fim += 1920; (fim - 1920, 0, 1920, 1080) }, |r| r.area())).collect();
    let p = principal(c, quais, &caixas);
    juntar(caixas, p)
}

/// Uma saida de imagem livre para cada monitor. Os numeros da placa mudam quando o PC reinicia, por isso vem sempre de agora.
fn rotas(quais: &[Tela], arranjo: Option<&[Registro]>, todas: &[DISPLAYCONFIG_PATH_INFO]) -> Result<Rotas, String> {
    let (mut r, mut m): Rotas = (vec![], vec![]);
    for (i, t) in quais.iter().enumerate() {
        let reg = arranjo.map(|a| &a[i]);
        let livres: Vec<_> = todas.iter().filter(|p| p.targetInfo.adapterId == t.placa && p.targetInfo.id == t.id && !r.iter().any(|q| q.sourceInfo.adapterId == p.sourceInfo.adapterId && q.sourceInfo.id == p.sourceInfo.id)).collect();
        let mut p = **livres.iter().find(|p| p.flags & LIGADA != 0).or(livres.iter().find(|p| reg.is_some_and(|g| g.rota.sourceInfo.id == p.sourceInfo.id))).or(livres.first()).ok_or(tr("A placa de vídeo não tem saída livre para todas as telas."))?;
        p.flags = LIGADA;
        p.sourceInfo.Anonymous.modeInfoIdx = SEM_MODO;
        p.targetInfo.Anonymous.modeInfoIdx = SEM_MODO;
        if let Some(g) = reg {
            let (a, b) = (&mut p.targetInfo, &g.rota.targetInfo);
            (a.rotation, a.scaling, a.refreshRate, a.scanLineOrdering) = (b.rotation, b.scaling, b.refreshRate, b.scanLineOrdering);
            let (mut im, mut si) = (g.imagem, g.sinal);
            (im.adapterId, im.id, si.adapterId, si.id) = (p.sourceInfo.adapterId, p.sourceInfo.id, t.placa, t.id);
            p.sourceInfo.Anonymous.modeInfoIdx = m.len() as u32;
            m.push(im);
            p.targetInfo.Anonymous.modeInfoIdx = m.len() as u32;
            m.push(si);
        }
        r.push(p);
    }
    Ok((r, m))
}

/// Varios nomes numa frase: "A e B".
pub fn em_lista(nomes: impl Iterator<Item = String>) -> String { nomes.reduce(|a, b| trf("{0} e {1}", &[&a, &b])).unwrap_or_default() }

/// `aplicar` falso so pergunta ao Windows se daria certo. `gravar` faz valer tambem depois de reiniciar.
pub fn trocar(c: &Cenario, aj: &Ajustes, aplicar: bool, gravar: bool) -> Result<&'static str, String> {
    let aplicar = aplicar && !TESTE.load(SeqCst);
    let todas = consultar(QDC_ALL_PATHS)?.0;
    let telas = das_rotas(&todas);
    // Falta alguma? Vale com as que respondem: assim sempre da para voltar aos monitores.
    let quais: Vec<Tela> = telas.iter().filter(|t| c.telas.contains(&t.caminho)).cloned().collect();
    if quais.is_empty() { return Err(if c.telas.is_empty() { tr("Este cenário não tem telas. Escolha ao menos uma.").into() } else { trf("{0} não responde. Está ligada?", &[&em_lista(c.telas.iter().map(|t| aj.nome_da(t)))]) }); }
    let nomes: Vec<String> = quais.iter().map(|t| t.caminho.clone()).collect();
    let (agir, gravar) = (if aplicar { SDC_APPLY } else { SDC_VALIDATE }, if gravar && aplicar { SDC_SAVE_TO_DATABASE } else { Default::default() });
    let mut ultimo = 0;
    // O arranjo guardado aqui; o que o Windows lembra; e, por fim, o que ele achar melhor.
    if let Some(mut a) = arranjar(c, &nomes, aj).into_iter().collect::<Option<Vec<_>>>() {
        let caixas: Vec<Caixa> = a.iter().map(|r| r.area()).collect();
        let p = principal(c, &nomes, &caixas);
        for (r, n) in a.iter_mut().zip(juntar(caixas, p)) { r.mover(n.0, n.1); }
        let (r, m) = rotas(&quais, Some(&a), &todas)?;
        ultimo = unsafe { SetDisplayConfig(Some(&r), Some(&m), agir | gravar | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES) };
        if ultimo == 0 && (!aplicar || conferir(&quais)) { return Ok("arranjo guardado"); }
    }
    let (r, _) = rotas(&quais, None, &todas)?;
    for (como, nome) in [(agir | SDC_TOPOLOGY_SUPPLIED | SDC_ALLOW_PATH_ORDER_CHANGES, "memória do Windows"), (agir | gravar | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES, "escolha do Windows")] {
        let n = unsafe { SetDisplayConfig(Some(&r), None, como) };
        if n == 0 && (!aplicar || conferir(&quais)) { return Ok(nome); }
        if n != 0 { ultimo = n; }
    }
    Err(if ultimo == 0 { tr("O Windows não deixou as telas como pedido.").into() } else { erro(ultimo) })
}
fn conferir(quais: &[Tela]) -> bool { telas().is_ok_and(|t| t.iter().all(|t| t.ativa == quais.iter().any(|q| q.caminho == t.caminho))) }

/// Volta exatamente ao que foi fotografado, sem depender de modo.
pub fn restaurar(antes: &[Registro]) -> Result<(), String> {
    if TESTE.load(SeqCst) { return Ok(()); }
    let todas = consultar(QDC_ALL_PATHS)?.0;
    let telas = das_rotas(&todas);
    let (mut quais, mut regs) = (vec![], vec![]);
    for r in antes { if let Some(t) = telas.iter().find(|t| t.caminho == r.caminho) { quais.push(t.clone()); regs.push(r.clone()); } }
    if quais.is_empty() { return Err(tr("As telas de antes não estão mais ligadas.").into()); }
    let (r, m) = rotas(&quais, Some(&regs), &todas)?;
    let mut n = unsafe { SetDisplayConfig(Some(&r), Some(&m), SDC_APPLY | SDC_SAVE_TO_DATABASE | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES) };
    // Ultimo recurso: ligar tudo, como em Win+P, Estender.
    if n != 0 { n = unsafe { SetDisplayConfig(None, None, SDC_APPLY | SDC_TOPOLOGY_EXTEND) }; }
    if n == 0 { Ok(()) } else { Err(erro(n)) }
}

/// Texto para conferir sem mexer em nada.
pub fn relatorio(aj: &Ajustes) -> String {
    let mut s = String::new();
    let telas = match telas() { Ok(t) => t, Err(e) => return e };
    for t in &telas { s += &format!("{} ligada={} {}\n", t.nome, t.ativa, t.caminho); }
    s += &format!("cenario de agora: {:?}\n", aj.achar_atual(&telas).map(|c| &c.nome));
    for c in &aj.cenarios {
        s += &format!("{} (aprovado={}, som={:?}): {:?}\n", c.nome, c.aprovado, c.som, trocar(c, aj, false, false));
        for (t, m) in c.telas.iter().zip(mapa(c, &c.telas, aj)) { s += &format!("    {} {m:?}\n", aj.nome_da(t)); }
    }
    s
}

#[cfg(test)]
pub mod testes {
    use super::*;
    pub fn reg(c: &str, x: i32, w: u32) -> Registro {
        let mut r = Registro { caminho: c.into(), rota: Default::default(), imagem: Default::default(), sinal: Default::default() };
        r.imagem.infoType = DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE;
        r.sinal.infoType = DISPLAYCONFIG_MODE_INFO_TYPE_TARGET;
        r.imagem.Anonymous.sourceMode = DISPLAYCONFIG_SOURCE_MODE { width: w, height: 1000, pixelFormat: DISPLAYCONFIG_PIXELFORMAT_32BPP, position: POINTL { x, y: 0 } };
        r
    }
    pub fn tela(n: &str, ativa: bool) -> Tela { Tela { nome: n.into(), caminho: n.into(), ativa, placa: LUID::default(), id: 0 } }
    fn cen(t: &[&str], a: Vec<Registro>) -> Cenario { Cenario { telas: t.iter().map(|t| t.to_string()).collect(), arranjo: a, ..Default::default() } }
    #[test] fn registro_vai_e_volta() {
        let r = reg("a", 2560, 1080);
        let v = Registro::ler(&r.texto()).unwrap();
        assert_eq!((v.caminho.as_str(), v.area()), ("a", (2560, 0, 1080, 1000)));
        assert!(Registro::ler("a|00|00|00").is_none() && Registro::ler("lixo").is_none());
    }
    #[test] fn acha_a_tv() { assert_eq!(tv(&[tela("ROG", true), tela("TV-PHILCO", false)]).unwrap().nome, "TV-PHILCO"); assert!(tv(&[tela("ATVX", true)]).is_none()); }
    #[test] fn junta_sem_buraco_nem_sobra() {
        // O LG em pe e a TV, sem o monitor que ficava entre os dois.
        let v = juntar(vec![(2560, -545, 1080, 2560), (604, -1080, 1920, 1080)], 0);
        assert_eq!(v[0], (0, 0, 1080, 2560));
        assert!(encosta(v[0], v[1]) && !sobrepoe(v[0], v[1]), "{v:?}");
        // Ja encostadas: ninguem sai do lugar.
        let c = vec![(0, 0, 2560, 1440), (2560, -545, 1080, 2560), (604, -1080, 1920, 1080)];
        assert_eq!(juntar(c.clone(), 0), c);
        // Trocar a principal so desloca tudo junto.
        assert_eq!(juntar(c, 2), vec![(-604, 1080, 2560, 1440), (1956, 535, 1080, 2560), (0, 0, 1920, 1080)]);
        let v = juntar(vec![(0, 0, 100, 100), (0, 0, 100, 100), (10, 10, 100, 100)], 0);
        assert!(!sobrepoe(v[0], v[1]) && !sobrepoe(v[1], v[2]) && !sobrepoe(v[0], v[2]), "{v:?}");
    }
    #[test] fn completa_com_os_outros_arranjos() {
        let mut aj = Ajustes::default();
        aj.cenarios = vec![cen(&["a", "b"], vec![reg("a", 0, 2560), reg("b", 2560, 1080)]), cen(&["TV"], vec![reg("TV", 0, 1920)])];
        let q = |t: &[&str]| t.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(mapa(&cen(&[], vec![]), &q(&["b"]), &aj), vec![(0, 0, 1080, 1000)]);
        assert_eq!(mapa(&cen(&[], vec![]), &q(&["a", "b", "TV"]), &aj)[2], (3640, 0, 1920, 1000));
        assert_eq!(mapa(&cen(&[], vec![]), &q(&["a", "novo"]), &aj)[1], (2560, 0, 1920, 1080));
        let mut c = cen(&["a", "b"], vec![]); c.principal = "b".into();
        assert_eq!(mapa(&c, &c.telas, &aj)[0].0, -2560);
    }
}
