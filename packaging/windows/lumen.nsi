Unicode true
RequestExecutionLevel user
Name "Lumen"
OutFile "${OUTPUT}"
Icon "../../assets/logo/lumen.ico"
UninstallIcon "../../assets/logo/lumen.ico"
InstallDir "$LOCALAPPDATA\Programs\Lumen"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\dev.zekurio.Lumen"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "Lumen"
    SetShellVarContext current
    SetOutPath "$INSTDIR"
    File "${PAYLOAD}\lumen.exe"
    File "${PAYLOAD}\libmpv-2.dll"
    File "${PAYLOAD}\vulkan-1.dll"
    File "${PAYLOAD}\VulkanRT-License.txt"
    File "${PAYLOAD}\LICENSE"
    File "${PAYLOAD}\README.txt"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Lumen.lnk" "$INSTDIR\lumen.exe"
    WriteRegStr HKCU "${ARP}" "DisplayName" "Lumen"
    WriteRegStr HKCU "${ARP}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\lumen.exe"
    WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${ARP}" "NoModify" 1
    WriteRegDWORD HKCU "${ARP}" "NoRepair" 1
SectionEnd

Section "Uninstall"
    SetShellVarContext current
    Delete "$SMPROGRAMS\Lumen.lnk"
    DeleteRegKey HKCU "${ARP}"
    Delete "$INSTDIR\lumen.exe"
    Delete "$INSTDIR\libmpv-2.dll"
    Delete "$INSTDIR\vulkan-1.dll"
    Delete "$INSTDIR\VulkanRT-License.txt"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\README.txt"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
