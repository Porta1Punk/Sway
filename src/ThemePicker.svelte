<script lang="ts">
  import Icon from "./Icon.svelte";
  import { themes } from "./themes";
  export let automatic = themes[0];
  export let value: string | undefined;
  export let disabled = false;
  export let choose: (id: string) => void;
  let trigger: HTMLButtonElement;
  let menu: HTMLDialogElement;
  let expanded = false;
  $: options = [automatic, ...themes.slice(1)];
  $: selected = options.find((option) => option.id === value) ?? automatic;

  function align() {
    if (!menu?.open) return;
    const rect = trigger.getBoundingClientRect();
    const below = rect.bottom + 8;
    const top =
      below + menu.offsetHeight <= innerHeight - 12
        ? below
        : rect.top - menu.offsetHeight - 8;
    menu.style.top = Math.max(12, top) + "px";
    menu.style.left = Math.max(12, rect.right - menu.offsetWidth) + "px";
  }
  function focusOption(index: number) {
    menu.querySelectorAll("button")[index]?.focus();
  }
  function show() {
    menu.showModal();
    expanded = true;
    align();
    focusOption(options.indexOf(selected));
  }
  function navigate(e: KeyboardEvent) {
    const index = Array.from(menu.querySelectorAll("button")).indexOf(
      document.activeElement as HTMLButtonElement,
    );
    const target: Record<string, number> = {
      ArrowDown: index + 2,
      ArrowUp: index - 2,
      ArrowLeft: index - 1,
      ArrowRight: index + 1,
      Home: 0,
      End: themes.length - 1,
    };
    if (e.key in target) {
      e.preventDefault();
      focusOption(Math.min(themes.length - 1, Math.max(0, target[e.key])));
    }
  }
  function outside(e: PointerEvent) {
    if (!menu?.open) return;
    const rect = menu.getBoundingClientRect();
    if (
      e.clientX < rect.left ||
      e.clientX > rect.right ||
      e.clientY < rect.top ||
      e.clientY > rect.bottom
    )
      menu.close();
  }
</script>

<svelte:window
  onresize={align}
  onpointerdown={outside}
  onkeydown={(e) => {
    if (menu?.open) navigate(e);
  }}
/>
<div class="theme-row">
  <span id="theme-label">Тема</span>
  <button
    class="theme-trigger"
    bind:this={trigger}
    aria-labelledby="theme-label selected-theme"
    aria-haspopup="dialog"
    aria-expanded={expanded}
    {disabled}
    onclick={show}
  >
    <span
      class="swatch"
      style:--sample={"rgb(" + selected.surface + ")"}
      style:--tint={"rgb(" + selected.accent + ")"}
    ></span>
    <span id="selected-theme">{selected.name}</span><Icon
      name="expand"
      size={16}
    />
  </button>
</div>
<dialog
  class="theme-picker"
  bind:this={menu}
  aria-label="Выбор темы"
  onclose={() => (expanded = false)}
>
  <div class="theme-options">
    {#each options as theme}
      <button
        aria-pressed={selected.id === theme.id}
        onclick={() => {
          menu.close();
          if (theme.id !== selected.id) choose(theme.id);
        }}
      >
        <span
          class="swatch"
          style:--sample={"rgb(" + theme.surface + ")"}
          style:--tint={"rgb(" + theme.accent + ")"}
        ></span>
        {theme.name}
        {#if selected.id === theme.id}<Icon name="check" size={16} />{/if}
      </button>
    {/each}
  </div>
</dialog>
