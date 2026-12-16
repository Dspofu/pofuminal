<script lang="ts">
  // Janela separada com um terminal destacado da janela principal.
  import { onMount } from "svelte";
  import Icon from "./lib/Icon.svelte";
  import TerminalView from "./lib/TerminalView.svelte";
  import Overlays from "./lib/Overlays.svelte";
  import { api, currentWindow, listen } from "./lib/api";
  import { normalizeConfig } from "./lib/defaults";
  import { applyTheme, cfg } from "./lib/state.svelte";
  import type { Tab } from "./lib/types";

  let { shellId }: { shellId: string } = $props();

  let title = $state("Terminal");
  let ready = $state(false);
  let ended = $state(false);
  let tab = $state<Tab>({
    id: "popout",
    kind: "terminal",
    hostId: "",
    title: "",
    connId: "popout",
    shellId: "",
    status: "open",
    error: "",
    poppedOut: false,
    broadcast: false,
    cwd: "",
  });

  onMount(() => {
    tab.shellId = shellId;
    let off: (() => void) | undefined;
    (async () => {
      Object.assign(cfg, normalizeConfig(await api.configLoad().catch(() => null)));
      await applyTheme();
      const w = await currentWindow();
      if (w) title = (await w.title()).replace(/ — Pofuminal$/, "");
      off = await listen<{ shellId: string }>("shell-exit", (p) => {
        if (p.shellId === shellId) ended = true;
      });
      ready = true;
    })();
    // Tema e fonte mudam na janela principal: relê a configuração quando esta janela ganha foco.
    const refresh = async () => {
      Object.assign(cfg, normalizeConfig(await api.configLoad().catch(() => null)));
      await applyTheme();
    };
    window.addEventListener("focus", refresh);
    return () => {
      off?.();
      window.removeEventListener("focus", refresh);
    };
  });

  function dockBack() {
    void api.popoutClose(shellId);
  }
</script>

<div class="pop">
  <header>
    <Icon name="terminal" size={14} />
    <span class="t">{title}</span>
    {#if ended}<span class="ended">sessão encerrada</span>{/if}
    <span class="sp"></span>
    <button class="btn sm ghost" title="Devolver este terminal para a janela principal" onclick={dockBack}><Icon name="dock" size={14} /> Voltar para a janela principal</button>
  </header>
  <div class="body">
    {#if ready}<TerminalView {tab} standalone />{/if}
  </div>
</div>
<Overlays />

<style>
  .pop { display: flex; flex-direction: column; height: 100%; }
  header { display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 8px 0 14px; border-bottom: 1px solid var(--border); background: var(--head-glass); color: var(--muted); flex: none; }
  .t { color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ended { font-size: 11px; color: var(--warn); }
  .sp { flex: 1; }
  .body { position: relative; flex: 1; min-height: 0; background: var(--term-bg); }
</style>
