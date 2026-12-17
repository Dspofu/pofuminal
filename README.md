<p align="center">
  <img src="src-tauri/icons/128x128.png" width="96" height="96" alt="Ícone do Pofuminal">
</p>

<h1 align="center">Pofuminal</h1>

<p align="center">
  Terminal SSH leve para cuidar de vários dispositivos ao mesmo tempo.<br>
  Abas e grade, terminais destacáveis, ações prontas, fluxos programados e gerenciador de arquivos.
</p>

<p align="center">
  <a href="LICENSE"><img alt="Licença GPL-3.0-or-later" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0--or--later-6a9f3d"></a>
  <img alt="Feito com Rust e Tauri" src="https://img.shields.io/badge/Rust%20%2B%20Tauri%202-20261d">
  <img alt="Windows 10 e 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-20261d">
</p>

---

## O que ele faz

- **Vários dispositivos, vários terminais.** Cada dispositivo cadastrado abre quantos terminais você quiser, em abas ou em grade. Reconectar, duplicar e fechar ficam a um clique (ou no menu do botão direito da aba). Duplicar abre o novo terminal ao lado, sem pedir senha de novo e na mesma pasta.
- **Grupos de abas.** Junte abas num grupo com nome e cor (botão direito na aba), recolha o grupo para liberar a barra, veja só os terminais dele em grade ou transmita só para eles. Um grupo de dispositivos da barra lateral abre inteiro como grupo de abas.
- **Terminais destacáveis.** Arraste uma aba para fora da janela (ou use “Destacar em janela” no menu da aba) e o terminal vira uma janela própria, que você move para outro monitor. A sessão continua a mesma: nada é perdido e dá para devolvê-lo à janela principal.
- **Transmissão.** Ligue “Transmitir”, marque os terminais e o que você digitar vai para todos de uma vez.
- **Ações prontas.** Painel lateral com botões para desligar, reiniciar, ver memória, disco, processos, portas, instalar e remover pacotes (detecta apt, dnf, yum, pacman, apk e zypper), serviços do systemd, Docker e mais. Você cria as suas, com campos perguntados na hora (`{{servico}}`, `{{pacote}}`…) e confirmação para as perigosas.
- **Gerenciador de arquivos (SFTP).** Navegue nas pastas do dispositivo como no Explorador do Windows: criar, renomear, excluir, enviar e baixar (inclusive arrastando arquivos do Windows para a janela), com barra de progresso e cancelamento. Arquivos de texto abrem num editor embutido (Ctrl+S salva).
- **Fluxos programados.** Monte uma sequência de passos em blocos — executar comando, enviar/baixar, mover, copiar, criar pasta, excluir, aguardar, iniciar programa, **rodar um programa até um horário**, avisar — e escolha quando roda: manual, todo dia em certos dias da semana, a cada N minutos ou uma vez numa data. Roda em um ou vários dispositivos, em paralelo ou um de cada vez. Veja [docs/FLUXOS.md](docs/FLUXOS.md).
- **Seguro por padrão.** Confere a chave de cada servidor (com aviso claro quando ela muda), guarda senhas no Gerenciador de Credenciais do Windows e não envia nada para ninguém: sem telemetria.
- **Tema escuro e claro**, com o efeito Mica do Windows 11 na barra lateral. A paleta é a mesma do [Pofu Code Studio](https://github.com/Dspofu).

## Instalação

Baixe o instalador `Pofuminal_x.y.z_x64-setup.exe` na página de [Releases](https://github.com/Dspofu/pofuminal/releases) e execute. A instalação é por usuário (não pede administrador). O Windows 10 e o 11 já trazem o WebView2, que o programa usa para desenhar a interface; se faltar, o instalador baixa.

Na primeira vez que abrir, o Pofuminal mostra os [Termos de Uso](TERMOS_DE_USO.md). Leia: o programa faz alterações reais nos dispositivos.

## Primeiros passos

1. Clique em **Novo dispositivo** (ou Ctrl+Shift+N), informe endereço, porta e usuário e escolha a autenticação: automática (tenta suas chaves em `~/.ssh` e depois pede senha), senha ou arquivo de chave (OpenSSH, PEM ou PuTTY `.ppk`).
2. Na primeira conexão, confira a impressão digital da chave do servidor e confirme.
3. Para algo rápido, use a caixa **usuario@host:porta** da barra lateral, sem cadastrar.
4. Clique com o botão direito num dispositivo para abrir terminal, arquivos, editar ou duplicar.

### Atalhos

| Atalho | Onde | Faz |
| --- | --- | --- |
| Ctrl+Tab / Ctrl+Shift+Tab | geral | próxima / anterior aba |
| Ctrl+Shift+W | geral | fecha a aba |
| Ctrl+Shift+D | geral | duplica o terminal (ao lado, na mesma pasta) |
| Ctrl+Shift+N | geral | novo dispositivo |
| Ctrl+C com texto selecionado, Ctrl+Shift+C | terminal | copia |
| Ctrl+V, botão direito | terminal | cola |
| F5, F2, Delete, Enter, Backspace | arquivos | atualizar, renomear, excluir, abrir, subir de pasta |
| Ctrl+A | arquivos | seleciona tudo |
| Ctrl+S | editor | salva no dispositivo |

## Onde ficam os dados

| O quê | Onde |
| --- | --- |
| Dispositivos, ações, fluxos e preferências | `%APPDATA%\io.github.dspofu.pofuminal\config.json` (com cópia `config.json.bak`) |
| Chaves de servidores confirmadas | `%APPDATA%\io.github.dspofu.pofuminal\known_hosts` |
| Senhas lembradas | Gerenciador de Credenciais do Windows, serviço `pofuminal` |

O `~/.ssh/known_hosts` do OpenSSH também é consultado, mas nunca alterado.

## Compilar a partir do código

Requisitos: [Rust](https://rustup.rs) estável, [Node.js](https://nodejs.org) 20 ou mais novo e, no Windows, as Ferramentas de Build do Visual Studio (C++). Detalhes em [docs/ARQUITETURA.md](docs/ARQUITETURA.md).

```powershell
npm install
npm run app      # abre o programa em modo de desenvolvimento
npm run dist     # gera o instalador em src-tauri/target/release/bundle/nsis
```

Para mexer só na interface, `npm run dev` abre a tela no navegador em http://localhost:1420 com um backend simulado (nada de SSH de verdade), útil para testar layout e fluxos de tela.

Outros comandos: `npm run check` (tipos do TypeScript/Svelte) e `cargo test` dentro de `src-tauri` (testes do agendador).

## Documentação

- [Arquitetura](docs/ARQUITETURA.md): como o código está dividido e como as partes conversam.
- [Fluxos programados](docs/FLUXOS.md): cada tipo de passo, agendamento, `sudo` sem senha e limitações.
- [Ações](docs/ACOES.md): como criar ações com campos e boas práticas.
- [Como contribuir](CONTRIBUTING.md) e [histórico de mudanças](CHANGELOG.md).

## Licença

Pofuminal é software livre, distribuído sob a **GNU General Public License, versão 3 ou posterior** (GPL-3.0-or-later). Você pode usar, estudar, modificar e redistribuir. Versões modificadas e forks distribuídos precisam continuar livres, sob a mesma licença e com o código-fonte disponível. Veja [LICENSE](LICENSE) e os [Termos de Uso](TERMOS_DE_USO.md).

Copyright (C) 2026 Dspofu e colaboradores.
