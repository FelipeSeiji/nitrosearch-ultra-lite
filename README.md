# NitroSearch Ultra Lite 0.6.0

Executável independente para Linux x86_64, baseado nas rotinas gráficas locais do NitroFiles Micro. Rust sem std, chamadas diretas ao Linux e X11.

Execute ./nitrosearch-ultra-lite ou ./nitrosearch-ultra-lite "$HOME/Documents". Para instalar no menu use ./instalar.sh. Para recompilar use ./build.sh com Rust estável, Cargo e linker. Execute sh test.sh para verificar a busca no terminal.

Digite palavras em qualquer ordem, como relatorio ext:pdf. Tab ou clique alterna categorias. Setas, roda, Home, End e Page Up/Down navegam. Enter ou clique duplo abre com /usr/bin/xdg-open. Ctrl+Enter abre a pasta. F5 reconstrói o índice, Ctrl+H inclui ou exclui ocultos. Esc limpa ou sai.

No terminal use ./nitrosearch-ultra-lite --cli -q 'relatorio ext:pdf' [pasta]. --hidden inclui ocultos. O terminal percorre os diretórios diretamente, sem arquivo de índice. A saída traz um caminho por linha e pode ser ambígua para nomes com quebras de linha.

## Motor próprio

O índice e o avaliador de consultas em Rust são usados pela janela e pelo terminal, sem FSearch ou GTK. A janela registra o nome, o tipo, o tamanho e a última alteração no índice temporário. O terminal avalia os mesmos filtros durante a leitura direta. Use F1 para consultar exemplos e F5 após alterações nos arquivos. A barra lateral aceita arraste e clique na trilha.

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
- **Editar** permite copiar, recortar, copiar caminho, selecionar tudo, desmarcar, inverter seleção e configurar preferências (Ctrl+P). Para múltiplos itens, use Ctrl+clique ou Shift+clique para um intervalo. Recortar apenas oferece os caminhos ao gerenciador de arquivos. A movimentação só ocorre ao colar nele. Mantenha a janela aberta até colar.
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

Use --sort=name, path, size, date, ext ou type, com sinal de menos para ordem decrescente. --exclude aceita nomes, curingas e padrões com prefixo regex: separados por ponto e vírgula e desativa o cache. --case e --path reproduzem as opções da janela. O prefixo regex: aplica a expressão a um termo. Use --regex para a consulta inteira. O mecanismo próprio opera por bytes normalizados e suporta âncoras, ponto, classes, intervalos, grupos, alternativas, * + ? e classes abreviadas como \d. Limite de 384 estados e 20 níveis de agrupamento. Aceita repetições por chaves. Não há retroreferências ou lookaround.

## Índice e monitoramento

A interface mantém a última pasta indexada em `~/.cache/.nitrosearch-index-v5` com permissão 0600. O índice inclui nomes, hierarquia, tamanhos e datas. Não guarda o conteúdo dos documentos. Use --private para não ler nem gravar essa cópia. Desativar o salvamento não apaga uma cópia anterior. O terminal lê diretamente a pasta.

Ao reabrir a mesma pasta, o programa valida o índice e pode revisá-lo após a abertura. O inotify acompanha até 512 diretórios. Quando a cobertura é parcial, há revisão periódica, por padrão a cada 60 segundos. Use --interval=120 para ajustar o período. --fanotify solicita fanotify com retorno a inotify se indisponível. Não requer serviço permanente. Esc cancela o trabalho ativo. F5 refaz a leitura e reativa o monitoramento após cancelamento.

A varredura é feita em segundo plano. Mudanças simples de arquivos em um diretório podem atualizar parte do índice. Alterações estruturais, várias pastas ou exclusões podem exigir nova varredura. A busca usa processos temporários acima de 6.000 entradas e pode usar dois em paralelo acima de 30.000 para consultas sem ordenação.

## Preferências e consultas

Abra pelo menu do sistema sem argumentos. Ctrl+P abre Geral, Índice, Filtros e Colunas. As escolhas são gravadas em `~/.config/nitrosearch-ultra-lite/settings06`. Ao iniciar com argumentos, as configurações são locais à janela. Clique em um campo para editar, Ctrl+U limpa, Enter salva e Esc cancela.

- Em Índice, separe pastas absolutas por ponto e vírgula. O sufixo `|local` limita ao dispositivo e `|manual` desliga notificações dessa raiz. Exemplo no terminal `--roots='/dados|local;/arquivos|manual'`. A lista personalizada, exclusões e --one-file-system desativam o cache persistente do índice.
- Em Filtros, defina até oito atalhos. Salve `notas=ext:pdf dm:thisyear` e pesquise `notas: janeiro`. A expansão funciona no início da consulta.
- Em Colunas, escolha a ordem, a visibilidade e a largura. Também é possível arrastar a divisória do cabeçalho. O tipo é estimado pela extensão com a tabela MIME do sistema.
- Combine `(relatorio OR ata) ext:pdf`, `size:1kb..3kb`, `dm:today`, `folder: empty:`, `childfilecount:>2`, `childfoldercount:1`, `childcount:5`, `parents:3`, `contenttype:application/pdf`, `ext:` e `regex:^ata-[0-9]{4} ext:pdf`. A consulta aceita até 128 nós e quatro expressões regulares.
- O botão direito abre ações para o item em foco. Ctrl+Espaço mostra uma prévia de texto local, Alt+Enter mostra propriedades. Delete abre a confirmação da lixeira via gio. Shift+Delete solicita exclusão permanente de arquivo, link ou pasta vazia. Enter confirma e Esc cancela. Abrir com recebe o caminho absoluto de um executável sem argumentos. Mantenha a execução de lançadores desativada se não confiar na origem dos arquivos .desktop.

## Medições da compilação 0.6.0

Linux x86_64, Xvfb, janela de 960 × 580, 275.599 itens, monitoramento e cache ativos. A carga incluiu consulta regex e navegação até o fim dos resultados. As amostras de /proc foram feitas em intervalos de aproximadamente 5 ms, somando a janela e seus processos de trabalho.

| Cenário | PSS em repouso | PSS após a consulta | Pico de PSS observado | Pico da soma RSS |
|---|---:|---:|---:|---:|
| Ordem de leitura, busca paralela | 280 KiB | 296 KiB | 407 KiB | 872 KiB |
| Ordenação por nome | 300 KiB | 316 KiB | 480 KiB | 720 KiB |

PSS distribui páginas compartilhadas entre processos. A soma de RSS pode contar páginas mais de uma vez. Os números não representam um teto garantido. Excluem o servidor gráfico, aplicativos externos, cache de disco e estruturas de monitoramento do kernel.

## Limites e diferenças em relação ao FSearch

Requer X11 local ou XWayland, DISPLAY=:N, visual TrueColor, fonte 9x15 e /var/tmp com O_TMPFILE. Paginação, cópia em lote e consultas pequenas podem ocupar a janela. A área de transferência suporta até 64 KiB de caminhos e a seleção admite 512 exceções individuais. As ações do menu contextual operam em um item. Não há exclusão recursiva permanente. A prévia interna mostra até nove linhas de texto. Não há integração completa com o seletor de aplicativos ou o visualizador de arquivos do ambiente gráfico.

A janela guarda até 32 resultados por página. A entrada usa o mapa básico do teclado X11, sem composição de acentos. A busca aceita grafia sem acentos em português. A exibição usa Latin-1 e outros caracteres podem aparecer como ?. Limites de 1.023 bytes para consulta, 255 por nome, caminhos abaixo de 4.096 bytes e 128 níveis de subpastas. Pastas inacessíveis ou além dos limites podem gerar leitura parcial. A busca não desce por links simbólicos encontrados.
