<#
.SYNOPSIS
  Writes THIRD-PARTY-NOTICES.txt for one Freehold tool, from that tree's Cargo.lock, with cargo-about.

.DESCRIPTION
  Covers the crates the installer ships: the normal and build dependencies of the app and CLI
  packages (not dev-dependencies, not xtask or the web app), for one target. Each package is
  resolved on its own, as build-freehold.ps1 builds them, and the two lists are merged.

  Fails (exit code 1) when any crate's licence text can't be found. cargo-about falls back to the
  SPDX canonical text when a package has no licence file; this script treats that as missing,
  because the canonical text has no copyright line. Fix a failure with a [<crate>.clarify] entry in
  about.toml, or a [[text]] in texts.toml (see README.md): the failure message lists the files the
  crate does have.

  The tree's own workspace members are left out: their licence is the tool's LICENSE-MIT,
  LICENSE-APACHE and NOTICE, which the installer ships beside the exe. Everything else, including
  vendored and git crates, must have its text.

.PARAMETER Tree
  The tool's source tree (the folder with Cargo.lock).
.PARAMETER Out
  The notices file to write.
.PARAMETER Packages
  The packages to cover, e.g. gridcraft,gridcraft-cli. Default: the workspace's one pair of
  packages named <name> and <name>-cli.
.PARAMETER Target
  The target triple to filter platform-specific dependencies by. Default x86_64-pc-windows-msvc.
.PARAMETER Config
  The cargo-about config. Default: about.toml beside this script.
.PARAMETER Texts
  Licence texts this script adds itself where a cargo-about clarification can't work (crates built
  from local source; registry crates whose repository cargo-about can't fetch from). Default: texts.toml
  beside this script. See README.md.

.EXAMPLE
  powershell -NoProfile -File make-notices.ps1 -Tree C:\src\gridcraft -Out C:\out\THIRD-PARTY-NOTICES.txt
#>
param(
  [Parameter(Mandatory)][string] $Tree,
  [Parameter(Mandatory)][string] $Out,
  [string[]] $Packages,
  [string] $Target = 'x86_64-pc-windows-msvc',
  [string] $Config,
  [string] $Texts
)
$ErrorActionPreference = 'Stop'
$work = $null
# The cargo-about release this was written and checked against; its JSON layout is what we read.
$AboutVersion = [version] '0.9.3'
$AboutInstall = "cargo install cargo-about --locked --version $AboutVersion --features cli"
$Rule = '=' * 80
# Licences that require telling users where to get the source: each crate under one gets a
# "Source code:" line (MPL-2.0 section 3.2).
$SourceOffer = @('MPL-2.0')

function Fail([string] $Message) {
  [Console]::Error.WriteLine("make-notices: $Message")
  if ($script:work) { Remove-Item -LiteralPath $script:work -Recurse -Force -ErrorAction SilentlyContinue }
  exit 1
}

# Runs a command line through cmd, so a native program's stderr goes to a file instead of becoming a
# PowerShell error. Returns the exit code.
function Invoke-Cmd([string] $Line) {
  cmd /c $Line
  return $LASTEXITCODE
}

function Get-TextHash([string] $Text) {
  $sha = [Security.Cryptography.SHA256]::Create()
  try { return (($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($Text)) | ForEach-Object { $_.ToString('x2') }) -join '') }
  finally { $sha.Dispose() }
}

# texts.toml: [[text]] tables of `key = "value"` lines; nothing else of TOML is used.
function Read-ExtraTexts([string] $Path) {
  $list = @()
  $cur = $null
  $n = 0
  foreach ($line in [IO.File]::ReadAllLines($Path)) {
    $n++
    $l = ($line -replace '\s+#.*$', '').Trim()
    if ($l -eq '' -or $l.StartsWith('#')) { continue }
    if ($l -eq '[[text]]') { $cur = @{ line = $n }; $list += $cur; continue }
    if ($l -match '^([a-z0-9-]+)\s*=\s*"([^"]*)"$' -and $cur) { $cur[$Matches[1]] = $Matches[2]; continue }
    Fail "$Path line $n`: can't read '$line'"
  }
  foreach ($e in $list) {
    foreach ($k in 'license', 'sha256') { if (-not $e[$k]) { Fail "$Path line $($e.line): [[text]] needs $k" } }
    if (@('path', 'url', 'file' | Where-Object { $e[$_] }).Count -ne 1) { Fail "$Path line $($e.line): [[text]] needs one of path, url or file" }
    if (-not ($e['crate'] -or $e['repository'])) { Fail "$Path line $($e.line): [[text]] needs crate or repository" }
    if ($e['file'] -and -not ($e['crate'] -and $e['version'])) { Fail "$Path line $($e.line): a file entry names its crate and version" }
    if ($e['file']) { $e['file'] = Join-Path (Split-Path -Parent $Path) $e['file'] }
    if (-not $e['base']) { $e['base'] = 'workspace' }
    if ($e['base'] -notin 'workspace', 'crate') { Fail "$Path line $($e.line): base is workspace or crate" }
  }
  return , $list
}

function Read-Json([string] $Path) {
  # PowerShell 5.1's ConvertFrom-Json caps input size; the serializer itself doesn't have to.
  Add-Type -AssemblyName System.Web.Extensions
  $s = New-Object System.Web.Script.Serialization.JavaScriptSerializer
  $s.MaxJsonLength = [int]::MaxValue
  $s.RecursionLimit = 1000
  return $s.DeserializeObject([IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8))
}

try {
  if (-not $Config) { $Config = Join-Path $PSScriptRoot 'about.toml' }
  if (-not $Texts) { $Texts = Join-Path $PSScriptRoot 'texts.toml' }
  $extraTexts = Read-ExtraTexts (Resolve-Path -LiteralPath $Texts).ProviderPath
  $Tree = (Resolve-Path -LiteralPath $Tree).ProviderPath
  $Config = (Resolve-Path -LiteralPath $Config).ProviderPath
  if (-not (Test-Path -LiteralPath (Join-Path $Tree 'Cargo.lock'))) { Fail "$Tree has no Cargo.lock" }
  $outDir = Split-Path -Parent ([IO.Path]::GetFullPath($Out))
  New-Item -ItemType Directory -Force -Path $outDir | Out-Null
  $Out = [IO.Path]::GetFullPath($Out)

  # cargo-about must be there, and new enough.
  $verLine = (cmd /c 'cargo about --version 2>nul') | Select-Object -First 1
  if ($LASTEXITCODE -ne 0 -or $verLine -notmatch '(\d+\.\d+\.\d+)') { Fail "cargo-about is not installed: $AboutInstall" }
  $have = [version] $Matches[1]
  if ($have.Major -ne $AboutVersion.Major -or $have.Minor -ne $AboutVersion.Minor -or $have -lt $AboutVersion) {
    Fail "cargo-about $have is installed; this script needs $($AboutVersion.Major).$($AboutVersion.Minor).x, at least $AboutVersion`: $AboutInstall"
  }

  $work = Join-Path ([IO.Path]::GetTempPath()) ("freehold-notices-" + [guid]::NewGuid().ToString('N').Substring(0, 12))
  New-Item -ItemType Directory -Force -Path $work | Out-Null

  # The workspace: its members (first-party, left out) and the packages' manifests.
  $metaFile = Join-Path $work 'metadata.json'
  $metaErr = Join-Path $work 'metadata.log'
  Push-Location -LiteralPath $Tree
  try { $code = Invoke-Cmd "cargo metadata --no-deps --format-version 1 --locked > `"$metaFile`" 2> `"$metaErr`"" }
  finally { Pop-Location }
  if ($code -ne 0) { Fail "cargo metadata failed in $Tree`n$(Get-Content -Raw $metaErr)" }
  $meta = Read-Json $metaFile
  $members = @{}
  foreach ($id in $meta['workspace_members']) { $members[$id] = $true }
  $manifests = @{}
  foreach ($p in $meta['packages']) { if ($members.ContainsKey($p['id'])) { $manifests[$p['name']] = $p['manifest_path'] } }

  $Packages = @($Packages | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
  if ($Packages.Count -eq 0) {
    $pairs = @($manifests.Keys | Where-Object { $manifests.ContainsKey("$_-cli") } | Sort-Object)
    if ($pairs.Count -ne 1) { Fail "can't tell the app and CLI packages apart (found $($pairs.Count) <name>/<name>-cli pairs); pass -Packages" }
    $Packages = @($pairs[0], "$($pairs[0])-cli")
  }
  foreach ($p in $Packages) { if (-not $manifests.ContainsKey($p)) { Fail "$p is not a package in $Tree's workspace" } }

  # One cargo-about run per package. --fail makes an unresolvable licence expression an error.
  $crates = @{}        # crate id -> @{ name; version; license; repository; source; dir; manifest }
  $licenceNames = @{}  # SPDX id -> full name
  $sections = [ordered]@{} # licence id + text -> @{ name; id; text; from; users = @{} }
  $missing = @{}       # crate id -> licence ids that fell back to the canonical text
  $warnings = New-Object System.Collections.Generic.List[string]
  foreach ($p in $Packages) {
    $json = Join-Path $work "$p.json"
    $log = Join-Path $work "$p.log"
    Write-Host "make-notices: $p ($Target)"
    Push-Location -LiteralPath $Tree
    try {
      $code = Invoke-Cmd ("cargo about generate --format json --fail --locked --target $Target " +
        "-m `"$($manifests[$p])`" -c `"$Config`" -o `"$json`" 2> `"$log`"")
    } finally { Pop-Location }
    $logText = if (Test-Path -LiteralPath $log) { Get-Content -Raw -LiteralPath $log } else { '' }
    if ($code -ne 0) { Fail "cargo about failed for $p (exit code $code):`n$logText" }
    # A clarification that no longer matches (new version, changed file) only warns in cargo-about.
    foreach ($l in ($logText -split "`r?`n")) { if ($l -match 'WARN') { $warnings.Add(($l -replace '\x1b\[[0-9;]*m', '').Trim()) } }

    $data = Read-Json $json
    foreach ($c in $data['crates']) {
      $pkg = $c['package']
      if ($members.ContainsKey($pkg['id'])) { continue }
      $crates[$pkg['id']] = @{
        name = $pkg['name']; version = $pkg['version']; license = [string] $c['license']; declared = [string] $pkg['license']
        repository = $pkg['repository']; source = [string] $pkg['source']
        manifest = $pkg['manifest_path']; dir = Split-Path -Parent $pkg['manifest_path']
      }
    }
    foreach ($l in $data['licenses']) {
      $licenceNames[$l['id']] = $l['name']
      $users = @($l['used_by'] | ForEach-Object { $_['crate']['id'] } | Where-Object { -not $members.ContainsKey($_) })
      if ($users.Count -eq 0) { continue }
      if (-not $l['source_path']) {
        foreach ($u in $users) {
          if (-not $missing.ContainsKey($u)) { $missing[$u] = @() }
          if ($missing[$u] -notcontains $l['id']) { $missing[$u] += $l['id'] }
        }
        continue
      }
      $text = ([string] $l['text']) -replace "`r`n", "`n"
      $key = $l['id'] + "`n" + $text
      if (-not $sections.Contains($key)) { $sections[$key] = @{ name = $l['name']; id = $l['id']; text = $text; users = @{} } }
      foreach ($u in $users) { $sections[$key].users[$u] = $true }
    }
  }

  # Every crate needs at least one licence text, and none may rest on the canonical fallback.
  $covered = @{}
  foreach ($t in $sections.Values) { foreach ($u in $t.users.Keys) { $covered[$u] = $true } }
  foreach ($id in $crates.Keys) {
    if (-not $covered.ContainsKey($id) -and -not $missing.ContainsKey($id)) { $missing[$id] = @('(none)') }
  }
  # texts.toml fills what is still missing: `path` entries only for crates from local source (path or
  # git), `url` entries only for registry crates whose repository cargo-about can't fetch from, `file`
  # entries (a licence text kept beside texts.toml) for the one crate version they name.
  $roots = @{}
  $mismatch = @{}
  $fetched = @{}
  foreach ($id in @($missing.Keys)) {
    $c = $crates[$id]
    $fromRegistry = $c.source -like 'registry+*' -or $c.source -like 'sparse+*'
    # Under a plain `A OR B` licence, a text for any one alternative covers the crate.
    $alts = if ($c.license -match '^[\w.+-]+( OR [\w.+-]+)+$') { $c.license -split ' OR ' } else { @() }
    foreach ($lic in @($missing[$id])) {
      if (-not $missing.ContainsKey($id)) { break }
      $entries = @($extraTexts | Where-Object {
          ($_['license'] -eq $lic -or $alts -contains $_['license']) -and (-not $_['version'] -or $_['version'] -eq $c.version) -and
          (($_['crate'] -and $_['crate'] -eq $c.name) -or
            ($_['repository'] -and ($c.repository -eq $_['repository'] -or $c.source -like "git+$($_['repository'])*"))) -and
          ($(if ($_['file']) { $true } elseif ($_['url']) { $fromRegistry } else { -not $fromRegistry })) })
      foreach ($e in $entries) {
        if ($e['file']) {
          $from = $e['file']
          if (-not (Test-Path -LiteralPath $from)) { $mismatch["$id|$lic"] = "$from is missing"; continue }
          $text = [IO.File]::ReadAllText($from) -replace "`r`n", "`n"
        } elseif ($e['url']) {
          $from = $e['url']
          if (-not $fetched.ContainsKey($from)) {
            try {
              [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
              $wc = New-Object Net.WebClient
              $fetched[$from] = [Text.Encoding]::UTF8.GetString($wc.DownloadData($from))
            } catch { $fetched[$from] = $null; $mismatch["$id|$lic"] = "can't fetch $from`: $($_.Exception.Message)" }
          }
          if ($null -eq $fetched[$from]) { continue }
          $text = $fetched[$from] -replace "`r`n", "`n"
        } else {
          if ($e['base'] -eq 'crate') { $base = $c.dir } else {
            if (-not $roots.ContainsKey($c.manifest)) {
              $loc = (cmd /c "cargo locate-project --workspace --message-format plain --manifest-path `"$($c.manifest)`" 2>nul") | Select-Object -First 1
              $roots[$c.manifest] = if ($LASTEXITCODE -eq 0 -and $loc) { Split-Path -Parent $loc } else { $null }
            }
            $base = $roots[$c.manifest]
          }
          if (-not $base) { continue }
          $from = Join-Path $base $e['path']
          if (-not (Test-Path -LiteralPath $from)) { continue }
          $text = [IO.File]::ReadAllText($from) -replace "`r`n", "`n"
        }
        $sum = Get-TextHash $text
        if ($sum -ne $e['sha256']) { $mismatch["$id|$lic"] = "$from has sha256 $sum (LF), texts.toml line $($e.line) wants $($e['sha256'])"; continue }
        $got = $e['license']
        $key = $got + "`n" + $text
        $name = if ($licenceNames.ContainsKey($got)) { $licenceNames[$got] } else { $got }
        if (-not $sections.Contains($key)) { $sections[$key] = @{ name = $name; id = $got; text = $text; users = @{} } }
        $sections[$key].users[$id] = $true
        $mismatch.Remove("$id|$lic")
        if ($got -eq $lic) { $missing[$id] = @($missing[$id] | Where-Object { $_ -ne $lic }) } else { $missing[$id] = @(); $c.license = $got }
        if ($missing[$id].Count -eq 0) { $missing.Remove($id) }
        break
      }
    }
  }

  if ($missing.Count -gt 0) {
    # cargo-about's warnings explain a failed clarification (a checksum or file that no longer matches).
    # "config found for a crate not present in the graph" only means the shared config covers other tools.
    foreach ($w in ($warnings | Where-Object { $_ -notmatch 'not present in the graph' } | Select-Object -Unique)) { Write-Warning $w }
    $lines = foreach ($id in ($missing.Keys | Sort-Object { $crates[$_].name }, { $crates[$_].version })) {
      $c = $crates[$id]
      $isLocal = -not ($c.source -like 'registry+*' -or $c.source -like 'sparse+*')
      $where = if ($isLocal) { "texts.toml [[text]] path (local source: $(if ($c.source) { $c.source } else { 'path' }))" }
        elseif (-not $c.repository) { "texts.toml [[text]] url (no repository in its metadata)" }
        else { "about.toml [$($c.name).clarify], or texts.toml [[text]] url if cargo-about can't fetch from its repository" }
      "  $($c.name) $($c.version)  [$($c.license)]  no text for: $($missing[$id] -join ', ')  -> $where"
      "    package: $($c.dir)"
      if ($c.repository) { "    repository: $($c.repository)" }
      foreach ($lic in $missing[$id]) { if ($mismatch.ContainsKey("$id|$lic")) { "    checksum: $($mismatch["$id|$lic"])" } }
      $cands = @(Get-ChildItem -LiteralPath $c.dir -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '(?i)licen[cs]e|copying|copyright|notice|authors|unlicense' })
      foreach ($f in $cands) {
        $sum = if ($isLocal) { (Get-TextHash ([IO.File]::ReadAllText($f.FullName) -replace "`r`n", "`n")) + ' (LF)' } else { (Get-FileHash -Algorithm SHA256 -LiteralPath $f.FullName).Hash.ToLowerInvariant() }
        "    has $($f.Name)  sha256 $sum"
      }
      if ($cands.Count -eq 0) { "    has no licence file: clarify from the repository at the published commit (.cargo_vcs_info.json)" }
    }
    Fail ("$($missing.Count) crate(s) have no licence text (see notices\README.md):`n" + ($lines -join "`n"))
  }

  # Write the file.
  $sortedCrates = @($crates.Values | Sort-Object { $_.name }, { [string] $_.version })
  $byLicence = @{}
  foreach ($t in $sections.Values) {
    if (-not $byLicence.ContainsKey($t.id)) { $byLicence[$t.id] = @{} }
    foreach ($u in $t.users.Keys) { $byLicence[$t.id][$u] = $true }
  }
  $sb = New-Object System.Text.StringBuilder
  $nl = "`r`n"
  [void] $sb.Append("THIRD-PARTY SOFTWARE NOTICES$nl$nl")
  [void] $sb.Append("This program ($($Packages -join ', ')) includes the $($sortedCrates.Count) third-party crates listed below.$nl")
  [void] $sb.Append("Their licence texts follow the list. The program's own licence is in LICENSE-MIT, LICENSE-APACHE$nl")
  [void] $sb.Append("and NOTICE beside it.$nl$nl")
  [void] $sb.Append("Generated by cargo-about $have from Cargo.lock for $Target.$nl$nl")
  [void] $sb.Append("Licences: " + (($byLicence.Keys | Sort-Object { - $byLicence[$_].Count }, { $_ } |
        ForEach-Object { "$_ ($($byLicence[$_].Count))" }) -join ', ') + "$nl$nl")
  [void] $sb.Append("$Rule${nl}CRATES$nl$nl")
  foreach ($c in $sortedCrates) {
    $lic = if ($c.declared -and $c.declared -ne $c.license) { "$($c.declared); used under $($c.license)" } else { $c.license }
    [void] $sb.Append("$($c.name) $($c.version)  ($lic)$nl")
  }
  # MPL-2.0 (section 3.2) requires telling users where the source of the covered files can be had.
  $sourceLines = @()
  $offerIds = @{}
  foreach ($id in $SourceOffer) { if ($byLicence.ContainsKey($id)) { foreach ($u in $byLicence[$id].Keys) { $offerIds[$u] = $id } } }
  foreach ($u in ($offerIds.Keys | Sort-Object { $crates[$_].name }, { [string] $crates[$_].version })) {
    $c = $crates[$u]
    $where = @()
    if ($c.source -like 'registry+*' -or $c.source -like 'sparse+*') {
      $where += "https://crates.io/crates/$($c.name)/$($c.version) (download: https://crates.io/api/v1/crates/$($c.name)/$($c.version)/download)"
    }
    $vcsFile = Join-Path $c.dir '.cargo_vcs_info.json'
    $sha = $null; $sub = ''
    if (Test-Path -LiteralPath $vcsFile) {
      $vcs = Read-Json $vcsFile
      $sha = $vcs['git']['sha1']
      if ($vcs.ContainsKey('path_in_vcs') -and $vcs['path_in_vcs']) { $sub = '/' + $vcs['path_in_vcs'] }
    } elseif ($c.source -match '^git\+(?<url>[^?#]+).*#(?<sha>[0-9a-f]{7,40})$') {
      $sha = $Matches['sha']; if (-not $c.repository) { $c.repository = $Matches['url'] }
    }
    if ($c.repository) {
      $m = [regex]::Match($c.repository, '^https?://github\.com/(?<repo>[^/]+/[^/#?]+?)(\.git)?(/|$)')
      if ($m.Success -and $sha) { $where += "https://github.com/$($m.Groups['repo'].Value)/tree/$sha$sub" }
      elseif ($sha) { $where += "$($c.repository) at commit $sha" }
      else { $where += $c.repository }
    }
    if ($where.Count -eq 0) { Fail "$($c.name) $($c.version) is under $($offerIds[$u]) and has no source location to give" }
    $sourceLines += "$($c.name) $($c.version) ($($offerIds[$u])): $($where -join '; ')"
  }
  if ($sourceLines.Count -gt 0) {
    [void] $sb.Append("$nl$Rule${nl}SOURCE CODE$nl$nl")
    [void] $sb.Append("The crates below are under the Mozilla Public License 2.0. Their source code, unchanged, is$nl")
    [void] $sb.Append("available at:$nl$nl")
    foreach ($l in $sourceLines) { [void] $sb.Append("Source code: $l$nl") }
  }
  $ordered = @($sections.Values | Sort-Object { $_.id }, { ($_.users.Keys | ForEach-Object { $crates[$_].name } | Sort-Object | Select-Object -First 1) })
  foreach ($t in $ordered) {
    [void] $sb.Append("$nl$Rule$nl$($t.name) ($($t.id))${nl}Used by:$nl")
    foreach ($u in ($t.users.Keys | Sort-Object { $crates[$_].name }, { [string] $crates[$_].version })) {
      [void] $sb.Append("  $($crates[$u].name) $($crates[$u].version)$nl")
    }
    [void] $sb.Append($nl + ($t.text.Trim("`n") -replace "`n", $nl) + $nl)
  }
  [IO.File]::WriteAllText($Out, $sb.ToString(), (New-Object Text.UTF8Encoding($false)))

  # Read the file back: every crate must be named under a licence section that has text, and every
  # crate that needs a source location must have its line.
  # A licence text can itself contain a line of '=': a piece that doesn't start a section belongs to
  # the one before it.
  $pieces = New-Object System.Collections.Generic.List[string]
  foreach ($piece in (([IO.File]::ReadAllText($Out) -split [regex]::Escape("$nl$Rule$nl")) | Select-Object -Skip 1)) {
    $first = ($piece -split "`r`n")[0]
    if ($first -eq 'CRATES' -or $first -eq 'SOURCE CODE') { $pieces.Add(''); continue }
    if ($piece -match '^[^
]+
Used by:
' -or $pieces.Count -eq 0) { $pieces.Add($piece) }
    else { $pieces[$pieces.Count - 1] += "$nl$Rule$nl" + $piece }
  }
  $found = @{}
  foreach ($section in $pieces) {
    if ($section -eq '') { continue }
    $m = [regex]::Match($section, '^(?<head>[^\r\n]+)\r\nUsed by:\r\n(?<users>(?:  [^\r\n]+\r\n)+)\r\n(?<text>[\s\S]*)$')
    if (-not $m.Success -or $m.Groups['text'].Value.Trim().Length -lt 20) { Fail "$Out has a licence section without text: $(($section -split "`r`n")[0])" }
    foreach ($u in ($m.Groups['users'].Value -split "`r`n")) { if ($u.Trim()) { $found[$u.Trim()] = $true } }
  }
  $unlisted = @($sortedCrates | Where-Object { -not $found.ContainsKey("$($_.name) $($_.version)") } | ForEach-Object { "$($_.name) $($_.version)" })
  if ($unlisted.Count -gt 0) { Fail "$Out has no licence text for: $($unlisted -join ', ')" }
  $writtenText = [IO.File]::ReadAllText($Out)
  $noSource = @($offerIds.Keys | Where-Object { $writtenText -notmatch ('(?m)^Source code: ' + [regex]::Escape("$($crates[$_].name) $($crates[$_].version) ")) } |
    ForEach-Object { "$($crates[$_].name) $($crates[$_].version)" })
  if ($noSource.Count -gt 0) { Fail "$Out has no source location for: $($noSource -join ', ')" }

  Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
  Write-Host ("make-notices: {0} crates, {1} licence texts ({2}) -> {3}" -f $sortedCrates.Count, $sections.Count,
    (($byLicence.Keys | Sort-Object) -join ', '), $Out)
  exit 0
} catch {
  Fail "$($_.Exception.Message) (make-notices.ps1 line $($_.InvocationInfo.ScriptLineNumber))"
}
