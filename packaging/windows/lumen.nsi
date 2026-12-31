Unicode true
RequestExecutionLevel user
ManifestDPIAware true
XPStyle on
SetFont "Segoe UI" 9
Name "Lumen"
Caption "Lumen Setup"
SubCaption 3 " "
OutFile "${OUTPUT}"
Icon "../../assets/logo/lumen.ico"
UninstallIcon "../../assets/logo/lumen.ico"
InstallDir "$LOCALAPPDATA\Programs\Lumen"
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\dev.zekurio.Lumen"
!define VCREDIST_URL "https://aka.ms/vs/17/release/vc_redist.x64.exe"

!include "FileFunc.nsh"
!include "x64.nsh"
!include "setup.nsh"

AutoCloseWindow true
InstProgressFlags smooth
Page instfiles "" ShowSetup LeaveSetup
UninstPage uninstConfirm
UninstPage instfiles

!macro CheckNotRunning ID ACTION
    check_running_${ID}:
        IfFileExists "$INSTDIR\lumen.exe" 0 done_running_${ID}
        ClearErrors
        FileOpen $0 "$INSTDIR\lumen.exe" a
        IfErrors is_running_${ID}
        FileClose $0
        Goto done_running_${ID}

    is_running_${ID}:
        IfSilent 0 ask_close_${ID}
        SetErrorLevel 1
        Quit

    ask_close_${ID}:
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION \
            "Lumen is currently running. Close Lumen before ${ACTION}, then click Retry." \
            IDRETRY check_running_${ID}
        SetErrorLevel 1
        Quit

    done_running_${ID}:
!macroend

Function .onInit
    SetShellVarContext current
    !insertmacro CheckNotRunning install "installing or updating"

    ; Verify Microsoft Visual C++ 2015-2022 Redistributable (x64) is installed.
    SetRegView 64
    ReadRegDWORD $0 HKLM "SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64" "Installed"
    SetRegView lastused
    IntCmp $0 1 vc_ok

    ${DisableX64FSRedirection}
    IfFileExists "$SYSDIR\vcruntime140.dll" 0 vc_missing
    ${EnableX64FSRedirection}
    Goto vc_ok

vc_missing:
    ${EnableX64FSRedirection}
    IfSilent 0 ask_vcredist
    SetErrorLevel 1
    Quit

ask_vcredist:
    MessageBox MB_YESNO|MB_ICONEXCLAMATION \
        "Lumen requires the Microsoft Visual C++ 2015-2022 Redistributable (x64), which is not installed.$\r$\n$\r$\nOpen Microsoft's download page now? After installing it, run this installer again." \
        IDYES open_vcredist
    SetErrorLevel 1
    Quit

open_vcredist:
    ExecShell "open" "${VCREDIST_URL}"
    SetErrorLevel 1
    Quit

vc_ok:
FunctionEnd

Function un.onInit
    SetShellVarContext current
    !insertmacro CheckNotRunning uninstall "uninstalling"
FunctionEnd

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

    ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
    IntFmt $0 "0x%08X" $0

    WriteRegStr HKCU "${ARP}" "DisplayName" "Lumen"
    WriteRegStr HKCU "${ARP}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${ARP}" "Publisher" "zekurio"
    WriteRegStr HKCU "${ARP}" "URLInfoAbout" "https://github.com/zekurio/lumen"
    WriteRegStr HKCU "${ARP}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\lumen.exe"
    WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${ARP}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${ARP}" "EstimatedSize" "$0"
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
