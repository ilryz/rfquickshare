# Quick Share 0.6.1 verification

Test platform: Windows 11 Pro x64, build 26200. The add-on uses the stock catalogue installer. The Send to, Control Centre and global shortcut patches are separate proposals. See the [integration notes](../integration/README.md).

- The Windows release build passed 29 panel tests, 115 library tests and 4 helper tests. Additional checks covered loopback with consent and the helper path during an upgrade. A temporary NTFS junction verified that a shortcut through `current` accepts the installed version and rejects a stale target.
- The smoke test covered discovery, QR, a missing recipient, Unicode paths, timed and continuous receive modes, and stopping receive.
- Two separate GPUI tests ran on a real Windows desktop. At 150% scaling the PIN view with two files stayed at 540 × 450 physical pixels. Settings expanded to 540 × 615 and returned to 540 × 450. The client and viewport agreed. Live material, accent, language, font and text-size changes kept the draft. HyperGlass startup and frost changes were checked on a preview.
- With the patched 1.3.4-beta.3 preview, single, multiple and mixed selections used the same panel. Empty and nested folders produced ZIP files. A Pixel 10 Pro reached code comparison. Successful two-way physical Android transfers and multi-monitor placement remain unverified for the release.
- The panel requests Windows banners for offers and transfer results using the active translation. Actual banner visibility depends on Windows notification settings and was not checked on a physical transfer with this build. The app does not change Windows Firewall rules or notification settings.

Run `tools/Build.ps1 -Loopback`, then package and verify using the commands in [README](../README.md). To run each desktop test separately use `cargo +1.100.1 test --release --locked <name> -- --ignored --nocapture` with `outgoing_pin_stays_compact_and_tracks_client_size` or `live_window_tracks_file_without_losing_draft`.

## Historical screenshots and checks

The material below documents 0.5.0. Its screenshots show an earlier layout. The release tag includes the older images for reference.

Windows 11 x64, масштаб интерфейса 150%. База интеграции RustyFiles 1.3.1, [08180b2](https://github.com/gelenmedya/rustyfiles/tree/08180b2568213372ce80cece63e6cbd409571c3d). Использовались отдельная рабочая копия и тестовые профили. Пакет экспериментальный. Программы и архивы не подписаны.

## Оформление

[Тёмная панель](panel.png) · [Светлая панель](light.png) · [Настройки](options.png) · [Значок магазина](icon.svg)

Исходник `assets/quick-share.svg` содержит телефон и две стрелки. Панель, меню, кнопка и переключатель видимости используют цвет текста. Для плитки магазина и значка Windows заданы светлые линии на тёмно-сером фоне. Встроенный знак в RustyFiles используется при отсутствии загруженного логотипа у записи в каталоге.

| Проверка | Результат |
|---|---|
| Экспорт | Повторный запуск генератора в режиме `--check` воспроизвёл PNG, SVG и ICO. В ICO включены размеры 16, 20, 24, 32, 40, 48, 64, 96, 128 и 256 пикселей |
| Windows | У обоих исполняемых файлов извлечён новый значок. Содержимое всех десяти изображений проверено в каждом EXE. В работающем окне панели через WM_GETICON получены значки 24 и 48 пикселей |
| Панель | 16 тестов и отдельная проверка стабильного пути при обновлении. Переключение между русской тёмной и английской светлой панелями проверено на работающей сборке |
| Помощник | 115 тестов библиотеки и 4 проверки rqs-headless. Сетевые тесты с атрибутом ignore в этот прогон не входят |
| Интеграция | Патчи меню и Dock накладываются после общего патча в обоих порядках. Результат совпал с деревом сборки. Обратное применение восстанавливает базу |
| RustyFiles | Прошёл 171 выбранный тест, включая проверки меню, настроек, магазина и центра управления. Отдельно прошёл quick_share_store_cycle с ZIP 0.5.0. Для тестов rf-app использован opt-level=0. Тестовое приложение собрано со штатными параметрами release |
| Упаковка | Проверены структура четырёх ZIP, размер пакета, SHA-256, неизменность шести исходных карточек и применение шаблона каталога |

## Проверка в интерфейсе

Через [локальный каталог](store.png) установлена версия 0.5.0. Контрольные суммы обоих EXE и значка совпали с файлами архива. В [настройках правого блока](dock-on.png) переключатель появился выключенным. После нажатия в тестовом профиле сохранилось `dock_quick_share = true`. В подменю [«Отправить»](send-to.png) на файле и папке отображается тот же знак. В чистом профиле [настройки](dock-absent.png) и [меню](menu-absent.png) остались без Quick Share.

Во время проверки активный Dock не переключали. Для осмотра кнопки прямо на панели нужно перейти на новую тестовую сборку. В этом прогоне не вызывали системное уведомление приёма.

## Перед публикацией

На физическом Android ещё нужно проверить обнаружение, отправку папки, приём, отмену и запрос на границе таймера. Перед выпуском повторно проверены передача с подтверждением через 127.0.0.1, путь помощника и тесты обеих программ. Проверка на одном компьютере не устанавливает совместимость с телефоном. Экран [отправки](send.png) с демонстрационными файлами сохранён из предыдущей проверки. На этом экране на месте знака приложения находится кнопка возврата.

Отдельно проверьте системные уведомления и поведение брандмауэра при обновлении, несколько мониторов и совместную работу с Google Quick Share и Ferry. Установка тестового пакета не меняет правила Windows. Поддерживаемая платформа этой сборки — Windows 11 x64.

Для подачи в каталог нужны согласование с сопровождающим, проверка условий распространения, реальный репозиторий и доступные по ссылкам файлы релиза. [Инструкция по интеграции](../integration/README.md) находится в архиве исходников.

## Повторная проверка

Запускайте из корня дополнения с PowerShell 7.2+. tools/Test-RustyFiles.ps1 ожидает тестовую рабочую копию с применёнными патчами.

```powershell
pwsh -File tools/Build.ps1 -Loopback
pwsh -File tools/Package.ps1 -RustyFiles C:\src\rustyfiles
pwsh -File tools/Verify-Package.ps1 -RustyFiles C:\src\rustyfiles
pwsh -File tools/Smoke.ps1 -Helper helper/target/release/rqs-headless.exe
pwsh -File tools/Test-RustyFiles.ps1 -RustyFiles C:\src\rustyfiles
```

