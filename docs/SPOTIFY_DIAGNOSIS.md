# Spotify control: диагностика и границы исправления

## Что установлено

Пользователь подтвердил, что чтения работают, а команды массово показывают «Spotify временно недоступен». В 3e0b4fc map_error действительно сводил HTTP 400, 411 и многие другие статусы к network-сообщению. Это доказанный дефект диагностики, но по старому сообщению нельзя восстановить реальный статус Spotify.

Wire-тест с установленным reqwest воспроизвёл отсутствие Content-Length в прежнем bodyless PUT. Spotify edge может отклонить такие мутации с 411 Length Required. Все PUT/POST без JSON теперь явно отправляют Content-Length: 0; playlist context использует application/json с корректной длиной. Это наиболее обоснованная общая причина отказа всех мутаций при рабочих GET, **но реальный HTTP 411 пользовательской сессии пока не зафиксирован**. Не следует считать гипотезу доказанным инцидентом на стороне Spotify.

На этой машине найдена настроенная сессия. Release-приложение успешно сделало реальные GET playback с ответом **204**. Активного воспроизведения/устройства в этот момент не было, поэтому мутации не выполнялись, чужое воспроизведение не запускалось и E2E-команды не объявляются исправленными окончательно.

## Проверенные контракты

| Action | Метод и endpoint | Данные |
| --- | --- | --- |
| play / pause | PUT /me/player/play, /pause | Пустое тело, Content-Length: 0 |
| next / previous | POST /me/player/next, /previous | Пустое тело, Content-Length: 0 |
| seek | PUT /me/player/seek | position_ms, без JSON |
| volume | PUT /me/player/volume | volume_percent, без JSON |
| shuffle | PUT /me/player/shuffle | state=true/false, без JSON |
| repeat | PUT /me/player/repeat | state=off/context/track, без JSON |
| playlist_play | PUT /me/player/play | JSON context_uri |

Когда последнее подтверждённое playback содержит device.id, UI передаёт его, backend валидирует и добавляет device_id. Если ID отсутствует, используется документированный Spotify default — текущее активное устройство. Автоматических transfer/play для неактивного устройства нет. При смене устройства может понадобиться обновление playback и повторная ручная команда; неидемпотентные действия автоматически не повторяются, кроме существующего одного auth retry после 401.

Сверены официальные страницы [play](https://developer.spotify.com/documentation/web-api/reference/start-a-users-playback), [pause](https://developer.spotify.com/documentation/web-api/reference/pause-a-users-playback), [next](https://developer.spotify.com/documentation/web-api/reference/skip-users-playback-to-next-track), [previous](https://developer.spotify.com/documentation/web-api/reference/skip-users-playback-to-previous-track), [seek](https://developer.spotify.com/documentation/web-api/reference/seek-to-position-in-currently-playing-track), [volume](https://developer.spotify.com/documentation/web-api/reference/set-volume-for-users-playback), [shuffle](https://developer.spotify.com/documentation/web-api/reference/toggle-shuffle-for-users-playback), [repeat](https://developer.spotify.com/documentation/web-api/reference/set-repeat-mode-on-users-playback). Scope user-modify-playback-state уже присутствовал; scopes не расширялись.

## Безопасная диагностика

Кнопка ⓘ в заголовке открывает последние 32 записи из памяти Rust. Записываются action, метод, endpoint **без query/ID плейлиста**, HTTP status, whitelisted reason/message, Retry-After и флаг явного device_id. URL-параметры, device ID, тела запросов, Authorization, access/refresh token и Client ID не записываются. Неизвестный текст Spotify намеренно не отражается дословно: он может содержать чувствительные строки. Подробности выдаются через get_diagnostics и диагностическое поле ApiError; файлового лога нет, после перезапуска история исчезает.

400 — параметры/состояние, 401 — auth, 403 — scopes/Dev Mode/Premium/device restrictions, 404 — device/resource, 411 — длина тела, 429 — общий cooldown, 5xx — сервер Spotify. Сетевая ошибка и timeout отличаются от HTTP-ответа. 204 и пустой успешный body обрабатываются без JSON decode. При отказе volume возвращается к подтверждённому значению; play/shuffle/repeat не меняют подтверждённый playback заранее, seek draft сбрасывается после отправки.

## Короткая ручная проверка

1. Откройте новый Sway.exe и Spotify Premium. В Spotify вручную включите трек на нужном устройстве; дождитесь названия и устройства в Sway.
2. Нажмите Pause, затем Play. Если успешно — по одному проверьте Next/Previous, seek, volume, shuffle/repeat и запуск playlist context. Не делайте быстрых серий при 429.
3. При ошибке откройте ⓘ после команды. Сообщите action, method, endpoint, status, code, spotify_message, retry_after, device_selected и тип Spotify-устройства. Можно прислать скриншот **этого блока**. Токены, Credential Manager и Client Secret не нужны.
4. 204 на GET playback означает отсутствие playback, а не ошибку команд. 403 требует проверки allowlist/scopes/Premium/restrictions, 404 — активного устройства, 429 — ожидания countdown. Если всё ещё 400/411/5xx — запись диагностики позволит расследовать конкретный ответ без догадок.

Автоматическая матрица проверяет каждый из девяти action с 204/400/401/403/404/429/503, пути, параметры, length/body и JSON context. Сохранены concurrent HTTP, single-flight refresh, rotation, session generations, cooldown и существующие регрессионные тесты. Моки подтверждают кодовые контракты, не гарантируют поддержку действий конкретным Spotify Connect устройством.
