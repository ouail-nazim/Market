; Hooks of the Windows installer (NSIS, perMachine so it runs as administrator).
; Firewall: the tills, the office PC and the phones reach the server PC on HTTP 3000, HTTPS 3443,
; and find it on the LAN with UDP 3000. Every network profile (a cable LAN with no internet is often "Public"
; on Windows), but only from the local subnet.
; Shortcuts (Start menu, desktop) come from the Tauri template; autostart is set by the app itself
; when the PC is chosen as server, and its Run key is removed by the Tauri uninstaller.

!macro SUPERMARCHE_DELETE_RULES
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="Supermarche HTTP"'
  Pop $0
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="Supermarche HTTPS"'
  Pop $0
  nsExec::ExecToLog 'netsh advfirewall firewall delete rule name="Supermarche recherche"'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Deleted first, so an update does not add the same rules twice.
  !insertmacro SUPERMARCHE_DELETE_RULES
  nsExec::ExecToLog 'netsh advfirewall firewall add rule name="Supermarche HTTP" dir=in action=allow protocol=TCP localport=3000 profile=any remoteip=localsubnet'
  Pop $0
  nsExec::ExecToLog 'netsh advfirewall firewall add rule name="Supermarche HTTPS" dir=in action=allow protocol=TCP localport=3443 profile=any remoteip=localsubnet'
  Pop $0
  nsExec::ExecToLog 'netsh advfirewall firewall add rule name="Supermarche recherche" dir=in action=allow protocol=UDP localport=3000 profile=any remoteip=localsubnet'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; An update runs the old uninstaller with /UPDATE: the rules stay. The shop data (%APPDATA%) is
  ; removed by the Tauri uninstaller only when "Supprimer les données de l'application" is ticked.
  ${If} $UpdateMode <> 1
    !insertmacro SUPERMARCHE_DELETE_RULES
  ${EndIf}
!macroend
