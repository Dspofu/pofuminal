<script lang="ts">
  import Icon from "./Icon.svelte";
  import { api, errText, pickFiles } from "./api";
  import { STEP_INFO, WEEKDAYS, newFlow, newStep, uid } from "./defaults";
  import { flowLog, lastRunStatus } from "./flowstate.svelte";
  import { cfg, saveNow, saveSoon, ui } from "./state.svelte";
  import { confirmDialog, openMenu, toast } from "./ui.svelte";
  import type { Flow, FlowStep, StepKind } from "./types";

  let selectedId = $state(cfg.flows[0]?.id ?? "");
  const flow = $derived(cfg.flows.find((f) => f.id === selectedId));
  const running = $derived(flow ? ui.runningFlows.includes(flow.id) : false);
  const status = $derived(flow ? lastRunStatus(flow.id) : { runId: "", steps: {} });
  const log = $derived(flow ? (flowLog[flow.id] ?? []).slice(-120).reverse() : []);
  const needsTray = $derived(cfg.flows.some((f) => f.enabled && f.trigger.kind !== "manual") && !cfg.settings.keepInTray);

  // Qualquer edição salva sozinha.
  $effect(() => {
    JSON.stringify(cfg.flows);
    saveSoon();
  });

  function create() {
    const f = newFlow();
    cfg.flows.push(f);
    selectedId = f.id;
  }

  async function remove(f: Flow) {
    if (!(await confirmDialog({ title: "Excluir fluxo", message: `Excluir "${f.name}"?`, okText: "Excluir", danger: true }))) return;
    if (running) await api.flowCancel(f.id);
    cfg.flows.splice(cfg.flows.indexOf(f), 1);
    selectedId = cfg.flows[0]?.id ?? "";
  }

  async function run(f: Flow) {
    if (!f.hostIds.length) return toast("Escolha pelo menos um dispositivo no bloco “Onde”.", "error");
    if (!f.steps.some((s) => !s.disabled)) return toast("Adicione pelo menos um passo.", "error");
    await saveNow();
    try {
      const started = await api.flowRun(f.id);
      if (!started) toast("Este fluxo já está rodando.", "info");
    } catch (e) {
      toast(errText(e), "error");
    }
  }

  function addStep(e: MouseEvent, f: Flow, at: number) {
    openMenu(
      e,
      (Object.keys(STEP_INFO) as StepKind[]).map((k) => ({
        label: STEP_INFO[k].label,
        icon: STEP_INFO[k].icon,
        run: () => f.steps.splice(at, 0, newStep(k)),
      })),
    );
  }

  function move(f: Flow, i: number, d: number) {
    const j = i + d;
    if (j < 0 || j >= f.steps.length) return;
    const [s] = f.steps.splice(i, 1);
    f.steps.splice(j, 0, s);
  }

  function toggleHost(f: Flow, id: string) {
    f.hostIds = f.hostIds.includes(id) ? f.hostIds.filter((x) => x !== id) : [...f.hostIds, id];
  }

  function toggleDay(f: Flow, d: number) {
    const days = f.trigger.days.includes(d) ? f.trigger.days.filter((x) => x !== d) : [...f.trigger.days, d].sort();
    f.trigger.days = days.length === 7 ? [] : days;
  }

  async function browse(s: FlowStep, dir: boolean) {
    const [p] = await pickFiles({ directory: dir, title: dir ? "Escolha a pasta" : "Escolha o arquivo" });
    if (p) s.localPath = p;
  }

  function summary(f: Flow) {
    const t = f.trigger;
    if (t.kind === "daily") return `${t.days.length ? t.days.map((d) => WEEKDAYS[d]).join(", ") : "Todo dia"} às ${t.time}`;
    if (t.kind === "interval") return `A cada ${t.everyMinutes} min`;
    if (t.kind === "once") return t.at ? `Em ${new Date(t.at).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" })}` : "Data única";
    return "Manual";
  }

  const fmtTime = (ts: number) => new Date(ts).toLocaleTimeString("pt-BR");
  const stepBadge = (i: number) => Object.entries(status.steps[i] ?? {});
</script>

<div class="flows">
  <aside class="list">
    <div class="list-head">
      <strong>Fluxos</strong>
      <button class="icon-btn sm" title="Novo fluxo" aria-label="Novo fluxo" onclick={create}><Icon name="plus" size={15} /></button>
    </div>
    <div class="items">
      {#each cfg.flows as f (f.id)}
        <button class="item" class:active={f.id === selectedId} onclick={() => (selectedId = f.id)}>
          <span class="dot {ui.runningFlows.includes(f.id) ? 'busy' : f.enabled && f.trigger.kind !== 'manual' ? 'ok' : 'off'}"></span>
          <span class="txt">
            <span class="fname">{f.name || "Sem nome"}</span>
            <span class="fsum">{summary(f)} · {f.hostIds.length} disp.</span>
          </span>
        </button>
      {:else}
        <div class="muted none">Nenhum fluxo ainda.</div>
      {/each}
    </div>
    <p class="help muted">
      Um fluxo é uma sequência de passos que o Pofuminal roda sozinho em um ou mais dispositivos — na hora que você mandar ou num horário agendado.
    </p>
  </aside>

  {#if flow}
    <section class="editor">
      <header class="top">
        <div class="titles">
          <input class="name" bind:value={flow.name} aria-label="Nome do fluxo" spellcheck="false" />
          <input class="desc" bind:value={flow.description} placeholder="Descrição (opcional)" aria-label="Descrição" />
        </div>
        <label class="sched" title="Liga ou desliga o agendamento">
          <span class="switch"><input type="checkbox" bind:checked={flow.enabled} disabled={flow.trigger.kind === "manual"} /><span></span></span>
          {flow.trigger.kind === "manual" ? "Só manual" : flow.enabled ? "Agendamento ligado" : "Agendamento desligado"}
        </label>
        {#if running}
          <button class="btn danger" onclick={() => api.flowCancel(flow.id)}><Icon name="square" size={14} /> Parar</button>
        {:else}
          <button class="btn primary" onclick={() => run(flow)}><Icon name="play" size={14} /> Rodar agora</button>
        {/if}
        <button class="icon-btn" title="Excluir fluxo" aria-label="Excluir fluxo" onclick={() => remove(flow)}><Icon name="trash" /></button>
      </header>

      {#if needsTray}
        <div class="notice">
          <Icon name="info" size={14} />
          <span>Fluxos agendados só rodam com o Pofuminal aberto. Deixe-o na bandeja ao fechar a janela para não perder horários.</span>
          <button class="btn sm soft" onclick={() => { cfg.settings.keepInTray = true; saveSoon(); }}>Manter na bandeja</button>
        </div>
      {/if}

      <div class="body">
        <div class="canvas">
          <div class="chain">
            <!-- Quando -->
            <div class="node trigger">
              <div class="nhead"><span class="nicon"><Icon name="clock" size={15} /></span><b>Quando</b></div>
              <div class="segmented">
                {#each [["manual", "Manual"], ["daily", "Dia e hora"], ["interval", "Intervalo"], ["once", "Data única"]] as [k, l] (k)}
                  <button class:on={flow.trigger.kind === k} onclick={() => { flow.trigger.kind = k as Flow["trigger"]["kind"]; if (k === "manual") flow.enabled = false; }}>{l}</button>
                {/each}
              </div>
              {#if flow.trigger.kind === "daily"}
                <div class="inline">
                  <label class="field small"><span>Horário</span><input class="input mono" type="time" bind:value={flow.trigger.time} /></label>
                  <div class="field">
                    <span>Dias</span>
                    <div class="days">
                      {#each WEEKDAYS as d, i (d)}
                        <button class="day" class:on={!flow.trigger.days.length || flow.trigger.days.includes(i)} onclick={() => toggleDay(flow, i)}>{d}</button>
                      {/each}
                    </div>
                  </div>
                </div>
              {:else if flow.trigger.kind === "interval"}
                <label class="field small"><span>A cada (minutos)</span><input class="input mono" type="number" min="1" bind:value={flow.trigger.everyMinutes} /></label>
              {:else if flow.trigger.kind === "once"}
                <label class="field small"><span>Data e hora</span><input class="input mono" type="datetime-local" bind:value={flow.trigger.at} /></label>
              {:else}
                <p class="hint">Roda só quando você clicar em “Rodar agora”.</p>
              {/if}
            </div>

            <div class="link"></div>

            <!-- Onde -->
            <div class="node where">
              <div class="nhead"><span class="nicon"><Icon name="server" size={15} /></span><b>Onde</b><span class="spacer"></span>
                <label class="check small-check"><input type="checkbox" bind:checked={flow.sequential} /> um de cada vez</label>
              </div>
              {#if cfg.hosts.length}
                <div class="chips">
                  {#each cfg.hosts as h (h.id)}
                    {@const on = flow.hostIds.includes(h.id)}
                    <button class="chip" class:on aria-pressed={on} onclick={() => toggleHost(flow, h.id)} title={h.savePassword || h.auth === "key" ? (on ? "Clique para tirar deste fluxo" : "Clique para incluir neste fluxo") : "Sem senha salva: o fluxo não vai conseguir entrar sozinho"}>
                      <Icon name={on ? "check" : "plus"} size={12} class="mark" /><span class="sw" style:background={h.color}></span>{h.name || h.host}
                      {#if flow.hostIds.includes(h.id) && !h.savePassword && h.auth !== "key"}<Icon name="alert" size={12} />{/if}
                    </button>
                  {/each}
                </div>
              {:else}
                <p class="hint">Cadastre um dispositivo na barra lateral primeiro.</p>
              {/if}
              <p class="hint">Conecta em cada dispositivo usando a senha ou chave salvas no cadastro.</p>
            </div>

            {#each flow.steps as s, i (s.id)}
              <div class="link"><button class="add" title="Inserir passo aqui" aria-label="Inserir passo" onclick={(e) => addStep(e, flow, i)}><Icon name="plus" size={12} /></button></div>
              <div class="node step" class:off={s.disabled}>
                <div class="nhead">
                  <span class="nicon"><Icon name={STEP_INFO[s.kind].icon} size={15} /></span>
                  <b>{i + 1}. {STEP_INFO[s.kind].label}</b>
                  <span class="spacer"></span>
                  {#each stepBadge(i) as [host, st] (host)}
                    <span class="badge {st}" title={host}>{#if st === "running"}<Icon name="loader" size={11} class="spin" />{:else if st === "ok"}<Icon name="check" size={11} />{:else}<Icon name="x" size={11} />{/if}{host}</span>
                  {/each}
                  <button class="icon-btn sm" title="Subir" aria-label="Subir" disabled={i === 0} onclick={() => move(flow, i, -1)}><Icon name="chevron-up" size={13} /></button>
                  <button class="icon-btn sm" title="Descer" aria-label="Descer" disabled={i === flow.steps.length - 1} onclick={() => move(flow, i, 1)}><Icon name="chevron-down" size={13} /></button>
                  <button class="icon-btn sm" title={s.disabled ? "Ativar" : "Pular este passo"} aria-label="Ativar ou pular" onclick={() => (s.disabled = !s.disabled)}><Icon name={s.disabled ? "eye-off" : "eye"} size={13} /></button>
                  <button class="icon-btn sm" title="Duplicar" aria-label="Duplicar" onclick={() => flow.steps.splice(i + 1, 0, { ...$state.snapshot(s), id: uid("st") })}><Icon name="copy" size={13} /></button>
                  <button class="icon-btn sm" title="Remover" aria-label="Remover" onclick={() => flow.steps.splice(i, 1)}><Icon name="trash" size={13} /></button>
                </div>

                <div class="fields">
                  {#if s.kind === "command" || s.kind === "startProgram" || s.kind === "runUntil"}
                    <label class="field"><span>{s.kind === "command" ? "Comando" : "Programa (comando que o inicia)"}</span>
                      <textarea class="textarea mono" rows="2" bind:value={s.command} spellcheck="false" placeholder={s.kind === "command" ? "sudo -n systemctl restart nginx" : "python3 ~/app/servidor.py"}></textarea></label>
                    {#if s.kind === "runUntil"}
                      <label class="field small"><span>Encerrar às</span><input class="input mono" type="time" bind:value={s.until} /></label>
                    {/if}
                    {#if s.kind === "command"}
                      <label class="field small"><span>Limite (segundos)</span><input class="input mono" type="number" min="5" bind:value={s.timeoutSecs} /></label>
                    {/if}
                  {:else if s.kind === "upload"}
                    <label class="field"><span>Arquivo ou pasta deste computador</span>
                      <div class="with-btn"><input class="input mono" bind:value={s.localPath} spellcheck="false" /><button class="btn sm" onclick={() => browse(s, false)}>Arquivo</button><button class="btn sm" onclick={() => browse(s, true)}>Pasta</button></div></label>
                    <label class="field"><span>Pasta de destino no dispositivo</span><input class="input mono" bind:value={s.remotePath} placeholder="/home/usuario/uploads" spellcheck="false" /></label>
                  {:else if s.kind === "download"}
                    <label class="field"><span>Caminho no dispositivo</span><input class="input mono" bind:value={s.remotePath} placeholder="/var/log/syslog" spellcheck="false" /></label>
                    <label class="field"><span>Pasta deste computador</span>
                      <div class="with-btn"><input class="input mono" bind:value={s.localPath} spellcheck="false" /><button class="btn sm" onclick={() => browse(s, true)}>Escolher</button></div></label>
                  {:else if s.kind === "move" || s.kind === "copy"}
                    <div class="inline">
                      <label class="field"><span>De</span><input class="input mono" bind:value={s.from} spellcheck="false" /></label>
                      <label class="field"><span>Para</span><input class="input mono" bind:value={s.to} spellcheck="false" /></label>
                    </div>
                  {:else if s.kind === "mkdir" || s.kind === "delete"}
                    <label class="field"><span>Caminho no dispositivo</span><input class="input mono" bind:value={s.path} spellcheck="false" /></label>
                  {:else if s.kind === "wait"}
                    <label class="field small"><span>Segundos</span><input class="input mono" type="number" min="1" bind:value={s.seconds} /></label>
                  {:else if s.kind === "waitUntil"}
                    <label class="field small"><span>Até</span><input class="input mono" type="time" bind:value={s.time} /></label>
                  {:else if s.kind === "stopProgram"}
                    <label class="field"><span>Nome ou trecho do comando (vazio = último programa iniciado por este fluxo)</span><input class="input mono" bind:value={s.command} spellcheck="false" /></label>
                  {:else if s.kind === "notify"}
                    <label class="field"><span>Mensagem</span><input class="input" bind:value={s.message} /></label>
                  {/if}
                  <div class="foot">
                    <span class="hint">{STEP_INFO[s.kind].hint}</span>
                    <label class="check small-check"><input type="checkbox" bind:checked={s.continueOnError} /> continuar se falhar</label>
                  </div>
                </div>
              </div>
            {/each}

            <div class="link"><button class="add big" onclick={(e) => addStep(e, flow, flow.steps.length)}><Icon name="plus" size={13} /> Adicionar passo</button></div>
            <div class="node end"><Icon name="check-circle" size={15} /> Fim</div>
          </div>
        </div>

        <aside class="log">
          <div class="log-head"><strong>Execuções</strong>{#if log.length}<button class="btn sm ghost" onclick={() => (flowLog[flow.id] = [])}>Limpar</button>{/if}</div>
          <div class="entries">
            {#each log as e, i (i + e.ts + e.kind)}
              <div class="entry {e.kind}" class:bad={!e.ok}>
                <span class="t mono">{fmtTime(e.ts)}</span>
                <div class="m">
                  {#if e.hostName}<b>{e.hostName}</b>{/if}
                  {#if e.step !== null}<span class="muted">passo {e.step + 1}</span>{/if}
                  <span class="msg">{e.kind === "step-start" ? "começou" : e.message}</span>
                </div>
              </div>
            {:else}
              <p class="muted none">Nada ainda. Clique em “Rodar agora” para testar o fluxo.</p>
            {/each}
          </div>
        </aside>
      </div>
    </section>
  {:else}
    <div class="empty">
      <Icon name="workflow" size={32} stroke={1.3} />
      <div>Crie um fluxo para automatizar tarefas nos seus dispositivos.</div>
      <button class="btn primary" onclick={create}><Icon name="plus" size={14} /> Novo fluxo</button>
    </div>
  {/if}
</div>

<style>
  .flows { display: flex; height: 100%; min-height: 0; background: var(--bg); }
  .list { width: 250px; flex: none; display: flex; flex-direction: column; border-right: 1px solid var(--border); background: var(--surface); }
  .list-head { display: flex; align-items: center; justify-content: space-between; padding: 14px 12px 10px 16px; }
  .items { flex: 1; overflow-y: auto; padding: 0 8px; }
  .item { display: flex; align-items: center; gap: 10px; width: 100%; padding: 9px 10px; border: 0; border-radius: 9px; background: none; color: var(--text); cursor: pointer; text-align: left; }
  .item:hover { background: var(--surface-2); }
  .item.active { background: var(--active); box-shadow: inset 3px 0 var(--accent); }
  .txt { display: grid; min-width: 0; }
  .fname { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fsum { font-size: 11px; color: var(--muted-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .none { padding: 12px; font-size: 12px; }
  .help { padding: 12px 16px 16px; font-size: 11px; line-height: 1.6; margin: 0; border-top: 1px solid var(--border); }

  .editor { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .top { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-bottom: 1px solid var(--border); background: var(--head-glass); }
  .titles { flex: 1; min-width: 0; display: grid; }
  .name { border: 0; background: none; outline: none; font-size: 17px; font-weight: 600; letter-spacing: -0.3px; padding: 2px 0; }
  .desc { border: 0; background: none; outline: none; font-size: 12px; color: var(--muted-2); padding: 0; }
  .sched { display: flex; align-items: center; gap: 9px; color: var(--muted); font-size: 12px; white-space: nowrap; }
  .notice { display: flex; align-items: center; gap: 10px; padding: 8px 16px; background: var(--accent-soft); border-bottom: 1px solid var(--accent-line); font-size: 12px; }
  .notice span { flex: 1; }

  .body { flex: 1; min-height: 0; display: flex; }
  .canvas {
    flex: 1;
    min-width: 0;
    overflow: auto;
    background-color: var(--bg);
    background-image: radial-gradient(var(--grid-dot) 1px, transparent 1.2px);
    background-size: 18px 18px;
  }
  .chain { display: flex; flex-direction: column; align-items: center; padding: 28px 24px 60px; }
  .node {
    width: min(640px, 100%);
    padding: 12px 14px 14px;
    border: 1px solid var(--border-2);
    border-radius: 12px;
    background: var(--surface);
    display: grid;
    gap: 10px;
  }
  .node.trigger, .node.where { border-color: var(--accent-line); }
  .node.step.off { opacity: 0.55; border-style: dashed; }
  .node.end { width: auto; display: flex; align-items: center; gap: 8px; padding: 7px 14px; border-radius: 20px; color: var(--muted); }
  .nhead { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .nhead b { font-weight: 600; }
  .nicon { display: grid; place-items: center; width: 26px; height: 26px; border-radius: 8px; background: var(--accent-soft); color: var(--accent-2); }
  .spacer { flex: 1; }
  .link { position: relative; width: 2px; height: 30px; background: var(--border-2); display: grid; place-items: center; }
  .add { position: relative; display: grid; place-items: center; width: 22px; height: 22px; border-radius: 50%; border: 1px solid var(--border-2); background: var(--surface); color: var(--muted-2); cursor: pointer; opacity: 0; transition: opacity 0.12s; }
  .link:hover .add, .add:focus-visible { opacity: 1; }
  .add:hover { color: var(--accent-2); border-color: var(--accent); }
  .add.big { width: auto; height: 28px; padding: 0 12px; border-radius: 14px; display: inline-flex; gap: 6px; opacity: 1; white-space: nowrap; font-size: 12px; }
  .link:has(.big) { height: 44px; }

  .fields { display: grid; gap: 10px; }
  .inline { display: flex; gap: 12px; flex-wrap: wrap; align-items: flex-end; }
  .inline > .field { flex: 1; min-width: 160px; }
  .field.small { max-width: 200px; }
  .with-btn { display: flex; gap: 6px; }
  .days { display: flex; gap: 4px; flex-wrap: wrap; }
  .day { height: 30px; min-width: 40px; border: 1px solid var(--border); border-radius: 8px; background: var(--bg); color: var(--muted-2); cursor: pointer; }
  .day.on { background: var(--accent-soft-2); border-color: var(--accent-line); color: var(--text); }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { display: inline-flex; align-items: center; gap: 7px; height: 28px; padding: 0 10px; border: 1px solid var(--border); border-radius: 14px; background: var(--bg); color: var(--muted); cursor: pointer; }
  .chip:hover { border-color: var(--border-2); color: var(--text); }
  .chip.on { background: var(--accent-soft-2); border-color: var(--accent); color: var(--text); }
  .chip :global(.icon) { color: var(--warn); }
  .chip :global(.icon.mark) { color: var(--muted-2); margin-left: -2px; }
  .chip.on :global(.icon.mark) { color: var(--accent-2); }
  .chip:not(.on) .sw { opacity: 0.4; }
  .sw { width: 8px; height: 8px; border-radius: 50%; }
  .hint { margin: 0; font-size: 11px; color: var(--muted-2); }
  .foot { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  .small-check { font-size: 11px; }
  .badge { display: inline-flex; align-items: center; gap: 4px; padding: 1px 7px; border-radius: 10px; font-size: 11px; border: 1px solid var(--border-2); color: var(--muted); }
  .badge.ok { color: var(--accent-2); border-color: var(--accent-line); }
  .badge.error { color: var(--danger); border-color: var(--danger-line); }

  .log { width: 300px; flex: none; display: flex; flex-direction: column; border-left: 1px solid var(--border); background: var(--surface); }
  .log-head { display: flex; align-items: center; justify-content: space-between; padding: 12px 12px 8px 14px; min-height: 44px; }
  .entries { flex: 1; overflow-y: auto; padding: 0 8px 12px; }
  .entry { display: flex; gap: 8px; padding: 6px; border-radius: 7px; font-size: 12px; user-select: text; }
  .entry .t { color: var(--muted-2); font-size: 11px; padding-top: 1px; flex: none; }
  .entry .m { display: flex; flex-wrap: wrap; gap: 0 6px; min-width: 0; }
  .entry .msg { width: 100%; white-space: pre-wrap; word-break: break-word; color: var(--muted); }
  .entry.bad .msg { color: var(--danger); }
  .entry.run-start, .entry.run-done { background: var(--surface-2); }
  .entry.run-start .msg, .entry.run-done .msg { color: var(--text); }
</style>
