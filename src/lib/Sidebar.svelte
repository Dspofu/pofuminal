<script lang="ts">
  import Icon from "./Icon.svelte";
  import logo from "../assets/logo.png";
  import { api } from "./api";
  import { APP_VERSION, newHost, uid } from "./defaults";
  import { cfg, connectedCount, openFiles, openHostsAsGroup, openTerminal, saveSoon, tabs, ui } from "./state.svelte";
  import { confirmDialog, openMenu, toast } from "./ui.svelte";
  import type { Host } from "./types";

  let quick = $state("");

  const filtered = $derived(
    cfg.hosts.filter((h) => {
      const q = ui.hostFilter.trim().toLowerCase();
      return !q || [h.name, h.host, h.username, h.group].some((v) => v?.toLowerCase().includes(q));
    }),
  );
  const groups = $derived.by(() => {
    const map = new Map<string, Host[]>();
    for (const h of filtered) {
      const g = h.group.trim() || "Dispositivos";
      if (!map.has(g)) map.set(g, []);
      map.get(g)!.push(h);
    }
    return [...map.entries()].sort(([a], [b]) => (a === "Dispositivos" ? -1 : b === "Dispositivos" ? 1 : a.localeCompare(b)));
  });

  /** user@host:porta */
  function quickConnect() {
    const m = quick.trim().match(/^(?:([^@\s]+)@)?([^:\s]+)(?::(\d+))?$/);
    if (!m) {
      toast("Use o formato usuario@endereco:porta", "error");
      return;
    }
    const h = { ...newHost(), id: uid("q"), name: m[2], username: m[1] ?? "root", host: m[2], port: Number(m[3] ?? 22), savePassword: false };
    quick = "";
    void openTerminal(h);
  }

  function editHost(h?: Host) {
    ui.editingHost = h ? { ...$state.snapshot(h) } : newHost();
  }

  async function removeHost(h: Host) {
    const ok = await confirmDialog({
      title: "Excluir dispositivo",
      message: `Remover "${h.name || h.host}" da lista? A senha salva no cofre também é apagada. Abas abertas continuam até você fechá-las.`,
      okText: "Excluir",
      danger: true,
    });
    if (!ok) return;
    cfg.hosts.splice(cfg.hosts.indexOf(h), 1);
    for (const f of cfg.flows) f.hostIds = f.hostIds.filter((id) => id !== h.id);
    await api.secretDelete(h.id).catch(() => {});
    saveSoon();
  }

  function duplicate(h: Host) {
    const copy = { ...$state.snapshot(h), id: uid("h"), name: `${h.name || h.host} (cópia)` };
    cfg.hosts.push(copy);
    saveSoon();
  }

  function groupMenu(e: MouseEvent, name: string, list: Host[]) {
    openMenu(e, [
      { label: "Abrir todos como grupo de abas", icon: "tabs", run: () => openHostsAsGroup(name, list) },
    ]);
  }

  function hostMenu(e: MouseEvent, h: Host) {
    openMenu(e, [
      { label: "Abrir terminal", icon: "terminal", run: () => openTerminal(h) },
      { label: "Abrir arquivos", icon: "folder", run: () => openFiles(h) },
      { separator: true },
      { label: "Editar", icon: "pencil", run: () => editHost(h) },
      { label: "Duplicar", icon: "copy", run: () => duplicate(h) },
      { separator: true },
      { label: "Excluir", icon: "trash", danger: true, run: () => removeHost(h) },
    ]);
  }

  const nav = [
    { id: "sessions", label: "Sessões", icon: "square-terminal" },
    { id: "flows", label: "Fluxos", icon: "workflow" },
    { id: "settings", label: "Configurações", icon: "settings" },
  ] as const;
</script>

<aside class="sidebar">
  <div class="brand">
    <img src={logo} alt="" width="36" height="36" />
    <div>
      <strong>Pofuminal</strong>
      <span>Terminal SSH</span>
    </div>
  </div>

  <nav>
    {#each nav as n (n.id)}
      <button class="nav" class:active={ui.view === n.id} onclick={() => (ui.view = n.id)}>
        <Icon name={n.icon} size={16} />
        <span>{n.label}</span>
        {#if n.id === "sessions" && tabs.length}<em>{tabs.length}</em>{/if}
        {#if n.id === "flows" && ui.runningFlows.length}<em class="run">{ui.runningFlows.length}</em>{/if}
      </button>
    {/each}
  </nav>

  <button class="btn soft new" onclick={() => editHost()}><Icon name="plus" size={15} /> Novo dispositivo</button>

  <form class="quick" onsubmit={(e) => { e.preventDefault(); quickConnect(); }}>
    <Icon name="zap" size={14} />
    <input class="mono" placeholder="usuario@host:22" bind:value={quick} aria-label="Conexão rápida" spellcheck="false" />
  </form>

  <div class="search">
    <Icon name="search" size={14} />
    <input placeholder="Filtrar dispositivos" bind:value={ui.hostFilter} aria-label="Filtrar dispositivos" />
  </div>

  <div class="hosts">
    {#if !cfg.hosts.length}
      <div class="hint">
        Cadastre um dispositivo para conectar com dois cliques, ou use a conexão rápida acima.
      </div>
    {/if}
    {#each groups as [group, list] (group)}
      <div class="label group" role="presentation" oncontextmenu={(e) => groupMenu(e, group, list)}>
        <span>{group}</span>
        {#if list.length > 1}
          <button class="icon-btn sm open-all" title="Abrir um terminal em cada um, num grupo de abas" aria-label="Abrir todos de {group} num grupo de abas" onclick={() => openHostsAsGroup(group, list)}>
            <Icon name="tabs" size={13} />
          </button>
        {/if}
      </div>
      {#each list as h (h.id)}
        {@const n = connectedCount(h.id)}
        <div
          class="host"
          role="button"
          tabindex="0"
          title="Dois cliques para abrir um terminal"
          ondblclick={() => openTerminal(h)}
          onkeydown={(e) => e.key === "Enter" && openTerminal(h)}
          oncontextmenu={(e) => hostMenu(e, h)}>
          <span class="swatch" style:background={h.color}></span>
          <div class="info">
            <span class="hname">{h.name || h.host}</span>
            <span class="addr mono">{h.username ? h.username + "@" : ""}{h.host}{h.port && h.port !== 22 ? ":" + h.port : ""}</span>
          </div>
          {#if n}<span class="live" title="{n} sessão(ões) aberta(s)"><span class="dot ok"></span>{n}</span>{/if}
          <div class="acts">
            <button class="icon-btn sm" title="Terminal" aria-label="Abrir terminal" onclick={() => openTerminal(h)}><Icon name="terminal" size={14} /></button>
            <button class="icon-btn sm" title="Arquivos" aria-label="Abrir arquivos" onclick={() => openFiles(h)}><Icon name="folder" size={14} /></button>
            <button class="icon-btn sm" title="Mais" aria-label="Mais opções" onclick={(e) => hostMenu(e, h)}><Icon name="more" size={14} /></button>
          </div>
        </div>
      {/each}
    {/each}
  </div>

  <footer>
    <span class="muted">v{APP_VERSION} · GPL-3.0</span>
    <button class="icon-btn sm" title={ui.theme === "dark" ? "Tema claro" : "Tema escuro"} aria-label="Alternar tema"
      onclick={() => { cfg.settings.theme = ui.theme === "dark" ? "light" : "dark"; saveSoon(); }}>
      <Icon name={ui.theme === "dark" ? "sun" : "moon"} size={14} />
    </button>
  </footer>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    width: 256px;
    flex: none;
    min-height: 0;
    background: var(--sidebar);
    border-right: 1px solid var(--border);
  }
  :global(html.mica) .sidebar { background: var(--sidebar-glass); }
  .brand { display: flex; align-items: center; gap: 11px; padding: 20px 18px 16px; }
  .brand img { border-radius: 10px; }
  .brand strong { display: block; font-size: 16px; letter-spacing: -0.3px; }
  .brand span { display: block; margin-top: 1px; font-size: 10px; color: var(--muted-2); letter-spacing: 1.5px; text-transform: uppercase; }

  nav { display: grid; gap: 2px; padding: 0 10px 12px; }
  .nav {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 12px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: var(--muted);
    cursor: pointer;
    text-align: left;
  }
  .nav span { flex: 1; }
  .nav:hover { background: var(--surface-2); color: var(--text); }
  .nav.active { background: var(--active); color: var(--text); box-shadow: inset 3px 0 var(--accent); }
  .nav em { font-style: normal; font-size: 11px; color: var(--muted-2); }
  .nav em.run { color: var(--accent-2); }

  .new { margin: 0 14px 10px; height: 36px; justify-content: flex-start; border-radius: 10px; }
  .quick, .search {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 14px 8px;
    padding: 0 10px;
    height: 32px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: color-mix(in srgb, var(--surface) 70%, transparent);
    color: var(--muted-2);
  }
  .quick:focus-within, .search:focus-within { border-color: var(--accent); }
  .quick input, .search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; color: var(--text); font-size: 12px; }
  .quick input::placeholder, .search input::placeholder { color: var(--muted-2); }

  .hosts { flex: 1; min-height: 0; overflow-y: auto; padding: 6px 10px 10px; }
  .group { display: flex; align-items: center; justify-content: space-between; height: 34px; padding: 6px 4px 0 10px; }
  .group .open-all { opacity: 0; }
  .group:hover .open-all, .group .open-all:focus-visible { opacity: 1; }
  .hint { padding: 14px 12px; color: var(--muted-2); font-size: 12px; line-height: 1.6; }
  .host {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 8px 7px 10px;
    border-radius: 9px;
    cursor: default;
    position: relative;
  }
  .host:hover, .host:focus-visible { background: var(--surface-2); }
  .swatch { width: 4px; align-self: stretch; border-radius: 3px; flex: none; }
  .info { flex: 1; min-width: 0; display: grid; }
  .hname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text); }
  .addr { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted-2); font-size: 11px; }
  .live { display: inline-flex; align-items: center; gap: 5px; font-size: 11px; color: var(--muted-2); }
  .acts { display: none; gap: 1px; }
  .host:hover .acts, .host:focus-within .acts { display: flex; }
  .host:hover .live { display: none; }

  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px 12px 18px;
    border-top: 1px solid var(--border);
    font-size: 11px;
  }
</style>
