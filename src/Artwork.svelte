<script lang="ts">
  import Icon from "./Icon.svelte";
  export let src: string | undefined = undefined;
  export let large = false;
  let failed: string | undefined;
</script>

{#key src}
  {#if src && src !== failed}
    <img
      {src}
      alt={large ? "Обложка" : ""}
      loading={large ? "eager" : "lazy"}
      onerror={() => (failed = src)}
    />
  {:else}
    <span class="placeholder"><Icon name="music" size={large ? 36 : 18} /></span
    >
  {/if}
{/key}
