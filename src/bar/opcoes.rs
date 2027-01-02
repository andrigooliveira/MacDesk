//! Os Ajustes do MacBar e os do MacDesk, na janela de `central.rs`. Tudo vale na hora, na linha da barra; o arquivo so e gravado quando a mao para.
use super::{ajustes, copia, desenhos, dock, iniciar, nomes, tecla, topo, trocar};
use crate::casa::{self, Pedido};
use crate::central::{self, App, LINHA, Secao, TOPO};
use crate::files::campo::{Campo, Fez};
use crate::files::escolher::Escolha;
use crate::idioma::{tr, trf};
use crate::json::J;
use crate::snap::peca::*;
use crate::tela::*;
use std::sync::Mutex;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

/// As tres ultimas sao as do MacDesk.
const ABAS: [(&str, &str); 12] = [("Geral", "gear"), ("Iniciar", "start"), ("Visual do iniciar", "plate"), ("Dock", "dock"), ("Visual da dock", "palette"), ("Uso da dock", "cursor"), ("Barra", "menu"), ("Visual da barra", "brush"), ("Atalhos", "keyboard"), ("Área de trabalho", "desktop"), ("Módulos", "apps"), ("Atualização", "restart")];
const DO_BAR: usize = 9;
const CORES: [(&str, u32); 8] = [("Automática", 0), ("Preto", 0xFF000000), ("Branco", 0xFFFFFFFF), ("Azul", 0xFF0A84FF), ("Roxo", 0xFFBF5AF2), ("Rosa", 0xFFFF375F), ("Laranja", 0xFFFF9F0A), ("Verde", 0xFF30D158)];
const VELOZ: [(&str, f32); 4] = [("Suave", 500.0), ("Normal", 300.0), ("Rápida", 200.0), ("Relâmpago", 120.0)];
const GENIOS: [&str; 3] = ["GenieOpenTime", "GenieMinimizeTime", "GenieCloseTime"];
/// O preto da dock nao e puro, para nao sumir em um papel de parede preto.
fn preto(c: &str) -> &'static str { if matches!(c, "ShelfColor" | "IndicatorColor") { "#101012" } else { "#000000" } }
fn valor_da_cor(c: &str, n: usize) -> String { match n { 0 => "Auto".into(), 1 => preto(c).into(), n => format!("#{:06X}", CORES[n].1 & 0xFFFFFF) } }

// ---- Modelos prontos e o de fabrica ----

const DOCK: &[&str] = &["IconSize", "Magnification", "Spacing", "Thickness", "EndSpace", "EdgeGap", "CornerRadius", "Reach", "Blur", "ShelfOpacity", "ShelfColor", "ShowShelfBorder", "Indicator", "IndicatorColor", "IconPlate", "DimClosed", "ShowDivider"];
const DOCK_RESTO: &[&str] = &["DockHiding", "IconPack", "Alignment", "ShowStart", "ShowTrash", "ShowRunning", "ShowNames", "ShowBadges", "DockEverywhere", "ShowWithStart", "SlideTime", "HideDelay", "ClickActive", "MiddleClickOpens", "Bounce", "LockDock", "WindowPreviews", "PreviewDelay", "WindowPeek", "PeekDelay", "Genie", "GenieOpenTime", "GenieMinimizeTime", "GenieCloseTime"];
const BARRA: &[&str] = &["BarHeight", "BarScale", "BarSpacing", "BarEnds", "BarColor", "BarOpacity", "BarBlur", "BarLine", "BarInk"];
const BARRA_RESTO: &[&str] = &["HideBar", "MergeAppMenus", "ShowTray", "ShowBluetooth", "ShowSearch", "ShowControlCenter", "ShowMediaTitle", "ShowSeconds", "BarSystem", "BarAppName", "BarEditMenu", "BarGoMenu", "BarWindowMenu", "BarNetwork", "BarVolume", "BarBattery", "BarMedia", "MediaHover", "MediaChars", "IslandNotices", "IslandMic", "BarDate", "Clock12"];
const INICIO: &[&str] = &["StartColumns", "StartHeight", "StartIcon", "StartSpacing", "StartNames", "StartText", "StartColor", "StartOpacity", "StartCorner", "StartFade"];
const INICIO_RESTO: &[&str] = &["StartPlace", "StartPage", "StartList", "StartRecents", "StartRecentCount", "StartAccount", "StartHome", "StartDocuments", "StartDownloads", "StartGear", "StartPower"];
const VIDRO: &[&str] = &["GlassTint", "GlassBlur", "GlassDepth", "GlassBezel", "GlassDispersion"];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum De { Dock, Barra, Inicio }
type Modelo = (&'static str, &'static [(&'static str, &'static str)]);
fn modelos(de: De) -> &'static [Modelo] {
    match de {
        De::Dock => &[("Mac", &[]), ("Compacta", &[("IconSize", "38"), ("Spacing", "6"), ("Thickness", "62"), ("EndSpace", "20"), ("EdgeGap", "4"), ("CornerRadius", "16"), ("Magnification", "0.35")]),
            ("Minimalista", &[("Blur", "false"), ("ShelfOpacity", "0"), ("ShowShelfBorder", "false"), ("ShowDivider", "false"), ("Indicator", "Line"), ("Spacing", "14")]),
            ("Windows 11", &[("IconSize", "40"), ("Magnification", "0"), ("Spacing", "8"), ("Thickness", "66"), ("CornerRadius", "10"), ("EdgeGap", "8"), ("Indicator", "Line"), ("IndicatorColor", "#0A84FF")])],
        De::Barra => &[("Mac", &[]), ("Compacta", &[("BarHeight", "24"), ("BarScale", "0.9"), ("BarSpacing", "6")]), ("Transparente", &[("BarOpacity", "0"), ("BarBlur", "false")]), ("Preta (OLED)", &[("BarColor", "#000000"), ("BarOpacity", "1"), ("BarBlur", "false")])],
        De::Inicio => &[("Padrão", &[]), ("Compacto", &[("StartColumns", "5"), ("StartHeight", "320"), ("StartIcon", "36"), ("StartSpacing", "48"), ("StartText", "11"), ("StartCorner", "14")]),
            ("Grande", &[("StartColumns", "8"), ("StartHeight", "640"), ("StartIcon", "64"), ("StartSpacing", "64"), ("StartText", "13"), ("StartCorner", "24")]), ("Só ícones", &[("StartColumns", "8"), ("StartHeight", "340"), ("StartNames", "false"), ("StartSpacing", "32")])],
    }
}
/// Muda so o visual; itens e comportamento ficam como estao.
fn aplicar_modelo(de: De, n: usize) { ajustes::zerar(match de { De::Dock => DOCK, De::Barra => BARRA, De::Inicio => INICIO }); for (c, v) in modelos(de)[n].1 { ajustes::mudar(c, ajustes::do_texto(v)); } }

// ---- As linhas de cada secao ----

#[derive(Clone, Copy, PartialEq, Debug)]
enum F { Comeca, Junto, Idioma, /** Um modulo abre com o Windows. */ Liga(&'static str), Abre(&'static str), Area, VerInicio, Modelo(De, usize), Zerar(De), Vidro, Icones, Pasta, Tirar(usize), Importar, Salvar, Programa, Versao }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ac { Busca, Limpa, Chave(&'static str), Escolha(&'static str, usize), Cor(&'static str, usize), Trilho(&'static str), Veloz(usize), Tecla(&'static str), Faz(F) }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Un { Nada, Px, Cento, Ms }
enum C { Chave(&'static str), Liga(bool, F), Escolha(&'static str, &'static [(&'static str, &'static str)]), Veloz, Trilho(&'static str, f32, Un), Cor(&'static str), Tecla(&'static str), Botoes(Vec<(&'static str, F)>), Texto(&'static str) }
/// `texto`: ja na lingua de agora. `pt`: como esta no codigo; vazio quando o nome nao e nosso. O resto se traduz ao desenhar.
struct L { texto: String, pt: &'static str, c: C }
enum Parte { Titulo(&'static str), Nota(&'static str), Grupo(Vec<L>), Botao(&'static str, F) }

fn pagina(aba: usize, s: &Sabe) -> Vec<Parte> {
    use Parte::*; use Un::*;
    let l = |t: &'static str, c: C| L { texto: tr(t).into(), pt: t, c };
    let c = |t: &'static str, k: &'static str| l(t, C::Chave(k));
    let t = |x: &'static str, k: &'static str, passo: f32, u: Un| l(x, C::Trilho(k, passo, u));
    let modelo = |de: De| Grupo(vec![l("Aplicar", C::Botoes(modelos(de).iter().enumerate().map(|(n, m)| (m.0, F::Modelo(de, n))).collect()))]);
    match aba {
        0 => {
            let mut v = vec![Grupo(vec![l("Iniciar com o Windows", C::Liga(s.comeca, F::Comeca)), l("Aparência", C::Escolha("Theme", &[("Automática", "Auto"), ("Clara", "Light"), ("Escura", "Dark")])), c("Sumir em jogos e vídeos em tela cheia", "HideInFullscreen")]),
                Titulo("Liquid Glass"), Grupo(vec![c("Usar vidro líquido na interface", "Glass")])];
            if ajustes::sim("Glass") {
                v.extend([Grupo(vec![t("Cor por cima", "GlassTint", 0.01, Cento), t("Desfoque", "GlassBlur", 1.0, Px), t("Refração", "GlassDepth", 5.0, Nada), t("Largura da borda", "GlassBezel", 1.0, Px), t("Separação de cores", "GlassDispersion", 0.01, Cento), l("Vidro de fábrica", C::Botoes(vec![("Restaurar", F::Vidro)]))]),
                    Titulo("Onde o vidro aparece"), Grupo(vec![c("Dock", "GlassDock"), c("Barra do topo", "GlassBar"), c("Painéis (som, rede, central de ações…)", "GlassPanels"), c("Busca", "GlassSearch"), c("Menu iniciar", "GlassStart"), c("Prévias das janelas", "GlassPreviews")])]);
            }
            v.extend([Titulo("Levar para outro computador"), Grupo(vec![l("Ajustes, dock, iniciar e ícones", C::Botoes(vec![("Importar…", F::Importar), ("Salvar em arquivo…", F::Salvar)]))]),
                Titulo("Sobre"), Grupo(vec![l("Versão", C::Texto(env!("CARGO_PKG_VERSION"))), l("Pasta dos ajustes", C::Botoes(vec![("Abrir", F::Programa)]))])]);
            v
        }
        1 => vec![
            Grupo(vec![c("Usar no lugar do menu Iniciar do Windows", "OwnStart"), l("Posição", C::Escolha("StartPlace", &[("Esquerda", "Left"), ("Centro", "Center"), ("Direita", "Right"), ("Meio da tela", "Middle")]))]),
            Titulo("Conteúdo"), Grupo(vec![l("Abrir mostrando", C::Escolha("StartPage", &[("Fixados", "Pinned"), ("Todos", "All")])), l("Todos os aplicativos", C::Escolha("StartList", &[("Grade", "Grid"), ("Por letra", "Letters"), ("Lista", "Rows")])), c("Arquivos recentes", "StartRecents"), t("Quantos arquivos", "StartRecentCount", 1.0, Nada)]),
            Titulo("Rodapé"), Grupo(vec![c("Sua conta", "StartAccount"), c("Pasta pessoal", "StartHome"), c("Documentos", "StartDocuments"), c("Downloads", "StartDownloads"), c("Configurações do Windows", "StartGear"), c("Energia", "StartPower")]),
            Botao("Restaurar padrão do iniciar", F::Zerar(De::Inicio)),
        ],
        2 => vec![
            Titulo("Modelos prontos"), modelo(De::Inicio), Grupo(vec![l("Ver como ficou", C::Botoes(vec![("Abrir o iniciar", F::VerInicio)]))]),
            Titulo("Tamanho"), Grupo(vec![t("Apps por linha", "StartColumns", 1.0, Nada), t("Altura", "StartHeight", 10.0, Px), t("Tamanho dos ícones", "StartIcon", 1.0, Px), t("Espaço entre apps", "StartSpacing", 1.0, Px), c("Mostrar nomes", "StartNames"), t("Tamanho dos nomes", "StartText", 1.0, Px)]),
            Titulo("Fundo"), Grupo(vec![l("Cor", C::Cor("StartColor")), t("Opacidade (sem o vidro)", "StartOpacity", 0.01, Cento), t("Cantos arredondados", "StartCorner", 1.0, Px)]),
            Titulo("Animação"), Grupo(vec![l("Ao abrir", C::Escolha("StartFade", &[("Sem", "None"), ("Rápida", "Fast"), ("Suave", "Soft")]))]),
        ],
        3 => vec![
            Titulo("Modelos prontos"), modelo(De::Dock),
            Titulo("Tamanho e posição"), Grupo(vec![t("Tamanho dos ícones", "IconSize", 1.0, Px), t("Espaço entre ícones", "Spacing", 1.0, Nada), t("Espessura", "Thickness", 1.0, Nada), t("Espaço nas pontas", "EndSpace", 1.0, Nada), t("Distância da borda", "EdgeGap", 1.0, Px), t("Cantos", "CornerRadius", 1.0, Nada), l("Posição", C::Escolha("Alignment", &[("Esquerda", "Left"), ("Centro", "Center"), ("Direita", "Right")]))]),
            Titulo("Ampliação"), Grupo(vec![t("Intensidade", "Magnification", 0.05, Cento), t("Alcance", "Reach", 10.0, Nada)]),
        ],
        4 => vec![
            Titulo("Fundo"), Grupo(vec![l("Cor", C::Cor("ShelfColor")), t("Opacidade", "ShelfOpacity", 0.01, Cento), c("Desfoque (vidro)", "Blur"), c("Contorno", "ShowShelfBorder")]),
            Titulo("Indicador de app aberto"), Grupo(vec![l("Estilo", C::Escolha("Indicator", &[("Ponto", "Dot"), ("Traço", "Line"), ("Um por janela", "PerWindow"), ("Nenhum", "None")])), l("Cor", C::Cor("IndicatorColor"))]),
            Titulo("Ícones"), Grupo(vec![c("Usar o pack de ícones personalizado", "IconPack"), l("Ícone de cada programa", C::Botoes(vec![("Ícones dos programas…", F::Icones)])), c("Fundo padronizado atrás dos ícones", "IconPlate"), c("Apagar ícones de apps fechados", "DimClosed")]),
        ],
        5 => {
            let mut pastas = vec![l("Pastas na dock", C::Botoes(vec![("Adicionar Pasta…", F::Pasta)]))];
            pastas.extend(s.pontas.iter().enumerate().map(|(n, p)| L { texto: p.clone(), pt: "", c: C::Botoes(vec![("Tirar", F::Tirar(n))]) }));
            vec![
                Titulo("Itens"), Grupo(vec![c("Botão Iniciar", "ShowStart"), c("Lixeira", "ShowTrash"), c("Apps abertos que não estão fixados", "ShowRunning"), c("Divisórias", "ShowDivider"), c("Nome ao passar o mouse", "ShowNames"), c("Número de avisos no ícone", "ShowBadges"), c("Dock também nos outros monitores", "DockEverywhere")]), Grupo(pastas),
                Titulo("Prévia das janelas"), Grupo(vec![c("Mostrar ao parar o mouse em um app aberto", "WindowPreviews"), t("Espera para mostrar", "PreviewDelay", 50.0, Ms), c("Ampliar ao parar o mouse em uma tela", "WindowPeek"), t("Espera para ampliar", "PeekDelay", 50.0, Ms)]),
                Titulo("Animação das janelas"), Grupo(vec![c("Efeito gênio", "Genie"), l("Velocidade", C::Veloz), t("Abrir e restaurar", GENIOS[0], 20.0, Ms), t("Minimizar", GENIOS[1], 20.0, Ms), t("Fechar", GENIOS[2], 20.0, Ms)]),
                Titulo("Esconder"), Grupo(vec![l("Quando", C::Escolha("DockHiding", &[("Se encostar", "Smart"), ("Sempre", "Always"), ("Nunca", "Never")])), c("Aparecer junto com o menu Iniciar", "ShowWithStart"), t("Espera para esconder", "HideDelay", 100.0, Ms), t("Duração do movimento", "SlideTime", 20.0, Ms)]),
                Titulo("Cliques"), Grupo(vec![l("Clicar no app em uso", C::Escolha("ClickActive", &[("Minimiza", "Minimize"), ("Alterna janelas", "Cycle"), ("Nada", "Nothing")])), c("Botão do meio abre nova janela", "MiddleClickOpens"), c("Ícone pula ao abrir", "Bounce"), c("Travar ordem dos ícones", "LockDock")]),
                Botao("Restaurar padrão da dock", F::Zerar(De::Dock)),
            ]
        }
        6 => vec![
            Grupo(vec![c("Recolher a barra (protege telas OLED)", "HideBar"), c("Juntar com os menus do Photoshop", "MergeAppMenus")]),
            Titulo("Lado esquerdo"), Grupo(vec![c("Botão do Windows", "BarSystem"), c("Nome do app em uso", "BarAppName"), c("Menu Editar", "BarEditMenu"), c("Menu Ir", "BarGoMenu"), c("Menu Janela", "BarWindowMenu")]),
            Titulo("Relógio"), Grupo(vec![l("Data", C::Escolha("BarDate", &[("Completa", "Full"), ("Curta", "Short"), ("Nenhuma", "None")])), c("Formato de 12 horas", "Clock12"), c("Segundos", "ShowSeconds")]),
            Titulo("Tocando agora"), Grupo(vec![c("Controles de música", "BarMedia"), c("Abrir o painel ao passar o mouse", "MediaHover"), c("Título da música", "ShowMediaTitle"), t("Máximo de letras", "MediaChars", 1.0, Nada)]),
            Titulo("Também na ilha"), Grupo(vec![c("Avisos de volume, bateria e fones", "IslandNotices"), c("Programa que usa o microfone", "IslandMic")]),
            Titulo("Lado direito"), Grupo(vec![c("Ícones da bandeja", "ShowTray"), c("Bateria", "BarBattery"), c("Volume", "BarVolume"), c("Bluetooth", "ShowBluetooth"), c("Rede", "BarNetwork"), c("Busca", "ShowSearch"), c("Central de ações", "ShowControlCenter"), c("Cenários na central de ações", "ShowScenes")]),
            Botao("Restaurar padrão da barra", F::Zerar(De::Barra)),
        ],
        7 => vec![
            Titulo("Modelos prontos"), modelo(De::Barra),
            Titulo("Tamanho"), Grupo(vec![t("Altura", "BarHeight", 1.0, Px), t("Tamanho dos ícones e textos", "BarScale", 0.05, Cento), t("Espaço entre itens", "BarSpacing", 1.0, Nada), t("Espaço nas pontas", "BarEnds", 1.0, Nada)]),
            Titulo("Fundo"), Grupo(vec![l("Cor", C::Cor("BarColor")), t("Opacidade", "BarOpacity", 0.01, Cento), c("Desfoque (vidro)", "BarBlur"), c("Linha embaixo", "BarLine")]),
            Titulo("Textos e ícones"), Grupo(vec![l("Cor", C::Cor("BarInk"))]),
        ],
        9 => vec![Grupo(vec![l("Usar no lugar da área de trabalho do Windows", C::Liga(s.area, F::Area)), c("Manter o Explorer do Windows fechado", "CloseExplorer"), c("Mostrar os avisos dos programas na tela", "ToastBanners")])],
        11 => { let (t, b) = crate::atualizar::nos_ajustes(); vec![Grupo(vec![l("Versão", C::Texto(env!("CARGO_PKG_VERSION"))), L { texto: t, pt: "", c: b.map_or(C::Texto(""), |b| C::Botoes(vec![(b, F::Versao)])) }])] }
        10 => {
            let com = |n: &'static str, m: &'static str| l(n, C::Liga(s.liga(m), F::Liga(m)));
            let abre = |n: &'static str| l(n, C::Botoes(vec![("Abrir", F::Abre(n))]));
            vec![Grupo(vec![l("Iniciar com o Windows", C::Liga(s.junto, F::Junto)), l("Idioma", C::Botoes(vec![(crate::idioma::escolhida().map_or(tr("O do Windows"), |n| crate::idioma::LINGUAS[n].1), F::Idioma)]))]), Titulo("Abrir com o MacDesk"), Grupo(vec![com("MacBar", "bar"), com("MacFiles", "files"), com("MacSnap", "snap"), com("MacTV", "tv"), com("MacTask", "task")]),
                Titulo("Janelas"), Grupo(vec![abre("MacFiles"), abre("MacSnap"), abre("MacTask"), abre("MacView")])]
        }
        _ => {
            let k = |x: &'static str, t: &'static str| l(x, C::Texto(t));
            let mut mouse = vec![k("Mudar o volume, sobre o ícone dele", "Roda do mouse"), k("Mudar o mês do calendário", "Roda do mouse"), k("Ver o menu da barra ou da dock", "Botão direito")];
            if ajustes::sim("MiddleClickOpens") { mouse.push(k("Abrir outra janela do programa, na dock", "Botão do meio")); }
            vec![
                Titulo("Em qualquer lugar"), Grupo(vec![k("Abrir o menu iniciar", "Windows ou Ctrl+Esc"), l("Atalho da busca", C::Tecla("SearchHotkey")), l("Atalho do Mission Control", C::Tecla("MissionHotkey")), k("Mostrar ou esconder a barra do Windows", "Ctrl+Alt+B")]),
                Titulo("Com o Explorer fechado"), Grupo(vec![k("Trocar de janela", "Alt+Tab"), k("Fechar a janela marcada no Alt+Tab", "Q, W ou Delete"), k("Mission Control", "Win+Tab"), k("Abrir o MacFiles", "Win+E"), k("Mostrar a área de trabalho", "Win+D"), k("Minimizar tudo e trazer de volta", "Win+M e Win+Shift+M"), k("Encaixar a janela na tela", "Win+Setas"), k("Levar a janela para a outra tela", "Win+Shift+← e →"), k("Colar algo copiado antes", "Win+V"), k("Emojis e símbolos", "Win+."), k("Ferramentas do sistema", "Win+X"), k("Buscar", "Win+S"), k("Central de ações", "Win+A"), k("Avisos e calendário", "Win+N"), k("Abrir um programa da dock", "Win+1 a Win+9"), k("Capturar um pedaço da tela", "Win+Shift+S"), k("Configurações do Windows", "Win+I")]),
                Nota("Com o Explorer aberto, quem cuida destes é o Windows."),
                Titulo("Na busca"), Grupo(vec![k("Escolher um resultado", "↑ e ↓"), k("Abrir o escolhido", "Enter"), k("Mostrar o arquivo na pasta", "Ctrl+Enter"), k("Ver mais opções", "Menu"), k("Limpar o texto ou fechar", "Esc")]),
                Titulo("No menu iniciar"), Grupo(vec![k("Escolher um programa", "Setas"), k("Abrir o escolhido", "Enter"), k("Trocar entre fixados e todos", "Tab"), k("Voltar ou fechar", "Esc")]),
                Titulo("No Mission Control"), Grupo(vec![k("Escolher uma janela", "Setas ou Tab"), k("Ir para a janela escolhida", "Enter ou Espaço"), k("Fechar uma janela", "Botão do meio"), k("Voltar sem escolher", "Esc")]),
                Titulo("Com o mouse"), Grupo(mouse),
                Titulo("Nos ajustes"), Grupo(vec![k("Buscar opção", "Ctrl+F")]),
            ]
        }
    }
}
/// As linhas que tem todas as palavras, no nome delas ou no do grupo e da secao, em portugues ou na lingua de agora.
fn achar(texto: &str, s: &Sabe, desk: bool) -> Vec<(usize, Vec<L>)> {
    let busca = nomes::simples(texto);
    let p: Vec<&str> = busca.split_whitespace().collect();
    (if desk { DO_BAR..ABAS.len() } else { 0..DO_BAR }).filter_map(|a| {
        let (mut v, mut grupo) = (vec![], "");
        for parte in pagina(a, s) { match parte {
            Parte::Titulo(t) => grupo = t,
            Parte::Grupo(g) => v.extend(g.into_iter().filter(|l| { let n = nomes::simples(&format!("{} {grupo} {} {} {} {}", l.pt, ABAS[a].0, l.texto, tr(grupo), tr(ABAS[a].0))); p.iter().all(|p| n.contains(p)) }).map(|mut l| { if ["Cor", "Altura", "Opacidade", "Estilo", "Quando", "Aplicar", "Posição"].contains(&l.pt) && !grupo.is_empty() { l.texto = trf("{0}: {1}", &[tr(grupo), &l.texto.to_lowercase()]); } l })),
            _ => {}
        } }
        (!v.is_empty()).then_some((a, v))
    }).collect()
}

// ---- A janela ----

/// O que se pergunta ao Windows uma vez, e nao a cada desenho.
#[derive(Default)]
struct Sabe { comeca: bool, junto: bool, ligados: Vec<&'static str>, area: bool, pontas: Vec<String> }
impl Sabe {
    fn ler() -> Sabe { Sabe { comeca: casa::com_windows("bar"), junto: crate::ajustes::abre_com_windows(), ligados: ["bar", "files", "task", "tv", "snap"].into_iter().filter(|m| casa::ligado(m)).collect(), area: crate::ajustes::Ajustes::abrir().ligada, pontas: ajustes::pastas().iter().filter_map(|p| Some(super::programas::nome(p.em("Path")?.txt()?))).collect() } }
    fn liga(&self, m: &str) -> bool { self.ligados.contains(&m) }
}
struct Opcoes { /** Mostra as secoes do MacDesk. */ desk: bool, aba: usize, rolou: f32, sobra: f32, bot: Botoes<Ac>, puxa: Option<(&'static str, f32, Area)>, s: Sabe, busca: Campo, escreve: bool, aceso: bool, ouvindo: Option<&'static str>, recado: Option<(&'static str, String)>, aviso: Option<String>, pend: u8 }
const GRAVAR: usize = 2; const VALER: usize = 3; const PISCA: usize = 4; const RELER: usize = 5; const AVISO: usize = 6;
const P_DOCK: u8 = 1; const P_BARRA: u8 = 2; const P_TECLA: u8 = 8;
fn quem(c: &str) -> u8 {
    match c {
        "Theme" | "HideInFullscreen" => P_DOCK | P_BARRA,
        "OwnStart" => P_TECLA,
        c if c.starts_with("Glass") => P_DOCK | P_BARRA,
        c if c.starts_with("Start") || c.starts_with("Genie") => 0,
        c if BARRA.contains(&c) || BARRA_RESTO.contains(&c) => P_BARRA,
        _ => P_DOCK,
    }
}
static RECADO: Mutex<Option<String>> = Mutex::new(None);
fn na_janela(t: usize) { central::entregar(Box::new(move || central::janela().avisar(t))); }
/// Uma frase na janela, se ela estiver aberta.
pub fn avisar(t: String) { *RECADO.lock().unwrap() = Some(t); na_janela(AVISO); }
pub fn reler() { na_janela(RELER); }
/// Na linha da barra. Com ela fechada, nao ha o que acertar.
fn la(f: impl FnOnce() + Send + 'static) { if super::aberto() { super::entregar(Box::new(f)); } }
pub fn abrir() { central::abrir(App::Bar, None); }
pub fn nova(desk: bool) -> impl central::Pagina { if !super::aberto() { ajustes::abrir(); } RECADO.lock().unwrap().take(); Opcoes::nova(desk) }
impl central::Pagina for Opcoes {
    fn secoes(&self) -> Vec<Secao> { let v = if self.desk { &ABAS[DO_BAR..] } else { &ABAS[..DO_BAR] }; v.iter().map(|a| central::secao(tr(a.0), desenhos::de(a.1))).collect() }
    fn aba(&self) -> usize { if self.busca.vazio() { self.aba - self.base() } else { usize::MAX } }
    fn rolar_para(&mut self, y: f32) { self.rolou = y.clamp(0.0, self.sobra); }
    fn ir(&mut self, j: Jan, n: usize) { self.parar_de_ouvir(); (self.aba, self.rolou) = (self.base() + n, 0.0); self.busca.por(""); self.escrever(j, false); }
}
/// Abre no MacFiles uma janela de escolher por cima desta, e a resposta volta para ca.
pub fn perguntar(j: Jan, e: impl FnOnce() -> Escolha + Send + 'static, f: impl FnOnce(String) + Send + 'static) {
    let (r, k, n) = (j.lugar(), j.k(), j.0);
    crate::files::perguntar(n, r, k, e, move |v| { if let Some(c) = v.into_iter().next() { let f = Box::new(move || f(c)); if super::aberto() { super::entregar(f); } else { central::entregar(f); } } });
}
pub fn por_pasta(c: String) {
    let c = c.trim_end_matches('\\').to_string();
    let mut v = ajustes::pastas();
    if c.len() < 3 || v.iter().any(|p| p.em("Path").and_then(|p| p.txt()).is_some_and(|p| p.eq_ignore_ascii_case(&c))) { return; }
    v.push(J::Obj(vec![("Path".into(), J::Txt(c)), ("View".into(), J::Txt("Auto".into())), ("Sort".into(), J::Txt("Name".into()))]));
    ajustes::por_pastas(v);
    la(dock::acertar); reler();
}
fn importar(c: String) {
    crate::casco::em_outra_linha(move || { let r = copia::ler(&c); central::entregar(Box::new(move || match r {
        Err(e) => avisar(trf("Não deu para importar: {0}", &[&e.to_string()])),
        Ok(p) => {
            let t = if p.faltam > 0 { trf("Trocar os ajustes, a dock e o iniciar pelos do arquivo? Programas que não estão aqui e ficam de fora: {0}.", &[&p.faltam.to_string()]) } else { tr("Trocar os ajustes, a dock e o iniciar pelos do arquivo?").to_string() };
            if !modal(|| unsafe { crate::menu::confirmar(desenhos::de("sliders"), &t, tr("Trocar"), tr("Cancelar"), 60) }) { return; }
            match copia::aplicar(&p) { Ok(()) => { recarregar(); avisar(tr("Pronto. Os de antes ficaram na pasta antes-de-importar.").into()); } Err(e) => avisar(trf("Não deu para importar: {0}", &[&e.to_string()])) }
        }
    })); });
}
/// Os arquivos mudaram por inteiro.
fn recarregar() { ajustes::abrir(); nomes::esquecer(); la(|| { super::iniciar::esquecer_icones(); dock::acertar(); topo::acertar(); tecla::religar(); }); reler(); }

impl Opcoes {
    fn base(&self) -> usize { if self.desk { DO_BAR } else { 0 } }
    fn nova(desk: bool) -> Opcoes { Opcoes { desk, aba: if desk { DO_BAR } else { 0 }, rolou: 0.0, sobra: 0.0, bot: Botoes::default(), puxa: None, s: Sabe::ler(), busca: Campo::default(), escreve: false, aceso: true, ouvindo: None, recado: None, aviso: None, pend: 0 } }
    fn mudou(&mut self, j: Jan, c: &str) { self.valer(j, quem(c)); }
    fn valer(&mut self, j: Jan, p: u8) { if self.pend == 0 && p != 0 { j.tempo(VALER, 30); } self.pend |= p; j.tempo(GRAVAR, 400); }
    fn arrastar(&mut self, j: Jan, x: f32) {
        let Some((c, passo, a)) = self.puxa else { return };
        let (de, ate) = ajustes::limites(c);
        let v = passar(de + parte_em(a, x) * (ate - de), passo).clamp(de, ate);
        if (v - ajustes::num(c)).abs() > passo / 4.0 { ajustes::mudar(c, J::Num((v as f64 * 100.0).round() / 100.0)); self.mudou(j, c); }
    }
    fn fazer(&mut self, j: Jan, a: Ac) {
        match a {
            Ac::Limpa => { self.busca.por(""); self.rolou = 0.0; }
            Ac::Chave(c) => { ajustes::mudar(c, J::Sim(!ajustes::sim(c))); self.mudou(j, c); }
            Ac::Escolha(c, n) => if let Some(v) = opcoes_de(c).and_then(|o| o.get(n)) { ajustes::mudar(c, J::Txt(v.1.into())); self.mudou(j, c); },
            Ac::Cor(c, n) => { ajustes::mudar(c, J::Txt(valor_da_cor(c, n))); self.mudou(j, c); }
            Ac::Veloz(n) => { for g in GENIOS { ajustes::mudar(g, J::Num(VELOZ[n].1 as f64)); } self.valer(j, 0); }
            Ac::Tecla(c) => { self.ouvindo = Some(c); self.recado = None; tecla::desligar(); }
            Ac::Faz(f) => self.faz(j, f),
            Ac::Busca | Ac::Trilho(_) => {}
        }
    }
    fn faz(&mut self, j: Jan, f: F) {
        match f {
            F::Versao => crate::atualizar::agir(),
            F::Comeca => { casa::ligar_com_windows("bar", !self.s.comeca); self.s = Sabe::ler(); }
            F::Idioma => adiar(|| {
                let agora = crate::idioma::escolhida();
                let um = |t: &str, n: usize, sim: bool| crate::menu::Item { marcado: sim, ..crate::menu::item("", t, false, crate::janela::Fazer::Escolha(n)) };
                let v = std::iter::once(um(tr("O do Windows"), 0, agora.is_none())).chain(crate::idioma::LINGUAS.iter().enumerate().map(|(i, l)| um(l.1, i + 1, agora == Some(i)))).collect();
                if let crate::janela::Fazer::Escolha(n) = modal(|| unsafe { crate::menu::escolher(v) }) { crate::idioma::escolher(n.checked_sub(1)); la(|| { dock::acertar(); topo::acertar(); }); reler(); }
            }),
            F::Junto => { crate::ajustes::escolher_inicio(!self.s.junto); self.s = Sabe::ler(); }
            F::Liga(m) => { casa::ligar(m, !self.s.liga(m)); self.s = Sabe::ler(); }
            F::Area => { casa::pedir(Pedido::Area(if self.s.area { crate::janela::Pedido::Desligar } else { crate::janela::Pedido::Ligar })); self.s.area = !self.s.area; }
            F::Abre(m) => if m == "MacFiles" { casa::pedir_pasta(""); } else { casa::mostrar_modulo(m); },
            F::VerInicio => { ajustes::guardar(); la(|| if !iniciar::aberto() { iniciar::alternar(true); }); }
            F::Modelo(d, n) => { aplicar_modelo(d, n); self.valer(j, P_DOCK | P_BARRA); }
            F::Zerar(d) => {
                let (a, b, t) = match d { De::Dock => (DOCK, DOCK_RESTO, tr("Voltar a dock ao padrão?")), De::Barra => (BARRA, BARRA_RESTO, tr("Voltar a barra ao padrão?")), De::Inicio => (INICIO, INICIO_RESTO, tr("Voltar o iniciar ao padrão?")) };
                adiar(move || if modal(|| unsafe { crate::menu::confirmar(desenhos::de("restart"), t, tr("Restaurar"), tr("Cancelar"), 60) }) { ajustes::zerar(a); ajustes::zerar(b); ajustes::guardar(); la(|| { dock::acertar(); topo::acertar(); }); reler(); });
            }
            F::Vidro => { ajustes::zerar(VIDRO); self.valer(j, P_DOCK | P_BARRA); }
            F::Icones => la(|| trocar::abrir(None)),
            F::Pasta => adiar(move || perguntar(j, || Escolha::de_pasta(tr("Escolha uma pasta para a dock"), tr("Adicionar")), por_pasta)),
            F::Tirar(n) => { let mut v = ajustes::pastas(); if n < v.len() { v.remove(n); ajustes::por_pastas(v); self.s = Sabe::ler(); self.valer(j, P_DOCK); } }
            F::Importar => adiar(move || perguntar(j, || Escolha::de_arquivo(tr("Importar ajustes"), tr("Importar"), tr("Ajustes do MacBar (*.macbar)"), &["*.macbar"]), importar)),
            F::Salvar => adiar(move || perguntar(j, || Escolha::para_salvar(tr("Salvar ajustes"), "MacBar.macbar", tr("Ajustes do MacBar (*.macbar)"), &["*.macbar"]), |c| {
                let c = if c.to_lowercase().ends_with(".macbar") { c } else { c + ".macbar" };
                ajustes::guardar();
                avisar(match copia::salvar(&c) { Ok(()) => trf("Salvo em {0}", &[&c]), Err(e) => trf("Não deu para salvar: {0}", &[&e.to_string()]) });
            })),
            F::Programa => casa::pedir_pasta(&ajustes::pasta().display().to_string()),
        }
    }
    fn parar_de_ouvir(&mut self) { if self.ouvindo.take().is_some() && super::aberto() { tecla::religar(); } }
    fn ouvir(&mut self, j: Jan, k: VIRTUAL_KEY) {
        let Some(c) = self.ouvindo else { return };
        if matches!(k, VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU | VK_RMENU | VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_LWIN | VK_RWIN) { return; }
        let (ctrl, shift, a) = teclas();
        let m = a as u32 | (ctrl as u32) << 1 | (shift as u32) << 2 | ((apertada(VK_LWIN) || apertada(VK_RWIN)) as u32) << 3;
        if m == 0 && k == VK_ESCAPE { self.recado = None; return self.parar_de_ouvir(); }
        let novo = if m == 0 && k == VK_BACK { "0,0".to_string() } else { format!("{m},{}", k.0) };
        if novo != "0,0" && novo != ajustes::txt(c) {
            if !tecla::segura(&novo) { self.recado = Some((c, tr("Junte com Ctrl, Alt ou Win").into())); return; }
            let outra = if c == "SearchHotkey" { "MissionHotkey" } else { "SearchHotkey" };
            if novo == ajustes::txt(outra) || !tecla::livre(&novo) { self.recado = Some((c, trf("{0} já está em uso. Tente outro", &[&tecla::nome(&novo)]))); return; }
        }
        ajustes::mudar(c, J::Txt(novo)); self.valer(j, 0); self.recado = None; self.parar_de_ouvir();
    }
    fn controle(&mut self, d: &Tela, t: &Tema, c: C, dir: f32, meio: f32, v: &mut Vec<(Area, Ac, &'static str)>) {
        let s = self.bot.sobre;
        let botao = |v: &mut Vec<(Area, Ac, &'static str)>, dir: f32, n: &str, a: Ac, aceso: bool| { let l = d.medida(n, 12.5, false).ceil() + 26.0; let q = area(dir - l, meio - 14.0, l, 28.0); d.cheio(q, 8.0, if s == Some(a) { t.aberto } else { t.sobre }); if aceso { d.contorno(q, 8.0, t.destaque, 1.5); } d.texto(n, q, 12.5, false, Lado::Meio, t.texto); v.push((q, a, "")); q.x - 8.0 };
        let liga = |v: &mut Vec<(Area, Ac, &'static str)>, sim, a| { let q = area(dir - 38.0, meio - 11.0, 38.0, 22.0); chave(d, t, q, sim); v.push((q.folga(4.0), a, "")); };
        match c {
            C::Chave(c) => liga(v, ajustes::sim(c), Ac::Chave(c)),
            C::Liga(sim, f) => liga(v, sim, Ac::Faz(f)),
            C::Escolha(c, o) => { let n: Vec<&str> = o.iter().map(|o| tr(o.0)).collect(); let q = ajustes::txt(c); let em = if let Some(Ac::Escolha(k, i)) = s { (k == c).then_some(i) } else { None }; for (i, a) in segmentos(d, t, dir, meio, &n, o.iter().position(|o| o.1 == q), em).into_iter().enumerate() { v.push((a, Ac::Escolha(c, i), "")); } }
            C::Veloz => { let q = VELOZ.iter().position(|x| GENIOS.iter().all(|g| ajustes::num(g) == x.1)); let em = if let Some(Ac::Veloz(i)) = s { Some(i) } else { None }; for (i, a) in segmentos(d, t, dir, meio, &VELOZ.map(|x| tr(x.0)), q, em).into_iter().enumerate() { v.push((a, Ac::Veloz(i), "")); } }
            C::Trilho(c, _, u) => {
                let (x, (de, ate)) = (ajustes::num(c), ajustes::limites(c));
                let n = match u { Un::Nada => format!("{x:.0}"), Un::Px => format!("{x:.0} px"), Un::Cento => format!("{:.0}%", x * 100.0), Un::Ms => trf("{0} ms", &[&format!("{x:.0}")]) };
                d.texto(&n, area(dir - 60.0, meio - 14.0, 60.0, 28.0), 12.0, false, Lado::Dir, t.fraco);
                let q = area(dir - 264.0, meio - 12.0, 198.0, 24.0);
                trilho(d, t, q, (x - de) / (ate - de)); v.push((q, Ac::Trilho(c), ""));
            }
            C::Cor(c) => {
                let a = ajustes::txt(c);
                for (n, (nome, cor)) in CORES.iter().enumerate().skip(1) { let q = area(dir - (CORES.len() - n) as f32 * 30.0, meio - 12.0, 24.0, 24.0); if a.eq_ignore_ascii_case(&valor_da_cor(c, n)) { elipse(d, q, None, Some((t.destaque, 2.0))); } elipse(d, q.folga(-4.0), Some(tinta(*cor)), Some((t.trilho, 1.0))); v.push((q, Ac::Cor(c, n), tr(nome))); }
                botao(v, dir - (CORES.len() - 1) as f32 * 30.0 - 8.0, tr("Auto"), Ac::Cor(c, 0), !a.starts_with('#'));
            }
            C::Tecla(c) => {
                let recado = self.recado.as_ref().filter(|r| r.0 == c).map(|r| r.1.clone());
                let nome = Some(tecla::nome(&ajustes::txt(c))).filter(|n| !n.is_empty()).unwrap_or(tr("Nenhum").into());
                botao(v, dir, &recado.unwrap_or(if self.ouvindo == Some(c) { tr("Aperte o atalho…").into() } else { nome }), Ac::Tecla(c), self.ouvindo == Some(c));
            }
            C::Botoes(b) => { let mut x = dir; for (n, f) in b.into_iter().rev() { x = botao(v, x, tr(n), Ac::Faz(f), false); } }
            C::Texto(n) => d.texto(tr(n), area(dir - 260.0, meio - 14.0, 260.0, 28.0), 13.0, false, Lado::Dir, t.fraco),
        }
    }
    fn grupo(&mut self, d: &Tela, t: &Tema, g: Vec<L>, a: Area, v: &mut Vec<(Area, Ac, &'static str)>) {
        central::cartao(d, t, a);
        for (n, l) in g.into_iter().enumerate() { let (dir, meio) = central::linha(d, t, a, n, &l.texto); self.controle(d, t, l.c, dir, meio, v); }
    }
    fn escrever(&mut self, j: Jan, sim: bool) { self.escreve = sim; self.aceso = true; if sim { self.busca.todo(); j.tempo(PISCA, 530); } else { j.parar(PISCA); } }
}
/// Ao passo mais perto.
fn passar(v: f32, passo: f32) -> f32 { (v / passo).round() * passo }
/// As opcoes de um ajuste, da propria tabela das secoes.
fn opcoes_de(c: &str) -> Option<&'static [(&'static str, &'static str)]> { (0..ABAS.len()).flat_map(|a| pagina(a, &Sabe::default())).find_map(|p| if let Parte::Grupo(g) = p { g.into_iter().find_map(|l| if let C::Escolha(k, o) = l.c { (k == c).then_some(o) } else { None }) } else { None }) }
fn passo_de(c: &str) -> f32 { (0..ABAS.len()).flat_map(|a| pagina_toda(a)).find_map(|p| if let Parte::Grupo(g) = p { g.into_iter().find_map(|l| if let C::Trilho(k, p, _) = l.c { (k == c).then_some(p) } else { None }) } else { None }).unwrap_or(1.0) }
fn pagina_toda(a: usize) -> Vec<Parte> { pagina(a, &Sabe::default()) }

impl Peca for Opcoes {
    fn pintar(&mut self, d: &Tela, w: f32, h: f32) {
        let t = central::tema();
        let mut v = vec![];
        let (x, dir) = central::margens(w);
        let mut y = TOPO - self.rolou;
        let texto = self.busca.texto();
        let buscando = !texto.trim().is_empty();
        d.cortar(area(x - 4.0, TOPO, dir - x + 8.0, h - TOPO), || {
            if buscando {
                let v2 = achar(&texto, &self.s, self.desk);
                if v2.is_empty() { d.texto(tr("Nenhuma opção encontrada"), area(x, TOPO, dir - x, 80.0), 13.0, false, Lado::Meio, t.fraco); }
                for (n, g) in v2 { central::titulo(d, &t, tr(ABAS[n].0), x, &mut y); let a = area(x, y, dir - x, g.len() as f32 * LINHA + 4.0); self.grupo(d, &t, g, a, &mut v); y += a.h + 14.0; }
                return;
            }
            for p in pagina(self.aba, &self.s) { match p {
                Parte::Titulo(s) => central::titulo(d, &t, tr(s), x, &mut y),
                Parte::Nota(s) => central::nota(d, &t, tr(s), x, dir, &mut y),
                Parte::Grupo(g) => { let a = area(x, y, dir - x, g.len() as f32 * LINHA + 4.0); self.grupo(d, &t, g, a, &mut v); y += a.h + 14.0; }
                Parte::Botao(n, f) => { let n = tr(n); let l = d.medida(n, 13.0, false).ceil() + 32.0; let q = area(x, y, l, 30.0); pilula(d, &t, q, n, None, self.bot.sobre == Some(Ac::Faz(f)), true); v.push((q, Ac::Faz(f), "")); y += 44.0; }
            } }
        });
        self.sobra = (y + self.rolou - h + 6.0).max(0.0);
        self.rolou = self.rolou.min(self.sobra);
        // O que rolou para fora nao recebe o clique.
        v.retain(|b| b.0.y + b.0.h > TOPO);
        central::rolagem(d, &t, w, h, self.rolou, self.sobra);
        central::nome_da_pagina(d, &t, if buscando { tr("Resultados") } else { tr(ABAS[self.aba].0) });
        // So aparece com o Ctrl+F.
        if self.escreve || buscando {
            let q = area(dir - 250.0, 20.0, 220.0, 30.0);
            d.cheio(q, 8.0, t.sobre);
            if self.escreve { d.contorno(q, 8.0, t.destaque, 1.5); }
            d.simbolo("\u{E721}", area(q.x + 6.0, q.y, 22.0, q.h), 12.0, t.fraco);
            self.busca.pintar(d, &t, area(q.x + 32.0, q.y, q.w - 58.0, q.h), 12.5, self.escreve, self.aceso, false);
            v.push((q, Ac::Busca, ""));
            if !self.busca.vazio() { let b = area(q.x + q.w - 26.0, q.y + 3.0, 24.0, 24.0); d.simbolo("\u{E8BB}", b, 8.0, if self.bot.sobre == Some(Ac::Limpa) { t.texto } else { t.fraco }); v.push((b, Ac::Limpa, tr("Limpar"))); }
        }
        if let Some(a) = &self.aviso { let l = (d.medida(a, 12.5, false).ceil() + 32.0).min(dir - x); let q = area(x + (dir - x - l) / 2.0, h - 48.0, l, 34.0); d.cheio(q, 10.0, t.menu); d.contorno(q, 10.0, t.borda, 1.0); d.texto(a, area(q.x + 14.0, q.y, q.w - 28.0, q.h), 12.5, false, Lado::Meio, t.texto); }
        self.bot.v = v;
    }
    fn evento(&mut self, j: Jan, e: E) -> bool {
        match e {
            E::Tempo(RELER | central::MUDOU) => self.s = Sabe::ler(),
            E::Tempo(AVISO) => if let Some(t) = RECADO.lock().unwrap().take() { self.aviso = Some(t); j.tempo(AVISO, 7000); } else { j.parar(AVISO); self.aviso = None; },
            E::Tempo(GRAVAR) => { j.parar(GRAVAR); ajustes::guardar(); return true; }
            E::Tempo(VALER) => {
                j.parar(VALER);
                let p = std::mem::take(&mut self.pend);
                la(move || { if p & P_DOCK != 0 { dock::acertar(); } if p & P_BARRA != 0 { topo::acertar(); } if p & P_TECLA != 0 { tecla::religar(); } });
                return true;
            }
            E::Tempo(PISCA) => { if !self.escreve { j.parar(PISCA); } self.aceso = !self.aceso; }
            E::Move(x, _) if self.busca.puxar(x) => {}
            E::Move(x, y) => if self.puxa.is_some() { self.arrastar(j, x); } else if !self.bot.mover(x, y) { return true; },
            E::Saiu => if !self.bot.sair() { return true; },
            E::Desce(x, y, dupla) => {
                if self.ouvindo.is_some() { self.recado = None; self.parar_de_ouvir(); }
                match self.bot.descer(x, y) {
                    Some(Ac::Busca) => { if !self.escreve { self.escrever(j, true); } self.busca.apertar(x, dupla, teclas().1); }
                    b => { if self.escreve { self.escrever(j, false); } if let Some(Ac::Trilho(c)) = b { self.puxa = self.bot.onde(Ac::Trilho(c)).map(|a| (c, passo_de(c), a)); self.bot.preso = None; self.arrastar(j, x); } }
                }
            }
            E::Sobe(x, y) => { self.busca.soltar(); if self.puxa.take().is_none() { if let Some(a) = self.bot.subir(x, y) { self.fazer(j, a); } } }
            E::Roda(n, x, y) => { self.rolou = (self.rolou - n * 60.0).clamp(0.0, self.sobra); self.bot.mover(x, y); }
            E::Tecla(k) if self.ouvindo.is_some() => self.ouvir(j, k),
            E::Letra(_) if self.ouvindo.is_some() => {}
            E::Tecla(VK_F) if teclas().0 => self.escrever(j, true),
            E::Tecla(k) if self.escreve => { let (c, s, _) = teclas(); self.aceso = true; match self.busca.tecla(k, c, s) { Fez::Esc => { if self.busca.vazio() { self.escrever(j, false); } self.busca.por(""); self.rolou = 0.0; } Fez::Mudou => self.rolou = 0.0, _ => {} } }
            E::Letra(c) if self.escreve => { self.busca.letra(c); self.aceso = true; self.rolou = 0.0; }
            E::Tecla(VK_ESCAPE) => j.fechar(),
            E::Tecla(k @ (VK_UP | VK_DOWN)) => { let (q, n) = (if self.desk { ABAS.len() - DO_BAR } else { DO_BAR }, self.aba - self.base()); central::Pagina::ir(self, j, (n + if k == VK_UP { q - 1 } else { 1 }) % q); }
            E::Foco(true) => self.s = Sabe::ler(),
            E::Foco(false) => { self.recado = None; self.parar_de_ouvir(); if self.escreve { self.escrever(j, false); } }
            E::Medida | E::Tema => {}
            E::Cru(WM_DESTROY, ..) => {
                self.parar_de_ouvir(); ajustes::guardar();
                // Trocou de aplicativo antes de a ultima mudanca valer.
                if self.pend != 0 { self.evento(j, E::Tempo(VALER)); }
                return true;
            }
            _ => return false,
        }
        j.redesenhar();
        true
    }
    fn zona(&self, x: f32, y: f32) -> Zona { central::no_topo(y, self.bot.em(x, y).is_none()) }
    fn cursor(&self) -> PCWSTR { match self.bot.sobre { Some(Ac::Busca) => IDC_IBEAM, Some(_) => IDC_HAND, None => IDC_ARROW } }
    fn dica(&self) -> Option<(String, Area)> { self.bot.dica() }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn linhas() -> Vec<L> { (0..ABAS.len()).flat_map(|a| pagina(a, &Sabe { pontas: vec!["x".into()], ..Default::default() })).flat_map(|p| if let Parte::Grupo(g) = p { g } else { vec![] }).collect() }
    #[test] fn toda_linha_tem_ajuste() {
        for a in ABAS { assert!(!desenhos::de(a.1).is_empty(), "{}", a.1); }
        for l in linhas() {
            match l.c {
                C::Chave(c) => assert!(matches!(ajustes::de_fabrica(c), Some(J::Sim(_))), "{c}"),
                C::Trilho(c, ..) => { let (a, b) = ajustes::limites(c); assert!(b > a && matches!(ajustes::de_fabrica(c), Some(J::Num(_))), "{c}"); }
                C::Escolha(c, o) => { let Some(J::Txt(p)) = ajustes::de_fabrica(c) else { panic!("{c}") }; assert!(o.iter().any(|o| o.1 == p), "{c}"); }
                C::Cor(c) | C::Tecla(c) => assert!(matches!(ajustes::de_fabrica(c), Some(J::Txt(_))), "{c}"),
                _ => {}
            }
        }
    }
    #[test] fn modelos_so_mexem_no_visual() {
        for (de, visual) in [(De::Dock, DOCK), (De::Barra, BARRA), (De::Inicio, INICIO)] { for m in modelos(de) { for (c, v) in m.1 { assert!(visual.contains(c), "{c}"); assert_eq!(std::mem::discriminant(&ajustes::do_texto(v)), std::mem::discriminant(&ajustes::de_fabrica(c).unwrap()), "{c}"); } } }
        for c in DOCK.iter().chain(DOCK_RESTO).chain(BARRA).chain(BARRA_RESTO).chain(INICIO).chain(INICIO_RESTO).chain(VIDRO) { assert!(ajustes::de_fabrica(c).is_some(), "{c}"); }
    }
    #[test] fn busca_sem_acento() {
        let s = Sabe::default();
        assert!(achar("icone dock", &s, false).iter().any(|a| a.0 == 3));
        assert!(achar("OPCAO buscar", &s, false).iter().any(|a| a.0 == 8));
        assert!(achar("zzzz", &s, true).is_empty());
        assert_eq!(passar(0.33, 0.05), 0.35);
        assert_eq!((quem("BarInk"), quem("Reach"), quem("StartIcon")), (P_BARRA, P_DOCK, 0));
    }
}
