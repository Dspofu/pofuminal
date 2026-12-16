<script lang="ts">
  import { untrack } from "svelte";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";
  import { api, errText, pickFiles } from "./api";
  import { HOST_COLORS } from "./defaults";
  import { cfg, openTerminal, saveSoon, ui } from "./state.svelte";
  import { toast } from "./ui.svelte";
  import type { Host } from "./types";

  let { host }: { host: Host } = $props();

  const isNew = untrack(() => !cfg.hosts.some((x) => x.id === host.id));
  let h = $state<Host>(untrack(() => ({ ...host })));
  let secret = $state("");
  let reveal = $state(false);
  let hasSecret = $state(false);
  let error = $state("");

  const groups = $derived([...new Set(cfg.hosts.map((x) => x.group).filter(Boolean))]);

  $effect(() => {
    if (!isNew) api.secretExists(host.id).then((v) => (hasSecret = v)).catch(() => {});
  });

  async function browseKey() {
    const [p] = await pickFiles({ title: "Escolha a chave privada" });
    if (p) h.keyPath = p;
  }

  async function save(connect = false) {
    error = "";
    h.host = h.host.trim();
    h.username = h.username.trim();
    if (!h.host) return (error = "Informe o endereço (IP ou nome) do dispositivo.");
    if (!h.username) return (error = "Informe o usuário.");
    if (!h.port || h.port < 1 || h.port > 65535) return (error = "Porta inválida.");
    if (h.auth === "key" && !h.keyPath.trim()) return (error = "Escolha o arquivo da chave privada.");
    try {
      if (h.savePassword && secret) await api.secretSet(h.id, secret);
      if (!h.savePassword) await api.secretDelete(h.id);
    } catch (e) {
      toast(errText(e), "error");
    }
    const value = $state.snapshot(h);
    const i = cfg.hosts.findIndex((x) => x.id === h.id);
    if (i >= 0) cfg.hosts[i] = value;
    else cfg.hosts.push(value);
    saveSoon();
    ui.editingHost = null;
    if (connect) void openTerminal(cfg.hosts.find((x) => x.id === value.id)!);
  }
</script>

<Modal title={isNew ? "Novo dispositivo" : "Editar dispositivo"} width={560} onclose={() => (ui.editingHost = null)}>
  <form class="form" onsubmit={(e) => { e.preventDefault(); save(isNew); }}>
    <div class="row2">
      <label class="field"><span>Nome</span><input class="input" bind:value={h.name} placeholder="Servidor de casa" /></label>
      <label class="field"><span>Grupo</span><input class="input" bind:value={h.group} placeholder="Opcional" list="host-groups" /></label>
      <datalist id="host-groups">{#each groups as g (g)}<option value={g}></option>{/each}</datalist>
    </div>
    <div class="row3">
      <label class="field"><span>Endereço</span><input class="input mono" bind:value={h.host} placeholder="192.168.0.10 ou servidor.exemplo.com" spellcheck="false" /></label>
      <label class="field port"><span>Porta</span><input class="input mono" type="number" min="1" max="65535" bind:value={h.port} /></label>
    </div>
    <label class="field"><span>Usuário</span><input class="input mono" bind:value={h.username} placeholder="root" spellcheck="false" /></label>

    <div class="field">
      <span>Autenticação</span>
      <div class="segmented">
        <button type="button" class:on={h.auth === "auto"} onclick={() => (h.auth = "auto")}>Automática</button>
        <button type="button" class:on={h.auth === "password"} onclick={() => (h.auth = "password")}><Icon name="lock" size={13} /> Senha</button>
        <button type="button" class:on={h.auth === "key"} onclick={() => (h.auth = "key")}><Icon name="key" size={13} /> Chave privada</button>
      </div>
      <small>
        {#if h.auth === "auto"}Tenta as chaves de ~/.ssh (id_ed25519, id_ecdsa, id_rsa) e, se não der, pede a senha.
        {:else if h.auth === "password"}Usa senha. Se o servidor pedir por keyboard-interactive, o Pofuminal responde com a mesma senha.
        {:else}Usa o arquivo de chave privada (OpenSSH, PEM ou PuTTY .ppk).{/if}
      </small>
    </div>

    {#if h.auth === "key"}
      <label class="field">
        <span>Arquivo da chave</span>
        <div class="with-btn">
          <input class="input mono" bind:value={h.keyPath} placeholder="C:\Users\voce\.ssh\id_ed25519" spellcheck="false" />
          <button type="button" class="btn" onclick={browseKey}><Icon name="folder-open" size={14} /> Escolher</button>
        </div>
      </label>
    {/if}

    <div class="secret">
      <label class="field">
        <span>{h.auth === "key" ? "Senha da chave (se tiver)" : "Senha"}</span>
        <div class="with-btn">
          <input
            class="input"
            type={reveal ? "text" : "password"}
            bind:value={secret}
            autocomplete="off"
            placeholder={hasSecret ? "•••••••• salva — digite para trocar" : h.savePassword ? "Opcional: será pedida ao conectar" : "Será pedida a cada conexão"} />
          <button type="button" class="icon-btn" aria-label="Mostrar senha" onclick={() => (reveal = !reveal)}><Icon name={reveal ? "eye-off" : "eye"} size={15} /></button>
        </div>
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={h.savePassword} />
        Guardar no cofre do sistema (Gerenciador de Credenciais do Windows)
      </label>
      <small class="muted">Necessário para usar este dispositivo em fluxos agendados. A senha nunca vai para o arquivo de configuração.</small>
    </div>

    <details>
      <summary>Mais opções</summary>
      <div class="more">
        <div class="field">
          <span>Cor</span>
          <div class="colors">
            {#each HOST_COLORS as c (c)}
              <button type="button" class="color" class:on={h.color === c} style:background={c} aria-label="Cor {c}" onclick={() => (h.color = c)}></button>
            {/each}
          </div>
        </div>
        <label class="field">
          <span>Comando ao conectar</span>
          <input class="input mono" bind:value={h.startupCommand} placeholder="Ex.: cd /var/www && ls" spellcheck="false" />
        </label>
        <label class="field"><span>Observações</span><textarea class="textarea" rows="2" bind:value={h.notes}></textarea></label>
      </div>
    </details>

    {#if error}<p class="error"><Icon name="alert" size={14} /> {error}</p>{/if}
    <button type="submit" hidden aria-hidden="true"></button>
  </form>

  {#snippet footer()}
    <button class="btn" onclick={() => (ui.editingHost = null)}>Cancelar</button>
    {#if isNew}
      <button class="btn" onclick={() => save(false)}>Salvar</button>
      <button class="btn primary" onclick={() => save(true)}><Icon name="terminal" size={14} /> Salvar e conectar</button>
    {:else}
      <button class="btn primary" onclick={() => save(false)}>Salvar</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .form { display: grid; gap: 14px; }
  .row2 { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .row3 { display: grid; grid-template-columns: 1fr 96px; gap: 12px; }
  .with-btn { display: flex; gap: 6px; }
  .secret { display: grid; gap: 8px; padding: 12px; border: 1px solid var(--border); border-radius: 10px; background: var(--bg); }
  details summary { cursor: pointer; color: var(--muted); font-size: 12px; }
  .more { display: grid; gap: 12px; margin-top: 12px; }
  .colors { display: flex; gap: 8px; }
  .color { width: 22px; height: 22px; border-radius: 50%; border: 2px solid transparent; cursor: pointer; }
  .color.on { border-color: var(--text); }
  .error { display: flex; align-items: center; gap: 7px; margin: 0; color: var(--danger); }
</style>
