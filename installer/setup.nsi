Unicode true
!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"

!define PRODUCT "Markdown Rust"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\MarkdownRust"
!define PROG_ID "MarkdownRust.Document"

Name "${PRODUCT}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Markdown Rust"
RequestExecutionLevel user
SetCompressor /SOLID zlib
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "FileDescription" "Markdown Rust Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT license"
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"

Var Selection
Var Dialog
Var Updating
Var Reinstall
Var OpenSettings
Var Type0
Var Type1
Var Type2
Var Type3
Var Type4
Var Type5
Var Type6
Var Type7
Var Type8
Var Type9
Var Type10

!define MUI_ABORTWARNING
!define MUI_LANGDLL_ALLLANGUAGES
!define MUI_LANGDLL_WINDOWTITLE "Markdown Rust"
!define MUI_LANGDLL_INFO "Choose the setup language / Escolha o idioma / Elige el idioma:"
!define MUI_PAGE_CUSTOMFUNCTION_PRE WelcomePre
!insertmacro MUI_PAGE_WELCOME
Page custom AssociationsPage ReadSelection
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!define MUI_FINISHPAGE_RUN_TEXT "$(DesktopShortcut)"
!define MUI_FINISHPAGE_RUN_FUNCTION CreateDesktopShortcut
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(DefaultApps)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION ShowDefaultApps
!define MUI_PAGE_CUSTOMFUNCTION_SHOW FinishShow
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "Spanish"

LangString TypesTitle ${LANG_ENGLISH} "File associations"
LangString TypesTitle ${LANG_PORTUGUESEBR} "Associações de arquivos"
LangString TypesTitle ${LANG_SPANISH} "Asociaciones de archivos"
LangString TypesHelp ${LANG_ENGLISH} "Choose file types to offer Markdown Rust for (with the official document icon when active). Windows requires confirming the default app in Settings. Previous defaults stay unchanged until you confirm. You can uncheck every box."
LangString TypesHelp ${LANG_PORTUGUESEBR} "Escolha os tipos de arquivo para oferecer o Markdown Rust (com o ícone oficial de documento quando ativo). O Windows exige confirmar o aplicativo padrão nas Configurações. Os padrões anteriores são mantidos até você confirmar. Você pode desmarcar todas as caixas."
LangString TypesHelp ${LANG_SPANISH} "Elige los tipos de archivo para ofrecer Markdown Rust (con el icono oficial de documento cuando esté activo). Windows exige confirmar la aplicación predeterminada en Configuración. Los valores anteriores se mantienen hasta que confirmes. Puedes desmarcar todas las casillas."
LangString TypesExisting ${LANG_ENGLISH} "Setup adds selected types and keeps previous registrations."
LangString TypesExisting ${LANG_PORTUGUESEBR} "O instalador adiciona os tipos selecionados e mantém os registros anteriores."
LangString TypesExisting ${LANG_SPANISH} "El instalador añade los tipos seleccionados y conserva los registros anteriores."
LangString DesktopShortcut ${LANG_ENGLISH} "Create desktop shortcut"
LangString DesktopShortcut ${LANG_PORTUGUESEBR} "Criar atalho na área de trabalho"
LangString DesktopShortcut ${LANG_SPANISH} "Crear acceso directo en el escritorio"
LangString DesktopConflict ${LANG_ENGLISH} "A shortcut named $\"Markdown Rust$\" already exists on the desktop and points to another target. Setup left it unchanged."
LangString DesktopConflict ${LANG_PORTUGUESEBR} "Já existe um atalho chamado $\"Markdown Rust$\" na área de trabalho apontando para outro destino. O instalador não o alterou."
LangString DesktopConflict ${LANG_SPANISH} "Ya existe un acceso directo llamado $\"Markdown Rust$\" en el escritorio que apunta a otro destino. El instalador no lo modificó."
LangString StartMenuConflict ${LANG_ENGLISH} "A Start menu shortcut named $\"Markdown Rust$\" already exists and points to another target. Setup left it unchanged."
LangString StartMenuConflict ${LANG_PORTUGUESEBR} "Já existe um atalho chamado $\"Markdown Rust$\" no menu Iniciar apontando para outro destino. O instalador não o alterou."
LangString StartMenuConflict ${LANG_SPANISH} "Ya existe un acceso directo llamado $\"Markdown Rust$\" en el menú Inicio que apunta a otro destino. El instalador no lo modificó."
LangString DefaultApps ${LANG_ENGLISH} "Open Markdown Rust in Windows Default apps to confirm your defaults"
LangString DefaultApps ${LANG_PORTUGUESEBR} "Abrir o Markdown Rust nos aplicativos padrão do Windows para confirmar"
LangString DefaultApps ${LANG_SPANISH} "Abrir Markdown Rust en las aplicaciones predeterminadas de Windows para confirmar"
LangString CloseApp ${LANG_ENGLISH} "Close Markdown Rust and run Setup again. Setup could not replace the application file."
LangString CloseApp ${LANG_PORTUGUESEBR} "Feche o Markdown Rust e execute o instalador novamente. Não foi possível substituir o aplicativo."
LangString CloseApp ${LANG_SPANISH} "Cierra Markdown Rust y vuelve a ejecutar el instalador. No se pudo reemplazar la aplicación."
LangString RemoveClose ${LANG_ENGLISH} "Close Markdown Rust and run the uninstaller again."
LangString RemoveClose ${LANG_PORTUGUESEBR} "Feche o Markdown Rust e execute o desinstalador novamente."
LangString RemoveClose ${LANG_SPANISH} "Cierra Markdown Rust y vuelve a ejecutar el desinstalador."
LangString FilesFailed ${LANG_ENGLISH} "Setup could not finish writing the installation files. Check disk space and permissions, then run Setup again."
LangString FilesFailed ${LANG_PORTUGUESEBR} "O instalador não conseguiu gravar todos os arquivos. Confira o espaço e as permissões e tente novamente."
LangString FilesFailed ${LANG_SPANISH} "El instalador no pudo escribir todos los archivos. Revisa el espacio y los permisos y vuelve a intentarlo."
LangString TypesFailed ${LANG_ENGLISH} "Some file types could not be registered. You can retry in Markdown Rust Preferences."
LangString TypesFailed ${LANG_PORTUGUESEBR} "Não foi possível registrar alguns tipos. Você pode tentar nas Preferências do Markdown Rust."
LangString TypesFailed ${LANG_SPANISH} "No se pudo registrar algún tipo. Puedes reintentar en Preferencias de Markdown Rust."
LangString X64Only ${LANG_ENGLISH} "Markdown Rust requires Windows x64."
LangString X64Only ${LANG_PORTUGUESEBR} "O Markdown Rust requer Windows x64."
LangString X64Only ${LANG_SPANISH} "Markdown Rust requiere Windows x64."

!macro Checkbox IDX EXT BIT X Y
    ${NSD_CreateCheckbox} ${X}u ${Y}u 94u 13u "${EXT}"
    Pop $Type${IDX}
    IntOp $0 $Selection & ${BIT}
    ${If} $0 <> 0
        ${NSD_Check} $Type${IDX}
    ${EndIf}
!macroend

!macro ReadCheck IDX BIT
    ${NSD_GetState} $Type${IDX} $0
    ${If} $0 == ${BST_CHECKED}
        IntOp $Selection $Selection | ${BIT}
    ${EndIf}
!macroend

; OUT becomes 0 for a shortcut to this program, 1 when there is none, and 2 for any other answer, also when the
; check could not run or ended badly: only 0 and 1 let Setup touch the file.
!macro ShortcutState OUT LINK
    StrCpy ${OUT} 2
    ExecWait '"$INSTDIR\MarkdownRust.exe" --shortcut-owned "${LINK}" "$INSTDIR\MarkdownRust.exe"' ${OUT}
    ${If} ${OUT} <> 0
    ${AndIf} ${OUT} <> 1
        StrCpy ${OUT} 2
    ${EndIf}
!macroend

; Creates the shortcut only where there is none. One that is already ours stays as the person left it, with its
; hotkey, icon and options. Leaves the error flag set when it could not be created.
!macro CreateOwnShortcut LINK CONFLICT
    !insertmacro ShortcutState $0 "${LINK}"
    ClearErrors
    ${If} $0 == 1
        CreateShortcut "${LINK}" "$INSTDIR\MarkdownRust.exe" "" "$INSTDIR\MarkdownRust.exe" 0
    ${ElseIf} $0 == 2
        MessageBox MB_OK|MB_ICONEXCLAMATION "${CONFLICT}" /SD IDOK
    ${EndIf}
!macroend

Function .onInit
    SetRegView 64
    SetShellVarContext current
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Markdown Rust"
    StrCpy $Selection 1
    StrCpy $Updating 0
    StrCpy $OpenSettings 0
    StrCpy $Reinstall 0
    IfFileExists "$INSTDIR\markdown-rust-installed" 0 language
    StrCpy $Reinstall 1
    StrCpy $Selection 0
language:
    ReadRegDWORD $0 HKCU "${UNINSTALL_KEY}" "SetupLanguage"
    ${If} $0 != ""
        StrCpy $LANGUAGE $0
    ${EndIf}
    ${GetParameters} $0
    ${If} $0 == "--updated"
        StrCpy $Updating 1
        StrCpy $Selection 0
        ${If} $Reinstall == 0
            Abort
        ${EndIf}
    ${Else}
        IfSilent no_types
        !insertmacro MUI_LANGDLL_DISPLAY
        Goto check_arch
no_types:
        StrCpy $Selection 0
    ${EndIf}
check_arch:
    ${IfNot} ${IsNativeAMD64}
        MessageBox MB_OK|MB_ICONSTOP "$(X64Only)" /SD IDOK
        Abort
    ${EndIf}
FunctionEnd

Function WelcomePre
    ${If} $Updating == 1
        Abort
    ${EndIf}
FunctionEnd

Function AssociationsPage
    ${If} $Updating == 1
        Abort
    ${EndIf}
    !insertmacro MUI_HEADER_TEXT "$(TypesTitle)" "$(TypesExisting)"
    nsDialogs::Create 1018
    Pop $Dialog
    ${If} $Dialog == error
        StrCpy $Selection 0
        Abort
    ${EndIf}
    ${NSD_CreateLabel} 0 0 100% 38u "$(TypesHelp)"
    Pop $0
    !insertmacro Checkbox 0 ".md" 1 0 42
    !insertmacro Checkbox 1 ".markdown" 2 0 57
    !insertmacro Checkbox 2 ".mdown" 4 0 72
    !insertmacro Checkbox 3 ".mkd" 8 0 87
    !insertmacro Checkbox 4 ".mkdn" 16 0 102
    !insertmacro Checkbox 5 ".txt" 32 0 117
    !insertmacro Checkbox 6 ".text" 64 104 42
    !insertmacro Checkbox 7 ".log" 128 104 57
    !insertmacro Checkbox 8 ".ini" 256 104 72
    !insertmacro Checkbox 9 ".cfg" 512 104 87
    !insertmacro Checkbox 10 ".conf" 1024 104 102
    nsDialogs::Show
FunctionEnd

Function ReadSelection
    StrCpy $Selection 0
    !insertmacro ReadCheck 0 1
    !insertmacro ReadCheck 1 2
    !insertmacro ReadCheck 2 4
    !insertmacro ReadCheck 3 8
    !insertmacro ReadCheck 4 16
    !insertmacro ReadCheck 5 32
    !insertmacro ReadCheck 6 64
    !insertmacro ReadCheck 7 128
    !insertmacro ReadCheck 8 256
    !insertmacro ReadCheck 9 512
    !insertmacro ReadCheck 10 1024
FunctionEnd

Function CreateDesktopShortcut
    !insertmacro CreateOwnShortcut "$DESKTOP\Markdown Rust.lnk" "$(DesktopConflict)"
    ${If} ${Errors}
        MessageBox MB_OK|MB_ICONEXCLAMATION "$(FilesFailed)" /SD IDOK
    ${EndIf}
FunctionEnd

Function ShowDefaultApps
    ExecShell "open" "ms-settings:defaultapps?registeredAppUser=Markdown%20Rust"
FunctionEnd

Function FinishShow
    ${If} $Updating == 1
        ShowWindow $mui.FinishPage.Run ${SW_HIDE}
    ${EndIf}
    ${If} $OpenSettings == 0
        ShowWindow $mui.FinishPage.ShowReadme ${SW_HIDE}
    ${EndIf}
FunctionEnd

Section "Markdown Rust"
    SetOutPath "$INSTDIR"
    ClearErrors
    File /oname=MarkdownRust.new.exe "${APP_EXE}"
    IfErrors files_failed
    StrCpy $2 0
replace_app:
    System::Call 'kernel32::MoveFileExW(w "$INSTDIR\MarkdownRust.new.exe", w "$INSTDIR\MarkdownRust.exe", i 9)i.r0'
    ${If} $0 == 0
        ${If} $Updating == 1
        ${AndIf} $2 < 60
            IntOp $2 $2 + 1
            Sleep 500
            Goto replace_app
        ${EndIf}
        Delete "$INSTDIR\MarkdownRust.new.exe"
        MessageBox MB_OK|MB_ICONSTOP "$(CloseApp)" /SD IDOK
        SetErrorLevel 1
        Abort
    ${EndIf}

    ClearErrors
    File /oname=LICENSE "${ROOT}\LICENSE"
    File /oname=THIRD_PARTY_NOTICES.md "${ROOT}\THIRD_PARTY_NOTICES.md"
    File /oname=THIRD_PARTY_CRATES.txt "${ROOT}\THIRD_PARTY_CRATES.txt"
    File /oname=THIRD_PARTY_LICENSES.zip "${LICENSES}"
    File /oname=NSIS-LICENSE.txt "${NSIS_LICENSE}"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    IfErrors files_failed

    ${If} $Reinstall == 0
        StrCpy $0 "en"
        ${If} $LANGUAGE == ${LANG_PORTUGUESEBR}
            StrCpy $0 "pt"
        ${ElseIf} $LANGUAGE == ${LANG_SPANISH}
            StrCpy $0 "es"
        ${EndIf}
        FileOpen $1 "$INSTDIR\markdown-rust-language" w
        IfErrors files_failed
        FileWrite $1 $0
        FileClose $1
        IfErrors files_failed
    ${EndIf}
    System::Call 'kernel32::GetSystemTimeAsFileTime(*l .r0)'
    FileOpen $1 "$INSTDIR\markdown-rust-installed" w
    IfErrors files_failed
    FileWrite $1 $0
    FileClose $1
    IfErrors files_failed

    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\MarkdownRust.exe,0"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "SetupLanguage" $LANGUAGE
    !insertmacro CreateOwnShortcut "$SMPROGRAMS\Markdown Rust.lnk" "$(StartMenuConflict)"
    IfErrors files_failed

    ${If} $Selection <> 0
        ExecWait '"$INSTDIR\MarkdownRust.exe" --setup-register $Selection' $0
        ${If} ${Errors}
        ${OrIf} $0 <> 0
            MessageBox MB_OK|MB_ICONEXCLAMATION "$(TypesFailed)" /SD IDOK
        ${Else}
            StrCpy $OpenSettings 1
        ${EndIf}
    ${EndIf}
    Goto done
files_failed:
    Delete "$INSTDIR\MarkdownRust.new.exe"
    MessageBox MB_OK|MB_ICONSTOP "$(FilesFailed)" /SD IDOK
    SetErrorLevel 1
    Abort
done:
SectionEnd

Function un.onInit
    SetRegView 64
    SetShellVarContext current
    ReadRegDWORD $0 HKCU "${UNINSTALL_KEY}" "SetupLanguage"
    ${If} $0 != ""
        StrCpy $LANGUAGE $0
    ${EndIf}
    ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "InstallLocation"
    ${If} $0 != $INSTDIR
        Abort
    ${EndIf}
FunctionEnd

!macro ForgetType EXT
    DeleteRegValue HKCU "Software\Classes\${EXT}\OpenWithProgids" "${PROG_ID}"
!macroend

Section "Uninstall"
    IfFileExists "$INSTDIR\MarkdownRust.exe" 0 remove
    ; Only the program can read the shortcuts, so it answers before it goes. Nothing is removed until it is gone.
    !insertmacro ShortcutState $1 "$DESKTOP\Markdown Rust.lnk"
    !insertmacro ShortcutState $2 "$SMPROGRAMS\Markdown Rust.lnk"
    StrCpy $3 0
remove_app:
    ; Windows refuses to delete a program that is open. It would let it be renamed.
    Delete "$INSTDIR\MarkdownRust.exe"
    IfFileExists "$INSTDIR\MarkdownRust.exe" 0 remove_shortcuts
    ${If} $3 < 10
        IntOp $3 $3 + 1
        Sleep 200
        Goto remove_app
    ${EndIf}
    MessageBox MB_OK|MB_ICONSTOP "$(RemoveClose)" /SD IDOK
    SetErrorLevel 1
    Abort
remove_shortcuts:
    ${If} $1 == 0
        Delete "$DESKTOP\Markdown Rust.lnk"
    ${EndIf}
    ${If} $2 == 0
        Delete "$SMPROGRAMS\Markdown Rust.lnk"
    ${EndIf}
remove:
    !insertmacro ForgetType ".md"
    !insertmacro ForgetType ".markdown"
    !insertmacro ForgetType ".mdown"
    !insertmacro ForgetType ".mkd"
    !insertmacro ForgetType ".mkdn"
    !insertmacro ForgetType ".txt"
    !insertmacro ForgetType ".text"
    !insertmacro ForgetType ".log"
    !insertmacro ForgetType ".ini"
    !insertmacro ForgetType ".cfg"
    !insertmacro ForgetType ".conf"
    DeleteRegValue HKCU "Software\RegisteredApplications" "${PRODUCT}"
    DeleteRegKey HKCU "Software\Classes\${PROG_ID}"
    DeleteRegKey HKCU "Software\MarkdownRust\Capabilities"
    DeleteRegKey /ifempty HKCU "Software\MarkdownRust"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
    Delete "$INSTDIR\THIRD_PARTY_CRATES.txt"
    Delete "$INSTDIR\THIRD_PARTY_LICENSES.zip"
    Delete "$INSTDIR\NSIS-LICENSE.txt"
    Delete "$INSTDIR\markdown-rust-language"
    Delete "$INSTDIR\markdown-rust-installed"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
