import "@xterm/xterm/css/xterm.css";
import "./styles.css";
import { mount } from "svelte";
import App from "./App.svelte";
import Popout from "./Popout.svelte";

const target = document.getElementById("app")!;
const popout = new URLSearchParams(location.search).get("popout");

// Menu de contexto do navegador não faz sentido num app de desktop.
addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement;
  if (!t.closest("input, textarea")) e.preventDefault();
});

export default popout ? mount(Popout, { target, props: { shellId: popout } }) : mount(App, { target });
