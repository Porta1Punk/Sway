<script lang="ts">
  import Icon from "./Icon.svelte";
  export let busy = false;
  export let cancel: () => void = () => {};
  export let connect: (id: string) => void;
  export let demo: () => void;
  export let open: (s: string) => void;
  let id = "";
</script>

<section class="onboarding">
  <span class="eyebrow">МУЗЫКА РЯДОМ</span>
  <h1>Sway<span>~</span></h1>
  <p>Ваш Spotify. В небольшом окне, которое всегда под рукой.</p>
  <ol>
    <li>
      Откройте <button
        class="link"
        onclick={() => open("https://developer.spotify.com/dashboard")}
        >Developer Dashboard <Icon name="external" size={12} /></button
      > и создайте приложение либо используйте существующее.
    </li>
    <li>
      В Settings добавьте Web API и Redirect URI:<code
        >http://127.0.0.1:43879/callback</code
      >
    </li>
    <li>
      Скопируйте Client ID. Нужен Spotify Premium; Client Secret не требуется.
    </li>
  </ol>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      connect(id.trim());
    }}
  >
    <label for="client">Client ID</label><input
      id="client"
      bind:value={id}
      placeholder="32 символа из Dashboard"
      required
      pattern={"[a-fA-F0-9]{32}"}
      disabled={busy}
    /><button class="primary" disabled={busy}
      >{busy ? "Ожидание входа в браузере…" : "Подключить Spotify ↗"}</button
    >
  </form>
  {#if busy}<button onclick={cancel}>Отменить вход</button>{/if}
  <button class="link" onclick={demo} disabled={busy}
    >Посмотреть Demo Mode</button
  >
</section>
