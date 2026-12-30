; FastManager NSIS installer hooks.

!macro NSIS_HOOK_POSTINSTALL
  ; Make FastManager resolvable from Run / Search / ShellExecute by name.
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\App Paths\fastmanager.exe" "" "$INSTDIR\fastmanager.exe"
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\App Paths\fastmanager.exe" "Path" "$INSTDIR"

  ; ── Default-app registration (Windows Settings > Default apps) ─────────────
  WriteRegStr SHCTX "Software\FastManager\Capabilities" "ApplicationName" "FastManager"
  WriteRegStr SHCTX "Software\FastManager\Capabilities" "ApplicationDescription" "Open-source desktop download manager."
  WriteRegStr SHCTX "Software\FastManager\Capabilities\FileAssociations" ".torrent" "FastManager.Torrent"
  WriteRegStr SHCTX "Software\FastManager\Capabilities\FileAssociations" ".magnet" "FastManager.MagnetFile"
  WriteRegStr SHCTX "Software\FastManager\Capabilities\URLAssociations" "magnet" "FastManager.Magnet"
  WriteRegStr SHCTX "Software\RegisteredApplications" "FastManager" "Software\FastManager\Capabilities"

  ; ── ProgIDs ────────────────────────────────────────────────────────────────
  ; .torrent file
  WriteRegStr SHCTX "Software\Classes\FastManager.Torrent" "" "BitTorrent file"
  WriteRegStr SHCTX "Software\Classes\FastManager.Torrent" "FriendlyTypeName" "BitTorrent file"
  WriteRegStr SHCTX "Software\Classes\FastManager.Torrent\DefaultIcon" "" "$INSTDIR\fastmanager.exe,0"
  WriteRegStr SHCTX "Software\Classes\FastManager.Torrent\shell\open\command" "" "$\"$INSTDIR\fastmanager.exe$\" $\"%1$\""

  ; saved .magnet link file
  WriteRegStr SHCTX "Software\Classes\FastManager.MagnetFile" "" "Magnet link file"
  WriteRegStr SHCTX "Software\Classes\FastManager.MagnetFile" "FriendlyTypeName" "Magnet link file"
  WriteRegStr SHCTX "Software\Classes\FastManager.MagnetFile\DefaultIcon" "" "$INSTDIR\fastmanager.exe,0"
  WriteRegStr SHCTX "Software\Classes\FastManager.MagnetFile\shell\open\command" "" "$\"$INSTDIR\fastmanager.exe$\" $\"%1$\""

  ; magnet: URI scheme
  WriteRegStr SHCTX "Software\Classes\FastManager.Magnet" "" "Magnet URI"
  WriteRegStr SHCTX "Software\Classes\FastManager.Magnet" "URL Protocol" ""
  WriteRegStr SHCTX "Software\Classes\FastManager.Magnet\DefaultIcon" "" "$INSTDIR\fastmanager.exe,0"
  WriteRegStr SHCTX "Software\Classes\FastManager.Magnet\shell\open\command" "" "$\"$INSTDIR\fastmanager.exe$\" $\"%1$\""

  ; Generic Open With entry — lets the user pick FastManager for other files too.
  WriteRegStr SHCTX "Software\Classes\Applications\fastmanager.exe" "FriendlyAppName" "FastManager"
  WriteRegStr SHCTX "Software\Classes\Applications\fastmanager.exe" "ApplicationCompany" "l2place"
  WriteRegStr SHCTX "Software\Classes\Applications\fastmanager.exe\DefaultIcon" "" "$INSTDIR\fastmanager.exe,0"
  WriteRegStr SHCTX "Software\Classes\Applications\fastmanager.exe\shell\open\command" "" "$\"$INSTDIR\fastmanager.exe$\" $\"%1$\""

  ; Let Windows list FastManager in "How do you want to open this file?".
  ; The extension deliberately has no default/OpenWithProgids entry so Windows
  ; asks the first time and the user chooses FastManager (and can tick Always).
  WriteRegStr SHCTX "Software\Classes\.torrent" "Content Type" "application/x-bittorrent"
  WriteRegStr SHCTX "Software\Classes\Applications\fastmanager.exe\SupportedTypes" ".torrent" ""
  WriteRegStr SHCTX "Software\Classes\Applications\fastmanager.exe\SupportedTypes" ".magnet" ""
  ; Remove OpenWithProgids entries written by older FastManager installers so the
  ; extension goes back to the Windows app chooser on first open.
  DeleteRegValue SHCTX "Software\Classes\.torrent\OpenWithProgids" "FastManager.Torrent"
  DeleteRegValue SHCTX "Software\Classes\.magnet\OpenWithProgids" "FastManager.MagnetFile"

  ; If nothing handles magnet: links yet, register FastManager as the handler.
  ; If another app already owns magnet:, leave its default intact; FastManager is
  ; still selectable from Default apps / Open With.
  ReadRegStr $0 SHCTX "Software\Classes\magnet" ""
  WriteRegStr SHCTX "Software\Classes\magnet\OpenWithProgids" "FastManager.Magnet" ""
  ${If} $0 == ""
    WriteRegStr SHCTX "Software\Classes\magnet" "" "FastManager.Magnet"
    WriteRegStr SHCTX "Software\Classes\magnet" "URL Protocol" ""
    WriteRegStr SHCTX "Software\Classes\magnet\DefaultIcon" "" "$INSTDIR\fastmanager.exe,0"
    WriteRegStr SHCTX "Software\Classes\magnet\shell\open\command" "" "$\"$INSTDIR\fastmanager.exe$\" $\"%1$\""
  ${EndIf}

  ; Tell the shell the app list and shortcuts changed so Start/Search pick up the
  ; new shortcut and icon immediately instead of waiting for the next index pass.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
  nsExec::ExecToLog '"$SYSDIR\ie4uinit.exe" -show'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegKey SHCTX "Software\Microsoft\Windows\CurrentVersion\App Paths\fastmanager.exe"
  DeleteRegValue SHCTX "Software\RegisteredApplications" "FastManager"
  DeleteRegKey SHCTX "Software\FastManager"
  DeleteRegKey SHCTX "Software\Classes\FastManager.Torrent"
  DeleteRegKey SHCTX "Software\Classes\FastManager.Magnet"
  DeleteRegKey SHCTX "Software\Classes\FastManager.MagnetFile"
  DeleteRegKey SHCTX "Software\Classes\Applications\fastmanager.exe"
  DeleteRegValue SHCTX "Software\Classes\.torrent\OpenWithProgids" "FastManager.Torrent"
  DeleteRegValue SHCTX "Software\Classes\.magnet\OpenWithProgids" "FastManager.MagnetFile"
  DeleteRegValue SHCTX "Software\Classes\magnet\OpenWithProgids" "FastManager.Magnet"
  ReadRegStr $0 SHCTX "Software\Classes\magnet" ""
  ${If} $0 == "FastManager.Magnet"
    DeleteRegKey SHCTX "Software\Classes\magnet"
  ${EndIf}
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
  nsExec::ExecToLog '"$SYSDIR\ie4uinit.exe" -show'
  Pop $0
!macroend
