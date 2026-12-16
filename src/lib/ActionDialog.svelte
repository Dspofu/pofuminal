<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import { cfg, saveSoon, ui } from "./state.svelte";
  import type { Action } from "./types";

  let { action }: { action: Action } = $props();
  let a = $state<Action>(untrack(() => ({ ...action })));
  let error = $state("");
  const isNew = untrack(() => !cfg.actions.some((x) => x.id === action.id));
  const groups = $derived([...new Set(cfg.actions.map((x) => x.group).filter(Boolean))]);
  const vars = $derived([...new Set([...a.command.matchAll(/\{\{\s*([^{}\s]+)\s*\}\}/g)].map((m) => m[1]))]);

  function save() {
    if (!a.name.trim()) return (error = "Dê um nome para a ação.");
    if (!a.command.trim()) return (error = "Escreva o comando.");
    const v = $state.snapshot(a);
    const i = cfg.actions.findIndex((x) => x.id === v.id);
    if (i >= 0) cfg.actions[i] = v;
    else cfg.actions.push(v);
    saveSoon();
    ui.editingAction = null;
  }
</script>

<Modal title={isNew ? "Nova ação" : "Editar ação"} width={560} onclose={() => (ui.editingAction = null)}>
  <form class="form" onsubmit={(e) => { e.preventDefault(); save(); }}>
    <div class="row2">
      <label class="field"><span>Nome</span><input class="input" bind:value={a.name} placeholder="Reiniciar o nginx" /></label>
      <label class="field"><span>Grupo</span><input class="input" bind:value={a.group} list="action-groups" /></label>
      <datalist id="action-groups">{#each groups as g (g)}<option value={g}></option>{/each}</datalist>
    </div>
    <label class="field">
      <span>Comando</span>
      <textarea class="textarea mono" rows="4" bind:value={a.command} spellcheck="false" placeholder={"sudo systemctl restart {{servico}}"}></textarea>
      <small>
        Escreva <code>{"{{nome}}"}</code> onde quiser que o Pofuminal pergunte um valor antes de rodar.
        {#if vars.length}Vai perguntar: <b>{vars.join(", ")}</b>.{/if}
      </small>
    </label>
    <label class="field"><span>Descrição</span><input class="input" bind:value={a.description} placeholder="Opcional — aparece ao passar o mouse" /></label>
    <div class="checks">
      <label class="check"><input type="checkbox" bind:checked={a.confirm} /> Pedir confirmação antes de rodar</label>
      <label class="check"><input type="checkbox" bind:checked={a.danger} /> Ação perigosa (destaca em vermelho e sempre confirma)</label>
    </div>
    {#if error}<p class="error">{error}</p>{/if}
  </form>
  {#snippet footer()}
    <button class="btn" onclick={() => (ui.editingAction = null)}>Cancelar</button>
    <button class="btn primary" onclick={save}>Salvar</button>
  {/snippet}
</Modal>

<style>
  .form { display: grid; gap: 14px; }
  .row2 { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .checks { display: grid; gap: 8px; }
  code { font-family: "Cascadia Mono", Consolas, monospace; color: var(--accent-2); }
  .error { margin: 0; color: var(--danger); }
</style>
