# Sway 0.1.1

Локальный мини-пульт Spotify для Windows 11: Tauri 2, Rust, Svelte 5 и TypeScript. Музыку воспроизводит Spotify, Sway управляет Web API. Проект не связан с Microsoft Sway или Spotify.

## Запуск и сборка

Требуются Windows 11 x64, WebView2 Runtime, Node.js 22.12+, Rust stable MSVC, Visual Studio Build Tools с Desktop development with C++ и Windows SDK. Если Rust не найден, добавьте `%USERPROFILE%\.cargo\bin` в PATH.

```powershell
npm ci
npm run tauri -- dev
```

Сборка без запуска браузерного плеера:

```powershell
npm run tauri -- build
```

Результат: `src-tauri/target/release/Sway.exe` и `src-tauri/target/release/bundle/nsis/Sway_0.1.1_x64-setup.exe`. Установщик не подписан. WebView2 при необходимости устанавливается стандартным механизмом Tauri. В Git публикуются исходники и lockfiles; exe, установщики, screenshots и результаты сборок остаются локальными.

## Подключение Spotify

1. Войдите в [Spotify Developer Dashboard](https://developer.spotify.com/dashboard). Используйте существующее приложение или создайте одно, выбрав Web API.
2. В Settings → Redirect URIs добавьте **точно** `http://127.0.0.1:43879/callback`, сохраните изменения. `localhost` не подходит.
3. Скопируйте Client ID (32 hex-символа) в мастер Sway. Client Secret не нужен.
4. Нажмите «Подключить Spotify» и разрешите доступ в системном браузере. Кнопка «Отменить вход» прекращает ожидание; сообщение connected появляется только после обмена токена и сохранения сессии. Для входа даётся 180 секунд. Порт 43879 должен быть свободен.
5. Откройте Spotify на устройстве с Premium и включите музыку. Sway не создаёт собственного Spotify Connect устройства.

В Development Mode владелец должен иметь Premium, допускается до пяти пользователей из allowlist; для нового разработчика предусмотрен один Client ID. Dashboard конкретного аккаунта нужно проверить вручную: доступа к вашему Dashboard при разработке не было. Extended Quota для личного использования не требуется. При 403 проверьте Users Management, scopes и устройство.

## Использование

Перетаскивайте окно за надпись SWAY. Кнопка Pin закрепляет его поверх остальных окон; − / ＋ переключают размеры 420×188 и 448×600 логических пикселей. Раскрытие происходит только по кнопке. Smoked Glass использует Lucide SVG, читаемую типографику, увеличенные hit areas, собственный progress track, тонкие scrollbars и короткие CSS transitions с prefers-reduced-motion. Деликатный акцент берётся из обложки один раз (кэш 24, CORS fallback); оригинал не перекрашивается. В компактном виде обложка отображается целиком; заголовки обрезаются с tooltip. В развёрнутом доступны очередь, плейлисты, shuffle, repeat, громкость и настройки. Громкость и команды отключены, когда API сообщает об ограничении устройства или действия.

Ссылку `https://open.spotify.com/track/ID` или `spotify:track:ID` можно вставить в очередь. Она добавляется в конец. Переупорядочивание, удаление и точный переход к позиции очереди не поддерживаются публичным API и не имитируются.

В плейлистах поиск работает по уже загруженным страницам. «Загрузить ещё» получает следующую страницу. ▶ запускает контекст на активном устройстве, ↗ открывает Spotify, ≡ открывает содержимое плейлиста; «Загрузить ещё» получает следующие 20 элементов. Для чужих плейлистов API может запретить содержимое; при 403 нет автоматических повторов. Право чтения определяет ответ Spotify /items; metadata-эвристика удалена.

Закрытие окна скрывает его в tray. Меню tray: показать/скрыть, переключить Always on Top, выйти. Настройки позволяют выбрать Acrylic, Mica или обычный фон без обещания размытия, непрозрачность подложки 70–100% и запуск скрытым. Автозапуск с Windows не реализован. Положение сохраняет официальный window-state plugin; режим mini сохраняется локально. При полностью потерянном мониторе окно центрируется. WorkerW не используется.

## Безопасность и запросы

- PKCE S256 и криптографически случайные verifier/state, callback слушает только loopback, проверяются state и путь.
- Refresh token хранится через `keyring` windows-native в Windows Credential Manager, запись `Sway / spotify-refresh`. Access token находится только в памяти Rust. Токены не передаются в UI и не логируются. «Отключить аккаунт» удаляет запись и очищает память и UI.
- Настройки без секретов находятся в `%APPDATA%/local.sway.player/settings.json`. Client ID — публичный идентификатор.
- Все HTTP-запросы идут из Rust, имеют таймаут. Команды разрешены по списку; произвольного HTTP или shell IPC нет. Открываемые ссылки ограничены доменами Spotify и `spotify:`.
- Scopes: `user-read-playback-state`, `user-read-currently-playing`, `user-modify-playback-state`, `playlist-read-private`, `playlist-read-collaborative`. Запись плейлистов не запрашивается.
- Playback опрашивается примерно раз в 12 секунд, только при видимом окне; прогресс вычисляется по `performance.now()`. Очередь обновляется при открытии, вручную и примерно раз в 30 секунд на своей вкладке. Плейлисты загружаются по запросу. Пользовательские команды выполняются очередью без молчаливого пропуска; независимые чтения защищены от устаревших ответов. 401 вызывает один refresh и повтор. 204 — пустое состояние, 404 — предложение открыть Spotify, 403 — объяснение доступа, 429 — общая пауза на Retry-After; QUOTA_EXCEEDED получает минимум 300 секунд паузы.
- Нет аудиозагрузки, декодирования, PCM-визуализации, scraping или автоматизации Spotify UI.

Официальные источники, сверенные при реализации: [PKCE](https://developer.spotify.com/documentation/web-api/tutorials/code-pkce-flow), [redirect URI](https://developer.spotify.com/documentation/web-api/concepts/redirect_uri), [quota modes](https://developer.spotify.com/documentation/web-api/concepts/quota-modes), [миграция February 2026](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide), [Tauri configuration](https://v2.tauri.app/reference/config/), [window-state](https://v2.tauri.app/plugin/window-state/). В новом формате используются `/items` и поле `item`, чтение чужого содержимого ограничено; legacy `track` читается только как совместимый формат ответа.

## Разработка и проверки

```powershell
npm run check
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri -- build
```

`npm run demo` открывает отдельный UI preview с явной маркировкой **DEMO MODE**. В установленном приложении он включается только кнопкой мастера; вымышленные данные не подставляются при ошибках реального Spotify. Demo не делает Spotify-запросов. Это ограниченный preview: next/previous, enqueue и volume не симулируются полностью, плейлисты не заполнены. Rust-модули: auth, spotify_client, settings; playback и очередь объединены в небольшом command-router main.rs. UI разделён на MiniPlayer, QueuePanel, PlaylistPanel, Settings, Onboarding; App координирует расширение и запросы.

Автотесты не требуют реальных credentials. Их результат и ограничения перечислены в [VALIDATION.md](VALIDATION.md). Подробная архитектура, технический долг и вопросы для независимого ChatGPT-аудита: [docs/PROJECT_AUDIT.md](docs/PROJECT_AUDIT.md). `npm audit` после обновления Vitest оставляет три low предупреждения в dev-цепочке vite-plugin-svelte → deepmerge без предлагаемого исправления; production-зависимости проверяются отдельно.

## Ручная приёмка и дальнейшие задачи

Реальный OAuth, refresh после истечения access token, проигрывание на Premium, очередь и ограничения конкретного аккаунта требуют ручной приёмки. Также нужны проверки Acrylic/Mica на Windows 11 с разным DPI, нескольких мониторах, отключении монитора, tray, клавиатуры и длительной сетевой недоступности. Подписи и установка инсталлятора на чистой машине не проверены.

В 0.1.1 исправлены silent busy drop, stale responses, синхронизация pin и rollback, 429/quota, пагинация содержимого, callback/cancel и literal pattern Client ID. Добавлены локальные HTTP-интеграционные тесты; дизайн сохранён.

Остаются: native E2E и ручная Premium-приёмка, recovery повреждённого settings.json, crash recovery credential/settings, single-instance и более полные DTO. Acrylic/DPI/multi-monitor по-прежнему требуют проверки. WorkerW и другие новые продуктовые функции в этап стабилизации не входили.

## Исправление управления и ручная приёмка

Добавлена безопасная ⓘ-диагностика: HTTP status/method/endpoint, whitelisted code/message, retry и флаг явного устройства. Ошибки 400/401/403/404/411/429/5xx и network/timeout больше не скрыты одним сообщением. Для пустых мутаций явно передаётся Content-Length: 0; device_id берётся из подтверждённого playback. См. [диагноз, команды и точные ручные шаги](docs/SPOTIFY_DIAGNOSIS.md).

На проверочной машине реальный playback вернул 204 (нет активного воспроизведения); команды в этой сессии не проверены. Потенциальная причина массового отказа — отсутствие длины тела и скрытый 411 — воспроизведена на уровне wire-контракта, но реальный статус прежнего сбоя неизвестен. Нельзя считать моки окончательным подтверждением E2E.

Acrylic использует нативное размытие Windows, Mica — отдельную системную подложку; они не равнозначны. При ошибке native API используется читаемый plain-фон с уведомлением. Снимки нативного окна подтвердили layout и различия выбранных эффектов; качество compositor blur на светлых/тёмных обоях ещё требует ручной проверки. Скриншоты остаются в локальном artifacts и не входят в Git.
