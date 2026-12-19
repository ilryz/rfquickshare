# Translating the Quick Share panel

The add-on follows the RustyFiles UI language on every launch. The standalone EXE uses the Windows display language. To try a translation, open the panel and then run another command to switch the same window to a different language.

```powershell
.\rfquickshare.exe --lang fr-CA --panel
.\rfquickshare.exe --lang ja-JP --settings
.\rfquickshare.exe --lang system --panel
```

## Adding a translation

1. Copy [locales/en.json](../locales/en.json) to a UTF-8 JSON file in the same directory. Use a language code such as `de.json` for all regions, or a more specific tag like `pt-BR.json` for an override.
2. Translate the values only. Keep the keys, Quick Share name and the line break in `SearchHint`. Avoid spaces at the start or end of values. `ReceivingOn` is the state of the switch. `Receiving` describes an active transfer. `Always` means that receiving stays available until switched off. Every transfer still requires confirmation.
3. Build and run the tests with `cargo build --release --locked` and `cargo test --release --locked`. The build script checks the key sets against English, rejects empty values and checks line counts. It embeds all translations directly into the EXE.
4. Check the home page and settings in the compact 360 × 300 panel. Check both timer states, the folder row, nearby devices, the approval buttons and the confirmation code. Keep labels short enough for the text to stay visible at 150% display scaling.

## Language matching

The panel contains 44 translation files covering the 46 choices in the RustyFiles 1.3.1 language menu. English and British English share one file. Both Spanish choices share another. Portuguese has separate Brazilian and European translations. Chinese has separate Simplified and Traditional translations. Language matching ignores case and accepts both hyphens and underscores.

When an exact translation is unavailable the panel tries a language or script match, then English. Regional rules live in [src/i18n.rs](../src/i18n.rs). Right-to-left languages are outside the current host menu. Store metadata, system dialogs, server diagnostics and user content are separate from these translations. Native-speaker review is welcome before release.
