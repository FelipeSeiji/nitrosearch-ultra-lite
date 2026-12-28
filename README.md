# NitroSearch Micro 0.2.0

Executável independente para Linux x86_64, baseado nas rotinas gráficas locais do NitroFiles Micro. Rust sem std, chamadas diretas ao Linux e X11.

Execute ./nitrosearch-micro ou ./nitrosearch-micro "$HOME/Documents". Para instalar no menu use ./instalar.sh. Para recompilar use ./build.sh com Rust estável, Cargo e linker. Execute sh test.sh para verificar a busca no terminal.

Digite palavras em qualquer ordem, como relatorio ext:pdf. Tab ou clique alterna categorias. Setas, roda, Home, End e Page Up/Down navegam. Enter ou clique duplo abre com /usr/bin/xdg-open. Ctrl+Enter abre a pasta. F5 reconstrói o índice, Ctrl+H inclui ou exclui ocultos. Esc limpa ou sai.

No terminal use ./nitrosearch-micro --cli -q 'relatorio ext:pdf' [pasta]. --hidden inclui ocultos. O terminal percorre os diretórios diretamente, sem arquivo de índice. A saída traz um caminho por linha e pode ser ambígua para nomes com quebras de linha.

## Medições

Em Debian 13 com Xvfb, janela 800 × 510. Leituras de /proc/PID/smaps_rollup e /proc/PID/status após a indexação. Valores em KiB do processo, excluindo o servidor gráfico e o cache de arquivos do Linux.

|Itens|RSS|PSS|
|---:|---:|---:|
|0|72|68|
|1.000|84|80|
|20.000|80|76|
|aprox. 273.500|96|92|

Na pasta pessoal, após digitar nitro e usar End, RSS e pico de RSS de 96 KiB. Índice de 4.538.578 bytes. Valores variam com profundidade, tamanho dos caminhos, ambiente e páginas compartilhadas. Não há limite fixo de 96 KiB.

## Limites

A interface requer X11 local ou XWayland, DISPLAY=:N, visual TrueColor, fonte 9x15 e /var/tmp com suporte a O_TMPFILE. O índice privado sem nome (0600) guarda nomes e hierarquia e é descartado ao fechar. O sistema pode usar memória adicional para cache. Consultas percorrem o índice sequencialmente. A leitura e as buscas são síncronas e podem pausar a janela em volumes lentos. Não há monitoramento automático.

A janela guarda até 32 resultados por página. A entrada usa o mapa básico do teclado X11, sem composição de acentos. A busca aceita grafia sem acentos em português. A exibição usa Latin-1, outros caracteres podem aparecer como ?. Limites de 1023 bytes para consulta, 255 por nome, caminhos abaixo de 4096 bytes e 128 níveis de subpastas. Pastas inacessíveis ou além dos limites podem gerar leitura parcial. A busca não desce por links simbólicos encontrados.
