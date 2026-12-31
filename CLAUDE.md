# Soleira

Programa nativo de Windows 11 que veste a barra de tarefas com estilos prontos, da transparente à doca flutuante de vidro
líquido. Rust, com uma DLL mínima em C++. Criado em 29/12/2026. **O pedido inteiro, com as etapas, está em `docs/pedido.md`** (fora do
git, porque tem coisa pessoal).

**Este repositório é público:** nada pessoal em arquivo nenhum, nem foto da área de trabalho de alguém. Código e comentários em
inglês; tela em português e inglês; documentação e commits em português.

## Onde está

As seis etapas do pedido estão feitas: a a d com o aval dele ou fotografadas, e (janela, meus estilos, atalhos, instalador, 0.6.0) e
f (Desktop Glow 1.10.0, onde ela vem desmarcada) em 31/12/2026, juntas, por ordem dele. **A 1.0.0 (31/12/2026, número
pedido por ele) tem o Menu Iniciar nosso, a doca por cima das janelas e o canto do relógio**, e ele mandou publicar. Falta refazer o custo com `tools/cost.py`,
com a placa livre. Resultados e números em `docs/pesquisa-barra-de-tarefas.md`: ler antes de mudar qualquer decisão daqui.

## Regras que não se quebram

- Só `tap/` entra no Explorer. Vidro e doca ficam no processo da Soleira.
- `tap/` só muda opacidade e, no canto do relógio, `RenderTransform` (`corner.h`); guarda o valor de antes e devolve, e repõe a forma da barra quando o programa morreu com ela recortada. **Nunca `Visibility`**: já causou laço de quedas nesta build.
- Teste que pode derrubar o Explorer roda só no Sandbox (`tools/sandbox.ps1`). A DLL só entra no Explorer do PC na versão que
  passou lá, e nunca com o TranslucentTB ligado.
- Na tela real, só pelo `tools/tour.py` (os estilos), `tools/tour-dock.py` (as docas), `tools/tour-scene.py` (as situações e a cor) e `tools/prove.py` (as provas): eles esperam 5 minutos sem ninguém e param no primeiro toque (com a pessoa
  avisada e liberando, `--idle 10`).
- Nunca fechar o TranslucentTB nem outro programa da pessoa.
- Não copiar código do TranslucentTB nem do Windhawk (GPL-3.0). Estudar pode.
- Nada de kernel, arquivo do sistema, exceção no antivírus.

## Estrutura

- `crates/glass`: o motor em Direct3D 11. `glass.hlsl` é a óptica (veio do liquid-glass-rust), `material.rs` desenha, `eye.rs`
  captura o monitor sem a barra e sem o vidro, `surface.rs` é a janela, `monitor.rs`, `gpu.rs` e `spring.rs` vieram da Orla e
  do liquid-glass-rust. Os shaders são compilados no `build.rs`.
- `crates/shell`: a barra vista de fora. `bars.rs` acha as barras e o que as cobre, `parts.rs` lê os botões pela acessibilidade,
  `tap.rs` conversa com a DLL, `cut.rs` recorta a barra até sobrar a bandeja (e anota na janela dela o que havia antes),
  `apps.rs` diz que programa é cada janela, `jump.rs` lê recentes e tarefas, `icon.rs` tira os ícones, `art.rs` desenha os nossos.
- `crates/app`: o programa, `Soleira.exe`. `app.rs` é o laço, `ears.rs` ouve o Windows, `dress.rs` é uma barra vestida (molas,
  peças, vidro), `pane.rs` as camadas do compositor (o fosco não usa placa nossa), `style.rs` os estilos em números, `guard.rs` o
  vigia, o freio e o atalho, `start_menu.rs` a volta pelo Menu Iniciar, `config.rs` o `~/.soleira/config.json`.
  A doca: `dock.rs` é o desenho e as molas, `desk.rs` liga tudo (janelas, painéis, recorte, esconder), `hand.rs` é o mouse e o
  arrastar, `sheet.rs` os painéis (nome, janelas ao vivo, menu, desenhos), `census.rs` conta programas e ícones numa thread,
  `works.rs` faz fora do laço o que pode esperar pelo Explorer, `ink.rs` escreve o texto.
  As situações: `scene.rs` diz o que cada estilo vira e quanto esperar antes de acreditar; quem olha as janelas é o `bars.rs`.
  A cor: `palette.rs` tira duas cores de uma imagem (OKLab), `song.rs` ouve a música numa thread, `shell/src/paper.rs` lê o papel
  de parede. Cor que segue alguma coisa muda em 3 s (`SLOW` em `dress.rs`).
  O Menu Iniciar também é **outro processo** (`Soleira.exe --menu <pid>`, `menu/`), que espera escondido e abre em ~20 ms: `mod.rs` é a
  janela e a conversa (achado pela classe `Soleira.Menu`), `view.rs` o desenho, `find.rs` a busca e as páginas de Configurações, `book.rs`
  lê programas, fixados e ícones numa thread e guarda `~/.soleira/start.json`; `shell/src/programs.rs` pergunta ao Windows. `win_key.rs` é
  a tecla Windows sozinha, por Raw Input, **sem gancho de teclado**; vale também em tela cheia (pedido dele, bateria `start-full`), e a barra vem para a frente junto e volta para trás com ele (`lift` em `desk.rs` e `bars.rs`: o Explorer não faz isso por um menu que não é o dele). `room.rs` é a doca sem espaço reservado, `under.rs` olha se ela tampa
  algo (a régua é o `peek.rs` do `glass`: texto, ou forma que não chega à borda da tela; mexeu nela, `tools/under-pages.py`), e quem esconde e traz de volta pela borda é o `tuck` do `desk.rs`. Opções: `start.own`, `start.key`, `dock.onlyCovering`.
  A janela é **outro processo** (`Soleira.exe --window`), para a memória dela não ficar na barra: `window/mod.rs` é o laço,
  `view.rs` as telas, `ui.rs` os controles (modo imediato), `canvas.rs` o Direct2D, `sample.rs` as amostras com o vidro de verdade.
  Os dois conversam por arquivo: `config.json` (o programa relê), `preview.json` (o que o mouse experimenta, com o pid de quem
  pediu) e `state.json` (atalho recusado). `mine.rs` são os estilos da pessoa e o `.soleira`, `keys.rs` os atalhos e com quem eles
  batem, `startup.rs` e `update.rs` vieram do Leme.
- `crates/proof`: as provas. `veil.rs` é o vidro na tela real, `dock.rs` o desenho da doca, `region.rs` corta a barra e devolve,
  `shot.rs` tira foto e filma como outro programa, `wall` põe um fundo conhecido atrás da barra e `same` compara fotos.
- `tap/`: a DLL. `order.h` é a conversa (repetida em `crates/shell/src/tap.rs`); `test/host.cpp` é o Explorer de mentira.
- **Canto do relógio (1.1.0):** `tap/corner.h` acha cada parte da bandeja, esconde, junta, muda de tamanho e de lugar; a conta é do `corner` em
  `style.rs`, e `config.corner.hide` vale para todos os monitores e estilos. Parte que some fica com escala 0,001 estacionada na ponta: com
  escala 0 a acessibilidade continua dizendo o tamanho antigo. O conteúdo não sai da faixa da barra, e os painéis de som e calendário do
  Windows continuam abrindo no canto de sempre. Bateria: `corner` (`old` começa com a DLL antiga dentro, `dark`).
  Desde a 1.2.0 ele tem vidro próprio: `Own` em `glass/src/material.rs` (por peça, no `own`/`hue`/`shape.w` do cbuffer), campos `tray_*` do
  `Adjust`, e `biggest` limita o tamanho ao que cabe (com duas linhas, relógio com data ou teclado, bem menos que 200%). A bateria é `corner-glass`.
  Na doca o vidro dele cresce para fora da faixa da barra, até a altura dela (`AS_THE_DOCK`, bateria `corner-tall`): `foot` é onde a peça
  pisa e `lift` o quanto o conteúdo sobe, que é menos, porque o Windows só o desenha dentro da barra.
  A janela dos ícones ocultos abre centrada na seta e saía da tela: `keep_whole` em `bars.rs` a traz de volta (bateria `overflow`).
- **Menu Iniciar de vidro (1.2.0):** `menu/glaze.rs`. A placa nasce numa thread; o fosco fica por baixo até o vidro ter visto o fundo (~100 ms).
  Só com estilo de vidro naquele monitor, transparência do Windows ligada e `start.glass`. Bateria `start-glass [dark]`. O processo do menu fica com ~85 MB.
- **Ícones de vidro (1.1.0):** `shell/src/glaze.rs` separa a placa e a figura do ícone que o programa já tem e desenha as duas em vidro.
  **Nem todo ícone leva placa** (dono, 31/12/2026: "tira a placa dos apps do windows e do icone do windows"): o que é do Windows (`behind`,
  também pelo destino do atalho) e toda figura com forma própria saem por `thing`, com o vidro no próprio desenho. Placa só para quem já tem, para
  os poucos de `BEHIND` (Chrome, Firefox, VS Code, OBS...; o Brave não, por ordem dele) e para figura toda branca, que sumiria na doca clara. Nenhum logotipo mora no repositório. O contorno foi medido da imagem
  que o dono mandou (canto de 0,64 do meio lado, expoente 2,6): não mudar. Olhar com `soleira-proof glaze build/glaze/x.png side=80
  only=nome,nome` (tem os programas da pessoa: nunca no repositório). Opção `dock.glass`, ligada sem escolha; só valem na doca e no nosso Iniciar,
  porque a barra do Windows desenha os dela. Bateria: `glass-icons`.
- `tools/`: `build.ps1` (o pacote, em `dist/`), `install.ps1` (instala e tira; vai no pacote), `publish-release.ps1` (`-BuildOnly` é o que
  o Desktop Glow usa; sem isso publica, decisão dele), `cargo-idle.ps1` (compila sem pesar), `build-tap.cmd [test]`, `test-tap.sh`, `prove.py`, `cost.py`,
  `sandbox.ps1 -Battery inside|together|open` e `in-sandbox.sh` (um comando no Sandbox já aberto), `tour.py` (os estilos na tela
  real; no fim conta as travadas), `contrast.py` (texto contra fundo; meta 4,5), `sheet.py` e `films.py` (folhas para olhar), `make-icon.py`.

## Como rodar

- `tools\cargo-idle.ps1 build --release -p soleira-proof` e `tools\cargo-idle.ps1 test --release -p soleira-glass`.
- Sem abrir nada na tela: `soleira-proof birth` mede cada passo de criar um vidro em cada monitor, `weight` a memória de cada um, e `overlay` diz se um medidor
  de quadros escreve por cima do desenho.
- Ordens do programa: sem nada abre a barra e a janela; `--startup` e `--closed` só a barra; `--window` só a janela; `--quit` fecha
  os dois e devolve a barra; `--restore` devolve **e deixa em repouso** (`on: false`): nunca usar em instalador.
- Fotos da janela sem abrir nada na tela: compilar com `--features photo` e rodar `Soleira.exe --window <pasta>` com `SOLEIRA_HOME`
  de mentira. O que se entrega é compilado **sem** `photo`.
- Fotos em memória, sem abrir nada: `target\release\soleira-proof picture build\photos [fundo.png]`. As `smoke-*` são o tema
  escuro sobre fundo claro.
- DLL: `tools\build-tap.cmd test`, depois `sh tools/test-tap.sh target/release/soleira-proof.exe`.
- Baterias do programa: `tools\sandbox.ps1 -Battery open` e depois, uma por vez, `OUT=open sh tools/in-sandbox.sh
  @tools/sandbox/X.ps1` com `falls`, `slow`, `brake`, `life`, `hide`, `card`, `screen` (com `resize-sandbox.ps1` do lado de fora) e
  `look`/`swap` para fotos (os dois pedem os estilos por argumento; sem eles não provam nada). Da doca (`dock.ps1` é a biblioteca delas): `births` (abre 14 vezes), `dock-keys`, `dock-hide`, `dock-look`, `hands` (mouse, menus e
  arrastar), `icons`, `bin`, `leave`, `held` (a janela que morre na mão), `crowd` (40 fixados e 50 janelas; numa tela estreita, `resize-sandbox.ps1 800 922 60`) e `dead`. Das situações e da cor (`stage.ps1` é a biblioteca delas):
  `app` (a vida inteira, do pacote: copiar o zip para `build/sandbox/open/package.zip` antes; instala, clica na janela, atalho,
  tira, instala de novo), `glow` (o mesmo pelo setup do Desktop Glow: copiar o `DesktopGlow-Setup.exe` para lá antes), `scene`, `unseen` (janelas sem foco, e o custo do mouse), `panel`, `color dark|light`, `music`, `alive`, `blank` (o papel animado que vem preto) e, para fotos, `scene-look dark|light`. `over`, `under`, `edge` (a doca e as janelas) e `start` (o Menu Iniciar inteiro). **Mexeu no programa? Só as baterias do que mudou**, e `falls`, `held` e `life` quando mexer na DLL, no resgate ou no jeito de abrir e fechar. Rodar todas a cada mudança é exagero (dono, 31/12/2026).
- `SOLEIRA_LOG=arquivo` escreve um diário; `SOLEIRA_HOME=pasta` usa outra configuração.
- `prove.py`, `tour.py` e `cost.py` usam as cópias em `build\`: copiar depois de compilar.

## Armadilhas

- Papel de parede em vídeo tem blocos de compressão, e o ganho no escuro os realça: fundo calmo leva um desfoque pequeno, não
  zero (`min(a.z, 1.9)` em `body`).
- **O corpo do vidro não soma cinza.** Em fundo escuro ele multiplica a luz que já existe; somar um valor fixo vira placa cinza.
  Mudou `glass.hlsl`? Olhar ampliado em fundo escuro, claro, colorido e de texto, e medir o branco sobre o miolo: 4,5:1 ou mais.
- **Só janela visível pode ficar fora da captura.** Com ela escondida o Windows diz "ok" e ignora, e o vidro se enxerga até virar
  cor chapada. Mostrar primeiro, `leave_out` depois, e conferir com `soleira-proof selfie`. Foto de vidro só vale depois de
  centenas de quadros: com um quadro o defeito não aparece.
- O objeto de espera do swapchain se apaga ao ser esperado: usar o retorno da espera, não perguntar de novo. E a janela precisa
  aparecer antes do primeiro quadro.
- XAML descarta o rosto de um elemento que ninguém segura: a DLL segura o retângulo enquanto ele está escondido.
- `SetWindowExclusionList` não está no SDK nem em documentação que eu tenha achado. Se falhar, plano B.
- `GetLastInputInfo` não conta controle de videogame: por isso `prove.py` também olha tela cheia.
- `HostBackdropBrush` aceita matriz de cor e máscara (`CompositionMaskBrush`), e é assim que o halo do Transparente não tem borda.
- Enquanto os botões da barra deslizam, a acessibilidade diz uma ponta certa e a outra errada: `Parts::settled` completa pela
  simetria. Com a barra escondida ela diz bobagem: `Parts::read` devolve nada.
- O Sandbox vem com as animações do Windows desligadas, e aí o programa salta em vez de animar, como deve.
- **Nunca criar placa nem usar shader pela primeira vez no laço que move a barra.** O driver compila no primeiro uso: 4,1 s no
  vídeo integrado do PC dele, uma vez por nome de executável. É o `Order::make` de `glass/src/card.rs`, numa thread. O diário
  escreve `a slow turn` quando uma volta do laço passa de 50 ms. Abrir a captura também é numa thread (`eye::Order`), e enquanto isso o vidro usa a última imagem (`memory` em `dress.rs`); o vidro só nasce com a barra parada (`App::glass`). Para ver a primeira vez de novo, copiar o `.exe` com outro nome.
- A roupa antiga de uma barra só sai 20 ms depois da nova (`Later::Shed`): tirar na hora deixa um quadro sem fundo.
- Ao sair, a doca some antes de a barra ser devolvida inteira (`App::undress`): na ordem contrária os ícones do Windows aparecem
  por cima dela. `tools/sandbox/leave.ps1` filma isso.
- Travada de segundos no Sandbox pode ser o diário: ele é escrito no laço, e na pasta compartilhada espera o disco do PC. Por isso
  fica no disco do Sandbox (`soleira.ps1`) e o `in-sandbox.sh` o traz no fim.
- `RTSSHooksCompatibility` exportado no `.exe` (e no `soleira-proof`) é o que mantém o RivaTuner fora da barra.
- **A DLL não sai do Explorer do PC até ele reiniciar.** Versão nova dela roda de outra pasta (`tour-dock.py` usa
  `build\run-<versão>`). Arquivo em uso não se apaga, mas se move: `install.ps1` e o `InUse.cs` do Desktop Glow mandam para a
  pasta temporária.
- O teclado dele é US-International: Ctrl+Alt+letra ou número escreve caractere (AltGr). Atalho assim é aviso (`Clash::Writes`), não recusa.
- **A pergunta de acessibilidade feita durante a injeção se perde**, e o laço ficava esperando: `ask_bar` pergunta depois que a
  peça respondeu.
- Barra que se esconde: ao terminar de se esconder o Explorer tira o nosso recorte, e recortar enquanto ela volta deixa a bandeja
  vazia. `cut_again` recorta só com ela parada. Os botões também mentem durante o deslize (`Parts::home`). Se o mouse saiu dela pela
  doca, ela não se esconde sozinha: `nudge`. As duas linhas do recorte, em cima e embaixo, são as que a fazem voltar.
- Com o Iniciar aberto a barra some da lista de janelas de cima para baixo: ver `hider` em `bars.rs`.
- Fechar uma captura com o Explorer congelado prende quem fecha: por isso é numa thread (`Drop` do `Eye`).
- Programa que só tem ícone pequeno vem do Windows com uma moldura em volta: `lost` em `icon.rs` pega o pequeno de verdade.
- Arquivo restaurado com `mv` guarda a data antiga, e o cargo não recompila: `touch`.
- **A DLL entra no Explorer uma vez só** e fica esperando o próximo programa (`KNOCK` em `order.h`). Entrar de novo depois que uma
  janela morreu na mão do mouse derruba o Explorer. Mudou a DLL? Subir `VERSION` nos dois lados (`tap.cpp` e `tap.rs`).
- Janela feita no Sandbox por um processo que não sabe da escala nasce em outro lugar: o mouse do teste segura o vazio e tudo passa.
  Bateria nova de defeito: provar primeiro que ela falha na versão velha.
- Programa de papel de parede em vídeo também aparece como mídia tocando: `song.rs` só aceita quem tem capa.
- **Programa encerrado não quer dizer programa morto:** com a placa ocupada o Windows segura o processo por segundos, e a peça só
  devolvia a barra depois. Quem resgata pede à peça (`Tap::rescue`), com a página aberta **antes** de encerrar: o nome dela some com
  o último processo que a tem. A bateria `falls` segura o morto com um depurador.
- Outra sessão pesada no PC (Blender, placa a 98%) reprova bateria de tempo: ver `nvidia-smi` antes de julgar. Mas olhar a foto: foi
  assim que apareceu o defeito de cima.
- **O Sandbox pode nascer com o Smart App Control ligado** (desde 31/12/2026) e barrar os executáveis daqui. Depois de abrir, rodar
  `OUT=open sh tools/in-sandbox.sh @tools/sandbox/unlock.ps1`: desliga só lá dentro (o dono autorizou em 31/12/2026). Nunca no PC.
- **Papel animado às vezes vem todo preto** na leitura (`paper.rs`): nunca trocar pela imagem do Windows, que está escondida atrás dele.
- **Janela se mexe sem estar na frente** (aberta por outro programa, sem foco): ouvir só a da frente deixava a barra com o visual errado
  até outra coisa acontecer. `ears.rs` ouve a thread de cada janela com botão na barra (`follow_only`), nunca o sistema inteiro: o mouse
  também é uma janela. A bateria `scene` não via isso, porque as janelas dela ganham o foco; quem prova é a `unseen`.
- **A doca só sai de cima de texto ou coisa com detalhe** (dono, 31/12/2026: nuvem embaixo a fazia sumir). Em `ps_busy`, contorno é um degrau
  seco: o que o resto do quadrado também sobe é descontado, e traço de texto se conta com o grão alisado. Baixar um desses limites traz as nuvens de volta;
  o teste de unidade do `peek.rs` tem nuvens com grão. Fundo dele que errar entra em `build/under` (fora do git), nunca no repositório.
- **Atalho do Windows com a tecla Win esconde a descida da outra tecla** do Raw Input (Win+E): só a subida chega. Por isso `win_key.rs`
  guarda quais estão apertadas. Teste que aperta e solta no mesmo milissegundo prova bobagem: segurar 60 ms.
- **Lista dentro de shader custa caro:** duas `float3[48]` no `ps_busy` faziam o driver da NVIDIA reservar 217 MB no processo (um bloco só, vazio, fora da
  RAM, que só some com a placa) e ~225 MB na placa enquanto olhava. Somar de novo a cada pergunta dá a mesma resposta (nas provas por processador, 1,7 vez mais lento; na placa não foi medido). `soleira-proof weight` pesa cada
  passo (placa, vidro, captura, `peek`): rodar ao mexer em shader. Memória privada alta com pouca RAM: procurar primeiro um bloco `0x404`.
- Nem toda placa aceita quadros para o compositor (a Intel de mentira do Sandbox recusa): `Gpu::quiet` experimenta uma por uma.
- `WM_ACTIVATE` pode chegar no meio de um desenho, com o estado emprestado: anotar (`LEFT`) e fechar depois.
- Na `falls`, o caso `f-held` às vezes reprova com o desenho da doca ainda na tela: é o depurador segurando a thread que tem a janela.
  A barra em si volta. Olhar a foto antes de julgar.
- Uma bateria por vez no Sandbox: a que passa de 2 min continua rodando em segundo plano e estraga a seguinte (`falls` leva ~2 min).
- DLL nova com o Sandbox já aberto: a velha fica presa no Explorer de lá e o programa diz `the piece: no answer`, com a doca sem nascer e as
  outras linhas dando `ok` à toa. Reiniciar o Explorer da caixa e apagar `C:\proof\soleira_tap.dll` antes.
- A DLL vale para todas as barras de uma vez: não existe "original do Windows" só num monitor.
