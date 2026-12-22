# Novanner by TonyMorony: migracion desde Norbanner ft TonyMorony.
# Fases: DetectAutostart | DetectNovannerAutostart | Migrate | RemoveFt | RemoveNovannerTasks
# Regla de oro: Migrate copia y verifica ANTES de que el instalador borre
# nada del ft. Si algo falla, sale con codigo 1 y el ft queda intacto.
# Nunca toca el Norbanner original (carpetas, registro y tareas suyas
# tienen otros nombres exactos).
param(
    [Parameter(Mandatory = $true)][string]$Phase,
    [string]$OldConfig = "",
    [string]$NewConfig = "",
    [string]$OldLocal = "",
    [string]$NewLocal = ""
)

$ErrorActionPreference = "Stop"

function Get-RunValue([string]$Name) {
    try {
        return (Get-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name $Name -ErrorAction Stop).$Name
    } catch { return $null }
}

function Remove-RunValue([string]$Name) {
    try {
        Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name $Name -ErrorAction Stop
    } catch { }
}

function Get-TasksLike([string]$Prefix) {
    try {
        return @(Get-ScheduledTask -ErrorAction Stop | Where-Object { $_.TaskName -like "$Prefix*" })
    } catch { return @() }
}

switch ($Phase) {
    "DetectAutostart" {
        $enabled = $false
        if (Get-RunValue "NorbannerFtTonyMorony") { $enabled = $true }
        try {
            $marker = (Get-ItemProperty -Path "HKCU:\Software\NorbannerFtTonyMorony" -Name "Autostart" -ErrorAction Stop).Autostart
            if ($marker -eq 1) { $enabled = $true }
        } catch { }
        foreach ($task in (Get-TasksLike "Norbanner ft TonyMorony")) {
            if ($task.State -ne "Disabled") { $enabled = $true }
        }
        if ($enabled) { exit 0 } else { exit 3 }
    }
    "DetectNovannerAutostart" {
        # 0.8.5: ajuste propio de Novanner antes de instalar encima.
        # 0 = encendido (marcador 1, o sin marcador pero con tarea/Run
        #     existentes, aunque un tercero los haya deshabilitado);
        # 4 = apagado a proposito en Configuracion (marcador 0): el
        #     instalador NO lo reactiva; 3 = sin ajuste previo.
        $marker = $null
        try {
            $marker = (Get-ItemProperty -Path "HKCU:\Software\NovannerByTonyMorony" -Name "Autostart" -ErrorAction Stop).Autostart
        } catch { }
        if ($marker -eq 0) { exit 4 }
        if ($marker -eq 1) { exit 0 }
        if (Get-RunValue "Novanner by TonyMorony") { exit 0 }
        foreach ($task in (Get-TasksLike "Novanner by TonyMorony")) { exit 0 }
        exit 3
    }
    "RemoveFt" {
        foreach ($task in (Get-TasksLike "Norbanner ft TonyMorony")) {
            try { Unregister-ScheduledTask -TaskName $task.TaskName -TaskPath $task.TaskPath -Confirm:$false -ErrorAction Stop } catch { }
        }
        Remove-RunValue "NorbannerFtTonyMorony"
        exit 0
    }
    "RemoveNovannerTasks" {
        foreach ($task in (Get-TasksLike "Novanner by TonyMorony")) {
            try { Unregister-ScheduledTask -TaskName $task.TaskName -TaskPath $task.TaskPath -Confirm:$false -ErrorAction Stop } catch { }
        }
        Remove-RunValue "Novanner by TonyMorony"
        exit 0
    }
    "Migrate" {
        $pairs = @(
            @{ Old = $OldConfig; New = $NewConfig },
            @{ Old = $OldLocal; New = $NewLocal }
        )
        foreach ($pair in $pairs) {
            $old = $pair.Old; $new = $pair.New
            if (-not $old -or -not (Test-Path -LiteralPath $old)) { continue }
            New-Item -ItemType Directory -Force -Path $new | Out-Null

            # Respaldo de la config critica antes de copiar/reescribir.
            if ($old -eq $OldConfig) {
                $backup = Join-Path $new "respaldo-migracion-ft"
                $shell = Join-Path $old "shell.json"
                if ((Test-Path -LiteralPath $shell) -and -not (Test-Path -LiteralPath (Join-Path $backup "shell.json"))) {
                    New-Item -ItemType Directory -Force -Path $backup | Out-Null
                    Copy-Item -LiteralPath $shell -Destination (Join-Path $backup "shell.json")
                }
                $pluginsOld = Join-Path $old "plugins"
                if (Test-Path -LiteralPath $pluginsOld) {
                    Get-ChildItem -LiteralPath $pluginsOld -Directory | ForEach-Object {
                        $cfg = Join-Path $_.FullName "config.json"
                        $targetDir = Join-Path $backup (Join-Path "plugins" $_.Name)
                        if ((Test-Path -LiteralPath $cfg) -and -not (Test-Path -LiteralPath (Join-Path $targetDir "config.json"))) {
                            New-Item -ItemType Directory -Force -Path $targetDir | Out-Null
                            Copy-Item -LiteralPath $cfg -Destination (Join-Path $targetDir "config.json")
                        }
                        $inst = Join-Path $_.FullName "instancias"
                        if (Test-Path -LiteralPath $inst) {
                            $instTarget = Join-Path $targetDir "instancias"
                            New-Item -ItemType Directory -Force -Path $instTarget | Out-Null
                            & robocopy $inst $instTarget /E /XC /XN /XO /NFL /NDL /NJH /NJS /NP | Out-Null
                            if ($LASTEXITCODE -ge 8) { throw "respaldo de instancias fallo ($LASTEXITCODE)" }
                        }
                    }
                }
            }

            # Copia completa sin sobrescribir lo que Novanner ya tenga vivo:
            # /XC /XN /XO = solo archivos que no existen en destino.
            & robocopy $old $new /E /XC /XN /XO /XD "respaldo-migracion-ft" /NFL /NDL /NJH /NJS /NP | Out-Null
            if ($LASTEXITCODE -ge 8) { throw "copia de $old a $new fallo ($LASTEXITCODE)" }

            # Verificacion: todo archivo del ft existe ahora en Novanner.
            $missing = @()
            Get-ChildItem -LiteralPath $old -Recurse -File | ForEach-Object {
                $rel = $_.FullName.Substring($old.Length).TrimStart('\')
                if (-not (Test-Path -LiteralPath (Join-Path $new $rel))) { $missing += $rel }
            }
            if ($missing.Count -gt 0) {
                throw "migracion incompleta, faltan: $($missing -join ', ')"
            }
            if ($old -eq $OldConfig) {
                $oldShell = Join-Path $old "shell.json"
                $newShell = Join-Path $new "shell.json"
                if ((Test-Path -LiteralPath $oldShell) -and -not (Test-Path -LiteralPath $newShell)) {
                    throw "shell.json no llego a Novanner"
                }
            }

            # Reescribir referencias absolutas en configs de texto migradas.
            Get-ChildItem -LiteralPath $new -Recurse -File |
                Where-Object {
                    $_.Extension -in ".json", ".txt", ".html", ".md", ".ini", ".cfg", ".xml" -and
                    $_.Length -lt 2000000 -and
                    $_.FullName -notmatch '\\webview\\' -and
                    $_.FullName -notmatch '\\respaldo-migracion-ft\\'
                } |
                ForEach-Object {
                    try {
                        $text = [IO.File]::ReadAllText($_.FullName)
                        $rewritten = $text.Replace("NorbannerFtTonyMorony", "Novanner").
                            Replace("norbanner-ft-settings.exe", "novanner-settings.exe").
                            Replace("norbanner-ft.exe", "novanner.exe")
                        if ($rewritten -ne $text) { [IO.File]::WriteAllText($_.FullName, $rewritten) }
                    } catch { }
                }
        }
        exit 0
    }
    default { exit 2 }
}
