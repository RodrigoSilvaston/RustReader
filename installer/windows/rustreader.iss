; Script Inno Setup para RustReader (Windows)
#define MyAppName "RustReader"
#define MyAppVersion "0.1.3"
#define MyAppPublisher "RustReader Contributors"
#define MyAppURL "https://github.com/RodrigoSilvaston/RustReader"
#define MyAppExeName "rustreader.exe"

[Setup]
AppId={{8D6B2A1E-5C3A-4F8B-9D1C-2A7E4B6C9E01}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
DefaultDirName={localappdata}\Programs\RustReader
DefaultGroupName=RustReader
AllowNoIcons=yes
OutputDir=..\..\dist
OutputBaseFilename=RustReader-{#MyAppVersion}-InnoSetup
SetupIconFile=..\..\assets\icons\rustreader.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest

[Languages]
Name: "portuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "install_app"; Description: "Instalar o RustReader"; Flags: checkedonce
Name: "desktopicon"; Description: "Criar atalho na Área de Trabalho"; Flags: checkedonce
Name: "startmenuicon"; Description: "Criar atalho no Menu Iniciar"; Flags: checkedonce
Name: "associatepdf"; Description: "Definir o RustReader como o programa padrão para arquivos PDF"; Flags: unchecked

[Files]
Source: "..\..\target\x86_64-pc-windows-gnu\release\rustreader.exe"; DestDir: "{app}"; Tasks: install_app; Flags: ignoreversion
Source: "..\..\assets\icons\rustreader.ico"; DestDir: "{app}"; Tasks: install_app; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Tasks: install_app; Flags: ignoreversion

[Icons]
Name: "{group}\RustReader"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rustreader.ico"; Tasks: startmenuicon
Name: "{autodesktop}\RustReader"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\rustreader.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\.pdf"; ValueType: string; ValueName: ""; ValueData: "RustReader.PDF"; Flags: uninsdeletevalue; Tasks: associatepdf
Root: HKCU; Subkey: "Software\Classes\RustReader.PDF"; ValueType: string; ValueName: ""; ValueData: "Documento PDF (RustReader)"; Flags: uninsdeletekey; Tasks: associatepdf
Root: HKCU; Subkey: "Software\Classes\RustReader.PDF\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\rustreader.ico,0"; Tasks: associatepdf
Root: HKCU; Subkey: "Software\Classes\RustReader.PDF\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: associatepdf

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Abrir RustReader"; Flags: nowait postinstall skipifsilent
