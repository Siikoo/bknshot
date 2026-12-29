#!/usr/bin/env bash
# Escribe las notas de una versión: su apartado de CHANGELOG.md, las descargas y las sumas.
#   instalador/notas.sh 0.1.2 SHA256SUMS.txt
set -euo pipefail
version=$1
sums=$2
changes=$(tr -d '\r' < "$(dirname "$0")/../CHANGELOG.md" |
    awk -v title="## $version" '$0 == title { on = 1; next } /^## / { on = 0 } on' |
    sed '/./,$!d')
[ -n "$changes" ] || { echo "CHANGELOG.md no tiene el apartado $version" >&2; exit 1; }

# GitHub respeta los saltos de línea de las notas: se unen las líneas partidas de cada punto.
printf '%s\n' "$changes" | awk '/^  / { sub(/^ +/, " "); line = line $0; next }
    NR > 1 { print line } { line = $0 } END { print line }'

setup=$(awk '$2 ~ /(setup|instalador)\.exe$/ { print $2 }' "$sums")
portable=$(awk '$2 !~ /(setup|instalador)\.exe$/ { print $2 }' "$sums")
cat <<NOTES

## Descargas

| Archivo | Para qué |
|---|---|
| \`$setup\` | **Recomendado.** Instala para tu usuario, sin permisos de administrador |
| \`$portable\` | Portátil: se abre sin instalar |

Windows 10 u 11 de 64 bits. El programa no tiene firma digital: si Windows muestra «Windows protegió su PC», pulsa *Más información* → *Ejecutar de todas formas*.

<details>
<summary>SHA256</summary>

\`\`\`
$(tr -d '\r' < "$sums")
\`\`\`

</details>
NOTES
