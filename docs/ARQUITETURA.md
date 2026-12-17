# Arquitetura

O Pofuminal é um app [Tauri 2](https://tauri.app): um processo em **Rust** cuida de SSH, SFTP, agendamento e arquivos locais, e a interface é uma página **Svelte 5 + TypeScript** desenhada pelo WebView2 do Windows. Não há Node.js nem navegador embutido no programa final: o instalador fica em poucos megabytes e o consumo de memória é baixo.

```
┌──────────────────────── janela principal (WebView2) ───────────────────────┐
│ Svelte: barra lateral · abas/grade · xterm.js · arquivos · fluxos · ações   │
└───────────────▲───────────────────────────────────────────────┬─────────────┘
                │ eventos (shell-exit, transfer, flow, …)       │ comandos (invoke)
                │ canal binário com a saída do terminal         ▼
┌───────────────┴─────────────────────────── Rust (Tauri) ────────────────────┐
│ lib.rs   estado do app, comandos, janelas destacadas, bandeja               │
│ ssh.rs   conexões (russh), shells com PTY, exec, chaves de servidor         │
│ sftp.rs  listar, enviar/baixar recursivo, editar texto (russh-sftp)         │
│ flows.rs agendador e execução dos fluxos                                    │
│ config.rs config.json e cofre de senhas (keyring)                           │
└─────────────────────────────────────────────────────────────────────────────┘
```

## Rust (`src-tauri/src`)

| Arquivo | Responsabilidade |
| --- | --- |
| `main.rs` | Ponto de entrada; esconde o console no Windows em release. |
| `lib.rs` | `AppState` (conexões, shells, transferências, configuração em memória, fluxos) e todos os comandos chamados pela interface. Cria as janelas de terminal destacado (`term-<id>`), o ícone da bandeja e decide se fechar a janela esconde ou encerra. |
| `ssh.rs` | Conexão com [russh](https://github.com/Eugeny/russh) (Rust puro, criptografia com `ring`). Autenticação por chave (OpenSSH, PEM, PuTTY), senha e keyboard-interactive. Verificação da chave do servidor contra o `known_hosts` do app e o `~/.ssh/known_hosts`. Shells com PTY `xterm-256color` e um histórico recente da saída para redesenhar o terminal quando ele muda de janela. |
| `sftp.rs` | Operações de arquivo com [russh-sftp](https://github.com/AspectUnk/russh-sftp): listagem ordenada, exclusão recursiva, leitura/gravação de texto (até 4 MiB, com detecção de binário), envio e download recursivos em blocos de 64 KiB com progresso e cancelamento. |
| `flows.rs` | Modelo dos fluxos, cálculo de quando cada gatilho dispara, execução dos passos por dispositivo (em paralelo com `JoinSet` ou em sequência), cancelamento e eventos para o registro. Tem testes de unidade. |
| `config.rs` | Leitura e gravação atômica do `config.json` (arquivo temporário + troca, com `.bak`) e senhas no cofre do sistema via [keyring](https://github.com/hwchen/keyring-rs). |

### Como o terminal flui

1. A interface chama `ssh_connect` e recebe um `connId`. Uma conexão serve vários terminais e o gerenciador de arquivos do mesmo dispositivo.
2. `shell_open` abre um canal com PTY e devolve um `shellId`. A saída chega por um `Channel` do Tauri como bytes crus (sem JSON), direto para o xterm.js.
3. O que você digita vai por `shell_write`; redimensionar a janela chama `shell_resize`.
4. Ao destacar uma aba, a janela nova chama `shell_attach`: o Rust troca o destino da saída e reenvia o histórico recente, sem perder nada no meio (a troca acontece sob a mesma trava que grava o histórico).

### Chaves de servidor

Se a chave não é conhecida, a conexão falha com `HOSTKEY_UNKNOWN|algoritmo|impressão`; a interface mostra a impressão digital e, se você confirmar, reconecta com `acceptFingerprint`, e a chave é gravada no `known_hosts` do app. Se a chave **mudou**, o erro é `HOSTKEY_CHANGED` e a interface explica o risco antes de deixar esquecer a chave antiga. Fluxos nunca aceitam chaves sozinhos.

## Interface (`src`)

| Arquivo | Responsabilidade |
| --- | --- |
| `main.ts` | Monta `App.svelte` ou, com `?popout=<shellId>`, `Popout.svelte` (janela de terminal destacado). |
| `styles.css` | Tokens de cor (tema escuro e claro), botões, campos, interruptores. |
| `lib/state.svelte.ts` | Estado global com runes: configuração, abas, conexão de dispositivos (perguntas de chave e senha), escrita ordenada nos terminais, transmissão, ações. |
| `lib/api.ts` | Única porta para o backend. Fora do Tauri, carrega `mock.ts`, um backend simulado para desenvolver a interface no navegador. |
| `lib/TerminalView.svelte` | xterm.js com WebGL, ajuste de tamanho, copiar/colar. |
| `lib/Workspace.svelte` | Barra de abas (arrastar para reordenar ou para fora para destacar), modo grade, transmissão. |
| `lib/FileManager.svelte` | Gerenciador de arquivos e editor embutido. |
| `lib/FlowsView.svelte` | Editor visual de fluxos e registro de execuções. |
| `lib/TermsDialog.svelte` | Mostra `TERMOS_DE_USO.md` e grava o aceite com a versão. |

## Princípios

- **Nada de rede além do que você pediu.** Sem telemetria, sem verificação de atualização, sem fontes ou scripts externos (a CSP bloqueia).
- **Senhas fora do disco.** Só no cofre do sistema, e só se você marcar “lembrar”.
- **Leve.** Dependências escolhidas a dedo; build de release com LTO, `opt-level = "s"` e símbolos removidos.
- **Visual sóbrio.** Paleta do Pofu Code Studio, transparência só onde ajuda (barra lateral com Mica), terminal opaco para leitura.

## Ambiente de desenvolvimento

- Rust estável (`rustup default stable`) e, no Windows, Ferramentas de Build do Visual Studio com “Desenvolvimento para desktop com C++”.
- Node.js 20+.
- `npm install`, depois `npm run app`.

O primeiro `npm run app` compila todas as dependências Rust e leva alguns minutos; os seguintes são rápidos.

Para testar sem um servidor de verdade, `npm run dev` + navegador usa o backend simulado. Para testar SSH de verdade, qualquer máquina Linux com `openssh-server` serve, inclusive uma VM ou um Raspberry Pi.

## Gerar uma versão

1. Atualize a versão em `package.json`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json`, e o `CHANGELOG.md`.
2. Se os termos mudaram, aumente `TERMS_VERSION` em `src/lib/defaults.ts` e a versão/data no topo de `TERMOS_DE_USO.md`: todo mundo verá os termos de novo.
3. `npm run dist` gera `src-tauri/target/release/bundle/nsis/Pofuminal_<versão>_x64-setup.exe`. O texto da tela de licença do instalador (`installer/termos-e-licenca.txt`) é gerado automaticamente a partir de `TERMOS_DE_USO.md`.
4. Ou crie uma tag `v<versão>` e envie para o GitHub: o workflow `.github/workflows/release.yml` confere se a tag bate com a versão, compila e publica o release com o instalador. Para refazer o instalador de uma tag que já existe, rode o workflow “Release” pela aba Actions informando a tag.
