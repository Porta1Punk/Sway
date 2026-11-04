# Проверки Sway 0.1.1

Этап стабилизации, 4 ноября 2026. Среда: Windows x64, Node 22.22.0, npm 11.13.0, Rust/Cargo 1.99.1 MSVC, WebView2 toolchain. Реальные Spotify credentials не использовались. Ветка `fix/0.1.1-stability`; базовое состояние — коммит `07910a5` версии 0.1.0.

## Автоматические проверки

| Команда | Фактический результат |
| --- | --- |
| `npm run check` | 0 ошибок, 0 предупреждений |
| `npm test` | 24 теста в 6 файлах, успешно |
| `npm run build` | Успешно; также выполняется внутри Tauri build |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | Успешно |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings` | Успешно, включая тестовые targets |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked` | 26 тестов, успешно |
| `npm run tauri -- build` | Release exe и NSIS installer созданы |
| `npm audit --omit=dev` | 0 уязвимостей |
| `npm audit` | Exit 1: три low в dev-цепочке Svelte plugin / inspector / deepmerge; автоматического исправления нет |

Во время разработки первый Rust check выявил отсутствие Tokio macros feature в production; исправлено. Новый UI-тест OAuth выявил реальный дефект: Svelte интерполировал `{32}` в HTML pattern, блокируя валидный Client ID. После исправления literal pattern повторные тесты прошли. Приведённые результаты относятся к исправленной версии, а не к первоначальным прогонам.

## Что покрыто

**UI / TS, 24 теста:** clock interpolation/clamp/pause; пустой playback; команды pause/seek и защита drag от poll; disabled actions; длинные заголовки; пустая очередь; поиск playlists; callback настроек; сетевой alert и вкладки; очередь команд после ошибки; инвалидация request tickets; playback-команда при незавершённом queue read; tray revision и отклонение старого события; подтверждённый pin после ошибки записи; игнорирование contents после навигации; последовательная пагинация с пропущенными unavailable rows; Demo Mode без Spotify IPC и с рабочей паузой; quota countdown и отсутствие новых reads; старый queue response после disconnect; валидная отправка формы Client ID и кнопка cancel.

**Rust, 26 тестов:** PKCE RFC7636; state/denial/duplicate query parameters; timeout и отмена future; TCP callback с неправильным методом/state/duplicate code и фрагментированным корректным запросом; HTTP completion 200/400 по результату persistence; atomic replace настроек и failure path; rollback pin при disk error; запрет записи при window error; patch validation и защита client_id; URI parser; HTTP error mapping; Retry-After (seconds/date/default/bounds).

Из них **13 асинхронных HTTP-интеграционных тестов Spotify Client** используют реальный reqwest, loopback TCP mock server и in-memory TokenStore: refresh rotation, один refresh после 401, прекращение после второго 401, 403 без повторов, API quota/cooldown, истечение rate cooldown, 429 token endpoint, 204/пустой body/неожиданный JSON/сломанный JSON, connection refused. Это интеграция transport/client, не настоящего Spotify. Один тест объединяет несколько ответов. Заголовки и формы проверяются в mock requests; фиктивные токены не являются credentials.

## Границы доказательств

- В 0.1.1 не выполнялись вход в реальный Spotify, Premium playback, ожидание реального expiry или Dev Mode проверки конкретного аккаунта.
- Credential Manager не заменяет mock store в production, но реальная запись/ротация/удаление credential не проверялись тестами. Rollback между credential и settings реализован для возвращаемых ошибок, не является транзакцией между OS-хранилищами при падении процесса.
- Unit-тест commit симулирует успешный/неуспешный pin; реальный Win32 always-on-top, tray events и межоконный native E2E вручную не проверены. UI-тесты используют mock Tauri IPC/events, не WebView2.
- OAuth TCP tests не открывают настоящий системный браузер и не выполняют реальный authorization-code exchange. Completion helper проверен отдельно от OS credential persistence.
- Новый release exe запускался для layout и read-only playback диагностики (подробности ниже). Установка на чистую Windows, подпись, DPI/несколько мониторов, start_hidden и полноценная compositor QA не объявляются пройденными. Smoke test onboarding 0.1.0 был выполнен на предыдущем этапе и не подтверждает новый релиз.
- Не проверялись многосуточная работа, изменения плейлиста во время offset pagination и несколько одновременно запущенных экземпляров.

## Локальные артефакты

- `src-tauri/target/release/Sway.exe`
- `src-tauri/target/release/bundle/nsis/Sway_0.1.1_x64-setup.exe`

Они исключены из Git. Тестовые фикстуры содержат только вымышленные значения. Перед push проверяются staged diff, состав файлов и шаблоны секретов; такая проверка не заменяет профессиональный security audit.

## Ручная приёмка перед слиянием

1. Войти с собственным Client ID/Premium; cancel до callback и во время обмена, denial, timeout, занятый порт, повторный вход после отмены.
2. Сверить tray pin, кнопку pin и Settings при быстрых изменениях, перезапуске и отказе диска; проверить Windows Credential Manager и disconnect.
3. Play/pause/skip/seek/shuffle/repeat/volume, ограниченное устройство, потеря и восстановление сети, быстрые повторные действия, скрытие/возврат окна.
4. Собственный и чужой playlist: 403 должен показывать объяснение без автоматического обхода; пройти несколько страниц, включая unavailable items.
5. Проверить rate/quota UX на разрешённом тестовом стенде, не создавая искусственную нагрузку на Spotify; сверить countdown с возобновлением polling.
6. Проверить установку, tray/Exit, DPI 100/150/200%, несколько мониторов, Acrylic/Mica/fallback. Существующие ограничения перечислены в `docs/PROJECT_AUDIT.md`.

## Дополнение к PR #1: конкурентный transport

Путь: независимый UI read / очередь пользовательских команд → Tauri spotify → snapshot client_id + generation под session lock → request_in_session. Неизменяемый reqwest Client разделяется между вызовами. Блокировка снимается перед send и чтением body, затем вновь берётся для проверки поколения сессии и обработки 401/429. Медленный queue/playlist GET больше не удерживает pause/next/seek.

Выбран минимальный вариант вместо отдельных независимых Client для reads/commands: единое состояние авторизации и cooldown сохраняется. Refresh HTTP, ротация credential и login/disconnect сериализуются session mutex. Версия access token предотвращает повторный refresh для нескольких 401 от одной версии, даже если token endpoint возвращает ту же строку access token. Поколение изменяется при login/disconnect; ответы старого поколения (200/401/429) отклоняются до refresh, изменения cooldown или выдачи данных. Конкурентные 429 сохраняют максимальный deadline и признак quota.

Добавлены три теста с реальным loopback HTTP: (1) queue GET заблокирован, pause достигает endpoint и завершается до освобождения queue; затем имитируется disconnect/reconnect, поздние 200/401/429 отклоняются и не изменяют новую сессию; (2) одновременные 401 выполняют один refresh и одну ротацию; (3) конкурентные 429 не сокращают общий cooldown, следующая команда блокируется локально. Итог: 26 Rust tests и 24 UI tests. Settings/credential переход моделируется через тот же Session::clear_session, реальный Windows Credential Manager и native IPC этим тестом не покрываются.

Ограничения: команда может ждать необходимый refresh или незавершённый login, но не обычный GET; уже отправленные запросы не отменяются физически, поэтому remote side effect команды может произойти после disconnect. Запрос, прошедший проверку cooldown до поступления конкурентного 429, может уже находиться в сети; остановить его задним числом нельзя. Native/Premium ручная приёмка и остальные ограничения выше сохраняются. Новых функций и изменений дизайна нет.

## Актуальное дополнение: команды Spotify и Smoked Glass

См. [SPOTIFY_DIAGNOSIS](docs/SPOTIFY_DIAGNOSIS.md) для доказательств и ручных шагов (из docs используйте соседний SPOTIFY_DIAGNOSIS.md). При успешных GET массовые отказы мутаций могли скрывать 411: wire-тест подтвердил отсутствие Content-Length в прежнем reqwest PUT. Теперь пустые PUT/POST явно имеют длину 0, playlist context — JSON. Реальный исходный статус не известен. На этой машине настроенная сессия реально вернула HTTP 204 на playback; активного воспроизведения не было, команды не запускались.

Новый commands.rs выделяет проверяемое построение запросов. ApiError содержит компактную boxed diagnostic запись; кольцо 32 безопасных traces в Rust доступно по get_diagnostics/кнопке ⓘ. Query/device ID/token/header не отражаются, неизвестные произвольные сообщения не логируются. Матрица 9 actions × 7 HTTP outcomes проверяет body/length/query/method/JSON/204 и конкретные ошибки. Сохранены concurrent HTTP, refresh/rotation и generations. Новые UI-тесты проверяют failed volume rollback и native compact size при startup; accent-тесты — CORS fallback и кэширование. Итог: 26 Rust tests, 24 UI/TS tests.

Smoked Glass: compact 420×188, expanded/onboarding 448×600; @lucide/svelte 1.68.0 вместо псевдоиконок, палитра charcoal/lavender, обложка без crop, локальный cover-accent sampler 12×12 с кэшем 24, CSS-переменные, typed color transition, custom seek с увеличенной областью нажатия, hover/pressed/disabled, тонкие внутренние scrollbars, сгруппированные Settings и компактные notices. prefers-reduced-motion отключает анимации; постоянной декоративной нагрузки нет.

Native effects используют Acrylic с меньшим tint alpha, отдельный Mica API и plain fallback при ошибке. Backend get_effect_status позволяет UI использовать подходящую CSS-подложку; preview_effect меняет эффект в Demo без записи пользовательских настроек. Проверены реальные debug/release окна WebView2 через PrintWindow: Compact, Expanded/Demo, Queue с cover, пустая очередь/нет устройства (реальная сессия), пустые Playlists, Settings со scroll, Onboarding, блок diagnostics, выбор Acrylic/Mica/plain. Обнаруженные default scrollbar, hover contrast и oversized startup compact исправлены. Реальный compositor backdrop на светлых/тёмных обоях PrintWindow не доказывает; screen capture не был надёжно привязан к desktop окна, поэтому визуальное качество blur остаётся ручной проверкой. Mica и Acrylic дали разные нативные снимки, не объявляются эквивалентными. Скриншоты и QA-скрипты только в ignored artifacts.

Финальные проверки: check без ошибок/предупреждений, UI/Rust tests, fmt, all-targets Clippy -D warnings, Vite release, Tauri release + NSIS; production npm audit без находок. Установщик не устанавливался. Реальные команды Premium, изменение устройства, воспроизведение playlist и визуальная приёмка compositor остаются непроверенными. Первые прогоны выявили large ApiError (исправлено Box), startup size и volume DOM rollback (исправлено и покрыто тестом); PASS относится к повторным прогонам.

Финальный native release повторно запущен после исправлений: проверены пустая очередь и восстановление Compact после перезапуска без лишней области Expanded. Отдельный HTTP-test классифицирует timeout до headers и во время чтения body. Итоговые Rust tests: 26 (13 асинхронных HTTP-интеграционных тестов плюс unit/TCP callback/settings tests). Визуальные QA-процессы завершены; пользовательские credentials не извлекались и мутации реального Spotify не выполнялись.
