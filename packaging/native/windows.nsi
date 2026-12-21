Unicode true
Name "Hash Folderoo"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Hash Folderoo"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Section
  SetOutPath "$INSTDIR"
  File "${PAYLOAD}\hash-folderoo.exe"
  File "${PAYLOAD}\license.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd
Section "Uninstall"
  Delete "$INSTDIR\hash-folderoo.exe"
  Delete "$INSTDIR\license.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
