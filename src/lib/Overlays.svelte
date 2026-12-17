<script lang="ts">
  // Diálogos de confirmação/pergunta, menu de contexto e avisos.
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";
  import { closeDialog, dialog, menu, toasts } from "./ui.svelte";

  let values = $state<Record<string, any>>({});
  let reveal = $state(false);

  $effect(() => {
    const d = dialog.current;
    reveal = false;
    values = Object.fromEntries((d?.fields ?? []).map((f) => [f.key, f.value ?? (f.type === "checkbox" ? false : "")]));
  });

  function submit(e?: Event) {
    e?.preventDefault();
    const d = dialog.current;
    if (!d) return;
    closeDialog(d.kind === "confirm" ? true : { ...values });
  }

  let menuEl: HTMLDivElement | undefined = $state();
  const pos = $derived.by(() => {
    const w = 230;
    const h = menu.items.length * 32 + 12;
    return { x: Math.min(menu.x, innerWidth - w - 8), y: Math.min(menu.y, innerHeight - h - 8) };
  });

  function closeMenu() {
    menu.open = false;
  }
</script>

<svelte:window
  onkeydown={(e) => e.key === "Escape" && menu.open && closeMenu()}
  onblur={closeMenu}
  onpointerdown={(e) => {
    if (menu.open && menuEl && !menuEl.contains(e.target as Node)) closeMenu();
  }} />

{#if dialog.current}
  {@const d = dialog.current}
  <Modal title={d.title} width={d.fields?.length ? 440 : 460} onclose={() => closeDialog(d.kind === "confirm" ? false : null)}>
    <form id="dlg" onsubmit={submit} class="dlg">
      {#if d.message}<p class="msg">{d.message}</p>{/if}
      {#if d.detail}<pre class="detail mono">{d.detail}</pre>{/if}
      {#each d.fields ?? [] as f (f.key)}
        {#if f.type === "checkbox"}
          <label class="check"><input type="checkbox" bind:checked={values[f.key]} /> {f.label}</label>
        {:else if f.type === "color"}
          <div class="field">
            <span>{f.label}</span>
            <div class="colors" role="radiogroup" aria-label={f.label}>
              {#each f.options ?? [] as c (c)}
                <button type="button" class="color" class:on={values[f.key] === c} style:background={c} role="radio" aria-checked={values[f.key] === c} aria-label="Cor {c}" onclick={() => (values[f.key] = c)}></button>
              {/each}
            </div>
          </div>
        {:else if f.type === "textarea"}
          <label class="field"><span>{f.label}</span><textarea class="textarea mono" rows="4" bind:value={values[f.key]} placeholder={f.placeholder}></textarea></label>
        {:else if f.type === "password"}
          <label class="field">
            <span>{f.label}</span>
            <div class="pw">
              <input class="input" type={reveal ? "text" : "password"} bind:value={values[f.key]} placeholder={f.placeholder} autocomplete="off" />
              <button type="button" class="icon-btn sm" aria-label="Mostrar" onclick={() => (reveal = !reveal)}><Icon name={reveal ? "eye-off" : "eye"} size={14} /></button>
            </div>
          </label>
        {:else}
          <label class="field">
            <span>{f.label}</span>
            <input class="input" type={f.type === "number" ? "number" : "text"} bind:value={values[f.key]} placeholder={f.placeholder} spellcheck="false" />
            {#if f.hint}<small>{f.hint}</small>{/if}
          </label>
        {/if}
      {/each}
    </form>
    {#snippet footer()}
      <button class="btn" type="button" onclick={() => closeDialog(d.kind === "confirm" ? false : null)}>{d.cancelText ?? "Cancelar"}</button>
      <button class="btn {d.danger ? 'danger' : 'primary'}" type="submit" form="dlg">{d.okText ?? "OK"}</button>
    {/snippet}
  </Modal>
{/if}

{#if menu.open}
  <div class="menu" bind:this={menuEl} style:left="{pos.x}px" style:top="{pos.y}px" role="menu">
    {#each menu.items as it, i (i)}
      {#if it.separator}
        <div class="sep"></div>
      {:else}
        <button
          class="item"
          class:danger={it.danger}
          role="menuitem"
          disabled={it.disabled}
          onclick={() => {
            closeMenu();
            it.run?.();
          }}>
          <Icon name={it.icon ?? "chevron-right"} size={14} />
          <span>{it.label}</span>
          {#if it.color}<span class="mdot" style:background={it.color}></span>{/if}
          {#if it.hint}<span class="kbd">{it.hint}</span>{/if}
        </button>
      {/if}
    {/each}
  </div>
{/if}

<div class="toasts" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class="toast {t.kind}">
      <Icon name={t.kind === "error" ? "alert" : t.kind === "ok" ? "check-circle" : "info"} size={15} />
      <span>{t.text}</span>
    </div>
  {/each}
</div>

<style>
  .dlg { display: grid; gap: 12px; }
  .msg { margin: 0; color: var(--muted); line-height: 1.6; user-select: text; }
  .detail {
    margin: 0;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--bg);
    color: var(--text);
    font-size: 12px;
    white-space: pre-wrap;
    word-break: break-all;
    max-height: 220px;
    overflow: auto;
    user-select: text;
  }
  .pw { position: relative; }
  .pw .input { padding-right: 36px; }
  .pw .icon-btn { position: absolute; right: 4px; top: 4px; }

  .menu {
    position: fixed;
    z-index: 60;
    min-width: 210px;
    padding: 5px;
    border: 1px solid var(--border-2);
    border-radius: 11px;
    background: color-mix(in srgb, var(--surface) 90%, transparent);
    backdrop-filter: blur(14px);
    box-shadow: var(--shadow);
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 30px;
    padding: 0 10px;
    border: 0;
    border-radius: 7px;
    background: none;
    color: var(--text);
    cursor: pointer;
    text-align: left;
  }
  .item span { flex: 1; }
  .item :global(.icon) { color: var(--muted-2); }
  .item:hover:not(:disabled) { background: var(--accent-soft-2); }
  .item:disabled { opacity: 0.4; cursor: default; }
  .item.danger, .item.danger :global(.icon) { color: var(--danger); }
  .item.danger:hover { background: var(--danger-soft); }
  .sep { height: 1px; margin: 4px 6px; background: var(--border); }

  .toasts { position: fixed; right: 16px; bottom: 16px; z-index: 70; display: grid; gap: 8px; max-width: 420px; }
  .toast {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 14px;
    border: 1px solid var(--border-2);
    border-radius: 11px;
    background: var(--surface);
    box-shadow: var(--shadow);
    animation: rise 0.15s ease-out;
    user-select: text;
  }
  .toast.error { border-color: var(--danger-line); }
  .toast.error :global(.icon) { color: var(--danger); }
  .toast.ok :global(.icon) { color: var(--accent-2); }
  @keyframes rise { from { opacity: 0; transform: translateY(6px); } }
  .colors { display: flex; gap: 8px; }
  .color { width: 22px; height: 22px; border-radius: 50%; border: 2px solid transparent; cursor: pointer; }
  .color.on { border-color: var(--text); }
  .item .mdot { width: 8px; height: 8px; border-radius: 50%; flex: none; margin-left: auto; }
</style>
