<script lang="ts">
  import Icon from "./Icon.svelte";
  import { api } from "./api";
  import { APP_VERSION, REPO_URL } from "./defaults";
  import { cfg, saveSoon } from "./state.svelte";
  import { copyText } from "./clipboard";
  import { toast } from "./ui.svelte";

  let { onterms }: { onterms: () => void } = $props();
  let dataDir = $state("");
  api.dataDir().then((d) => (dataDir = d)).catch(() => {});

  const s = cfg.settings;

  $effect(() => {
    JSON.stringify(cfg.settings);
    saveSoon();
  });

  const FONTS = [
    ['"Cascadia Mono", "Cascadia Code", Consolas, monospace', "Cascadia Mono"],
    ['"JetBrains Mono", "Cascadia Mono", Consolas, monospace', "JetBrains Mono"],
    ['"Fira Code", "Cascadia Mono", Consolas, monospace', "Fira Code"],
    ['Consolas, "Cascadia Mono", monospace', "Consolas"],
  ];
</script>

<div class="settings">
  <div class="inner">
    <h1>Configurações</h1>

    <section>
      <h2>Aparência</h2>
      <div class="row">
        <div><b>Tema</b><small>O escuro é o padrão. “Sistema” acompanha o Windows.</small></div>
        <div class="segmented">
          <button class:on={s.theme === "dark"} onclick={() => (s.theme = "dark")}><Icon name="moon" size={14} /> Escuro</button>
          <button class:on={s.theme === "light"} onclick={() => (s.theme = "light")}><Icon name="sun" size={14} /> Claro</button>
          <button class:on={s.theme === "system"} onclick={() => (s.theme = "system")}><Icon name="monitor" size={14} /> Sistema</button>
        </div>
      </div>
      <div class="row">
        <div><b>Transparência</b><small>Efeito Mica do Windows 11 na barra lateral e nos painéis. O terminal continua opaco.</small></div>
        <span class="switch"><input type="checkbox" bind:checked={s.mica} aria-label="Transparência" /><span></span></span>
      </div>
    </section>

    <section>
      <h2>Terminal</h2>
      <div class="row">
        <div><b>Fonte</b><small>Precisa estar instalada no Windows. Cascadia Mono já vem no Windows 11.</small></div>
        <select class="select w" bind:value={s.fontFamily}>
          {#each FONTS as [v, l] (v)}<option value={v}>{l}</option>{/each}
        </select>
      </div>
      <div class="row">
        <div><b>Tamanho da fonte</b></div>
        <div class="num"><input type="range" min="10" max="24" bind:value={s.fontSize} /><span class="mono">{s.fontSize}px</span></div>
      </div>
      <div class="row">
        <div><b>Altura da linha</b></div>
        <div class="num"><input type="range" min="1" max="1.6" step="0.05" bind:value={s.lineHeight} /><span class="mono">{s.lineHeight.toFixed(2)}</span></div>
      </div>
      <div class="row">
        <div><b>Cursor</b></div>
        <div class="segmented">
          <button class:on={s.cursorStyle === "block"} onclick={() => (s.cursorStyle = "block")}>Bloco</button>
          <button class:on={s.cursorStyle === "bar"} onclick={() => (s.cursorStyle = "bar")}>Barra</button>
          <button class:on={s.cursorStyle === "underline"} onclick={() => (s.cursorStyle = "underline")}>Sublinhado</button>
        </div>
      </div>
      <div class="row">
        <div><b>Cursor piscando</b></div>
        <span class="switch"><input type="checkbox" bind:checked={s.cursorBlink} aria-label="Cursor piscando" /><span></span></span>
      </div>
      <div class="row">
        <div><b>Histórico (linhas)</b><small>Quantas linhas ficam guardadas para rolar para cima.</small></div>
        <input class="input mono w-s" type="number" min="500" max="100000" step="500" bind:value={s.scrollback} />
      </div>
      <div class="row">
        <div><b>Copiar ao selecionar</b><small>Texto selecionado vai direto para a área de transferência.</small></div>
        <span class="switch"><input type="checkbox" bind:checked={s.copyOnSelect} aria-label="Copiar ao selecionar" /><span></span></span>
      </div>
      <div class="row">
        <div><b>Botão direito cola</b><small>Como no PuTTY: com texto selecionado copia, sem seleção cola.</small></div>
        <span class="switch"><input type="checkbox" bind:checked={s.rightClickPaste} aria-label="Botão direito cola" /><span></span></span>
      </div>
    </section>

    <section>
      <h2>Comportamento</h2>
      <div class="row">
        <div><b>Manter na bandeja ao fechar</b><small>A janela some, mas o Pofuminal continua rodando para os fluxos agendados. Sair pelo ícone da bandeja.</small></div>
        <span class="switch"><input type="checkbox" bind:checked={s.keepInTray} aria-label="Manter na bandeja" /><span></span></span>
      </div>
      <div class="row">
        <div><b>Confirmar ao fechar terminal conectado</b></div>
        <span class="switch"><input type="checkbox" bind:checked={s.confirmClose} aria-label="Confirmar ao fechar" /><span></span></span>
      </div>
    </section>

    <section>
      <h2>Dados e segurança</h2>
      <div class="row">
        <div>
          <b>Pasta de dados</b>
          <small>Configuração (config.json) e chaves de servidores confirmadas (known_hosts). Senhas ficam no Gerenciador de Credenciais do Windows.</small>
          <code class="mono">{dataDir}</code>
        </div>
        <button class="btn sm" onclick={() => copyText(dataDir).then(() => toast("Caminho copiado", "ok", 2000))}><Icon name="copy" size={13} /> Copiar</button>
      </div>
    </section>

    <section>
      <h2>Sobre</h2>
      <div class="about">
        <p><b>Pofuminal {APP_VERSION}</b> — software livre sob a licença GPL-3.0-or-later. Você pode usar, estudar, modificar e redistribuir; versões modificadas também precisam ser livres.</p>
        <p class="muted">Código-fonte: <span class="mono">{REPO_URL}</span></p>
        <div class="btns">
          <button class="btn" onclick={onterms}><Icon name="file-text" size={14} /> Termos de uso</button>
          <button class="btn" onclick={() => copyText(REPO_URL).then(() => toast("Endereço copiado", "ok", 2000))}><Icon name="github" size={14} /> Copiar link do GitHub</button>
        </div>
      </div>
    </section>
  </div>
</div>

<style>
  .settings { height: 100%; overflow-y: auto; background: var(--bg); }
  .inner { max-width: 760px; margin: 0 auto; padding: 32px 28px 60px; }
  h1 { margin: 0 0 22px; font-size: 22px; font-weight: 600; letter-spacing: -0.4px; }
  section { margin-bottom: 26px; border: 1px solid var(--border); border-radius: 12px; background: var(--surface); overflow: hidden; }
  h2 { margin: 0; padding: 12px 18px; font-size: 12px; font-weight: 600; color: var(--muted); border-bottom: 1px solid var(--border); background: var(--surface-2); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 13px 18px; border-bottom: 1px solid var(--border); }
  .row:last-child { border-bottom: 0; }
  .row > div:first-child { display: grid; gap: 3px; min-width: 0; }
  .row b { font-weight: 500; }
  .row small { color: var(--muted-2); font-size: 12px; line-height: 1.5; }
  .row code { font-size: 11px; color: var(--muted); word-break: break-all; user-select: text; }
  .w { width: 220px; }
  .w-s { width: 120px; }
  .num { display: flex; align-items: center; gap: 10px; }
  .num input { accent-color: var(--accent); width: 160px; }
  .num span { width: 44px; text-align: right; color: var(--muted); font-size: 12px; }
  .about { padding: 14px 18px 16px; }
  .about p { margin: 0 0 8px; line-height: 1.6; }
  .btns { display: flex; gap: 8px; margin-top: 12px; }
</style>
