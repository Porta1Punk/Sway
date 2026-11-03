# Sway 0.1.0 — пакет для независимого технического аудита

Подготовлено 4 ноября 2026. Это описание состояния исходников, а не подтверждение готовности к стабильному использованию. Задача следующего агента — проверить выводы по коду, найти ошибки и предложить приоритеты. Разработка 0.1.1 в рамках подготовки не начиналась. Источник требований: `prompts/sway_codex_mvp_windows11.md`. Фактические проверки: `VALIDATION.md`.

## 1. Архитектура и дерево проекта

Однопроцессное desktop-приложение Tauri с WebView2 и Rust backend. Svelte работает внутри нативного окна; сервер Vite нужен только в разработке. Звук воспроизводит отдельный Spotify Connect клиент. Стороннего backend, базы аудио, Windows Media Session и собственного проигрывателя нет.

```text
src/
  App.svelte               состояние, IPC, polling, вкладки, Demo Mode
  MiniPlayer.svelte        метаданные, transport, seek
  QueuePanel.svelte        очередь / read-only содержимое playlist
  PlaylistPanel.svelte     поиск, страницы, запуск, запрос содержимого
  Settings.svelte          настройки окна и отключение аккаунта
  Onboarding.svelte        мастер Client ID и OAuth
  lib.ts                   TS-интерфейсы и функции прогресса
  demo.ts                  единственный вымышленный playback fixture
  *.test.ts                unit/component/App tests
  main.ts, style.css       точка входа и оформление
src-tauri/
  src/main.rs              command-router, Backend, setup, tray, окно
  src/auth.rs              PKCE и loopback callback
  src/spotify_client.rs    refresh, HTTP, ошибки, cooldown, URI parser
  src/playlists.rs         эвристика доступности содержимого
  src/settings.rs          публичные настройки в app_config_dir
  capabilities/main.json  разрешения WebView
  icons/icon.ico           исходный ресурс Windows, не результат сборки
  Cargo.toml, Cargo.lock   manifest и точные Rust зависимости
  tauri.conf.json          окно, CSP, dev/build, NSIS
docs/PROJECT_AUDIT.md      настоящий документ
README.md, VALIDATION.md   использование и доказательства проверок
package*.json              npm manifest и lockfile
vite.config.ts            dev port 1420, Svelte plugin
vitest.config.ts           jsdom, browser condition, setup cleanup
```

Сборки, screenshots, `node_modules`, `target`, `dist`, generated schemas и локальные credentials исключены из Git. В исходном каталоге до подготовки `.git` не было: проверяемая история начинается с импортного коммита. Старой истории с секретами здесь нет.

## 2. Стек и зафиксированные версии

Проверочная среда: Windows x64, Node 22.22.0, npm 11.13.0, rustc/cargo 1.99.1, MSVC toolchain. Версия продукта 0.1.0 во frontend, Cargo и Tauri config.

| Основная зависимость | Версия из установленного дерева / lockfile |
| --- | --- |
| Svelte | 5.57.3 (legacy reactive syntax) |
| TypeScript | 5.8.3 |
| Vite / Svelte Vite plugin | 6.4.5 / 5.1.1 |
| Tauri JS API / CLI | 2.12.4 / 2.12.4 |
| Tauri Rust / tauri-build | 2.12.5 / 2.7.4 |
| window-state plugin | 2.5.0 |
| reqwest / tokio | 0.12.28 / 1.54.1 |
| keyring | 3.6.3, feature windows-native |
| window-vibrancy | 0.6.0 явно; Tauri также тянет 0.8.1 |
| rand / sha2 / base64 | 0.8.8 / 0.10.9 / 0.22.1 |
| Vitest / jsdom | 5.1.0 / 29.1.1 |
| Testing Library Svelte / jest-dom | 5.4.2 / 7.0.1 |

Manifest использует диапазоны; для воспроизведения используйте `npm ci` и Cargo `--locked`. Два варианта window-vibrancy — технический долг, не доказанная ошибка. Аудит совместимости и лицензий транзитивных библиотек не выполнен. npm audit production и полный npm audit рассмотрены отдельно в VALIDATION.

## 3. Компоненты и контракты

`Backend` содержит `tokio::sync::Mutex<Client>` и `std::sync::Mutex<Settings>`. HTTP и refresh сериализуются одним mutex; чтение настроек короткое. IPC-команды: `get_settings`, `save_settings`, `login`, `disconnect`, `spotify`, `open_link`.

`spotify(action,arg)` разрешает ограниченный набор действий и строит URL сам. UI не задаёт произвольный host/path. Ошибки сериализуются как `ApiError { kind, message, retry_after }`; OAuth и локальные команды возвращают строки. Ответы API передаются как `serde_json::Value`: TS generics в `invoke` не выполняют runtime validation. Общая типизация DTO существует только на стороне TS, сквозного проверяемого Rust/TS-контракта нет.

`App` владеет playback, queue, playlists, settings, busy, error и таймерами. Глобальный `run()` перехватывает ошибки; при busy новая операция просто пропускается. Это компромисс, а не очередь команд. `MiniPlayer` хранит локальный draft seek, `QueuePanel` принимает callback добавления, `PlaylistPanel` фильтрует загруженный список. Отдельных ExpandedPlayer и PlaybackControls нет: их роль выполняют App и MiniPlayer.

## 4. OAuth, хранение и refresh

1. UI передаёт публичный Client ID из мастера; Rust требует 32 hex-символа.
2. `auth::authorize` сначала bind на `127.0.0.1:43879`, затем генерирует 32 случайных байта для verifier и state через rand, кодирует URL-safe base64 без padding. Challenge — SHA256 verifier, PKCE S256.
3. Системный браузер открывает accounts.spotify.com/authorize. Redirect фиксирован: `http://127.0.0.1:43879/callback`. Secret не используется. Запрашиваются только playback и чтение плейлистов.
4. Callback ждёт до 180 секунд; одно TCP-чтение ограничено 8192 байтами и 5 секундами. Проверяются путь, state, отсутствие error и наличие code.
5. Rust обменивает code на token с timeout 20 секунд. Из первоначального ответа сохраняется только refresh token. Полученный access token не используется; первый API-вызов сразу делает refresh.
6. Refresh token хранится в Windows Credential Manager через `keyring`, service `Sway`, user `spotify-refresh`. Access token существует в памяти Rust. Срок обновления — expires_in минус 60 секунд, по монотонному Instant. При ротации новый refresh сохраняется; отсутствие нового сохраняет старый.
7. 401 допускает один refresh и повтор API. 400 token endpoint интерпретируется как необходимость нового входа. Disconnect удаляет credential, access и client_id, UI очищает отображаемые данные.

Проверить независимо: сообщения callback сообщают об успехе **до** обмена code и сохранения credential; ручной HTTP parser читает поток один раз и не проверяет метод/Host; чужой callback с неверным state прекращает текущий flow. Нет кнопки отмены. OAuth удерживает Client mutex до завершения. Глобальная credential-запись рассчитана на один аккаунт/одну установку, не несколько профилей. Запись токена и settings не транзакционна; частичный сбой может оставить рассогласование. Memory zeroization не применяется. Credentials не логируются и не передаются в IPC; полный threat model не выполнялся.

## 5. Spotify API и обновление UI

| Действие | Endpoint |
| --- | --- |
| playback | GET `/me/player?additional_types=track,episode` |
| play / pause | PUT `/me/player/play`, `/me/player/pause` |
| next / previous | POST `/me/player/next`, `/me/player/previous` |
| seek / volume / shuffle / repeat | PUT соответствующего `/me/player/*` с query параметрами |
| queue / enqueue | GET / POST `/me/player/queue` |
| playlists | GET `/me/playlists?limit=20&offset=…` |
| playlist_play | PUT `/me/player/play` с context_uri |
| playlist_items | GET metadata `/playlists/{id}`, затем `/items?limit=20&offset=…` |

Playback poll каждые ~12 секунд при видимом окне; interval UI 500 мс, HTTP на каждый тик не выполняется. После команды задержка 600 мс и новый poll. Ошибка сети не переводит реальный режим в demo. UI вычисляет позицию из подтверждённой позиции и performance.now(), ограничивает duration; на паузе время не растёт. При перетаскивании seek значение poll не перезаписывает draft.

Очередь обновляется при открытии, вручную, при initial mount и вместе с playback при видимой вкладке. Track URI проверяется в Rust: track type, 22 alphanumeric ID, либо HTTPS open.spotify.com/track/. Reorder/remove/прыжок на позицию отсутствуют. Плейлисты имеют пагинацию по 20, поиск только по загруженным страницам. Содержимое показывает первые 20; backend offset есть, UI продолжения нет. `playlists::can_read` использует наличие непустого поля metadata.items либо collaborative, а не независимую проверку owner ID: это эвристика, требующая аудита с реальными ответами Dev Mode. Поддерживаются поля item и legacy track в содержимом.

204 означает null; 404 — нет активного устройства; 403 — объяснение доступа; 429 — Retry-After и общий cooldown. QUOTA_EXCEEDED распознаётся поиском строки в теле и даёт минимум 300 секунд. В повторном cooldown теряется исходный kind quota и выдаётся rate. Большие Retry-After, невалидные JSON и неожиданные схемы следует проверить. Ограничения queue/dev-mode не обходятся private endpoints или scraping.

## 6. Demo Mode

Явное включение через `?demo=1` в browser preview или кнопку мастера в приложении. `demoPlayback` — один вымышленный track без настоящей обложки и URI. Ошибки реального API не включают demo. Маркировка есть в header/footer. Play/pause, seek, shuffle, repeat меняют только память; очередь содержит fixture. Playlist fixtures отсутствуют. Next/previous, enqueue, volume не симулируются полноценно; ряд кнопок в demo выглядит активным без соответствующего эффекта. Это известная неполнота preview, а не подтверждённая работа API. В проверенных UI-путях demo не делает Spotify-запросов; отдельного полного теста изоляции всех callback нет.

## 7. Windows-интеграции

Окно без decorations, transparent=true, resizable=false; логические размеры меняет JS. Drag за SWAY. Tray icon генерируется в Rust; меню show/hide, pin toggle и exit. CloseRequested предотвращается и скрывает окно. Pin сохраняется в settings; изменение в tray не отправляет событие в UI, поэтому индикатор может устареть.

Эффекты применяются window-vibrancy. Перед выбором очищаются Acrylic/Mica. Ошибки применения игнорируются; автоматической проверки доступности/визуального результата нет. CSS задаёт тёмную подложку и opacity только подложки. Это не гарантия реального размытия или корректного fallback на любой Windows. Состояние позиции сохраняется window-state только с флагом POSITION, мини-режим — localStorage. `current_monitor()==None` вызывает center; частичное попадание за экран и runtime отключение монитора не покрыты.

Настройка start_hidden вызывает hide в setup, но последующие создание WebView/resize требуют проверки на мерцание. Автозапуск, WorkerW, системные hotkeys и single-instance plugin отсутствуют. Одновременные процессы конкурируют за callback port и один credential. Capabilities дают базовые core и несколько window permissions; scope пользовательских команд и CSP требуют отдельного security-review.

## 8. Реализованное и частичное

Реализованы кодовые пути OAuth/refresh, playback, commands, queue, playlist context, первые items, мастер, настройки, tray, pin и explicit demo. Typecheck/build/unit/component tests проходят; это не доказательство успешного Spotify E2E.

Частичны: полноценная типизация IPC, проверка ответов Spotify, playlist permission detection, content pagination, визуальный fallback, восстановление геометрии, обработка конкурирующих UI операций, интеграционное тестирование токенов. Оценка 80% в исходной отчётности — субъективная оценка реализации, не измерение качества и не основание принять релиз.

## 9. Технический долг и гипотезы для проверки

- `run()` silently drops вызовы во время busy: потенциальная потеря save, переключения вкладки или команды. Нет rollback UI-настроек при неудаче записи.
- Поле client_id входит в save_settings; смена его вне login способна рассогласовать credential и настройки.
- Mutex вокруг всех HTTP упрощает refresh, но блокирует команды на долгих запросах. UI не отменяет запросы при смене вкладок/unmount.
- Poll after command и interval могут пересекаться; lastPoll меняется до результата. Нет общего command-throttle для быстрых последовательных действий.
- Playback после ошибки остаётся последним успешным и продолжает интерполяцию до duration. Следует явно проверить stale/offline UX.
- Playlist items и queue используют один items state; проверьте быстрое переключение вкладок и ответы в неверном порядке.
- Проверки actions находятся в UI, не в Rust. Сервер Spotify остаётся конечной проверкой доступности. Некоторые defaults аргументов silently подставляют 0/false/off.
- Settings записываются целиком обычным write без atomic rename; ошибки загрузки превращаются в defaults, ошибки эффектов/tray save подавляются.
- Оригинальный manual HTTP callback слабее стандартного HTTP parser; особенно нужны fragmented requests, denial/state, slow clients и неправильные методы.
- Реальные ответы API не нормализуются, optional/null поля и изменение схемы могут вызвать frontend исключения.
- После подготовки восстановлены 20 повреждённых русских string literals в main.rs; логика команд не менялась. Нужна повторная native проверка сообщений tray и ошибок.

Эти пункты — выводы чтения кода и гипотезы, а не утверждение о воспроизведённых инцидентах. В рамках подготовки не вносились функциональные изменения 0.1.1.

## 10. Доказательства и пробелы тестирования

Смотрите VALIDATION для команд и последнего результата. Автотесты: 5 Rust, 10 UI/TS в 3 файлах. Rust: PKCE RFC vector, state/denial callback, HTTP error mapping, URI parser, permission heuristic. UI: clock/pause/clamp, seek draft, restrictions, long title, empty state, playlist search, settings callback; App test проверяет network alert и вкладки через mock IPC.

НЕТ интеграционных тестов реального HTTP/refresh rotation/backoff, Windows Credential Manager, OAuth browser callback, Tauri IPC/WebView capabilities и всей изоляции demo. Callback тестируется как функция разбора target, не как TCP listener. Settings callback в компоненте не доказывает сохранение на диск. Audit npm не заменяет security audit Rust или приложения.

Предыдущий этап подтвердил запуск exe и визуально проверил screenshot onboarding. Этот screenshot и build outputs остались локально, не включены в Git. Полной ручной приёмки Spotify Premium, tray, DPI/нескольких мониторов, эффектов, установки на чистую машину не было. Новая подготовка повторяет автоматические проверки и build; старый smoke test не следует трактовать как повторный E2E.

## 11. Порядок чтения для ChatGPT

1. `prompts/sway_codex_mvp_windows11.md` — исходные требования; сопоставить с реальным кодом.
2. `VALIDATION.md`, этот документ — уровень доказательств и непроверенные сценарии.
3. `src-tauri/src/auth.rs`, `spotify_client.rs` — OAuth, token lifecycle, ошибки и cooldown.
4. `src-tauri/src/main.rs`, `settings.rs`, `playlists.rs` — IPC, ввод, окно, persistence и разрешения.
5. `src/App.svelte`, `src/lib.ts`, `src/demo.ts` — состояние, concurrency, trust boundary, preview.
6. `src/MiniPlayer.svelte`, `QueuePanel.svelte`, `PlaylistPanel.svelte`, `Settings.svelte` — controls и краевые состояния.
7. `src-tauri/tauri.conf.json`, `capabilities/main.json`, Cargo/npm manifests и lockfiles — CSP, разрешения и supply chain.
8. Все `*.test.ts` и Rust `#[cfg(test)]` — отличить unit mocks от подтверждения E2E.

## 12. Предварительные рекомендации для 0.1.1

До разработки независимо подтвердить/опровергнуть гипотезы и оценить серьёзность. Предлагаемые приоритеты: (1) тестовый HTTP transport и token storage abstraction, refresh/rotation/429 интеграционные тесты; (2) runtime DTO validation и устойчивые UI операции вместо silent busy drop; (3) OAuth callback parser/cancel и точное сообщение об окончании входа; (4) Premium native E2E, tray/pin/settings rollback, multi-monitor/DPI и эффекты; (5) исправление подтверждённых дефектов, затем content pagination и полное demo disable/simulation. Новые функции, автозапуск и подпись обсуждать после отчёта аудита.
