# Como contribuir

Obrigado por querer ajudar! Correções, ideias e traduções são bem-vindas.

## Antes de começar

- Para bugs, abra uma *issue* dizendo a versão do Pofuminal, a versão do Windows, o sistema do dispositivo remoto e os passos para reproduzir. **Nunca cole senhas, chaves privadas ou o seu `config.json` inteiro.**
- Para mudanças grandes, abra uma *issue* antes para combinar a ideia.

## Preparando o ambiente

Veja [docs/ARQUITETURA.md](docs/ARQUITETURA.md#ambiente-de-desenvolvimento). Resumo:

```powershell
npm install
npm run app
```

## Antes de enviar o pull request

```powershell
npm run check
npm run build   # o Rust precisa da interface compilada em dist/
cd src-tauri; cargo test; cargo clippy
```

- Mantenha o estilo do código existente (Rust com `cargo fmt`, TypeScript/Svelte com 2 espaços e aspas duplas).
- Textos da interface em português do Brasil, curtos e diretos.
- Siga a paleta e os componentes de `src/styles.css`; evite cores e sombras novas sem motivo.
- **Termos de uso:** se a sua mudança fizer o programa alterar algo novo nos dispositivos ou neste computador, guardar dados novos ou falar com algum serviço externo, atualize `TERMOS_DE_USO.md` e aumente `TERMS_VERSION` em `src/lib/defaults.ts`.

## Licença das contribuições

O Pofuminal é licenciado sob a GPL-3.0-or-later. Ao enviar uma contribuição, você concorda que ela seja distribuída sob a mesma licença.

## Segurança

Encontrou uma falha de segurança (por exemplo, algo que exponha senhas ou permita aceitar chaves de servidor sem confirmação)? Não abra uma *issue* pública: use a aba **Security → Report a vulnerability** do repositório no GitHub.
