<script lang="ts">
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import { WebglAddon } from "@xterm/addon-webgl";
  import { onMount } from "svelte";
  import { api, errText } from "./api";
  import { copyText, readText } from "./clipboard";
  import { cfg, terminalOpened, termFocus, typeInto, ui, writeTo } from "./state.svelte";
  import { DARK, LIGHT } from "./termtheme";
  import type { Tab } from "./types";

  let {
    tab,
    visible = true,
    standalone = false,
  }: { tab: Tab; visible?: boolean; standalone?: boolean } = $props();

  let el: HTMLDivElement;
  let term: Terminal | undefined;
  let fit: FitAddon | undefined;
  let mounted = $state(false);
  let opening = false;
  let attachedTo = "";
  let opened = 0;
  let lastSize = "";
  let resizeTimer: ReturnType<typeof setTimeout> | undefined;

  const onBytes = (b: Uint8Array) => term?.write(b);

  function doFit() {
    if (!term || !fit || !el || el.clientWidth < 30 || el.clientHeight < 30) return;
    fit.fit();
    const size = `${term.cols}x${term.rows}`;
    if (size === lastSize) return;
    lastSize = size;
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => {
      if (tab.shellId && term) void api.shellResize(tab.shellId, term.cols, term.rows).catch(() => {});
    }, 60);
  }

  async function ensureSession() {
    if (!term || opening || !tab.connId) return;
    if (tab.shellId && attachedTo === tab.shellId) return;
    opening = true;
    try {
      if (tab.shellId) {
        await api.shellAttach(tab.shellId, onBytes);
        attachedTo = tab.shellId;
        void api.shellResize(tab.shellId, term.cols, term.rows).catch(() => {});
      } else if (tab.status === "connecting") {
        if (opened++) term.write("\r\n\x1b[2m── nova sessão ──\x1b[0m\r\n");
        const id = await api.shellOpen(tab.connId, term.cols, term.rows, onBytes);
        attachedTo = id;
        terminalOpened(tab, id);
        if (visible) term.focus();
      }
    } catch (e) {
      tab.status = "error";
      tab.error = errText(e);
    } finally {
      opening = false;
    }
  }

  async function paste() {
    const text = await readText();
    if (text && term) term.paste(text);
  }

  onMount(() => {
    const s = cfg.settings;
    term = new Terminal({
      fontFamily: s.fontFamily,
      fontSize: s.fontSize,
      lineHeight: s.lineHeight,
      cursorStyle: s.cursorStyle,
      cursorBlink: s.cursorBlink,
      scrollback: s.scrollback,
      theme: ui.theme === "light" ? LIGHT : DARK,
      allowProposedApi: true,
      drawBoldTextInBrightColors: false,
      minimumContrastRatio: 1,
      smoothScrollDuration: 0,
    });
    fit = new FitAddon();
    term.loadAddon(fit);
    term.open(el);
    try {
      const gl = new WebglAddon();
      gl.onContextLoss(() => gl.dispose());
      term.loadAddon(gl);
    } catch {
      /* sem WebGL: o renderizador padrão serve */
    }

    term.onData((d) => {
      if (standalone) {
        if (tab.shellId) writeTo(tab.shellId, d);
      } else typeInto(tab, d);
    });
    term.onSelectionChange(() => {
      if (cfg.settings.copyOnSelect && term?.hasSelection()) void copyText(term.getSelection());
    });
    term.attachCustomKeyEventHandler((e) => {
      if (e.type !== "keydown") return true;
      const k = e.key.toLowerCase();
      // Ctrl+Shift+C copia; Ctrl+C com seleção também copia (sem mandar ^C).
      if (e.ctrlKey && k === "c" && (e.shiftKey || term?.hasSelection())) {
        if (term?.hasSelection()) {
          void copyText(term.getSelection());
          term.clearSelection();
        }
        e.preventDefault();
        return false;
      }
      // Atalhos do app (Ctrl+Shift+D duplica, Ctrl+Shift+W fecha): o terminal não os consome.
      if (e.ctrlKey && e.shiftKey && (k === "d" || k === "w")) return false;
      // Ctrl+V e Ctrl+Shift+V colam (padrão do Windows Terminal).
      if (e.ctrlKey && k === "v") {
        e.preventDefault();
        void paste();
        return false;
      }
      return true;
    });

    const onContext = (e: MouseEvent) => {
      if (!cfg.settings.rightClickPaste) return;
      e.preventDefault();
      if (term?.hasSelection()) {
        void copyText(term.getSelection());
        term.clearSelection();
      } else void paste();
    };
    el.addEventListener("contextmenu", onContext);

    const ro = new ResizeObserver(() => doFit());
    ro.observe(el);
    termFocus.set(tab.id, () => term?.focus());
    doFit();
    mounted = true;

    return () => {
      ro.disconnect();
      el.removeEventListener("contextmenu", onContext);
      termFocus.delete(tab.id);
      clearTimeout(resizeTimer);
      term?.dispose();
      term = undefined;
    };
  });

  // Abre ou reconecta o shell sempre que a aba pede.
  $effect(() => {
    void tab.connId;
    void tab.shellId;
    void tab.status;
    if (mounted) void ensureSession();
  });

  $effect(() => {
    if (visible && mounted)
      requestAnimationFrame(() => {
        doFit();
        if (ui.activeTab === tab.id || standalone) term?.focus();
      });
  });

  // Preferências mudam ao vivo.
  $effect(() => {
    const s = cfg.settings;
    const theme = ui.theme === "light" ? LIGHT : DARK;
    if (!term || !mounted) return;
    term.options.fontFamily = s.fontFamily;
    term.options.fontSize = s.fontSize;
    term.options.lineHeight = s.lineHeight;
    term.options.cursorStyle = s.cursorStyle;
    term.options.cursorBlink = s.cursorBlink;
    term.options.scrollback = s.scrollback;
    term.options.theme = theme;
    lastSize = "";
    requestAnimationFrame(doFit);
  });
</script>

<div class="term" bind:this={el} onfocusin={() => { if (!standalone) { ui.activeTab = tab.id; ui.lastTerminal = tab.id; } }}></div>

<style>
  .term {
    position: absolute;
    inset: 0;
    padding: 8px 4px 4px 10px;
    background: var(--term-bg);
  }
  .term :global(.xterm) { height: 100%; }
  .term :global(.xterm-viewport) { background: transparent !important; }
</style>
