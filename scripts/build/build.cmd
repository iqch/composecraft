@echo off
setlocal EnableExtensions DisableDelayedExpansion
if "%COMPOSECRAFT_BUILD_CAPTURE_ACTIVE%"=="1" goto BUILD_COMMANDS

set "COMPOSECRAFT_BUILD_CALLER_DIR=%CD%"
set "COMPOSECRAFT_BUILD_CAPTURE_ACTIVE=1"

where powershell.exe >nul 2>nul
if errorlevel 1 (
    echo ERROR: powershell.exe not found in PATH.
    exit /b 1
)

powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0capture.ps1" -ScriptPath "%~f0" -BuildMode "%~1" -PythonScript "%~2" 2>&1
exit /b %ERRORLEVEL%

:BUILD_COMMANDS

for %%I in ("%~dp0..\..") do set "ROOT=%%~fI"
cd /d "%ROOT%" || exit /b 1

where cargo >nul 2>nul
if errorlevel 1 (
    echo ERROR: cargo.exe missing from PATH. Install Rust with rustup.
    exit /b 1
)

if not exist "%ROOT%\Cargo.toml" (
    echo ERROR: Cargo.toml missing in "%ROOT%".
    exit /b 1
)

if not defined CARGO_BUILD_JOBS set "CARGO_BUILD_JOBS=3"
if not defined CRAFT_COMPOSITOR_HOME set "CRAFT_COMPOSITOR_HOME=%ROOT%\..\craft-compositor"
if /i "%~1"=="core-check" goto CORE_CHECK
if /i "%~1"=="core-test" goto CORE_TEST
if not defined COMPOSECRAFT_PYTHON_HOME set "COMPOSECRAFT_PYTHON_HOME=C:\Python\3.14.6"
if not defined COMPOSECRAFT_ENABLE_PYTHON set "COMPOSECRAFT_ENABLE_PYTHON=1"
if not defined CARGO_TARGET_DIR (
    set "COMPOSECRAFT_BUILD_TARGET=%ROOT%\target"
) else (
    for %%I in ("%CARGO_TARGET_DIR%") do set "COMPOSECRAFT_BUILD_TARGET=%%~fI"
)
set "FEATURE_ARGS="
if "%COMPOSECRAFT_ENABLE_PYTHON%"=="0" (
    set "FEATURE_ARGS=--no-default-features --features gui"
) else (
    if not exist "%COMPOSECRAFT_PYTHON_HOME%\python.exe" (
        echo ERROR: Python not found at "%COMPOSECRAFT_PYTHON_HOME%\python.exe"
        echo Set COMPOSECRAFT_PYTHON_HOME to your installed Python 3.14 path.
        echo Or set COMPOSECRAFT_ENABLE_PYTHON=0 for GUI-only build.
        exit /b 1
    )
    set "PYO3_PYTHON=%COMPOSECRAFT_PYTHON_HOME%\python.exe"
    set "PATH=%COMPOSECRAFT_PYTHON_HOME%;%PATH%"
)

set "COMPOSECRAFT_FORCE_REBUILD=0"
set "MODE=%~1"
if "%MODE%"=="" set "MODE=release"
echo [ComposeCraft] %MODE% ^| workspace "%ROOT%" ^| target "%COMPOSECRAFT_BUILD_TARGET%" ^| jobs=%CARGO_BUILD_JOBS% ^| Python=%COMPOSECRAFT_ENABLE_PYTHON%

if /i "%MODE%"=="release" goto BUILD_RELEASE
if /i "%MODE%"=="rebuild" goto FORCE_REBUILD
if /i "%MODE%"=="debug" goto BUILD_DEBUG
if /i "%MODE%"=="check" goto CHECK
if /i "%MODE%"=="core-check" goto CORE_CHECK
if /i "%MODE%"=="core-test" goto CORE_TEST
if /i "%MODE%"=="test" goto TEST
if /i "%MODE%"=="headless" goto HEADLESS
if /i "%MODE%"=="clean" goto CLEAN
if /i "%MODE%"=="run" goto RUN
if /i "%MODE%"=="demo" goto DEMO
if /i "%MODE%"=="agent" goto AGENT
if /i "%MODE%"=="python" goto PYTHON_RUN

echo Usage: scripts\build\build.cmd [release^|rebuild^|debug^|check^|core-check^|core-test^|test^|headless^|clean^|run^|demo^|agent^|python FILE]
exit /b 2

:FORCE_REBUILD
set "COMPOSECRAFT_FORCE_REBUILD=1"
echo [ComposeCraft] rebuild: refresh local sources without Cargo clean; preserve existing executable.
goto BUILD_RELEASE

:BUILD_RELEASE
call :VERIFY_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
cargo build --manifest-path "%ROOT%\Cargo.toml" --workspace --release --jobs %CARGO_BUILD_JOBS% %FEATURE_ARGS% 2>&1
if errorlevel 1 exit /b 1
call :PREPARE_RUNTIME release
if errorlevel 1 exit /b 1
call :VERIFY_EXECUTABLE release
if errorlevel 1 exit /b 1
call :RECORD_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
echo SUCCESS: "%COMPOSECRAFT_BUILD_TARGET%\release\composecraft.exe"
if exist "%COMPOSECRAFT_BUILD_TARGET%\release\cc.exe" echo [ComposeCraft Composition] "%COMPOSECRAFT_BUILD_TARGET%\release\cc.exe"
call :PUBLISH_GITHUB
if errorlevel 1 (
    echo ERROR: Release build succeeded but publishing to GitHub failed. The executable was preserved.
    exit /b 1
)
exit /b 0

:BUILD_DEBUG
call :VERIFY_SOURCES debug python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
cargo build --manifest-path "%ROOT%\Cargo.toml" --workspace --jobs %CARGO_BUILD_JOBS% %FEATURE_ARGS% 2>&1
if errorlevel 1 exit /b 1
call :PREPARE_RUNTIME debug
if errorlevel 1 exit /b 1
call :VERIFY_EXECUTABLE debug
if errorlevel 1 exit /b 1
call :RECORD_SOURCES debug python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
echo SUCCESS: "%COMPOSECRAFT_BUILD_TARGET%\debug\composecraft.exe"
if exist "%COMPOSECRAFT_BUILD_TARGET%\debug\cc.exe" echo [ComposeCraft Composition] "%COMPOSECRAFT_BUILD_TARGET%\debug\cc.exe"
exit /b 0

:CORE_CHECK
call :VERIFY_COMPOSITION_API
if errorlevel 1 exit /b 1
cargo check --manifest-path "%CRAFT_COMPOSITOR_HOME%\Cargo.toml" --workspace --all-targets --jobs %CARGO_BUILD_JOBS% 2>&1
exit /b %ERRORLEVEL%

:CORE_TEST
call :VERIFY_COMPOSITION_API
if errorlevel 1 exit /b 1
cargo test --manifest-path "%CRAFT_COMPOSITOR_HOME%\Cargo.toml" --workspace --jobs %CARGO_BUILD_JOBS% 2>&1
exit /b %ERRORLEVEL%

:CHECK
call :VERIFY_SOURCES debug check-python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
cargo check --manifest-path "%ROOT%\Cargo.toml" --workspace --all-targets --jobs %CARGO_BUILD_JOBS% %FEATURE_ARGS% 2>&1
if errorlevel 1 exit /b 1
call :RECORD_SOURCES debug check-python-%COMPOSECRAFT_ENABLE_PYTHON%
exit /b %ERRORLEVEL%

:TEST
call :VERIFY_SOURCES debug test-python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
cargo test --manifest-path "%ROOT%\Cargo.toml" --workspace --jobs %CARGO_BUILD_JOBS% %FEATURE_ARGS% 2>&1
if errorlevel 1 exit /b 1
call :RECORD_SOURCES debug test-python-%COMPOSECRAFT_ENABLE_PYTHON%
exit /b %ERRORLEVEL%

:HEADLESS
call :VERIFY_SOURCES release headless
if errorlevel 1 exit /b 1
cargo build --manifest-path "%ROOT%\Cargo.toml" --workspace --release --no-default-features --jobs %CARGO_BUILD_JOBS% 2>&1
if errorlevel 1 exit /b 1
call :RECORD_SOURCES release headless
exit /b %ERRORLEVEL%

:CLEAN
echo WARNING: Explicit clean mode removes build artifacts, including existing executables.
cargo clean --manifest-path "%ROOT%\Cargo.toml" 2>&1
exit /b %ERRORLEVEL%

:RUN
call :VERIFY_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
cargo run --manifest-path "%ROOT%\Cargo.toml" --release -p composecraft --bin composecraft %FEATURE_ARGS% -- gui 2>&1
if errorlevel 1 exit /b 1
call :RECORD_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
exit /b %ERRORLEVEL%

:DEMO
call :VERIFY_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
cargo run --manifest-path "%ROOT%\Cargo.toml" --release -p composecraft --bin composecraft-cli %FEATURE_ARGS% -- demo 2>&1
if errorlevel 1 exit /b 1
call :RECORD_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
exit /b %ERRORLEVEL%

:AGENT
call :VERIFY_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
cargo run --manifest-path "%ROOT%\Cargo.toml" --release -p composecraft --bin composecraft-cli %FEATURE_ARGS% -- agent 2>&1
if errorlevel 1 exit /b 1
call :RECORD_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
exit /b %ERRORLEVEL%

:PYTHON_RUN
if "%COMPOSECRAFT_ENABLE_PYTHON%"=="0" (
    echo ERROR: Python disabled by COMPOSECRAFT_ENABLE_PYTHON=0
    exit /b 1
)
if "%~2"=="" (
    echo ERROR: supply Python script path as second argument
    exit /b 2
)
call :VERIFY_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
if errorlevel 1 exit /b 1
cargo run --manifest-path "%ROOT%\Cargo.toml" --release -p composecraft --bin composecraft-cli %FEATURE_ARGS% -- python "%~2" 2>&1
if errorlevel 1 exit /b 1
call :RECORD_SOURCES release python-%COMPOSECRAFT_ENABLE_PYTHON%
exit /b %ERRORLEVEL%

:PUBLISH_GITHUB
if "%COMPOSECRAFT_AUTO_PUBLISH%"=="0" (
    echo [ComposeCraft GitHub] Publication disabled by COMPOSECRAFT_AUTO_PUBLISH=0.
    exit /b 0
)
where git.exe >nul 2>nul
if errorlevel 1 (
    echo ERROR: git.exe is not available. Release build succeeded but cannot be published.
    exit /b 1
)
set "CC_GIT_ROOT="
for /f "delims=" %%R in ('git rev-parse --show-toplevel 2^>nul') do set "CC_GIT_ROOT=%%R"
if not defined CC_GIT_ROOT (
    echo ERROR: ComposeCraft workspace is not a Git repository.
    exit /b 1
)
for %%R in ("%CC_GIT_ROOT%") do set "CC_GIT_ROOT=%%~fR"
if /i not "%CC_GIT_ROOT%"=="%ROOT%" (
    echo ERROR: Git root does not match ComposeCraft workspace.
    exit /b 1
)
set "CC_GIT_BRANCH="
for /f "delims=" %%B in ('git branch --show-current 2^>nul') do set "CC_GIT_BRANCH=%%B"
if /i not "%CC_GIT_BRANCH%"=="main" (
    echo ERROR: GitHub publication requires local branch main.
    exit /b 1
)
set "CC_GIT_REMOTE="
for /f "delims=" %%U in ('git remote get-url --push origin 2^>nul') do set "CC_GIT_REMOTE=%%U"
set "CC_GIT_REMOTE_VALID="
if /i "%CC_GIT_REMOTE%"=="https://github.com/iqch/composecraft" set "CC_GIT_REMOTE_VALID=1"
if /i "%CC_GIT_REMOTE%"=="https://github.com/iqch/composecraft.git" set "CC_GIT_REMOTE_VALID=1"
if /i "%CC_GIT_REMOTE%"=="git@github.com:iqch/composecraft" set "CC_GIT_REMOTE_VALID=1"
if /i "%CC_GIT_REMOTE%"=="git@github.com:iqch/composecraft.git" set "CC_GIT_REMOTE_VALID=1"
if /i "%CC_GIT_REMOTE%"=="ssh://git@github.com/iqch/composecraft" set "CC_GIT_REMOTE_VALID=1"
if /i "%CC_GIT_REMOTE%"=="ssh://git@github.com/iqch/composecraft.git" set "CC_GIT_REMOTE_VALID=1"
if not defined CC_GIT_REMOTE_VALID (
    echo ERROR: origin push URL does not match iqch/composecraft on GitHub.
    echo [ComposeCraft GitHub] Actual remote: %CC_GIT_REMOTE%
    exit /b 1
)
for %%M in (MERGE_HEAD CHERRY_PICK_HEAD REVERT_HEAD REBASE_HEAD rebase-merge rebase-apply sequencer) do (
    for /f "delims=" %%P in ('git rev-parse --git-path %%M 2^>nul') do (
        if exist "%%P" (
            echo ERROR: Git operation %%M is in progress; publication cancelled.
            exit /b 1
        )
    )
)
git diff --cached --quiet --exit-code
if errorlevel 1 (
    echo ERROR: Git index already has staged changes. Review them before automatic publication.
    exit /b 1
)
echo [ComposeCraft GitHub] Checking origin/main before publishing...
git fetch --no-tags origin main
if errorlevel 1 (
    echo ERROR: Cannot fetch origin/main; publication cancelled.
    exit /b 1
)
git merge-base --is-ancestor FETCH_HEAD HEAD
if errorlevel 1 (
    echo ERROR: Local main is behind or diverged from origin/main; no merge or force push will be performed.
    exit /b 1
)
echo [ComposeCraft GitHub] Staging project sources...
git add -A -- .
if errorlevel 1 exit /b 1
git add -f -- scripts/build/build.cmd scripts/build/capture.ps1 scripts/build/source-guard.ps1
if errorlevel 1 exit /b 1
if exist "scripts\build\.gitattributes" (
    git add -f -- scripts/build/.gitattributes
    if errorlevel 1 exit /b 1
)
for /f "delims=" %%F in ('git diff --cached --name-only --diff-filter=ACMRTUXB') do (
    call :CHECK_PUBLIC_FILE "%%F"
    if errorlevel 1 (
        echo ERROR: Automatic publication blocked by an unsafe staged filename.
        echo [ComposeCraft GitHub] No commit or push was performed. Inspect the index with git diff --cached --name-only.
        exit /b 1
    )
)
git diff --cached --quiet --exit-code
if errorlevel 1 (
    git commit -m "ComposeCraft: successful release build"
    if errorlevel 1 (
        echo ERROR: Git commit failed; release build succeeded but was not published.
        exit /b 1
    )
) else (
    echo [ComposeCraft GitHub] No source changes to commit.
)
echo [ComposeCraft GitHub] Pushing main to origin...
git push origin HEAD:refs/heads/main
if errorlevel 1 (
    echo ERROR: Git push failed. Local commit is preserved; no force push was attempted.
    exit /b 1
)
git log -1 --format="[ComposeCraft GitHub] Published %%h %%s"
if errorlevel 1 exit /b 1
exit /b 0

:CHECK_PUBLIC_FILE
for %%F in ("%~1") do set "CC_PUBLIC_NAME=%%~nxF"
if /i "%CC_PUBLIC_NAME%"==".env" exit /b 1
if /i "%CC_PUBLIC_NAME:~0,5%"==".env." exit /b 1
if /i "%CC_PUBLIC_NAME%"=="settings.json" exit /b 1
if /i "%CC_PUBLIC_NAME%"=="credentials.json" exit /b 1
if /i "%CC_PUBLIC_NAME%"=="secrets.json" exit /b 1
if /i "%CC_PUBLIC_NAME%"=="id_rsa" exit /b 1
if /i "%CC_PUBLIC_NAME:~-4%"==".pem" exit /b 1
if /i "%CC_PUBLIC_NAME:~-4%"==".key" exit /b 1
if /i "%CC_PUBLIC_NAME:~-4%"==".p12" exit /b 1
if /i "%CC_PUBLIC_NAME:~-4%"==".pfx" exit /b 1
if /i "%CC_PUBLIC_NAME:~-4%"==".log" exit /b 1
if /i "%CC_PUBLIC_NAME:~-4%"==".zip" exit /b 1
if /i "%CC_PUBLIC_NAME:~-5%"==".kdbx" exit /b 1
exit /b 0

:VERIFY_COMPOSITION_API
if not exist "%CRAFT_COMPOSITOR_HOME%\Cargo.toml" (
    echo ERROR: independent compositor workspace not found at "%CRAFT_COMPOSITOR_HOME%".
    echo Set CRAFT_COMPOSITOR_HOME to the local engine checkout for core-check and core-test.
    exit /b 1
)
exit /b 0

:UPDATE_CORE
if "%COMPOSECRAFT_UPDATE_CORE%"=="0" (
    echo [Craft Compositor] Automatic Git update disabled by COMPOSECRAFT_UPDATE_CORE=0.
    exit /b 0
)
echo [Craft libraries] Updating craft-compositor and craft-nurbs from main...
if not exist "%ROOT%\Cargo.lock" (
    cargo generate-lockfile --manifest-path "%ROOT%\Cargo.toml" 2>&1
) else (
    cargo update --manifest-path "%ROOT%\Cargo.toml" -p composition-core -p craft-nurbs 2>&1
)
if errorlevel 1 (
    echo ERROR: Craft Git dependency update failed. Build stopped.
    exit /b 1
)
echo [Craft libraries] Git dependency resolution complete.
exit /b 0

:VERIFY_SOURCES
call :UPDATE_CORE
if errorlevel 1 exit /b 1
set "COMPOSECRAFT_SOURCE_GUARD_ACTION=verify"
if "%COMPOSECRAFT_FORCE_REBUILD%"=="1" set "COMPOSECRAFT_SOURCE_GUARD_ACTION=force"
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0source-guard.ps1" -WorkspaceRoot "%ROOT%" -TargetRoot "%COMPOSECRAFT_BUILD_TARGET%" -BuildProfile "%~1" -Action "%COMPOSECRAFT_SOURCE_GUARD_ACTION%" -Variant "%~2" 2>&1
exit /b %ERRORLEVEL%

:RECORD_SOURCES
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0source-guard.ps1" -WorkspaceRoot "%ROOT%" -TargetRoot "%COMPOSECRAFT_BUILD_TARGET%" -BuildProfile "%~1" -Action record -Variant "%~2" 2>&1
exit /b %ERRORLEVEL%

:VERIFY_EXECUTABLE
if not exist "%COMPOSECRAFT_BUILD_TARGET%\%~1\composecraft.exe" (
    echo ERROR: Cargo reported success but executable is missing at "%COMPOSECRAFT_BUILD_TARGET%\%~1\composecraft.exe".
    exit /b 1
)
for %%I in ("%COMPOSECRAFT_BUILD_TARGET%\%~1\composecraft.exe") do echo [ComposeCraft output] %%~fI ^| size=%%~zI bytes ^| modified=%%~tI
if not exist "%COMPOSECRAFT_BUILD_TARGET%\%~1\craft-compositor_cli.exe" (
    echo ERROR: Cargo reported success but renderer executable is missing at "%COMPOSECRAFT_BUILD_TARGET%\%~1\craft-compositor_cli.exe".
    exit /b 1
)
for %%I in ("%COMPOSECRAFT_BUILD_TARGET%\%~1\craft-compositor_cli.exe") do echo [ComposeCraft renderer] %%~fI ^| size=%%~zI bytes ^| modified=%%~tI
exit /b 0

:PREPARE_RUNTIME
if "%COMPOSECRAFT_ENABLE_PYTHON%"=="0" exit /b 0
set "DEST=%COMPOSECRAFT_BUILD_TARGET%\%~1"
if not exist "%COMPOSECRAFT_PYTHON_HOME%\python314.dll" (
    echo ERROR: python314.dll missing from %COMPOSECRAFT_PYTHON_HOME%
    exit /b 1
)
copy /Y "%COMPOSECRAFT_PYTHON_HOME%\python314.dll" "%DEST%\python314.dll" 2>&1
if errorlevel 1 (
    echo ERROR: Could not copy python314.dll to runtime directory.
    exit /b 1
)
>"%DEST%\python314._pth" echo %COMPOSECRAFT_PYTHON_HOME%
>>"%DEST%\python314._pth" echo %COMPOSECRAFT_PYTHON_HOME%\Lib
>>"%DEST%\python314._pth" echo %COMPOSECRAFT_PYTHON_HOME%\DLLs
>>"%DEST%\python314._pth" echo %COMPOSECRAFT_PYTHON_HOME%\Lib\site-packages
>>"%DEST%\python314._pth" echo .
>>"%DEST%\python314._pth" echo import site
if not exist "%DEST%\scripts\python" mkdir "%DEST%\scripts\python"
xcopy /E /I /Y "%ROOT%\scripts\python\*.py" "%DEST%\scripts\python\" 2>&1
if errorlevel 1 (
    echo ERROR: Could not copy Python support scripts to runtime directory.
    exit /b 1
)
exit /b 0
