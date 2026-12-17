// Diálogos, avisos e menus de contexto compartilhados pela interface.

export interface Field {
  key: string;
  label: string;
  type?: "text" | "password" | "checkbox" | "textarea" | "number" | "color";
  value?: string | number | boolean;
  /** Cores oferecidas no campo do tipo "color". */
  options?: string[];
  placeholder?: string;
  hint?: string;
}

export interface DialogReq {
  kind: "confirm" | "prompt";
  title: string;
  message?: string;
  detail?: string;
  danger?: boolean;
  okText?: string;
  cancelText?: string;
  fields?: Field[];
  resolve: (v: unknown) => void;
}

const queue: DialogReq[] = [];
export const dialog = $state<{ current: DialogReq | null }>({ current: null });

function show(req: DialogReq) {
  if (dialog.current) queue.push(req);
  else dialog.current = req;
}

export function closeDialog(value: unknown) {
  const cur = dialog.current;
  dialog.current = queue.shift() ?? null;
  cur?.resolve(value);
}

export function confirmDialog(o: Omit<DialogReq, "kind" | "resolve">): Promise<boolean> {
  return new Promise((resolve) => show({ ...o, kind: "confirm", resolve: (v) => resolve(v === true) }));
}

export function promptDialog(o: Omit<DialogReq, "kind" | "resolve">): Promise<Record<string, any> | null> {
  return new Promise((resolve) => show({ ...o, kind: "prompt", resolve: (v) => resolve((v as Record<string, any>) ?? null) }));
}

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "ok" | "error";
}
export const toasts = $state<Toast[]>([]);
let toastId = 1;

export function toast(text: string, kind: Toast["kind"] = "info", ms = 4000) {
  const id = toastId++;
  toasts.push({ id, text, kind });
  setTimeout(() => {
    const i = toasts.findIndex((t) => t.id === id);
    if (i >= 0) toasts.splice(i, 1);
  }, ms);
}

export interface MenuItem {
  label?: string;
  icon?: string;
  danger?: boolean;
  disabled?: boolean;
  separator?: boolean;
  hint?: string;
  /** Mostra uma bolinha desta cor ao lado do ícone (ex.: a cor do grupo). */
  color?: string;
  run?: () => void;
}
export const menu = $state<{ open: boolean; x: number; y: number; items: MenuItem[] }>({ open: false, x: 0, y: 0, items: [] });

export function openMenu(e: MouseEvent, items: MenuItem[]) {
  e.preventDefault();
  e.stopPropagation();
  menu.items = items;
  menu.x = e.clientX;
  menu.y = e.clientY;
  menu.open = true;
}

export class Cancelled extends Error {
  constructor() {
    super("cancelado");
  }
}
