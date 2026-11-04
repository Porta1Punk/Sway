# Sway 0.1.1 — состояние после стабилизации

Обновлено 4 ноября 2026 для независимого технического аудита. База — Sway 0.1.0 (`07910a5`); приоритеты стабилизации взяты из пользовательского задания и предыдущего документа аудита в Git. Отдельный внешний отчёт в workspace не найден. Этот документ описывает код и границы доказательств, а не заявляет успешный Spotify E2E. Результаты команд: [VALIDATION](../VALIDATION.md).

## 1. Архитектура и структура

Архитектура сохранена: Tauri 2/Rust backend + Svelte/TypeScript внутри WebView2. Воспроизведением занимается отдельный Spotify Connect клиент; собственного аудиоплеера или удалённого backend нет. GSMTC служит только дополнительным локальным сигналом. Vite обслуживает только разработку.

```text
src/App.svelte                orchestration, независимые reads, commands, events
src/requests.ts               CommandQueue, Tickets
src/playback-sync.ts          optimistic intent, matching, adaptive intervals
src/notifications.ts          single toast, dedupe, finite timer
src/window-layout.ts          independent bounded logical mode sizes
src/MiniPlayer.svelte         transport, metadata, локальный seek draft
src/QueuePanel.svelte         queue и read-only playlist items, load more
src/PlaylistPanel.svelte      список/поиск/play/inspect playlists
src/Settings.svelte           локальный draft и patch save
src/Onboarding.svelte         Client ID, login, cancel
src/lib.ts, demo.ts           DTO, clock helpers, изолированный demo fixture
src/*.test.ts                UI/TS tests, mocked Tauri boundary
src-tauri/src/main.rs         IPC router, window, tray, settings transaction
src-tauri/src/commands.rs     validated official Spotify request construction
src-tauri/src/media_signal.rs event-only identified Spotify GSMTC hints
src-tauri/src/auth.rs         PKCE, HTTP callback, deadline/cancel/completion
src-tauri/src/spotify_client.rs        HTTP, refresh, TokenStore, rate handling
src-tauri/src/spotify_client_tests.rs  loopback HTTP integration tests
src-tauri/src/settings.rs     validated patches, atomic write, rollback helper
```

Модуль `playlists.rs` с прежней эвристикой удалён. Раздельные playback/queue-модули не вводились: маленький command-router остаётся в main.rs. Конфигурации: tauri.conf.json, capabilities/main.json, Cargo.toml/lock, package.json/lock, vite/vitest/svelte configs. Иконка — исходный Windows resource. Generated schemas, dependencies, screenshots и build outputs не публикуются.

## 2. Версии и воспроизведение

Продукт 0.1.1 в npm, Cargo и Tauri. Проверочная среда: Windows x64, Node 22.22.0, npm 11.13.0, Rust/Cargo 1.99.1 MSVC. Основные зафиксированные версии сохранены: Svelte 5.57.3, TypeScript 5.8.3, Vite 6.4.5, Svelte plugin 5.1.1, Tauri JS/CLI 2.12.4, Rust Tauri 2.12.5, window-state 2.5.0, reqwest 0.12.28, Tokio 1.54.1, keyring 3.6.3, Vitest 5.1.0, jsdom 29.1.1. Добавлены tempfile 3.27.0, httpdate 1.0.3 и windows 0.62.2 (Media_Control/Foundation); Tokio macros включены для production select и async tests.

Используйте `npm ci` и Cargo `--locked`. Две версии window-vibrancy (прямая 0.6.0 и транзитивная 0.8.1) остались. npm production audit чист; полный audit возвращает три low dev-предупреждения. Комплексный supply-chain/license audit Rust не выполнен.

## 3. Конкурентные операции UI

Единый `run()` и silently dropped операции удалены. `loading` содержит отдельные playback/queue/playlists/contents; `authBusy`, commandCount и saveCount относятся к критическим операциям. CommandQueue выполняет принятые команды последовательно и не блокирует очередь после rejection. Settings имеют отдельную очередь. Недоступные controls явно disabled; фоновые чтения не блокируют transport.

Tickets дают каждому read номер и epoch сессии. Новый запрос того же ресурса, навигация из contents, command-before-playback, disconnect и unmount делают старый ответ неактуальным. Queue и contentItems разделены. Ответ contents не переключает текущую вкладку. Каталоги playlists можно кэшировать после ухода со вкладки; это не навигация. Unlisten и timers очищаются при unmount. Сетевые запросы не отменяются физически: устаревшие результаты игнорируются.

Ошибки разделены по операциям; успешный poll не стирает ошибку сохранения. При ошибке playback UI помечает последние данные устаревшими и замораживает progress. Playback: 2,5 с при недавней активности в фокусе, 5 с при воспроизведении, 10 с на паузе, 1,5 с при settling. Скрытое окно не делает HTTP; очередь ~30 с только на своей вкладке, по открытию/вручную. После команд immediate GET без 800 мс. Таймер UI обновляет часы без HTTP на каждом тике.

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

Визуальный дизайн переработан в Smoked Glass (см. актуальное дополнение ниже). Добавлены компактные toast/status, native resize и Play Now. Frameless transparent окно, независимые изменяемые logical mini/expanded sizes, tray hide/show/exit, close-to-tray, Acrylic/Mica/plain и позиция window-state сохранены. POSITION сохраняется плагином, mini и размеры двух режимов — localStorage. Частичное выпадение за экран, runtime monitor disconnect, fallback effects и start_hidden не перерабатывались. Ошибка применения window-vibrancy переводит окно в plain fallback с отражением состояния в UI. Автозапуска, WorkerW и single-instance механизма нет.

## 9. Demo Mode

Явное включение через ?demo=1 или кнопку мастера; реальные сетевые ошибки не подставляют fixtures. Один вымышленный track, локальные pause/seek/shuffle/repeat, очередь fixture. Тест проверяет отсутствие Spotify IPC при паузе и переходе в playlists. Полная симуляция next/previous/enqueue/volume и playlist fixtures не добавлялась; это прежнее ограничение preview. Настройки demo локальны и не сохраняют Spotify-сессию. После выхода из demo мастер позволяет реальный вход.

## 10. Тесты и непроверенное

36 UI/TS tests, 30 Rust tests; содержимое и команды подробно в VALIDATION. Добавлены настоящие loopback HTTP integration tests reqwest с вымышленными tokens. UI tests используют mocked Tauri, не нативное окно. Callback tests проверяют TCP parser, malformed/state/fragmentation, timeout/cancel и completion отдельно. Pin rollback тестируется через подставные window/persistence closures. Atomic persistence проверяется реальным временным файлом.

Не проверены реальный Spotify Premium OAuth/refresh/Dev Mode, Credential Manager adapter, native tray/events, установка, подпись, DPI/multi-monitor и effects. Эти сценарии нельзя считать пройденными по unit tests. Новый exe запускался для частичной нативной визуальной проверки, описанной ниже; полная Premium E2E-приёмка не выполнялась.

## 11. Остаточный технический долг и порядок аудита

Сначала прочитайте App.svelte + requests.ts и stability.test.ts, затем auth.rs, spotify_client.rs + HTTP tests, settings.rs и main.rs, затем Tauri capabilities/CSP и manifests/lockfiles. Исходные требования остаются в prompts; они описывают 0.1.0, а не гарантии текущих тестов.

Остаются: default settings при ошибке чтения/повреждении JSON без явного recovery UI; отсутствие crash-atomic связи credential/settings; минимальная, не полная JSON validation; отсутствие transport cancellation для уже отправленных reads; нет постоянного rate-limit state между процессами; одна глобальная credential запись и конкуренция нескольких экземпляров за OAuth port; host header callback не валидируется отдельно от state; event emit и effects best effort; отсутствие внешнего CI/native E2E. В случае ошибки OS rollback возможна рассинхронизация реального pin с подтверждённым состоянием, она явно сообщается.

## 12. Дальнейшие рекомендации

До слияния выполнить ручную приёмку из VALIDATION и независимо проверить guard/ticket/revision границы. Затем обсудить typed DTO normalization, corrupt settings recovery, single-instance, credential crash recovery, более полный OAuth HTTP parser и нативные E2E. Не расширять Dev Mode scopes и не обходить 403. Новые продуктовые функции в этот этап не входили; PR предназначен для review и не сливается автоматически.

## 13. Актуальный transport и дефект успешных ответов

База последнего этапа — 389fe43. Подтверждённый кодом/HTTP-регрессией дефект: непустой успешный body mutation ошибочно требовал JSON. Теперь успешный PUT/POST 2xx возвращает Null по headers, без ожидания/декодирования body; GET сохраняет строгую JSON и базовую shape validation. Точный body пользовательской сессии не получен. Предыдущая гипотеза 411 не объясняет действие, которое фактически применилось. См. [SPOTIFY_DIAGNOSIS](SPOTIFY_DIAGNOSIS.md).

Путь: UI CommandQueue или независимый read → Tauri spotify → action allowlist в commands.rs → snapshot client_id/generation → Client::request_named. Имя исходной операции передаётся до traces: play_now не теряется под общим play. Безопасный trace включает action/method/endpoint/status/retry/whitelisted reason/device_selected. Query, IDs, headers и credentials не выводятся. GET decode/shape errors также несут свой trace.

Один неизменяемый reqwest Client; Mutex<Session> не удерживается на обычном HTTP. Snapshot/version до send; epoch проверяется после headers ACK или read body. Refresh HTTP и credential rotation удерживают session mutex. Simultaneous 401 refresh выполняется один раз по token version; старые 200/401/429 после disconnect/reconnect отклоняются до изменения новой сессии. Конкурентные 429 сохраняют максимальный deadline. Команда может ждать необходимый refresh, но не медленный независимый queue GET. Уже отправленный запрос физически не отменяется, side effect после disconnect возможен.

Реальный 403 не маскируется. Его фактическая причина при быстром Pause/Play неизвестна без безопасного trace. Тест RESTRICTION_VIOLATED доказывает классификацию/rollback, не диагноз реального аккаунта. Последовательные ACK не гарантируют порядок применения внутри Spotify.

## 14. Optimistic state, уведомления и синхронизация

App хранит confirmed отдельно от отображаемого p. intent() немедленно применяет детерминированные play/pause/seek/volume/shuffle/repeat; ACK обновляет confirmed, отказ latest action возвращает confirmed. Complementary pause/resume restriction снимается только локальным intent для последовательного переключения; остальные device/action ограничения сохраняются. Команды не блокируют кнопку глобальным busy, сохраняют порядок CommandQueue. Последняя serial защищает более новое намерение от более раннего ACK/rollback. Tickets инвалидируют read, начатый до команды. После ACK несоответствующий GET игнорируется не дольше 4,5 с; после этого API авторитетен. Ошибка GET замораживает progress, но не отменяет успешную mutation и не меняет is_playing на паузу.

notices: одна фиксированная строка 28 px под header, один toast, TTL 4,5 с, dismiss, count/dedupe. Тот же отказ подавляется до успеха этой операции; история остаётся. Длинный текст ellipsis/title, кнопка закрытия не сжимается. Network/timeout/rate/quota — компактный длительный status/countdown, без повторяющихся всплывающих ошибок. Rust traces 32 + UI error history 32 + latency ring 16 доступны через ⓘ. Таймеры/listeners очищаются при unmount, toast при hide; HTTP не отменяется.

Adaptive polling описан в разделе 3. Фокус/возврат из tray даёт debounced refresh. Event-only GSMTC worker в MTA подписывается на PlaybackInfoChanged/MediaPropertiesChanged и SessionsChanged, принимает только Spotify.exe или SpotifyAB.SpotifyMusic_* !Spotify. Чужие/browser sessions не сопоставляются. Не читает native metadata и не управляет сессией: только debounced hint для Web API, минимум 1 с между hint reads. При отсутствии GSMTC — adaptive polling. Subscription Drop/Exit снимают обработчики и закрывают worker. Неизвестный variant Spotify identity пропускается безопасно; удалённые устройства остаются на polling. get_media_status показывает best-effort статус регистрации.

Метрики ui_ms (click→Svelte tick), ack_ms (click→IPC ACK), confirm_ms (click→matching GET); если matching GET нет, confirm_ms отсутствует. На mocked IPC с 120 мс задержки: ~3 / 137 / 139 мс. Rust HTTP с 150 мс до headers и заблокированным body: ~169 мс ACK. Реальная сеть/событийная задержка Desktop не измерены. См. VALIDATION для границ измерений.

## 15. Windows frame, drag и resize

Один механизм data-tauri-drag-region на header, brand и вложенной подписи; ручной startDragging удалён. Кнопки nav вне drag targets. shadow:false, decorations:false, transparent:true. DWM best effort: DWMWA_WINDOW_CORNER_PREFERENCE=ROUND и DWMWA_BORDER_COLOR=NONE через официальный DwmSetWindowAttribute. На неподдерживаемом OS неуспех не ломает окно. Acrylic и Mica остаются разными native эффектами; plain fallback имеет читаемую CSS-подложку. CSS внешний border убран, оставлен тонкий внутренний свет. OS frame нельзя проверить HTML-preview.

resizable:true; нижний правый SVG grip вызывает официальный startResizeDragging(SouthEast), permissions минимально расширены. Compact: 420×220…700×320; Expanded: 448×510…1100×1000 logical px. localStorage хранит sway-size-compact/expanded независимо, clamp защищает повреждённые значения. Native onResized с debounce 200 мс переводит physical size через scaleFactor, пропускает programmatic mode resize; onFocusChanged актуализирует playback. Позиция и offscreen recovery window-state сохранены. При переключении восстанавливается выбранный размер, а не default. Lists flex/overflow используют дополнительную высоту. Физическая работа grip и смена DPI/монитора ещё требуют приёмки.

PrintWindow нативного WebView2 при 100% показал Compact 420×220 без перекрытия прогресса, Expanded и resize 640×760 с обратным восстановлением размеров. Native outer/client dimensions совпали, явная прежняя серая margin не видна; DWM corner query вернул ROUND. Это частичная native layout проверка, не проверка compositor на светлых/тёмных обоях. Инъекция сообщений только в renderer и программный Win32 resize не доказывают физический drag/grip, DPI 150/200% или Acrylic FPS. Снимки/QA scripts только ignored artifacts.

## 16. Queue Play Now

Строка имеет hover/focus Play button и active URI highlight. Rust play_now валидирует track URI через общий track_uri helper, формирует PUT /me/player/play с JSON uris:[uri]. No next-loop, private endpoint или обещания jump-to-queue-index. Первое использование — доступный modal с предупреждением о смене context/последующей очереди; подтверждение сохраняется локально. Unsupported local/episode/is_playable=false отключены. После ACK current playback и queue актуализируются независимо; known item оптимистически отображается и возвращается при отказе. Demo использует только вымышленный локальный fixture, Spotify IPC нет.

## 17. Приоритет следующего аудита

Проверить App serial/confirmed/expected границы при множественных отказах, lifecycle GSMTC и resource cleanup, window resizing/monitor migration и реальные Spotify traces. Сначала открыть spotify_client.rs + HTTP tests, commands.rs, App.svelte + stability.test.ts, playback-sync.ts/notifications.ts/window-layout.ts, media_signal.rs, затем capabilities/config и сохранение settings. Полная Premium и физическая Windows-приёмка остаются обязательны перед merge. Не расширять продукт до её результатов.

Native release дополнительно подтвердил compact toast без перекрытия и его исчезновение, восстановление mode sizes после перезапуска; GSMTC зарегистрировал 1 идентифицированную сессию. Событийная реакция на реальное Spotify действие пока не измерена. Окончательные результаты и непроверенное — VALIDATION.

Видимость опрашивается на локальном UI-таймере; уже начатый HTTP не отменяется при скрытии, начальный read при startup также возможен. Отсутствие hidden polling означает установившееся фоновое поведение, а не запрет единственного запроса на границе hide/startup.
