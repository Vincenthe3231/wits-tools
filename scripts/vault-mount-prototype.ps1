# Owns a throwaway large-file workload for the Vault Windows mount experiment.
<#
.SYNOPSIS
Checks native file access on a disposable file-backed Windows volume.

.DESCRIPTION
In a disposable administrator-enabled Windows VM, install a candidate driver
with Secure Boot and Memory Integrity enabled. Record the driver version and
whether Windows loads it. For WinSpd, use the upstream rawdisk sample to
expose a fresh backing file of at least 2 GiB. Its -c argument is a block
count. Format only the new guest disk as NTFS with label WITSVLTTEST.
See https://github.com/winfsp/winspd/blob/master/doc/WinSpd-Tutorial.asciidoc

Example from an elevated guest prompt, with a new backing filename:
rawdisk-x64.exe -f C:\Temp\WitsVaultPrototype.rawdisk -c 4194304 -l 512 -i WitsVaultProbe

Run Write and open WitsVaultProbe.wav in a native media player. Seek near the
start, middle, and end. The synthetic audio is mostly silent. Close the player,
run HoldOpen, and attempt normal eject with the handle open. Record whether
Windows refuses eject. Press Enter, eject normally, remount the same backing
file, and run Verify on the current letter.

The probe formats no disks and installs no drivers. Verify checks the saved
bytes after normal flush and eject. Interrupted-write recovery and driver
signing compatibility require independent guest evidence.

.EXAMPLE
.\vault-mount-prototype.ps1 -Phase HostCheck

.EXAMPLE
.\vault-mount-prototype.ps1 -Phase Write -DriveLetter V
.\vault-mount-prototype.ps1 -Phase HoldOpen -DriveLetter V
.\vault-mount-prototype.ps1 -Phase Verify -DriveLetter V
#>

[CmdletBinding()]
param(
  [Parameter(Mandatory)]
  [ValidateSet("HostCheck", "Write", "HoldOpen", "Verify")]
  [string]$Phase,

  [ValidatePattern("^[A-Za-z]$")]
  [string]$DriveLetter
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

# Use valid PCM with deterministic byte markers at the start, middle, and end.
$headerLength = 44L
$sampleRate = 48000
$blockAlign = 4
$markerLength = 4096
$hostCheck = $Phase -eq "HostCheck"
$dataLength = if ($hostCheck) { 64MB } else { 1GB }
$markers = @(
  @{ Offset = $headerLength; Byte = [byte]0x19 }
  @{ Offset = $headerLength + $dataLength / 2; Byte = [byte]0x5A }
  @{ Offset = $headerLength + $dataLength - $markerLength; Byte = [byte]0x37 }
)

function New-ProbeFile([string]$Path) {
  # CreateNew protects any existing file. Flush the WAV header and markers
  # before releasing the handle for the clean-eject and remount checks.
  $stream = [IO.File]::Open($Path, "CreateNew", "ReadWrite", "None")
  try {
    $stream.SetLength($headerLength + $dataLength)
    $writer = [IO.BinaryWriter]::new($stream, [Text.Encoding]::ASCII, $true)
    try {
      $writer.Write([Text.Encoding]::ASCII.GetBytes("RIFF"))
      $writer.Write([uint32]($dataLength + 36))
      $writer.Write([Text.Encoding]::ASCII.GetBytes("WAVEfmt "))
      $writer.Write([uint32]16)
      $writer.Write([uint16]1)
      $writer.Write([uint16]2)
      $writer.Write([uint32]$sampleRate)
      $writer.Write([uint32]($sampleRate * $blockAlign))
      $writer.Write([uint16]$blockAlign)
      $writer.Write([uint16]16)
      $writer.Write([Text.Encoding]::ASCII.GetBytes("data"))
      $writer.Write([uint32]$dataLength)
      foreach ($marker in $markers) {
        $stream.Position = [long]$marker.Offset
        $writer.Write([byte[]](@($marker.Byte) * $markerLength))
      }
      $writer.Flush()
      $stream.Flush($true)
    } finally {
      $writer.Dispose()
    }
  } finally {
    $stream.Dispose()
  }
  Write-Host "Flushed $dataLength PCM bytes plus the WAV header to $Path."
}

function Read-ProbeFile([string]$Path, [bool]$HoldOpen) {
  # Keep the handle open during the manual eject attempt, then test that it
  # can still read from the beginning, middle, and end of the file.
  $stream = [IO.File]::Open($Path, "Open", "Read", "Read")
  try {
    $reader = [IO.BinaryReader]::new($stream, [Text.Encoding]::ASCII, $true)
    try {
      $header = $reader.ReadBytes([int]$headerLength)
      if ($stream.Length -ne $headerLength + $dataLength -or
          $header.Length -ne $headerLength -or
          [Text.Encoding]::ASCII.GetString($header, 0, 4) -ne "RIFF" -or
          [Text.Encoding]::ASCII.GetString($header, 8, 8) -ne "WAVEfmt " -or
          [Text.Encoding]::ASCII.GetString($header, 36, 4) -ne "data" -or
          [BitConverter]::ToUInt32($header, 40) -ne $dataLength) {
        throw "Unexpected test file length or WAV header."
      }
      if ($HoldOpen) {
        $null = Read-Host "Attempt normal eject in Explorer, record the result, then press Enter"
      }
      foreach ($marker in $markers) {
        $stream.Position = [long]$marker.Offset
        $bytes = $reader.ReadBytes($markerLength)
        if ($bytes.Length -ne $markerLength -or
            @($bytes | Where-Object { $_ -ne $marker.Byte }).Count -gt 0) {
          throw "Marker verification failed at byte $($marker.Offset)."
        }
        Write-Host "Verified $markerLength bytes at offset $($marker.Offset)."
      }
    } finally {
      $reader.Dispose()
    }
  } finally {
    $stream.Dispose()
  }
}

# The host check uses an isolated scratch folder and removes its fixture.
if ($hostCheck) {
  $scratch = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) "wits-vault-prototype-$([guid]::NewGuid())")
  $path = Join-Path $scratch.FullName "WitsVaultProbe.wav"
  try {
    New-ProbeFile $path
    Read-ProbeFile $path $false
    Write-Host "Host file-I/O check passed. Run the volume phases in the disposable VM."
  } finally {
    if ([IO.File]::Exists($path)) { [IO.File]::Delete($path) }
    [IO.Directory]::Delete($scratch.FullName)
  }
  return
}

# Use a deliberately labeled NTFS volume and reject system and boot partitions.
if (!$DriveLetter) { throw "Specify -DriveLetter for the disposable WITSVLTTEST volume." }
$volume = Get-Volume -DriveLetter $DriveLetter
$partition = Get-Partition -DriveLetter $DriveLetter
if ($volume.FileSystemLabel -ne "WITSVLTTEST" -or $volume.FileSystem -ne "NTFS" -or
    $partition.IsSystem -or $partition.IsBoot -or "$($DriveLetter):" -eq $env:SystemDrive) {
  throw "Select a non-system NTFS test volume labeled WITSVLTTEST."
}
Write-Host "Phase: $Phase. Target: $($DriveLetter):. Windows build $([Environment]::OSVersion.Version.Build)."

$path = "$($DriveLetter):\WitsVaultProbe.wav"
if ($Phase -eq "Write") {
  if ($volume.SizeRemaining -lt $dataLength + $headerLength + 16MB) {
    throw "The test volume needs slightly more than 1 GiB free."
  }
  New-ProbeFile $path
}
Read-ProbeFile $path ($Phase -eq "HoldOpen")
