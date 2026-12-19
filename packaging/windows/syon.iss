; Instalador de SYON para Windows (diseño 020). Lo compila `cargo xtask package`, que define AppVersion, RepoDir,
; StageDir, OutputDir, ModelName, ModelUrl y ModelScript.
#ifndef AppVersion
  #error Usa cargo xtask package
#endif

[Setup]
AppId={{6F1C2B6E-8E0A-4C55-9C5E-2D1B0E7A5A41}
AppName=SYON
AppVersion={#AppVersion}
AppPublisher=Andro2k
AppPublisherURL=https://github.com/Andro2k/SYON
DefaultDirName={autopf}\SYON
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename=SYON-{#AppVersion}-setup
SetupIconFile={#RepoDir}\assets\icons\syon.ico
UninstallDisplayIcon={app}\syon.exe
LicenseFile={#RepoDir}\LICENSE
InfoBeforeFile={#RepoDir}\docs\LICENSE-OpenRAIL-M.txt
Compression=lzma2
SolidCompression=yes
WizardStyle=modern dynamic
DisableWelcomePage=no
; Imágenes propias, todas opcionales: si falta una, se usa la de Inno Setup (ver images/README.md).
#define Images RepoDir + "\packaging\windows\images\"
; Con `modern dynamic`, el modo oscuro de Windows usa las variantes DynamicDark y, si faltan, las imágenes de Inno Setup.
#if FileExists(Images + "lateral.png")
WizardImageFile={#Images}lateral.png
WizardImageFileDynamicDark={#Images}lateral.png
#endif
#if FileExists(Images + "icono.png")
WizardSmallImageFile={#Images}icono.png
WizardSmallImageFileDynamicDark={#Images}icono.png
#endif
#if FileExists(Images + "fondo-claro.png")
WizardBackImageFile={#Images}fondo-claro.png
#endif
#if FileExists(Images + "fondo-oscuro.png")
WizardBackImageFileDynamicDark={#Images}fondo-oscuro.png
#endif
CloseApplications=yes

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\SYON"; Filename: "{app}\syon.exe"
Name: "{autodesktop}\SYON"; Filename: "{app}\syon.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\syon.exe"; Description: "{cm:LaunchProgram,SYON}"; Flags: nowait postinstall skipifsilent
; Una actualización se lanza en silencio desde SYON: al terminar se vuelve a abrir.
Filename: "{app}\syon.exe"; Flags: nowait skipifnotsilent

[UninstallDelete]
; El modelo de voz lo copia el código, así que hay que borrarlo aquí. Los datos de ~/.SYON se conservan.
Type: filesandordirs; Name: "{app}\resources"

[Code]
var
  DownloadPage: TDownloadWizardPage;
  Pending: TStringList;

function ModelDir: String;
begin
  Result := ExpandConstant('{app}\resources\tts\{#ModelName}');
end;

{ Pone en la cola solo lo que falta: una actualización no vuelve a bajar el modelo. }
procedure AddModelFile(Name, Sha256: String);
begin
  if not FileExists(ModelDir + '\' + Name) then
  begin
    DownloadPage.Add('{#ModelUrl}/' + Name, Name, Sha256);
    Pending.Add(Name);
  end;
end;

#include ModelScript

{ Hay una instalación de SYON de este usuario o de todos: esta ejecución es una actualización. }
function IsUpgrade: Boolean;
var
  Key: String;
begin
  Key := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F1C2B6E-8E0A-4C55-9C5E-2D1B0E7A5A41}_is1';
  Result := RegKeyExists(HKCU, Key) or RegKeyExists(HKLM, Key);
end;

{ Una actualización no repite la bienvenida, la licencia ni las preguntas: muestra solo el avance. }
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := IsUpgrade and
    ((PageID = wpWelcome) or (PageID = wpLicense) or (PageID = wpInfoBefore) or
     (PageID = wpSelectDir) or (PageID = wpSelectTasks) or (PageID = wpReady));
end;

procedure InitializeWizard;
begin
  DownloadPage := CreateDownloadPage(SetupMessage(msgWizardPreparing), SetupMessage(msgPreparingDesc), nil);
  Pending := TStringList.Create;
end;

{ Un fallo de descarga no impide instalar: SYON queda sin voz y otra ejecución la completa. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  DownloadPage.Clear;
  Pending.Clear;
  ListModelFiles;
  if Pending.Count = 0 then
    exit;
  DownloadPage.Show;
  try
    try
      DownloadPage.Download;
    except
      Log('voz: ' + GetExceptionMessage);
      SuppressibleMsgBox('No se pudo descargar la voz. SYON se instalará sin ella; ejecuta otra vez el instalador para completarla.',
        mbInformation, MB_OK, IDOK);
    end;
  finally
    DownloadPage.Hide;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  I: Integer;
  Source: String;
begin
  if (CurStep <> ssPostInstall) or (Pending.Count = 0) then
    exit;
  ForceDirectories(ModelDir);
  for I := 0 to Pending.Count - 1 do
  begin
    Source := ExpandConstant('{tmp}\') + Pending[I];
    if FileExists(Source) then
      if not CopyFile(Source, ModelDir + '\' + Pending[I], False) then
        Log('voz: no se pudo copiar ' + Pending[I]);
  end;
end;
