; makensis -DEXE=<CatDogPets.exe> -DOUT=<Cat-Dog-Pets-Setup.exe> setup.nsi
Unicode true
SetCompressor /SOLID lzma
!include MUI2.nsh
Name "Cat and Dog Pets"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\CatDogPets"
VIProductVersion 0.1.0.0
VIAddVersionKey ProductName "Cat and Dog Pets"
VIAddVersionKey FileDescription "Cat and Dog Pets Setup"
VIAddVersionKey CompanyName "AsterDock contributors"
VIAddVersionKey FileVersion "0.1.0"
VIAddVersionKey LegalCopyright "MIT License"
!define MUI_ICON "..\res\pets.ico"
!define MUI_UNICON "..\res\pets.ico"
!define MUI_WELCOMEPAGE_TITLE "Cat and Dog Pets"
!define MUI_WELCOMEPAGE_TEXT "A kitten and a puppy who live at the bottom of your screen and play together.$\r$\n$\r$\nClick one to pet it. Drag it to pick it up. Right-click for games, size and Quit."
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_FINISHPAGE_RUN "$INSTDIR\CatDogPets.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start the pets now"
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
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "The pets are still running. Quit them, then try again." /SD IDCANCEL IDRETRY again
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

Section "Cat and Dog Pets"
  SectionIn RO
  Call CloseApp
  SetOutPath "$INSTDIR"
  File "/oname=CatDogPets.exe" "${EXE}"
  File "/oname=LICENSE.txt" "..\..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Cat and Dog Pets.lnk" "$INSTDIR\CatDogPets.exe"
  WriteRegStr HKCU "${UNKEY}" DisplayName "Cat and Dog Pets"
  WriteRegStr HKCU "${UNKEY}" DisplayVersion "0.1.0"
  WriteRegStr HKCU "${UNKEY}" Publisher "AsterDock contributors"
  WriteRegStr HKCU "${UNKEY}" DisplayIcon "$INSTDIR\CatDogPets.exe"
  WriteRegStr HKCU "${UNKEY}" UninstallString '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNKEY}" NoModify 1
  WriteRegDWORD HKCU "${UNKEY}" NoRepair 1
SectionEnd
Section "Put a shortcut on the desktop"
  CreateShortcut "$DESKTOP\Cat and Dog Pets.lnk" "$INSTDIR\CatDogPets.exe"
SectionEnd
Section /o "Start them when I sign in"
  WriteRegStr HKCU "${RUNKEY}" CatDogPets '"$INSTDIR\CatDogPets.exe"'
SectionEnd

Section Uninstall
  Call un.CloseApp
  Delete "$INSTDIR\CatDogPets.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Cat and Dog Pets.lnk"
  Delete "$DESKTOP\Cat and Dog Pets.lnk"
  DeleteRegValue HKCU "${RUNKEY}" CatDogPets
  DeleteRegKey HKCU "Software\CatDogPets"
  DeleteRegKey HKCU "${UNKEY}"
SectionEnd
