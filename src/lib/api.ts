// Ponte com o backend Rust. Fora do Tauri (no navegador, para desenvolver a interface)
// cai num backend simulado, carregado só nesse caso.

import type { ExecOutput, FlowEvent, SftpEntry } from "./types";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
type Listen = <T>(event: string, cb: (payload: T) => void) => Promise<() => void>;
type MakeChannel = (onData: (bytes: Uint8Array) => void) => unknown;

let invokeImpl: Invoke;
let listenImpl: Listen;
let channelImpl: MakeChannel;

const ready = (async () => {
  if (isTauri) {
    const core = await import("@tauri-apps/api/core");
    const ev = await import("@tauri-apps/api/event");
    invokeImpl = core.invoke;
    listenImpl = (event, cb) => ev.listen(event, (e) => cb(e.payload as never));
    channelImpl = (onData) => {
      const ch = new core.Channel<unknown>();
      ch.onmessage = (m) => onData(toBytes(m));
      return ch;
    };
  } else {
    const mock = await import("./mock");
    invokeImpl = mock.invoke;
    listenImpl = mock.listen;
    channelImpl = mock.channel;
  }
})();

function toBytes(m: unknown): Uint8Array {
  if (m instanceof Uint8Array) return m;
  if (m instanceof ArrayBuffer) return new Uint8Array(m);
  if (Array.isArray(m)) return new Uint8Array(m as number[]);
  if (typeof m === "string") return new TextEncoder().encode(m);
  return new Uint8Array();
}

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  await ready;
  return invokeImpl<T>(cmd, args);
}

export async function listen<T>(event: string, cb: (payload: T) => void): Promise<() => void> {
  await ready;
  return listenImpl<T>(event, cb);
}

async function channel(onData: (b: Uint8Array) => void) {
  await ready;
  return channelImpl(onData);
}

/** Mensagem legível para erros vindos do backend. */
export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

export interface ConnectArgs {
  host: string;
  port: number;
  username: string;
  auth: string;
  password?: string;
  keyPath?: string;
  passphrase?: string;
  acceptFingerprint?: string;
  hostId?: string;
}

export const api = {
  configLoad: () => invoke<unknown>("config_load"),
  configSave: (value: unknown) => invoke<void>("config_save", { value }),
  dataDir: () => invoke<string>("data_dir"),
  secretSet: (hostId: string, secret: string) => invoke<void>("secret_set", { hostId, secret }),
  secretDelete: (hostId: string) => invoke<void>("secret_delete", { hostId }),
  secretExists: (hostId: string) => invoke<boolean>("secret_exists", { hostId }),
  hostkeyForget: (host: string, port: number) => invoke<number>("hostkey_forget", { host, port }),

  connect: (args: ConnectArgs) => invoke<string>("ssh_connect", { args }),
  disconnect: (connId: string) => invoke<void>("ssh_disconnect", { connId }),
  exec: (connId: string, command: string, timeoutSecs = 60) => invoke<ExecOutput>("ssh_exec", { connId, command, timeoutSecs }),

  async shellOpen(connId: string, cols: number, rows: number, onData: (b: Uint8Array) => void) {
    return invoke<string>("shell_open", { connId, cols, rows, onData: await channel(onData) });
  },
  async shellAttach(shellId: string, onData: (b: Uint8Array) => void) {
    return invoke<boolean>("shell_attach", { shellId, onData: await channel(onData) });
  },
  shellWrite: (shellId: string, data: string) => invoke<void>("shell_write", { shellId, data }),
  /** Pasta atual do terminal, se o shell a anuncia; senão null. */
  shellCwd: (shellId: string) => invoke<string | null>("shell_cwd", { shellId }),
  shellResize: (shellId: string, cols: number, rows: number) => invoke<void>("shell_resize", { shellId, cols, rows }),
  shellClose: (shellId: string) => invoke<void>("shell_close", { shellId }),

  popoutOpen: (shellId: string, title: string, x?: number, y?: number) => invoke<void>("popout_open", { shellId, title, x, y }),
  popoutClose: (shellId: string) => invoke<void>("popout_close", { shellId }),

  sftpHome: (connId: string) => invoke<string>("sftp_home", { connId }),
  sftpList: (connId: string, path: string) => invoke<SftpEntry[]>("sftp_list", { connId, path }),
  sftpMkdir: (connId: string, path: string) => invoke<void>("sftp_mkdir", { connId, path }),
  sftpCreateFile: (connId: string, path: string) => invoke<void>("sftp_create_file", { connId, path }),
  sftpRename: (connId: string, from: string, to: string) => invoke<void>("sftp_rename", { connId, from, to }),
  sftpRemove: (connId: string, paths: string[]) => invoke<void>("sftp_remove", { connId, paths }),
  sftpReadText: (connId: string, path: string) => invoke<string>("sftp_read_text", { connId, path }),
  sftpWriteText: (connId: string, path: string, content: string) => invoke<void>("sftp_write_text", { connId, path, content }),
  sftpUpload: (connId: string, localPaths: string[], remoteDir: string, transferId: string) =>
    invoke<number>("sftp_upload", { connId, localPaths, remoteDir, transferId }),
  sftpDownload: (connId: string, remotePaths: string[], localDir: string, transferId: string) =>
    invoke<number>("sftp_download", { connId, remotePaths, localDir, transferId }),
  transferCancel: (transferId: string) => invoke<void>("transfer_cancel", { transferId }),

  flowRun: (flowId: string) => invoke<boolean>("flow_run", { flowId }),
  flowCancel: (flowId: string) => invoke<boolean>("flow_cancel", { flowId }),
  flowRunning: () => invoke<string[]>("flow_running"),
};

export type { FlowEvent };

/** Diálogos nativos de arquivo (só no Tauri). */
export async function pickFiles(opts: { multiple?: boolean; directory?: boolean; title?: string } = {}): Promise<string[]> {
  if (!isTauri) return [];
  const d = await import("@tauri-apps/plugin-dialog");
  const r = await d.open({ multiple: opts.multiple ?? false, directory: opts.directory ?? false, title: opts.title });
  if (!r) return [];
  return Array.isArray(r) ? r : [r];
}

export async function currentWindow() {
  if (!isTauri) return null;
  const w = await import("@tauri-apps/api/window");
  return w.getCurrentWindow();
}

export async function onFileDrop(cb: (paths: string[], pos: { x: number; y: number }) => void): Promise<() => void> {
  if (!isTauri) return () => {};
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  return getCurrentWebview().onDragDropEvent((e) => {
    if (e.payload.type === "drop") cb(e.payload.paths, e.payload.position);
  });
}
