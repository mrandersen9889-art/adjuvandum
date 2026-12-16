; Adjuvandum installer hooks (tauri.conf.json > bundle > windows > nsis > installerHooks).
;
; The Library's books (author, 2026-12-04): the installer is handed out in one folder with the six
; Library downloads (Adjuvandum-Library-*.zip) beside it. When they are there, the installer leaves a
; one-line note in the household's data folder naming that folder; on unlock the app offers to add the
; books from it (src-tauri/src/knowledge/books.rs, `waiting`). The installer copies no books itself, so
; every book is still checked by the app, and nothing happens without the household pressing the button.
; It never touches the household's records.

!macro NSIS_HOOK_POSTINSTALL
  ClearErrors
  FindFirst $R0 $R1 "$EXEDIR\Adjuvandum-Library-*.zip"
  ${IfNot} ${Errors}
    CreateDirectory "$LOCALAPPDATA\Adjuvandum"
    FileOpen $R2 "$LOCALAPPDATA\Adjuvandum\library-waiting.txt" w
    FileWriteWord $R2 0xFEFF
    FileWriteUTF16LE $R2 "$EXEDIR"
    FileClose $R2
  ${EndIf}
  FindClose $R0
!macroend
