; Inno Setup 6 script for the unified UWLANG + UW Studio Windows Installer.
; Installs uw-studio.exe, uw.exe, portable Python 2.7, and examples into %LOCALAPPDATA%\UW\bin
; without requiring administrator privileges, registers User PATH, and creates shortcuts.

#ifndef AppVersion
  #define AppVersion "0.3.1"
#endif
#ifndef AppTag
  #define AppTag "v0.3.1"
#endif
#ifndef SourceDir
  #error "SourceDir must be passed via /DSourceDir=..."
#endif
#ifndef RepoRoot
  #error "RepoRoot must be passed via /DRepoRoot=..."
#endif
#ifndef OutDir
  #error "OutDir must be passed via /DOutDir=..."
#endif

[Setup]
AppId={{B48D3C27-8E91-4F7A-9C35-2F1E7B8A9D04}}
AppName=UWLANG & UW Studio
AppVersion={#AppVersion}
AppVerName=UWLANG {#AppVersion}
AppPublisher=UWLANG
AppPublisherURL=https://github.com/RobloxPro1453/uw-lang
AppSupportURL=https://github.com/RobloxPro1453/uw-lang/issues
DefaultDirName={localappdata}\UW\bin
DefaultGroupName=UWLANG
DisableProgramGroupPage=yes
LicenseFile={#RepoRoot}\LICENSE
PrivilegesRequired=lowest
ChangesEnvironment=yes
OutputDir={#OutDir}
OutputBaseFilename=uw-{#AppTag}-setup
SetupIconFile={#RepoRoot}\assets\uwlang-logo.ico
UninstallDisplayIcon={app}\uw-studio.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "addpath"; Description: "PATH ortam degiskenine 'uw' ve 'uw studio' ekle / Add 'uw' to User PATH"; GroupDescription: "CLI & Terminal"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\UW Studio"; Filename: "{app}\uw-studio.exe"
Name: "{autoprograms}\Uninstall UWLANG"; Filename: "{uninstallexe}"
Name: "{autodesktop}\UW Studio"; Filename: "{app}\uw-studio.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\uw-studio.exe"; Description: "{cm:LaunchProgram,UW Studio}"; Flags: nowait postinstall skipifsilent

[Code]
const
  EnvironmentKey = 'Environment';

function NormalizeDir(S: string): string;
begin
  Result := Trim(S);
  while (Length(Result) > 0) and (Result[Length(Result)] = '\') do
    Delete(Result, Length(Result), 1);
  Result := Uppercase(Result);
end;

procedure EnvAddPath(DirToAdd: string);
var
  Paths, Entry, Target, Remainder, Cleaned: string;
  SepPos: Integer;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths) then
    Paths := '';

  Target := NormalizeDir(DirToAdd);
  Remainder := Paths;
  Cleaned := '';

  // Remove any existing occurrence so {app} is always PREPENDED to the front of User PATH
  // (preventing stale copies such as %USERPROFILE%\.cargo\bin\uw.exe from shadowing it).
  while Length(Remainder) > 0 do
  begin
    SepPos := Pos(';', Remainder);
    if SepPos > 0 then
    begin
      Entry := Copy(Remainder, 1, SepPos - 1);
      Delete(Remainder, 1, SepPos);
    end
    else
    begin
      Entry := Remainder;
      Remainder := '';
    end;
    if (Length(Trim(Entry)) > 0) and (NormalizeDir(Entry) <> Target) then
    begin
      if Length(Cleaned) > 0 then
        Cleaned := Cleaned + ';';
      Cleaned := Cleaned + Trim(Entry);
    end;
  end;

  if Length(Cleaned) > 0 then
    Paths := DirToAdd + ';' + Cleaned
  else
    Paths := DirToAdd;
  RegWriteExpandStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths);
end;

procedure CleanupLegacyCargoShadow();
var
  LegacyUw: string;
begin
  LegacyUw := ExpandConstant('{%USERPROFILE}\.cargo\bin\uw.exe');
  if FileExists(LegacyUw) then
    DeleteFile(LegacyUw);
end;

procedure EnvRemovePath(DirToRemove: string);
var
  Paths, Entry, Target, Remainder, Updated: string;
  SepPos: Integer;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths) then
    Exit;

  Target := NormalizeDir(DirToRemove);
  Remainder := Paths;
  Updated := '';

  while Length(Remainder) > 0 do
  begin
    SepPos := Pos(';', Remainder);
    if SepPos > 0 then
    begin
      Entry := Copy(Remainder, 1, SepPos - 1);
      Delete(Remainder, 1, SepPos);
    end
    else
    begin
      Entry := Remainder;
      Remainder := '';
    end;
    if (Length(Trim(Entry)) > 0) and (NormalizeDir(Entry) <> Target) then
    begin
      if Length(Updated) > 0 then
        Updated := Updated + ';';
      Updated := Updated + Entry;
    end;
  end;

  RegWriteExpandStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Updated);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    CleanupLegacyCargoShadow();
    if WizardIsTaskSelected('addpath') then
      EnvAddPath(ExpandConstant('{app}'));
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    EnvRemovePath(ExpandConstant('{app}'));
end;
