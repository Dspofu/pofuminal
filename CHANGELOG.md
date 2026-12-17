# Histórico de mudanças

O formato segue o [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e as versões seguem o [Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [Não lançado]

### Adicionado

- **Duplicar aba** (botão direito na aba ou Ctrl+Shift+D): abre outro terminal no mesmo dispositivo, logo ao lado, pela mesma conexão (sem pedir senha de novo) e na mesma pasta, quando o shell informa a pasta (bash do Ubuntu/Debian/Fedora, zsh, fish).
- **Grupos de abas**: junte abas sob um rótulo com nome e cor, recolha e expanda o grupo, veja só os terminais dele em grade, transmita só para ele ou feche tudo de uma vez. Um grupo de dispositivos da barra lateral abre inteiro como grupo de abas.

### Alterado

- O release no GitHub agora é publicado direto, com as notas geradas a partir dos commits (antes ficava como rascunho), e a publicação falha cedo se a tag não bater com a versão do projeto.
- Workflows usam `actions/checkout` e `actions/setup-node` na v7 (a v4 rodava no Node.js 20, em descontinuação).

## [0.1.0] — 2026-12-16

Primeira versão.

### Adicionado

- Cadastro de dispositivos com grupos, cores, comando inicial e autenticação automática, por senha ou por chave (OpenSSH, PEM, PuTTY).
- Conexão rápida `usuario@host:porta`.
- Verificação da chave do servidor com confirmação da impressão digital e aviso quando ela muda.
- Senhas no Gerenciador de Credenciais do Windows.
- Terminais em abas ou grade, com reordenar, renomear, duplicar e reconectar.
- Terminais destacáveis em janelas próprias, sem perder a sessão.
- Transmissão do que é digitado para vários terminais.
- Painel de ações prontas (energia, sistema, rede, pacotes, serviços, Docker, arquivos) e ações personalizadas com campos `{{variavel}}`.
- Gerenciador de arquivos via SFTP com envio e download (inclusive arrastando do Windows), progresso, cancelamento e editor de texto.
- Fluxos programados com gatilho manual, diário, por intervalo ou data única, em vários dispositivos, com registro de execuções.
- Ícone na bandeja para manter os fluxos rodando com a janela fechada.
- Temas escuro e claro, efeito Mica no Windows 11.
- Termos de uso com aceite obrigatório e instalador NSIS.
