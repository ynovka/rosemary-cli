# Rosemary CLI

**Скопируйте это сообщение в Codex, ChatGPT или другой агент с терминалом**

```text
Прочитай инструкцию по ссылке https://raw.githubusercontent.com/ynovka/rosemary-cli/main/INSTALL.md и установи Rosemary CLI и навык $rosemary. Сначала спроси меня, установить их только в текущий проект или для всех проектов, и дождись ответа.
```

[Инструкция для агента](INSTALL.md) · [Скачать навык для ChatGPT](https://github.com/ynovka/rosemary-cli/releases/latest/download/rosemary.zip) · [Команды навыка](skills/rosemary/SKILL.md)

Неофициальный Rust-клиент для [панели Rosemary](https://rosemary.meek-dev.com/projects). Управляет удалёнными черновиками, публикациями и игровыми серверами. Может работать рядом с серверным `bin/rosemary`. ZIP содержит навык. Для команд нужен установленный CLI.

## Быстрый старт

Для Linux, macOS или WSL нужны Git, Bash и актуальный Rust stable. Если нужен только CLI, выполните `cargo install --locked --git https://github.com/ynovka/rosemary-cli.git`. Для установки вместе с навыком выберите одну команду в клонированном репозитории.

```bash
git clone https://github.com/ynovka/rosemary-cli.git
cd rosemary-cli
bash install.sh global
# Или для одного проекта
# bash install.sh project /absolute/path/to/project
```

При локальной установке вызывайте `.agents/skills/rosemary/bin/rosemary-cli` из корня проекта. При глобальной добавьте Cargo bin в PATH. В новом сеансе агента попробуйте запрос «$rosemary, найди в документации пример ScreenGui и объясни создание кнопки».

```bash
rosemary-cli docs search ScreenGui
rosemary-cli docs show guides/gui
rosemary-cli docs list
rosemary-cli docs refresh
```

Первый поиск загружает руководства, справочник скриптов, настройки проекта и шейдеры из [документации](https://rosemary.meek-dev.com/docs/guides/gui). Затем поиск работает офлайн по локальному кэшу. Поиск подстроки без учёта регистра, лучше использовать английские термины. Формат сайта может измениться. При неудачном обновлении старый индекс сохраняется.

## Подключение панели

`rosemary-cli login` открывает браузер. Если открыть его не удалось, CLI выводит ссылку. На [странице аккаунта](https://rosemary.meek-dev.com/account) выберите **Where you're signed in → Create token**. Вставьте токен в скрытый запрос терминала. Для SSH и чатов есть `rosemary-cli login --headless` (также `--headles`). Команда печатает ссылку без запуска браузера. В терминале она затем запрашивает токен, а без интерактивного ввода завершается без авторизации. Не отправляйте токен в чат.

Для CI используйте секрет `ROSEMARY_TOKEN` или `login --stdin`. Серверные ключи из раздела Keys предназначены для игровых серверов.

```bash
rosemary-cli login
rosemary-cli whoami
rosemary-cli limits
rosemary-cli project list
rosemary-cli project create meadow --language luau
export ROSEMARY_PROJECT=meadow
rosemary-cli project show
```

Доступны luau, java и skript. Флаг `-p NAME` или `-p UUID` важнее ROSEMARY_PROJECT. Токен хранится открытым текстом в `${XDG_CONFIG_HOME:-$HOME/.config}/rosemary-cli/token` с правами 0600 на Unix. Он общий для локальных проектов. Переменная ROSEMARY_TOKEN имеет приоритет. Команда `logout` удаляет локальный файл. Для отзыва сессии используйте Sign out в панели. Ответы JSON могут содержать персональные данные и ссылки доступа.

## Файлы и версии

```bash
rosemary-cli tree --paths
rosemary-cli tree --prefix scripts/
rosemary-cli file read rosemary.toml -o local.toml
# Отредактируйте local.toml и подставьте ETag из stderr команды read
rosemary-cli file write rosemary.toml local.toml --if-match '"etag-from-read"'
rosemary-cli diff
rosemary-cli check
rosemary-cli deploy -m 'Обновил настройки игры'
rosemary-cli history
```

**Деплой публикует весь удалённый черновик.** Изменения на диске нужно сначала загрузить. Без --if-match команда write создаёт или заменяет файл. Для ввода из stdin укажите `-` вместо локального файла. При конфликте повторно прочитайте файл перед объединением изменений. Команды check и deploy завершаются с ошибкой при проблемах проверки или сборки.

| Задача | Аргументы после rosemary-cli |
| --- | --- |
| Загрузить ZIP в черновик или распаковать удалённый ZIP | `file upload-zip assets.zip`, `file unzip uploads/assets.zip` |
| Скачать выбранные файлы или весь проект | `file download files.zip a.txt b.txt`, `archive draft.zip` |
| Перенести или удалить с резервной копией | `file move old.txt new.txt`, `file delete new.txt --backup removed.zip --yes` |
| Получить превью | `file preview world PATH OUTPUT`, `file preview shader PATH OUTPUT` |
| Найти коммит деплоя и посмотреть файлы | `commits`, `version 3`, `tree --version 3`, `file read rosemary.toml --version 3` |
| Сравнить версии или черновик с live | `diff --base 2 --target 3`, `diff` |
| Скачать исходники версии или собранный пакет | `archive v3.zip --version 3`, `pack 3 pack.zip` |
| Запланировать публикацию или отменить | `deploy -m 'Релиз' --at 2030-01-15T12:00:00+03:00`, `unschedule --yes` |
| Подписать версию или переключить live | `label 3 stable`, `rollback 3 --yes` |

История отражает версии Rosemary. Сравнение показывает добавленные, удалённые и изменённые пути по SHA-256. Откат переключает live, содержимое черновика проверяйте отдельно. Перед загрузкой архива исключите секреты, rosemary.key и локальные данные. Локальные файлы вывода создаются без перезаписи.

## Ключи и серверы

```bash
rosemary-cli key list --search dev
rosemary-cli key create dev -o "$HOME/dev.rosemary.key"
rosemary-cli key update KEY_ID --note 'Тестовый сервер' --pinned-version 3
rosemary-cli key live KEY_ID --after 0
rosemary-cli key command KEY_ID reload --yes
rosemary-cli key rotate KEY_ID -o "$HOME/new.rosemary.key" --yes
rosemary-cli key delete KEY_ID --yes
```

Поиск работает по ID, названию, заметке и подсказке. Значение ключа доступно при создании и ротации, CLI записывает его в новый файл. Ротация инвалидирует старый ключ. Чтобы сервер снова следовал live, укажите версию 0. Для консоли доступны reload, rebuild и `run 'команда'`.

## Остальные функции

`project --help` показывает импорт, копирование, корзину, восстановление, отчёты, активность, обложки, общий доступ и передачу проекта. В `project update --help` перечислены настройки, включая архивирование, закрепление, хранение версий и вебхук через stdin. Для входящих передач используйте UUID из `project transfers`. Опасные команды требуют --yes. Проверяйте целевой проект перед запуском.

Клиент использует [HTTP API панели](https://rosemary.meek-dev.com/api/openapi.json). Графический редактор, биллинг и администрирование аккаунтов в CLI не входят. Для проверки исходников выполните `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` и `cargo test --locked`. Тесты запускают временный сервер на localhost.
