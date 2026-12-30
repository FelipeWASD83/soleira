# Soleira

Programa nativo de Windows 11 que veste a barra de tarefas com estilos prontos, da transparente à doca flutuante de vidro
líquido. Rust, com uma DLL mínima em C++. Criado em 29/12/2026. **O pedido inteiro, com as etapas, está em `docs/pedido.md`** (fora do
git, porque tem coisa pessoal).

**Este repositório é público:** nada pessoal em arquivo nenhum, nem foto da área de trabalho de alguém. Código e comentários em
inglês; tela em português e inglês; documentação e commits em português.

## Onde está

Etapas a (provas) e b (os sete estilos da barra, um por monitor, com freio e volta) prontas; versão 0.3.1. A b passou em todas
as baterias do Windows Sandbox. Na tela real, a 0.3.0 mostrou defeitos, corrigidos na 0.3.1, que passou no
passeio (`tools/tour.py`) nos dois monitores. Falta o aval dele. Faltam: c (doca), d (situações e cor que acompanha), e (janela, meus estilos,
atalhos, instalador), f (Desktop Glow). **Cada etapa só começa com o aval dele.** Falta também refazer o custo com
`tools/cost.py`, com a placa livre. Resultados e números em `docs/pesquisa-barra-de-tarefas.md`: ler antes de mudar qualquer
decisão daqui.

## Regras que não se quebram

- Só `tap/` entra no Explorer. Vidro e doca ficam no processo da Soleira.
- `tap/` só muda opacidade, guarda o valor de antes e devolve. **Nunca `Visibility`**: já causou laço de quedas nesta build.
- Teste que pode derrubar o Explorer roda só no Sandbox (`tools/sandbox.ps1`). A DLL só entra no Explorer do PC na versão que
  passou lá, e nunca com o TranslucentTB ligado.
- Na tela real, só pelo `tools/tour.py` (os estilos) e `tools/prove.py` (as provas): eles esperam 5 minutos sem ninguém e param no primeiro toque (com a pessoa
  avisada e liberando, `--idle 10`).
- Nunca fechar o TranslucentTB nem outro programa da pessoa.
- Não copiar código do TranslucentTB nem do Windhawk (GPL-3.0). Estudar pode.
- Nada de kernel, arquivo do sistema, exceção no antivírus.

## Estrutura

- `crates/glass`: o motor em Direct3D 11. `glass.hlsl` é a óptica (veio do liquid-glass-rust), `material.rs` desenha, `eye.rs`
  captura o monitor sem a barra e sem o vidro, `surface.rs` é a janela, `monitor.rs`, `gpu.rs` e `spring.rs` vieram da Orla e
  do liquid-glass-rust. Os shaders são compilados no `build.rs`.
- `crates/shell`: a barra vista de fora. `bars.rs` acha as barras e o que as cobre, `parts.rs` lê os botões pela acessibilidade,
  `tap.rs` conversa com a DLL.
- `crates/app`: o programa, `Soleira.exe`. `app.rs` é o laço, `ears.rs` ouve o Windows, `dress.rs` é uma barra vestida (molas,
  peças, vidro), `pane.rs` as camadas do compositor (o fosco não usa placa nossa), `style.rs` os estilos em números, `guard.rs` o
  vigia, o freio e o atalho, `start_menu.rs` a volta pelo Menu Iniciar, `config.rs` o `~/.soleira/config.json`.
- `crates/proof`: as provas. `veil.rs` é o vidro na tela real, `dock.rs` o desenho da doca, `region.rs` corta a barra e devolve,
  `shot.rs` tira foto e filma como outro programa, `wall` põe um fundo conhecido atrás da barra e `same` compara fotos.
- `tap/`: a DLL. `order.h` é a conversa (repetida em `crates/shell/src/tap.rs`); `test/host.cpp` é o Explorer de mentira.
- `tools/`: `cargo-idle.ps1` (compila sem pesar), `build-tap.cmd [test]`, `test-tap.sh`, `prove.py`, `cost.py`,
  `sandbox.ps1 -Battery inside|together|open` e `in-sandbox.sh` (um comando no Sandbox já aberto), `tour.py` (os estilos na tela
  real; no fim conta as travadas), `contrast.py` (texto contra fundo; meta 4,5), `sheet.py` e `films.py` (folhas para olhar), `make-icon.py`.

## Como rodar

- `tools\cargo-idle.ps1 build --release -p soleira-proof` e `tools\cargo-idle.ps1 test --release -p soleira-glass`.
- Sem abrir nada na tela: `soleira-proof birth` mede cada passo de criar um vidro em cada monitor, e `overlay` diz se um medidor
  de quadros escreve por cima do desenho.
- Fotos em memória, sem abrir nada: `target\release\soleira-proof picture build\photos [fundo.png]`. As `smoke-*` são o tema
  escuro sobre fundo claro.
- DLL: `tools\build-tap.cmd test`, depois `sh tools/test-tap.sh target/release/soleira-proof.exe`.
- Baterias do programa: `tools\sandbox.ps1 -Battery open` e depois, uma por vez, `OUT=open sh tools/in-sandbox.sh
  @tools/sandbox/X.ps1` com `falls`, `slow`, `brake`, `life`, `hide`, `card`, `screen` (com `resize-sandbox.ps1` do lado de fora) e
  `look`/`swap` para fotos. **Mexeu no programa? Todas de novo antes da tela real.**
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
  escreve `a slow turn` quando uma volta do laço passa de 50 ms. Abrir a captura leva isso, então o vidro só nasce com a barra parada (`App::glass`). Para ver a primeira vez de novo, copiar o `.exe` com outro nome.
- `RTSSHooksCompatibility` exportado no `.exe` (e no `soleira-proof`) é o que mantém o RivaTuner fora da barra.
- A DLL vale para todas as barras de uma vez: não existe "original do Windows" só num monitor.
