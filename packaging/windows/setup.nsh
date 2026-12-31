; A single progress page. NSIS still owns the progress bar, the log and the
; installation thread. Silent installs never create this page.
!include "nsDialogs.nsh"
!include "Util.nsh"

!define NAVY 0C1527
Var Page
Var Banner
Var Artwork
Var Heading
Var VersionLabel
Var Hint

; NSIS's default outer dialog is 280 x 162 dialog units. Let Windows convert
; positions and sizes using the actual dialog font and display scaling.
!macro Place control x y width height
    System::Call '*(i ${x}, i ${y}, i ${width}, i ${height}) p.r4'
    System::Call 'user32::MapDialogRect(p $HWNDPARENT, p r4)'
    System::Call '*$4(i .r5, i .r6, i .r7, i .r8)'
    System::Free $4
    System::Call 'user32::MoveWindow(p ${control}, i r5, i r6, i r7, i r8, i 0)'
!macroend

!macro Visible parent id state
    GetDlgItem $0 ${parent} ${id}
    ShowWindow $0 ${state}
!macroend

!macro StockControls state
    !insertmacro Visible $HWNDPARENT 1 ${state} ; Next
    !insertmacro Visible $HWNDPARENT 2 ${state} ; Cancel
    !insertmacro Visible $HWNDPARENT -1 ${state} ; Separator
    !insertmacro Visible $HWNDPARENT 1028 ${state} ; Branding
    !insertmacro Visible $Page 1031 ${state} ; Small icon
    !insertmacro Visible $Page 1006 ${state} ; Current file
    !insertmacro Visible $Page 1027 ${state} ; Show details
!macroend

!macro StaticControl handle style
    System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i ${WS_CHILD}|${WS_VISIBLE}|${style}, i 0, i 0, i 0, i 0, p $Page, p 0, p 0, p 0) p.s'
    Pop ${handle}
!macroend

Function ShowSetup
    ; Respect the user's high-contrast palette and keep the standard page
    ; if the artwork can't be loaded.
    StrCpy $Artwork 0
    ${If} ${IsHighContrastModeActive}
        Return
    ${EndIf}

    FindWindow $Page "#32770" "" $HWNDPARENT
    GetDlgItem $1 $Page 1004
    ${If} $1 == 0
        Return
    ${EndIf}
    InitPluginsDir
    SetOverwrite try
    File "/oname=$PLUGINSDIR\setup.bmp" "setup.bmp"
    SetOverwrite on
    !insertmacro StaticControl $Banner ${SS_BITMAP}
    !insertmacro Place $Banner 0 0 280 80
    ${NSD_SetStretchedBitmap} $Banner "$PLUGINSDIR\setup.bmp" $Artwork
    ${If} $Artwork P= 0
        ShowWindow $Banner ${SW_HIDE}
        Return
    ${EndIf}

    !insertmacro StockControls ${SW_HIDE}
    !insertmacro Place $Page 0 0 280 162
    SetCtlColors $Page "" ${NAVY}

    !insertmacro StaticControl $Heading ${SS_LEFT}
    !insertmacro Place $Heading 20 89 166 22
    CreateFont $2 "Segoe UI" 18 600
    SendMessage $Heading ${WM_SETFONT} $2 0
    SetCtlColors $Heading F8F9FC ${NAVY}
    ${If} ${FileExists} "$INSTDIR\lumen.exe"
        ${NSD_SetText} $Heading "Updating Lumen"
    ${Else}
        ${NSD_SetText} $Heading "Installing Lumen"
    ${EndIf}

    CreateFont $2 "Segoe UI" 10
    !insertmacro StaticControl $VersionLabel ${SS_RIGHT}
    !insertmacro Place $VersionLabel 186 95 74 14
    SendMessage $VersionLabel ${WM_SETFONT} $2 0
    SetCtlColors $VersionLabel B1BDCF ${NAVY}
    ${NSD_SetText} $VersionLabel "v${VERSION}"

    !insertmacro StaticControl $Hint ${SS_LEFT}
    !insertmacro Place $Hint 20 130 240 28
    SendMessage $Hint ${WM_SETFONT} $2 0
    SetCtlColors $Hint C4CCDB ${NAVY}
    ${NSD_SetText} $Hint "When setup closes, open Lumen from the Start menu."

    ; A themed progress control ignores custom colours. Only untheme this bar.
    System::Call 'uxtheme::SetWindowTheme(p r1, w "", w "")'
    ${NSD_RemoveStyle} $1 ${WS_BORDER}
    SendMessage $1 ${PBM_SETBKCOLOR} 0 0x5A4033
    SendMessage $1 ${PBM_SETBARCOLOR} 0 0x4FB8FF
    !insertmacro Place $1 20 116 240 4
FunctionEnd

Function LeaveSetup
    ; If installation was aborted, expose NSIS's error text, detailed log
    ; and Close/Cancel controls instead of leaving a frozen progress page.
    ${If} ${Abort}
    ${AndIf} $Artwork P<> 0
        ShowWindow $Banner ${SW_HIDE}
        ShowWindow $Heading ${SW_HIDE}
        ShowWindow $VersionLabel ${SW_HIDE}
        ShowWindow $Hint ${SW_HIDE}
        !insertmacro Place $Page 7 6 266 130
        GetDlgItem $1 $Page 1004
        !insertmacro Place $1 24 10 241 11
        SetCtlColors $Page "" F0F0F0
        !insertmacro StockControls ${SW_SHOW}
    ${EndIf}
FunctionEnd
