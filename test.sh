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
