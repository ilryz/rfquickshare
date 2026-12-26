# RustyFiles host preview · Windows x64

The add-on runs separately. These MIT host patches target [RustyFiles ac638bc](https://github.com/gelenmedya/rustyfiles/tree/ac638bc6f05df63ba2b9978db6dcf3fcec4e7a6d) (1.3.5-beta.2 sources). The Community Store and these optional launch integrations are reviewed separately. [PR #4242](https://github.com/gelenmedya/rustyfiles/pull/4242) changed only the listing.

| Apply in order | Purpose |
| --- | --- |
| 00-package.patch | Resolve the active version on launch, validate the pair of binaries and coordinate launches with updates and removal across Dock and Files. |
| 02-send-to.patch | Add the target to the existing Send to submenu. Preserve shell targets. Send absolute paths as a single UTF-8 JSON array through stdin. |
| 03-control-centre.patch | Add the opt-in quick button, the switch on the installed add-on card and the same option in Dock settings. Pass the current appearance and panel rectangle. |
| 04-key-binding.patch | Use the host RegisterHotKey thread and shortcut editor. Enable a global binding from the add-on card in 03. No default combination. |

Only the supported installed package supplies an executable. The host resolves approved entry points by ID. The list of enabled Dock add-ons defaults to empty. A catalogue cannot specify arbitrary shell commands. Existing add-on hooks, action rebinding and panel IPC remain in use.

## Appearance

The add-on implements [the catalogue appearance rule](https://github.com/gelenmedya/rustyfiles/pull/4242#issuecomment-8019085668) on its own. The host writes `look.json`. Its standard launcher and patch 00 pass the absolute path in `RUSTYFILES_LOOK`. A standalone launch resolves it two levels above the program directory. Only the owner polls the file. Invalid or incompatible updates leave the last valid look in place. Receiving and confirmation settings are independent of appearance changes.

To test a live switch on Windows 11, run `cargo +1.100.1 test --release --locked live_window_tracks_file_without_losing_draft -- --ignored --nocapture` in the add-on checkout. This opens a hidden GPUI window and changes a disposable copy of the appearance. Check HyperGlass visually on a supported display. A host without the shared file still uses the previous launch arguments and Dock settings.

## Local build

Use a fresh checkout. Leave your installed copy and its updater in place.

```powershell
$patches = (Resolve-Path .\integration).Path
Set-Location C:\src\rustyfiles
git switch --detach ac638bc6f05df63ba2b9978db6dcf3fcec4e7a6d
foreach ($name in '00-package','02-send-to','03-control-centre','04-key-binding') {
    git apply --whitespace=error "$patches\$name.patch"
    if ($LASTEXITCODE) {throw $name}
}
scripts\cargo-guard.cmd +1.100.1 build --release --locked -p rf-app -p rf-dialog -p rf-launcher -p rf-shellguard
```

From the add-on checkout, follow the build instructions in [README](../README.md), then run the checks and open the local store.

```powershell
pwsh -File tools/Test-RustyFiles.ps1 -RustyFiles C:\src\rustyfiles
pwsh -File tools/Make-Preview.ps1 -Release C:\src\rustyfiles\target\release
.\dist\Start-Preview.cmd
```

The preview has its own profile, local catalogue and `RUSTYFILES_NO_DOCK=1`. Its settings do not control the installed Dock. The production integration needs a RustyFiles build containing these changes. The test scripts for switching an existing Dock are separate and optional.

## Проверка

Откройте карточку установленного Quick Share в дополнениях и нажмите «Настройки». Назначьте свободное сочетание клавиш. Проверьте его на выделении, в пустом списке и из Блокнота. В двух последних случаях откроется главная панель. Сочетание действует, пока запущен основной процесс RustyFiles. Повторно нажмите кнопку записи и Delete для отключения. Кнопку центра управления можно включить здесь же или в настройках правого блока Dock. Привязка и переключатель относятся к текущему профилю RustyFiles.

Для проверки меню выберите два файла и папку, откройте «Отправить → Quick Share» и проверьте список. Пока не выбран получатель, передача не начинается. При включённом приёме повторное открытие должно возвращать ту же панель. При обновлении завершите передачи, выключите приём и закройте панель.

Общий механизм запуска, параметры Dock и обработка клавиш находятся в RustyFiles. Обновление одного дополнения этих возможностей в публичный хост не добавляет.
