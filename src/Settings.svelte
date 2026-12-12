<script lang="ts">
  import type { Settings } from "./lib";
  export let value: Settings;
  export let save: (patch: Partial<Settings>) => void | Promise<void>;
  export let busy = false;
  export let demo = false;
  export let actualEffect = "";
  export let disconnect: () => void;
  $: draft = { ...value };
  async function persist(patch: Partial<Settings>) {
    try {
      await save(patch);
    } finally {
      draft = { ...value };
    }
  }
</script>

<section class="settings">
  <h2>Под вас</h2>
  {#if actualEffect === "plain" && value.effect !== "plain"}<p class="hint">
      Эффект недоступен. Используется обычный фон.
    </p>{/if}
  {#if !demo}
    <label
      >Поверх всех окон<input
        type="checkbox"
        checked={draft.pinned}
        disabled={busy}
        onchange={(e) => persist({ pinned: e.currentTarget.checked })}
      /></label
    >
  {/if}
  <label
    >Фон<select
      value={draft.effect}
      disabled={busy}
      onchange={(e) => persist({ effect: e.currentTarget.value })}
    >
      <option value="acrylic">Acrylic</option><option value="mica">Mica</option
      ><option value="plain">Обычный</option>
    </select></label
  >
  <label
    >Непрозрачность <span>{Math.round(draft.opacity * 100)}%</span>
    <input
      aria-label="Непрозрачность"
      type="range"
      min="0.7"
      max="1"
      step="0.01"
      bind:value={draft.opacity}
      style:--progress={((draft.opacity - 0.7) / 0.3) * 100 + "%"}
      disabled={busy}
      onchange={(e) => persist({ opacity: +e.currentTarget.value })}
    />
  </label>
  {#if !demo}
    <label
      >Запускать скрытым в трее<input
        type="checkbox"
        checked={draft.start_hidden}
        disabled={busy}
        onchange={(e) => persist({ start_hidden: e.currentTarget.checked })}
      /></label
    >
    <p class="hint">
      Закрытие окна оставляет Sway в трее. Для завершения выберите «Выход» в
      меню значка.
    </p>
  {/if}
  <button
    class:danger={!demo}
    class:secondary={demo}
    disabled={busy}
    onclick={disconnect}
    >{demo ? "Выйти из деморежима" : "Отключить аккаунт"}</button
  >
</section>
