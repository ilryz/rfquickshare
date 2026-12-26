<img src="docs/icon.png" width="72" height="72" alt="">

# Quick Share for RustyFiles

**Windows 11 x64 · Experimental · 0.6.1**

[Download 0.6.1](https://github.com/ilryz/rfquickshare/releases/tag/v0.6.1) · [Changes](CHANGELOG.md) · [Host patches](integration/README.md) · [License](LICENSE)

## Install and send

In RustyFiles, open **Settings → Add-ons → Quick Share → Install → Open**. Drop files or folders onto the panel and select a nearby device. Each folder becomes a ZIP, including its empty subfolders. For a portable copy, extract the complete ZIP and keep `rqs-headless.exe` beside `rfquickshare.exe`. The binaries are unsigned. This project is independent of Google, Samsung and RustyFiles.

| Entry point | Where it works |
| --- | --- |
| Open from the store, drop files onto the panel, paste text with Ctrl+V | Stock RustyFiles with the published add-on |
| Drop files onto the EXE or your own shortcut | Add-on 0.6.1 |
| Right-click a selection → Send to → Quick Share | Patched RustyFiles |
| Add-ons → Quick Share → Settings → keyboard shortcut or quick button | Patched RustyFiles |

Check the version on the Community Store card. The catalogue update needs separate approval. For 0.6.1 you can also drop a selection onto a shortcut to `rfquickshare.exe`. Where RustyFiles provides a stable path, use `%LOCALAPPDATA%\rustyfiles-addons\rfquickshare\current\rfquickshare.exe`. Otherwise use the extracted portable copy. Select a recipient in the panel before anything is sent.

Quick Share shows progress in the panel and asks Windows to display a banner for each incoming request and transfer result. Windows notification settings determine whether the banner appears. Each incoming transfer still requires your approval. Received web links open only on a separate click, after the app parses a single HTTP or HTTPS address.

Starting with 0.6.1, Quick Share reads [RustyFiles’ shared appearance](https://github.com/gelenmedya/rustyfiles/blob/ac638bc6f05df63ba2b9978db6dcf3fcec4e7a6d/docs/addons.md#the-look-lookjson) on launch and checks for changes every second. The panel follows the host’s colours, accent, language, font, text size and window material, including HyperGlass. Older hosts can still pass a theme and language. This works independently of the launcher patches.

In the patched host, choose a global shortcut under **Add-ons → Quick Share → Settings**. Press Escape to cancel or Delete to unbind. It works while RustyFiles is running, including when another app is active. Only an explicit selection in the focused RustyFiles file list is prepared. Choose a device to start sending. In another app or with no selection, the home panel offers clipboard text or a link. The clipboard is read only when requested. A shortcut registered by another application is rejected and the old binding is restored.

The optional button belongs to the RustyFiles Dock Control Centre. Use the Dock island button on the same card to jump straight to its quick buttons. Send to and the shortcut use the same compact panel, with the QR icon beside refresh. Both options start off. Assigning a shortcut uses Windows RegisterHotKey. It does not enable startup or background mode.

To receive, check the destination, set visibility to ten minutes or continuous, enable receiving and compare the codes before accepting each request. Closing the panel while receiving hides it. Open it again to return. Stop receiving, finish transfers and close the app before updating or removing it.

Discovery uses Bluetooth and mDNS. Searching or receiving opens a TCP listener. Windows may show a firewall prompt. Transfers may switch on Mobile Hotspot or join the phone’s Wi-Fi. A Pixel 10 Pro reached code comparison in a preview. End-to-end transfers with physical Android hardware have not been verified for this release.

## Установка и отправка

В штатном RustyFiles откройте **Настройки → Дополнения → Quick Share → Установить → Открыть**. Проверьте версию на карточке. Обновление каталога проходит отдельное согласование. Перетащите файлы и папки на панель и выберите устройство. Для отправки текста нажмите Ctrl+V. При ручной установке распакуйте весь архив, оставьте обе программы рядом и запустите `rfquickshare.exe`.

В версии 0.6.1 файлы и папки можно перетащить на EXE или свой ярлык. Если RustyFiles создал постоянный путь `%LOCALAPPDATA%\rustyfiles-addons\rfquickshare\current\rfquickshare.exe`, используйте его для ярлыка. Иначе создайте ярлык на распакованную переносную копию. Пакет не меняет Windows SendTo и не регистрирует автозапуск.

Если RustyFiles создаёт файл `look.json`, панель при запуске применяет его тему, палитру, акцент, язык, шрифт, размер текста и материал окна, включая HyperGlass. Изменения подхватываются без перезапуска, в том числе во время подготовки отправки. Проверка выполняется раз в секунду. Для старых версий RustyFiles сохранены параметры запуска.

### В тестовой сборке RustyFiles

1. Выделите один или несколько файлов и папок, нажмите правую кнопку мыши и выберите **Отправить → Quick Share**. Каждая папка станет отдельным ZIP с корневой папкой, вложенными и пустыми каталогами. Обычные файлы останутся отдельными. Передача начнётся после выбора устройства.
2. Откройте **Настройки → Дополнения → Quick Share → Настройки**. Нажмите кнопку выбора клавиш и введите сочетание. Esc отменяет ввод, Delete снимает привязку, ↺ возвращает исходное состояние. Глобальное сочетание работает из любого приложения, пока запущен RustyFiles. Выделите файлы или папки в активном списке RustyFiles и нажмите сочетание. Отправка начнётся после выбора устройства. Без выделения или из другого приложения откроется главная панель с кнопкой «Отправить из буфера» для текста или ссылки. Содержимое буфера читается только по вашему действию. Если сочетание уже зарегистрировано, останется прежняя привязка. Фоновый режим и автозапуск автоматически не включаются.
3. Здесь же включите быструю кнопку. Кнопка **Dock: правый остров** рядом с переключателем открывает настройки центра управления. Там в разделе «Быстрые кнопки» есть тот же переключатель Quick Share. В окне отправки значок QR-кода находится рядом с обновлением списка устройств. Чтобы увидеть кнопку, включите центр управления RustyFiles и ряд быстрых кнопок. Системная панель Windows не меняется.

Эти три пункта требуют изменений RustyFiles. Установка одного ZIP не добавит их в штатный хост. Клавиша и кнопка по умолчанию выключены.

### Получение и обновление

Откройте Quick Share на телефоне. Проверьте Bluetooth и доступ к локальной сети. Если устройство не появилось, обновите поиск или покажите QR-код. Для приёма откройте настройки панели, проверьте папку и выберите режим «10 минут» или «Постоянно». Включите приём и сверяйте код перед каждым подтверждением. При следующем запуске приём нужно включить вручную.

Запросы на приём, прогресс и результат отображаются в Quick Share. При входящем запросе и по завершении передачи Quick Share также показывает баннер на языке панели, если его разрешают настройки уведомлений Windows. Полученную веб-ссылку можно открыть отдельной кнопкой после проверки адреса. При активном приёме или передаче закрытие скрывает панель. Повторный запуск возвращает её. Перед обновлением или удалением дождитесь конца передачи, остановите приём и закройте панель.

Обнаружение использует Bluetooth и mDNS. Поиск или приём открывает слушающий порт TCP. Возможен запрос брандмауэра Windows. Для передачи программа может включить мобильный хот-спот или подключиться к Wi-Fi телефона. В тестовой сборке на Pixel 10 Pro дошли до сверки кода. Полный обмен в обоих направлениях с физическим Android для 0.6.1 ещё не подтверждён.

Временные архивы занимают место на диске. Приложение отказывается обходить точки повторной обработки Windows, включая соединения каталогов и некоторые облачные файлы. Скопируйте нужные данные в обычную локальную папку. Корень диска и папку с собственным рабочим каталогом упаковать нельзя. Для файлов с одинаковым именем из разных папок выберите разные имена.

## Язык интерфейса

Quick Share использует язык RustyFiles. При наличии `look.json` язык меняется автоматически. На более старых версиях хоста после смены языка снова откройте дополнение из магазина. Панель обновит подписи даже при работе в фоне. Останавливать приём не нужно. Имена файлов, устройств и полученный текст сохраняются в исходном виде.

При запуске без `look.json` и без параметров используется язык интерфейса Windows. Для выбора языка укажите, например, `rfquickshare.exe --lang fr-CA --panel`. Параметр `--lang system` возвращает язык Windows. Если подходящего перевода нет, включается английский. Все переводы встроены в EXE, интернет для них не требуется.

Переведены панель, настройки, подсказки, запросы и уведомления. Технические подробности ошибок могут остаться на языке источника. Описание в каталоге Community публикуется на английском. В исходниках есть [инструкция для переводчиков](docs/Translations.md).

## Значок

Для интерфейса используется один однотонный знак с телефоном и двумя стрелками. Его цвет следует теме RustyFiles. Исходник в `assets/quick-share.svg` также используется в патче RustyFiles. Карточка магазина, окно программы и оба EXE используют этот же рисунок.

При нажатии на кнопку центр управления передаёт панели положение, текущие цвета, материал и выбор анимации. За стекло отвечает тот же rf-glass. При открытии через магазин, «Отправить» или отдельный EXE панель использует монитор указателя и настройки профиля. Высота меняется вверх от нижней правой точки. При недоступности HyperGlass панель использует Acrylic. Для отрисовки эффекта rf-glass локально обрабатывает фон окна. В зависимости от поддержки Windows окно может отсутствовать в записи экрана.

## Разрешение брандмауэра Windows

При первом сетевом запуске после обновления с 0.3.0 или более ранней версии Windows может один раз попросить разрешение для rqs-headless.exe. Проверяйте путь в «Больше» и разрешайте только нужные сети. Windows сохраняет решение для полного пути программы. Для установки через магазин сетевой помощник теперь запускается из rfquickshare\rqs-headless.exe в каталоге дополнений. Имя каталога с версией в этот путь не входит. Перед запуском панель сверяет байты файла с помощником установленного пакета. При несовпадении атомарно заменяет рабочую копию, при ошибке останавливает запуск. Удаление дополнения удаляет и копию.

У переносного архива оставляйте оба EXE в той же папке при обновлении. Перенос в другую папку, смена профиля установки или сброс правил могут вызвать новый запрос. Панель не меняет правила брандмауэра или настройки уведомлений Windows и не открывает порты заранее. Подтверждение входящего файла и запрос брандмауэра независимы.

## Данные и сеть

Выбранный режим, папка назначения, файл блокировки и временные архивы хранятся в %LOCALAPPDATA%\rfquickshare или в rfquickshare внутри тестового профиля RUSTYFILES_CONFIG_DIR. Удаление пакета сохраняет принятые файлы и выбор папки. Никаких записей автозапуска. Помощник запускается по запросу, может открыть сетевой порт и вызвать стандартное уведомление брандмауэра. Правила брандмауэра программа не меняет. Не принимайте незнакомые запросы. Для связи с отдельными моделями может потребоваться одна локальная сеть.

## Сборка

Нужны PowerShell 7.2+, Rust MSVC x64, Visual Studio Build Tools с C++, Windows SDK и protoc. Если rc.exe лежит в нестандартной папке, укажите путь к нему в переменной RC. Проверенные версии компилятора для панели и помощника указаны в tools/Build.ps1. Установите protoc в PATH либо задайте переменную PROTOC. Выполните в корне исходников

```powershell
pwsh -File tools/Build.ps1
pwsh -File tools/Smoke.ps1 -Helper helper/target/release/rqs-headless.exe
pwsh -File tools/Package.ps1 -RustyFiles C:\src\rustyfiles
pwsh -File tools/Verify-Package.ps1 -RustyFiles C:\src\rustyfiles
```

Чтобы обновить значок, измените `assets/quick-share.svg`, перенесите его в `crates/rf-app/assets/quick-share.svg` в рабочей копии RustyFiles и обновите `integration/00-package.patch`. Запустите `cargo +1.100.1 run --release --locked --example export_icons` перед сборкой. Генератор записывает `docs/icon.svg`, `docs/icon.png` и `assets/quick-share.ico`. Сборка проверяет экспорт, упаковка сверяет десять размеров в каждом EXE.

Базовый RustyFiles указан в integration/README.md. Для самостоятельного запуска скопируйте оба EXE из архивного пакета в один каталог. Формат обмена описан в helper/headless.md. При запуске из магазина поддержаны параметры --theme и --lang. Для панели доступны --settings и --panel, для списка абсолютных путей UTF-8 JSON через stdin используйте --send-stdin.

Для публичного релиза укажите параметры `-Owner ilryz -Author ilryz` при упаковке. Архив с окончанием `-source.zip` содержит исходники обеих программ, а `-dependencies.zip` содержит исходники зависимостей Windows x64, указанные в файлах Cargo.lock. Порядок локальной проверки и ограничения приведены в docs/Verification.md. Состав и лицензии указаны в NOTICE.md.
