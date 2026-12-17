// Backend simulado para desenvolver a interface no navegador (npm run dev).
// Não é usado no aplicativo de verdade.

import type { SftpEntry } from "./types";

type Cb = (p: unknown) => void;
const listeners = new Map<string, Set<Cb>>();
function emit(event: string, payload: unknown) {
  listeners.get(event)?.forEach((cb) => cb(payload));
}

export async function listen<T>(event: string, cb: (p: T) => void) {
  const set = listeners.get(event) ?? new Set();
  set.add(cb as Cb);
  listeners.set(event, set);
  return () => set.delete(cb as Cb);
}

interface MockChannel { onData: (b: Uint8Array) => void }
export function channel(onData: (b: Uint8Array) => void): MockChannel {
  return { onData };
}

const enc = new TextEncoder();
let next = 1;
const conns = new Map<string, { host: string; user: string }>();
const shells = new Map<string, { conn: string; sink: MockChannel; history: string; line: string; cwd: string }>();

const FS: Record<string, SftpEntry[]> = {};
function dirOf(path: string, names: [string, "dir" | "file", number][]) {
  FS[path] = names.map(([n, k, s]) => ({
    name: n,
    path: (path === "/" ? "" : path) + "/" + n,
    kind: k,
    size: s,
    mtime: Math.floor(Date.now() / 1000) - s * 7,
    mode: k === "dir" ? 0o755 : 0o644,
    perms: k === "dir" ? "drwxr-xr-x" : "-rw-r--r--",
    owner: "pofu",
  }));
}
dirOf("/home/pofu", [["projetos", "dir", 4096], ["backups", "dir", 4096], [".bashrc", "file", 3771], ["notas.txt", "file", 812], ["deploy.sh", "file", 1290]]);
dirOf("/home/pofu/projetos", [["site", "dir", 4096], ["api", "dir", 4096], ["README.md", "file", 2240]]);
dirOf("/home/pofu/backups", [["db-2026-12-01.sql.gz", "file", 48213114], ["db-2026-12-08.sql.gz", "file", 49100221]]);
dirOf("/home/pofu/projetos/site", [["index.html", "file", 5120]]);
dirOf("/home/pofu/projetos/api", [["main.py", "file", 3400]]);
const FILES: Record<string, string> = {
  "/home/pofu/notas.txt": "Lembretes do servidor\n- renovar certificado em janeiro\n- trocar disco do backup\n",
  "/home/pofu/deploy.sh": "#!/bin/sh\nset -e\ncd ~/projetos/site\ngit pull\nsudo systemctl restart nginx\n",
};

const FAKE: Record<string, string> = {
  ls: "backups  deploy.sh  notas.txt  projetos",
  uname: "Linux",
  "uname -a": "Linux servidor-01 6.8.0-49-generic #49-Ubuntu SMP x86_64 GNU/Linux",
  whoami: "pofu",
  uptime: " 14:02:11 up 12 days,  3:41,  1 user,  load average: 0.08, 0.11, 0.09",
  "free -h": "               total        used        free      shared  buff/cache   available\nMem:           7.6Gi       2.1Gi       3.2Gi        12Mi       2.6Gi       5.5Gi\nSwap:          2.0Gi          0B       2.0Gi",
  "df -h": "Filesystem      Size  Used Avail Use% Mounted on\n/dev/sda2        98G   41G   52G  45% /\n/dev/sdb1       916G  402G  468G  47% /mnt/backup",
};

function prompt(s: { cwd: string }, user: string, host: string) {
  return `\x1b[1;32m${user}@${host}\x1b[0m:\x1b[1;34m${s.cwd.replace("/home/pofu", "~")}\x1b[0m$ `;
}

function out(id: string, text: string) {
  const s = shells.get(id);
  if (!s) return;
  s.history += text;
  s.sink.onData(enc.encode(text));
}

const known = new Set<string>(JSON.parse(localStorage.getItem("mock-known") ?? "[]"));

export async function invoke<T>(cmd: string, a: Record<string, any> = {}): Promise<T> {
  const r = await handle(cmd, a);
  return r as T;
}

async function handle(cmd: string, a: Record<string, any>): Promise<unknown> {
  switch (cmd) {
    case "config_load":
      return JSON.parse(localStorage.getItem("mock-config") ?? "null");
    case "config_save":
      localStorage.setItem("mock-config", JSON.stringify(a.value));
      return;
    case "data_dir":
      return "C:\\Users\\voce\\AppData\\Roaming\\io.github.dspofu.pofuminal";
    case "secret_set":
    case "secret_delete":
      return;
    case "secret_exists":
      return false;
    case "hostkey_forget":
      return 1;
    case "ssh_connect": {
      const p = a.args;
      await new Promise((r) => setTimeout(r, 450));
      if (String(p.host).includes("falha")) throw `Falha ao conectar em ${p.host}:${p.port}: Connection refused`;
      const key = `${p.host}:${p.port}`;
      if (!known.has(key)) {
        if (p.acceptFingerprint) {
          known.add(key);
          localStorage.setItem("mock-known", JSON.stringify([...known]));
        } else throw "HOSTKEY_UNKNOWN|ssh-ed25519|SHA256:q3Fz9Tq0mXcX0d8Yb1e7c2rN4hW6kLpA8sVuJ5yG2oE";
      }
      if (p.auth === "password" && !p.password) throw "NEED_PASSWORD";
      const id = "c" + next++;
      conns.set(id, { host: p.host, user: p.username || "pofu" });
      return id;
    }
    case "ssh_disconnect":
      conns.delete(a.connId);
      return;
    case "ssh_exec":
      return { code: 0, stdout: FAKE[a.command] ?? "", stderr: "" };
    case "shell_open": {
      const c = conns.get(a.connId);
      if (!c) throw "Conexão encerrada";
      const id = "s" + next++;
      shells.set(id, { conn: a.connId, sink: a.onData, history: "", line: "", cwd: "/home/pofu" });
      const s = shells.get(id)!;
      setTimeout(() => {
        out(id, `Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-49-generic x86_64)\r\n\r\n * Backend simulado: rode o app com "npm run app" para SSH de verdade.\r\n\r\nLast login: Tue Dec 15 22:14:03 2026 from 192.168.0.12\r\n`);
        out(id, prompt(s, c.user, c.host));
      }, 120);
      return id;
    }
    case "shell_attach": {
      const s = shells.get(a.shellId);
      if (!s) throw "Terminal encerrado";
      s.sink = a.onData;
      if (s.history) s.sink.onData(enc.encode(s.history));
      return true;
    }
    case "shell_cwd":
      return shells.get(a.shellId)?.cwd ?? null;
    case "shell_write": {
      const s = shells.get(a.shellId);
      if (!s) throw "Terminal encerrado";
      const c = conns.get(s.conn)!;
      for (const ch of a.data as string) {
        if (ch === "\r") {
          const line = s.line.trim();
          s.line = "";
          out(a.shellId, "\r\n");
          if (line === "exit") {
            shells.delete(a.shellId);
            emit("shell-exit", { shellId: a.shellId, connId: s.conn, code: 0 });
            return;
          }
          if (line.startsWith("cd ")) s.cwd = line.slice(3).replace("~", "/home/pofu").replace(/'/g, "");
          else if (line) out(a.shellId, (FAKE[line] ?? `${line.split(" ")[0]}: comando simulado`).replace(/\n/g, "\r\n") + "\r\n");
          out(a.shellId, prompt(s, c.user, c.host));
        } else if (ch === "\x7f") {
          if (s.line) {
            s.line = s.line.slice(0, -1);
            out(a.shellId, "\b \b");
          }
        } else if (ch >= " ") {
          s.line += ch;
          out(a.shellId, ch);
        }
      }
      return;
    }
    case "shell_resize":
      return;
    case "shell_close":
      shells.delete(a.shellId);
      return;
    case "popout_open":
      window.open(`${location.pathname}?popout=${a.shellId}`, "_blank", "width=900,height=560");
      return;
    case "popout_close":
      emit("popout-closed", a.shellId);
      return;
    case "sftp_home":
      return "/home/pofu";
    case "sftp_list":
      await new Promise((r) => setTimeout(r, 150));
      if (!FS[a.path]) throw `Não foi possível abrir ${a.path}: No such file`;
      return FS[a.path];
    case "sftp_read_text":
      return FILES[a.path] ?? "";
    case "sftp_write_text":
      FILES[a.path] = a.content;
      return;
    case "sftp_mkdir":
    case "sftp_create_file": {
      const dir = a.path.slice(0, a.path.lastIndexOf("/")) || "/";
      const name = a.path.slice(a.path.lastIndexOf("/") + 1);
      const isDir = cmd === "sftp_mkdir";
      FS[dir]?.push({ name, path: a.path, kind: isDir ? "dir" : "file", size: 0, mtime: Date.now() / 1000, mode: 0o755, perms: isDir ? "drwxr-xr-x" : "-rw-r--r--", owner: "pofu" });
      if (isDir) FS[a.path] = [];
      return;
    }
    case "sftp_rename":
    case "sftp_remove":
      for (const k of Object.keys(FS)) FS[k] = FS[k].filter((e) => e.path !== a.from && !(a.paths ?? []).includes(e.path));
      return;
    case "sftp_upload":
    case "sftp_download": {
      for (let i = 1; i <= 10; i++) {
        await new Promise((r) => setTimeout(r, 120));
        emit("transfer", { id: a.transferId, file: "arquivo.bin", done: i * 1e6, total: 1e7 });
      }
      return 1e7;
    }
    case "transfer_cancel":
      return;
    case "flow_running":
      return [];
    case "flow_cancel":
      return true;
    case "flow_run": {
      const runId = a.flowId + "-" + Date.now();
      const ev = (kind: string, step: number | null, message: string, ok = true) =>
        emit("flow-event", { flowId: a.flowId, runId, hostId: "demo", hostName: "servidor-01", step, kind, message, ok, ts: Date.now() });
      ev("run-start", null, "Execução manual — 1 dispositivo(s)");
      setTimeout(() => ev("host-start", null, "Conectando em pofu@servidor-01:22"), 300);
      setTimeout(() => ev("step-start", 0, ""), 700);
      setTimeout(() => ev("step-ok", 0, "Lendo listas de pacotes... Pronto"), 1600);
      setTimeout(() => ev("host-done", null, "Concluído"), 1900);
      setTimeout(() => ev("run-done", null, "Fluxo concluído"), 2000);
      return true;
    }
  }
  throw `Comando simulado desconhecido: ${cmd}`;
}
