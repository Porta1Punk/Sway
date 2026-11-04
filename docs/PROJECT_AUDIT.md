# Sway 0.1.1 — состояние после стабилизации

Обновлено 4 ноября 2026 для независимого технического аудита. База — Sway 0.1.0 (`07910a5`); приоритеты стабилизации взяты из пользовательского задания и предыдущего документа аудита в Git. Отдельный внешний отчёт в workspace не найден. Этот документ описывает код и границы доказательств, а не заявляет успешный Spotify E2E. Результаты команд: [VALIDATION](../VALIDATION.md).

## 1. Архитектура и структура

Архитектура сохранена: Tauri 2/Rust backend + Svelte/TypeScript внутри WebView2. Воспроизведением занимается отдельный Spotify Connect клиент; собственного аудиоплеера, Windows Media Session fallback и удалённого backend нет. Vite обслуживает только разработку.

```text
src/App.svelte                orchestration, независимые reads, commands, events
src/requests.ts               CommandQueue, Tickets
src/MiniPlayer.svelte         transport, metadata, локальный seek draft
src/QueuePanel.svelte         queue и read-only playlist items, load more
src/PlaylistPanel.svelte      список/поиск/play/inspect playlists
src/Settings.svelte           локальный draft и patch save
src/Onboarding.svelte         Client ID, login, cancel
src/lib.ts, demo.ts           DTO, clock helpers, изолированный demo fixture
src/*.test.ts                UI/TS tests, mocked Tauri boundary
src-tauri/src/main.rs         IPC router, window, tray, settings transaction
src-tauri/src/auth.rs         PKCE, HTTP callback, deadline/cancel/completion
src-tauri/src/spotify_client.rs        HTTP, refresh, TokenStore, rate handling
src-tauri/src/spotify_client_tests.rs  loopback HTTP integration tests
src-tauri/src/settings.rs     validated patches, atomic write, rollback helper
```

Модуль `playlists.rs` с прежней эвристикой удалён. Раздельные playback/queue-модули не вводились: маленький command-router остаётся в main.rs. Конфигурации: tauri.conf.json, capabilities/main.json, Cargo.toml/lock, package.json/lock, vite/vitest/svelte configs. Иконка — исходный Windows resource. Generated schemas, dependencies, screenshots и build outputs не публикуются.

## 2. Версии и воспроизведение

Продукт 0.1.1 в npm, Cargo и Tauri. Проверочная среда: Windows x64, Node 22.22.0, npm 11.13.0, Rust/Cargo 1.99.1 MSVC. Основные зафиксированные версии сохранены: Svelte 5.57.3, TypeScript 5.8.3, Vite 6.4.5, Svelte plugin 5.1.1, Tauri JS/CLI 2.12.4, Rust Tauri 2.12.5, window-state 2.5.0, reqwest 0.12.28, Tokio 1.54.1, keyring 3.6.3, Vitest 5.1.0, jsdom 29.1.1. Добавлены tempfile 3.27.0 и httpdate 1.0.3; Tokio macros включены для production select и async tests.

Используйте `npm ci` и Cargo `--locked`. Две версии window-vibrancy (прямая 0.6.0 и транзитивная 0.8.1) остались. npm production audit чист; полный audit возвращает три low dev-предупреждения. Комплексный supply-chain/license audit Rust не выполнен.

## 3. Конкурентные операции UI

Единый `run()` и silently dropped операции удалены. `loading` содержит отдельные playback/queue/playlists/contents; `authBusy`, commandCount и saveCount относятся к критическим операциям. CommandQueue выполняет принятые команды последовательно и не блокирует очередь после rejection. Settings имеют отдельную очередь. Недоступные controls явно disabled; фоновые чтения не блокируют transport.

Tickets дают каждому read номер и epoch сессии. Новый запрос того же ресурса, навигация из contents, command-before-playback, disconnect и unmount делают старый ответ неактуальным. Queue и contentItems разделены. Ответ contents не переключает текущую вкладку. Каталоги playlists можно кэшировать после ухода со вкладки; это не навигация. Unlisten и timers очищаются при unmount. Сетевые запросы не отменяются физически: устаревшие результаты игнорируются.

Ошибки разделены по операциям; успешный poll не стирает ошибку сохранения. При ошибке playback UI помечает последние данные устаревшими и замораживает progress. Playback период ~12 секунд только при видимом окне; очередь ~30 секунд на своей вкладке, по открытию/вручную. Команды объединяют последующий refresh через 800 мс после завершения очереди. Таймер UI обновляет часы без HTTP на каждом тике.

## 4. IPC и контракты

Backend содержит Client с внутренним async Mutex<Session>, Mutex<Settings> и отдельный канал отмены OAuth. Вызовы: get_settings, save_settings, login, cancel_login, disconnect, spotify, open_link. Обычный HTTP выполняется без session mutex; refresh и credential rotation удерживают session mutex. ID аккаунта и generation читаются после получения session lock, чтобы запрос после disconnect не использовал прежний ID.

API host и path формируются Rust-router по allowlist action. Rust возвращает ApiError(kind,message,retry_after); локальные команды — строки ошибок. Ответы Spotify остаются serde_json::Value, но базовые playback/queue/page/item shapes проверяются до передачи в UI. Это минимальная структурная валидация, не полная схема всех полей Spotify. TS types не генерируются из Rust, полный сквозной типизированный контракт остаётся долгом.

## 5. OAuth и токены

Verifier/state — по 32 случайных байта, URL-safe base64 без padding; challenge S256. Client ID валидируется в Rust. Исправлен HTML pattern: `{32}` теперь передаётся как literal, а не интерполируется Svelte. Secret не нужен. Scopes не расширялись: playback read/modify и private/collaborative playlist read.

Loopback bind на 127.0.0.1:43879 выполняется до открытия системного браузера. Redirect неизменен: `http://127.0.0.1:43879/callback`. Callback читает до конца HTTP headers, максимум 8192 байт, до 5 секунд на соединение. Принимает GET /callback с state/code, отклоняет duplicate state/code/error. Неверный метод, неверный state, неполный или malformed запрос получает 400 и не прекращает ожидание корректного callback. Валидный denial завершает flow с ошибкой.

Общий deadline при ожидании и обмене — 180 секунд, HTTP exchange timeout 20 секунд. `cancel_login` использует watch channel; после завершения flow listener освобождается. Только после exchange и успешного commit refresh token/settings браузеру отправляется 200 connected. Ошибка exchange/persistence даёт 400. Commit — точка завершения: после него cancellation/timeout не объявляют уже сохранённый вход неуспешным. Ответ браузеру имеет отдельный write timeout.

Refresh хранится в Windows Credential Manager (`Sway` / `spotify-refresh`) через TokenStore production adapter; access только в памяти Rust. Тестовый adapter — in-memory, URL подмена доступна только из Rust tests. Refresh за 60 секунд до expiry, один повтор после 401, ротация записывается до применения access. Первичный access из code exchange по-прежнему не переиспользуется: первый запрос делает refresh. Disconnect/login сбрасывают access и прежний cooldown. Credential/settings rollback реализован при возвращаемой ошибке; crash-atomic транзакции между OS Credential Manager и JSON нет.

## 6. API, 429 и плейлисты

Router оставляет только официальные `/me/player`, queue, playlists и `/playlists/{id}/items`. API-ограничения не обходятся. 204/пустой успешный body — null; UI обрабатывает как пустое состояние. 403 возвращается без повторов; 404 предлагает открыть Spotify. Неожиданный JSON/основная схема — response error вместо ложного успеха.

429 в API и token endpoint идёт через общий обработчик. Retry-After понимает секунды и HTTP-date; некорректный header даёт 60 секунд, минимум 1. Защитный верхний предел — u32::MAX секунд. QUOTA_EXCEEDED даёт минимум 300 секунд. **Одинаковая фактическая длительность** используется для Rust Instant и retry_after DTO; повторное обращение во время cooldown сохраняет kind quota/rate и возвращает оставшееся время. UI показывает countdown и приостанавливает автоматические запросы. Cooldown хранится в памяти, не переживает завершение процесса; пользовательские API-команды не повторяются автоматически после ожидания.

Для playlist items больше не запрашивается metadata и не вычисляется право через owner/items/collaborative: `/items` Spotify — источник истины. Список плейлистов и содержимое имеют пагинацию по 20. Content offset считается по числу полученных raw rows, включая unavailable/null item, иначе пропуски приводили бы к неверному offset. Загрузка следующих страниц прекращается по next=null или пустой странице. UI не передаёт произвольный next URL в backend. 403 отображается как ошибка без автоматического retry. Параллельное изменение playlist сервером может сместить offset: snapshot consistency не реализована.

## 7. Настройки и Always on Top

UI отправляет patch только изменяемых полей. client_id и revision нельзя подменить через save_settings. Patch валидирует effect и finite opacity 0.7–1.0. На стороне Rust mutex удерживается через read/merge/window/persist/commit, в том числе при tray-toggle, поэтому UI patch не затрёт соседнее tray-изменение.

Сначала применяется pin, затем JSON пишется во временный файл в том же каталоге, sync_all и atomic persist-replace. Если запись не удалась, pin откатывается; подтверждённая память не меняется. Ошибка rollback сообщается явно. Effect применяется после commit. UI держит локальный draft и возвращается к подтверждённому значению после ошибки. Ревизия увеличивается при commit; settings-changed отправляется для UI и tray, settings-error сообщает ошибку tray. UI игнорирует события с более старой revision. Event delivery/реальный Win32 pin требуют ручной проверки.

## 8. Остальные Windows-интеграции

Визуальный дизайн переработан в Smoked Glass (см. актуальное дополнение ниже). Добавлены только состояния ошибок/cooldown, cancel и load more. Frameless transparent окно, logical mini/expanded sizes, tray hide/show/exit, close-to-tray, Acrylic/Mica/plain и позиция window-state остаются прежними. POSITION сохраняется плагином, mini — localStorage. Частичное выпадение за экран, runtime monitor disconnect, fallback effects и start_hidden не перерабатывались. Ошибка применения window-vibrancy переводит окно в plain fallback с отражением состояния в UI. Автозапуска, WorkerW и single-instance механизма нет.

## 9. Demo Mode

Явное включение через ?demo=1 или кнопку мастера; реальные сетевые ошибки не подставляют fixtures. Один вымышленный track, локальные pause/seek/shuffle/repeat, очередь fixture. Тест проверяет отсутствие Spotify IPC при паузе и переходе в playlists. Полная симуляция next/previous/enqueue/volume и playlist fixtures не добавлялась; это прежнее ограничение preview. Настройки demo локальны и не сохраняют Spotify-сессию. После выхода из demo мастер позволяет реальный вход.

## 10. Тесты и непроверенное

24 UI/TS tests, 26 Rust tests; содержимое и команды подробно в VALIDATION. Добавлены настоящие loopback HTTP integration tests reqwest с вымышленными tokens. UI tests используют mocked Tauri, не нативное окно. Callback tests проверяют TCP parser, malformed/state/fragmentation, timeout/cancel и completion отдельно. Pin rollback тестируется через подставные window/persistence closures. Atomic persistence проверяется реальным временным файлом.

Не проверены реальный Spotify Premium OAuth/refresh/Dev Mode, Credential Manager adapter, native tray/events, установка, подпись, DPI/multi-monitor и effects. Эти сценарии нельзя считать пройденными по unit tests. Новый exe запускался для частичной нативной визуальной проверки, описанной ниже; полная Premium E2E-приёмка не выполнялась.

## 11. Остаточный технический долг и порядок аудита

Сначала прочитайте App.svelte + requests.ts и stability.test.ts, затем auth.rs, spotify_client.rs + HTTP tests, settings.rs и main.rs, затем Tauri capabilities/CSP и manifests/lockfiles. Исходные требования остаются в prompts; они описывают 0.1.0, а не гарантии текущих тестов.

Остаются: default settings при ошибке чтения/повреждении JSON без явного recovery UI; отсутствие crash-atomic связи credential/settings; минимальная, не полная JSON validation; отсутствие transport cancellation для уже отправленных reads; нет постоянного rate-limit state между процессами; одна глобальная credential запись и конкуренция нескольких экземпляров за OAuth port; host header callback не валидируется отдельно от state; event emit и effects best effort; отсутствие внешнего CI/native E2E. В случае ошибки OS rollback возможна рассинхронизация реального pin с подтверждённым состоянием, она явно сообщается.

## 12. Дальнейшие рекомендации

До слияния выполнить ручную приёмку из VALIDATION и независимо проверить guard/ticket/revision границы. Затем обсудить typed DTO normalization, corrupt settings recovery, single-instance, credential crash recovery, более полный OAuth HTTP parser и нативные E2E. Не расширять Dev Mode scopes и не обходить 403. Новые продуктовые функции в этот этап не входили; PR предназначен для review и не сливается автоматически.

## Дополнение к PR #1: конкурентный transport

Путь: независимый UI read / очередь пользовательских команд → Tauri spotify → snapshot client_id + generation под session lock → request_in_session. Неизменяемый reqwest Client разделяется между вызовами. Блокировка снимается перед send и чтением body, затем вновь берётся для проверки поколения сессии и обработки 401/429. Медленный queue/playlist GET больше не удерживает pause/next/seek.

Выбран минимальный вариант вместо отдельных независимых Client для reads/commands: единое состояние авторизации и cooldown сохраняется. Refresh HTTP, ротация credential и login/disconnect сериализуются session mutex. Версия access token предотвращает повторный refresh для нескольких 401 от одной версии, даже если token endpoint возвращает ту же строку access token. Поколение изменяется при login/disconnect; ответы старого поколения (200/401/429) отклоняются до refresh, изменения cooldown или выдачи данных. Конкурентные 429 сохраняют максимальный deadline и признак quota.

Добавлены три теста с реальным loopback HTTP: (1) queue GET заблокирован, pause достигает endpoint и завершается до освобождения queue; затем имитируется disconnect/reconnect, поздние 200/401/429 отклоняются и не изменяют новую сессию; (2) одновременные 401 выполняют один refresh и одну ротацию; (3) конкурентные 429 не сокращают общий cooldown, следующая команда блокируется локально. Итог: 26 Rust tests и 24 UI tests. Settings/credential переход моделируется через тот же Session::clear_session, реальный Windows Credential Manager и native IPC этим тестом не покрываются.

Ограничения: команда может ждать необходимый refresh или незавершённый login, но не обычный GET; уже отправленные запросы не отменяются физически, поэтому remote side effect команды может произойти после disconnect. Запрос, прошедший проверку cooldown до поступления конкурентного 429, может уже находиться в сети; остановить его задним числом нельзя. Native/Premium ручная приёмка и остальные ограничения выше сохраняются. Новых функций и изменений дизайна нет.

## Актуальное дополнение: команды Spotify и Smoked Glass

См. [SPOTIFY_DIAGNOSIS](SPOTIFY_DIAGNOSIS.md) для доказательств и ручных шагов (из docs используйте соседний SPOTIFY_DIAGNOSIS.md). При успешных GET массовые отказы мутаций могли скрывать 411: wire-тест подтвердил отсутствие Content-Length в прежнем reqwest PUT. Теперь пустые PUT/POST явно имеют длину 0, playlist context — JSON. Реальный исходный статус не известен. На этой машине настроенная сессия реально вернула HTTP 204 на playback; активного воспроизведения не было, команды не запускались.

Новый commands.rs выделяет проверяемое построение запросов. ApiError содержит компактную boxed diagnostic запись; кольцо 32 безопасных traces в Rust доступно по get_diagnostics/кнопке ⓘ. Query/device ID/token/header не отражаются, неизвестные произвольные сообщения не логируются. Матрица 9 actions × 7 HTTP outcomes проверяет body/length/query/method/JSON/204 и конкретные ошибки. Сохранены concurrent HTTP, refresh/rotation и generations. Новые UI-тесты проверяют failed volume rollback и native compact size при startup; accent-тесты — CORS fallback и кэширование. Итог: 26 Rust tests, 24 UI/TS tests.

Smoked Glass: compact 420×188, expanded/onboarding 448×600; @lucide/svelte 1.68.0 вместо псевдоиконок, палитра charcoal/lavender, обложка без crop, локальный cover-accent sampler 12×12 с кэшем 24, CSS-переменные, typed color transition, custom seek с увеличенной областью нажатия, hover/pressed/disabled, тонкие внутренние scrollbars, сгруппированные Settings и компактные notices. prefers-reduced-motion отключает анимации; постоянной декоративной нагрузки нет.

Native effects используют Acrylic с меньшим tint alpha, отдельный Mica API и plain fallback при ошибке. Backend get_effect_status позволяет UI использовать подходящую CSS-подложку; preview_effect меняет эффект в Demo без записи пользовательских настроек. Проверены реальные debug/release окна WebView2 через PrintWindow: Compact, Expanded/Demo, Queue с cover, пустая очередь/нет устройства (реальная сессия), пустые Playlists, Settings со scroll, Onboarding, блок diagnostics, выбор Acrylic/Mica/plain. Обнаруженные default scrollbar, hover contrast и oversized startup compact исправлены. Реальный compositor backdrop на светлых/тёмных обоях PrintWindow не доказывает; screen capture не был надёжно привязан к desktop окна, поэтому визуальное качество blur остаётся ручной проверкой. Mica и Acrylic дали разные нативные снимки, не объявляются эквивалентными. Скриншоты и QA-скрипты только в ignored artifacts.

Финальные проверки: check без ошибок/предупреждений, UI/Rust tests, fmt, all-targets Clippy -D warnings, Vite release, Tauri release + NSIS; production npm audit без находок. Установщик не устанавливался. Реальные команды Premium, изменение устройства, воспроизведение playlist и визуальная приёмка compositor остаются непроверенными. Первые прогоны выявили large ApiError (исправлено Box), startup size и volume DOM rollback (исправлено и покрыто тестом); PASS относится к повторным прогонам.

Финальный native release повторно запущен после исправлений: проверены пустая очередь и восстановление Compact после перезапуска без лишней области Expanded. Отдельный HTTP-test классифицирует timeout до headers и во время чтения body. Итоговые Rust tests: 26 (13 асинхронных HTTP-интеграционных тестов плюс unit/TCP callback/settings tests). Визуальные QA-процессы завершены; пользовательские credentials не извлекались и мутации реального Spotify не выполнялись.
