import type { Action, Config, Flow, FlowStep, Host, Settings, StepKind } from "./types";

export const TERMS_VERSION = "1.0";
export const APP_VERSION = "0.1.0";
export const REPO_URL = "https://github.com/Dspofu/pofuminal";

export function uid(prefix = ""): string {
  return prefix + Math.random().toString(36).slice(2, 8) + Date.now().toString(36).slice(-4);
}

export const HOST_COLORS = ["#a5d676", "#73a7e6", "#e6c160", "#e8736b", "#c592e0", "#6fc7c0", "#b3bca9"];

export function defaultSettings(): Settings {
  return {
    theme: "dark",
    mica: true,
    fontSize: 14,
    fontFamily: '"Cascadia Mono", "Cascadia Code", "JetBrains Mono", Consolas, monospace',
    lineHeight: 1.2,
    cursorStyle: "block",
    cursorBlink: true,
    scrollback: 5000,
    copyOnSelect: false,
    rightClickPaste: true,
    keepInTray: false,
    confirmClose: true,
    showActions: true,
    sidebarCollapsed: false,
  };
}

export function newHost(): Host {
  return {
    id: uid("h"),
    name: "",
    host: "",
    port: 22,
    username: "",
    auth: "auto",
    keyPath: "",
    savePassword: true,
    group: "",
    color: HOST_COLORS[0],
    startupCommand: "",
    notes: "",
  };
}

// Instala com o gerenciador de pacotes que existir no servidor.
const PM = (verb: "install" | "remove" | "search", arg: string) => {
  const m = {
    install: ["apt-get update && sudo apt-get install -y", "dnf install -y", "yum install -y", "pacman -S --noconfirm", "apk add", "zypper install -y"],
    remove: ["apt-get remove -y", "dnf remove -y", "yum remove -y", "pacman -R --noconfirm", "apk del", "zypper remove -y"],
    search: ["apt-cache search", "dnf search", "yum search", "pacman -Ss", "apk search", "zypper search"],
  }[verb];
  const bins = ["apt-get", "dnf", "yum", "pacman", "apk", "zypper"];
  const sudo = verb === "search" ? "" : "sudo ";
  const parts = bins.map((b, i) => `${i ? "elif" : "if"} command -v ${b} >/dev/null 2>&1; then ${sudo}${m[i]} ${arg};`);
  return `${parts.join(" ")} else echo "Gerenciador de pacotes não reconhecido"; fi`;
};

const UPDATE_ALL =
  'if command -v apt-get >/dev/null 2>&1; then sudo apt-get update && sudo apt-get upgrade -y; ' +
  "elif command -v dnf >/dev/null 2>&1; then sudo dnf upgrade -y; " +
  "elif command -v yum >/dev/null 2>&1; then sudo yum update -y; " +
  "elif command -v pacman >/dev/null 2>&1; then sudo pacman -Syu --noconfirm; " +
  "elif command -v apk >/dev/null 2>&1; then sudo apk update && sudo apk upgrade; " +
  "elif command -v zypper >/dev/null 2>&1; then sudo zypper update -y; " +
  'else echo "Gerenciador de pacotes não reconhecido"; fi';

type A = [group: string, name: string, command: string, opts?: Partial<Action>];

const DEFAULT_ACTIONS: A[] = [
  ["Energia", "Desligar", "sudo shutdown -h now", { confirm: true, danger: true, description: "Desliga o dispositivo imediatamente." }],
  ["Energia", "Reiniciar", "sudo reboot", { confirm: true, danger: true, description: "Reinicia o dispositivo." }],
  ["Energia", "Desligar em...", "sudo shutdown -h +{{minutos}}", { confirm: true, description: "Agenda o desligamento para daqui a alguns minutos." }],
  ["Energia", "Cancelar desligamento", "sudo shutdown -c", { description: "Cancela um desligamento agendado." }],

  ["Sistema", "Informações do sistema", "uname -a; cat /etc/os-release 2>/dev/null | head -n 4; uptime", { description: "Sistema operacional, kernel e tempo ligado." }],
  ["Sistema", "Uso de disco", "df -h -x tmpfs -x devtmpfs 2>/dev/null || df -h"],
  ["Sistema", "Memória", "free -h"],
  ["Sistema", "Processos (monitor)", "htop 2>/dev/null || top", { description: "Abre o monitor de processos. Saia com q." }],
  ["Sistema", "Processos que mais usam memória", "ps aux --sort=-%mem | head -n 15"],
  ["Sistema", "Usuários conectados", "who"],
  ["Sistema", "Últimos logs do sistema", "sudo journalctl -n 100 --no-pager"],

  ["Rede", "Endereços IP", "ip -br addr 2>/dev/null || ifconfig"],
  ["Rede", "Portas abertas", "sudo ss -tulpn 2>/dev/null || sudo netstat -tulpn"],
  ["Rede", "Testar internet", "ping -c 4 1.1.1.1"],
  ["Rede", "IP público", "curl -s https://ifconfig.me; echo"],
  ["Rede", "Rotas", "ip route 2>/dev/null || route -n"],

  ["Pacotes", "Atualizar o sistema", UPDATE_ALL, { confirm: true, description: "Atualiza a lista de pacotes e instala as atualizações." }],
  ["Pacotes", "Instalar pacote", PM("install", "{{pacote}}"), { confirm: true, description: "Detecta apt, dnf, yum, pacman, apk ou zypper." }],
  ["Pacotes", "Remover pacote", PM("remove", "{{pacote}}"), { confirm: true, danger: true }],
  ["Pacotes", "Procurar pacote", PM("search", "{{termo}}")],

  ["Serviços", "Serviços em execução", "systemctl list-units --type=service --state=running --no-pager"],
  ["Serviços", "Status de um serviço", "systemctl status {{servico}} --no-pager"],
  ["Serviços", "Reiniciar serviço", "sudo systemctl restart {{servico}} && systemctl status {{servico}} --no-pager", { confirm: true }],
  ["Serviços", "Logs de um serviço", "sudo journalctl -u {{servico}} -n 100 --no-pager"],

  ["Docker", "Containers", "docker ps -a"],
  ["Docker", "Uso dos containers", "docker stats --no-stream"],
  ["Docker", "Logs de container", "docker logs --tail 100 {{container}}"],
  ["Docker", "Reiniciar container", "docker restart {{container}}", { confirm: true }],
  ["Docker", "Limpar itens sem uso", "docker system prune -f", { confirm: true, danger: true, description: "Remove containers parados, redes e imagens sem uso." }],

  ["Arquivos", "Tamanho das pastas aqui", "du -sh -- * .[!.]* 2>/dev/null | sort -h"],
  ["Arquivos", "Procurar arquivo", "find / -iname '*{{nome}}*' 2>/dev/null | head -n 50"],
  ["Arquivos", "Maiores arquivos", "find / -xdev -type f -size +100M -exec ls -lh {} + 2>/dev/null | sort -k5 -h | tail -n 20"],
];

export function defaultActions(): Action[] {
  return DEFAULT_ACTIONS.map(([group, name, command, o], i) => ({
    id: "builtin-" + i,
    name,
    group,
    command,
    confirm: false,
    danger: false,
    description: "",
    ...o,
  }));
}

export function newStep(kind: StepKind): FlowStep {
  return {
    id: uid("st"),
    kind,
    command: "",
    localPath: "",
    remotePath: "",
    from: "",
    to: "",
    path: "",
    seconds: 30,
    time: "08:00",
    until: "18:00",
    message: "",
    continueOnError: false,
    timeoutSecs: 600,
    disabled: false,
  };
}

export function newFlow(): Flow {
  return {
    id: uid("f"),
    name: "Novo fluxo",
    description: "",
    enabled: false,
    hostIds: [],
    trigger: { kind: "manual", time: "03:00", days: [], everyMinutes: 60, at: "" },
    steps: [],
    sequential: false,
  };
}

function exampleFlows(): Flow[] {
  const upd = newFlow();
  upd.name = "Atualizar servidores de madrugada";
  upd.description = "Exemplo: toda segunda às 03:00 atualiza os pacotes e reinicia se o sistema pedir.";
  upd.trigger = { kind: "daily", time: "03:00", days: [1], everyMinutes: 60, at: "" };
  upd.steps = [
    { ...newStep("command"), command: UPDATE_ALL.replaceAll("sudo ", "sudo -n "), timeoutSecs: 1800 },
    { ...newStep("command"), command: "if [ -f /var/run/reboot-required ]; then sudo -n reboot; else echo 'Sem reinício pendente'; fi" },
  ];
  const prog = newFlow();
  prog.name = "Programa em horário comercial";
  prog.description = "Exemplo: todo dia útil às 08:00 liga um programa e o encerra às 18:00.";
  prog.trigger = { kind: "daily", time: "08:00", days: [1, 2, 3, 4, 5], everyMinutes: 60, at: "" };
  prog.steps = [
    { ...newStep("runUntil"), command: "python3 ~/app/servidor.py", until: "18:00" },
    { ...newStep("notify"), message: "Programa encerrado no fim do expediente" },
  ];
  return [upd, prog];
}

export function defaultConfig(): Config {
  return {
    version: 1,
    settings: defaultSettings(),
    hosts: [],
    actions: defaultActions(),
    flows: exampleFlows(),
  };
}

/** Completa um config antigo ou parcial com os valores padrão. */
export function normalizeConfig(raw: unknown): Config {
  const base = defaultConfig();
  if (!raw || typeof raw !== "object") return base;
  const c = raw as Partial<Config>;
  return {
    version: 1,
    settings: { ...base.settings, ...(c.settings ?? {}) },
    hosts: (c.hosts ?? []).map((h) => ({ ...newHost(), ...h })),
    actions: c.actions ?? base.actions,
    flows: (c.flows ?? base.flows).map((f) => ({
      ...newFlow(),
      ...f,
      trigger: { ...newFlow().trigger, ...(f.trigger ?? {}) },
      steps: (f.steps ?? []).map((s) => ({ ...newStep(s.kind), ...s })),
    })),
    terms: c.terms,
  };
}

export const STEP_INFO: Record<StepKind, { label: string; icon: string; hint: string }> = {
  command: { label: "Executar comando", icon: "terminal", hint: "Roda um comando e espera terminar." },
  upload: { label: "Enviar arquivo", icon: "upload", hint: "Copia um arquivo ou pasta deste computador para o dispositivo." },
  download: { label: "Baixar arquivo", icon: "download", hint: "Copia um arquivo ou pasta do dispositivo para este computador." },
  move: { label: "Mover / renomear", icon: "move", hint: "Move um arquivo ou pasta no dispositivo." },
  copy: { label: "Copiar no dispositivo", icon: "copy", hint: "Copia um arquivo ou pasta dentro do dispositivo." },
  mkdir: { label: "Criar pasta", icon: "folder-plus", hint: "Cria a pasta (e as intermediárias)." },
  delete: { label: "Excluir", icon: "trash", hint: "Exclui um arquivo ou pasta no dispositivo." },
  wait: { label: "Aguardar", icon: "hourglass", hint: "Espera alguns segundos." },
  waitUntil: { label: "Aguardar até horário", icon: "clock", hint: "Espera até a próxima vez que o relógio marcar esse horário." },
  startProgram: { label: "Iniciar programa", icon: "play", hint: "Liga um programa em segundo plano e segue o fluxo." },
  stopProgram: { label: "Encerrar programa", icon: "square", hint: "Encerra o último programa iniciado ou os que combinam com um nome." },
  runUntil: { label: "Rodar programa até", icon: "calendar", hint: "Liga um programa e o encerra no horário escolhido." },
  notify: { label: "Avisar", icon: "bell", hint: "Mostra um aviso no Pofuminal." },
};

export const WEEKDAYS = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];
