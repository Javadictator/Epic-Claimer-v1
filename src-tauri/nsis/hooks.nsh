!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState == 1
    RMDir /r "$INSTDIR\data"
  ${EndIf}
!macroend
