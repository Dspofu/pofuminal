<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    title,
    width = 480,
    onclose,
    children,
    footer,
    closable = true,
  }: { title: string; width?: number; onclose?: () => void; children: Snippet; footer?: Snippet; closable?: boolean } = $props();

  let box: HTMLDivElement;

  $effect(() => {
    const first = box?.querySelector<HTMLElement>("input:not([type=checkbox]), textarea, select, [autofocus], button.primary");
    first?.focus();
  });

  function key(e: KeyboardEvent) {
    if (e.key === "Escape" && closable) {
      e.stopPropagation();
      onclose?.();
    }
  }
</script>

<div class="backdrop" role="presentation" onkeydown={key}>
  <div class="modal" style:width="min({width}px, calc(100vw - 32px))" role="dialog" aria-modal="true" aria-label={title} bind:this={box}>
    <header>
      <h2>{title}</h2>
      {#if closable}
        <button class="icon-btn" aria-label="Fechar" onclick={() => onclose?.()}><Icon name="x" size={16} /></button>
      {/if}
    </header>
    <div class="body">{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 40;
    display: grid;
    place-items: center;
    background: var(--backdrop);
    backdrop-filter: blur(6px);
    animation: fade 0.12s ease-out;
  }
  .modal {
    display: flex;
    flex-direction: column;
    max-height: calc(100vh - 48px);
    border: 1px solid var(--border-2);
    border-radius: 14px;
    background: var(--surface);
    box-shadow: var(--shadow);
    animation: rise 0.14s ease-out;
  }
  header { display: flex; align-items: center; justify-content: space-between; padding: 16px 16px 10px 22px; }
  h2 { margin: 0; font-size: 16px; font-weight: 600; letter-spacing: -0.2px; }
  .body { padding: 4px 22px 18px; overflow-y: auto; min-height: 0; }
  footer {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
    border-top: 1px solid var(--border);
  }
  @keyframes fade { from { opacity: 0; } }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } }
</style>
