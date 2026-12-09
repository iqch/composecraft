param(
	[Parameter(Mandatory = $true)][string]$WorkspaceRoot,
	[Parameter(Mandatory = $true)][string]$TargetRoot,
	[Parameter(Mandatory = $true)][ValidateSet('release', 'debug')][string]$BuildProfile,
	[Parameter(Mandatory = $true)][ValidateSet('verify', 'force', 'record')][string]$Action,
	[string]$Variant = 'default'
)

$ErrorActionPreference = 'Stop'

function Get-Sha256 {
	param([byte[]]$Bytes)
	$hasher = [System.Security.Cryptography.SHA256]::Create()
	try {
		return [System.BitConverter]::ToString($hasher.ComputeHash($Bytes)).Replace('-', '').ToLowerInvariant()
	} finally {
		$hasher.Dispose()
	}
}

function Get-FileSha256 {
	param([string]$Path)
	$stream = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
	$hasher = [System.Security.Cryptography.SHA256]::Create()
	try {
		return [System.BitConverter]::ToString($hasher.ComputeHash($stream)).Replace('-', '').ToLowerInvariant()
	} finally {
		$stream.Dispose()
		$hasher.Dispose()
	}
}

function Get-SourceManifest {
	param([string]$Root)
	$files = New-Object 'System.Collections.Generic.List[System.IO.FileInfo]'
	foreach ($folder in @('apps', 'crates', 'scripts', '.cargo', 'assets', 'shaders')) {
		$folderPath = Join-Path $Root $folder
		if (Test-Path -LiteralPath $folderPath -PathType Container) {
			foreach ($file in (Get-ChildItem -LiteralPath $folderPath -File -Recurse -Force)) {
				$relative = $file.FullName.Substring($Root.Length).TrimStart([char[]]@('\', '/')).Replace('\', '/')
				# A captured log is build output, never a Cargo source input.
				# It can be exclusively opened by capture.ps1 during this scan.
				if ($relative -match '^scripts/build/logs/') { continue }
				if ($relative -notmatch '^crates/(compositor-core|composecraft-core|composecraft-render)/' -and $file.FullName -notmatch '[\\/](target|\.git|node_modules|__pycache__|\.venv)[\\/]') {
					$files.Add($file)
				}
			}
		}
	}
	foreach ($name in @('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'rust-toolchain', 'build.rs')) {
		$filePath = Join-Path $Root $name
		if (Test-Path -LiteralPath $filePath -PathType Leaf) {
			$files.Add((Get-Item -LiteralPath $filePath))
		}
	}
	$rows = New-Object 'System.Collections.Generic.List[string]'
	foreach ($file in ($files | Sort-Object -Property FullName -Unique)) {
		$relativePath = $file.FullName.Substring($Root.Length).TrimStart([char[]]@('\', '/')).Replace('\', '/')
		$rows.Add($relativePath + "`t" + (Get-FileSha256 -Path $file.FullName))
	}
	$signature = Get-Sha256 -Bytes ([System.Text.Encoding]::UTF8.GetBytes(($rows -join "`n")))
	return @{ Signature = $signature; Rows = $rows }
}

try {
	$root = [System.IO.Path]::GetFullPath($WorkspaceRoot).TrimEnd([char[]]@('\', '/'))
	$target = [System.IO.Path]::GetFullPath($TargetRoot)
	if (-not (Test-Path -LiteralPath (Join-Path $root 'Cargo.toml') -PathType Leaf)) {
		throw ('No Cargo.toml in workspace: ' + $root)
	}
	$stateDirectory = Join-Path $target '.composecraft-build-state'
	$variantName = $Variant -replace '[^A-Za-z0-9_-]', '_'
	$manifestPath = Join-Path $stateDirectory ($BuildProfile + '-' + $variantName + '.txt')
	$observedPath = Join-Path $stateDirectory ($BuildProfile + '-' + $variantName + '.observed.txt')
	$manifest = Get-SourceManifest -Root $root
	Write-Host ('[ComposeCraft source] Workspace: ' + $root)
	Write-Host ('[ComposeCraft source] Target:    ' + $target)
	Write-Host ('[ComposeCraft source] SHA-256:   ' + $manifest.Signature + ' (' + $manifest.Rows.Count + ' files)')
	if (Test-Path -LiteralPath (Join-Path $root '.git')) {
		$git = Get-Command git.exe -ErrorAction SilentlyContinue
		if ($null -ne $git) {
			try {
				$branch = & git.exe -C $root rev-parse --abbrev-ref HEAD 2>$null
				$commit = & git.exe -C $root rev-parse --short HEAD 2>$null
				if ($LASTEXITCODE -eq 0) {
					Write-Host ('[ComposeCraft source] Git:       ' + ($branch -join '') + ' @ ' + ($commit -join ''))
				}
			} catch {
				Write-Host '[ComposeCraft source] Git metadata unavailable.'
			}
		}
	}
	if ($Action -eq 'record') {
		[System.IO.Directory]::CreateDirectory($stateDirectory) | Out-Null
		$contents = New-Object 'System.Collections.Generic.List[string]'
		$contents.Add('sha256=' + $manifest.Signature)
		foreach ($row in $manifest.Rows) { $contents.Add($row) }
		[System.IO.File]::WriteAllLines($manifestPath, $contents.ToArray(), (New-Object System.Text.UTF8Encoding($false)))
		[System.IO.File]::WriteAllLines($observedPath, $contents.ToArray(), (New-Object System.Text.UTF8Encoding($false)))
		Write-Host ('[ComposeCraft source] Successful ' + $BuildProfile + ' build recorded: ' + $manifestPath)
		exit 0
	}
	$knownLines = if (Test-Path -LiteralPath $manifestPath) { @(Get-Content -LiteralPath $manifestPath -Encoding UTF8) } else { @() }
	if ($Action -eq 'verify' -and $knownLines.Count -gt 0 -and $knownLines[0] -eq ('sha256=' + $manifest.Signature)) {
		Write-Host ('[ComposeCraft source] Sources match last successful ' + $BuildProfile + ' build; Cargo will check its artifacts.')
		exit 0
	}
	if ($Action -eq 'force') {
		Write-Host '[ComposeCraft source] Forced refresh of local workspace crates.'
	} elseif ($knownLines.Count -eq 0) {
		Write-Host '[ComposeCraft source] No verified build fingerprint; verifying Cargo inputs.'
	} else {
		Write-Host '[ComposeCraft source] Source content changed since last successful build; verifying Cargo inputs.'
		$oldEntries = @{}
		foreach ($line in ($knownLines | Select-Object -Skip 1)) {
			$parts = $line -split "`t", 2
			if ($parts.Count -eq 2) { $oldEntries[$parts[0]] = $parts[1] }
		}
		$changes = 0
		foreach ($line in $manifest.Rows) {
			$parts = $line -split "`t", 2
			if (-not $oldEntries.ContainsKey($parts[0]) -or $oldEntries[$parts[0]] -ne $parts[1]) {
				if ($changes -lt 12) { Write-Host ('[ComposeCraft source] Changed: ' + $parts[0]) }
				$changes += 1
			}
			$oldEntries.Remove($parts[0])
		}
		foreach ($removedPath in ($oldEntries.Keys | Sort-Object)) {
			if ($changes -lt 12) { Write-Host ('[ComposeCraft source] Removed: ' + $removedPath) }
			$changes += 1
		}
		if ($changes -gt 12) { Write-Host ('[ComposeCraft source] More changed paths: ' + ($changes - 12)) }
	}
	if ($Action -eq 'verify') {
		# Cargo fingerprints use modification times.  ZIP extraction may preserve
		# an old timestamp even though the file's content has changed.
		# Compare content hashes and advance timestamps only for changed paths.
		# Keep a separate observed manifest so a failed build does not repeatedly
		# touch the same files and trigger another full recompile.
		$observedLines = if (Test-Path -LiteralPath $observedPath -PathType Leaf) { @(Get-Content -LiteralPath $observedPath -Encoding UTF8) } else { @() }
		$referenceLines = if ($observedLines.Count -gt 0 -and $observedLines[0].StartsWith('sha256=')) { $observedLines } else { $knownLines }
		$referenceHashes = @{}
		foreach ($line in ($referenceLines | Select-Object -Skip 1)) {
			$parts = $line -split "`t", 2
			if ($parts.Count -eq 2) { $referenceHashes[$parts[0]] = $parts[1] }
		}
		$changedFiles = 0
		foreach ($line in $manifest.Rows) {
			$parts = $line -split "`t", 2
			if ($parts.Count -ne 2) { continue }
			$relativePath = $parts[0]
			if (-not $referenceHashes.ContainsKey($relativePath) -or $referenceHashes[$relativePath] -ne $parts[1]) {
				$absolutePath = Join-Path $root $relativePath
				[System.IO.File]::SetLastWriteTimeUtc($absolutePath, [System.DateTime]::UtcNow)
				$changedFiles += 1
			}
			$referenceHashes.Remove($relativePath) | Out-Null
		}
		if ($referenceHashes.Count -gt 0) {
			# A removed source cannot be touched; invalidate workspace metadata.
			[System.IO.File]::SetLastWriteTimeUtc((Join-Path $root 'Cargo.toml'), [System.DateTime]::UtcNow)
			Write-Host ('[ComposeCraft source] Removed files: ' + $referenceHashes.Count + '; workspace manifest timestamp refreshed.')
		}
		[System.IO.Directory]::CreateDirectory($stateDirectory) | Out-Null
		$observedContents = New-Object 'System.Collections.Generic.List[string]'
		$observedContents.Add('sha256=' + $manifest.Signature)
		foreach ($row in $manifest.Rows) { $observedContents.Add($row) }
		[System.IO.File]::WriteAllLines($observedPath, $observedContents.ToArray(), (New-Object System.Text.UTF8Encoding($false)))
		Write-Host ('[ComposeCraft source] Changed-source timestamps refreshed: ' + $changedFiles + '; Cargo clean: NO.')
		exit 0
	}
	$refreshed = 0
	foreach ($row in $manifest.Rows) {
		$relativePath = ($row -split "`t", 2)[0]
		if ($relativePath -notmatch '^(apps|crates)/.*\.(rs|toml|wgsl|glsl|h|hpp|c|cc|cpp)$' -and $relativePath -notmatch '^(Cargo\.toml|build\.rs)$') { continue }
		$absolutePath = Join-Path $root $relativePath
		[System.IO.File]::SetLastWriteTimeUtc($absolutePath, [System.DateTime]::UtcNow)
		$refreshed += 1
	}
	Write-Host ('[ComposeCraft source] Forced workspace refresh: ' + $refreshed + ' inputs; Cargo clean: NO; no pre-build deletion of executables.')
	exit 0
} catch {
	[Console]::Out.WriteLine('ERROR: ComposeCraft source verification failed: ' + $_.Exception.Message)
	exit 1
}
