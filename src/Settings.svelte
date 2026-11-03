<script lang="ts">
  import type { Settings } from "./lib";
  export let value: Settings;
  export let save: () => void;
  export let disconnect: () => void;
</script>

<section class="settings">
  <h2>Под вас</h2>
  <label
    ><input type="checkbox" bind:checked={value.pinned} onchange={save} /> Поверх
    всех окон</label
  ><label
    >Эффект стекла <select bind:value={value.effect} onchange={save}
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
      bind:value={value.opacity}
      onchange={save}
    /></label
  ><label
    ><input type="checkbox" bind:checked={value.start_hidden} onchange={save} /> Запускать
    скрытым в tray</label
  >
  <p class="hint">
    Закрытие скрывает окно в tray. Для завершения выберите «Выход» в меню tray.
    Размытие зависит от Windows; обычный фон его не создаёт.
  </p>
  <button class="danger" onclick={disconnect}>Отключить аккаунт</button>
</section>
