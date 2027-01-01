# Tudo em um processo só, em Rust

Decidido em 30/12/2026: em vez de vários apps ligados entre si, um programa só. A base é o MacDesk.

## Regras

- Cada app vira um módulo (`src/tv/`, `src/task/`...), com uma chave para ligar e desligar. Módulo desligado não carrega nada.
- Dentro do programa, um módulo chama o outro direto: nada de arquivos de recado, atalhos cruzados ou procurar a janela do outro app.
- Um só de cada: desenho (`tela.rs`, hoje com quatro cópias diferentes), menus, tema, ajustes, ícone na bandeja, escuta da tecla Windows, atualização e instalador.
- O app antigo só sai do PC quando o módulo fizer tudo o que ele faz hoje e tiver passado um tempo em uso. Os ajustes da pessoa são trazidos.
- Uma falha não pode levar tudo junto: se o programa cair, ele se abre de novo. O módulo que quebra três vezes em cinco minutos fica de fora, e os outros seguem (`casa.rs`).

## Ordem

| Etapa | O que entra | Hoje | Linhas |
|---|---|---|---|
| 1 ✓ | Base comum e MacTV | Rust | 2.300 |
| 2 ✓ | MacTask | Rust | 3.700 |
| 3 ✓ | MacView | .NET | 4.600 |
| 4 ✓ | MacSnap | .NET | 7.900 |
| 5 ✓ | MacFiles | .NET | 8.300 |
| 6 ✓ (instalada em 31/12/2026) | MacBar | .NET | 17.400 |

As etapas 1 e 2 são mudança de casa; da 3 em diante é reescrita. O MacBar fica por último por ser o maior e o que mais aparece, mas as peças novas do shell (Alt+Tab, avisos) já nascem aqui.

### Falta na etapa 4

- Ensaio do véu com janelas de verdade: `cargo test ensaio_real_do_veu -- --ignored`. No primeiro ensaio o Esc ainda não tinha fechado o véu meio segundo depois, com o PC ocupado. Não instalar antes de entender.
- Miniatura, avisos, tela inicial e rolagem ao vivo.
- Idiomas, só depois de validar em português.

### Etapas 4 e 5: instaladas em 31/12/2026

Ensaiado com mouse e teclado de verdade: véu nos dois monitores, área, miniatura, editor, tela inicial e ajustes do MacSnap; criar, renomear, copiar, desfazer, apagar, arrastar, guias, busca, menu, troca do Explorer e da janela de Abrir no MacFiles. Quem chama pelos apps antigos cai aqui (`snap/app.rs` e `files/canal.rs`).

Ainda sem teste ao vivo:

- MacSnap: atalhos, cópia para a área de transferência (o ensaio não mexe nela), rolagem, gravação, texto da tela.
- MacFiles: Win+E, "mostrar na pasta" de outros programas, janela de Salvar, Espiar com vídeo, cópias que pedem administrador.
- O MacBar separado ainda não sabe que as janelas de pasta agora são do MacDesk: na dock elas podem aparecer com o nome e o ícone dele.
- "Abrir pastas e discos" direto, pelo registro, segue desligado: só com o ok da pessoa.

### Etapa 6, por partes

- [x] Ajustes e fixados no mesmo arquivo do MacBar, reconhecimento dos ícones da coleção, quem é dono de cada janela.
- [x] Dock: fixados e abertos, aumento, troca de lugar, esconder, botão direito, marcas e números. Ensaio: `--teste --bar` (ainda não rodado com janela).
- [x] Dock: prévias das janelas e visão grande, pastas em leque e grade (vistas só em foto).
- [x] Dock: animação genie (`genio.rs`), vidro e desfoque (`vidro.rs`), uma por monitor, espaço reservado quando nunca some, avisos do Windows nos números. Só com testes e foto: falta ver ao vivo. Esconder janelas alheias (abrir e voltar no genie) usa o serviço do Explorer; sem ele, ficam só minimizar e fechar.
- [x] Barra do topo: menus, relógio, bandeja com arrastar, ilha da música, som, rede, bateria, recolher e lugar reservado (`topo.rs`, `estado.rs`, `bandeja.rs`). Vista só em foto. No ensaio ela não reserva lugar nem lê a bandeja, para não brigar com o MacBar em uso; `MACDESK_BARRA=1` liga os dois.
- [x] Painéis da barra: central, Wi-Fi, Bluetooth, som, avisos com calendário e música (`painel.rs`, `som.rs`, `redes.rs`, `avisos.rs`). Vistos só em foto, com dados inventados; a leitura deste PC foi conferida. Falta provar ao vivo: ligar e desligar rádios, conectar em rede nova, conectar um fone, tirar avisos, abrir com o mouse na ilha, a capa e o tempo da música.
- [x] Avisos na ilha: volume, bateria, fones e controles, quem usa o microfone (`estado.rs`, `microfone.rs`). Vistos só em foto. Falta provar ao vivo: o volume pelas teclas, conectar um fone, um programa com o microfone aberto.
- [x] Barra: vidro e desfoque, menus juntos aos do programa (`faixa.rs`). O aviso de versão nova fica para quando houver o programa único.
- [x] Menu Iniciar e busca (`iniciar.rs`, `busca.rs`, `tecla.rs`): fixados que se arrastam, todos os aplicativos, arquivos recentes, contas, ajustes, arquivos pelo índice do Windows e a web. Vistos só em foto. Falta provar ao vivo: a tecla Windows sozinha, Ctrl+Esc e o atalho da busca (só ligam fora do ensaio), abrir, arrastar, os menus, o foco e a energia.
- [x] RAM: papel de parede em arquivo temporário mapeado (o Windows guarda e solta), área pintada em faixas de 256 linhas e memória livre devolvida quando o programa sossega (`casa.rs`, `aliviar`). No PC, logo depois de aberto: 92 MB antes, 58 MB depois. Falta medir a versão instalada depois de usar Iniciar, busca e prévias.
- [x] Processador parado: MacTask escondido mede só processador e RAM, avisos só relidos quando o arquivo do Windows muda, barrinhas do som sem redesenhar a barra, Lixeira por aviso, menos conferências com o mouse parado. De 144 para 41 milhões de ciclos por segundo. O teste ignorado `das_leituras` (`estado.rs`) mede cada consulta.
- [x] Mission Control (`missao.rs`): botão direito da dock e Win+F3. Só o arranjo e o desenho da frente foram conferidos; as miniaturas ao vivo, o voo, o foco entre monitores e o atalho ainda não.
- [x] Timer e pomodoro pela busca, com a contagem na ilha e no painel dela (`timer.rs`). Falta ouvir o som do fim.
- [x] Ajustes (dez seções, com busca), troca de ícones (coleção, imagem própria, SVG) e cópia em arquivo `.macbar`. Falta: vidro nos menus, aviso de versão nova (fica para a atualização única).
- [x] Esconder a barra do Windows (`original.rs`), com a volta garantida: ao fechar, ao cair, ao desligar o PC e, se o programa for encerrado à força, por um vigia (um processo mínimo que só espera por isso). Ctrl+Alt+B mostra e esconde. Provado só com janelas de mentira. No ensaio fica desligado; `MACDESK_ESCONDER=1` liga.

### Falta na etapa 6

- Ensaiado com janelas em 31/12/2026, por cima do MacBar separado: menus e painéis da barra, dock (aumento, prévia, menus, esconder), pasta em leque, Iniciar, busca, Mission Control, Ajustes, troca de ícone, salvar em arquivo, genie e vidro. Memória própria: 17 MB ao abrir, até 43 MB depois de usar tudo (Explorer: 64 a 68; MacBar separado: 52 a 60).
- Com o MacBar separado fechado: a barra do Windows some e volta (0,3 s depois de encerrar o programa à força), lugar reservado, bandeja à vista, tecla Windows, Ctrl+Esc, busca, Mission Control, Ctrl+Alt+B, importar, imagem própria, arrastar na dock e no Iniciar.
- Ainda sem ensaio: clicar nos ícones da bandeja, rádios, energia, dock em outro monitor, menus da Adobe, timer, jogo em tela cheia.
- No PC dele: módulo "bar" ligado em `modulos.txt`; o MacBar separado segue em `D:\Programas\MacBar`, fora do início. A volta está em `saida\volta` (`MacDesk-antes-do-bar.exe`, `MacBar.lnk`, `modulos.txt`, `macbar-ajustes`).
- Vidro nos menus, aviso de versão nova, idiomas.

## Exceções

O vigia da barra do Windows, acima.

O MacTask como administrador abre em um processo à parte, só ele: o resto não deve ter esse poder.

## A decidir

- Nome do programa único.
- O que fazer com os apps já publicados separados.

## Para o Explorer poder ficar fechado

Base feita em 31/12/2026 (`src/sozinho.rs`) e provada por períodos de menos de um minuto com o Explorer fechado. `MacDesk.exe --sem-explorer` o fecha, `--com-explorer` ou Ctrl+Alt+B o traz de volta. Nos testes, um guarda de fora que sobrou de outra rodada reabriu o Explorer: conferir se não há nenhum antes de medir.

- [x] Rede de segurança: o vigia reabre o Explorer se o MacDesk cair ou travar (travar: não provado ao vivo), e um atalho o traz de volta. Encerrado pelo Gerenciador, o vigia ia junto por ser filho; agora ele não tem pai e é reaberto se sumir. Provado pelo dono em 31/12/2026: o Explorer voltou sozinho.
- [x] Área sem o `Progman`: as janelas seguem no lugar. Abrir o MacDesk já sem o Explorer ainda não foi provado.
- [x] Chrome pela dock e Word pelo Iniciar abrem com o Explorer fechado (testado pelo dono).
- [x] Fechar sozinho (`conferir`, ajuste "Manter o Explorer do Windows fechado", ligado de fábrica): 20 s sem janela que precise dele; 2 min depois de ele abrir, na primeira vez em cada entrada no Windows; no máximo 4 vezes em 10 min; Ctrl+Alt+B o deixa aberto até o MacDesk abrir de novo.
- [x] Lugar reservado da barra e da dock, também para outros programas, e anúncios da bandeja aceitos.
- [x] Programas que abrem com o Windows, uma vez por entrada e só com `--no-lugar` (lista conferida, nunca executada). Também os `RunOnce` da pessoa e os da loja que são programas comuns; os `RunOnce` do computador pedem administrador.
- [x] Avisos na tela (`src/bar/banner.rs`): sem o Explorer eles continuam chegando à central, e nós os mostramos no canto; também os balões da bandeja. Respeitam o "Não perturbe", a escolha de cada programa e a tela cheia. Tocam o som de aviso da pessoa, menos onde ela o desligou. Faltam: botões e resposta dentro dele (o Windows não os entrega a outro programa).
- [x] Atalhos só com o Explorer fechado (`src/bar/atalhos.rs`): Alt+Tab (`alternar.rs`), Win+Tab, E, D, M, Shift+M, V (`colar.rs`), S, A, N, I, 1 a 9, Shift+S, volume e mídia. Win+K, P, L e U continuaram com dono sem ele. Win+setas e Win+Shift+← → tinham dono mas não faziam nada: o encaixe é nosso (`encaixe.rs`).
- [x] Alt+Tab: fechar a janela marcada com Q, W, Delete, X ou botão do meio; os nomes já aparecem junto com a lista.
- [x] MacSnap: gravar sem o Explorer. O Windows recusa a captura de monitores sem ele; `espelho.rs` pega direto da placa de vídeo.
- [x] **Configurações nossas** (Win+I): `config.rs` (o que cada página mostra e muda) e `ajustar.rs` (a janela). Rede, Bluetooth, som, telas, papel de parede, aparência, energia, aplicativos, abrir ao ligar e este computador. Os endereços `ms-settings:` dessas páginas abrem a nossa, em `casco::abrir`; o resto segue no Windows.
- [x] Configurações: mouse e teclado, endereço da conexão (só ver) e adicionar ou remover aparelhos Bluetooth (`redes.rs`). Parear e remover de verdade: não provado.
- [x] Configurações: data e hora, impressoras, procurar atualizações, cor de destaque, ligar VPN, endereço fixo e DNS (`sistema.rs`). Só lidos e testados sem mudar nada no PC. Seguem no Windows: conta e senha, instalar atualizações, criar VPN, idioma.
- [x] Win+ponto: emojis e símbolos com busca em português (`emojis.rs`, lista em `emojis.txt`), escritos direto no programa, sem mexer no que foi copiado. Win+X: ferramentas do sistema (`rapido.rs`).
- [x] Provado ao vivo em 01/01/2027, menos gravar e ditar: Win+G grava a tela (e termina a gravação); Win+H dita (`ditado.rs`, com o serviço de fala do Windows; neste PC falta instalar a fala em português); Win+Ctrl+setas, D e F4 são as nossas áreas de trabalho (`areas.rs`): as janelas das outras ficam escondidas, e um arquivo as devolve numa queda.
- [x] Configurações do Windows: o pedido fica parado até existir um Explorer (provado). Aplicativos da loja: a Calculadora falha na hora ("Classe não registrada"). `com_socorro` traz o Explorer de volta e insiste nos dois casos (provado em 31/12/2026: Configurações por script, Calculadora pelo dono).
- [x] **Lixeira nossa** (`lixeira.rs`): lê direto do disco; busca, ordem, restaurar (o mesmo caminho do desfazer), apagar de vez e esvaziar, sempre perguntando. O ícone muda por aviso da pasta no disco do Windows; em outros discos, só com o Explorer aberto.
- [x] Painel de Controle abre a nossa página “Mais do Windows”, com 13 ferramentas clássicas que não usam o Explorer. Uma biblioteca abre a pasta dela no MacFiles.
- [x] Alt+F4 sem programa à vista na frente abre o nosso menu de desligar (`sair.rs`); janela minimizada ou de outra área não fecha por ele.
- [x] Genie de voltar sem o Explorer: a imagem guardada sobe e a janela só volta no fim. Só pela dock e pelos nossos atalhos. Abrir fica com a animação do Windows: sem o Explorer, não há como esconder a janela nova.
- Provado ao vivo em 31/12/2026, 20:44, sem o Explorer: emojis (195 ms, texto certo, cópia intacta), Win+X, Lixeira pelo Executar (só abrir e fechar) e as 12 páginas das Configurações.
- [x] Redes: botão de atualizar e busca a cada 10 s, nas Configurações e no painel da barra. Bluetooth: luz verde no conectado e amarela no que está conectando.
- [x] Ctrl+A, copiar, colar, desfazer e mouse nos campos do MacTask e das Configurações: usam o mesmo campo dos outros painéis.
- [x] Papel de parede nosso: a escolha fica em `papel.txt`, a troca sozinha é do MacDesk e o Windows só recebe uma cópia. Antes, com o Explorer fechado, não dava nem para ler.
- [x] Memória: janelas de texto e ícones sem o driver de vídeo. Instalado em 01/01/2027: 47 a 53 MB ao abrir, 74 a 78 parado depois (antes: 49 e 87). Os módulos da NVIDIA que ainda carregam devem ser do vidro da dock e da barra, que captura com a placa (não confirmado).
- [x] Dock: janelas guardadas juntas voltam juntas, a prévia abre também com o mouse parado, genie na placa de vídeo (`genio_placa.rs`, 61 para 202 quadros por segundo no ensaio). Janelas de programas como administrador: não provado.
- [x] Telas sem textos que ensinam a usar, como nos apps da Apple.
- [x] Um menu de cada tipo desenhado no Figma com auto layout, para a pessoa mexer; o que mudar lá volta para `menu.rs`.
- [ ] Por último: entrar no lugar do Explorer ao ligar o PC, só nesta conta (`Winlogon\Shell` do usuário).
- [x] **Ajustes numa janela só** (`central.rs`): os oito aplicativos de um lado, as seções no meio e a página à direita, no desenho do Figma. Cada um entrega a sua página (`ajustar.rs`, `bar/opcoes.rs`, `files/opcoes.rs`, `snap/opcoes.rs`, `tv/editor.rs`, `task/opcoes.rs`, `view/opcoes.rs`); a janela tem uma linha própria, e o que é de um módulo aberto vai para a linha dele. A busca dos ajustes do MacBar abre com Ctrl+F. Ver sem abrir nada: `--foto-ajustes pasta 1 [apps]`; ensaio: `--teste --ajustes n`.
