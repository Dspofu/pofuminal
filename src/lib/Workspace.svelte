<script lang="ts">
  import Icon from "./Icon.svelte";
  import TerminalView from "./TerminalView.svelte";
  import FileManager from "./FileManager.svelte";
  import {
    activate,
    broadcastGroup,
    cfg,
    closeGroup,
    closeTab,
    dock,
    duplicateTab,
    editGroup,
    gridGroup,
    groupById,
    groups,
    hostById,
    leaveGroup,
    moveTab,
    moveToGroup,
    newGroup,
    openFiles,
    openTerminal,
    packGroups,
    popout,
    reconnect,
    saveSoon,
    tabs,
    toggleGroup,
    ui,
    ungroup,
  } from "./state.svelte";
  import { openMenu, promptDialog, type MenuItem } from "./ui.svelte";
  import type { Tab, TabGroup } from "./types";

  const terminals = $derived(tabs.filter((t) => t.kind === "terminal"));
  const gridGroupInfo = $derived(groupById(ui.gridGroup));
  const gridTabs = $derived(terminals.filter((t) => !t.poppedOut && (!ui.gridGroup || t.groupId === ui.gridGroup)));
  const cols = $derived(Math.max(1, Math.ceil(Math.sqrt(gridTabs.length))));
  const rows = $derived(Math.max(1, Math.ceil(gridTabs.length / cols)));
  const liveTerms = $derived(terminals.filter((t) => t.status === "open").length);

  function isVisible(t: Tab) {
    if (ui.layout === "grid") return gridTabs.includes(t);
    return t.id === ui.activeTab;
  }

  function gridPos(t: Tab) {
    const i = gridTabs.indexOf(t);
    if (ui.layout !== "grid" || i < 0) return "";
    return `grid-column:${(i % cols) + 1};grid-row:${Math.floor(i / cols) + 1}`;
  }

  function tabMenu(e: MouseEvent, t: Tab) {
    const host = hostById(t.hostId);
    openMenu(e, [
      ...(t.kind === "terminal" ? [{ label: "Duplicar aba", icon: "copy", hint: "Ctrl+Shift+D", run: () => duplicateTab(t), disabled: !host }] : []),
      { label: "Novo terminal neste host", icon: "plus", run: () => host && openTerminal(host), disabled: !host },
      { label: "Arquivos deste host", icon: "folder", run: () => host && openFiles(host, t.status === "open" ? t.connId : ""), disabled: !host },
      { separator: true },
      { label: "Novo grupo com esta aba", icon: "folder-plus", run: () => newGroup([t]) },
      ...groups
        .filter((g) => g.id !== t.groupId)
        .map((g): MenuItem => ({ label: `Mover para ${g.name}`, icon: "move", color: g.color, run: () => moveToGroup(t, g) })),
      ...(t.groupId ? [{ label: "Tirar do grupo", icon: "log-out", run: () => leaveGroup(t) }] : []),
      { separator: true },
      t.poppedOut
        ? { label: "Trazer de volta", icon: "dock", run: () => dock(t) }
        : { label: "Destacar em janela", icon: "popout", run: () => popout(t), disabled: t.kind !== "terminal" || !t.shellId },
      { label: "Renomear", icon: "pencil", run: () => rename(t) },
      { label: "Reconectar", icon: "rotate-cw", run: () => reconnect(t), disabled: t.kind !== "terminal" },
      { separator: true },
      { label: "Fechar", icon: "x", danger: true, run: () => closeTab(t) },
    ]);
  }

  function groupMenu(e: MouseEvent, g: TabGroup) {
    const members = tabs.filter((t) => t.groupId === g.id);
    const terms = members.filter((t) => t.kind === "terminal");
    openMenu(e, [
      { label: "Editar nome e cor", icon: "pencil", run: () => editGroup(g) },
      { label: g.collapsed ? "Expandir" : "Recolher", icon: g.collapsed ? "chevron-down" : "chevron-up", run: () => toggleGroup(g) },
      { separator: true },
      { label: "Ver terminais em grade", icon: "grid", run: () => gridGroup(g), disabled: !terms.some((t) => !t.poppedOut) },
      { label: "Transmitir para o grupo", icon: "radio", run: () => broadcastGroup(g), disabled: !terms.some((t) => t.status === "open") },
      { label: "Novo terminal no grupo", icon: "plus", run: () => addToGroup(g), disabled: !hostById(members[members.length - 1]?.hostId) },
      { separator: true },
      { label: "Desagrupar", icon: "x-circle", run: () => ungroup(g) },
      { label: "Fechar grupo", icon: "x", danger: true, run: () => closeGroup(g) },
    ]);
  }

  /** Duplica a última aba do grupo (o novo terminal entra no grupo, ao lado dela). */
  function addToGroup(g: TabGroup) {
    const last = tabs.findLast((t) => t.groupId === g.id);
    if (last) void duplicateTab(last);
  }

  async function rename(t: Tab) {
    const r = await promptDialog({ title: "Renomear aba", fields: [{ key: "title", label: "Nome", value: t.title }], okText: "Salvar" });
    if (r?.title?.trim()) t.title = r.title.trim();
  }

  // ---- arrastar abas: reordenar ou soltar fora da janela para destacar ----
  let drag = $state<{ tab: Tab; x: number; y: number; startX: number; moved: boolean; outside: boolean } | null>(null);
  let tabEls: HTMLElement[] = $state([]);

  function onTabDown(e: PointerEvent, t: Tab) {
    if (e.button !== 0) return;
    activate(t);
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { tab: t, x: e.clientX, y: e.clientY, startX: e.clientX, moved: false, outside: false };
  }
  function onTabMove(e: PointerEvent) {
    if (!drag) return;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (Math.abs(e.clientX - drag.startX) > 6 || Math.abs(e.clientY - 20) > 30) drag.moved = true;
    const m = 8;
    drag.outside = e.clientX < -m || e.clientY < -m || e.clientX > innerWidth + m || e.clientY > innerHeight + m;
    if (drag.moved && !drag.outside) {
      const from = tabs.indexOf(drag.tab);
      const to = tabEls.findIndex((el) => {
        if (!el) return false;
        const r = el.getBoundingClientRect();
        return e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top - 20 && e.clientY <= r.bottom + 20;
      });
      if (to >= 0 && to !== from) {
        moveTab(from, to);
        joinByNeighbors(drag.tab, to);
      }
    }
  }

  /** A aba arrastada fica no grupo dos vizinhos: entra se cair dentro de um, sai se cair fora do seu. */
  function joinByNeighbors(t: Tab, at: number) {
    const prev = tabs[at - 1]?.groupId;
    const next = tabs[at + 1]?.groupId;
    if (t.groupId && (prev === t.groupId || next === t.groupId)) return;
    const alone = !!t.groupId && !tabs.some((x) => x !== t && x.groupId === t.groupId);
    if (prev && prev === next) t.groupId = prev;
    else if (!alone) t.groupId = undefined;
  }
  function onTabUp(e: PointerEvent) {
    if (!drag) return;
    const d = drag;
    drag = null;
    if (d.moved) packGroups();
    if (d.moved && d.outside && d.tab.kind === "terminal") void popout(d.tab, e.screenX, e.screenY);
  }

  const statusDot = (t: Tab) => (t.status === "open" ? "ok" : t.status === "connecting" ? "busy" : t.status === "error" ? "err" : "off");
</script>

<section class="workspace">
  <header class="bar">
    <div class="tabs" role="tablist">
      {#each tabs as t, i (t.id)}
        {@const host = hostById(t.hostId)}
        {@const g = groupById(t.groupId)}
        {#if g && tabs[i - 1]?.groupId !== g.id}
          {@const count = tabs.filter((x) => x.groupId === g.id).length}
          <button
            class="group-chip"
            class:collapsed={g.collapsed}
            style:--g={g.color}
            title={g.collapsed ? `${g.name}: ${count} aba(s) recolhida(s). Clique para expandir.` : `${g.name}. Clique para recolher; botão direito para mais opções.`}
            aria-expanded={!g.collapsed}
            onclick={() => toggleGroup(g)}
            oncontextmenu={(e) => groupMenu(e, g)}>
            <span class="gname">{g.name}</span>
            {#if g.collapsed}<span class="gcount">{count}</span>{/if}
          </button>
        {/if}
        {#if !g?.collapsed}
        <div
          bind:this={tabEls[i]}
          class="tab"
          class:grouped={!!g}
          style:--g={g?.color}
          class:active={t.id === ui.activeTab}
          class:dragging={drag?.tab === t && drag.moved}
          class:popped={t.poppedOut}
          role="tab"
          tabindex="0"
          aria-selected={t.id === ui.activeTab}
          title={t.poppedOut ? `${t.title} — em janela separada` : t.title}
          onpointerdown={(e) => onTabDown(e, t)}
          onpointermove={onTabMove}
          onpointerup={onTabUp}
          onpointercancel={() => (drag = null)}
          oncontextmenu={(e) => tabMenu(e, t)}
          onauxclick={(e) => e.button === 1 && closeTab(t)}
          onkeydown={(e) => e.key === "Enter" && activate(t)}>
          <span class="swatch" style:background={host?.color ?? "var(--muted-2)"}></span>
          <Icon name={t.kind === "files" ? "folder" : t.poppedOut ? "popout" : "terminal"} size={14} />
          <span class="name">{t.title}</span>
          <span class="dot {statusDot(t)}"></span>
          <button class="icon-btn sm close" title="Fechar" aria-label="Fechar aba" onpointerdown={(e) => e.stopPropagation()} onclick={() => closeTab(t)}>
            <Icon name="x" size={13} />
          </button>
        </div>
        {/if}
      {/each}
    </div>

    <div class="tools">
      <div class="segmented" role="group" aria-label="Layout">
        <button class:on={ui.layout === "tabs"} title="Uma aba por vez" onclick={() => (ui.layout = "tabs")}><Icon name="tabs" size={14} /></button>
        <button class:on={ui.layout === "grid"} title="Todos os terminais lado a lado" onclick={() => { ui.layout = "grid"; ui.gridGroup = ""; }}><Icon name="grid" size={14} /></button>
      </div>
      {#if ui.layout === "grid" && gridGroupInfo}
        <span class="grid-scope" style:--g={gridGroupInfo.color}>
          <span class="gdot"></span>{gridGroupInfo.name}
          <button class="icon-btn sm" title="Mostrar todos os terminais" aria-label="Mostrar todos os terminais" onclick={() => (ui.gridGroup = "")}><Icon name="x" size={12} /></button>
        </span>
      {/if}
      <button
        class="btn sm"
        class:soft={ui.broadcast}
        title="Transmitir: o que você digita vai para todos os terminais marcados"
        disabled={liveTerms < 2 && !ui.broadcast}
        onclick={() => (ui.broadcast = !ui.broadcast)}>
        <Icon name="radio" size={14} />
        {ui.broadcast ? "Transmitindo" : "Transmitir"}
      </button>
      <button
        class="icon-btn"
        class:on={cfg.settings.showActions}
        title="Painel de ações"
        aria-label="Painel de ações"
        onclick={() => {
          cfg.settings.showActions = !cfg.settings.showActions;
          saveSoon();
        }}><Icon name="panel-right" /></button>
    </div>
  </header>

  {#if ui.broadcast}
    <div class="broadcast-bar">
      <Icon name="radio" size={14} />
      <span>O que você digitar vai para todos os terminais marcados. Desmarque no cabeçalho de cada terminal.</span>
      <button class="btn sm ghost" onclick={() => (ui.broadcast = false)}>Parar</button>
    </div>
  {/if}

  <div class="stage" class:grid={ui.layout === "grid"} style:grid-template-columns={`repeat(${cols}, minmax(0, 1fr))`} style:grid-template-rows={`repeat(${rows}, minmax(0, 1fr))`}>
    {#each tabs as t (t.id)}
      {@const shown = isVisible(t)}
      <div class="pane" class:shown class:focused={ui.layout === "grid" && t.id === ui.activeTab} style={gridPos(t)}>
        {#if ui.layout === "grid" && t.kind === "terminal"}
          <div class="pane-head" onpointerdown={() => activate(t)} role="presentation">
            <span class="swatch" style:background={hostById(t.hostId)?.color}></span>
            <span class="name">{t.title}</span>
            <span class="dot {statusDot(t)}"></span>
            <span class="spacer"></span>
            {#if ui.broadcast}
              <label class="check bc" title="Recebe a transmissão">
                <input type="checkbox" bind:checked={t.broadcast} /> transmitir
              </label>
            {/if}
            <button class="icon-btn sm" title="Destacar em janela" onclick={() => popout(t)} disabled={!t.shellId}><Icon name="popout" size={13} /></button>
            <button class="icon-btn sm" title="Só este" onclick={() => { activate(t); ui.layout = "tabs"; }}><Icon name="tabs" size={13} /></button>
            <button class="icon-btn sm" title="Fechar" onclick={() => closeTab(t)}><Icon name="x" size={13} /></button>
          </div>
        {/if}

        <div class="pane-body">
          {#if t.kind === "terminal"}
            {#if t.poppedOut}
              <div class="empty">
                <Icon name="popout" size={28} stroke={1.4} />
                <div>Este terminal está numa janela separada.</div>
                <button class="btn soft" onclick={() => dock(t)}><Icon name="dock" size={14} /> Trazer de volta</button>
              </div>
            {:else if t.connId}
              <TerminalView tab={t} visible={shown} />
            {/if}
          {:else if t.connId && t.status !== "error"}
            <FileManager tab={t} visible={shown} />
          {/if}

          {#if t.status === "connecting" && !t.shellId && !t.poppedOut}
            <div class="overlay">
              <Icon name="loader" size={22} class="spin" />
              <span>Conectando em {t.title}…</span>
            </div>
          {:else if t.status === "error"}
            <div class="overlay">
              <Icon name="alert" size={24} />
              <strong>Não foi possível conectar</strong>
              <p class="err">{t.error}</p>
              <div class="row">
                <button class="btn primary" onclick={() => reconnect(t)}><Icon name="rotate-cw" size={14} /> Tentar de novo</button>
                <button class="btn" onclick={() => closeTab(t, false)}>Fechar</button>
              </div>
            </div>
          {:else if t.status === "closed" && t.kind === "terminal" && !t.poppedOut}
            <div class="ended">
              <Icon name="info" size={14} />
              <span>Sessão encerrada.</span>
              <button class="btn sm soft" onclick={() => reconnect(t)}><Icon name="rotate-cw" size={13} /> Reconectar</button>
              <button class="btn sm ghost" onclick={() => closeTab(t, false)}>Fechar aba</button>
            </div>
          {/if}
        </div>
      </div>
    {/each}
  </div>

  {#if drag?.moved}
    <div class="drag-ghost" style:left="{drag.x + 12}px" style:top="{drag.y + 10}px">
      <Icon name={drag.outside ? "popout" : "terminal"} size={14} />
      {drag.outside ? "Solte para abrir em outra janela" : drag.tab.title}
    </div>
  {/if}
</section>

<style>
  .workspace { display: flex; flex-direction: column; min-width: 0; min-height: 0; height: 100%; background: var(--bg); }
  .bar {
    display: flex;
    align-items: flex-end;
    gap: 10px;
    height: 46px;
    padding: 0 10px 0 6px;
    border-bottom: 1px solid var(--border);
    background: var(--head-glass);
    flex: none;
  }
  .tabs { display: flex; align-items: flex-end; gap: 3px; flex: 1; min-width: 0; overflow-x: auto; scrollbar-width: none; height: 100%; padding-top: 7px; }
  .tabs::-webkit-scrollbar { display: none; }
  .tab {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 34px;
    min-width: 120px;
    max-width: 220px;
    padding: 0 6px 0 10px;
    border: 1px solid transparent;
    border-bottom: 0;
    border-radius: 9px 9px 0 0;
    color: var(--muted);
    cursor: default;
    flex: none;
    position: relative;
    touch-action: none;
  }
  .tab:hover { background: var(--surface-2); color: var(--text); }
  .tab.active { background: var(--bg); border-color: var(--border); color: var(--text); }
  .tab.active::after { content: ""; position: absolute; left: 0; right: 0; bottom: -1px; height: 1px; background: var(--bg); }
  .tab.dragging { opacity: 0.5; }
  .tab.popped .name { font-style: italic; }
  .tab .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tab .close { opacity: 0; }
  .tab:hover .close, .tab.active .close { opacity: 1; }
  .swatch { width: 3px; height: 14px; border-radius: 2px; flex: none; }

  /* Grupos: rótulo colorido antes das abas e um fio da mesma cor no topo de cada uma. */
  .group-chip {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    max-width: 160px;
    margin: 0 2px 5px 4px;
    padding: 0 9px;
    border: 1px solid color-mix(in srgb, var(--g) 45%, transparent);
    border-radius: 7px;
    background: color-mix(in srgb, var(--g) 16%, transparent);
    color: var(--text);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    flex: none;
  }
  .group-chip:hover { background: color-mix(in srgb, var(--g) 26%, transparent); }
  .group-chip .gname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .group-chip .gcount {
    min-width: 18px;
    padding: 0 5px;
    border-radius: 9px;
    background: var(--g);
    color: #10140d;
    font-size: 11px;
    line-height: 16px;
    text-align: center;
  }
  .tab.grouped::before {
    content: "";
    position: absolute;
    left: 8px;
    right: 8px;
    top: -1px;
    height: 2px;
    border-radius: 2px;
    background: var(--g);
  }
  .grid-scope {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 2px 0 9px;
    border: 1px solid var(--border);
    border-radius: 8px;
    color: var(--text);
    font-size: 12px;
  }
  .grid-scope .gdot { width: 8px; height: 8px; border-radius: 50%; background: var(--g); }
  .tools { display: flex; align-items: center; gap: 8px; height: 100%; flex: none; }

  .broadcast-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 14px;
    background: var(--accent-soft);
    border-bottom: 1px solid var(--accent-line);
    color: var(--text);
    font-size: 12px;
  }
  .broadcast-bar span { flex: 1; }

  .stage { position: relative; flex: 1; min-height: 0; }
  .stage.grid { display: grid; gap: 6px; padding: 6px; }
  .pane { position: absolute; inset: 0; display: none; flex-direction: column; min-width: 0; min-height: 0; }
  .pane.shown { display: flex; }
  .stage.grid .pane { position: relative; inset: auto; border: 1px solid var(--border); border-radius: 10px; overflow: hidden; }
  .stage.grid .pane.focused { border-color: var(--accent); }
  .pane-head {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 32px;
    padding: 0 6px 0 10px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
    color: var(--muted);
    font-size: 12px;
    flex: none;
  }
  .pane-head .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text); }
  .pane-head .spacer { flex: 1; }
  .bc { font-size: 11px; margin-right: 4px; }
  .pane-body { position: relative; flex: 1; min-height: 0; }

  .overlay {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    align-content: center;
    gap: 10px;
    padding: 24px;
    background: color-mix(in srgb, var(--bg) 88%, transparent);
    color: var(--muted);
    text-align: center;
    z-index: 2;
  }
  .overlay strong { color: var(--text); font-size: 14px; }
  .overlay .err { max-width: 520px; margin: 0; color: var(--danger); white-space: pre-wrap; user-select: text; font-size: 12px; }
  .overlay .row { display: flex; gap: 8px; margin-top: 4px; }

  .ended {
    position: absolute;
    left: 50%;
    bottom: 14px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px 6px 12px;
    border: 1px solid var(--border-2);
    border-radius: 11px;
    background: var(--surface);
    box-shadow: var(--shadow);
    color: var(--muted);
    z-index: 2;
    white-space: nowrap;
  }

  .drag-ghost {
    position: fixed;
    z-index: 50;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 10px;
    border: 1px solid var(--accent-line);
    border-radius: 9px;
    background: var(--accent-soft);
    color: var(--text);
    pointer-events: none;
    box-shadow: var(--shadow);
    font-size: 12px;
  }
</style>
