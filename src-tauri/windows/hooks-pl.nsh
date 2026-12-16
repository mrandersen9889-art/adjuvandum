; Installer-Final-PLEdition.exe hooks (author's own laptops only; never published).
; Built by `npm run installer:pl` with src-tauri/tauri.pl.conf.json, which points here instead of hooks.nsh.
;
; Before installing, it asks once, then erases every household on this computer (author's list, approved
; 2026-12-16): the household databases and keys (household data, PIN, recovery key, the household's own photos,
; Village identity and pairings, radio data all live inside them), lockout, backups and the copies a restore set
; aside, other households and the sign-in list, the Community Sharing folder, and leftover scratch files.
; It keeps the program, the Library's books (manuals\), the built-in photo library (photos\), newer USDA data
; (reference\) and display settings (kept by the window itself, outside this folder). No safety copy is kept.

!include "${__FILEDIR__}\hooks.nsh"

!macro NSIS_HOOK_PREINSTALL
  MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 \
    "This edition ERASES every household on this computer: records, PIN, recovery key, backups, set-aside copies, Village identity, the Community Sharing folder and other households. It cannot be undone.$\r$\n$\r$\nThe program, the Library's books, the photo library, USDA data and display settings are kept.$\r$\n$\r$\nErase and install?" \
    /SD IDNO IDYES pl_erase
  Abort
  pl_erase:
  StrCpy $R9 "$LOCALAPPDATA\Adjuvandum"
  Delete "$R9\adjuvandum.db"
  Delete "$R9\adjuvandum.db-wal"
  Delete "$R9\adjuvandum.db-shm"
  Delete "$R9\adjuvandum.db-journal"
  Delete "$R9\keys.json"
  Delete "$R9\lockout.json"
  Delete "$R9\households.json"
  Delete "$R9\drill.scratch"
  Delete "$R9\restore.scratch"
  Delete "$R9\preview.scratch"
  RMDir /r "$R9\backups"
  RMDir /r "$R9\households"
  RMDir /r "$R9\Community"
  RMDir /r "$DOCUMENTS\Adjuvandum Community"
!macroend
