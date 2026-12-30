# Soleira

Programa nativo de Windows 11 que veste a barra de tarefas com estilos prontos, da transparente à doca flutuante de vidro
líquido. Rust, com uma DLL mínima em C++. Criado em 29/12/2026. **O pedido inteiro, com as etapas, está em `docs/pedido.md`** (fora do
git, porque tem coisa pessoal).

**Este repositório é público:** nada pessoal em arquivo nenhum, nem foto da área de trabalho de alguém. Código e comentários em
inglês; tela em português e inglês; documentação e commits em português.

## Onde está

Etapa a (provas). A DLL da transparência, o vidro atrás da barra e a doca com a bandeja nativa passaram no Windows Sandbox, juntos
e com quedas, e na tela real, com a DLL no Explorer do PC (30/12/2026). Falta refazer o custo com `tools/cost.py`, com a placa
livre: o de 29/12 é de um vidro com defeito. O material foi refeito na 0.2.0 e conferido na tela real. Nada das etapas b a f existe. Resultados e números em
`docs/pesquisa-barra-de-tarefas.md`: ler antes de mudar qualquer decisão daqui.

## Regras que não se quebram

- Só `tap/` entra no Explorer. Vidro e doca ficam no processo da Soleira.
- `tap/` só muda opacidade, guarda o valor de antes e devolve. **Nunca `Visibility`**: já causou laço de quedas nesta build.
- Teste que pode derrubar o Explorer roda só no Sandbox (`tools/sandbox.ps1`). A DLL só entra no Explorer do PC na versão que
  passou lá, e nunca com o TranslucentTB ligado.
- Na tela real, só pelo `tools/prove.py`: ele espera 5 minutos sem ninguém e para no primeiro toque (com a pessoa
  avisada e liberando, `--idle 10`).
- Nunca fechar o TranslucentTB nem outro programa da pessoa.
- Não copiar código do TranslucentTB nem do Windhawk (GPL-3.0). Estudar pode.
- Nada de kernel, arquivo do sistema, exceção no antivírus.

## Estrutura

- `crates/glass`: o motor em Direct3D 11. `glass.hlsl` é a óptica (veio do liquid-glass-rust), `material.rs` desenha, `eye.rs`
  captura o monitor sem a barra e sem o vidro, `surface.rs` é a janela, `monitor.rs`, `gpu.rs` e `spring.rs` vieram da Orla e
  do liquid-glass-rust. Os shaders são compilados no `build.rs`.
- `crates/proof`: as provas. `veil.rs` é o vidro na tela real, `dock.rs` o desenho da doca, `region.rs` corta a barra e devolve,
  `bare.rs` conversa com a DLL, `parts.rs` acha as peças pela acessibilidade, `shot.rs` tira foto como outro programa.
- `tap/`: a DLL. `order.h` é a conversa (repetida em `bare.rs`); `test/host.cpp` é o Explorer de mentira.
- `tools/`: `cargo-idle.ps1` (compila sem pesar), `build-tap.cmd [test]`, `test-tap.sh`, `prove.py`, `cost.py`,
  `sandbox.ps1 -Battery inside|together` (quedas; tudo junto) e `in-sandbox.sh` (um comando no Sandbox já aberto).

## Como rodar

- `tools\cargo-idle.ps1 build --release -p soleira-proof` e `tools\cargo-idle.ps1 test --release -p soleira-glass`.
- Fotos em memória, sem abrir nada: `target\release\soleira-proof picture build\photos [fundo.png]`. As `smoke-*` são o tema
  escuro sobre fundo claro.
- DLL: `tools\build-tap.cmd test`, depois `sh tools/test-tap.sh target/release/soleira-proof.exe`.
- `prove.py` e `cost.py` usam a cópia `build\soleira-proof.exe`: copiar depois de compilar.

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
