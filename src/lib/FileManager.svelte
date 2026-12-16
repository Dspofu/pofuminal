<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";
  import { api, errText, isTauri, listen, onFileDrop, pickFiles } from "./api";
  import { copyText } from "./clipboard";
  import { uid } from "./defaults";
  import { activate, hostById, openTerminal, tabs, writeTo } from "./state.svelte";
  import { confirmDialog, openMenu, promptDialog, toast, type MenuItem } from "./ui.svelte";
  import type { SftpEntry, Tab } from "./types";

  let { tab, visible }: { tab: Tab; visible: boolean } = $props();

  let entries = $state<SftpEntry[]>([]);
  let loading = $state(false);
  let error = $state("");
  let pathInput = $state("");
  let selected = $state<Set<string>>(new Set());
  let anchor = -1;
  let showHidden = $state(false);
  let sortKey = $state<"name" | "size" | "mtime">("name");
  let sortAsc = $state(true);
  let back: string[] = [];
  let fwd: string[] = [];
  let listEl: HTMLDivElement;
  let dropHover = $state(false);

  interface Transfer { id: string; label: string; done: number; total: number; file: string; kind: "up" | "down" }
  let transfers = $state<Transfer[]>([]);

  let editor = $state<{ path: string; text: string; orig: string; saving: boolean } | null>(null);

  const view = $derived.by(() => {
    const list = entries.filter((e) => showHidden || !e.name.startsWith("."));
    const dir = (e: SftpEntry) => (e.kind === "dir" || e.kind === "linkdir" ? 0 : 1);
    const k = sortKey;
    return [...list].sort((a, b) => {
      const d = dir(a) - dir(b);
      if (d) return d;
      const v = k === "name" ? a.name.localeCompare(b.name, "pt-BR", { numeric: true, sensitivity: "base" }) : k === "size" ? a.size - b.size : (a.mtime ?? 0) - (b.mtime ?? 0);
      return sortAsc ? v : -v;
    });
  });

  const crumbs = $derived.by(() => {
    const parts = tab.cwd.split("/").filter(Boolean);
    return [{ name: "/", path: "/" }, ...parts.map((p, i) => ({ name: p, path: "/" + parts.slice(0, i + 1).join("/") }))];
  });

  async function load(path: string, push = true) {
    loading = true;
    error = "";
    try {
      const list = await api.sftpList(tab.connId, path);
      if (push && tab.cwd && tab.cwd !== path) {
        back.push(tab.cwd);
        fwd = [];
      }
      entries = list;
      tab.cwd = path;
      pathInput = path;
      selected = new Set();
      anchor = -1;
    } catch (e) {
      error = errText(e);
      pathInput = tab.cwd;
    } finally {
      loading = false;
    }
  }

  const refresh = () => load(tab.cwd, false);
  const parent = (p: string) => (p === "/" ? "/" : p.replace(/\/[^/]+\/?$/, "") || "/");
  const join = (d: string, n: string) => (d.endsWith("/") ? d + n : d + "/" + n);

  function goBack() {
    const p = back.pop();
    if (p) {
      fwd.push(tab.cwd);
      void load(p, false);
    }
  }
  function goFwd() {
    const p = fwd.pop();
    if (p) {
      back.push(tab.cwd);
      void load(p, false);
    }
  }
  async function goHome() {
    try {
      await load(await api.sftpHome(tab.connId));
    } catch (e) {
      error = errText(e);
    }
  }

  function open(e: SftpEntry) {
    if (e.kind === "dir" || e.kind === "linkdir") void load(e.path);
    else void edit(e);
  }

  function select(e: SftpEntry, ev: MouseEvent) {
    const idx = view.indexOf(e);
    const s = new Set(ev.ctrlKey || ev.metaKey ? selected : []);
    if (ev.shiftKey && anchor >= 0) {
      const [a, b] = [Math.min(anchor, idx), Math.max(anchor, idx)];
      for (let i = a; i <= b; i++) s.add(view[i].path);
    } else if ((ev.ctrlKey || ev.metaKey) && s.has(e.path)) s.delete(e.path);
    else {
      s.add(e.path);
      anchor = idx;
    }
    selected = s;
  }

  const selection = () => view.filter((e) => selected.has(e.path));

  async function edit(e: SftpEntry) {
    if (e.size > 4 * 1024 * 1024) {
      if (await confirmDialog({ title: "Arquivo grande", message: `${e.name} tem ${fmtSize(e.size)}. Baixar em vez de abrir?`, okText: "Baixar" })) void download([e]);
      return;
    }
    try {
      const text = await api.sftpReadText(tab.connId, e.path);
      editor = { path: e.path, text, orig: text, saving: false };
    } catch (err) {
      const msg = errText(err);
      if (msg.includes("binário") && (await confirmDialog({ title: e.name, message: msg, okText: "Baixar" }))) void download([e]);
      else if (!msg.includes("binário")) toast(msg, "error");
    }
  }

  async function saveEditor() {
    if (!editor) return;
    editor.saving = true;
    try {
      await api.sftpWriteText(tab.connId, editor.path, editor.text);
      editor.orig = editor.text;
      toast("Arquivo salvo", "ok", 2000);
      void refresh();
    } catch (e) {
      toast("Não foi possível salvar: " + errText(e), "error");
    } finally {
      if (editor) editor.saving = false;
    }
  }

  async function closeEditor() {
    if (editor && editor.text !== editor.orig) {
      const ok = await confirmDialog({ title: "Descartar alterações?", message: "O arquivo tem alterações não salvas.", okText: "Descartar", danger: true });
      if (!ok) return;
    }
    editor = null;
  }

  async function newItem(kind: "dir" | "file") {
    const r = await promptDialog({ title: kind === "dir" ? "Nova pasta" : "Novo arquivo", fields: [{ key: "name", label: "Nome" }], okText: "Criar" });
    const name = r?.name?.trim();
    if (!name) return;
    if (name.includes("/")) return toast("O nome não pode ter barra (/).", "error");
    try {
      const p = join(tab.cwd, name);
      if (kind === "dir") await api.sftpMkdir(tab.connId, p);
      else await api.sftpCreateFile(tab.connId, p);
      await refresh();
    } catch (e) {
      toast(errText(e), "error");
    }
  }

  async function rename(e: SftpEntry) {
    const r = await promptDialog({ title: "Renomear", fields: [{ key: "name", label: "Novo nome", value: e.name }], okText: "Renomear" });
    const name = r?.name?.trim();
    if (!name || name === e.name) return;
    try {
      await api.sftpRename(tab.connId, e.path, join(parent(e.path), name));
      await refresh();
    } catch (err) {
      toast(errText(err), "error");
    }
  }

  async function remove(list: SftpEntry[]) {
    if (!list.length) return;
    const dirs = list.filter((e) => e.kind === "dir").length;
    const ok = await confirmDialog({
      title: list.length === 1 ? `Excluir ${list[0].name}?` : `Excluir ${list.length} itens?`,
      message: `Isso apaga do dispositivo de forma permanente — não há lixeira no SFTP.${dirs ? " Pastas são apagadas com tudo o que tiverem dentro." : ""}`,
      detail: list.map((e) => e.path).slice(0, 12).join("\n") + (list.length > 12 ? `\n… e mais ${list.length - 12}` : ""),
      okText: "Excluir permanentemente",
      danger: true,
    });
    if (!ok) return;
    try {
      await api.sftpRemove(tab.connId, list.map((e) => e.path));
      toast(list.length === 1 ? "Item excluído" : `${list.length} itens excluídos`, "ok", 2500);
    } catch (e) {
      toast(errText(e), "error");
    }
    await refresh();
  }

  async function runTransfer(kind: "up" | "down", label: string, fn: (id: string) => Promise<number>) {
    const id = uid("tr");
    transfers.push({ id, label, done: 0, total: 0, file: "", kind });
    try {
      await fn(id);
      toast(kind === "up" ? `Envio concluído: ${label}` : `Download concluído: ${label}`, "ok", 3000);
    } catch (e) {
      toast(errText(e), "error");
    } finally {
      const i = transfers.findIndex((t) => t.id === id);
      if (i >= 0) transfers.splice(i, 1);
      if (kind === "up") void refresh();
    }
  }

  async function upload(paths?: string[]) {
    const list = paths ?? (await pickFiles({ multiple: true, title: "Arquivos para enviar" }));
    if (!list.length) return;
    const dir = tab.cwd;
    const label = list.length === 1 ? list[0].split(/[\\/]/).pop()! : `${list.length} itens`;
    await runTransfer("up", label, (id) => api.sftpUpload(tab.connId, list, dir, id));
  }

  async function uploadFolder() {
    const list = await pickFiles({ directory: true, title: "Pasta para enviar" });
    if (list.length) await upload(list);
  }

  async function download(list: SftpEntry[]) {
    if (!list.length) return;
    if (!isTauri) return toast("Download disponível no aplicativo.", "info");
    const [dir] = await pickFiles({ directory: true, title: "Salvar em qual pasta?" });
    if (!dir) return;
    const label = list.length === 1 ? list[0].name : `${list.length} itens`;
    await runTransfer("down", label, (id) => api.sftpDownload(tab.connId, list.map((e) => e.path), dir, id));
  }

  async function terminalHere(path = tab.cwd) {
    const cmd = `cd '${path.replace(/'/g, "'\\''")}'\r`;
    let t = tabs.find((x) => x.kind === "terminal" && x.hostId === tab.hostId && x.status === "open" && !x.poppedOut);
    if (!t) {
      const host = hostById(tab.hostId);
      if (!host) return;
      void openTerminal(host);
      for (let i = 0; i < 100; i++) {
        await new Promise((r) => setTimeout(r, 150));
        t = [...tabs].reverse().find((x) => x.kind === "terminal" && x.hostId === tab.hostId && x.status === "open");
        if (t) break;
      }
      if (!t) return;
    }
    writeTo(t.shellId, cmd);
    activate(t);
  }

  function rowMenu(ev: MouseEvent, e?: SftpEntry) {
    if (e && !selected.has(e.path)) selected = new Set([e.path]);
    const sel = selection();
    const one = sel.length === 1 ? sel[0] : undefined;
    const isDir = one && (one.kind === "dir" || one.kind === "linkdir");
    const items: MenuItem[] = e
      ? [
          { label: isDir ? "Abrir" : "Abrir no editor", icon: isDir ? "folder-open" : "file-text", run: () => one && open(one), disabled: !one },
          { label: "Baixar", icon: "download", run: () => download(sel) },
          { label: "Renomear", icon: "pencil", run: () => one && rename(one), disabled: !one, hint: "F2" },
          { label: "Copiar caminho", icon: "copy", run: () => copyText(sel.map((x) => x.path).join("\n")) },
          ...(isDir ? [{ label: "Terminal nesta pasta", icon: "terminal", run: () => terminalHere(one!.path) }] : []),
          { separator: true },
          { label: "Excluir", icon: "trash", danger: true, run: () => remove(sel), hint: "Del" },
        ]
      : [
          { label: "Nova pasta", icon: "folder-plus", run: () => newItem("dir") },
          { label: "Novo arquivo", icon: "file-plus", run: () => newItem("file") },
          { label: "Enviar arquivos", icon: "upload", run: () => upload() },
          { label: "Enviar pasta", icon: "upload", run: () => uploadFolder() },
          { separator: true },
          { label: "Atualizar", icon: "rotate-cw", run: refresh, hint: "F5" },
          { label: "Terminal nesta pasta", icon: "terminal", run: () => terminalHere() },
        ];
    openMenu(ev, items);
  }

  function onKey(e: KeyboardEvent) {
    if (editor || (e.target as HTMLElement).tagName === "INPUT") return;
    const sel = selection();
    if (e.key === "F5") {
      e.preventDefault();
      void refresh();
    } else if (e.key === "Delete") void remove(sel);
    else if (e.key === "F2" && sel.length === 1) void rename(sel[0]);
    else if (e.key === "Enter" && sel.length === 1) open(sel[0]);
    else if (e.key === "Backspace" || (e.altKey && e.key === "ArrowUp")) void load(parent(tab.cwd));
    else if (e.ctrlKey && e.key.toLowerCase() === "a") {
      e.preventDefault();
      selected = new Set(view.map((x) => x.path));
    }
  }

  function setSort(k: typeof sortKey) {
    if (sortKey === k) sortAsc = !sortAsc;
    else {
      sortKey = k;
      sortAsc = k === "name";
    }
  }

  function fmtSize(n: number) {
    if (n < 1024) return `${n} B`;
    const u = ["KB", "MB", "GB", "TB"];
    let i = -1;
    do {
      n /= 1024;
      i++;
    } while (n >= 1024 && i < u.length - 1);
    return `${n.toLocaleString("pt-BR", { maximumFractionDigits: n < 10 ? 1 : 0 })} ${u[i]}`;
  }
  const fmtDate = (t: number | null) =>
    t ? new Date(t * 1000).toLocaleString("pt-BR", { day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" }) : "";

  function iconFor(e: SftpEntry) {
    if (e.kind === "dir" || e.kind === "linkdir") return "folder";
    if (e.kind === "link") return "link";
    if (/\.(txt|md|log|conf|cfg|ini|ya?ml|json|toml|sh|py|js|ts|rs|go|php|html?|css|sql|env|xml|service)$/i.test(e.name) || e.name.startsWith(".")) return "file-text";
    return "file";
  }

  onMount(() => {
    void goHome();
    const offs: Array<() => void> = [];
    void listen<{ id: string; file: string; done: number; total: number }>("transfer", (p) => {
      const t = transfers.find((x) => x.id === p.id);
      if (t) Object.assign(t, { file: p.file, done: p.done, total: p.total });
    }).then((f) => offs.push(f));
    void onFileDrop((paths) => {
      dropHover = false;
      if (visible && paths.length) void upload(paths);
    }).then((f) => offs.push(f));
    return () => offs.forEach((f) => f());
  });

  $effect(() => {
    if (visible) requestAnimationFrame(() => listEl?.focus());
  });
</script>

<div class="fm" role="presentation">
  <div class="toolbar">
    <button class="icon-btn" title="Voltar" aria-label="Voltar" onclick={goBack}><Icon name="arrow-left" /></button>
    <button class="icon-btn" title="Avançar" aria-label="Avançar" onclick={goFwd}><Icon name="arrow-right" /></button>
    <button class="icon-btn" title="Pasta acima" aria-label="Pasta acima" onclick={() => load(parent(tab.cwd))}><Icon name="arrow-up" /></button>
    <button class="icon-btn" title="Pasta pessoal" aria-label="Pasta pessoal" onclick={goHome}><Icon name="home" /></button>

    <form class="path" onsubmit={(e) => { e.preventDefault(); void load(pathInput.trim() || "/"); }}>
      <div class="crumbs">
        {#each crumbs as c, i (c.path)}
          <button type="button" class="crumb" onclick={() => load(c.path)}>{c.name}</button>
          {#if i > 0 && i < crumbs.length - 1}<span class="sep">/</span>{/if}
        {/each}
      </div>
      <input class="mono" bind:value={pathInput} spellcheck="false" aria-label="Caminho" />
    </form>

    <button class="icon-btn" title="Atualizar (F5)" aria-label="Atualizar" onclick={refresh}><Icon name="rotate-cw" class={loading ? "spin" : ""} /></button>
    <span class="divider"></span>
    <button class="icon-btn" title="Nova pasta" aria-label="Nova pasta" onclick={() => newItem("dir")}><Icon name="folder-plus" /></button>
    <button class="icon-btn" title="Novo arquivo" aria-label="Novo arquivo" onclick={() => newItem("file")}><Icon name="file-plus" /></button>
    <button class="btn sm soft" onclick={() => upload()}><Icon name="upload" size={14} /> Enviar</button>
    <button class="btn sm" disabled={!selected.size} onclick={() => download(selection())}><Icon name="download" size={14} /> Baixar</button>
    <button class="icon-btn" title="Excluir (Del)" aria-label="Excluir" disabled={!selected.size} onclick={() => remove(selection())}><Icon name="trash" /></button>
    <span class="divider"></span>
    <button class="icon-btn" class:on={showHidden} title="Mostrar arquivos ocultos" aria-label="Arquivos ocultos" onclick={() => (showHidden = !showHidden)}><Icon name={showHidden ? "eye" : "eye-off"} /></button>
    <button class="icon-btn" title="Terminal nesta pasta" aria-label="Terminal nesta pasta" onclick={() => terminalHere()}><Icon name="terminal" /></button>
  </div>

  <div
    class="list"
    class:drop={dropHover}
    bind:this={listEl}
    tabindex="0"
    role="grid"
    aria-label="Arquivos"
    onkeydown={onKey}
    oncontextmenu={(e) => rowMenu(e)}
    onpointerdown={(e) => {
      if (e.target === listEl) selected = new Set();
    }}
    ondragenter={() => (dropHover = true)}
    ondragleave={(e) => { if (e.target === listEl) dropHover = false; }}>
    <div class="head" role="row">
      <button class="c name" onclick={() => setSort("name")}>Nome {#if sortKey === "name"}<Icon name={sortAsc ? "chevron-up" : "chevron-down"} size={12} />{/if}</button>
      <button class="c size" onclick={() => setSort("size")}>Tamanho {#if sortKey === "size"}<Icon name={sortAsc ? "chevron-up" : "chevron-down"} size={12} />{/if}</button>
      <button class="c date" onclick={() => setSort("mtime")}>Modificado {#if sortKey === "mtime"}<Icon name={sortAsc ? "chevron-up" : "chevron-down"} size={12} />{/if}</button>
      <span class="c perms">Permissões</span>
    </div>

    {#if error}
      <div class="empty"><Icon name="alert" size={26} stroke={1.4} /><div>{error}</div><button class="btn" onclick={goHome}>Ir para a pasta pessoal</button></div>
    {:else if !view.length && !loading}
      <div class="empty"><Icon name="folder-open" size={28} stroke={1.4} /><div>Pasta vazia. Arraste arquivos do Windows para cá para enviar.</div></div>
    {/if}

    {#each view as e (e.path)}
      <div
        class="row"
        class:sel={selected.has(e.path)}
        class:hidden={e.name.startsWith(".")}
        role="row"
        tabindex="-1"
        onclick={(ev) => select(e, ev)}
        ondblclick={() => open(e)}
        oncontextmenu={(ev) => rowMenu(ev, e)}
        onkeydown={() => {}}>
        <span class="c name">
          <Icon name={iconFor(e)} size={16} class={e.kind === "dir" || e.kind === "linkdir" ? "folder-ic" : "file-ic"} />
          <span class="n">{e.name}</span>
          {#if e.kind === "link" || e.kind === "linkdir"}<span class="badge">link</span>{/if}
        </span>
        <span class="c size">{e.kind === "dir" || e.kind === "linkdir" ? "" : fmtSize(e.size)}</span>
        <span class="c date">{fmtDate(e.mtime)}</span>
        <span class="c perms mono">{e.perms}{e.owner ? ` ${e.owner}` : ""}</span>
      </div>
    {/each}
  </div>

  <footer class="status">
    <span>{view.length} itens{selected.size ? ` · ${selected.size} selecionado(s)` : ""}</span>
    {#each transfers as t (t.id)}
      <div class="transfer">
        <Icon name={t.kind === "up" ? "upload" : "download"} size={13} />
        <span class="tl">{t.file || t.label}</span>
        <div class="bar"><div style:width="{t.total ? Math.round((t.done / t.total) * 100) : 0}%"></div></div>
        <span class="pct">{t.total ? Math.round((t.done / t.total) * 100) : 0}%</span>
        <button class="icon-btn sm" title="Cancelar" aria-label="Cancelar transferência" onclick={() => api.transferCancel(t.id)}><Icon name="x" size={12} /></button>
      </div>
    {/each}
  </footer>
</div>

{#if editor}
  <Modal title={editor.path} width={900} onclose={closeEditor}>
    <textarea
      class="editor mono"
      bind:value={editor.text}
      spellcheck="false"
      onkeydown={(e) => {
        if (e.ctrlKey && e.key.toLowerCase() === "s") {
          e.preventDefault();
          void saveEditor();
        } else if (e.key === "Tab") {
          e.preventDefault();
          const t = e.currentTarget;
          const s = t.selectionStart;
          t.setRangeText("\t", s, t.selectionEnd, "end");
          editor!.text = t.value;
        }
      }}></textarea>
    {#snippet footer()}
      <span class="muted ed-hint">{editor!.text !== editor!.orig ? "Alterações não salvas · " : ""}Ctrl+S salva</span>
      <button class="btn" onclick={closeEditor}>Fechar</button>
      <button class="btn primary" disabled={editor!.saving || editor!.text === editor!.orig} onclick={saveEditor}><Icon name="save" size={14} /> Salvar no dispositivo</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .fm { position: absolute; inset: 0; display: flex; flex-direction: column; background: var(--bg); }
  .toolbar { display: flex; align-items: center; gap: 4px; padding: 8px 10px; border-bottom: 1px solid var(--border); background: var(--surface); }
  .divider { width: 1px; height: 20px; background: var(--border); margin: 0 4px; }
  .path {
    position: relative;
    flex: 1;
    min-width: 120px;
    height: 32px;
    margin: 0 6px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
  }
  .path input { position: absolute; inset: 0; width: 100%; padding: 0 10px; border: 0; border-radius: 8px; background: transparent; outline: none; font-size: 12px; opacity: 0; }
  .path:focus-within { border-color: var(--accent); }
  .path:focus-within input { opacity: 1; background: var(--bg); }
  .path:focus-within .crumbs { visibility: hidden; }
  .crumbs { position: absolute; inset: 0 10px 0 4px; display: flex; align-items: center; overflow: hidden; pointer-events: none; }
  .crumb { pointer-events: auto; border: 0; background: none; padding: 3px 5px; border-radius: 5px; color: var(--muted); cursor: pointer; white-space: nowrap; font-size: 12px; }
  .crumb:last-child { color: var(--text); }
  .crumb:hover { background: var(--surface-2); color: var(--text); }
  .sep { color: var(--muted-2); }

  .list { flex: 1; min-height: 0; overflow: auto; outline: none; padding-bottom: 12px; }
  .list.drop { box-shadow: inset 0 0 0 2px var(--accent); }
  .head, .row { display: grid; grid-template-columns: minmax(200px, 1fr) 100px 150px 170px; align-items: center; }
  .head { position: sticky; top: 0; z-index: 1; height: 30px; padding: 0 12px; background: var(--bg); border-bottom: 1px solid var(--border); }
  .head .c { display: inline-flex; align-items: center; gap: 4px; border: 0; background: none; color: var(--muted-2); font-size: 11px; cursor: pointer; text-align: left; padding: 0 6px; }
  .row { height: 30px; padding: 0 12px; margin: 1px 6px; border-radius: 7px; cursor: default; }
  .row:hover { background: var(--surface-2); }
  .row.sel { background: var(--accent-soft-2); }
  .row.hidden .n { color: var(--muted); }
  .row .c { padding: 0 6px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted-2); font-size: 12px; }
  .row .c.name { display: flex; align-items: center; gap: 9px; color: var(--text); font-size: 13px; }
  .row .n { overflow: hidden; text-overflow: ellipsis; }
  .row :global(.folder-ic) { color: var(--accent-2); }
  .row :global(.file-ic) { color: var(--muted-2); }
  .badge { font-size: 10px; padding: 0 5px; border: 1px solid var(--border-2); border-radius: 5px; color: var(--muted-2); }
  .size, .head .size { justify-content: flex-end; text-align: right; }
  .perms { font-size: 11px !important; }

  .status { display: flex; align-items: center; gap: 14px; min-height: 30px; padding: 4px 12px; border-top: 1px solid var(--border); background: var(--surface); color: var(--muted-2); font-size: 11px; flex-wrap: wrap; }
  .transfer { display: flex; align-items: center; gap: 8px; color: var(--text); }
  .tl { max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bar { width: 120px; height: 5px; border-radius: 4px; background: var(--surface-3); overflow: hidden; }
  .bar div { height: 100%; background: var(--accent); transition: width 0.15s; }
  .pct { width: 34px; text-align: right; color: var(--muted-2); }

  .editor {
    width: 100%;
    height: min(62vh, 640px);
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--term-bg);
    color: var(--text);
    font-size: 13px;
    line-height: 1.55;
    resize: none;
    outline: none;
    tab-size: 4;
    white-space: pre;
  }
  .editor:focus { border-color: var(--accent); }
  .ed-hint { margin-right: auto; font-size: 12px; }
</style>
