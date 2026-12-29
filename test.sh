#!/bin/sh
set -eu
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
mkdir "$t/Documentos" "$t/.cache"
touch "$t/Documentos/Relatório Final.PDF" "$t/Relatorio.txt" "$t/.cache/dado.pdf"
ln -s "$t" "$t/voltar"
buscar(){ ./nitrosearch-ultra-lite --cli "$@" "$t"; }
test "$(buscar -q 'final relatorio')" = "$t/Documentos/Relatório Final.PDF"
test "$(buscar -q 'ext:PDF')" = "$t/Documentos/Relatório Final.PDF"
test "$(buscar -q 'RELATÓRIO' | wc -l)" -eq 2
test "$(buscar --hidden -q 'ext:pdf' | wc -l)" -eq 2
test -z "$(buscar -q 'ext:docx')"
test "$(buscar -q documentos)" = "$t/Documentos"
test "$(buscar | wc -l)" -eq 4
echo '7 verificações passaram.'
truncate -s 1024 "$t/Documentos/Relatório Final.PDF"
touch -d '2025-02-28 12:00 UTC' "$t/Documentos/Relatório Final.PDF"
pdf="$t/Documentos/Relatório Final.PDF"
test "$(buscar -q 'size:>=1kib size:<2kb')" = "$pdf"
test "$(buscar -q 'dm:2025-02-28 ext:pdf')" = "$pdf"
test -z "$(buscar -q 'dm:2025-02-29')"
test "$(buscar -q 'path:documentos ext:pdf;odt')" = "$pdf"
test "$(buscar -q 'relat* !ext:txt')" = "$pdf"
test "$(buscar -q 'folder:doc | file:*.pdf' | wc -l)" -eq 2
test -z "$(buscar -q 'size:10000000tb')"
test "$(buscar -q 'file:relatori?.txt')" = "$t/Relatorio.txt"
test "$(buscar -q 'dm:>=2025-02-01 dm:<2025-03-01 ext:pdf')" = "$pdf"
echo '9 verificações adicionais passaram.'
test "$(buscar --regex -q '^relat(or|ad)io (final|novo)\.pdf$')" = "$pdf"
test "$(buscar -q 'regex:^[a-z]+\.txt$')" = "$t/Relatorio.txt"
test "$(buscar --path -q 'documentos/relatorio')" = "$pdf"
test -z "$(buscar --case -q 'relatorio')"
test -z "$(buscar --exclude=Documentos -q ext:pdf)"
test "$(buscar --sort=-size -q 'file:relatorio' | head -1)" = "$pdf"
if buscar --regex -q '[a-z' 2>/dev/null; then exit 1; fi
mkdir "$t/lote"
i=3200
while [ "$i" -gt 0 ]; do
    : > "$t/lote/registro-$i.bin"
    i=$((i-1))
done
buscar -q ext:bin > "$t/normal"
LC_ALL=C sort -r "$t/normal" > "$t/esperado"
buscar --sort=-name -q ext:bin > "$t/ordenado"
cmp "$t/esperado" "$t/ordenado"
test "$(buscar -q 'regex:^registro-\d+\.bin$' | wc -l)" -eq 3200
echo '9 verificações de regex, exclusão e ordenação passaram.'
mkdir "$t/vazia"
test "$(buscar -q '(relatorio OR ata) ext:pdf')" = "$pdf"
test "$(buscar -q 'size:1kb..3kb ext:pdf')" = "$pdf"
test "$(buscar -q 'dm:today ext:txt')" = "$t/Relatorio.txt"
test "$(buscar -q 'folder: empty:')" = "$t/vazia"
test "$(buscar -q 'folder: childfilecount:3200')" = "$t/lote"
test "$(buscar -q 'contenttype:application/pdf')" = "$pdf"
test "$(buscar -q 'regex:^relat.* ext:pdf')" = "$pdf"
test "$(buscar -q '"relatorio final"')" = "$pdf"
test -z "$(buscar '--exclude=*.PDF' -q ext:pdf)"
test -z "$(buscar '--exclude=regex:^Doc' -q ext:pdf)"
test "$(buscar --one-file-system --sort=type --roots="$t/Documentos;$t/lote|local" -q ext:pdf)" = "$pdf"
echo '11 verificações de consultas avançadas e pastas passaram.'
test "$(buscar --regex -q '^registro-[0-9]{3}\.bin$' | wc -l)" -eq 900
test "$(buscar --regex -q '^registro-(1|2){1,2}\.bin$' | wc -l)" -eq 6
test "$(buscar --regex -q '^registro-1{2,}\.bin$' | wc -l)" -eq 3
if buscar --regex -q 'x{9,3}' 2>/dev/null; then exit 1; fi
echo '4 verificações de repetição passaram.'
touch "$t/ΑΘΗΝΑ.txt"
test "$(buscar -q 'αθηνα')" = "$t/ΑΘΗΝΑ.txt"
echo 'Verificação de minúsculas em grego passou.'
touch "$t/sem-sufixo"
test "$(buscar -q 'ext: sem-sufixo')" = "$t/sem-sufixo"
test "$(buscar -q 'folder:(nofolderonly:sem-sufixo)')" = "$t/sem-sufixo"
test "$(buscar -q 'file:(nofilesonly:vazia)')" = "$t/vazia"
echo '3 verificações de extensão e modificadores passaram.'
