#ifndef AppVersion
  #define AppVersion "0.1.4"
#endif

[Setup]
AppId={{9B3A8F10-4D62-4C9E-A5E1-7C2F8D019A4B}
AppName=CantoInput
AppVersion={#AppVersion}
AppVerName=CantoInput {#AppVersion}
AppPublisher=CantoInput
AppPublisherURL=https://github.com/henrylokcw/CantoInput
AppSupportURL=https://github.com/henrylokcw/CantoInput/issues
AppUpdatesURL=https://github.com/henrylokcw/CantoInput/releases
DefaultDirName={autopf}\CantoInput
DefaultGroupName=CantoInput
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
OutputDir=..\dist
OutputBaseFilename=CantoInputSetup-x64
SetupIconFile=..\assets\CantoInput.ico
UninstallDisplayIcon={app}\CantoInput.ico
UninstallDisplayName=CantoInput (廣東話輸入法)
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=yes
MinVersion=10.0.19041

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
; Rust TSF IME DLL + compact binary dictionary + icons
Source: "..\target\release\CantoInput.dll"; DestDir: "{app}"; Flags: ignoreversion restartreplace uninsrestartdelete
Source: "..\assets\canto.dict"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\CantoInput.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\CantoMode.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\EngMode.ico"; DestDir: "{app}"; Flags: ignoreversion

; Full WinUI 3 Settings & Updater App (self-contained win-x64)
Source: "..\apps\CantoInput.Settings\publish\*"; DestDir: "{app}\Settings"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\CantoInput Settings"; Filename: "{app}\Settings\CantoInput.Settings.exe"; WorkingDir: "{app}\Settings"; IconFilename: "{app}\CantoInput.ico"; Comment: "Configure CantoInput Cantonese Input & Check for Updates"
Name: "{autoprograms}\CantoInput\CantoInput Settings"; Filename: "{app}\Settings\CantoInput.Settings.exe"; WorkingDir: "{app}\Settings"; IconFilename: "{app}\CantoInput.ico"
Name: "{autoprograms}\CantoInput\Uninstall CantoInput"; Filename: "{uninstallexe}"; IconFilename: "{app}\CantoInput.ico"

[Run]
; Grant Read & Execute to ALL APPLICATION PACKAGES so Windows 11 Search Bar, Start Menu, and UWP/AppContainer apps can load CantoInput.dll & canto.dict
Filename: "{sys}\icacls.exe"; Parameters: """{app}"" /grant ""*S-1-15-2-1:(OI)(CI)(RX)"" /grant ""*S-1-15-2-2:(OI)(CI)(RX)"" /T /Q"; Flags: runhidden; StatusMsg: "Configuring Windows 11 AppContainer permissions..."
; Register COM TSF IME + persist in Windows 11 taskbar language switcher across restarts
Filename: "{sys}\regsvr32.exe"; Parameters: "/s ""{app}\CantoInput.dll"""; StatusMsg: "Registering CantoInput (廣) with Windows 11..."
; Relaunch Settings interactively on normal install, or automatically after an in-app /UPDATE=1 upgrade
Filename: "{app}\Settings\CantoInput.Settings.exe"; Description: "Launch CantoInput Settings"; Flags: nowait postinstall runasoriginaluser skipifsilent
Filename: "{app}\Settings\CantoInput.Settings.exe"; Flags: nowait postinstall runasoriginaluser; Check: IsUpdateMode

[UninstallRun]
; Unregister TSF profile, categories, persistent language tray entry, and COM CLSID
Filename: "{sys}\regsvr32.exe"; Parameters: "/u /s ""{app}\CantoInput.dll"""; RunOnceId: "UnregisterCantoInputTSF"

[UninstallDelete]
; Zero leftovers: delete user config, learned word history, update cache, and install folder
Type: filesandordirs; Name: "{localappdata}\CantoInput"
Type: filesandordirs; Name: "{app}"

[Code]
var
  StoppedExplorer: Boolean;

function IsUpdateMode: Boolean;
begin
  Result := ExpandConstant('{param:UPDATE|0}') <> '0';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
  begin
    // Stop explorer.exe during upgrades so CantoInput.dll is unlocked and replaced immediately
    if FileExists(ExpandConstant('{app}\CantoInput.dll')) or IsUpdateMode then
    begin
      Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM explorer.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
      StoppedExplorer := True;
    end;
  end
  else if CurStep = ssPostInstall then
  begin
    // Restart explorer.exe as the normal desktop user so the updated DLL & taskbar 廣 icon take effect immediately
    if StoppedExplorer or IsUpdateMode then
    begin
      if not StoppedExplorer then
        Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM explorer.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
      ShellExecAsOriginalUser('', ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
    end;
  end;
end;
