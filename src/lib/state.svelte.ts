// Estado da aplicação: configuração salva, abas abertas e as operações sobre elas.

import { api, currentWindow, errText, isTauri, listen, type ConnectArgs } from "./api";
import { defaultConfig, normalizeConfig, uid } from "./defaults";
import type { Action, Config, Host, Tab, TabKind } from "./types";
import { Cancelled, confirmDialog, promptDialog, toast } from "./ui.svelte";

export const cfg = $state<Config>(defaultConfig());

export const ui = $state({
  loaded: false,
  theme: "dark" as "dark" | "light",
  view: "sessions" as "sessions" | "flows" | "settings",
  layout: "tabs" as "tabs" | "grid",
  activeTab: "",
  lastTerminal: "",
  broadcast: false,
  hostFilter: "",
  editingHost: null as Host | null,
  editingAction: null as Action | null,
  runningFlows: [] as string[],
});

export const tabs = $state<Tab[]>([]);

// ---------- configuração ----------

let saveTimer: ReturnType<typeof setTimeout> | undefined;

export async function loadConfig() {
  try {
    const raw = await api.configLoad();
    Object.assign(cfg, normalizeConfig(raw));
  } catch (e) {
    toast("Não foi possível ler a configuração: " + errText(e), "error");
  }
  ui.loaded = true;
}

export function saveSoon() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveNow, 350);
}

export async function saveNow() {
  clearTimeout(saveTimer);
  try {
    await api.configSave($state.snapshot(cfg));
  } catch (e) {
    toast("Falha ao salvar a configuração: " + errText(e), "error");
  }
}

// ---------- tema ----------

let media: MediaQueryList | undefined;

export function effectiveTheme(): "dark" | "light" {
  const t = cfg.settings.theme;
  if (t !== "system") return t;
  media ??= matchMedia("(prefers-color-scheme: dark)");
  return media.matches ? "dark" : "light";
}

export async function applyTheme() {
  const theme = effectiveTheme();
  ui.theme = theme;
  const root = document.documentElement;
  root.dataset.theme = theme;
  root.classList.toggle("mica", isTauri && cfg.settings.mica);
  const w = await currentWindow();
  await w?.setTheme(cfg.settings.theme === "system" ? null : theme).catch(() => {});
}

// ---------- escrita nos terminais ----------

/** Fila por terminal: garante a ordem do que é digitado e junta rajadas (colar texto). */
class ShellWriter {
  private pending = "";
  private busy = false;
  constructor(private shellId: string) {}
  push(data: string) {
    this.pending += data;
    if (!this.busy) void this.flush();
  }
  private async flush() {
    this.busy = true;
    while (this.pending) {
      const chunk = this.pending;
      this.pending = "";
      try {
        await api.shellWrite(this.shellId, chunk);
      } catch {
        this.pending = "";
      }
    }
    this.busy = false;
  }
}
const writers = new Map<string, ShellWriter>();

export function writeTo(shellId: string, data: string) {
  let w = writers.get(shellId);
  if (!w) writers.set(shellId, (w = new ShellWriter(shellId)));
  w.push(data);
}

/** O que o usuário digita num terminal: vai para ele e, com transmissão ligada, para os marcados. */
export function typeInto(tab: Tab, data: string) {
  if (!tab.shellId) return;
  writeTo(tab.shellId, data);
  if (ui.broadcast && tab.broadcast) {
    for (const t of tabs) {
      if (t !== tab && t.kind === "terminal" && t.broadcast && t.shellId && t.status === "open") writeTo(t.shellId, data);
    }
  }
}

/** Terminais registrados (para focar depois de uma ação). */
export const termFocus = new Map<string, () => void>();

// ---------- conexões ----------

const connHost = new Map<string, string>(); // connId -> hostId
const connecting = new Map<string, Promise<string>>(); // hostId -> connId

export function hostById(id: string): Host | undefined {
  return cfg.hosts.find((h) => h.id === id) ?? ephemeral.get(id);
}
const ephemeral = new Map<string, Host>();

export function isSavedHost(h: Host) {
  return cfg.hosts.some((x) => x.id === h.id);
}

async function connectHost(host: Host): Promise<string> {
  const saved = isSavedHost(host);
  const args: ConnectArgs = {
    host: host.host,
    port: host.port || 22,
    username: host.username,
    auth: host.auth,
    keyPath: host.keyPath || undefined,
    hostId: saved && host.savePassword ? host.id : undefined,
  };
  let toSave: string | null = null;
  for (let attempt = 0; attempt < 6; attempt++) {
    try {
      const id = await api.connect(args);
      if (toSave !== null && saved) {
        await api.secretSet(host.id, toSave).catch((e) => toast(errText(e), "error"));
      }
      return id;
    } catch (e) {
      const msg = errText(e);
      if (msg.startsWith("HOSTKEY_UNKNOWN")) {
        const [, alg, fp] = msg.split("|");
        const ok = await confirmDialog({
          title: "Confirmar a identidade do servidor",
          message: `É a primeira conexão com ${host.host}:${host.port || 22}. Confira se a impressão digital abaixo é a do seu servidor (no servidor: ssh-keygen -lf /etc/ssh/ssh_host_${alg.replace("ssh-", "").replace(/-.*/, "")}_key.pub).`,
          detail: `${alg}\n${fp}`,
          okText: "Confiar e conectar",
        });
        if (!ok) throw new Cancelled();
        args.acceptFingerprint = fp;
        continue;
      }
      if (msg.startsWith("HOSTKEY_CHANGED")) {
        const [, alg, fp, source] = msg.split("|");
        if (source !== "app") {
          throw new Error(
            `A chave de ${host.host} não confere com a registrada no seu ~/.ssh/known_hosts. Se o servidor foi reinstalado, remova a antiga com: ssh-keygen -R ${host.host}`,
          );
        }
        const ok = await confirmDialog({
          title: "A chave do servidor mudou",
          message:
            "Isso acontece quando o servidor é reinstalado, mas também pode indicar que alguém está se passando por ele. Só continue se você sabe por que a chave mudou.",
          detail: `Nova chave: ${alg}\n${fp}`,
          okText: "Esquecer a antiga e confiar na nova",
          danger: true,
        });
        if (!ok) throw new Cancelled();
        await api.hostkeyForget(host.host, host.port || 22);
        args.acceptFingerprint = fp;
        continue;
      }
      if (msg === "NEED_PASSWORD" || msg === "NEED_PASSPHRASE" || msg === "AUTH_FAILED") {
        const keyPass = msg === "NEED_PASSPHRASE" || (host.auth === "key" && msg !== "NEED_PASSWORD");
        const r = await promptDialog({
          title: keyPass ? "Senha da chave privada" : `Senha de ${host.username || "usuário"}@${host.host}`,
          message: msg === "AUTH_FAILED" ? "O servidor recusou a autenticação. Confira a senha e tente de novo." : undefined,
          okText: "Conectar",
          fields: [
            { key: "secret", label: keyPass ? "Senha da chave" : "Senha", type: "password" },
            ...(saved ? [{ key: "save", label: "Lembrar no cofre do sistema", type: "checkbox" as const, value: host.savePassword }] : []),
          ],
        });
        if (!r) throw new Cancelled();
        if (keyPass) args.passphrase = r.secret;
        else args.password = r.secret;
        args.hostId = undefined;
        if (saved) {
          const h = cfg.hosts.find((x) => x.id === host.id);
          if (h) h.savePassword = !!r.save;
          toSave = r.save ? r.secret : null;
          if (!r.save) await api.secretDelete(host.id).catch(() => {});
          saveSoon();
        }
        continue;
      }
      throw new Error(msg);
    }
  }
  throw new Error("Muitas tentativas de conexão");
}

/** Reaproveita uma conexão viva com o mesmo host (novo canal, sem nova autenticação). */
async function getConn(host: Host, fresh = false): Promise<string> {
  if (!fresh) {
    for (const [cid, hid] of connHost) if (hid === host.id) return cid;
    const p = connecting.get(host.id);
    if (p) return p;
  }
  const p = connectHost(host);
  connecting.set(host.id, p);
  try {
    const id = await p;
    connHost.set(id, host.id);
    return id;
  } finally {
    connecting.delete(host.id);
  }
}

function dropConn(connId: string) {
  if (!connHost.has(connId)) return;
  connHost.delete(connId);
  void api.disconnect(connId).catch(() => {});
}

function releaseConn(connId: string) {
  if (!connId) return;
  if (tabs.some((t) => t.connId === connId)) return;
  dropConn(connId);
}

export function connectedCount(hostId: string) {
  return tabs.filter((t) => t.hostId === hostId && t.status === "open").length;
}

// ---------- abas ----------

function addTab(kind: TabKind, host: Host, connId = ""): Tab {
  const same = tabs.filter((t) => t.hostId === host.id && t.kind === kind).length;
  const base = host.name || host.host;
  tabs.push({
    id: uid("t"),
    kind,
    hostId: host.id,
    title: kind === "files" ? `${base} · arquivos` : same ? `${base} (${same + 1})` : base,
    connId,
    shellId: "",
    status: "connecting",
    error: "",
    poppedOut: false,
    broadcast: true,
    cwd: "",
  });
  const tab = tabs[tabs.length - 1];
  activate(tab);
  ui.view = "sessions";
  return tab;
}

export function activate(tab: Tab) {
  ui.activeTab = tab.id;
  if (tab.kind === "terminal") ui.lastTerminal = tab.id;
  if (tab.kind === "files" && ui.layout === "grid") ui.layout = "tabs";
}

async function attachConn(tab: Tab, host: Host, fresh = false) {
  tab.status = "connecting";
  tab.error = "";
  try {
    tab.connId = await getConn(host, fresh);
    if (tab.kind === "files") tab.status = "open";
  } catch (e) {
    if (e instanceof Cancelled) {
      if (!tab.shellId && tabs.includes(tab)) removeTab(tab);
      else tab.status = "closed";
      return;
    }
    tab.status = "error";
    tab.error = errText(e);
  }
}

export async function openTerminal(host: Host) {
  if (!host.host) return;
  if (!isSavedHost(host)) ephemeral.set(host.id, host);
  const tab = addTab("terminal", host);
  await attachConn(tab, host);
}

export async function openFiles(host: Host, connId = "") {
  if (!isSavedHost(host)) ephemeral.set(host.id, host);
  const existing = tabs.find((t) => t.kind === "files" && t.hostId === host.id);
  if (existing) {
    activate(existing);
    ui.view = "sessions";
    return;
  }
  const tab = addTab("files", host, connId);
  if (connId) tab.status = "open";
  else await attachConn(tab, host);
}

export function terminalOpened(tab: Tab, shellId: string) {
  tab.shellId = shellId;
  tab.status = "open";
  const host = hostById(tab.hostId);
  if (host?.startupCommand?.trim()) setTimeout(() => writeTo(shellId, host.startupCommand.trim() + "\r"), 400);
}

/** Reabre a sessão de uma aba encerrada ou com erro (reconecta se a conexão caiu). */
export async function reconnect(tab: Tab) {
  const host = hostById(tab.hostId);
  if (!host) return;
  if (tab.shellId) {
    void api.shellClose(tab.shellId).catch(() => {});
    writers.delete(tab.shellId);
  }
  tab.shellId = "";
  const old = tab.connId;
  tab.connId = "";
  // A conexão anterior pode ter caído: descarta se ninguém mais usa.
  if (old) {
    const alive = tabs.some((t) => t !== tab && t.connId === old && t.status === "open");
    if (!alive) dropConn(old);
  }
  await attachConn(tab, host);
}

function removeTab(tab: Tab) {
  const i = tabs.indexOf(tab);
  if (i < 0) return;
  tabs.splice(i, 1);
  if (ui.activeTab === tab.id) {
    const n = tabs[Math.min(i, tabs.length - 1)];
    ui.activeTab = n?.id ?? "";
  }
  if (ui.lastTerminal === tab.id) ui.lastTerminal = tabs.find((t) => t.kind === "terminal")?.id ?? "";
}

export async function closeTab(tab: Tab, ask = true) {
  if (ask && cfg.settings.confirmClose && tab.kind === "terminal" && tab.status === "open") {
    const ok = await confirmDialog({ title: "Fechar terminal", message: `Encerrar a sessão em ${tab.title}?`, okText: "Fechar" });
    if (!ok) return;
  }
  removeTab(tab);
  if (tab.shellId) {
    if (tab.poppedOut) void api.popoutClose(tab.shellId).catch(() => {});
    void api.shellClose(tab.shellId).catch(() => {});
    writers.delete(tab.shellId);
  }
  releaseConn(tab.connId);
}

export async function duplicateTab(tab: Tab) {
  const host = hostById(tab.hostId);
  if (host) await openTerminal(host);
}

export async function popout(tab: Tab, x?: number, y?: number) {
  if (!tab.shellId || tab.poppedOut) return;
  tab.poppedOut = true;
  try {
    await api.popoutOpen(tab.shellId, tab.title, x, y);
  } catch (e) {
    tab.poppedOut = false;
    toast("Não foi possível destacar: " + errText(e), "error");
  }
}

export function dock(tab: Tab) {
  if (tab.shellId) void api.popoutClose(tab.shellId).catch(() => {});
  tab.poppedOut = false;
}

export function moveTab(from: number, to: number) {
  if (from === to || from < 0 || to < 0 || from >= tabs.length || to >= tabs.length) return;
  const [t] = tabs.splice(from, 1);
  tabs.splice(to, 0, t);
}

// ---------- ações ----------

export function actionTargets(): Tab[] {
  const live = tabs.filter((t) => t.kind === "terminal" && t.shellId && t.status === "open");
  if (ui.broadcast) return live.filter((t) => t.broadcast);
  const active = live.find((t) => t.id === ui.activeTab) ?? live.find((t) => t.id === ui.lastTerminal);
  return active ? [active] : [];
}

const VAR = /\{\{\s*([^{}\s]+)\s*\}\}/g;

export async function runAction(action: Action) {
  const targets = actionTargets();
  if (!targets.length) {
    toast("Abra um terminal (ou marque terminais na transmissão) para rodar ações.", "error");
    return;
  }
  let command = action.command;
  const vars = [...new Set([...command.matchAll(VAR)].map((m) => m[1]))];
  if (vars.length) {
    const r = await promptDialog({
      title: action.name,
      message: action.description || undefined,
      okText: "Continuar",
      fields: vars.map((v) => ({ key: v, label: v.charAt(0).toUpperCase() + v.slice(1) })),
    });
    if (!r) return;
    command = command.replace(VAR, (_, v: string) => String(r[v] ?? ""));
  }
  if (action.confirm || action.danger) {
    const names = targets.map((t) => t.title).join(", ");
    const ok = await confirmDialog({
      title: `${action.name}?`,
      message: `Vai rodar em: ${names}`,
      detail: command,
      okText: action.danger ? `Sim, ${action.name.toLowerCase()}` : "Rodar",
      danger: action.danger,
    });
    if (!ok) return;
  }
  for (const t of targets) writeTo(t.shellId, command + "\r");
  const focus = termFocus.get(targets[0].id);
  focus?.();
}

// ---------- eventos do backend ----------

export async function wireBackendEvents() {
  await listen<{ shellId: string; code: number | null }>("shell-exit", ({ shellId }) => {
    const t = tabs.find((x) => x.shellId === shellId);
    if (t) t.status = "closed";
  });
  await listen<string>("popout-closed", (shellId) => {
    const t = tabs.find((x) => x.shellId === shellId);
    if (t) t.poppedOut = false;
  });
  ui.runningFlows = await api.flowRunning().catch(() => []);
}
