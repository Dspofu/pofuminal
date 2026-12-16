import { isTauri } from "./api";

export async function copyText(text: string) {
  if (isTauri) {
    const c = await import("@tauri-apps/plugin-clipboard-manager");
    await c.writeText(text);
  } else {
    await navigator.clipboard.writeText(text);
  }
}

export async function readText(): Promise<string> {
  try {
    if (isTauri) {
      const c = await import("@tauri-apps/plugin-clipboard-manager");
      return (await c.readText()) ?? "";
    }
    return await navigator.clipboard.readText();
  } catch {
    return "";
  }
}
