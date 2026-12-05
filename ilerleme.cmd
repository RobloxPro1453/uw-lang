@echo off
rem UW ilerleme: docs/ROADMAP.md kutularindan hesaplar (docs/ILERLEME.md). Cift tikla ya da: ilerleme svg
if /I "%1"=="svg" (pwsh -NoProfile -File "%~dp0assetseadme\make-progress.ps1" -Svg) else (pwsh -NoProfile -File "%~dp0assetseadme\make-progress.ps1")
if "%1"=="" pause
