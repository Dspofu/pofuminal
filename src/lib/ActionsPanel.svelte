<script lang="ts">
  import Icon from "./Icon.svelte";
  import { defaultActions, uid } from "./defaults";
  import { actionTargets, cfg, runAction, saveSoon, tabs, ui } from "./state.svelte";
  import { confirmDialog, openMenu } from "./ui.svelte";
  import type { Action } from "./types";

  let query = $state("");
  let closed = $state<Record<string, boolean>>({});

  const targets = $derived.by(() => {
    void tabs.map((t) => t.status + t.shellId + t.broadcast);
    void ui.activeTab;
    void ui.broadcast;
    return actionTargets();
  });

  const groups = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const map = new Map<string, Action[]>();
    for (const a of cfg.actions) {
      if (q && !`${a.name} ${a.group} ${a.command} ${a.description}`.toLowerCase().includes(q)) continue;
      const g = a.group.trim() || "Minhas ações";
      if (!map.has(g)) map.set(g, []);
      map.get(g)!.push(a);
    }
    return [...map.entries()];
  });

  const GROUP_ICON: Record<string, string> = {
    Energia: "power",
    Sistema: "cpu",
    Rede: "network",
    Pacotes: "package",
    Serviços: "activity",
    Docker: "box",
    Arquivos: "hard-drive",
  };

  function edit(a?: Action) {
    ui.editingAction = a
      ? { ...$state.snapshot(a) }
      : { id: uid("a"), name: "", group: "Minhas ações", command: "", confirm: false, danger: false, description: "" };
  }

  async function remove(a: Action) {
    if (!(await confirmDialog({ title: "Excluir ação", message: `Excluir "${a.name}"?`, okText: "Excluir", danger: true }))) return;
    cfg.actions.splice(cfg.actions.indexOf(a), 1);
    saveSoon();
  }

  async function restore() {
    const ok = await confirmDialog({
      title: "Restaurar ações padrão",
      message: "As ações padrão que estiverem faltando voltam para a lista. Suas ações personalizadas são mantidas.",
      okText: "Restaurar",
    });
    if (!ok) return;
    for (const d of defaultActions()) if (!cfg.actions.some((a) => a.id === d.id)) cfg.actions.push(d);
    saveSoon();
  }

  function menuFor(e: MouseEvent, a: Action) {
    openMenu(e, [
      { label: "Rodar", icon: "play", run: () => runAction(a), disabled: !targets.length },
      { label: "Editar", icon: "pencil", run: () => edit(a) },
      { label: "Duplicar", icon: "copy", run: () => edit({ ...$state.snapshot(a), id: uid("a"), name: a.name + " (cópia)" }) },
      { separator: true },
      { label: "Excluir", icon: "trash", danger: true, run: () => remove(a) },
    ]);
  }
</script>

<aside class="panel">
  <header>
    <div class="title">
      <strong>Ações</strong>
      <button class="icon-btn sm" title="Nova ação" aria-label="Nova ação" onclick={() => edit()}><Icon name="plus" size={15} /></button>
    </div>
    <div class="target" class:none={!targets.length}>
      {#if !targets.length}
        <Icon name="info" size={13} /> Abra um terminal para usar as ações
      {:else if ui.broadcast}
        <Icon name="radio" size={13} /> Em {targets.length} terminais marcados
      {:else}
        <Icon name="terminal" size={13} /> Em <b>{targets[0].title}</b>
      {/if}
    </div>
    <div class="search">
      <Icon name="search" size={13} />
      <input placeholder="Procurar ação" bind:value={query} aria-label="Procurar ação" />
    </div>
  </header>

  <div class="list">
    {#each groups as [group, actions] (group)}
      <button class="group" onclick={() => (closed[group] = !closed[group])} aria-expanded={!closed[group]}>
        <Icon name={GROUP_ICON[group] ?? "zap"} size={14} />
        <span>{group}</span>
        <Icon name={closed[group] && !query ? "chevron-right" : "chevron-down"} size={13} />
      </button>
      {#if !closed[group] || query}
        <div class="items">
          {#each actions as a (a.id)}
            <button
              class="action"
              class:danger={a.danger}
              disabled={!targets.length}
              title={(a.description ? a.description + "\n\n" : "") + a.command}
              onclick={() => runAction(a)}
              oncontextmenu={(e) => menuFor(e, a)}>
              <span class="name">{a.name}</span>
              {#if a.command.includes("{{")}<span class="tag" title="Pergunta um valor antes de rodar">…</span>{/if}
              {#if a.danger}<Icon name="alert" size={13} />{:else if a.confirm}<Icon name="shield" size={13} />{/if}
            </button>
          {/each}
        </div>
      {/if}
    {:else}
      <div class="muted empty-list">Nenhuma ação encontrada.</div>
    {/each}
  </div>

  <footer>
    <span class="muted">Clique direito para editar</span>
    <button class="btn sm ghost" onclick={restore}>Restaurar padrões</button>
  </footer>
</aside>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    width: 268px;
    flex: none;
    min-height: 0;
    border-left: 1px solid var(--border);
    background: var(--sidebar);
  }
  :global(html.mica) .panel { background: var(--sidebar-glass); }
  header { padding: 12px 12px 8px; border-bottom: 1px solid var(--border); display: grid; gap: 8px; }
  .title { display: flex; align-items: center; justify-content: space-between; padding-left: 4px; }
  .title strong { font-size: 13px; }
  .target {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 7px 9px;
    border-radius: 8px;
    background: var(--accent-soft);
    border: 1px solid var(--accent-line);
    font-size: 12px;
    color: var(--muted);
    min-width: 0;
  }
  .target b { color: var(--text); font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .target.none { background: var(--surface); border-color: var(--border); color: var(--muted-2); }
  .search { display: flex; align-items: center; gap: 7px; height: 30px; padding: 0 9px; border: 1px solid var(--border); border-radius: 8px; background: var(--surface); color: var(--muted-2); }
  .search:focus-within { border-color: var(--accent); }
  .search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; font-size: 12px; }

  .list { flex: 1; min-height: 0; overflow-y: auto; padding: 6px 8px 12px; }
  .group {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 9px 6px 5px;
    border: 0;
    background: none;
    color: var(--muted-2);
    font-size: 11px;
    letter-spacing: 0.4px;
    cursor: pointer;
    text-align: left;
  }
  .group span { flex: 1; }
  .group:hover { color: var(--text); }
  .items { display: grid; gap: 3px; }
  .action {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 31px;
    padding: 5px 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    color: var(--text);
    cursor: pointer;
    text-align: left;
  }
  .action .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; }
  .action:hover:not(:disabled) { border-color: var(--accent-line); background: var(--accent-soft); }
  .action:disabled { opacity: 0.5; cursor: default; }
  .action.danger { color: var(--danger); }
  .action.danger:hover:not(:disabled) { background: var(--danger-soft); border-color: var(--danger-line); }
  .action :global(.icon) { color: var(--muted-2); }
  .action.danger :global(.icon) { color: var(--danger); }
  .tag { color: var(--muted-2); font-size: 12px; }
  .empty-list { padding: 18px 8px; font-size: 12px; }
  footer { display: flex; align-items: center; justify-content: space-between; padding: 8px 10px 10px 14px; border-top: 1px solid var(--border); font-size: 11px; }
</style>
