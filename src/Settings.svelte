<script lang="ts">
  import type { Settings } from "./lib";
  export let value: Settings;
  export let save: (patch: Partial<Settings>) => void | Promise<void>;
  export let busy = false;
  export let actualEffect = "";
  $: draft = { ...value };
  async function persist(patch: Partial<Settings>) {
    try {
      await save(patch);
    } finally {
      draft = { ...value };
    }
  }
  export let disconnect: () => void;
</script>

<section class="settings">
  <h2>Под вас</h2>
  {#if actualEffect === "plain" && value.effect !== "plain"}<p class="hint">
      Размытие недоступно · используется обычный фон.
    </p>{/if}
  <label
    ><input
      type="checkbox"
      bind:checked={draft.pinned}
      disabled={busy}
      onchange={() => persist({ pinned: draft.pinned })}
    /> Поверх всех окон</label
  ><label
    >Эффект стекла <select
      bind:value={draft.effect}
      disabled={busy}
      onchange={() => persist({ effect: draft.effect })}
      ><option value="acrylic">Acrylic</option><option value="mica">Mica</option
      ><option value="plain">Полупрозрачный фон</option></select
    ></label
  ><label
    >Непрозрачность фона<input
      aria-label="Непрозрачность"
      type="range"
      min="0.7"
      max="1"
      step="0.01"
      bind:value={draft.opacity}
      disabled={busy}
      onchange={() => persist({ opacity: +draft.opacity })}
    /></label
  ><label
    ><input
      type="checkbox"
      bind:checked={draft.start_hidden}
      disabled={busy}
      onchange={() => persist({ start_hidden: draft.start_hidden })}
    /> Запускать скрытым в tray</label
  >
  <p class="hint">
    Закрытие скрывает окно в tray. Для завершения выберите «Выход» в меню tray.
    Размытие зависит от Windows; обычный фон его не создаёт.
  </p>
  <button class="danger" disabled={busy} onclick={disconnect}
    >Отключить аккаунт</button
  >
</section>
