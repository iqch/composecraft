param(
	[Parameter(Mandatory = $true)][string]$ScriptPath,
	[string]$BuildMode,
	[string]$PythonScript
)

$ErrorActionPreference = 'Stop'

function Quote-WindowsArgument {
	param([string]$Value)

	$result = '"'
	$backslashes = 0
	foreach ($character in $Value.ToCharArray()) {
		if ($character -eq '\') {
			$backslashes += 1
			continue
		}
		if ($character -eq '"') {
			$result += ('\' * ($backslashes * 2 + 1)) + '"'
			$backslashes = 0
			continue
		}
		$result += ('\' * $backslashes) + $character
		$backslashes = 0
	}
	$result += ('\' * ($backslashes * 2)) + '"'
	return $result
}

$callerDirectory = $env:COMPOSECRAFT_BUILD_CALLER_DIR
if ([string]::IsNullOrWhiteSpace($callerDirectory)) {
	$callerDirectory = (Get-Location).Path
}

$effectiveMode = if ([string]::IsNullOrWhiteSpace($BuildMode)) { 'release' } else { $BuildMode }
$safeMode = $effectiveMode -replace '[^A-Za-z0-9_-]', '_'
$timestamp = Get-Date -Format 'yyyyMMdd_HHmmss'
$logDirectory = Join-Path (Split-Path -Parent $ScriptPath) 'logs'
[void][System.IO.Directory]::CreateDirectory($logDirectory)
$logPath = Join-Path $logDirectory "composecraft-build-$timestamp-$safeMode-$PID.log"
$command = 'call ' + (Quote-WindowsArgument $ScriptPath) + ' ' + (Quote-WindowsArgument $BuildMode) + ' ' + (Quote-WindowsArgument $PythonScript)
$startInfo = New-Object System.Diagnostics.ProcessStartInfo
$startInfo.FileName = $env:ComSpec
if ([string]::IsNullOrWhiteSpace($startInfo.FileName)) {
	$startInfo.FileName = 'cmd.exe'
}
$startInfo.Arguments = '/D /S /C "' + $command + '"'
$startInfo.WorkingDirectory = $callerDirectory
$startInfo.UseShellExecute = $false
$startInfo.RedirectStandardOutput = $true
$startInfo.RedirectStandardError = $true
$startInfo.CreateNoWindow = $true
$startInfo.StandardOutputEncoding = [System.Text.Encoding]::UTF8
$startInfo.StandardErrorEncoding = [System.Text.Encoding]::UTF8
$encoding = New-Object System.Text.UTF8Encoding($false)
$writer = New-Object System.IO.StreamWriter($logPath, $false, $encoding)
$writer.AutoFlush = $true
$process = New-Object System.Diagnostics.Process
$process.StartInfo = $startInfo
$exitCode = 1

try {
	$writer.WriteLine('ComposeCraft build log')
	$writer.WriteLine('Started: ' + (Get-Date -Format 'o'))
	$writer.WriteLine('Launch directory: ' + $callerDirectory)
	$writer.WriteLine('Project root: ' + [System.IO.Path]::GetFullPath((Join-Path (Split-Path -Parent $ScriptPath) '..\..')))
	$writer.WriteLine('Mode: ' + $effectiveMode)
	$writer.WriteLine('Command: ' + $command)
	$writer.WriteLine('CARGO_BUILD_JOBS: ' + $env:CARGO_BUILD_JOBS)
	$writer.WriteLine('COMPOSECRAFT_ENABLE_PYTHON: ' + $env:COMPOSECRAFT_ENABLE_PYTHON)
	$writer.WriteLine('COMPOSECRAFT_PYTHON_HOME: ' + $env:COMPOSECRAFT_PYTHON_HOME)
	$writer.WriteLine('--- output ---')

	if (-not $process.Start()) {
		throw 'Could not start build process.'
	}

	$stdoutTask = $process.StandardOutput.ReadLineAsync()
	$stderrTask = $process.StandardError.ReadLineAsync()

	while ($null -ne $stdoutTask -or $null -ne $stderrTask) {
		$activeTasks = New-Object 'System.Collections.Generic.List[System.Threading.Tasks.Task]'
		if ($null -ne $stdoutTask) {
			[void]$activeTasks.Add($stdoutTask)
		}
		if ($null -ne $stderrTask) {
			[void]$activeTasks.Add($stderrTask)
		}
		[void][System.Threading.Tasks.Task]::WaitAny($activeTasks.ToArray())

		if ($null -ne $stdoutTask -and $stdoutTask.IsCompleted) {
			$line = $stdoutTask.Result
			if ($null -eq $line) {
				$stdoutTask = $null
			} else {
				[Console]::Out.WriteLine($line)
				$writer.WriteLine($line)
				$stdoutTask = $process.StandardOutput.ReadLineAsync()
			}
		}

		if ($null -ne $stderrTask -and $stderrTask.IsCompleted) {
			$line = $stderrTask.Result
			if ($null -eq $line) {
				$stderrTask = $null
			} else {
				[Console]::Error.WriteLine($line)
				$writer.WriteLine($line)
				$stderrTask = $process.StandardError.ReadLineAsync()
			}
		}
	}

	$process.WaitForExit()
	$exitCode = $process.ExitCode
	$writer.WriteLine('--- result ---')
	$writer.WriteLine('Finished: ' + (Get-Date -Format 'o'))
	$writer.WriteLine('Exit code: ' + $exitCode)
} catch {
	$message = 'Build logging failed: ' + $_.Exception.Message
	[Console]::Error.WriteLine($message)
	$writer.WriteLine($message)
	$exitCode = 1
} finally {
	$process.Dispose()
	$writer.Dispose()
}

if ($exitCode -ne 0) {
	[Console]::Error.WriteLine('BUILD FAILED. Diagnostic log: ' + $logPath)
	exit $exitCode
}

if ($env:COMPOSECRAFT_KEEP_BUILD_LOG -eq '1') {
	[Console]::Out.WriteLine('Build log retained: ' + $logPath)
} else {
	try {
		Remove-Item -LiteralPath $logPath -Force -ErrorAction Stop
	} catch {
		[Console]::Error.WriteLine('Could not delete successful build log: ' + $logPath)
	}
}

exit 0
