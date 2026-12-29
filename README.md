# Soleira

Estilos prontos para a barra de tarefas do Windows 11: da transparente a uma doca flutuante de vidro líquido, com a bandeja, o
relógio e os ícones do próprio Windows.

**Em construção.** Por enquanto só existem as provas das partes difíceis; ainda não há programa para instalar. O que já foi
provado e o que falta está em [docs/pesquisa-barra-de-tarefas.md](docs/pesquisa-barra-de-tarefas.md).

Feita em Rust, com Direct3D 11. Uma DLL pequena em C++ cuida da única coisa que só dá para fazer dentro do Explorer: deixar o
fundo da barra transparente, e devolver como estava.

Licença MIT.
