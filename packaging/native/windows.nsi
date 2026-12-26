Unicode true
Name "Hash Folderoo"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Hash Folderoo"
VIAddVersionKey "FileDescription" "Hash Folderoo Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Hash Folderoo"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Section
  SetOutPath "$INSTDIR"
  File "${PAYLOAD}\hash-folderoo.exe"
  File "${PAYLOAD}\license.md"
  File "${PAYLOAD}\third-party-notices.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd
Section "Uninstall"
  Delete "$INSTDIR\hash-folderoo.exe"
  Delete "$INSTDIR\license.md"
  Delete "$INSTDIR\third-party-notices.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
