; Instalador por usuario: no pide permisos de administrador. Se crea con instalador\crear.ps1

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Exe
  #define Exe "..\target\release\bknshot.exe"
#endif

[Setup]
AppId={{6E1B0E0B-2C0C-4B7E-9C1D-5A7F3B9D2E41}
AppName=bknshot
AppVersion={#Version}
AppVerName=bknshot {#Version}
VersionInfoVersion={#Version}
DefaultDirName={autopf}\bknshot
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DisableProgramGroupPage=yes
DisableDirPage=yes
LicenseFile=..\LICENSE
SetupIconFile=..\crates\app\assets\bknshot.ico
; En "Aplicaciones instaladas" solo el nombre: Windows ya muestra la versión debajo.
UninstallDisplayName=bknshot
UninstallDisplayIcon={app}\bknshot.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
; El programa no tiene ventanas y Windows tarda mucho en cerrarlo: se hace en [Code].
CloseApplications=no
OutputDir=..\dist
OutputBaseFilename=bknshot-{#Version}-setup

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.Startup=Abrir bknshot al iniciar sesión
en.Startup=Open bknshot at sign-in
es.PrintScreen=Usar Impr Pant para bknshot (en lugar de Recortes)
en.PrintScreen=Use Print Screen for bknshot (instead of Snipping Tool)

[Tasks]
Name: "inicio"; Description: "{cm:Startup}"
Name: "imprpant"; Description: "{cm:PrintScreen}"
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "bknshot.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\bknshot"; Filename: "{app}\bknshot.exe"
Name: "{autodesktop}\bknshot"; Filename: "{app}\bknshot.exe"; Tasks: escritorio

[Registry]
; El mismo valor que escribe Ajustes. Al desinstalar se quita, lo creara quien lo creara.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "bknshot"; ValueData: """{app}\bknshot.exe"" --background"; Tasks: inicio
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "bknshot"; Flags: uninsdeletevalue dontcreatekey
; Impr Pant: lo escriben esta casilla o Ajustes. Al desinstalar, Windows vuelve a su valor por defecto.
Root: HKCU; Subkey: "Control Panel\Keyboard"; ValueType: dword; ValueName: "PrintScreenKeyForSnippingEnabled"; ValueData: "0"; Tasks: imprpant
Root: HKCU; Subkey: "Control Panel\Keyboard"; ValueType: none; ValueName: "PrintScreenKeyForSnippingEnabled"; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\bknshot.exe"; Description: "{cm:LaunchProgram,bknshot}"; Flags: nowait postinstall skipifsilent

[Code]
{ Cierra solo la copia instalada, no otra que se use sin instalar. }
procedure CloseInstalled;
var
  Code: Integer;
  Path: String;
begin
  Path := ExpandConstant('{app}\bknshot.exe');
  StringChangeEx(Path, '''', '''''', True);
  Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -Command "Get-Process bknshot -ErrorAction Ignore | Where-Object Path -eq ''' + Path +
    ''' | ForEach-Object { $_.Kill(); [void]$_.WaitForExit(5000) }"',
    '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseInstalled;
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then
    CloseInstalled;
end;
