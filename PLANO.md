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
| 4 (escrito, falta instalar) | MacSnap | .NET | 7.900 |
| 5 (escrito, falta instalar) | MacFiles | .NET | 8.300 |
| 6 (começado: dock) | MacBar | .NET | 17.400 |

As etapas 1 e 2 são mudança de casa; da 3 em diante é reescrita. O MacBar fica por último por ser o maior e o que mais aparece, mas as peças novas do shell (Alt+Tab, avisos) já nascem aqui.

### Falta na etapa 4

- Ensaio do véu com janelas de verdade: `cargo test ensaio_real_do_veu -- --ignored`. No primeiro ensaio o Esc ainda não tinha fechado o véu meio segundo depois, com o PC ocupado. Não instalar antes de entender.
- Miniatura, avisos, tela inicial e rolagem ao vivo.
- Idiomas, só depois de validar em português.

### Falta na etapa 5

- Nada foi testado com a janela aberta: arrastar, soltar, menus, Espiar com vídeo, janela de Abrir e Salvar.
- Troca das janelas do Explorer e dos programas: ensaiar com `--teste --files-troca <pasta ou programa>`, que só mexe no que tiver esse nome.
- Ligar "Abrir pastas e discos" muda o registro da pessoa: só com o ok dela.
- Entrar em `casa::trazer()` só na hora de instalar.

### Etapa 6, por partes

- [x] Ajustes e fixados no mesmo arquivo do MacBar, reconhecimento dos ícones da coleção, quem é dono de cada janela.
- [x] Dock: fixados e abertos, aumento, troca de lugar, esconder, botão direito, marcas e números. Ensaio: `--teste --bar` (ainda não rodado com janela).
- [x] Dock: prévias das janelas e visão grande, pastas em leque e grade (vistas só em foto).
- [ ] Dock: animação genie, vidro e desfoque, uma por monitor, espaço reservado quando nunca some, avisos do Windows nos números.
- [ ] Barra do topo: menus, relógio, bandeja, ilha, som, Wi-Fi, Bluetooth, bateria, avisos e central.
- [ ] Iniciar, busca e Mission Control.
- [ ] Ajustes, troca de ícones e cópia de segurança.
- [ ] Esconder a barra do Windows, com a volta dela garantida se o programa cair.

## Exceção

O MacTask como administrador abre em um processo à parte, só ele: o resto não deve ter esse poder.

## A decidir

- Nome do programa único.
- O que fazer com os apps já publicados separados.
