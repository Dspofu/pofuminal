<script lang="ts">
  import terms from "../../TERMOS_DE_USO.md?raw";
  import Modal from "./Modal.svelte";
  import { invoke, isTauri } from "./api";
  import { TERMS_VERSION } from "./defaults";
  import { cfg, saveNow } from "./state.svelte";

  let { required = false, onclose }: { required?: boolean; onclose: () => void } = $props();
  let agreed = $state(false);

  // Markdown mínimo para um texto nosso e conhecido: títulos, listas, negrito, código e links.
  function render(md: string) {
    const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
    const inline = (s: string) =>
      esc(s)
        .replace(/\*\*(.+?)\*\*/g, "<b>$1</b>")
        .replace(/\*(.+?)\*/g, "<i>$1</i>")
        .replace(/`(.+?)`/g, "<code>$1</code>")
        .replace(/(https:\/\/[^\s<]+[^\s<.,)])/g, '<span class="url">$1</span>');
    const out: string[] = [];
    let list = false;
    for (const line of md.split(/\r?\n/)) {
      const t = line.trim();
      if (t.startsWith("- ")) {
        if (!list) out.push("<ul>");
        list = true;
        out.push(`<li>${inline(t.slice(2))}</li>`);
        continue;
      }
      if (list) {
        out.push("</ul>");
        list = false;
      }
      if (!t) continue;
      if (t.startsWith("# ")) continue; // o título vai no cabeçalho do diálogo
      if (t.startsWith("## ")) out.push(`<h3>${inline(t.slice(3))}</h3>`);
      else out.push(`<p>${inline(t)}</p>`);
    }
    if (list) out.push("</ul>");
    return out.join("");
  }

  async function accept() {
    cfg.terms = { version: TERMS_VERSION, acceptedAt: new Date().toISOString() };
    await saveNow();
    onclose();
  }

  async function quit() {
    if (isTauri) await invoke("app_exit");
    else onclose();
  }
</script>

<Modal title="Termos de uso" width={720} closable={!required} {onclose}>
  <div class="terms">{@html render(terms)}</div>
  {#snippet footer()}
    {#if required}
      <label class="check agree"><input type="checkbox" bind:checked={agreed} /> Li e aceito os termos de uso</label>
      <button class="btn" onclick={quit}>Sair</button>
      <button class="btn primary" disabled={!agreed} onclick={accept}>Aceitar e continuar</button>
    {:else}
      <span class="muted acc">{cfg.terms ? `Aceitos em ${new Date(cfg.terms.acceptedAt).toLocaleDateString("pt-BR")} (versão ${cfg.terms.version})` : ""}</span>
      <button class="btn primary" onclick={onclose}>Fechar</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .terms { max-height: min(60vh, 560px); overflow-y: auto; padding-right: 8px; line-height: 1.65; color: var(--muted); user-select: text; }
  .terms :global(h3) { margin: 18px 0 6px; font-size: 14px; color: var(--text); }
  .terms :global(p) { margin: 0 0 10px; }
  .terms :global(ul) { margin: 0 0 10px; padding-left: 20px; }
  .terms :global(li) { margin-bottom: 6px; }
  .terms :global(b) { color: var(--text); }
  .terms :global(code) { font-family: "Cascadia Mono", Consolas, monospace; font-size: 12px; color: var(--accent-2); }
  .terms :global(.url) { color: var(--accent-2); }
  .agree, .acc { margin-right: auto; }
</style>
