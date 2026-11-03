# Проверки Sway 0.1.1

Этап стабилизации, 4 ноября 2026. Среда: Windows x64, Node 22.22.0, npm 11.13.0, Rust/Cargo 1.99.1 MSVC, WebView2 toolchain. Реальные Spotify credentials не использовались. Ветка `fix/0.1.1-stability`; базовое состояние — коммит `07910a5` версии 0.1.0.

## Автоматические проверки

| Команда | Фактический результат |
| --- | --- |
| `npm run check` | 0 ошибок, 0 предупреждений |
| `npm test` | 20 тестов в 5 файлах, успешно |
| `npm run build` | Успешно; также выполняется внутри Tauri build |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | Успешно |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings` | Успешно, включая тестовые targets |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked` | 20 тестов, успешно |
| `npm run tauri -- build` | Release exe и NSIS installer созданы |
| `npm audit --omit=dev` | 0 уязвимостей |
| `npm audit` | Exit 1: три low в dev-цепочке Svelte plugin / inspector / deepmerge; автоматического исправления нет |

Во время разработки первый Rust check выявил отсутствие Tokio macros feature в production; исправлено. Новый UI-тест OAuth выявил реальный дефект: Svelte интерполировал `{32}` в HTML pattern, блокируя валидный Client ID. После исправления literal pattern повторные тесты прошли. Приведённые результаты относятся к исправленной версии, а не к первоначальным прогонам.

## Что покрыто

**UI / TS, 20 тестов:** clock interpolation/clamp/pause; пустой playback; команды pause/seek и защита drag от poll; disabled actions; длинные заголовки; пустая очередь; поиск playlists; callback настроек; сетевой alert и вкладки; очередь команд после ошибки; инвалидация request tickets; playback-команда при незавершённом queue read; tray revision и отклонение старого события; подтверждённый pin после ошибки записи; игнорирование contents после навигации; последовательная пагинация с пропущенными unavailable rows; Demo Mode без Spotify IPC и с рабочей паузой; quota countdown и отсутствие новых reads; старый queue response после disconnect; валидная отправка формы Client ID и кнопка cancel.

**Rust, 20 тестов:** PKCE RFC7636; state/denial/duplicate query parameters; timeout и отмена future; TCP callback с неправильным методом/state/duplicate code и фрагментированным корректным запросом; HTTP completion 200/400 по результату persistence; atomic replace настроек и failure path; rollback pin при disk error; запрет записи при window error; patch validation и защита client_id; URI parser; HTTP error mapping; Retry-After (seconds/date/default/bounds).

Из них **8 асинхронных HTTP-интеграционных тестов Spotify Client** используют реальный reqwest, loopback TCP mock server и in-memory TokenStore: refresh rotation, один refresh после 401, прекращение после второго 401, 403 без повторов, API quota/cooldown, истечение rate cooldown, 429 token endpoint, 204/пустой body/неожиданный JSON/сломанный JSON, connection refused. Это интеграция transport/client, не настоящего Spotify. Один тест объединяет несколько ответов. Заголовки и формы проверяются в mock requests; фиктивные токены не являются credentials.

## Границы доказательств

- В 0.1.1 не выполнялись вход в реальный Spotify, Premium playback, ожидание реального expiry или Dev Mode проверки конкретного аккаунта.
- Credential Manager не заменяет mock store в production, но реальная запись/ротация/удаление credential не проверялись тестами. Rollback между credential и settings реализован для возвращаемых ошибок, не является транзакцией между OS-хранилищами при падении процесса.
- Unit-тест commit симулирует успешный/неуспешный pin; реальный Win32 always-on-top, tray events и межоконный native E2E вручную не проверены. UI-тесты используют mock Tauri IPC/events, не WebView2.
- OAuth TCP tests не открывают настоящий системный браузер и не выполняют реальный authorization-code exchange. Completion helper проверен отдельно от OS credential persistence.
- Новый release exe/installer собран; запуск, установка на чистую Windows, подпись, DPI/несколько мониторов, Acrylic/Mica, start_hidden и visual QA версии 0.1.1 не объявляются пройденными. Smoke test onboarding 0.1.0 был выполнен на предыдущем этапе и не подтверждает новый релиз.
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
