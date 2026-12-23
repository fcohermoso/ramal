# Las notas del borrador de una release (PRD 05, "Release y CI"): las del
# cuerpo de la PR de la versión, con el SHA-256 del instalador. Solo lee de
# GitHub. El texto de la PR no pasa nunca por la línea de órdenes ni se
# imprime: va de `gh` al fichero.
#
# En la PR, las notas son el último apartado, "## Notas de la versión". Pueden
# ir entre dos líneas `---`. La línea "SHA-256 del instalador:" se rellena.
param(
  [Parameter(Mandatory)] [string] $Tag,
  [Parameter(Mandatory)] [string] $Installer,
  [Parameter(Mandatory)] [string] $Out,
  [string] $Repo = 'fcohermoso/ramal',
  # El MSIX de la misma ejecución lleva la identidad de prueba.
  [switch] $TestMsix
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

function Get-Notes([string[]] $body) {
  $start = -1
  for ($i = 0; $i -lt $body.Count; $i++) {
    if ($body[$i] -match '^## Notas de la versión\b') { $start = $i + 1; break }
  }
  if ($start -lt 0) { return }
  $lines = @($body | Select-Object -Skip $start)
  $first = 0
  while ($first -lt $lines.Count -and -not $lines[$first].Trim()) { $first++ }
  $lines = @($lines | Select-Object -Skip $first)
  if ($lines.Count -and $lines[0].Trim() -eq '---') {
    $lines = @($lines | Select-Object -Skip 1)
    $end = 0
    while ($end -lt $lines.Count -and $lines[$end].Trim() -ne '---') { $end++ }
    $lines = @($lines | Select-Object -First $end)
  }
  # La firma de la PR no es de las notas.
  (@($lines | Where-Object { $_ -notmatch '^🤖 Generated with ' }) -join "`n").Trim()
}

$commit = git rev-parse --verify "$Tag^{commit}"
if ($LASTEXITCODE) { throw "No está la etiqueta $Tag" }
# La PR que sube la versión puede no ser la última antes de la etiqueta.
$bump = git log -1 --format=%H '-G^version = ' $commit -- Cargo.toml
if ($LASTEXITCODE) { throw "git log: $LASTEXITCODE" }

$notes = $null
foreach ($sha in @($commit, $bump) | Where-Object { $_ } | Select-Object -Unique) {
  $numbers = gh api "repos/$Repo/commits/$sha/pulls" --jq '.[] | select(.merged_at != null) | .number'
  if ($LASTEXITCODE) { throw "gh api: no se han podido leer las PR de $sha" }
  foreach ($number in $numbers) {
    $body = gh api "repos/$Repo/pulls/$number" --jq '.body // ""'
    if ($LASTEXITCODE) { throw "gh api: no se ha podido leer la PR #$number" }
    $notes = Get-Notes @($body | ForEach-Object { $_.TrimEnd("`r") })
    if ($notes) { "Notas de la PR #$number"; break }
  }
  if ($notes) { break }
}

$warnings = @()
if (-not $notes) {
  $warnings += 'No hay ninguna PR de esta versión con el apartado "Notas de la versión": faltan las notas.'
}
if ($TestMsix) {
  $warnings += 'El MSIX de esta ejecución lleva la identidad de prueba: no sirve para Partner Center. Faltan las variables `MSIX_*` del repo. El instalador de esta release no cambia.'
}

$hash = (Get-FileHash -Algorithm SHA256 $Installer).Hash.ToLowerInvariant()
$line = "SHA-256 del instalador: ``$hash``"
$filled = $false
$lines = @(foreach ($text in "$notes" -split "`n") {
  if (-not $filled -and $text -match '^SHA-256 del instalador:') { $filled = $true; $line } else { $text }
})
if (-not $filled) { $lines += '', $line }

$callout = @()
if ($warnings) {
  $callout = @('> [!WARNING]', '> **Borrador: quita este aviso antes de publicar.**') +
    @($warnings | ForEach-Object { ">`n> - $_" }) + ''
  $warnings | ForEach-Object { "::warning::$_" }
}
($callout + $lines) -join "`n" | Set-Content -Encoding utf8NoBOM $Out
