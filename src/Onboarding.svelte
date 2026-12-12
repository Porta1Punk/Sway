<script lang="ts">
  import Icon from "./Icon.svelte";
  import { onDestroy } from "svelte";
  export let busy = false;
  export let cancel: () => void = () => {};
  export let connect: (id: string) => void;
  export let demo: () => void;
  export let open: (s: string) => void;
  export let id = "";
  const redirect = "http://127.0.0.1:43879/callback";
  let copyStatus = "";
  let timer: ReturnType<typeof setTimeout>;
  async function copy() {
    try {
      await navigator.clipboard.writeText(redirect);
      copyStatus = "Скопировано";
    } catch {
      copyStatus = "Выделите адрес и нажмите Ctrl+C";
    }
    clearTimeout(timer);
    timer = setTimeout(() => (copyStatus = ""), 2500);
  }
  onDestroy(() => clearTimeout(timer));
</script>

<section class="onboarding">
  <h1>Подключение Spotify</h1>
  <p>Для управления музыкой нужен Spotify Premium.</p>
  <ol>
    <li>
      Откройте <button
        class="link"
        onclick={() => open("https://developer.spotify.com/dashboard")}
        >Developer Dashboard <Icon name="external" size={12} /></button
      > → Create app. Укажите название и описание.
    </li>
    <li>
      Скопируйте адрес в Redirect URIs и нажмите Save.
      <div class="redirect">
        <code>{redirect}</code><button
          aria-label="Скопировать Redirect URI"
          title="Скопировать адрес"
          onclick={copy}
          ><Icon
            name={copyStatus === "Скопировано" ? "check" : "copy"}
            size={16}
          /></button
        >
      </div>
      {#if copyStatus}<small role="status">{copyStatus}</small>{/if}
    </li>
    <li>
      Вставьте сюда Client ID и нажмите «Подключить Spotify». Разрешите доступ
      в браузере и включите музыку в Spotify.
    </li>
  </ol>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      if (!busy) connect(id.trim());
    }}
  >
    <label for="client">Client ID</label>
    <input
      id="client"
      value={id}
      oninput={(e) => (id = e.currentTarget.value.trim())}
      autocomplete="off"
      spellcheck="false"
      placeholder="32 символа со страницы приложения"
      required
      pattern={"[a-fA-F0-9]{32}"}
      disabled={busy}
    />
    {#if id && !/^[a-fA-F0-9]{32}$/.test(id)}<small
        >Нужно 32 символа. Допустимы цифры и буквы A–F.</small
      >{/if}
    <button class="primary" class:loading={busy} disabled={busy}
      >{#if busy}<Icon name="refresh" size={16} />Ожидание входа в браузере…{:else}Подключить
        Spotify <Icon name="external" size={15} />{/if}</button
    >
  </form>
  {#if busy}<button class="secondary" onclick={cancel}>Отменить вход</button
    >{:else}
    <button class="secondary" onclick={demo}>Попробовать без входа</button>{/if}
</section>
