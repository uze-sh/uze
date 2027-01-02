# install.ps1 run as a person runs it, in a process of its own, against a
# release served from a directory: what it leaves on the machine is what is
# asserted, never what it says. Pester 5, under Windows PowerShell 5.1 and
# PowerShell 7 alike (the `installer-windows` job runs both).

BeforeAll {
    $script:committed = Join-Path $PSScriptRoot '..\..\install.ps1' | Resolve-Path
    $script:version = '9.9.9'
    $script:shell = (Get-Process -Id $PID).Path
    $script:root = Join-Path ([IO.Path]::GetTempPath()) ("uze-installer-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $root | Out-Null

    # A throwaway release key, and install.ps1 as it would ship once a real
    # one exists, carrying this key in its place. A second key stands for
    # anyone else who could publish to the release page.
    $script:sshKeygen = Join-Path ([Environment]::SystemDirectory) 'OpenSSH\ssh-keygen.exe'
    # One command line, spelled exactly: the two PowerShells pass an empty
    # argument to a native program differently, and `-N ""` is one.
    function script:Invoke-SshKeygen([string]$CommandLine) {
        $start = New-Object Diagnostics.ProcessStartInfo $sshKeygen
        $start.Arguments = $CommandLine
        $start.UseShellExecute = $false
        $start.RedirectStandardOutput = $true
        $start.RedirectStandardError = $true
        $process = [Diagnostics.Process]::Start($start)
        $errors = $process.StandardError.ReadToEndAsync()
        [void]$process.StandardOutput.ReadToEnd()
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) { throw "ssh-keygen $CommandLine failed: $($errors.Result)" }
    }
    function script:New-Key([string]$Name) {
        $path = Join-Path $root $Name
        Invoke-SshKeygen "-q -t ed25519 -N `"`" -C $Name -f `"$path`""
        $path
    }
    $script:releaseKey = New-Key 'release-key'
    $script:strangerKey = New-Key 'stranger-key'
    $publicKey = (Get-Content -Raw "$releaseKey.pub").Trim()
    $script:installer = Join-Path $root 'install.ps1'
    $text = [IO.File]::ReadAllText($committed)
    if ($text -notmatch "(?m)^\s*\`$ReleaseKey = '.*'\s*$") { throw 'install.ps1 has no $ReleaseKey line to stand a key in' }
    $text = $text -replace "(?m)^(\s*)\`$ReleaseKey = '.*'", "`$1`$`$ReleaseKey = '$publicKey'"
    [IO.File]::WriteAllText($installer, $text, (New-Object Text.UTF8Encoding $false))

    # A stand-in uze.exe that answers `--version`, and writes what an
    # `uninstall` asked of it beside the state it was given, refusing it with
    # the words of `UZE_STAND_IN_REFUSES` when that is set. Built by
    # Windows PowerShell, whose Add-Type writes a console program.
    $stand = Join-Path $root 'stand-in'
    New-Item -ItemType Directory -Path $stand | Out-Null
    $source = @"
public static class Program {
    public static int Main(string[] args) {
        if (args.Length > 0 && args[0] == "--version") { System.Console.WriteLine("uze $version"); }
        if (args.Length > 0 && args[0] == "uninstall") {
            string home = System.Environment.GetEnvironmentVariable("UZE_HOME");
            System.IO.File.WriteAllText(System.IO.Path.Combine(home, "uninstall-args.txt"), string.Join(" ", args));
            string refusal = System.Environment.GetEnvironmentVariable("UZE_STAND_IN_REFUSES");
            if (!string.IsNullOrEmpty(refusal)) {
                System.Console.Error.WriteLine(refusal);
                return 1;
            }
        }
        return 0;
    }
}
"@
    $built = Join-Path $stand 'uze.exe'
    $code = Join-Path $stand 'uze.cs'
    Set-Content -LiteralPath $code $source -Encoding Ascii
    & "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command `
        "Add-Type -Path '$code' -OutputAssembly '$built' -OutputType ConsoleApplication"
    if (-not (Test-Path $built)) { throw 'the stand-in uze.exe was not built' }

    $arch = if ((Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment').PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'aarch64' } else { 'x86_64' }
    $script:archive = "uze-$arch-windows.zip"
    $script:release = Join-Path $root 'release'

    # `-As` publishes the stand-in, which reports $version, under another
    # release's path: a genuinely signed build of one release served as
    # another.
    function script:Publish-Release([string]$Checksum, [string]$SignedBy = $releaseKey, [string]$As = $version) {
        $download = Join-Path $release "download\v$As"
        Remove-Item -Recurse -Force $release -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Path $download | Out-Null
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = Join-Path $download $archive
        $archiveFile = [IO.Compression.ZipFile]::Open($zip, 'Create')
        try { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archiveFile, $built, 'uze.exe') }
        finally { $archiveFile.Dispose() }
        if (-not $Checksum) { $Checksum = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower() }
        $sums = Join-Path $download 'SHASUMS256.txt'
        # LF, as the release job writes it on Linux: some Windows builds of
        # ssh-keygen read the message on stdin in text mode, and a CRLF file
        # would be verified as other bytes than the ones it signed.
        [IO.File]::WriteAllText($sums, "$Checksum  $archive`n", (New-Object Text.ASCIIEncoding))
        if ($SignedBy) {
            Invoke-SshKeygen "-q -Y sign -n uze-release -f `"$SignedBy`" `"$sums`""
        }
    }

    # The user's Path is the machine's, so every test leaves it as it was.
    $script:savedPath = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment').GetValue(
        'Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)

    function script:Invoke-Installer([string[]]$Arguments = @(), [hashtable]$Environment = @{}, [string]$Script = $installer) {
        $variables = @{
            UZE_BASE_URL        = ([Uri]$release).AbsoluteUri
            UZE_VERSION         = $version
            UZE_BIN_DIR         = $script:bin
            UZE_HOME            = $script:home_
            NO_COLOR            = '1'
        }
        foreach ($key in $Environment.Keys) { $variables[$key] = $Environment[$key] }
        $saved = @{}
        foreach ($key in $variables.Keys) {
            $saved[$key] = [Environment]::GetEnvironmentVariable($key)
            [Environment]::SetEnvironmentVariable($key, $variables[$key])
        }
        try {
            # What the installer writes on stderr is its answer, read below;
            # under a caller's `Stop` (CI runs steps so) it would throw here.
            $ErrorActionPreference = 'Continue'
            $output = & $shell -NoProfile -ExecutionPolicy Bypass -File $Script @Arguments 2>&1
            # PowerShell 7 wraps an error's message to the console's width,
            # each line behind a `|` gutter, so a phrase can be split across
            # lines depending on how long the temporary path is: the lines
            # are joined back into one before anything reads them.
            $joined = ($output | Out-String) -replace '\s*\r?\n\s*(\|\s*)?', ' '
            [pscustomobject]@{ Code = $LASTEXITCODE; Output = $joined }
        } finally {
            foreach ($key in $saved.Keys) { [Environment]::SetEnvironmentVariable($key, $saved[$key]) }
        }
    }

    function script:Get-UserPathValue {
        $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
        try {
            [pscustomobject]@{
                Value = $key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
                Kind  = $key.GetValueKind('Path')
            }
        } finally { $key.Close() }
    }
}

AfterAll {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    try { $key.SetValue('Path', $savedPath, [Microsoft.Win32.RegistryValueKind]::ExpandString) } finally { $key.Close() }
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}

Describe 'install.ps1' {
    BeforeEach {
        $script:bin = Join-Path $root ("bin-" + [Guid]::NewGuid().ToString('N'))
        $script:home_ = Join-Path $root ("home-" + [Guid]::NewGuid().ToString('N'))
        Publish-Release
    }

    It 'installs the pinned release, records it, and puts it on Path' {
        $run = Invoke-Installer
        $run.Code | Should -Be 0 -Because $run.Output
        Join-Path $bin 'uze.exe' | Should -Exist
        $receipt = Join-Path $home_ 'state\install.json'
        $receipt | Should -Exist
        $bytes = [IO.File]::ReadAllBytes($receipt)
        ($bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB) | Should -BeFalse -Because 'the updater reads the receipt without a byte-order mark'
        (Get-Content -Raw $receipt | ConvertFrom-Json).version | Should -Be $version
        $path = Get-UserPathValue
        ($path.Value -split ';') | Should -Contain $bin
        $path.Kind | Should -Be ([Microsoft.Win32.RegistryValueKind]::ExpandString)
    }

    It 'refuses an archive that does not match its checksum and installs nothing' {
        Publish-Release -Checksum ('0' * 64)
        $run = Invoke-Installer
        $run.Code | Should -Not -Be 0
        $run.Output | Should -Match 'checksum mismatch'
        Join-Path $bin 'uze.exe' | Should -Not -Exist
    }

    It 'refuses a release with no signature and installs nothing' {
        Publish-Release -SignedBy ''
        $run = Invoke-Installer
        $run.Code | Should -Not -Be 0
        Join-Path $bin 'uze.exe' | Should -Not -Exist
    }

    It 'refuses checksums signed by any key but the release key' {
        Publish-Release -SignedBy $strangerKey
        $run = Invoke-Installer
        $run.Code | Should -Not -Be 0
        $run.Output | Should -Match 'not signed by the uze release key'
        Join-Path $bin 'uze.exe' | Should -Not -Exist
    }

    It 'refuses checksums altered after they were signed' {
        $sums = Join-Path $release "download\v$version\SHASUMS256.txt"
        $zip = Join-Path $release "download\v$version\$archive"
        # Another archive and its true checksum, under the signature of the
        # checksums it replaced.
        Add-Content -LiteralPath $zip -Value 'tampered' -Encoding Ascii
        Set-Content -LiteralPath $sums "$((Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower())  $archive" -Encoding Ascii
        $run = Invoke-Installer
        $run.Code | Should -Not -Be 0
        $run.Output | Should -Match 'not signed by the uze release key'
        Join-Path $bin 'uze.exe' | Should -Not -Exist
    }

    # ENV-2 of the 2026-10-30 audit: the checksums and the signature hold,
    # and only the binary's own version tells the releases apart.
    It 'refuses a signed build of another release and installs nothing' {
        Publish-Release -As '9.9.8'
        $run = Invoke-Installer -Environment @{ UZE_VERSION = '9.9.8' }
        $run.Code | Should -Not -Be 0
        $run.Output | Should -Match 'reports 9\.9\.9, not 9\.9\.8'
        Join-Path $bin 'uze.exe' | Should -Not -Exist
        Join-Path $home_ 'state\install.json' | Should -Not -Exist
    }

    It 'refuses a pinned version that is not a release' {
        $run = Invoke-Installer -Environment @{ UZE_VERSION = '..\..\9.9.9' }
        $run.Code | Should -Not -Be 0
        $run.Output | Should -Match 'not a release version'
        Join-Path $bin 'uze.exe' | Should -Not -Exist
    }

    It 'refuses to guess which release is the latest where nothing says' {
        $run = Invoke-Installer -Environment @{ UZE_VERSION = '' }
        $run.Code | Should -Not -Be 0
        $run.Output | Should -Match 'set UZE_VERSION'
        Join-Path $bin 'uze.exe' | Should -Not -Exist
    }

    It 'installs nothing while it carries no release key' {
        if ([IO.File]::ReadAllText($committed) -notmatch "(?m)^\s*\`$ReleaseKey = ''\s*$") {
            Set-ItResult -Skipped -Because 'the committed installer carries a release key'
            return
        }
        $run = Invoke-Installer -Script $committed
        $run.Code | Should -Not -Be 0
        $run.Output | Should -Match 'no release signing key'
        Join-Path $bin 'uze.exe' | Should -Not -Exist
    }

    It 'refuses a machine without Git, and says how to get it' {
        $withoutGit = (($env:Path -split ';') | Where-Object {
                $_ -and -not (Test-Path (Join-Path $_ 'git.exe'))
            }) -join ';'
        $run = Invoke-Installer -Environment @{ Path = $withoutGit }
        $run.Code | Should -Not -Be 0
        $run.Output | Should -Match 'needs Git'
        Join-Path $bin 'uze.exe' | Should -Not -Exist
    }

    It 'records the Path entry it added, for uninstall to take back' {
        (Invoke-Installer).Code | Should -Be 0
        (Get-Content -Raw (Join-Path $home_ 'state\install.json') | ConvertFrom-Json).path_entry | Should -Be $bin
    }

    It 'uninstalls through uze uninstall, takes its Path entry back, and keeps the state' {
        (Invoke-Installer).Code | Should -Be 0
        $run = Invoke-Installer -Arguments @('-Uninstall')
        $run.Code | Should -Be 0 -Because $run.Output
        Get-Content -Raw (Join-Path $home_ 'uninstall-args.txt') | Should -Be 'uninstall --yes'
        ((Get-UserPathValue).Value -split ';') | Should -Not -Contain $bin
        $home_ | Should -Exist
    }

    It 'purges through uze uninstall --yes --purge, never by deleting the state itself' {
        (Invoke-Installer).Code | Should -Be 0
        $run = Invoke-Installer -Arguments @('-Uninstall', '-Purge')
        $run.Code | Should -Be 0 -Because $run.Output
        Get-Content -Raw (Join-Path $home_ 'uninstall-args.txt') | Should -Be 'uninstall --yes --purge'
        $home_ | Should -Exist -Because 'the stand-in removed nothing, and the script deletes no state'
    }

    It 'passes on a purge uze refuses, with how to force it, and takes nothing back' {
        (Invoke-Installer).Code | Should -Be 0
        $run = Invoke-Installer -Arguments @('-Uninstall', '-Purge') -Environment @{ UZE_STAND_IN_REFUSES = 'uze uninstall --purge --force' }
        $run.Code | Should -Not -Be 0
        $run.Output | Should -Match 'uze uninstall --purge --force'
        Join-Path $bin 'uze.exe' | Should -Exist
        ((Get-UserPathValue).Value -split ';') | Should -Contain $bin
    }

    It 'uninstalls through the binary its record names when it sits elsewhere, keeping the record' {
        (Invoke-Installer).Code | Should -Be 0
        $elsewhere = Join-Path $root ("bin-elsewhere-" + [Guid]::NewGuid().ToString('N'))
        $run = Invoke-Installer -Arguments @('-Uninstall', '-Purge') -Environment @{ UZE_BIN_DIR = $elsewhere }
        $run.Code | Should -Be 0 -Because $run.Output
        Get-Content -Raw (Join-Path $home_ 'uninstall-args.txt') | Should -Be 'uninstall --yes --purge'
        Join-Path $home_ 'state\install.json' | Should -Exist
    }

    It 'without the binary removes only its own record, and says how to remove the rest' {
        (Invoke-Installer).Code | Should -Be 0
        Remove-Item -LiteralPath (Join-Path $bin 'uze.exe') -Force
        $run = Invoke-Installer -Arguments @('-Uninstall', '-Purge')
        $run.Code | Should -Be 0 -Because $run.Output
        Join-Path $home_ 'state\install.json' | Should -Not -Exist
        $home_ | Should -Exist
        $run.Output | Should -Match 'uze uninstall --purge'
    }
}
