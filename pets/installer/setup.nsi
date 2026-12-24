; makensis -DEXE=<CatDogPets.exe> -DOUT=<Surprise.exe> setup.nsi
Unicode true
SetCompressor /SOLID lzma
!include MUI2.nsh
Name "Surprise"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\CatDogPets"
VIProductVersion 0.1.3.0
VIAddVersionKey ProductName "Surprise"
VIAddVersionKey FileDescription "Surprise Setup"
VIAddVersionKey CompanyName "AsterDock contributors"
VIAddVersionKey FileVersion "0.1.3"
VIAddVersionKey LegalCopyright "MIT License"
!define MUI_ICON "..\res\pets.ico"
!define MUI_UNICON "..\res\pets.ico"
!define MUI_WELCOMEPAGE_TITLE "Surprise"
!define MUI_WELCOMEPAGE_TEXT "A little surprise for your desktop. It will be waiting at the bottom of your screen.$\r$\n$\r$\nRight-click it for games and Quit. To remove it, uninstall Surprise in Windows Settings, Apps."
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_FINISHPAGE_RUN "$INSTDIR\CatDogPets.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open the surprise now"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE English
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CatDogPets"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

!macro CLOSE un
Function ${un}CloseApp
  StrCpy $1 0
  loop:
    FindWindow $0 "CatDogPetsHost"
    IntCmp $0 0 gone
    SendMessage $0 16 0 0 /TIMEOUT=2000
    Sleep 300
    IntOp $1 $1 + 1
    IntCmp $1 10 0 loop
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Surprise is still running. Quit it, then try again." /SD IDCANCEL IDRETRY again
    Abort
  again:
    StrCpy $1 0
    Goto loop
  gone:
    Sleep 300
FunctionEnd
!macroend
!insertmacro CLOSE ""
!insertmacro CLOSE "un."

Section "Surprise"
  SectionIn RO
  Call CloseApp
  SetOutPath "$INSTDIR"
  File "/oname=CatDogPets.exe" "${EXE}"
  File "/oname=LICENSE.txt" "..\..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  ; its name before 0.1.3
  Delete "$SMPROGRAMS\Cat and Dog Pets.lnk"
  Delete "$DESKTOP\Cat and Dog Pets.lnk"
  CreateShortcut "$SMPROGRAMS\Surprise.lnk" "$INSTDIR\CatDogPets.exe"
  WriteRegStr HKCU "${UNKEY}" DisplayName "Surprise"
  WriteRegStr HKCU "${UNKEY}" DisplayVersion "0.1.3"
  WriteRegStr HKCU "${UNKEY}" Publisher "AsterDock contributors"
  WriteRegStr HKCU "${UNKEY}" DisplayIcon "$INSTDIR\CatDogPets.exe"
  WriteRegStr HKCU "${UNKEY}" UninstallString '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNKEY}" NoModify 1
  WriteRegDWORD HKCU "${UNKEY}" NoRepair 1
SectionEnd
Section "Put a shortcut on the desktop"
  CreateShortcut "$DESKTOP\Surprise.lnk" "$INSTDIR\CatDogPets.exe"
SectionEnd
Section /o "Start when I sign in"
  WriteRegStr HKCU "${RUNKEY}" CatDogPets '"$INSTDIR\CatDogPets.exe"'
SectionEnd

Section Uninstall
  Call un.CloseApp
  Delete "$INSTDIR\CatDogPets.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Surprise.lnk"
  Delete "$DESKTOP\Surprise.lnk"
  DeleteRegValue HKCU "${RUNKEY}" CatDogPets
  DeleteRegKey HKCU "Software\CatDogPets"
  DeleteRegKey HKCU "${UNKEY}"
SectionEnd
