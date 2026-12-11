; Steflix Studio — installer (Inno Setup 6)
; Installa programma, codec e plugin (cartella tools) per l'utente corrente, senza permessi di amministratore.

#define AppName "Steflix Studio"
#ifndef AppVer
  #define AppVer "1.0.3"
#endif
#define AppExe "Steflix Studio.exe"

[Setup]
AppId={{83AE9E82-B9C3-46CB-BBA0-31D8265C2838}
AppName={#AppName}
AppVersion={#AppVer}
AppVerName={#AppName} {#AppVer}
AppPublisher=Steflix
AppCopyright=© 2026 Steflix
VersionInfoVersion={#AppVer}
VersionInfoDescription={#AppName} — installazione
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..
OutputBaseFilename=SteflixStudio-Setup-{#AppVer}
SetupIconFile=..\icons\icon.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
WizardImageFile=sidebar.bmp,sidebar2x.bmp
WizardSmallImageFile=small.bmp,small2x.bmp
WizardImageStretch=yes
Compression=lzma2/ultra64
SolidCompression=yes
LZMANumBlockThreads=8
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=no

[Languages]
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"

[Messages]
it.WelcomeLabel2=Verrà installato [name/ver] sul computer.%n%nInsieme al programma vengono installati codec e plugin: ffmpeg, NVEncC, QSVEncC, VCEEncC, x264, x265, SVT-AV1, MKVToolNix, dovi_tool, hdr10plus_tool e VapourSynth con i plugin.%n%nI profili e le impostazioni esistenti vengono mantenuti.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\obsidianrip.exe"; DestDir: "{app}"; DestName: "{#AppExe}"; Flags: ignoreversion
Source: "..\tools\*"; DestDir: "{app}\tools"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\README.md"; DestDir: "{app}"; DestName: "LEGGIMI.md"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{group}\Disinstalla {#AppName}"; Filename: "{uninstallexe}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; anche i codec e plugin aggiornati in seguito
Type: filesandordirs; Name: "{app}\tools"

[Code]
function WebView2Installed: Boolean;
var
  v: String;
begin
  Result :=
    RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', v) or
    RegQueryStringValue(HKCU, 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', v) or
    RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', v);
  Result := Result and (v <> '') and (v <> '0.0.0.0');
end;

function InitializeSetup: Boolean;
begin
  Result := True;
  if not WebView2Installed then
    MsgBox('Attenzione: su questo PC non risulta installato Microsoft Edge WebView2, necessario per l''interfaccia di Steflix Studio.' + #13#10 +
           'Su Windows 10 e 11 di solito è già presente; se il programma non si apre, installalo da https://go.microsoft.com/fwlink/p/?LinkId=2124703',
           mbInformation, MB_OK);
end;
