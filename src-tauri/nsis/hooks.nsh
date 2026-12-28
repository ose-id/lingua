; Sampai v0.1.1 aplikasi ini bernama "Tutor Bahasa". Windows mengenali aplikasi dari namanya, jadi tanpa hook ini
; Lingua terpasang di samping versi lama. Data pemakai aman: foldernya memakai identifier, yang tidak berubah.
!macro NSIS_HOOK_POSTINSTALL
  ReadRegStr $R0 HKCU "Software\tutorbahasa\Tutor Bahasa" ""
  ${If} $R0 != ""
  ${AndIf} $R0 != $INSTDIR
  ${AndIf} ${FileExists} "$R0\uninstall.exe"
    ; Saat update, installer Tauri tidak membuat pintasan karena menganggapnya sudah ada. Buat ulang yang dulu dimiliki.
    ${If} $UpdateMode = 1
      StrCpy $UpdateMode 0
      ${If} ${FileExists} "$SMPROGRAMS\Tutor Bahasa.lnk"
        Call CreateOrUpdateStartMenuShortcut
      ${EndIf}
      ${If} ${FileExists} "$DESKTOP\Tutor Bahasa.lnk"
        Call CreateOrUpdateDesktopShortcut
      ${EndIf}
      StrCpy $UpdateMode 1
    ${EndIf}

    ; `_?=` menjalankan uninstaller di tempatnya, tanpa menyalin diri ke Temp (langkah yang bisa diblokir Windows).
    ; Karena itu uninstall.exe tidak bisa menghapus dirinya dan dihapus di sini.
    ExecWait '"$R0\uninstall.exe" /S _?=$R0' $R1
    ${If} $R1 = 0
      Delete "$R0\uninstall.exe"
      RMDir "$R0"
      DeleteRegKey HKCU "Software\tutorbahasa\Tutor Bahasa"
      DeleteRegKey /ifempty HKCU "Software\tutorbahasa"
    ${EndIf}
  ${EndIf}
!macroend
