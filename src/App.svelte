<script lang="ts">
  import { onMount } from "svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import Workspace from "./lib/Workspace.svelte";
  import ActionsPanel from "./lib/ActionsPanel.svelte";
  import FlowsView from "./lib/FlowsView.svelte";
  import SettingsView from "./lib/SettingsView.svelte";
  import HostDialog from "./lib/HostDialog.svelte";
  import ActionDialog from "./lib/ActionDialog.svelte";
  import TermsDialog from "./lib/TermsDialog.svelte";
  import Overlays from "./lib/Overlays.svelte";
  import Icon from "./lib/Icon.svelte";
  import logo from "./assets/logo.png";
  import { TERMS_VERSION, newHost } from "./lib/defaults";
  import { wireFlowEvents } from "./lib/flowstate.svelte";
  import { activate, applyTheme, cfg, closeTab, duplicateTab, loadConfig, tabs, ui, wireBackendEvents } from "./lib/state.svelte";

  let showTerms = $state(false);
  const mustAccept = $derived(ui.loaded && cfg.terms?.version !== TERMS_VERSION);

  // Qualquer troca de tema (barra lateral, configurações) passa por aqui.
  $effect(() => {
    void cfg.settings.theme;
    void cfg.settings.mica;
    if (ui.loaded) void applyTheme();
  });

  onMount(() => {
    void (async () => {
      await loadConfig();
      await applyTheme();
      await wireBackendEvents();
      await wireFlowEvents();
    })();
    const mq = matchMedia("(prefers-color-scheme: dark)");
    const onScheme = () => cfg.settings.theme === "system" && applyTheme();
    mq.addEventListener("change", onScheme);
    return () => mq.removeEventListener("change", onScheme);
  });

  function keys(e: KeyboardEvent) {
    if (!e.ctrlKey) return;
    // Ctrl+Tab / Ctrl+Shift+Tab trocam de aba; Ctrl+Shift+W fecha; Ctrl+Shift+D duplica.
    if (e.key === "Tab" && tabs.length) {
      e.preventDefault();
      const i = tabs.findIndex((t) => t.id === ui.activeTab);
      const n = (i + (e.shiftKey ? -1 : 1) + tabs.length) % tabs.length;
      activate(tabs[n]);
      ui.view = "sessions";
    } else if (e.shiftKey && e.key.toLowerCase() === "w") {
      const t = tabs.find((x) => x.id === ui.activeTab);
      if (t) {
        e.preventDefault();
        void closeTab(t);
      }
    } else if (e.shiftKey && e.key.toLowerCase() === "d") {
      const t = tabs.find((x) => x.id === ui.activeTab);
      if (t?.kind === "terminal") {
        e.preventDefault();
        void duplicateTab(t);
      }
    } else if (e.shiftKey && e.key.toLowerCase() === "n") {
      e.preventDefault();
      ui.editingHost = newHost();
    }
  }
</script>

<svelte:window onkeydown={keys} />

{#if ui.loaded}
  <div class="app">
    <Sidebar />
    <main>
      {#if ui.view === "sessions"}
        {#if tabs.length}
          <Workspace />
        {:else}
          <div class="welcome">
            <div class="kicker"><img src={logo} alt="" width="40" height="40" /> Pofuminal</div>
            <h1>Seus dispositivos,<br /><span>num só lugar.</span></h1>
            <p>Abra terminais SSH lado a lado, mande o mesmo comando para vários dispositivos, use ações prontas e mexa nos arquivos como no Explorer.</p>
            <div class="cards">
              <button class="card" onclick={() => (ui.editingHost = newHost())}>
                <Icon name="plus" size={18} />
                <b>Cadastrar dispositivo</b>
                <span>Endereço, usuário e senha ou chave.</span>
              </button>
              <button class="card" onclick={() => document.querySelector<HTMLInputElement>('input[aria-label="Conexão rápida"]')?.focus()}>
                <Icon name="zap" size={18} />
                <b>Conexão rápida</b>
                <span>Digite usuario@host na barra lateral.</span>
              </button>
              <button class="card" onclick={() => (ui.view = "flows")}>
                <Icon name="workflow" size={18} />
                <b>Automatizar</b>
                <span>Monte fluxos que rodam sozinhos no horário.</span>
              </button>
            </div>
            {#if cfg.hosts.length}
              <p class="tip">Dica: dois cliques num dispositivo da lista abrem o terminal. Arraste uma aba para fora da janela para destacá-la.</p>
            {/if}
          </div>
        {/if}
      {:else if ui.view === "flows"}
        <FlowsView />
      {:else}
        <SettingsView onterms={() => (showTerms = true)} />
      {/if}
    </main>
    {#if ui.view === "sessions" && cfg.settings.showActions && tabs.length}
      <ActionsPanel />
    {/if}
  </div>
{/if}

{#if ui.editingHost}<HostDialog host={ui.editingHost} />{/if}
{#if ui.editingAction}<ActionDialog action={ui.editingAction} />{/if}
{#if mustAccept}
  <TermsDialog required onclose={() => {}} />
{:else if showTerms}
  <TermsDialog onclose={() => (showTerms = false)} />
{/if}
<Overlays />

<style>
  .app { display: flex; height: 100%; min-height: 0; }
  main { flex: 1; min-width: 0; min-height: 0; background: var(--bg); }

  .welcome { max-width: 760px; margin: 0 auto; padding: clamp(40px, 12vh, 120px) 32px 40px; }
  .kicker { display: flex; align-items: center; gap: 12px; margin-bottom: 22px; color: var(--accent-2); font-size: 12px; letter-spacing: 1.4px; text-transform: uppercase; }
  .kicker img { border-radius: 11px; }
  h1 { margin: 0 0 16px; font-size: clamp(28px, 3.4vw, 42px); line-height: 1.12; letter-spacing: -1.4px; font-weight: 600; }
  h1 span { color: var(--accent-2); }
  p { margin: 0 0 28px; max-width: 540px; color: var(--muted); font-size: 14px; line-height: 1.75; }
  .cards { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .card {
    display: grid;
    gap: 6px;
    justify-items: start;
    padding: 18px 16px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
    color: var(--accent-2);
    cursor: pointer;
    text-align: left;
    transition: background 0.15s, border-color 0.15s;
  }
  .card:hover { background: var(--accent-soft); border-color: var(--accent-line); }
  .card b { margin-top: 8px; color: var(--text); font-weight: 500; font-size: 13px; }
  .card span { color: var(--muted-2); font-size: 12px; line-height: 1.55; }
  .tip { margin-top: 24px; font-size: 12px; color: var(--muted-2); }
</style>
