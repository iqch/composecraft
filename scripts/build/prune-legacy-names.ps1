param([string]$WorkspaceRoot = (Join-Path $PSScriptRoot "..\.."))
$ErrorActionPreference = "Stop"
$root = [System.IO.Path]::GetFullPath($WorkspaceRoot)
$legacy = @("apps/natron-rust", "crates/natron-automation", "crates/natron-composition", "crates/natron-ofx")
$expected = @{
    "apps/natron-rust/Cargo.toml" = "B5532A66E2883F7EE15561AADF19F5D9A12E70460905039FC9D712DB2DE56CAB"
    "apps/natron-rust/build.rs" = "51444627E2A55B71C761FDF2ABB65B65CC5C30AE1E147A6F35B298CA20CD91A1"
    "apps/natron-rust/src/bin/natron-cli.rs" = "D3DE34A839C0F69EA3E117CDFB1DDE3715DC41688794E05B075B07FA46954C74"
    "apps/natron-rust/src/bin/nr.rs" = "FD2E30EA8CC664CFAA075FD6718D0035AAFA84F987CD48DB058A1DD4D9106B38"
    "apps/natron-rust/src/composition.rs" = "43D6D9CAE9D603D197B475B36C6A9608F808B626A2EC18B69A01B06593C591C5"
    "apps/natron-rust/src/console_ansi.rs" = "1F7D185A462E3D0A8DE659632460965AE76AFB4035C852CE6DF3C60DE136C52D"
    "apps/natron-rust/src/diagnostics.rs" = "E96C1FD0A6660B4C04A480E24DBA159E8742129F4B3648E383E3718E8B78E6BE"
    "apps/natron-rust/src/fx_session.rs" = "8F46D9B932BB53BBBEC4E262E542E9982B5B1D5F28893F9C35928BA886D2335F"
    "apps/natron-rust/src/graph_layout.rs" = "C0E8D8064B17D77B86276CBB132F6BC0EE6344C671F655A911C89621B20CA97C"
    "apps/natron-rust/src/gui.rs" = "4C54557C794E12F6AFC20C4121212320D4D049DC87CB518D831897D1BB028EE1"
    "apps/natron-rust/src/gui_document.rs" = "D0F4AA7F0BEF606360377CCD995774AF0093E6AE8C67FD91C1DB50682C67CC25"
    "apps/natron-rust/src/icon_assets.rs" = "0F173E5A3D55BC8FC4174A2403592752975F537A990E95E5F18BADA70B3560E7"
    "apps/natron-rust/src/lib.rs" = "AB6C4308DC662B58EE8F6EF2F3ED17174E57F1217DBDF76339D7838660436CF1"
    "apps/natron-rust/src/main.rs" = "FD2E30EA8CC664CFAA075FD6718D0035AAFA84F987CD48DB058A1DD4D9106B38"
    "apps/natron-rust/src/node_catalog.rs" = "9E566D0D3FA99E5EBD9F0863AD06AEF7EB7BCE32BD197D04F8DEDD6952CC1763"
    "apps/natron-rust/src/ofx_browser.rs" = "B0F6C72741BC14EF78C8036A284BC863C89FBB5F8F4CB97C86E55CF7A239EB05"
    "apps/natron-rust/src/ofx_layout.rs" = "EA7B3329CB5C0C85B19EEE1BA90134C20F7337642DCB4508B4740DCC8447A5DF"
    "apps/natron-rust/src/python.rs" = "62406863C03536E6CF394D54CAA242216A312236AB0FD16A9B80781D628C3428"
    "apps/natron-rust/src/recent_projects.rs" = "0CEC50C002A7C14F235989412FE0F0F5E72FCE42258A9764096DA0121300B630"
    "apps/natron-rust/src/timeline_channel.rs" = "426DB956BA12DB890EE445757210E92312CC3E973CB674F2BA8A4DBE05C29467"
    "crates/natron-automation/Cargo.toml" = "8845851D1C6533456670DC2FB0FDCFE4F73BE46989E484048FD808D665865ACA"
    "crates/natron-automation/src/assets.rs" = "43E452A73CD9E607B273835C35FE95BAC41EC84942C98F4921C39749E8FEF100"
    "crates/natron-automation/src/io_pipeline.rs" = "288AD5FEC7ECC1E656A5E0210DD37E59B2B976767AC9AAD23EBAAF45092272DD"
    "crates/natron-automation/src/lib.rs" = "EC7615305277B561B9145219D2DFD8179618302DE8E80D058A838155F1A6D37D"
    "crates/natron-automation/src/presets.rs" = "60D3E956F488DF3451FEDE8B44402A30F83AD4894627D12114EABFAB99B91747"
    "crates/natron-automation/src/remoting.rs" = "2192B075AD6291FCE6EE299D2865329A2E6F89A52444221FA013CA7948272A8C"
    "crates/natron-composition/Cargo.toml" = "5559CC5319CFDDFFBDAC20051706886F73641E916BA7378AD480C28B9ECA845A"
    "crates/natron-composition/src/lib.rs" = "E7E96F64BE4DF8B99A4DDE440882B2B18E4399AE4900281950B6584E6220AB3E"
    "crates/natron-ofx/Cargo.toml" = "FB995F7707E45B3253DBCF97D0C3DE2885AF472D0DEBD11260DFF307B0BB397C"
    "crates/natron-ofx/build.rs" = "55165261DD7482F09570858F8C8D7DFAB8094CAA0E123A60D6A05E27F45348C6"
    "crates/natron-ofx/native/fixture.c" = "1716E83316499446BB516888E142CF36FD82BDF6E950500BD42814EC7159AD4B"
    "crates/natron-ofx/native/host.c" = "3AFB872940A8163EEFA3A858F80C0E966F50C802307AC9EC3520816FF42AA1F6"
    "crates/natron-ofx/native/host_internal.h" = "0144518C85BF30A406C8F2F2815330AD3D0E1980480112C99568CCC84AC89F7B"
    "crates/natron-ofx/native/include/ofxCore.h" = "F1A2D45D9FA4E60C87C1FF0D054C1F9C0A2CC67EA008D5449E1145EDDAD89DEF"
    "crates/natron-ofx/native/include/ofxImageEffect.h" = "675483C4075FA673411849070ECFC6099E6212D80873765B6677814CF5A04859"
    "crates/natron-ofx/native/include/ofxInteract.h" = "974F185DA947D0D4E89C29E55D77D9EBFB391AE488CC607877A3CB3710F497C8"
    "crates/natron-ofx/native/include/ofxMemory.h" = "8E3B4C78219B6B2D105FC2A1E631F2A40B37364D4C62162915FE2F3671A51AFA"
    "crates/natron-ofx/native/include/ofxMessage.h" = "105F89290ACCD4F5BD4F1868A0CA811AF17E5165F2673DC4FB49814AA62F604B"
    "crates/natron-ofx/native/include/ofxMultiThread.h" = "83634FC9D2AB8532F96AA31C6943F7F87C3D7224C21FADDF0F5180C05019A0EF"
    "crates/natron-ofx/native/include/ofxParam.h" = "E0C6ECA3C289BE481939EEAFDB3A12EC88CE4E4EB2A6B37B99BDAA1F9A04D4F8"
    "crates/natron-ofx/native/include/ofxProgress.h" = "D72CC0EF45E7C839603579F8A6B1C28AF9F0E5AEF49D58A9E34BB1AF27342E1B"
    "crates/natron-ofx/native/include/ofxProperty.h" = "A4820045BE0DF1DCB2CE1B0F8E558503F211E85F4840D22B53781BD945737F28"
    "crates/natron-ofx/native/include/ofxTimeLine.h" = "09E02A80595BF70DD717DA5F1C88DEF43ABFDEA3E54D69CDFFD277754D7D6668"
    "crates/natron-ofx/native/parameters.c" = "9D3F1FC3F39AA2F799BC93ED0F63A96B77644851CFFB7AB0CC4632E6F3797CF4"
    "crates/natron-ofx/native/properties.c" = "9BD9847CE4D2EFCD2EDC0D1A88A682041EF561C1040D5928BAAF06506B918041"
    "crates/natron-ofx/native/suites.c" = "F61302F4BE9F1012697ABA68EBFEE41B925F368FF1D6BCF97E2808070BCFB996"
    "crates/natron-ofx/src/host.rs" = "F29CA5558F2A0EB2A2786F3B95769879C84A4585BB30A3B9ACC2C4E4FD4E560D"
    "crates/natron-ofx/src/lib.rs" = "3A3182F0D4AB9E355B43565FDBC82975340CA81917D361549E72512AEE4C1019"
}
$present = @{}
foreach ($relativeDirectory in $legacy) {
    $directory = Join-Path $root ($relativeDirectory.Replace("/", [System.IO.Path]::DirectorySeparatorChar))
    if (-not (Test-Path -LiteralPath $directory -PathType Container)) { continue }
    foreach ($file in (Get-ChildItem -LiteralPath $directory -Recurse -File -Force)) {
        $relative = $file.FullName.Substring($root.Length).TrimStart([char[]]@(92,47)).Replace("\", "/")
        if (-not $expected.ContainsKey($relative)) { throw "Unknown local file in legacy directory: $relative. Nothing was removed." }
        $actual = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash
        if ($actual -ne $expected[$relative]) { throw "Modified local legacy source: $relative. Nothing was removed." }
        $newPath = $relative.Replace("apps/natron-rust/", "apps/composecraft/").Replace("crates/natron-automation/", "crates/composecraft-automation/").Replace("crates/natron-composition/", "crates/composecraft-composition/").Replace("crates/natron-ofx/", "crates/composecraft-ofx/")
        $newPath = $newPath.Replace("src/bin/natron-cli.rs", "src/bin/composecraft-cli.rs").Replace("src/bin/nr.rs", "src/bin/cc.rs")
        $newFullPath = Join-Path $root ($newPath.Replace("/", [System.IO.Path]::DirectorySeparatorChar))
        if (-not (Test-Path -LiteralPath $newFullPath -PathType Leaf)) { throw "Missing new source: $newPath. Nothing was removed." }
        $present[$relative] = $true
    }
}
foreach ($relativeDirectory in $legacy) {
    $directory = Join-Path $root ($relativeDirectory.Replace("/", [System.IO.Path]::DirectorySeparatorChar))
    if (Test-Path -LiteralPath $directory -PathType Container) {
        Remove-Item -LiteralPath $directory -Recurse -Force
        Write-Host "Removed verified legacy directory: $relativeDirectory"
    }
}
Write-Host "ComposeCraft source migration complete. Verified $($present.Count) legacy files."
