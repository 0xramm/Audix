; Audix needs inbound UDP 47000 to receive calls and streams.
; If the Windows Firewall prompt was dismissed, Windows silently adds BLOCK rules for the app,
; so the peer hears nothing from us. Replace whatever exists with one explicit allow rule.

!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec 'netsh advfirewall firewall delete rule name=all program="$INSTDIR\${MAINBINARYNAME}.exe"'
  nsExec::Exec 'netsh advfirewall firewall add rule name="Audix" dir=in action=allow program="$INSTDIR\${MAINBINARYNAME}.exe" protocol=UDP localport=47000 profile=any'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Startup entry written by the app itself (Settings > Start with Windows).
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Audix"
  nsExec::Exec 'netsh advfirewall firewall delete rule name=all program="$INSTDIR\${MAINBINARYNAME}.exe"'
!macroend
