//! O que cada pagina das Configuracoes mostra e muda: rede, Bluetooth, som, aparencia, energia, aplicativos e este computador.
//! Ler e mudar podem demorar: nunca na linha das janelas. Aqui nada se desenha.
use crate::ajustes::{largo, numero};
use crate::bar::{estado, redes, som};
use crate::idioma::{tr, trf};
use crate::sistema::{self, Atualizacoes, CLASSICAS, DESTAQUES, DNS, Hora, Impressora};
use crate::task::inicio;
use std::collections::HashMap;
use std::sync::Arc;
use windows::Win32::Foundation::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, HSTRING, PCWSTR, w};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pagina { Rede, Dentes, Som, Telas, Papel, Aparencia, Mouse, Energia, Apps, Inicio, Relogio, Papeis, Novidades, Sobre, Windows }
use Pagina::*;
/// Nome, simbolo e cores do azulejo.
pub const PAGINAS: [(Pagina, &str, &str, (u32, u32)); 15] = [
    (Rede, "Rede", "\u{E774}", (0xFF3D9BFF, 0xFF0A6FE0)), (Dentes, "Bluetooth", "\u{E702}", (0xFF3D9BFF, 0xFF0A6FE0)), (Som, "Som", "\u{E767}", (0xFFFF6482, 0xFFE8305A)),
    (Telas, "Telas", "\u{E7F4}", (0xFF5AC8FA, 0xFF1E96D8)), (Papel, "Papel de parede", "\u{E91B}", (0xFF40D0C0, 0xFF16A394)), (Aparencia, "Aparência", "\u{E790}", (0xFF6A6A72, 0xFF3C3C42)),
    (Mouse, "Mouse e teclado", "\u{E962}", (0xFFA2A7B0, 0xFF6F7580)), (Energia, "Energia", "\u{E945}", (0xFF4CD964, 0xFF22A83C)), (Apps, "Aplicativos", "\u{E71D}", (0xFFFFA83D, 0xFFEE7F0B)), (Inicio, "Abrir ao ligar", "\u{E7E8}", (0xFFB07CFF, 0xFF7F45DA)),
    (Relogio, "Data e hora", "\u{E823}", (0xFFFF8A65, 0xFFE4572E)), (Papeis, "Impressoras", "\u{E749}", (0xFF7E8CE0, 0xFF4F5BC0)), (Novidades, "Atualizações", "\u{E895}", (0xFF4CC2C4, 0xFF1B8F96)),
    (Sobre, "Este computador", "\u{E977}", (0xFFA2A7B0, 0xFF6F7580)), (Windows, "Mais do Windows", "\u{E713}", (0xFFA2A7B0, 0xFF6F7580)),
];
impl Pagina {
    pub fn nome(self) -> &'static str { PAGINAS.iter().find(|p| p.0 == self).map_or("", |p| tr(p.1)) }
    /// A rede e os aparelhos mudam sozinhos: relidas enquanto a vista.
    pub fn viva(self) -> bool { matches!(self, Rede | Dentes | Som | Relogio) }
    /// As que ja existiam se desenham sozinhas.
    pub fn em_lista(self) -> bool { !matches!(self, Telas | Papel) }
}
/// A nossa pagina para um endereco do Windows. Nada: so ele tem.
pub fn de_endereco(e: &str) -> Option<Option<Pagina>> {
    let e = e.strip_prefix("ms-settings:")?.to_ascii_lowercase();
    Some(Some(match e.as_str() {
        "" => return Some(None),
        "network" | "network-status" | "network-wifi" | "network-ethernet" | "network-airplanemode" => Rede,
        "bluetooth" | "connecteddevices" => Dentes, "sound" | "apps-volume" => Som, "display" => Telas, "personalization-background" => Papel, "colors" | "themes" => Aparencia,
        "mousetouchpad" => Mouse, "powersleep" => Energia, "appsfeatures" => Apps, "startupapps" => Inicio, "about" => Sobre, "dateandtime" => Relogio, "printers" => Papeis, "windowsupdate" | "windowsupdate-action" => Novidades, "network-vpn" => Rede, _ => return None,
    }))
}

#[derive(Clone, PartialEq, Debug)]
pub enum Ordem {
    SemFio(bool), Aviao(bool), Atualizar, Rede(String), Entrar, SairDaRede, Esquecer(String), Dentes(bool), Fone(GUID, bool),
    Volume, Mudo, Saida(String), Entrada(String), VolumeEntrada, Programa(String), MudoPrograma(String, bool),
    Claro(bool), Vidro(bool), Plano, Apagar(bool), Dormir(bool), Desinstalar(String), Ponteiro, Precisao(bool), Rodinha, Trocado(bool), Duplo, Repeticao, Espera, Procurar(bool), Parear(String), Codigo(bool), Remover(GUID), Junto(usize, bool), DoWindows(&'static str), Copiar,
    Vpn(String, bool), ModoIp, Dns, Destaque, Fuso, De24(bool), HoraSozinha(bool), AcertarHora, Padrao(String), Fila(String), TirarPapel(String), NovoPapel, ProcurarNovas, Classica(usize),
}
impl Ordem {
    pub fn abre_lista(&self) -> bool { matches!(self, Ordem::Plano | Ordem::Apagar(_) | Ordem::Dormir(_) | Ordem::Rodinha | Ordem::Duplo | Ordem::Espera | Ordem::ModoIp | Ordem::Dns | Ordem::Destaque | Ordem::Fuso) }
    pub fn barra(&self) -> bool { matches!(self, Ordem::Volume | Ordem::VolumeEntrada | Ordem::Programa(_) | Ordem::Ponteiro | Ordem::Repeticao) }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Fim { Nada, Valor(String), Lista(String), Chave(bool), Marca(bool), Botao(&'static str), Fora, /** De 0 a 1, e se esta mudo. */ Barra(f32, bool), Senha }
#[derive(Clone)]
pub struct Figura { pub id: usize, pub w: u32, pub h: u32, pub pontos: Arc<dyn Fn() -> Vec<u8>> }
#[derive(Clone)]
pub struct Linha { pub simbolo: &'static str, pub figura: Option<Figura>, pub nome: String, pub nota: String, /** Uma bolinha desta cor antes da nota. */ pub luz: Option<u32>, pub fim: Fim, pub ordem: Option<Ordem>, /** O simbolo tambem se toca. */ pub do_simbolo: Option<Ordem> }
#[derive(Default)]
pub struct Bloco { pub titulo: String, pub linhas: Vec<Linha>, pub nota: String, /** O botao na ponta do titulo; sem ordem, esta trabalhando. */ pub ponta: Option<(&'static str, Option<Ordem>)> }

fn l(simbolo: &'static str, nome: impl Into<String>, fim: Fim, ordem: Option<Ordem>) -> Linha { Linha { simbolo, figura: None, nome: nome.into(), nota: String::new(), luz: None, fim, ordem, do_simbolo: None } }
impl Linha { fn com(mut self, nota: impl Into<String>) -> Linha { self.nota = nota.into(); self } }
fn b(titulo: &'static str, linhas: Vec<Linha>) -> Bloco { Bloco { titulo: tr(titulo).into(), linhas, ..Default::default() } }
fn fora(nome: &'static str, onde: &'static str) -> Linha { l("", tr(nome), Fim::Fora, Some(Ordem::DoWindows(onde))) }

/// Um aparelho conectado e um a caminho.
pub const VERDE: u32 = 0xFF30D158; pub const AMARELO: u32 = 0xFFFFCC00;

// ---- O que foi lido ----

#[derive(Clone, PartialEq, Debug)]
pub struct App { pub chave: String, pub nome: String, pub empresa: String, pub versao: String, pub kb: u64, pub como: Como }
#[derive(Clone, PartialEq, Debug)]
pub enum Como { Comando(String), Pacote(String) }
#[derive(Default)]
pub struct Dados {
    pub lidas: Vec<Pagina>,
    pub radios: redes::Radios, pub achou: redes::Achou, pub sinais: Vec<redes::Sinal>, pub cabo: Option<String>, pub ligando: String, /** O botao de atualizar as redes foi tocado. */ pub buscando: bool, pub senha: Option<(String, String)>,
    pub pareados: Vec<redes::Pareado>, /** O aparelho que esta mudando, e se e para ligar. */ pub mexendo: Option<(GUID, bool)>, pub perto: Vec<redes::Novo>, pub procurando: bool, pub pareando: String, pub codigo: Option<redes::Codigo>, /** Pediu para remover e ainda nao confirmou. */ pub tirar: Option<GUID>, pub endereco: Option<redes::Endereco>, pub mouse: Rato,
    pub geral: Option<(f32, bool)>, pub saidas: Vec<som::Saida>, pub entrada: Option<(f32, bool)>, pub entradas: Vec<som::Saida>, pub programas: Vec<som::Programa>,
    pub claro: bool, pub vidro: bool, pub destaque: u32,
    pub vpns: Vec<(String, bool)>, pub hora: Hora, pub impressoras: Vec<Impressora>, /** Pediu para remover e ainda nao confirmou. */ pub tirar_papel: String, pub novas: Atualizacoes,
    pub planos: Vec<(GUID, String)>, pub plano: GUID, pub tempos: Tempos, pub bateria: Option<(u8, bool)>,
    pub apps: Vec<App>, pub icones: HashMap<String, Arc<crate::task::icones::Icone>>, pub filtro: String,
    pub inicio: Vec<inicio::Item>,
    pub computador: Vec<(String, String)>, pub discos: Vec<(String, u64, u64)>,
}
/// Em segundos, na tomada e na bateria. 0: nunca.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Tempos { pub apagar: [u32; 2], pub dormir: [u32; 2] }
/// O mouse e o teclado, nas medidas do Windows: velocidade de 1 a 20, rodinha em linhas (0: uma pagina), duplo clique em ms, repeticao de 0 a 31 e espera de 0 a 3.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Rato { pub velocidade: u32, pub precisao: bool, pub linhas: u32, pub trocado: bool, pub duplo: u32, pub repete: u32, pub espera: u32 }
pub type Chegada = Box<dyn FnOnce(&mut Dados) + Send>;

/// Le uma pagina e devolve como guardar o que leu.
pub fn ler(p: Pagina) -> Chegada {
    match p {
        Rede => { let (r, (a, s)) = (redes::radios(), redes::sinais()); let (e, vp) = (redes::endereco(), sistema::vpns()); let c = matches!(estado::rede(), estado::Rede::Cabo).then(|| redes::nome_da_rede().unwrap_or_default()); Box::new(move |d| { d.vpns = vp; d.radios = r; d.achou = a; d.sinais = s; d.cabo = c; d.endereco = e; }) }
        Dentes => { let (r, v, n, p, c) = (redes::radios(), redes::pareados(), redes::por_perto(), redes::procurando(), redes::codigo()); Box::new(move |d| { d.radios = r; d.pareados = v; d.perto = n; d.procurando = p; d.codigo = c; d.pareando = redes::pareando(); if d.tirar.is_some_and(|t| !d.pareados.iter().any(|x| x.id == t)) { d.tirar = None; } }) }
        Mouse => { let m = rato(); Box::new(move |d| d.mouse = m) }
        Som => { let (g, s, e, v) = (som::geral(), som::saidas(), som::entrada(), som::entradas()); let p = som::dos_programas(&[]); Box::new(move |d| { d.geral = g; d.saidas = s; d.entrada = e; d.entradas = v; d.programas = p; }) }
        Aparencia => { let (c, v) = (crate::ajustes::tema_claro(), numero(TEMA, "EnableTransparency") != Some(0)); let q = sistema::destaque(); Box::new(move |d| { d.claro = c; d.vidro = v; d.destaque = q; }) }
        Energia => { let (v, p, t, b) = (planos(), plano(), tempos(), estado::bateria()); Box::new(move |d| { d.planos = v; d.plano = p; d.tempos = t; d.bateria = b; }) }
        Apps => { let v = apps(); Box::new(move |d| d.apps = v) }
        Inicio => { let v = inicio::listar(); Box::new(move |d| d.inicio = v) }
        Relogio => { let h = sistema::hora(); Box::new(move |d| d.hora = h) }
        Papeis => { let v = sistema::impressoras(); Box::new(move |d| d.impressoras = v) }
        Novidades => { let a = sistema::atualizacoes(); Box::new(move |d| d.novas = a) }
        Sobre => { let (c, v) = (computador(), discos()); Box::new(move |d| { d.computador = c; d.discos = v; }) }
        _ => Box::new(|_| {}),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Vez { Nada, Procura, Le }
/// O que fazer nesta batida, uma a cada 2,5 s.
pub fn vez(p: Pagina, batida: u32) -> Vez { match (p, batida % 4) { (Rede, 0) => Vez::Procura, (Rede, 1) => Vez::Le, (Rede, _) => Vez::Nada, _ => Vez::Le } }

// ---- As paginas ----

const TEMPOS: [u32; 11] = [60, 120, 180, 300, 600, 900, 1800, 2700, 3600, 7200, 0];
pub fn por_extenso(s: u32) -> String { match s { 0 => tr("Nunca").into(), 60 => tr("1 minuto").into(), 3600 => tr("1 hora").into(), s if s < 60 => trf("{0} segundos", &[&s.to_string()]), s if s % 3600 == 0 => trf("{0} horas", &[&(s / 3600).to_string()]), s => trf("{0} minutos", &[&(s / 60).to_string()]) } }
pub fn montar(p: Pagina, d: &Dados) -> Vec<Bloco> {
    if p != Windows && !d.lidas.contains(&p) { return vec![Bloco { nota: tr(if p == Apps { "Lendo os aplicativos…" } else { "Lendo…" }).into(), ..Default::default() }]; }
    match p { Rede => da_rede(d), Dentes => dos_dentes(d), Som => do_som(d), Aparencia => da_aparencia(d), Mouse => do_mouse(d), Energia => da_energia(d), Apps => dos_apps(d), Inicio => do_inicio(d), Relogio => da_hora(d), Papeis => das_impressoras(d), Novidades => das_novas(d), Sobre => do_computador(d), Windows => do_windows(), _ => vec![] }
}
fn da_rede(d: &Dados) -> Vec<Bloco> {
    let mut v = vec![];
    let mut geral = vec![];
    if let Some(c) = &d.cabo { geral.push(l("\u{E839}", if c.is_empty() { tr("Cabo de rede") } else { c }, Fim::Valor(tr("Conectado").into()), None).com(tr("Por cabo"))); }
    if let Some(sim) = d.radios.sem_fio { geral.push(l("\u{E701}", "Wi-Fi", Fim::Chave(sim), Some(Ordem::SemFio(!sim)))); }
    if let Some(sim) = d.radios.aviao { geral.push(l("\u{E709}", tr("Modo avião"), Fim::Chave(sim), Some(Ordem::Aviao(!sim))).com(tr("Desliga o Wi-Fi e o Bluetooth"))); }
    if geral.is_empty() { geral.push(l("\u{EB55}", tr("Sem conexão"), Fim::Nada, None)); }
    v.push(b("", geral));
    if d.radios.sem_fio == Some(true) {
        let mut linhas = vec![];
        for s in &d.sinais {
            let nota = tr(if d.ligando == s.nome { "Conectando…" } else if s.ligada { "Conectada" } else if s.conhecida() { "Rede salva" } else if s.segura { "Protegida" } else { "Aberta, sem senha" });
            let onda = ["\u{E872}", "\u{E873}", "\u{E874}", "\u{E701}"][s.barras() as usize - 1];
            linhas.push(l(onda, s.nome.clone(), if s.ligada { Fim::Botao("Desconectar") } else { Fim::Botao("Conectar") }, Some(if s.ligada { Ordem::SairDaRede } else { Ordem::Rede(s.nome.clone()) })).com(nota));
            if d.senha.as_ref().is_some_and(|x| x.0 == s.nome) { linhas.push(l("\u{E72E}", "", Fim::Senha, Some(Ordem::Entrar))); }
        }
        let mut q = b("Redes", linhas);
        q.ponta = Some(("\u{E72C}", (!d.buscando).then_some(Ordem::Atualizar)));
        q.nota = match d.achou { redes::Achou::Negado => tr("O Windows só mostra as redes com a localização ligada, em Mais do Windows, Privacidade."), _ if q.linhas.is_empty() => tr("Procurando redes…"), _ => "" }.into();
        v.push(q);
        let salvas: Vec<Linha> = d.sinais.iter().filter(|s| s.conhecida()).map(|s| l("", s.nome.clone(), Fim::Botao("Esquecer"), Some(Ordem::Esquecer(s.perfil.clone())))).collect();
        if !salvas.is_empty() { v.push(b("Redes salvas por perto", salvas)); }
    }
    if !d.vpns.is_empty() { v.push(b("VPN", d.vpns.iter().map(|(n, sim)| Linha { luz: sim.then_some(VERDE), ..l("\u{E705}", n.clone(), Fim::Botao(if *sim { "Desconectar" } else { "Conectar" }), Some(Ordem::Vpn(n.clone(), !sim))).com(tr(if *sim { "Conectada" } else { "Desconectada" })) }).collect())); }
    if let Some(e) = &d.endereco {
        let mut x = vec![];
        let mut um = |n: &'static str, t: String| if !t.is_empty() { x.push(l("", tr(n), Fim::Valor(t), None)); };
        um("Endereço IP", e.ip.clone()); um("IPv6", e.ip6.clone()); um("Roteador", e.roteador.clone()); um("DNS", e.dns.iter().take(2).cloned().collect::<Vec<_>>().join(", ")); um("Endereço da placa", e.fisico.clone());
        um("Velocidade da conexão", if e.mega == 0 { String::new() } else if e.mega >= 1000 { trf("{0} Gb/s", &[&format!("{:.1}", e.mega as f32 / 1000.0).trim_end_matches(".0").replace('.', ",")]) } else { trf("{0} Mb/s", &[&e.mega.to_string()]) });
        if e.indice != 0 && !e.ip.is_empty() {
            x.push(l("", tr("Como o endereço é escolhido"), Fim::Lista(if e.automatico { tr("Automático") } else { tr("Fixo") }.into()), Some(Ordem::ModoIp)).com(tr("Fixo segura o endereço de agora. O Windows pede a sua autorização")));
            x.push(l("", tr("Servidor DNS"), Fim::Lista(tr(sistema::qual_dns(e).map_or("Outro", |n| DNS[n].0)).into()), Some(Ordem::Dns)));
        }
        v.push(b("Esta conexão", x));
    }
    v.push(b("No Windows", vec![fora("Criar uma VPN", "\0network-vpn"), fora("Compartilhar a internet", "network-mobilehotspot"), fora("Proxy", "network-proxy"), fora("Outro endereço IP ou DNS", "\0network-ethernet")]));
    v
}
fn dos_dentes(d: &Dados) -> Vec<Bloco> {
    let Some(sim) = d.radios.dentes else { return vec![Bloco { nota: tr("Este computador não tem Bluetooth, ou ele está sem o programa da placa.").into(), ..Default::default() }] };
    let mut v = vec![b("", vec![l("\u{E702}", "Bluetooth", Fim::Chave(sim), Some(Ordem::Dentes(!sim)))])];
    if !sim { return v; }
    let mut q = b("Aparelhos", d.pareados.iter().map(|a| {
        let de_som = matches!(a.simbolo, "\u{E7F5}" | "\u{E7F6}");
        let carga = a.bateria.map_or(String::new(), |b| format!(" · {}", trf("bateria {0}%", &[&b.to_string()])));
        let indo = d.mexendo.filter(|m| m.0 == a.id && m.1 != a.ligado).map(|m| m.1);
        let nota = if let Some(liga) = indo { tr(if liga { "Conectando…" } else { "Desconectando…" }).into() } else { format!("{}{carga}", if a.ligado { tr("Conectado") } else { tr("Desconectado") }) };
        // So os de som aceitam ordem de ligar: os outros ligam sozinhos ao serem usados.
        let (fim, o) = if de_som { (Fim::Botao(if a.ligado { "Desconectar" } else { "Conectar" }), Some(Ordem::Fone(a.id, !a.ligado))) } else { (Fim::Nada, None) };
        let luz = match indo { Some(true) => Some(AMARELO), None if a.ligado => Some(VERDE), _ => None };
        Linha { luz, ..l(a.simbolo, a.nome.clone(), fim, o).com(nota) }
    }).collect());
    if q.linhas.is_empty() { q.nota = tr("Nenhum aparelho emparelhado.").into(); }
    v.push(q);
    // Os que podem ser adicionados.
    let mut q = vec![];
    if let Some(c) = &d.codigo {
        q.push(if c.confirma { l("\u{E72E}", trf("O código {0} é o mesmo no aparelho?", &[&c.numero]), Fim::Botao("É o mesmo"), Some(Ordem::Codigo(true))) } else { l("\u{E72E}", trf("Digite {0} no aparelho", &[&c.numero]), Fim::Nada, None).com(tr("E depois Enter, se for um teclado")) });
        if c.confirma { q.push(l("", tr("Os códigos são diferentes"), Fim::Botao("Cancelar"), Some(Ordem::Codigo(false)))); }
    }
    q.push(l("\u{E710}", tr("Adicionar um aparelho"), Fim::Botao(if d.procurando { "Parar" } else { "Procurar" }), Some(Ordem::Procurar(!d.procurando))).com(if d.procurando { tr("Procurando por perto…") } else { tr("Deixe o aparelho no modo de emparelhar") }));
    q.extend(d.perto.iter().map(|n| { let este = d.pareando == n.id; l(n.simbolo, n.nome.clone(), if este { Fim::Nada } else { Fim::Botao("Conectar") }, (!este).then(|| Ordem::Parear(n.id.clone()))).com(tr(if este { "Conectando…" } else { "Novo" })) }));
    v.push(b("Adicionar", q));
    if !d.pareados.is_empty() { v.push(b("Remover", d.pareados.iter().map(|a| { let certeza = d.tirar == Some(a.id); l(a.simbolo, a.nome.clone(), Fim::Botao(if certeza { "Remover mesmo" } else { "Remover" }), Some(Ordem::Remover(a.id))).com(if certeza { tr("Para usar de novo, será preciso adicionar outra vez") } else { "" }) }).collect())); }
    v.push(b("No Windows", vec![fora("Mais opções de Bluetooth", "bluetooth")]));
    v
}
fn do_som(d: &Dados) -> Vec<Bloco> {
    let mut v = vec![];
    let barra = |nome: &str, (n, mudo): (f32, bool), o: Ordem, m: Option<Ordem>, s: &'static str| Linha { do_simbolo: m, ..l(if mudo { "\u{E74F}" } else { s }, nome, Fim::Barra(n, mudo), Some(o)) };
    let escolhas = |s: &[som::Saida], f: fn(String) -> Ordem| -> Vec<Linha> { s.iter().map(|s| l("", s.nome.clone(), Fim::Marca(s.atual), (!s.atual).then(|| f(s.id.clone())))).collect() };
    let mut sai: Vec<Linha> = d.geral.map(|g| barra(tr("Volume"), g, Ordem::Volume, Some(Ordem::Mudo), "\u{E767}")).into_iter().collect();
    sai.extend(escolhas(&d.saidas, Ordem::Saida));
    v.push(Bloco { nota: if d.saidas.is_empty() { tr("Nenhuma saída de som ligada.").into() } else { String::new() }, ..b("Saída", sai) });
    let mut entra: Vec<Linha> = d.entrada.map(|g| barra(tr("Volume do microfone"), g, Ordem::VolumeEntrada, None, "\u{E720}")).into_iter().collect();
    entra.extend(escolhas(&d.entradas, Ordem::Entrada));
    v.push(Bloco { nota: if d.entradas.is_empty() { tr("Nenhum microfone ligado.").into() } else { String::new() }, ..b("Entrada", entra) });
    if !d.programas.is_empty() {
        v.push(b("Programas com som", d.programas.iter().map(|p| {
            let figura = p.icone.clone().map(|i| Figura { id: i.id, w: i.w, h: i.h, pontos: Arc::new(move || i.pontos.clone()) });
            Linha { figura, ..barra(&p.nome, (p.nivel, p.mudo), Ordem::Programa(p.exe.clone()), Some(Ordem::MudoPrograma(p.exe.clone(), !p.mudo)), "\u{E767}") }
        }).collect()));
    }
    v.push(b("No Windows", vec![fora("Formato, efeitos e outros ajustes de som", "sound")]));
    v
}
fn da_aparencia(d: &Dados) -> Vec<Bloco> {
    vec![
        b("Tema", vec![l("\u{E706}", tr("Claro"), Fim::Marca(d.claro), (!d.claro).then_some(Ordem::Claro(true))), l("\u{E708}", tr("Escuro"), Fim::Marca(!d.claro), d.claro.then_some(Ordem::Claro(false)))]),
        b("", vec![l("\u{EF20}", tr("Transparência nas janelas do Windows"), Fim::Chave(d.vidro), Some(Ordem::Vidro(!d.vidro)))]),
        b("", vec![Linha { luz: Some(0xFF000000 | d.destaque), ..l("\u{E790}", tr("Cor de destaque"), Fim::Lista(tr(DESTAQUES.iter().find(|x| x.1 == d.destaque).map_or("Outra", |x| x.0)).into()), Some(Ordem::Destaque)).com(tr("Nos programas do Windows")) }]),
        b("No Windows", vec![fora("Outra cor de destaque", "\0colors"), fora("Tela de bloqueio", "lockscreen"), fora("Fontes", "fonts"), fora("Luz noturna", "nightlight")]),
    ]
}
const LINHAS: [u32; 9] = [1, 2, 3, 4, 5, 7, 10, 15, 0]; const DUPLOS: [(u32, &str); 5] = [(200, "Muito rápido"), (350, "Rápido"), (500, "Normal"), (700, "Devagar"), (900, "Muito devagar")]; const ESPERAS: [&str; 4] = ["Curta", "Média", "Longa", "Muito longa"];
fn linhas_de(n: u32) -> String { match n { 0 => tr("Uma página").into(), 1 => tr("1 linha").into(), n => trf("{0} linhas", &[&n.to_string()]) } }
/// O nome do tempo mais parecido.
fn duplo_de(ms: u32) -> usize { (0..DUPLOS.len()).min_by_key(|i| DUPLOS[*i].0.abs_diff(ms)).unwrap() }
fn do_mouse(d: &Dados) -> Vec<Bloco> {
    let m = &d.mouse;
    vec![
        b("Mouse", vec![
            l("\u{E962}", tr("Velocidade do ponteiro"), Fim::Barra((m.velocidade.max(1) - 1) as f32 / 19.0, false), Some(Ordem::Ponteiro)),
            l("", tr("Acelerar com o movimento"), Fim::Chave(m.precisao), Some(Ordem::Precisao(!m.precisao))).com(tr("O ponteiro anda mais quando a mão vai rápido. Em jogos, muita gente desliga")),
            l("", tr("Rodinha anda"), Fim::Lista(linhas_de(m.linhas)), Some(Ordem::Rodinha)),
            l("", tr("Duplo clique"), Fim::Lista(tr(DUPLOS[duplo_de(m.duplo)].1).into()), Some(Ordem::Duplo)),
            l("", tr("Trocar o botão esquerdo pelo direito"), Fim::Chave(m.trocado), Some(Ordem::Trocado(!m.trocado))).com(tr("Para quem usa o mouse com a mão esquerda")),
        ]),
        b("Teclado", vec![l("\u{E765}", tr("Rapidez ao segurar uma tecla"), Fim::Barra(m.repete.min(31) as f32 / 31.0, false), Some(Ordem::Repeticao)), l("", tr("Espera antes de repetir"), Fim::Lista(tr(ESPERAS[m.espera.min(3) as usize]).into()), Some(Ordem::Espera))]),
        b("No Windows", vec![fora("Desenho e tamanho do ponteiro", "easeofaccess-mousepointer"), fora("Teclado e digitação", "typing")]),
    ]
}
fn da_energia(d: &Dados) -> Vec<Bloco> {
    let mut v = vec![];
    if let Some((p, tomada)) = d.bateria { v.push(b("", vec![l("\u{E83F}", tr("Bateria"), Fim::Valor(if tomada { trf("{0}%, na tomada", &[&p.to_string()]) } else { trf("{0}%, na bateria", &[&p.to_string()]) }), None)])); }
    if !d.planos.is_empty() { v.push(b("", vec![l("\u{E945}", tr("Plano de energia"), Fim::Lista(d.planos.iter().find(|p| p.0 == d.plano).map_or(tr("Outro").into(), |p| p.1.clone())), Some(Ordem::Plano))])); }
    let par = |titulo: &'static str, i: usize| b(titulo, vec![l("\u{E7F4}", tr("Apagar a tela depois de"), Fim::Lista(por_extenso(d.tempos.apagar[i])), Some(Ordem::Apagar(i == 1))), l("\u{E708}", tr("Suspender depois de"), Fim::Lista(por_extenso(d.tempos.dormir[i])), Some(Ordem::Dormir(i == 1)))]);
    v.push(par(if d.bateria.is_some() { "Na tomada" } else { "Sem uso" }, 0));
    if d.bateria.is_some() { v.push(par("Na bateria", 1)); }
    v.push(b("No Windows", vec![fora("Economia de energia e outros ajustes", "powersleep")]));
    v
}
fn plano_de_busca(t: &str) -> String { t.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'ê' | 'è' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ü' => 'u', 'ç' => 'c', c => c }).collect() }
pub fn filtrados(d: &Dados) -> Vec<&App> { let q = plano_de_busca(d.filtro.trim()); d.apps.iter().filter(|a| q.is_empty() || plano_de_busca(&a.nome).contains(&q) || plano_de_busca(&a.empresa).contains(&q)).collect() }
fn dos_apps(d: &Dados) -> Vec<Bloco> {
    let v = filtrados(d);
    let mut q = b("", v.iter().map(|a| {
        let nota: Vec<String> = [a.empresa.clone(), a.versao.clone(), if a.kb > 0 { crate::info::curto(a.kb * 1024) } else { String::new() }].into_iter().filter(|t| !t.is_empty()).collect();
        let figura = d.icones.get(&a.chave).cloned().map(|i| Figura { id: i.id, w: crate::task::icones::LADO as u32, h: crate::task::icones::LADO as u32, pontos: Arc::new(move || i.pontos.clone()) });
        Linha { figura, ..l("\u{E71D}", a.nome.clone(), Fim::Botao("Desinstalar"), Some(Ordem::Desinstalar(a.chave.clone()))).com(nota.join(" · ")) }
    }).collect());
    if v.is_empty() { q.nota = if d.apps.is_empty() { tr("Nenhum aplicativo encontrado.").into() } else { trf("Nada com “{0}”.", &[d.filtro.trim()]) }; }
    vec![b("", vec![fora("Aplicativos padrão", "defaultapps")]), q]
}
fn do_inicio(d: &Dados) -> Vec<Bloco> {
    let mut q = b("", d.inicio.iter().enumerate().map(|(n, i)| {
        let figura = i.icone.clone().map(|i| Figura { id: i.id, w: crate::task::icones::LADO as u32, h: crate::task::icones::LADO as u32, pontos: Arc::new(move || i.pontos.clone()) });
        Linha { figura, ..l("\u{E7E8}", i.nome.clone(), Fim::Chave(i.ligado), Some(Ordem::Junto(n, !i.ligado))).com(if i.empresa.is_empty() { tr(i.origem).to_string() } else { i.empresa.clone() }) }
    }).collect());
    q.nota = tr(if q.linhas.is_empty() { "Nada abre junto com o Windows." } else { "O que está ligado abre sozinho quando você entra no Windows." }).into();
    vec![q]
}
fn da_hora(d: &Dados) -> Vec<Bloco> {
    let h = &d.hora;
    vec![
        b("", vec![l("\u{E823}", tr("Agora"), Fim::Valor(h.agora.clone()), None).com(h.data.clone()), l("", tr("Acertar o relógio pela internet"), Fim::Botao("Acertar"), Some(Ordem::AcertarHora)).com(tr("O Windows pede a sua autorização"))]),
        b("", vec![l("", tr("Acertar sozinho"), Fim::Chave(h.sozinha), Some(Ordem::HoraSozinha(!h.sozinha))), l("", tr("Fuso"), Fim::Lista(h.nome.clone()), Some(Ordem::Fuso)), l("", tr("Relógio de 24 horas"), Fim::Chave(h.de_24), Some(Ordem::De24(!h.de_24)))]),
        b("No Windows", vec![fora("Mudar a data e a hora à mão", "\0dateandtime"), fora("Idioma e região", "regionlanguage")]),
    ]
}
fn das_impressoras(d: &Dados) -> Vec<Bloco> {
    let mut q = b("", d.impressoras.iter().map(|p| {
        let nota = [if p.padrao { tr("Padrão").into() } else { String::new() }, if p.parada { tr("Parada ou desligada").into() } else { String::new() }, match p.fila { 0 => String::new(), 1 => tr("1 documento na fila").into(), n => trf("{0} documentos na fila", &[&n.to_string()]) }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        Linha { do_simbolo: Some(Ordem::Fila(p.nome.clone())), luz: p.padrao.then_some(VERDE), ..l("\u{E749}", p.nome.clone(), Fim::Botao(if p.padrao { "Ver fila" } else { "Usar sempre" }), Some(if p.padrao { Ordem::Fila(p.nome.clone()) } else { Ordem::Padrao(p.nome.clone()) })).com(if nota.is_empty() { tr("Pronta").into() } else { nota }) }
    }).collect());
    q.nota = if q.linhas.is_empty() { tr("Nenhuma impressora.") } else { "" }.into();
    let mut v = vec![q, b("Adicionar", vec![l("\u{E710}", tr("Adicionar uma impressora"), Fim::Botao("Procurar"), Some(Ordem::NovoPapel))])];
    if !d.impressoras.is_empty() { v.push(b("Remover", d.impressoras.iter().map(|p| l("", p.nome.clone(), Fim::Botao(if d.tirar_papel == p.nome { "Remover mesmo" } else { "Remover" }), Some(Ordem::TirarPapel(p.nome.clone())))).collect())); }
    v.push(b("No Windows", vec![fora("Mais opções de impressão", "\0printers")]));
    v
}
fn das_novas(d: &Dados) -> Vec<Bloco> {
    let n = &d.novas;
    let nota = if n.procurando { tr("Procurando… pode levar um minuto").into() } else { match n.lista.as_ref().map(Vec::len) { None => tr("Só mostra o que falta: nada é baixado por aqui").into(), Some(0) => tr("O Windows está em dia").into(), Some(1) => tr("1 atualização para instalar").into(), Some(q) => trf("{0} atualizações para instalar", &[&q.to_string()]) } };
    let mut v = vec![b("", vec![l("\u{E895}", tr("Atualizações do Windows"), if n.procurando { Fim::Nada } else { Fim::Botao("Procurar") }, (!n.procurando).then_some(Ordem::ProcurarNovas)).com(nota)])];
    if n.reiniciar { v.push(b("", vec![Linha { luz: Some(AMARELO), ..l("\u{E777}", tr("Falta reiniciar"), Fim::Nada, None).com(tr("Uma atualização termina quando o computador reiniciar")) }])); }
    if let Some(x) = n.lista.as_ref().filter(|x| !x.is_empty()) { v.push(b("Para instalar", x.iter().map(|t| l("", t.clone(), Fim::Nada, None)).collect())); }
    v.push(b("No Windows", vec![fora("Instalar, pausar e ver o histórico", "\0windowsupdate")]));
    v
}
fn do_computador(d: &Dados) -> Vec<Bloco> {
    let gb = |n: u64| crate::info::curto(n);
    vec![
        b("", d.computador.iter().map(|(n, v)| l("", n.clone(), Fim::Valor(v.clone()), None)).chain([l("", tr("Copiar estas informações"), Fim::Botao("Copiar"), Some(Ordem::Copiar))]).collect()),
        b("Discos", d.discos.iter().map(|(n, total, livre)| l("\u{EDA2}", n.clone(), Fim::Valor(trf("{0} livres de {1}", &[&gb(*livre), &gb(*total)])), None)).collect()),
        b("No Windows", vec![fora("Limpar espaço no disco", "storagesense"), fora("Mudar o nome do computador", "\0about")]),
    ]
}
fn do_windows() -> Vec<Bloco> {
    let mut v = vec![
        b("Conta e segurança", vec![fora("Sua conta", "yourinfo"), fora("Senha, PIN e digital", "signinoptions"), fora("Privacidade e permissões", "privacy"), fora("Segurança do Windows", "windowsdefender")]),
        b("Sistema", vec![fora("Recuperação", "recovery"), fora("Idioma e região", "regionlanguage"), fora("Notificações", "notifications"), fora("Modo de jogo", "gaming-gamemode")]),
        b("Aparelhos", vec![fora("Touchpad", "\0mousetouchpad"), fora("Teclado e digitação", "typing"), fora("Acessibilidade", "easeofaccess")]),
        b("", vec![fora("Todas as Configurações do Windows", "")]),
    ];
    v.insert(3, b("Painel de Controle", CLASSICAS.iter().enumerate().map(|(n, c)| l("", tr(c.0), Fim::Fora, Some(Ordem::Classica(n)))).collect()));
    v.last_mut().unwrap().nota = tr("Estas ainda abrem a janela do Windows.").into();
    v
}

// ---- As listas ----

/// O texto de cada opcao e qual esta em uso.
pub fn lista(o: &Ordem, d: &Dados) -> (Vec<String>, Option<usize>) {
    let de = |s: u32| (TEMPOS.iter().map(|s| por_extenso(*s)).collect(), TEMPOS.iter().position(|t| *t == s));
    match o { Ordem::Plano => (d.planos.iter().map(|p| p.1.clone()).collect(), d.planos.iter().position(|p| p.0 == d.plano)), Ordem::Apagar(b) => de(d.tempos.apagar[*b as usize]), Ordem::Dormir(b) => de(d.tempos.dormir[*b as usize]),
        Ordem::Rodinha => (LINHAS.map(linhas_de).to_vec(), LINHAS.iter().position(|n| *n == d.mouse.linhas)), Ordem::Duplo => (DUPLOS.map(|x| tr(x.1).into()).to_vec(), Some(duplo_de(d.mouse.duplo))), Ordem::Espera => (ESPERAS.map(|x| tr(x).into()).to_vec(), Some(d.mouse.espera.min(3) as usize)),
        Ordem::ModoIp => (vec![tr("Automático").into(), tr("Fixo, no endereço de agora").into()], d.endereco.as_ref().map(|e| !e.automatico as usize)), Ordem::Dns => (DNS.iter().map(|x| tr(x.0).into()).collect(), d.endereco.as_ref().and_then(sistema::qual_dns)),
        Ordem::Destaque => (DESTAQUES.iter().map(|x| tr(x.0).into()).collect(), DESTAQUES.iter().position(|x| x.1 == d.destaque)), Ordem::Fuso => (sistema::perto(&d.hora.fuso).into_iter().map(|f| f.1).collect(), Some(0)),
        _ => (vec![], None) }
}
/// Muda o desenho ja; a linha de fora faz o resto e a leitura seguinte confirma.
pub fn escolher(o: &Ordem, n: usize, d: &mut Dados) -> Option<Chegada2> {
    match o.clone() {
        Ordem::ModoIp => { let e = d.endereco.clone()?; if e.automatico == (n == 0) { return None; } Some(Box::new(move || sistema::por_ip(&e, n == 1))) }
        Ordem::Dns => { let e = d.endereco.clone()?; if sistema::qual_dns(&e) == Some(n) { return None; } Some(Box::new(move || sistema::por_dns(&e, n))) }
        Ordem::Destaque => { let c = DESTAQUES.get(n)?.1; d.destaque = c; Some(Box::new(move || sistema::por_destaque(c))) }
        Ordem::Fuso => { let f = sistema::perto(&d.hora.fuso).into_iter().nth(n)?; if f.0 == d.hora.fuso { return None; } (d.hora.fuso, d.hora.nome) = f.clone(); Some(Box::new(move || sistema::por_fuso(&f.0))) }
        Ordem::Plano => { let g = d.planos.get(n)?.0; d.plano = g; Some(Box::new(move || por_plano(g))) }
        Ordem::Apagar(b) => { let s = *TEMPOS.get(n)?; d.tempos.apagar[b as usize] = s; Some(Box::new(move || por_tempo(true, b, s))) }
        Ordem::Dormir(b) => { let s = *TEMPOS.get(n)?; d.tempos.dormir[b as usize] = s; Some(Box::new(move || por_tempo(false, b, s))) }
        Ordem::Rodinha => { let q = *LINHAS.get(n)?; d.mouse.linhas = q; Some(Box::new(move || certo(por_sistema(SPI_SETWHEELSCROLLLINES, if q == 0 { u32::MAX } else { q }, None)))) }
        Ordem::Duplo => { let q = DUPLOS.get(n)?.0; d.mouse.duplo = q; Some(Box::new(move || certo(por_sistema(SPI_SETDOUBLECLICKTIME, q, None)))) }
        Ordem::Espera => { let q = n.min(3) as u32; d.mouse.espera = q; Some(Box::new(move || certo(por_sistema(SPI_SETKEYBOARDDELAY, q, None)))) }
        _ => None,
    }
}
/// O que fazer fora da linha das janelas. O texto e o que deu errado; vazio: deu certo.
pub type Chegada2 = Box<dyn FnOnce() -> String + Send>;
const RECUSOU: &str = "O Windows não aceitou essa mudança.";
fn certo(sim: bool) -> String { if sim { String::new() } else { tr(RECUSOU).into() } }
/// O mesmo para um toque comum.
pub fn tocar(o: Ordem, d: &mut Dados) -> Option<Chegada2> {
    let ok = |f: Box<dyn FnOnce() + Send>| -> Option<Chegada2> { Some(Box::new(move || { f(); String::new() })) };
    match o {
        Ordem::SemFio(s) => { d.radios.sem_fio = Some(s); ok(Box::new(move || redes::por_sem_fio(s))) }
        Ordem::Aviao(s) => { d.radios.aviao = Some(s); ok(Box::new(move || redes::por_aviao(s))) }
        Ordem::Dentes(s) => { d.radios.dentes = Some(s); ok(Box::new(move || redes::por_dentes(s))) }
        Ordem::Rede(n) => {
            let s = d.sinais.iter().find(|s| s.nome == n)?.clone();
            if !s.conhecida() && !s.simples() { return Some(Box::new(|| tr("Esta rede pede usuário ou certificado: conecte pela barra do Windows.").into())); }
            if !s.conhecida() && s.pede_senha() { d.senha = if d.senha.as_ref().is_some_and(|x| x.0 == n) { None } else { Some((n, String::new())) }; return None; }
            d.senha = None; d.ligando = n;
            Some(Box::new(move || if redes::ligar_rede(&s, "", true) { String::new() } else { trf("Não deu para conectar em {0}.", &[&s.nome]) }))
        }
        Ordem::Entrar => {
            let (n, senha) = d.senha.clone()?;
            // O menor tamanho que uma rede aceita.
            if senha.chars().count() < 8 { return Some(Box::new(|| tr("A senha tem pelo menos 8 letras.").into())); }
            let s = d.sinais.iter().find(|s| s.nome == n)?.clone();
            d.senha = None; d.ligando = n;
            Some(Box::new(move || if redes::ligar_rede(&s, &senha, true) { String::new() } else { trf("Não deu para conectar em {0}. Confira a senha.", &[&s.nome]) }))
        }
        // A resposta da placa leva uns 3 segundos.
        Ordem::Atualizar => { d.buscando = true; ok(Box::new(|| { redes::procurar(); std::thread::sleep(std::time::Duration::from_secs(3)); })) }
        Ordem::SairDaRede => ok(Box::new(redes::desligar_rede)),
        Ordem::Esquecer(p) => ok(Box::new(move || redes::esquecer(&p))),
        Ordem::Fone(id, liga) => { d.mexendo = Some((id, liga)); Some(Box::new(move || {
            let foi = som::ligar_fone(id, liga);
            // O aparelho leva um instante para responder.
            if foi { std::thread::sleep(std::time::Duration::from_millis(1500)); }
            if foi { String::new() } else { tr("O aparelho não respondeu.").into() }
        })) }
        Ordem::Procurar(s) => { d.procurando = s; if s { d.perto.clear(); Some(Box::new(|| if redes::procurar_aparelhos() { String::new() } else { tr("O Bluetooth não respondeu.").into() })) } else { ok(Box::new(redes::parar_de_procurar)) } }
        Ordem::Parear(id) => { if !d.pareando.is_empty() { return None; } d.pareando = id.clone(); Some(Box::new(move || redes::parear(&id))) }
        Ordem::Codigo(s) => { d.codigo = None; ok(Box::new(move || redes::responder(s))) }
        // O primeiro toque so pergunta.
        Ordem::Remover(id) => { if d.tirar != Some(id) { d.tirar = Some(id); return None; } d.tirar = None; Some(Box::new(move || if redes::remover(id) { String::new() } else { tr("O Windows não removeu o aparelho.").into() })) }
        Ordem::Vpn(n, s) => Some(Box::new(move || sistema::vpn(&n, s))),
        Ordem::De24(s) => { d.hora.de_24 = s; Some(Box::new(move || sistema::por_24(s))) }
        Ordem::HoraSozinha(s) => Some(Box::new(move || sistema::hora_sozinha(s))), Ordem::AcertarHora => Some(Box::new(sistema::acertar_hora)),
        Ordem::Padrao(n) => { for p in &mut d.impressoras { p.padrao = p.nome == n; } Some(Box::new(move || sistema::usar_impressora(&n))) }
        Ordem::Fila(n) => Some(Box::new(move || sistema::fila(&n))), Ordem::NovoPapel => Some(Box::new(sistema::nova_impressora)),
        // O primeiro toque so pergunta.
        Ordem::TirarPapel(n) => { if d.tirar_papel != n { d.tirar_papel = n; return None; } d.tirar_papel.clear(); Some(Box::new(move || sistema::tirar_impressora(&n))) }
        Ordem::ProcurarNovas => { if d.novas.procurando { return None; } d.novas.procurando = true; Some(Box::new(sistema::procurar_atualizacoes)) }
        Ordem::Classica(n) => Some(Box::new(move || sistema::classica(n))),
        Ordem::Precisao(s) => { d.mouse.precisao = s; Some(Box::new(move || { let mut v: [i32; 3] = if s { [6, 10, 1] } else { [0; 3] }; certo(por_sistema(SPI_SETMOUSE, 0, Some(v.as_mut_ptr() as *mut _))) })) }
        Ordem::Trocado(s) => { d.mouse.trocado = s; Some(Box::new(move || certo(por_sistema(SPI_SETMOUSEBUTTONSWAP, s as u32, None)))) }
        Ordem::Mudo => { if let Some(g) = &mut d.geral { g.1 = !g.1; } ok(Box::new(som::mudo_geral)) }
        Ordem::Saida(id) => { for s in &mut d.saidas { s.atual = s.id == id; } Some(Box::new(move || certo(crate::tv::som::usar(&id)))) }
        Ordem::Entrada(id) => { for s in &mut d.entradas { s.atual = s.id == id; } Some(Box::new(move || certo(crate::tv::som::usar(&id)))) }
        Ordem::MudoPrograma(e, m) => { for p in &mut d.programas { if p.exe == e { p.mudo = m; } } ok(Box::new(move || som::mudo_programa(&e, m))) }
        Ordem::Claro(c) => { d.claro = c; Some(Box::new(move || certo(gravar_tema("AppsUseLightTheme", c) && gravar_tema("SystemUsesLightTheme", c)))) }
        Ordem::Vidro(v) => { d.vidro = v; Some(Box::new(move || certo(gravar_tema("EnableTransparency", v)))) }
        Ordem::Junto(n, s) => { let i = d.inicio.get_mut(n)?; i.ligado = s; let c = i.chave.clone(); Some(Box::new(move || inicio::mudar(&c, s).err().unwrap_or_default())) }
        Ordem::Desinstalar(c) => { let a = d.apps.iter().find(|a| a.chave == c)?.como.clone(); Some(Box::new(move || desinstalar(&a))) }
        _ => None,
    }
}
/// Onde a barra esta agora.
pub fn valor(o: &Ordem, d: &Dados) -> Option<f32> {
    match o { Ordem::Volume => d.geral.map(|g| g.0), Ordem::VolumeEntrada => d.entrada.map(|g| g.0), Ordem::Programa(e) => d.programas.iter().find(|x| x.exe == *e).map(|x| x.nivel), Ordem::Ponteiro => Some((d.mouse.velocidade.max(1) - 1) as f32 / 19.0), Ordem::Repeticao => Some(d.mouse.repete as f32 / 31.0), _ => None }
}
/// Quanto cada seta do teclado anda.
pub fn passo(o: &Ordem) -> f32 { match o { Ordem::Ponteiro => 1.0 / 19.0, Ordem::Repeticao => 1.0 / 31.0, _ => 0.02 } }
/// Uma barra arrastada: o desenho ja, e o som em seguida.
pub fn arrastar(o: &Ordem, v: f32, d: &mut Dados) -> Option<Box<dyn FnOnce() + Send>> {
    let novo = (v, false);
    match o.clone() {
        Ordem::Volume => { d.geral = Some(novo); Some(Box::new(move || som::por_geral(v))) }
        Ordem::VolumeEntrada => { d.entrada = Some(novo); Some(Box::new(move || som::por_entrada(v))) }
        // So quando muda de verdade: sao poucos degraus.
        Ordem::Ponteiro => { let q = (v * 19.0).round() as u32 + 1; if d.mouse.velocidade == q { return None; } d.mouse.velocidade = q; Some(Box::new(move || { por_sistema(SPI_SETMOUSESPEED, 0, Some(q as usize as *mut _)); })) }
        Ordem::Repeticao => { let q = (v * 31.0).round() as u32; if d.mouse.repete == q { return None; } d.mouse.repete = q; Some(Box::new(move || { por_sistema(SPI_SETKEYBOARDSPEED, q, None); })) }
        Ordem::Programa(e) => { for p in &mut d.programas { if p.exe == e { (p.nivel, p.mudo) = novo; } } Some(Box::new(move || som::por_programa(&e, v))) }
        _ => None,
    }
}
pub fn informacoes(d: &Dados) -> String { d.computador.iter().map(|(a, b)| format!("{a}: {b}\r\n")).collect() }

// ---- Aparencia ----

const TEMA: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
fn gravar_tema(nome: &str, v: bool) -> bool {
    let n = v as u32;
    unsafe {
        let foi = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(TEMA), &HSTRING::from(nome), REG_DWORD.0, Some(&n as *const _ as *const _), 4).is_ok();
        // Os programas abertos trocam na hora. Um travado nao segura os outros.
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").0 as isize), SMTO_ABORTIFHUNG, 200, None);
        foi
    }
}

// ---- Mouse e teclado ----

fn rato() -> Rato {
    let l = |q: SYSTEM_PARAMETERS_INFO_ACTION| { let mut n = 0u32; unsafe { let _ = SystemParametersInfoW(q, 0, Some(&mut n as *mut _ as *mut _), Default::default()); } n };
    let mut m = [0i32; 3];
    unsafe { let _ = SystemParametersInfoW(SPI_GETMOUSE, 0, Some(m.as_mut_ptr() as *mut _), Default::default()); }
    let linhas = l(SPI_GETWHEELSCROLLLINES);
    Rato { velocidade: l(SPI_GETMOUSESPEED).clamp(1, 20), precisao: m[2] != 0, linhas: if linhas > 100 { 0 } else { linhas }, trocado: unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0, duplo: unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }, repete: l(SPI_GETKEYBOARDSPEED), espera: l(SPI_GETKEYBOARDDELAY) }
}
/// Vale na hora e continua depois de reiniciar.
fn por_sistema(q: SYSTEM_PARAMETERS_INFO_ACTION, n: u32, p: Option<*mut core::ffi::c_void>) -> bool { unsafe { SystemParametersInfoW(q, n, p, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok() } }

// ---- Energia ----

const VIDEO: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99); const APAGAR: GUID = GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e);
const SONO: GUID = GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20); const DORMIR: GUID = GUID::from_u128(0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da);
fn plano() -> GUID { unsafe { let mut p: *mut GUID = std::ptr::null_mut(); if PowerGetActiveScheme(None, &mut p).is_err() || p.is_null() { return GUID::zeroed(); } let g = *p; let _ = LocalFree(Some(HLOCAL(p as *mut _))); g } }
fn planos() -> Vec<(GUID, String)> {
    (0..32).map_while(|i| unsafe {
        let (mut g, mut n) = (GUID::zeroed(), 16u32);
        PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut g as *mut _ as *mut u8), &mut n).is_ok().then(|| { let (mut b, mut n) = ([0u16; 256], 512u32); let _ = PowerReadFriendlyName(None, Some(&g), None, None, Some(b.as_mut_ptr() as *mut u8), &mut n); (g, crate::ajustes::de_largo(&b)) })
    }).filter(|p| !p.1.is_empty()).collect()
}
fn tempos() -> Tempos {
    let p = plano();
    let l = |s: &GUID, q: &GUID| unsafe { let (mut a, mut b) = (0, 0); let _ = PowerReadACValueIndex(None, Some(&p), Some(s), Some(q), &mut a); let _ = PowerReadDCValueIndex(None, Some(&p), Some(s), Some(q), &mut b); [a, b] };
    Tempos { apagar: l(&VIDEO, &APAGAR), dormir: l(&SONO, &DORMIR) }
}
fn por_plano(g: GUID) -> String { certo(unsafe { PowerSetActiveScheme(None, Some(&g)) }.is_ok()) }
fn por_tempo(tela: bool, bateria: bool, s: u32) -> String {
    let (p, (a, q)) = (plano(), if tela { (VIDEO, APAGAR) } else { (SONO, DORMIR) });
    unsafe {
        let foi = if bateria { WIN32_ERROR(PowerWriteDCValueIndex(None, &p, Some(&a), Some(&q), s)) } else { PowerWriteACValueIndex(None, &p, Some(&a), Some(&q), s) };
        // So vale depois de reafirmar o plano.
        certo(foi.is_ok() && PowerSetActiveScheme(None, Some(&p)).is_ok())
    }
}

// ---- Aplicativos ----

const LISTA: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"; const LISTA32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
fn apps() -> Vec<App> {
    use crate::task::comum::{reg_dword, reg_texto};
    let mut v: Vec<App> = vec![];
    for (raiz, onde) in [(HKEY_CURRENT_USER, LISTA), (HKEY_LOCAL_MACHINE, LISTA), (HKEY_LOCAL_MACHINE, LISTA32)] {
        for c in inicio::subchaves(raiz, onde) {
            let k = format!("{onde}\\{c}");
            let t = |n: &str| reg_texto(raiz, &k, n).trim().to_string();
            let (nome, tira) = (t("DisplayName"), t("UninstallString"));
            // Como o Windows: pecas do sistema e atualizacoes nao aparecem.
            if nome.is_empty() || tira.is_empty() || reg_dword(raiz, &k, "SystemComponent") == Some(1) || !t("ParentKeyName").is_empty() || !t("ReleaseType").is_empty() { continue; }
            // Um pacote do Windows Installer abre para reparar: o pedido vira o de remover.
            let como = Como::Comando(if reg_dword(raiz, &k, "WindowsInstaller") == Some(1) && c.starts_with('{') { format!("MsiExec.exe /X{c}") } else { inicio::expandir(&tira) });
            let a = App { chave: format!("{}|{k}", if raiz == HKEY_CURRENT_USER { "U" } else { "M" }), empresa: t("Publisher"), versao: t("DisplayVersion"), kb: reg_dword(raiz, &k, "EstimatedSize").unwrap_or(0) as u64, nome, como };
            if !v.iter().any(|b| b.nome == a.nome && b.versao == a.versao) { v.push(a); }
        }
    }
    let _ = (|| -> windows::core::Result<()> {
        use windows::ApplicationModel::PackageSignatureKind;
        for p in windows::Management::Deployment::PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())? {
            let Ok(id) = p.Id() else { continue };
            if p.IsFramework().unwrap_or(true) || p.IsResourcePackage().unwrap_or(true) || p.SignatureKind().unwrap_or(PackageSignatureKind::System) == PackageSignatureKind::System { continue; }
            let nome = p.DisplayName().map(|n| n.to_string()).unwrap_or_default();
            if nome.is_empty() || nome.starts_with("ms-resource") { continue; }
            // Um pacote sem nada para abrir e peca de outro.
            if p.GetAppListEntries().and_then(|l| l.Size()).unwrap_or(0) == 0 { continue; }
            let n = id.Version().map(|v| format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision)).unwrap_or_default();
            v.push(App { chave: format!("P|{}", id.FamilyName()?), nome, empresa: p.PublisherDisplayName().map(|n| n.to_string()).unwrap_or_default(), versao: n, kb: 0, como: Como::Pacote(id.FullName()?.to_string()) });
        }
        Ok(())
    })();
    v.sort_by_cached_key(|a| plano_de_busca(&a.nome));
    v
}
/// O icone de um: do arquivo que o registro aponta, ou do pacote.
pub fn icone(chave: &str) -> Option<Arc<crate::task::icones::Icone>> {
    let (tipo, resto) = chave.split_once('|')?;
    if tipo == "P" { return inicio::do_pacote(resto)?.icone; }
    let raiz = if tipo == "U" { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE };
    let t = |n: &str| inicio::expandir(crate::task::comum::reg_texto(raiz, resto, n).trim());
    let c = t("DisplayIcon");
    // "C:\x\y.exe,0"
    let c = c.rsplit_once(',').filter(|x| x.1.trim().trim_start_matches('-').parse::<u32>().is_ok()).map_or(c.as_str(), |x| x.0).trim().trim_matches('"').to_string();
    let c = if std::path::Path::new(&c).is_file() { c } else { inicio::programa(&t("UninstallString")) };
    if !std::path::Path::new(&c).is_file() { return None; }
    crate::task::icones::ler(&c).icone
}
fn desinstalar(c: &Como) -> String {
    match c {
        Como::Comando(l) => { let a = inicio::Abre::comando(l); if crate::task::acoes::executar(&a.o_que, &a.com, false) { String::new() } else { tr("O desinstalador não abriu.").into() } }
        Como::Pacote(p) => (|| -> windows::core::Result<()> { windows::Management::Deployment::PackageManager::new()?.RemovePackageAsync(&HSTRING::from(p))?.join().map(|_| ()) })().map_or_else(|e| e.message().trim().to_string(), |_| String::new()),
    }
}

// ---- Este computador ----

fn computador() -> Vec<(String, String)> {
    let mut v = crate::info::do_computador();
    let mut placas: Vec<String> = vec![];
    unsafe {
        use windows::Win32::Graphics::Dxgi::*;
        if let Ok(f) = CreateDXGIFactory1::<IDXGIFactory1>() { for i in 0.. { let Ok(a) = f.EnumAdapters1(i) else { break }; let Ok(q) = a.GetDesc1() else { continue }; let n = crate::ajustes::de_largo(&q.Description).trim().to_string(); if q.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 && !placas.contains(&n) { placas.push(n); } } }
    }
    if !placas.is_empty() { v.push((tr("Vídeo").into(), placas.join(" · "))); }
    let m = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } / 60_000;
    v.push((tr("Ligado há").into(), match (m / 1440, m / 60 % 24, m % 60) { (0, 0, m) => trf("{0} min", &[&m.to_string()]), (0, h, m) => trf("{0} h {1} min", &[&h.to_string(), &m.to_string()]), (d, h, _) => trf("{0} d {1} h", &[&d.to_string(), &h.to_string()]) }));
    v
}
fn discos() -> Vec<(String, u64, u64)> {
    use windows::Win32::Storage::FileSystem::*;
    let m = unsafe { GetLogicalDrives() };
    (0..26u32).filter(|i| m >> i & 1 == 1).filter_map(|i| unsafe {
        let r = format!("{}:\\", (b'A' + i as u8) as char);
        let l = largo(&r);
        // So os de dentro e os de USB: um da rede fora do ar levaria segundos.
        if !matches!(GetDriveTypeW(PCWSTR(l.as_ptr())), 2 | 3) { return None; }
        let (mut livre, mut total, mut n) = (0, 0, [0u16; 64]);
        GetDiskFreeSpaceExW(PCWSTR(l.as_ptr()), None, Some(&mut total), Some(&mut livre)).ok()?;
        let _ = GetVolumeInformationW(PCWSTR(l.as_ptr()), Some(&mut n), None, None, None, None);
        let n = crate::ajustes::de_largo(&n);
        Some((format!("{} ({}:)", if n.is_empty() { tr("Disco local") } else { &n }, &r[..1]), total, livre))
    }).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test] fn impressora_so_sai_na_segunda_vez() {
        let p = |n: &str, padrao| Impressora { nome: n.into(), padrao, fila: 0, parada: false };
        let mut d = Dados { impressoras: vec![p("A", true), p("B", false)], ..nada() };
        assert!(tocar(Ordem::TirarPapel("B".into()), &mut d).is_none() && tocar(Ordem::TirarPapel("A".into()), &mut d).is_none() && d.tirar_papel == "A");
        assert!(tocar(Ordem::TirarPapel("A".into()), &mut d).is_some() && d.tirar_papel.is_empty());
        let _ = tocar(Ordem::Padrao("B".into()), &mut d); assert!(d.impressoras[1].padrao && !d.impressoras[0].padrao);
        assert!(tocar(Ordem::ProcurarNovas, &mut d).is_some() && tocar(Ordem::ProcurarNovas, &mut d).is_none());
    }
    #[test] fn redes_a_cada_dez_segundos() {
        let quando = |v: Vez| (0..=20).filter(|n| vez(Rede, *n) == v).map(|n| n as f32 * 2.5).collect::<Vec<_>>();
        assert_eq!((quando(Vez::Procura), quando(Vez::Le)), (vec![0.0, 10.0, 20.0, 30.0, 40.0, 50.0], vec![2.5, 12.5, 22.5, 32.5, 42.5]));
        assert!((1..9).all(|n| vez(Som, n) == Vez::Le));
        let mut d = Dados { radios: redes::Radios { sem_fio: Some(true), ..Default::default() }, ..nada() };
        let ponta = |d: &Dados| montar(Rede, d).into_iter().find(|b| b.titulo == "Redes").unwrap().ponta.unwrap().1;
        assert_eq!(ponta(&d), Some(Ordem::Atualizar));
        assert!(tocar(Ordem::Atualizar, &mut d).is_some() && d.buscando && ponta(&d).is_none());
    }
    #[test] fn luz_dos_aparelhos() {
        let (um, dois) = (GUID::from_u128(1), GUID::from_u128(2));
        let p = |id, ligado| redes::Pareado { id, ligado, simbolo: "\u{E7F6}", nome: "Fone".into(), bateria: None };
        let mut d = Dados { radios: redes::Radios { dentes: Some(true), ..Default::default() }, pareados: vec![p(um, true), p(dois, false)], ..nada() };
        let luzes = |d: &Dados| montar(Dentes, d).into_iter().find(|b| b.titulo == "Aparelhos").unwrap().linhas.iter().map(|l| l.luz).collect::<Vec<_>>();
        assert_eq!(luzes(&d), [Some(VERDE), None]);
        let _ = tocar(Ordem::Fone(dois, true), &mut d);
        assert_eq!(luzes(&d), [Some(VERDE), Some(AMARELO)]);
        // Ligou antes de o pedido terminar: ja vale o verde.
        d.pareados[1].ligado = true;
        assert_eq!(luzes(&d), [Some(VERDE), Some(VERDE)]);
        let _ = tocar(Ordem::Fone(um, false), &mut d);
        assert_eq!(luzes(&d), [None, Some(VERDE)]);
    }
    fn nada() -> Dados { Dados { lidas: PAGINAS.iter().map(|p| p.0).collect(), ..Default::default() } }
    #[test] fn enderecos_do_windows() {
        assert_eq!((de_endereco("ms-settings:"), de_endereco("ms-settings:sound"), de_endereco("ms-settings:About")), (Some(None), Some(Some(Som)), Some(Some(Sobre))));
        assert_eq!((de_endereco("ms-settings:recovery"), de_endereco("calc"), de_endereco("ms-settings:defaultapps?registeredAppUser=MacView")), (None, None, None));
    }
    #[test] fn nenhuma_pagina_fica_vazia() {
        let d = nada();
        for (p, ..) in PAGINAS { if p.em_lista() { let v = montar(p, &d); assert!(v.iter().any(|b| !b.linhas.is_empty() || !b.nota.is_empty()), "{p:?}"); assert!(!montar(p, &Dados::default()).is_empty()); } }
    }
    #[test] fn tempos_por_extenso() { assert_eq!([0, 60, 300, 3600, 7200, 45, 5400].map(por_extenso), ["Nunca", "1 minuto", "5 minutos", "1 hora", "2 horas", "45 segundos", "90 minutos"]); }
    #[test] fn acha_sem_acento() {
        let a = |n: &str, e: &str| App { chave: n.into(), nome: n.into(), empresa: e.into(), versao: String::new(), kb: 0, como: Como::Comando(String::new()) };
        let mut d = Dados { apps: vec![a("Gravação Fácil", "Ação"), a("Notas", "Outra")], ..nada() };
        d.filtro = "gravacao".into(); assert_eq!(filtrados(&d).len(), 1);
        d.filtro = "outra".into(); assert_eq!(filtrados(&d)[0].nome, "Notas");
        d.filtro = "zzz".into(); assert!(montar(Apps, &d)[1].nota.contains("zzz"));
    }
    #[test] fn mouse_e_teclado() {
        let mut d = Dados { mouse: Rato { velocidade: 10, linhas: 3, duplo: 480, ..Default::default() }, ..nada() };
        // Cada ponta da barra e uma ponta do Windows, e andar menos de um degrau nao mexe em nada.
        assert!(arrastar(&Ordem::Ponteiro, 1.0, &mut d).is_some() && d.mouse.velocidade == 20 && arrastar(&Ordem::Ponteiro, 0.99, &mut d).is_none());
        assert!(arrastar(&Ordem::Ponteiro, 0.0, &mut d).is_some() && d.mouse.velocidade == 1 && valor(&Ordem::Ponteiro, &d) == Some(0.0));
        assert_eq!((lista(&Ordem::Duplo, &d).1, lista(&Ordem::Rodinha, &d).1), (Some(2), Some(2)));
        escolher(&Ordem::Rodinha, 8, &mut d); assert_eq!((d.mouse.linhas, linhas_de(0)), (0, "Uma página".to_string()));
        for o in [Ordem::Rodinha, Ordem::Duplo, Ordem::Espera] { assert!(o.abre_lista() && lista(&o, &d).0.len() >= 4); }
        let r = rato(); assert!((1..=20).contains(&r.velocidade) && r.duplo > 0 && r.repete <= 31 && r.espera <= 3, "{r:?}");
    }
    #[test] fn remover_pergunta_antes() {
        let p = redes::Pareado { nome: "Fone".into(), id: GUID::from_u128(7), ligado: true, simbolo: "\u{E7F6}", bateria: None };
        let mut d = Dados { pareados: vec![p], perto: vec![redes::Novo { id: "x".into(), nome: "Teclado".into(), simbolo: "\u{E92E}" }], ..nada() };
        d.radios.dentes = Some(true);
        assert!(tocar(Ordem::Remover(GUID::from_u128(7)), &mut d).is_none() && d.tirar.is_some());
        let botoes = |d: &Dados| montar(Dentes, d).into_iter().flat_map(|b| b.linhas).filter_map(|l| if let Fim::Botao(t) = l.fim { Some(t) } else { None }).collect::<Vec<_>>();
        assert!(botoes(&d).contains(&"Remover mesmo") && botoes(&d).contains(&"Procurar"));
        assert!(tocar(Ordem::Remover(GUID::from_u128(7)), &mut d).is_some());
        // Um de cada vez, e o codigo so se confirma quando o aparelho pede.
        assert!(tocar(Ordem::Parear("x".into()), &mut d).is_some() && tocar(Ordem::Parear("y".into()), &mut d).is_none());
        d.codigo = Some(redes::Codigo { numero: "123456".into(), confirma: true }); assert!(botoes(&d).contains(&"É o mesmo"));
        d.codigo = Some(redes::Codigo { numero: "123456".into(), confirma: false }); assert!(!botoes(&d).contains(&"É o mesmo"));
    }
    #[test] fn rede_nova_pede_senha() {
        let s = redes::Sinal { nome: "Casa".into(), segura: true, jeito: 7, forca: 80, ..Default::default() };
        let mut d = Dados { sinais: vec![s], ..nada() };
        d.radios.sem_fio = Some(true);
        assert!(tocar(Ordem::Rede("Casa".into()), &mut d).is_none());
        assert!(montar(Rede, &d).iter().any(|b| b.linhas.iter().any(|l| l.fim == Fim::Senha)));
        // Curta demais: avisa, e nada muda.
        d.senha = Some(("Casa".into(), "123".into()));
        assert!(tocar(Ordem::Entrar, &mut d).unwrap()().contains('8') && d.senha.is_some());
    }
    /// So le.
    #[test] fn le_este_computador() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let mut d = Dados::default();
        for p in [Aparencia, Energia, Apps, Sobre] { let q = std::time::Instant::now(); ler(p)(&mut d); d.lidas.push(p); println!("{p:?} em {:?}", q.elapsed()); }
        assert!(d.planos.iter().any(|p| p.0 == d.plano), "{:?}", d.planos.len());
        assert!(d.apps.len() > 5 && !d.discos.is_empty() && d.computador.len() > 4);
        assert!(d.apps.iter().any(|a| matches!(a.como, Como::Pacote(_))) && d.apps.iter().any(|a| matches!(a.como, Como::Comando(_))));
        println!("{} aplicativos, {} planos, {:?}", d.apps.len(), d.planos.len(), d.tempos);
    }
}
