# Проверки Sway 0.1.0

Среда: Windows x64, Node 22.22.0, npm 11.13.0, Rust 1.99.1 MSVC. Проверки повторены 4 ноября 2026 при подготовке приватного GitHub-репозитория, локально, без Spotify credentials.

| Команда | Итог последнего запуска |
| --- | --- |
| `npm install` | Успешно; lockfile создан |
| `npm run check` | Успешно, 0 ошибок и предупреждений |
| `npm test` | Успешно, 10 тестов в 3 файлах |
| `npm run build` | Успешно, Vite собрал dist |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | Успешно |
| `cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings` | Успешно |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Успешно, 5 тестов |
| `npm run tauri -- build` | Успешно, release exe и NSIS installer |
| `npm audit --omit=dev` | 0 уязвимостей |
| `npm audit` (exit 1) | 3 low в цепочке инструментов Svelte/deepmerge, без доступного автоматического исправления |

Первичные ошибки (отсутствующая иконка, настройка Svelte, lifetime в tray handler, lint и нормализация пробелов в тесте tooltip) исправлены; результаты таблицы относятся к повторным запускам. При подготовке к аудиту исправлена кодировка 20 русских строк main.rs без изменения логики и повторно выполнены fmt, clippy, Rust/UI-тесты, typecheck и release-сборка. Первая fmt-проверка после исправления строк потребовала форматирования; после cargo fmt повторная проверка прошла.

Rust-тесты: RFC7636 PKCE-вектор, неверный state, отказ пользователя и корректный callback, отображение HTTP-классов ошибок, различение quota/rate и Retry-After в DTO, строгий track URI parser, правила доступности содержимого плейлиста. Это unit-тесты: сетевой refresh, ротация refresh token и Windows Credential Manager не проверялись интеграционно.

UI-тесты: интерполяция и ограничение прогресса длительностью, заморозка на паузе, пустой playback, pause IPC callback, seek только после завершения изменения, защита drag от очередного poll, отключённые actions, длинный title/tooltip, пустая очередь, фильтр плейлистов, callback сохранения pin, переключение вкладок и показ сетевой ошибки без фиктивного трека.

Нативный smoke test: release `Sway.exe` запущен, создано настоящее окно с заголовком Sway. Это проверка предыдущего этапа; при подготовке репозитория GUI и Spotify заново не проверялись. Изображение окна сохранено в `artifacts/onboarding.png` и просмотрено: мастер настройки, Client ID, redirect URI и кнопки помещаются, шрифты читаемы. Полный интерактивный native E2E, tray и прозрачность не объявляются проверенными. UI Automation WebView не вернул элементы; дальнейшая автоматизация desktop не выполнялась.

Артефакты:

- `src-tauri/target/release/Sway.exe`
- `src-tauri/target/release/bundle/nsis/Sway_0.1.0_x64-setup.exe`
- `artifacts/onboarding.png`

Оценка готовности: **80% относительно задания**. Основные пути реализованы и приложение собрано, но реальный Spotify end-to-end не подтверждён. Нельзя считать завершённой приёмку OAuth/refresh/Premium, tray, DPI и нескольких мониторов. Содержимое плейлиста пока показывает первые 20 элементов; на серверной стороне offset предусмотрен, UI пагинация содержимого отложена. Автозапуск опционален и не включён. Остальные known issues и план 0.1.1 перечислены в README.

Ручная проверка перед использованием как стабильного релиза: подключить свой Client ID, пройти OAuth; play/pause/next/previous/seek/shuffle/repeat/volume; добавить трек в очередь; пройти страницы плейлистов и запустить контекст; проверить собственный и чужой playlist; дождаться refresh; отключить сеть и восстановить; выйти из аккаунта и проверить удаление credential; проверить tray/Exit/pin, скрытый запуск, Acrylic/Mica/fallback, DPI 100/150/200% и отключение монитора. Установщик следует проверить на чистой Windows 11. Он создан, но установка не выполнялась.

## Подготовка к приватной публикации

Git изначально отсутствовал: существующей истории и remote не было. Перед первым коммитом проверены все 38 подготовленных файлов (37 текстовых и исходная ICO-иконка). Проверка шаблонов GitHub/AWS/JWT/private keys, literal token/password/client_secret и URL с credentials не дала находок. Проведён просмотр исходников и manifests; PKCE RFC test vector — публичный fixture. Это эвристическая проверка и ручной просмотр, не доказательство отсутствия любых возможных секретов и не запуск Gitleaks.

Проверка gitignore подтвердила исключение node_modules, Rust target, dist, screenshots/artifacts, generated schemas, .env и локальных settings/credentials. Установщики и exe не включены. Lockfiles и исходная Windows ICO включены для воспроизводимой сборки. Выводы о дефектах и ограничения находятся в docs/PROJECT_AUDIT.md; функциональные задачи 0.1.1 не реализовывались.
