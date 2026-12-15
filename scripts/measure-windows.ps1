<#
.SYNOPSIS
  Cova'nın Windows'ta boş durumdaki bellek ve CPU kullanımını ölçer (ARCHITECTURE.md §16).

.DESCRIPTION
  Cova.exe'yi başlatır, ısınma süresinden sonra her saniye Cova sürecini ve onun
  altındaki tüm süreçleri (WebView2: msedgewebview2.exe) örnekler. Toplam çalışma
  kümesi (Working Set), özel bellek (Private Bytes) ve tek çekirdeğe göre CPU yüzdesi
  raporlanır. Sonuç ekrana tablo olarak yazılır ve JSON dosyasına kaydedilir.
  Ölçüm bitince yalnızca bu betiğin başlattığı süreç ağacı kapatılır.

.EXAMPLE
  ./scripts/measure-windows.ps1 -Exe target/release/cova.exe -Seconds 60 -Mock
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)][string]$Exe,
  [ValidateRange(5, 3600)][int]$Seconds = 60,
  [ValidateRange(0, 120)][int]$WarmupSeconds = 10,
  [switch]$Mock,
  [string]$Out = 'target/measure-windows.json'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$exePath = (Resolve-Path -LiteralPath $Exe).Path
$cores = [Environment]::ProcessorCount

function Get-Tree([int]$RootId) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
  $ids = [System.Collections.Generic.List[int]]::new()
  $ids.Add($RootId)
  $changed = $true
  while ($changed) {
    $changed = $false
    foreach ($p in $all) {
      if ($ids.Contains([int]$p.ParentProcessId) -and -not $ids.Contains([int]$p.ProcessId)) {
        $ids.Add([int]$p.ProcessId)
        $changed = $true
      }
    }
  }
  $procs = foreach ($id in $ids) { Get-Process -Id $id -ErrorAction SilentlyContinue }
  return @($procs | Where-Object { $null -ne $_ })
}

function Get-Sample([int]$RootId) {
  $tree = Get-Tree $RootId
  $cova = @($tree | Where-Object { $_.Id -eq $RootId })
  $web = @($tree | Where-Object { $_.Id -ne $RootId })
  [pscustomobject]@{
    Time        = Get-Date
    CpuSeconds  = (($tree | ForEach-Object { $_.TotalProcessorTime.TotalSeconds }) | Measure-Object -Sum).Sum
    CovaWsMb    = (($cova | ForEach-Object { $_.WorkingSet64 }) | Measure-Object -Sum).Sum / 1MB
    WebWsMb     = (($web | ForEach-Object { $_.WorkingSet64 }) | Measure-Object -Sum).Sum / 1MB
    CovaPrivMb  = (($cova | ForEach-Object { $_.PrivateMemorySize64 }) | Measure-Object -Sum).Sum / 1MB
    ProcessCount = $tree.Count
  }
}

$psi = [System.Diagnostics.ProcessStartInfo]::new($exePath)
$psi.UseShellExecute = $false
if ($Mock) {
  # Senaryo, ayar dosyasındaki developer.mockScenario değerinden (varsayılan: busy) gelir.
  $psi.Environment['COVA_MOCK'] = '1'
}
$proc = [System.Diagnostics.Process]::Start($psi)
Write-Host "Cova başlatıldı (PID $($proc.Id)). Isınma: $WarmupSeconds sn, ölçüm: $Seconds sn."

try {
  Start-Sleep -Seconds $WarmupSeconds
  if ($proc.HasExited) { throw "Cova ısınma sırasında kapandı (çıkış kodu $($proc.ExitCode))." }

  $samples = [System.Collections.Generic.List[object]]::new()
  $prev = Get-Sample $proc.Id
  for ($i = 0; $i -lt $Seconds; $i++) {
    Start-Sleep -Seconds 1
    if ($proc.HasExited) { throw "Cova ölçüm sırasında kapandı (çıkış kodu $($proc.ExitCode))." }
    $cur = Get-Sample $proc.Id
    $elapsed = ($cur.Time - $prev.Time).TotalSeconds
    $cpuPct = if ($elapsed -gt 0) { [math]::Max(0, ($cur.CpuSeconds - $prev.CpuSeconds) / $elapsed * 100) } else { 0 }
    $samples.Add([pscustomobject]@{
      CpuPctOneCore = [math]::Round($cpuPct, 2)
      CovaWsMb      = [math]::Round($cur.CovaWsMb, 1)
      WebView2WsMb  = [math]::Round($cur.WebWsMb, 1)
      TotalWsMb     = [math]::Round($cur.CovaWsMb + $cur.WebWsMb, 1)
      CovaPrivateMb = [math]::Round($cur.CovaPrivMb, 1)
      Processes     = $cur.ProcessCount
    })
    $prev = $cur
  }

  function Stat($name) {
    $m = $samples | Measure-Object -Property $name -Average -Maximum
    [pscustomobject]@{ Avg = [math]::Round($m.Average, 2); Max = [math]::Round($m.Maximum, 2) }
  }

  $report = [pscustomobject]@{
    exe            = $exePath
    mock           = [bool]$Mock
    seconds        = $Seconds
    warmupSeconds  = $WarmupSeconds
    logicalCores   = $cores
    cpuPctOneCore  = Stat 'CpuPctOneCore'
    covaWsMb       = Stat 'CovaWsMb'
    webView2WsMb   = Stat 'WebView2WsMb'
    totalWsMb      = Stat 'TotalWsMb'
    covaPrivateMb  = Stat 'CovaPrivateMb'
    processes      = ($samples | Select-Object -Last 1).Processes
    # ARCHITECTURE.md §16 / K12
    budget         = [pscustomobject]@{ covaPrivateMb = 50; totalWsMb = 120; cpuPctOneCore = 1.0 }
  }

  $dir = Split-Path -Parent $Out
  if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir | Out-Null }
  $report | ConvertTo-Json -Depth 4 | Set-Content -Path $Out -Encoding utf8

  $report | Select-Object mock, seconds, processes,
    @{ n = 'CPU % (ort/maks)'; e = { "$($_.cpuPctOneCore.Avg) / $($_.cpuPctOneCore.Max)" } },
    @{ n = 'Toplam WS MB (ort/maks)'; e = { "$($_.totalWsMb.Avg) / $($_.totalWsMb.Max)" } },
    @{ n = 'Cova WS MB'; e = { $_.covaWsMb.Avg } },
    @{ n = 'WebView2 WS MB'; e = { $_.webView2WsMb.Avg } },
    @{ n = 'Cova.exe özel bellek MB'; e = { $_.covaPrivateMb.Avg } } | Format-List
  Write-Host "Rapor yazıldı: $Out"
}
finally {
  if (-not $proc.HasExited) {
    # Yalnızca bu betiğin başlattığı süreç ağacını kapatır.
    & taskkill.exe /PID $proc.Id /T /F | Out-Null
  }
}
