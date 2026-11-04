# Spotify: подтверждённый дефект ответов и ручная диагностика

Обновлено 4 ноября 2026, PR #1, база этого этапа 389fe43.

## Ложная ошибка после применённой команды

В прежнем Client каждый непустой успешный HTTP body проходил serde_json::from_slice, включая PUT/POST управления. Ответ 200 с текстом OK/пробелами/HTML давал response error уже после применения действия. Это воспроизведено loopback HTTP-тестом; пустой 204 также проверен. Точное тело ответа пользовательской сессии не получено, поэтому нельзя утверждать, какой именно не-JSON body вернул её endpoint. Дефект кода и его соответствие описанному симптому подтверждены.

Теперь GET и mutation обрабатываются раздельно. Управляющий 2xx — ACK по статусу: тело не читается и не декодируется. Сохраняются action, method, endpoint, status и проверка session generation. GET остаётся строго проверяемым JSON/shape; 204/пустой ответ означает null. Отдельный тест удерживает body после headers: ACK возвращается до его освобождения. HTTP 4xx/5xx по-прежнему читаются для безопасной классификации.

UI хранит успешность команды отдельно от последующего GET. Например command:pause успешно завершилась, затем playback вернул неверную схему: кнопка остаётся на подтверждённой паузе, ошибка подписана playback. История ⓘ позволяет различить первичную команду, playback и queue.

Предыдущая гипотеза о скрытом 411 относилась к более раннему отказу. Wire-тест подтверждает необходимость Content-Length: 0 для bodyless запросов, исправление сохранено. **Она не объясняет новый подтверждённый пользователем случай, когда действие фактически выполнено.**

## Настоящий HTTP 403 — отдельный отказ

Причина реального 403 при быстром Pause/Play пока не установлена: нет безопасного trace конкретного отказа. Возможны restrictions устройства/состояния, scopes, Premium или Dev Mode, но это варианты расследования, а не диагноз. Spotify отмечает, что порядок применения нескольких Player API вызовов не гарантируется. Sway сериализует ACK команд и использует явные play/pause, не повторяет 403 и не объявляет его успехом. Тесты проверяют RESTRICTION_VIOLATED, статус 403, rollback и отсутствие бесконечного retry. API ACK ещё не гарантирует, что следующий GET уже отразил действие.

## Контракты

| Action | Метод / endpoint | Данные |
| --- | --- | --- |
| play / pause | PUT /me/player/play, /pause | Пустое тело, Content-Length: 0 |
| next / previous | POST /me/player/next, /previous | Пустое тело |
| seek / volume | PUT /me/player/seek, /volume | position_ms / volume_percent query |
| shuffle / repeat | PUT /me/player/shuffle, /repeat | state query |
| playlist | PUT /me/player/play | JSON context_uri |
| play_now | PUT /me/player/play | JSON uris: [валидный track URI] |
| enqueue | POST /me/player/queue | Валидный track URI query |

Явный device_id берётся из playback, query и сам ID в диагностике не выводятся. API остаётся источником истины об активном устройстве и поддерживаемых действиях. Никакого private API или имитации перехода по queue position нет. Play Now может заменить context/очередь: первое использование требует подтверждения.

## Безопасность и ошибки

Диагностика содержит исходный action (включая play_now), HTTP method, endpoint без query, status, whitelisted reason/message, Retry-After, факт явного выбора устройства. Нет Authorization, access/refresh token, ID устройства, credentials или произвольного сырого response body. Кольца: 32 traces Rust, 32 UI errors, 16 записей latency. GET parse/shape error также прикрепляет trace исходного GET.

400 — запрос/состояние; 401 — один сериализованный refresh/retry; 403 — доступ/restriction без retry; 404 — устройство/ресурс; 429 — общий cooldown; 5xx — сервер; network и timeout отдельны. QUOTA_EXCEEDED даёт минимум 300 секунд и согласованный countdown. Refresh rotation, longest shared cooldown и old-session rejection сохранены и проверены конкурентными HTTP-тестами.

## Синхронизация и измерения

Оптимистические play/pause/seek/volume/shuffle/repeat отображаются до ACK, ошибка возвращает подтверждённое состояние. Новая команда инвалидирует старый playback ticket; после ACK immediate GET, без прежних 800 мс. Противоречащий ожидаемому результату GET игнорируется до 4,5 с, затем API снова авторитетен. Это ограниченная eventual-consistency защита, не вечное удержание локального состояния.

Playback polling: 2,5 с после активности в фокусе, 5 с при playback, 10 с на паузе, 1,5 с при settling. Проверка часов каждые 500 мс не означает HTTP каждые 500 мс. Скрытое окно не опрашивается; фокус и GSMTC дают debounced hint с минимумом 1 с между такими reads. GSMTC принимает только идентифицированный Spotify Desktop, никогда не чужую/браузерную сессию; данные остаются из Web API. Нет гарантии мгновенных событий удалённого устройства.

Измерено на mocked Tauri boundary: click→Svelte tick около 3 мс, click→ACK 137 мс, click→matching GET 139 мс при искусственных 120 мс ожидания команды. Отдельный Rust HTTP-тест: ACK около 169 мс при 150 мс до headers и заблокированном body. Это не Premium E2E и не latency реальной сети. Диагностика показывает ui_ms, ack_ms и confirm_ms только при matching GET; отсутствие confirm_ms означает отсутствие измеренного подтверждения.

## Короткая ручная приёмка

1. Запустите свежий release, включите один трек в Spotify Desktop Premium. В ⓘ проверьте GET playback 200 и статус GSMTC. 204 означает отсутствие текущего playback; нельзя считать его проверкой команд.
2. Один раз Pause, затем Play; Next/Previous, seek, volume, shuffle/repeat. UI должен реагировать сразу, без ложного JSON error. Если действие отказало, откройте ⓘ после toast: сообщите action, method, endpoint, status, safe reason/message, device_selected, ui_ms/ack_ms/confirm_ms. Токены и полный сетевой дамп не нужны.
3. Быстро чередуйте Pause/Play несколько раз. При 403 запишите точный исходный action и Spotify reason, тип активного устройства, итоговое состояние в Spotify. Не повторяйте тест бесконечно; при 429 дождитесь countdown.
4. Измените playback в Spotify Desktop, затем на удалённом устройстве. Сравните время до соответствующего GET/изменения кнопки; локальный GSMTC и remote polling оцениваются отдельно.
5. Нажмите Play у строки очереди: прочитайте предупреждение об изменении context, подтвердите один раз, проверьте текущий трек и новую очередь. Для local/episode/unplayable действие disabled.

На этом этапе реальные мутации Spotify не выполнялись. Ранее реальный GET вернул 204 при отсутствии устройства. Окончательная Premium-приёмка и воспроизведение реального 403 требуют пользователя.

Официальные источники: [Start/Resume Playback](https://developer.spotify.com/documentation/web-api/reference/start-a-users-playback), [Player API](https://developer.spotify.com/documentation/web-api/reference/get-information-about-the-users-current-playback), [Tauri drag regions](https://v2.tauri.app/learn/window-customization/), [GSMTC](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager).
