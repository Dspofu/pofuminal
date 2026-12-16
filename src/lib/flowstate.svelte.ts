// Registro das execuções de fluxos (vem do backend por eventos).

import { listen } from "./api";
import { cfg, ui } from "./state.svelte";
import { toast } from "./ui.svelte";
import type { FlowEvent } from "./types";

export const flowLog = $state<Record<string, FlowEvent[]>>({});

const MAX = 300;

export async function wireFlowEvents() {
  await listen<FlowEvent>("flow-event", (ev) => {
    // `flowLog[id] ??= []` devolveria o array cru, fora do proxy reativo: o 1º evento se perderia.
    if (!flowLog[ev.flowId]) flowLog[ev.flowId] = [];
    const list = flowLog[ev.flowId];
    list.push(ev);
    if (list.length > MAX) list.splice(0, list.length - MAX);
    const name = cfg.flows.find((f) => f.id === ev.flowId)?.name ?? "Fluxo";
    if (ev.kind === "run-start" && !ui.runningFlows.includes(ev.flowId)) ui.runningFlows.push(ev.flowId);
    if (ev.kind === "run-done") {
      ui.runningFlows = ui.runningFlows.filter((id) => id !== ev.flowId);
      toast(`${name}: ${ev.message}`, ev.ok ? "ok" : "error", 6000);
    }
    if (ev.kind === "notify") toast(`${name}: ${ev.message}`, "info", 8000);
  });
}

/** Situação de cada passo (por dispositivo) na execução mais recente. */
export function lastRunStatus(flowId: string): { runId: string; steps: Record<number, Record<string, "running" | "ok" | "error">> } {
  const list = flowLog[flowId] ?? [];
  const start = list.findLastIndex((e) => e.kind === "run-start");
  if (start < 0) return { runId: "", steps: {} };
  const runId = list[start].runId;
  const steps: Record<number, Record<string, "running" | "ok" | "error">> = {};
  for (const e of list.slice(start)) {
    if (e.runId !== runId || e.step === null || !e.hostName) continue;
    const s = (steps[e.step] ??= {});
    if (e.kind === "step-start") s[e.hostName] = "running";
    else if (e.kind === "step-ok") s[e.hostName] = "ok";
    else if (e.kind === "step-error") s[e.hostName] = "error";
  }
  return { runId, steps };
}
