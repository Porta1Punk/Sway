# Проверки Sway 0.1.5

12 декабря 2026 года, Windows x64. Vitest прошёл 53 теста из 53, Cargo прошёл 35 из 35. Svelte Check, cargo fmt и Clippy прошли без замечаний.

- В отдельной сборке Tauri проверены размеры 280×148 и 300×340, сохранение при быстром переключении режимов, перезапуск, пауза, смена трека и возврат из режима обложки. Размеры задавались через API окна. Для каждого угла отдельный тест проверяет направление перетаскивания, переданное Tauri.
- В Edge проверены компактное и развёрнутое окна при разных сочетаниях ширины и высоты, включая оба минимума. Проверены уведомления, очередь, плейлисты, выбор темы, управление воспроизведением и режим обложки. Для взаимодействия с плеером использовались демоданные.
- Собраны Sway.exe и установщик NSIS, проверены номера версий. В EXE проверено отсутствие параметров тестовой сборки. Установка на чистой системе и работа с реальным устройством Spotify в этой версии не проверялись.

SHA256 локальных сборок

- `Sway.exe` — `40CAB9914773AEBD23B8873C44A3E6B8D7F09B8879DEC06818C6482345997387`
- `Sway_0.1.5_x64-setup.exe` — `4726892CFD6DF88D89ABC4E67A9FA5C93C5624787B0B250C2FBABB749929CE9F`

# Проверки Sway 0.1.4

12 декабря 2026 года, Windows x64. Vitest прошёл 51 тест из 51, Cargo прошёл 35 из 35. Проверки Svelte, cargo fmt и Clippy прошли без замечаний. Tauri собрал Sway.exe и установщик NSIS. Из готового EXE извлечён и проверен значок 32×32. Проверены номер версии и отсутствие параметров тестовой сборки.

- В отдельной сборке Tauri с демоданными проверены режим обложки, восстановление размера 128×128 после перезапуска, выравнивание сторон при изменении размера, пауза, переход вперёд и назад и возврат через Esc к окну 448×600.
- В Edge проверены три разные палитры обложек, сохранение фиксированной темы при смене трека, возврат к автоматической теме, скрытие кнопок, пробел и двойной щелчок. Повторно проверены меню тем, очередь и плейлисты в деморежиме.
- Отказ браузера при декодировании обложки и ответ нативного обработчика проверены с имитацией загрузки. Допустимые адреса серверов проверены отдельным тестом Rust. Проверку с реальным устройством Spotify и установку на чистой системе не проводили.

SHA256 локальных сборок

- `Sway.exe` — `08747AB3B7D5BD5EE990ECF95138A4903473C1A928E82438EF04A81345026737`
- `Sway_0.1.4_x64-setup.exe` — `E0308BF2DDF5E39D6B308879D1589D7EBCA3D442A0F6EF831A8D9BE552438E76`

# Проверки Sway 0.1.3

12 декабря 2026 года, Windows x64. Vitest прошёл 47 тестов из 47, Cargo прошёл 34 из 34. Svelte Check, cargo fmt и Clippy для всех целей с запретом предупреждений прошли. Tauri собрал приложение и установщик NSIS.

- У финального EXE проверены встроенная иконка и оба размера значка окна через WM_GETICON. В отдельной нативной сборке проверено меню тем. В Edge проверены выбор всех десяти тем, стрелки, Enter, Escape, закрытие по клику вне меню и интерфейс при размерах от 420×220 до 700×750.
- На тестовых данных проверены переходы по очереди, запаздывающие ответы, повторы треков, изменение порядка, отмена и позиция в плейлисте с недоступными элементами. При переходе через несколько позиций промежуточные композиции пропускаются. Команды на реальное устройство Spotify не отправлялись.
- Авторизованный запрос списка плейлистов вернул HTTP 403 с сообщением о недоступности Spotify в стране подключения. Право чтения приватных плейлистов было выдано. Подтверждена классификация ответа в клиенте. Для проверки успешной загрузки библиотеки и воспроизведения по ссылке требуется доступный в регионе Spotify.
- Установщик без цифровой подписи. Установка в чистой системе и обновление закреплённых ярлыков Windows вручную не проверялись.

SHA256 локальных сборок

- `Sway.exe` — `2461994D42C2202D114ECBACD3DC03336FCE2AEEAEE90A70CF0F8303F4FD1F9F`
- `Sway_0.1.3_x64-setup.exe` — `22DEB05E02A6488A702B02ACD0F3D9499901D83F052C169CAF944940C909907F`

# Архив проверок Sway 0.1.2

12 декабря 2026 года, Windows x64, Node 22.22.0, Rust 1.100.1 MSVC.

| Проверка | Результат |
|---|---|
| `npm run check` | 0 ошибок, 0 предупреждений |
| `npm test` | 42 из 42, 7 файлов |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked` | 32 из 32 |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` | Пройдено |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings` | Пройдено |
| `npm run tauri -- build` | Собраны Sway.exe и NSIS x64 |

### Проверки интерфейса

В Edge проверены мастер входа, очередь, поиск и просмотр плейлистов, настройки и мини-плеер. Размеры окна составляли 448×600, 448×510, 420×220 и 700×750. При эмуляции сокращённого движения после смены вкладки активных анимаций не было. Проверены отключение и восстановление звука, перемотка, изменение громкости мышью, переход между треками, пауза с клавиатуры, добавление ссылки с /intl-ru/, выход из деморежима и сохранение ввода при просмотре диагностики.

В отдельной нативной сборке Tauri с идентификатором `local.sway.previewqa` и параметром `?demo=1` получены снимки WebView2 в обоих режимах. При переключении 448×600 → 420×220 → 448×600 размер восстановился. Второй процесс завершился с кодом 0, первый продолжил работу. После проверки скорректированы отступы очереди, порядок применения ограничений размера и логика восстановления сессии. Финальный прогон Edge и автотестов выполнен после этих правок. Повторный запуск финального exe с пользовательским профилем не выполнялся.

### Границы проверки

OAuth, обновление токенов, HTTP-ошибки и ограничения устройства проверялись на тестовых данных. Реальный аккаунт Spotify Premium и его устройства не использовались. Остаются ручные проверки на нескольких мониторах с разным DPI, работы трея, установки на чистую Windows и восстановления после аварийного прерывания записи токена. Установщик без цифровой подписи.

### SHA256 локальных сборок

- `src-tauri/target/release/Sway.exe` — `BCA0F323A01F47A020BA47A00844E7D6B1DD24A183487A6C5341926D56C2D1A8`
- `src-tauri/target/release/bundle/nsis/Sway_0.1.2_x64-setup.exe` — `BF12EC89E868DF330FF92180A3577DFD67A0871072B9F72622FEC46EB5F8BB49`

# Архив проверок Sway 0.1.1

4 ноября 2026. Ветка fix/0.1.1-stability, PR #1. База последнего этапа 389fe43. Windows x64, Node 22.22.0/npm 11.13.0, Rust/Cargo 1.99.1 MSVC, WebView2. Все HTTP fixtures используют вымышленные credentials; реальные credentials не извлекались. Этот документ описывает последний повторный прогон и отделяет native layout от Premium E2E.

## Автоматические проверки

| Команда | Фактический результат |
| --- | --- |
| npm run check | 0 ошибок / 0 предупреждений |
| npm test | 36 тестов в 7 файлах, PASS |
| npm run build | Vite production, PASS |
| cargo fmt --manifest-path src-tauri/Cargo.toml --check | PASS |
| cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings | PASS |
| cargo test --manifest-path src-tauri/Cargo.toml --locked | 30 тестов, PASS |
| npm run tauri -- build | Release exe + NSIS, PASS |
| npm audit --omit=dev | 0 vulnerabilities |

Последний полный UI-прогон после разделения queue loading и busy: 36/36, 23,44 с. Rust-прогон: 30/30, 2,05 с после компиляции. fmt/Clippy выполнены для того же неизменённого Rust-кода. Frontend production bundle около 116 kB JS / 40,7 kB gzip. Audit всей dev-цепочки не повторялся на этом этапе; ранее оставались три low предупреждения Svelte-plugin/deepmerge. Production audit чист. Установщик unsigned и не устанавливался на чистую машину.

## Покрытые регрессии

- PUT/POST ACK 200/202/204: пустое тело, пробелы, OK, HTML и JSON не требуют decode. Отдельный GET с тем же не-JSON текстом отклоняется; GET schema validation сохранена.
- ACK возвращается по headers, пока response body заблокирован. HTTP status/action остаются в диагностике.
- Матрица методов/query/body/Content-Length и HTTP 400/401/403/404/429/5xx для основных команд; отдельный RESTRICTION_VIOLATED не маскируется.
- Успешная pause + ошибочный последующий playback GET: подтверждённая пауза сохраняется, ошибка подписана playback. Genuine command 403 возвращает прежнее состояние и сохраняет 403.
- Быстрые Pause/Play: immediate intent, последовательная отправка, last action serial; старый read ticket и stale eventually-consistent GET не перезаписывают свежий intent.
- Длинный compact toast: одна запись с count для повтора, controls/progress остаются в DOM, автоматическое закрытие через 4,5 с; lifecycle/disposal без оставшихся таймеров. Это jsdom/логика, не доказательство геометрии.
- Mode sizes сохраняются независимо, восстанавливаются, clamp/corrupt JSON; adaptive intervals и отсутствие hidden polling.
- Play Now: first-use warning, одна play_now IPC, Rust PUT /me/player/play с JSON uris; invalid URI/local/episode отклоняются, unplayable rows disabled; независимый queue read не выключает row Play.
- Refresh rotation, единственный refresh при конкурентных 401, второй 401 без бесконечного retry; 403 без retry; network/timeout до headers и во время body; пустые/неожиданные ответы.
- Заблокированный queue GET не задерживает pause HTTP. Disconnect/reconnect отклоняет старые 200/401/429; конкурентные 429 сохраняют longest cooldown, QUOTA_EXCEEDED минимум 300 с и согласованный countdown.
- PKCE RFC7636, callback parser/state/denial/duplicate params/fragmentation, cancel/timeout/completion; atomic settings replacement и pin rollback; UI stale revision/navigation/pagination/Demo/no Spotify IPC.
- GSMTC identity allowlist принимает Spotify Desktop и исключает чужие/browser sessions. WinRT worker компилируется и нативно регистрируется; unit test не имитирует реальные OS events.

## Измерения отзывчивости

Отдельный UI regression test с искусственной задержкой команды 120 мс измерил около 3 мс click→Svelte tick, 137 мс click→ACK, 139 мс click→matching playback GET. Утверждения теста: UI раньше ACK, ACK не раньше задержки, GET без прежних 800 мс. Это test boundary и локальная нагрузка, не hardware paint-to-photon или реальные Spotify RTT.

Rust HTTP test с 150 мс задержки headers и удерживаемым body: ACK около 169 мс, до завершения body. Моки доказывают отсутствие искусственного ожидания JSON, не применение Spotify команды сервером.

В реальной ⓘ-диагностике ui_ms/ack_ms/confirm_ms доступны отдельно; confirm_ms записывается только для matching GET. Внешняя задержка Spotify Desktop/GSMTC и remote devices на этом этапе не измерена. Polling: 2,5 / 5 / 10 с в зависимости от активности/состояния, 1,5 с settling; focus/GSMTC debounced, hidden без HTTP. Мгновенное remote обновление не обещается.

## Реальная нативная проверка Windows

Запускались debug/demo и release WebView2, захват собственного HWND через PrintWindow, адресная отправка UI-сообщений только своему renderer; screenshot/browser preview не подменяют это свидетельство. Локальные screenshots и QA scripts в ignored artifacts/, в Git не включены.

Проверено при DPI 96 (100%):

- Compact 420×220: обложка, кнопки и progress/time помещаются. Expanded 640×760 использует высоту контента, footer/grip остаются в окне.
- Безопасная ошибка invalid URI (отклоняется до Spotify HTTP) показана в свежем release в Expanded и Compact; toast не закрывает controls, затем исчезает. Более длинные строки проверены в jsdom и через ellipsis CSS, отдельный native long-message screenshot не получен.
- Программный Win32 resize собственного HWND до 640×760 вызывает настоящий native resized event; после Compact и обратного Expanded восстанавливается 640×760. После перезапуска release восстановлены Compact и затем сохранённый Expanded. Это не физическое перетаскивание grip мышью.
- Native outer/client dimensions совпали, прежняя внешняя серая полоса не видна на PrintWindow; DWM corner preference вернул ROUND. Это не доказательство отсутствия compositor outline на любых обоях/DPI. Border-color DWM query не поддержался; best-effort setter не выдаётся за подтверждённый эффект.
- Диагностика release: реальный GET playback 204 (нет активного playback), GSMTC status “listening · 1 identified Spotify sessions”. Это подтверждает регистрацию, но событие реальной смены трека не тестировалось.
- На предыдущем этапе реально проверены Onboarding, Demo Queue/Playlists/Settings со scroll и Acrylic/Mica/plain переключение. Эти снимки не доказывают реальное compositor размытие.

Foreground activation в инструментальной среде не была надёжной; глобальные clicks/drag не использовались. Поэтому физические drag/resize с первого нажатия, DPI 150%/200%, смена монитора, светлые/тёмные обои, системные углы и производительность Acrylic при растягивании **не объявляются PASS**. Их нужно проверить пользователю.

## Что остаётся проверить вручную

1. Свежий release: активное Premium устройство, Pause/Play/Next/Previous/seek/volume/shuffle/repeat. Нет ложного JSON error; настоящий 403 сохраняет action/reason. Точная причина пользовательского 403 пока неизвестна.
2. Быстрое Pause/Play, внешние изменения в Spotify Desktop и на удалённом устройстве: сопоставить UI/ACK/GET latency; проверить GSMTC hint. Нет бесконечных повторов, неверного rollback и длительного frozen state.
3. Play Now одного трека после first-use warning: проверить смену current track и честное изменение context/queue. Unsupported items disabled.
4. Drag всей свободной header области и SWAY, независимые Pin/Info/Expand/Close; native resize grip/края; восстановление двух размеров после нормального выхода через tray, DPI/monitor migration.
5. Acrylic/Mica/plain на светлых и тёмных обоях: отсутствие серой рамки/квадратных углов, читаемость, CPU/GPU и resize FPS. PrintWindow не доказывает это.
6. Native tray, Windows Credential Manager refresh после expiry, Dev Mode/Connect device restrictions, длительная сеть/cooldown, чистая установка NSIS и rollback не тестировались полностью.

Точные безопасные данные для сообщения при сбое — в [SPOTIFY_DIAGNOSIS](docs/SPOTIFY_DIAGNOSIS.md). Команды реального Spotify на этом этапе не отправлялись: не было активного устройства. Пользовательское подтверждение, что старые команды применялись, не равно приёмке новой сборки.

## Артефакты и публикация

- src-tauri/target/release/Sway.exe
- src-tauri/target/release/bundle/nsis/Sway_0.1.1_x64-setup.exe

Они локальны и исключены из Git вместе с диагностическими screenshots. В PR #1 публикуются исходники, тесты, manifests/lockfiles и документация; merge/auto-merge не выполняются. Отдельный security/supply-chain audit не проводился; проверка Git на случайные credentials выполняется перед push и не заменяет аудит.

SHA256 финальных локальных артефактов:

- Sway.exe: BED1BFDBB9B4D9171F8FADA949AF229B52846299DAF00B2D6C0BB1DBD1A63A8D
- NSIS: AD47657A9C85C21834823FDA7CC1E687008F3685A3321AEC63FC5A6ABDF90CD7

Перед push проверены 51 tracked files и diff от 389fe43: высокодостоверных token/private-key patterns не найдено; tracked exe/installer/dependencies/screenshots отсутствуют. Это эвристическая проверка, не гарантия отсутствия любых секретов.

Видимость опрашивается на локальном UI-таймере; уже начатый HTTP не отменяется при скрытии, начальный read при startup также возможен. Отсутствие hidden polling означает установившееся фоновое поведение, а не запрет единственного запроса на границе hide/startup.
