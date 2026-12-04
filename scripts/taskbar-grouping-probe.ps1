# Runs a disposable Win32 taskbar API experiment. Only this script's fixture
# windows are eligible for mutation. No installed app windows are modified.
[CmdletBinding()]
param(
    [ValidateSet('Run', 'Fixture', 'CrashWorker', 'Recovery')]
    [string] $Mode = 'Run',
    [string] $Token,
    [string] $FixtureDirectory,
    [int] $Index,
    [int] $WatchedProcessId,
    [switch] $RecoveryOnly,
    [switch] $Observe
)

$ErrorActionPreference = 'Stop'

# Compile only the native boundary here so the experiment runs independently of Tauri.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class TaskbarProbe
{
    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    public struct Key { public Guid Format; public int Id; }

    // The largest PROPVARIANT union member contains a count and a pointer.
    [StructLayout(LayoutKind.Sequential)]
    public struct Value
    {
        public ushort Type;
        private ushort reserved1, reserved2, reserved3;
        public IntPtr Pointer;
        private IntPtr padding;
    }

    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"),
     InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IPropertyStore
    {
        void GetCount(out uint count);
        void GetAt(uint index, out Key key);
        void GetValue(ref Key key, out Value value);
        void SetValue(ref Key key, ref Value value);
        void Commit();
    }

    [ComImport, Guid("56FDF342-FD6D-11D0-958A-006097C9A090"),
     InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface ITaskbarList
    {
        void HrInit();
        void AddTab(IntPtr window);
        void DeleteTab(IntPtr window);
    }

    [DllImport("shell32.dll")]
    private static extern int SHGetPropertyStoreForWindow(
        IntPtr window, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out IPropertyStore store);

    [DllImport("ole32.dll")]
    private static extern int PropVariantClear(ref Value value);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string className, string title);

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);

    private static Key AppIdKey()
    {
        return new Key { Format = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"), Id = 5 };
    }

    private static IPropertyStore Open(IntPtr window)
    {
        Guid iid = typeof(IPropertyStore).GUID;
        IPropertyStore store;
        Marshal.ThrowExceptionForHR(SHGetPropertyStoreForWindow(window, ref iid, out store));
        return store;
    }

    public static string ReadAppId(IntPtr window)
    {
        IPropertyStore store = Open(window);
        try
        {
            Key key = AppIdKey();
            Value value;
            store.GetValue(ref key, out value);
            try
            {
                if (value.Type == 0) return null;
                if (value.Type != 31) throw new InvalidOperationException("Unexpected AppID property type.");
                return Marshal.PtrToStringUni(value.Pointer);
            }
            finally { PropVariantClear(ref value); }
        }
        finally { Marshal.ReleaseComObject(store); }
    }

    public static void WriteAppId(IntPtr window, string appId)
    {
        IPropertyStore store = Open(window);
        Value value = new Value();
        try
        {
            if (appId != null)
            {
                value.Type = 31;
                value.Pointer = Marshal.StringToCoTaskMemUni(appId);
            }
            Key key = AppIdKey();
            store.SetValue(ref key, ref value);
        }
        finally
        {
            PropVariantClear(ref value);
            Marshal.ReleaseComObject(store);
        }
    }

    public static void ChangeTab(IntPtr window, bool add)
    {
        Type type = Type.GetTypeFromCLSID(new Guid("56FDF344-FD6D-11D0-958A-006097C9A090"));
        ITaskbarList list = (ITaskbarList)Activator.CreateInstance(type);
        try
        {
            list.HrInit();
            if (add) list.AddTab(window);
            else list.DeleteTab(window);
        }
        finally { Marshal.ReleaseComObject(list); }
    }
}
'@

function Get-FixtureWindow([int] $FixtureIndex, [int] $ProcessId, [switch] $AllowMissing) {
    # Match both the per-run title and the fixture process before touching a window.
    $handle = [TaskbarProbe]::FindWindow([NullString]::Value, "WITS probe $FixtureIndex ($Token)")
    [uint32] $owner = 0
    if ($handle -eq [IntPtr]::Zero -or
        [TaskbarProbe]::GetWindowThreadProcessId($handle, [ref] $owner) -eq 0 -or
        $owner -ne $ProcessId) {
        if ($AllowMissing) { return [IntPtr]::Zero }
        throw "Fixture $FixtureIndex is missing or has a different owner."
    }
    return $handle
}

if ($Mode -eq 'Fixture') {
    # Run each fixture in its own process with a unique window title and identity.
    Add-Type -AssemblyName System.Windows.Forms
    $form = New-Object System.Windows.Forms.Form
    $form.Text = "WITS probe $Index ($Token)"
    $form.Width = 420
    $form.Height = 200
    $form.add_Shown({
        if ($Index -le 2) {
            [TaskbarProbe]::WriteAppId($form.Handle, "WitsTools.Probe.$Token.Fixture$Index")
        }
        Set-Content -LiteralPath (Join-Path $FixtureDirectory "ready-$Index") -Value $PID
    })
    $form.add_FormClosing({
        [TaskbarProbe]::WriteAppId($form.Handle, [NullString]::Value)
    })
    [System.Windows.Forms.Application]::Run($form)
    return
}

function Wait-ForSignal([string] $Path, [System.Diagnostics.Process] $Process) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while (!(Test-Path -LiteralPath $Path)) {
        if ($Process.HasExited -or $clock.Elapsed.TotalSeconds -ge 20) {
            throw "Probe process $($Process.Id) did not produce $([IO.Path]::GetFileName($Path))."
        }
        Start-Sleep -Milliseconds 100
    }
}

function Start-ProbeProcess([string] $ProcessMode, [int] $FixtureIndex, [int] $ProcessToWatch) {
    # Use the same PowerShell runtime as the controlling process.
    $hostPath = [System.Diagnostics.Process]::GetCurrentProcess().MainModule.FileName
    $arguments = @(
        '-NoProfile', '-STA', '-File', "`"$PSCommandPath`"", '-Mode', $ProcessMode,
        '-Token', $Token, '-FixtureDirectory', "`"$FixtureDirectory`"", '-Index', $FixtureIndex,
        '-WatchedProcessId', $ProcessToWatch
    )
    Start-Process -FilePath $hostPath -ArgumentList $arguments -WindowStyle Hidden -PassThru
}

function Restore-FixtureAppId($Fixture, [IntPtr] $Handle) {
    if ($null -eq $Fixture.OriginalAppId) {
        [TaskbarProbe]::WriteAppId($Handle, [NullString]::Value)
    } else {
        [TaskbarProbe]::WriteAppId($Handle, $Fixture.OriginalAppId)
    }
}

if ($Mode -in 'CrashWorker', 'Recovery') {
    # Both processes read the same pre-change snapshot. The worker cannot apply it
    # until the helper has opened a handle to that exact worker process.
    $journal = Get-Content -LiteralPath (Join-Path $FixtureDirectory 'recovery-journal.json') -Raw | ConvertFrom-Json
    $ready = Join-Path $FixtureDirectory 'recovery-ready'
    if ($Mode -eq 'CrashWorker') {
        $deadline = [DateTime]::UtcNow.AddSeconds(20)
        while (!(Test-Path -LiteralPath $ready)) {
            if ([DateTime]::UtcNow -ge $deadline) { throw 'Recovery helper did not arm.' }
            Start-Sleep -Milliseconds 100
        }
        foreach ($fixture in $journal.Fixtures) {
            $handle = Get-FixtureWindow $fixture.Index $fixture.ProcessId
            if ($handle.ToInt64() -ne $fixture.Handle -or
                [TaskbarProbe]::ReadAppId($handle) -cne $fixture.OriginalAppId) {
                throw "Fixture $($fixture.Index) changed before grouping."
            }
            [TaskbarProbe]::WriteAppId($handle, $journal.GroupAppId)
            if ([TaskbarProbe]::ReadAppId($handle) -cne $journal.GroupAppId) {
                throw "Fixture $($fixture.Index) did not retain the crash-test AppID."
            }
        }
        Set-Content -LiteralPath (Join-Path $FixtureDirectory 'crash-grouped') -Value $PID
        # Bound the override lifetime if the process running the experiment goes away.
        Start-Sleep -Seconds 180
        return
    }

    # Wait without polling a PID. An open process handle still refers to the
    # original worker if Windows later recycles its identifier.
    $watched = [System.Diagnostics.Process]::GetProcessById($WatchedProcessId)
    try {
        [void] $watched.Handle
        Set-Content -LiteralPath $ready -Value $PID
        $watched.WaitForExit()
    } finally {
        $watched.Dispose()
    }

    # Restore only surviving fixture windows that still carry this run's override.
    $results = foreach ($fixture in $journal.Fixtures) {
        $status = 'Restored'
        try {
            $handle = Get-FixtureWindow $fixture.Index $fixture.ProcessId -AllowMissing
            if ($handle -eq [IntPtr]::Zero -or $handle.ToInt64() -ne $fixture.Handle) {
                $status = 'Window gone'
            } elseif ([TaskbarProbe]::ReadAppId($handle) -ceq $journal.GroupAppId) {
                Restore-FixtureAppId $fixture $handle
                if ([TaskbarProbe]::ReadAppId($handle) -cne $fixture.OriginalAppId) {
                    throw 'Restoration failed readback.'
                }
            } elseif ([TaskbarProbe]::ReadAppId($handle) -ceq $fixture.OriginalAppId) {
                $status = 'Already original'
            } else {
                $status = 'Identity changed'
            }
        } catch {
            $status = "Failed: $_"
        }
        [pscustomobject]@{ Index = $fixture.Index; Status = $status }
    }
    ConvertTo-Json -InputObject @($results) | Set-Content -LiteralPath (Join-Path $FixtureDirectory 'recovery-result.json')
    return
}

function Write-Observation([string] $Message) {
    Write-Host $Message
    if ($Observe) {
        [void] (Read-Host 'Inspect the native taskbar and switchers, then press Enter')
    }
}

function Get-AppIdLabel([string] $AppId) {
    if ([string]::IsNullOrEmpty($AppId)) { return '<absent>' }
    return $AppId.Replace($Token, '<run>')
}

# Record reversible state in memory and guarantee cleanup of every fixture.
$Token = 'Run' + [Guid]::NewGuid().ToString('N')
$FixtureDirectory = Join-Path ([System.IO.Path]::GetTempPath()) $Token
New-Item -ItemType Directory -Path $FixtureDirectory | Out-Null
$fixtures = [System.Collections.Generic.List[object]]::new()
$children = [System.Collections.Generic.List[System.Diagnostics.Process]]::new()
$changedTabs = [System.Collections.Generic.List[object]]::new()
$addedTabs = [System.Collections.Generic.List[object]]::new()
$crashWorker = $null
$recovery = $null
try {
    $shell = [TaskbarProbe]::FindWindow('Shell_TrayWnd', $null)
    if ($shell -eq [IntPtr]::Zero) { throw 'No Explorer taskbar is visible in this desktop session.' }

    foreach ($number in 1..3) {
        $process = Start-ProbeProcess 'Fixture' $number
        $children.Add($process)
        Wait-ForSignal (Join-Path $FixtureDirectory "ready-$number") $process
        $handle = Get-FixtureWindow $number $process.Id
        $fixtures.Add([pscustomobject]@{
            Index = $number
            ProcessId = $process.Id
            Handle = $handle.ToInt64()
            OriginalAppId = [TaskbarProbe]::ReadAppId($handle)
        })
    }
    $baseline = $fixtures | ForEach-Object { Get-AppIdLabel $_.OriginalAppId }
    Write-Observation "Baseline explicit AppIDs: $($baseline -join ', ')"

    if (!$RecoveryOnly) {
        # Apply the test AppID to independently owned windows, then restore prior values.
        $groupAppId = "WitsTools.Probe.$Token.Project"
        foreach ($fixture in $fixtures) {
            $handle = Get-FixtureWindow $fixture.Index $fixture.ProcessId
            [TaskbarProbe]::WriteAppId($handle, $groupAppId)
            if ([TaskbarProbe]::ReadAppId($handle) -cne $groupAppId) {
                throw "Fixture $($fixture.Index) did not retain the test AppID."
            }
        }
        Write-Observation 'Shared explicit AppID verified on three windows owned by three fixture processes.'
        foreach ($fixture in $fixtures) {
            $handle = Get-FixtureWindow $fixture.Index $fixture.ProcessId
            Restore-FixtureAppId $fixture $handle
            if ([TaskbarProbe]::ReadAppId($handle) -cne $fixture.OriginalAppId) {
                throw "Fixture $($fixture.Index) failed AppID restoration."
            }
        }
        Write-Observation 'Original AppID property state restored on all three windows.'

        # Reject a mismatched owner after one successful mutation and verify rollback.
        $first = $fixtures[0]
        $second = $fixtures[1]
        $handle = Get-FixtureWindow $first.Index $first.ProcessId
        $rejected = $false
        [TaskbarProbe]::WriteAppId($handle, $groupAppId)
        try {
            [void] (Get-FixtureWindow $second.Index $first.ProcessId)
        } catch {
            $rejected = $true
        } finally {
            Restore-FixtureAppId $first $handle
        }
        if (!$rejected -or [TaskbarProbe]::ReadAppId($handle) -cne $first.OriginalAppId) {
            throw 'Partial application rollback did not restore the first fixture.'
        }
        Write-Observation 'Rejected a mismatched owner and rolled back the first operation.'

        # Test HRESULT acceptance independently of visual taskbar or switcher evidence.
        foreach ($fixture in $fixtures) {
            $handle = Get-FixtureWindow $fixture.Index $fixture.ProcessId
            $changedTabs.Add($fixture)
            [TaskbarProbe]::ChangeTab($handle, $false)
        }
        Write-Observation 'DeleteTab returned success for all three windows.'
        foreach ($fixture in $fixtures) {
            $handle = Get-FixtureWindow $fixture.Index $fixture.ProcessId
            [TaskbarProbe]::ChangeTab($handle, $true)
            $addedTabs.Add($fixture)
            [void] $changedTabs.Remove($fixture)
        }
        Write-Observation 'AddTab returned success for all three windows.'
    }

    # Save the original identities before either child can mutate a window.
    @{
        GroupAppId = "WitsTools.Probe.$Token.Crash"
        Fixtures = $fixtures.ToArray()
    } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $FixtureDirectory 'recovery-journal.json')

    $crashWorker = Start-ProbeProcess 'CrashWorker' 0
    $children.Add($crashWorker)
    $recovery = Start-ProbeProcess 'Recovery' 0 $crashWorker.Id
    $children.Add($recovery)
    Wait-ForSignal (Join-Path $FixtureDirectory 'crash-grouped') $crashWorker
    Write-Observation 'Crash test: the recovery process is armed and the three windows are grouped.'

    # Kill only the disposable writer. The parent never writes recovery state during
    # verification, so a successful readback proves the helper did the restoration.
    $recoveryTime = [System.Diagnostics.Stopwatch]::StartNew()
    $crashWorker.Kill()
    if (!$crashWorker.WaitForExit(5000)) { throw 'Crash worker did not exit in time.' }
    if (!$recovery.WaitForExit(10000) -or $recovery.ExitCode -ne 0) {
        throw 'Independent recovery process did not complete successfully.'
    }
    $resultPath = Join-Path $FixtureDirectory 'recovery-result.json'
    $results = Get-Content -LiteralPath $resultPath -Raw | ConvertFrom-Json
    $restored = 0
    foreach ($fixture in $fixtures) {
        $result = $results | Where-Object Index -eq $fixture.Index
        if ($result.Status -eq 'Window gone') { continue }
        $handle = Get-FixtureWindow $fixture.Index $fixture.ProcessId
        if ($result.Status -ne 'Restored' -or [TaskbarProbe]::ReadAppId($handle) -cne $fixture.OriginalAppId) {
            throw "Independent recovery failed for fixture $($fixture.Index): $($result.Status)"
        }
        $restored++
    }
    if ($restored -eq 0) { throw 'No surviving fixture was restored.' }
    Write-Observation "Independent process restored $restored surviving windows after the writer was killed ($($recoveryTime.ElapsedMilliseconds) ms)."
}
finally {
    # Stop the writer before any fallback cleanup and give its helper time to finish.
    if ($null -ne $crashWorker -and !$crashWorker.HasExited) {
        $crashWorker.Kill()
        [void] $crashWorker.WaitForExit(5000)
    }
    if ($null -ne $recovery -and !$recovery.HasExited) {
        [void] $recovery.WaitForExit(10000)
    }
    foreach ($fixture in $changedTabs) {
        try {
            [TaskbarProbe]::ChangeTab((Get-FixtureWindow $fixture.Index $fixture.ProcessId), $true)
            $addedTabs.Add($fixture)
        } catch { Write-Warning $_ }
    }
    foreach ($fixture in $fixtures) {
        try {
            $handle = Get-FixtureWindow $fixture.Index $fixture.ProcessId -AllowMissing
            if ($handle -ne [IntPtr]::Zero) { Restore-FixtureAppId $fixture $handle }
        } catch { Write-Warning $_ }
    }
    # Unregister manually added taskbar items before the disposable windows close.
    foreach ($fixture in $addedTabs) {
        try {
            [TaskbarProbe]::ChangeTab((Get-FixtureWindow $fixture.Index $fixture.ProcessId), $false)
        } catch { Write-Warning $_ }
    }
    foreach ($child in $children) {
        if (!$child.HasExited -and !($child.CloseMainWindow() -and $child.WaitForExit(3000))) {
            $child.Kill()
            [void] $child.WaitForExit(3000)
        }
        $child.Dispose()
    }
    # Remove only the known files and generated directory owned by this run.
    foreach ($name in 'ready-1', 'ready-2', 'ready-3', 'recovery-journal.json', 'recovery-ready', 'crash-grouped', 'recovery-result.json') {
        $path = Join-Path $FixtureDirectory $name
        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path }
    }
    Remove-Item -LiteralPath $FixtureDirectory
}
