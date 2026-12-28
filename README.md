# NitroSearch Ultra Lite 0.5.0

Executável independente para Linux x86_64, baseado nas rotinas gráficas locais do NitroFiles Micro. Rust sem std, chamadas diretas ao Linux e X11.

Execute ./nitrosearch-ultra-lite ou ./nitrosearch-ultra-lite "$HOME/Documents". Para instalar no menu use ./instalar.sh. Para recompilar use ./build.sh com Rust estável, Cargo e linker. Execute sh test.sh para verificar a busca no terminal.

Digite palavras em qualquer ordem, como relatorio ext:pdf. Tab ou clique alterna categorias. Setas, roda, Home, End e Page Up/Down navegam. Enter ou clique duplo abre com /usr/bin/xdg-open. Ctrl+Enter abre a pasta. F5 reconstrói o índice, Ctrl+H inclui ou exclui ocultos. Esc limpa ou sai.

No terminal use ./nitrosearch-ultra-lite --cli -q 'relatorio ext:pdf' [pasta]. --hidden inclui ocultos. O terminal percorre os diretórios diretamente, sem arquivo de índice. A saída traz um caminho por linha e pode ser ambígua para nomes com quebras de linha.

## Motor próprio

O índice e o avaliador de consultas em Rust são usados pela janela e pelo terminal, sem FSearch ou GTK. A janela registra o nome, o tipo, o tamanho e a última alteração no índice temporário. O terminal avalia os mesmos filtros durante a leitura direta. Use F2 para consultar exemplos e F5 após alterações nos arquivos. A barra lateral aceita arraste e clique na trilha.

| Consulta | Resultado |
|---|---|
| `relatorio ext:pdf;txt` | Nome contendo relatório e extensão PDF ou TXT |
| `size:>=1mib size:<5mb` | Tamanhos de 1 MiB até menos de 5 MB |
| `dm:>=2025-01-01 dm:<2026-01-01` | Alterações em 2025, em UTC |
| `path:documentos !rascunho` | Pasta de origem contém documentos e o nome não contém rascunho |
| `folder:projeto OR file:ata` | Pastas com projeto ou arquivos com ata |
| `relatorio-??.pdf` | Nome completo com dois bytes normalizados entre o hífen e a extensão |

Use números inteiros nos tamanhos. Espaços combinam critérios, OR separa alternativas e ! nega o termo seguinte sem espaço. Com * ou ? o padrão cobre o nome inteiro. Os filtros de tamanho não somam conteúdo de diretórios. O motor e os menus fazem parte do mesmo executável. Não há outro modo de interface.

## Menus

- **Arquivo** abre outra janela, o item ou a pasta. F5 atualiza o índice, F6 alterna o monitoramento e F7 alterna a gravação do índice.
- **Editar** permite copiar, recortar, copiar caminho, selecionar tudo, desmarcar, inverter seleção e configurar preferências (Ctrl+P). Para múltiplos itens, use Ctrl+clique. Recortar apenas oferece os caminhos ao gerenciador de arquivos. A movimentação só ocorre ao colar nele. Mantenha a janela aberta até colar.
- **Ver** controla barra de estado, filtros de categoria, botão de pesquisa, ocultos, coluna de extensão e restauração da ordem de leitura.
- **Pesquisar** alterna busca no caminho (Ctrl+L), diferenciação de maiúsculas (Ctrl+M, também preserva os acentos) e expressão regular (Ctrl+R).
- **Ajuda** inclui guia (F1), projeto, relatos de problemas e informações da versão.

Clique no título de uma coluna para ordenar e clique de novo para inverter. Nome e extensão usam comparação de bytes, com normalização de caixa ASCII para o nome. Datas usam UTC. A ordenação externa combina lotes de até 96 KiB por meio de arquivos temporários. Pode exigir espaço livre de algumas vezes o tamanho do índice para listas grandes.

## Terminal e expressões regulares

```sh
nitrosearch-ultra-lite --cli --sort=-size -q 'ext:pdf' "$HOME"
nitrosearch-ultra-lite --cli --regex -q '^ata-(final|[0-9]+)\.pdf$' "$HOME"
nitrosearch-ultra-lite --private --no-watch --exclude='target;node_modules' "$HOME"
```

Use --sort=name, path, size, date ou ext, com sinal de menos para ordem decrescente. --exclude aceita nomes exatos separados por ponto e vírgula e desativa o cache. --case e --path reproduzem as opções da janela. O prefixo regex: trata toda a consulta como expressão regular. O mecanismo próprio opera por bytes normalizados e suporta âncoras, ponto, classes, intervalos, grupos, alternativas, * + ? e classes abreviadas como \d. Limite de 384 estados e 20 níveis de agrupamento. Não há retroreferências, lookaround ou repetição por chaves.

## Índice e monitoramento

A interface mantém a última pasta indexada em `~/.cache/.nitrosearch-index-v5` com permissão 0600. O índice inclui nomes, hierarquia, tamanhos e datas. Não guarda o conteúdo dos documentos. Use --private para não ler nem gravar essa cópia. Desativar o salvamento não apaga uma cópia anterior. O terminal lê diretamente a pasta.

Ao reabrir a mesma pasta, o programa valida e exibe o índice salvo. Com monitoramento ligado, refaz a leitura após aproximadamente 1,2 segundo. O inotify acompanha até 512 diretórios e agrupa eventos antes de refazer a varredura. Em árvores maiores, ou com monitoramento parcial, há uma varredura complementar a cada 60 segundos. Com --no-watch, use F5 para atualizar a cópia salva. Preferências e seleção são locais à janela.

## Medições

Em Debian 13 com Xvfb a 800 × 510, 275.521 itens, ordenação por nome, monitoramento, cache e pesquisa em modo regex, foram medidos 272 KiB de PSS e pico residente de 276 KiB em /proc. O índice salvo ocupou 8.981.103 bytes. Os valores variam e não incluem memória do servidor gráfico, cache do sistema ou estruturas de monitoramento do kernel.

## Limites

Requer X11 local ou XWayland, DISPLAY=:N, visual TrueColor, fonte 9x15 e /var/tmp com O_TMPFILE. A indexação, a ordenação e as consultas são síncronas e podem pausar a janela. A área de transferência suporta até 64 KiB de caminhos e a seleção permite até 512 exceções individuais. As preferências não se mantêm entre sessões. O aplicativo não oferece todas as ações de gerenciamento de arquivos do FSearch.

A janela guarda até 32 resultados por página. A entrada usa o mapa básico do teclado X11, sem composição de acentos. A busca aceita grafia sem acentos em português. A exibição usa Latin-1, outros caracteres podem aparecer como ?. Limites de 1023 bytes para consulta, 255 por nome, caminhos abaixo de 4096 bytes e 128 níveis de subpastas. Pastas inacessíveis ou além dos limites podem gerar leitura parcial. A busca não desce por links simbólicos encontrados.
