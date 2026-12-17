export type AuthKind = "auto" | "password" | "key";

export interface Host {
  id: string;
  name: string;
  host: string;
  port: number;
  username: string;
  auth: AuthKind;
  keyPath: string;
  /** Senha (ou senha da chave) guardada no cofre do sistema. */
  savePassword: boolean;
  group: string;
  color: string;
  /** Comando digitado no terminal logo após conectar (opcional). */
  startupCommand: string;
  notes: string;
}

export interface Action {
  id: string;
  name: string;
  group: string;
  /** Pode conter campos {{nome}} que são perguntados antes de rodar. */
  command: string;
  confirm: boolean;
  danger: boolean;
  description: string;
}

export type StepKind =
  | "command"
  | "upload"
  | "download"
  | "move"
  | "copy"
  | "mkdir"
  | "delete"
  | "wait"
  | "waitUntil"
  | "startProgram"
  | "stopProgram"
  | "runUntil"
  | "notify";

export interface FlowStep {
  id: string;
  kind: StepKind;
  command: string;
  localPath: string;
  remotePath: string;
  from: string;
  to: string;
  path: string;
  seconds: number;
  time: string;
  until: string;
  message: string;
  continueOnError: boolean;
  timeoutSecs: number;
  disabled: boolean;
}

export interface Trigger {
  kind: "manual" | "daily" | "interval" | "once";
  time: string;
  days: number[];
  everyMinutes: number;
  at: string;
}

export interface Flow {
  id: string;
  name: string;
  description: string;
  enabled: boolean;
  hostIds: string[];
  trigger: Trigger;
  steps: FlowStep[];
  sequential: boolean;
}

export interface Settings {
  theme: "dark" | "light" | "system";
  mica: boolean;
  fontSize: number;
  fontFamily: string;
  lineHeight: number;
  cursorStyle: "block" | "bar" | "underline";
  cursorBlink: boolean;
  scrollback: number;
  copyOnSelect: boolean;
  rightClickPaste: boolean;
  keepInTray: boolean;
  confirmClose: boolean;
  showActions: boolean;
  sidebarCollapsed: boolean;
}

export interface Config {
  version: 1;
  settings: Settings;
  hosts: Host[];
  actions: Action[];
  flows: Flow[];
  terms?: { version: string; acceptedAt: string };
}

export type TabKind = "terminal" | "files";
export type TabStatus = "connecting" | "open" | "closed" | "error";

export interface Tab {
  id: string;
  kind: TabKind;
  hostId: string;
  title: string;
  connId: string;
  shellId: string;
  status: TabStatus;
  error: string;
  poppedOut: boolean;
  /** Recebe o que for digitado em outro terminal quando a transmissão está ligada. */
  broadcast: boolean;
  /** Pasta atual (aba de arquivos). */
  cwd: string;
  /** Pasta em que o terminal deve começar (aba duplicada); usada uma vez ao abrir. */
  startDir?: string;
  /** Grupo de abas a que pertence, se algum. */
  groupId?: string;
}

/** Grupo de abas: as abas dele ficam juntas na barra, sob um rótulo colorido. */
export interface TabGroup {
  id: string;
  name: string;
  color: string;
  collapsed: boolean;
}

export interface SftpEntry {
  name: string;
  path: string;
  kind: "dir" | "file" | "link" | "linkdir";
  size: number;
  mtime: number | null;
  mode: number | null;
  perms: string;
  owner: string | null;
}

export interface FlowEvent {
  flowId: string;
  runId: string;
  hostId: string | null;
  hostName: string | null;
  step: number | null;
  kind: "run-start" | "host-start" | "step-start" | "step-ok" | "step-error" | "log" | "host-done" | "run-done" | "notify";
  message: string;
  ok: boolean;
  ts: number;
}

export interface ExecOutput {
  code: number | null;
  stdout: string;
  stderr: string;
}
