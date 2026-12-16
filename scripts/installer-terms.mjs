// Gera installer/termos-e-licenca.txt a partir de TERMOS_DE_USO.md.
// O instalador (NSIS) mostra esse texto na tela de licença, então ele precisa
// ser texto puro em UTF-8 com BOM. Roda sozinho antes de cada `npm run build`.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const md = readFileSync(join(root, "TERMOS_DE_USO.md"), "utf8");

const plain = md
  .replace(/\r\n/g, "\n")
  .split("\n")
  .map((line) => {
    if (line.startsWith("# ")) return line.slice(2).toUpperCase();
    if (line.startsWith("## ")) return line.slice(3).toUpperCase();
    return line
      .replace(/^- /, "  • ")
      .replace(/\*\*(.+?)\*\*/g, "$1")
      .replace(/\*(.+?)\*/g, "$1")
      .replace(/`([^`]+)`/g, "$1");
  })
  .join("\r\n")
  .replace(/(\r\n){3,}/g, "\r\n\r\n")
  .trim();

const notice = `

-------------------------------------------------------------------------------

AVISO DE LICENÇA

Pofuminal — terminal SSH para vários dispositivos
Copyright (C) 2026 Dspofu e colaboradores

Este programa é software livre: você pode redistribuí-lo e/ou modificá-lo sob
os termos da Licença Pública Geral GNU, conforme publicada pela Free Software
Foundation, na versão 3 da Licença ou (a seu critério) qualquer versão posterior.

Este programa é distribuído na esperança de que seja útil, mas SEM NENHUMA
GARANTIA; sem mesmo a garantia implícita de COMERCIABILIDADE ou ADEQUAÇÃO A UM
PROPÓSITO ESPECÍFICO. Veja a Licença Pública Geral GNU para mais detalhes.

O texto completo da licença está em https://www.gnu.org/licenses/gpl-3.0.html
e no arquivo LICENSE do código-fonte: https://github.com/Dspofu/pofuminal
`.replace(/\n/g, "\r\n");

const out = join(root, "installer", "termos-e-licenca.txt");
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, "﻿" + plain + notice, "utf8");
console.log("installer/termos-e-licenca.txt atualizado");
