; The voice weighs 500 MB and comes while Lacrax is installed: the installer itself stays small.
!macro NSIS_HOOK_POSTINSTALL
  ; On updating, or with nobody looking, nobody waits: what is missing comes with Lacrax open.
  ${IfNot} ${Silent}
  ${AndIf} $UpdateMode <> 1
    Push $0
    Push $1
    StrCpy $0 "Getting the voice ready, for you to dictate"
    ${If} $LANGUAGE = ${LANG_SPANISH}
      StrCpy $0 "Preparando la voz, para que puedas dictar"
    ${EndIf}
    DetailPrint $0
    ; Lacrax writes in this line how much of it is here.
    FindWindow $1 "#32770" "" $HWNDPARENT
    GetDlgItem $1 $1 1006
    nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" voice bring $1 "$0"'
    ; Whatever it says: with no connection, Lacrax works all the same.
    Pop $0
    Pop $1
    Pop $0
  ${EndIf}
!macroend

; Of all that Lacrax keeps, only this is not of the person: it can always come again.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    RMDir /r "$PROFILE\.lacrax\voice"
  ${EndIf}
!macroend
