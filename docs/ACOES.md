# Ações

Ações são botões do painel lateral que digitam um comando no terminal. Elas servem para o que você faz sempre: ver o uso de disco, reiniciar um serviço, instalar um pacote.

## Onde a ação roda

- Sem **Transmitir** ligado: no terminal ativo (ou no último terminal que você usou).
- Com **Transmitir** ligado: em todos os terminais marcados.

O comando é digitado no terminal como se você tivesse escrito, seguido de Enter. Se ele pedir senha (`sudo`) ou confirmação, responda no próprio terminal.

## Criar uma ação

Clique em **+** no topo do painel **Ações**. Preencha:

- **Nome** e **Grupo** (o grupo vira uma seção recolhível no painel).
- **Comando**: qualquer linha de shell. Pode usar `&&`, `;`, `|`, `if`… lembrando que roda no shell do dispositivo (normalmente `bash` ou `sh`).
- **Descrição**: aparece ao passar o mouse.
- **Pedir confirmação antes de rodar**: mostra o comando final e em quais terminais vai rodar antes de enviar.
- **Ação perigosa**: botão em vermelho e confirmação obrigatória.

## Campos perguntados na hora

Escreva `{{nome}}` no comando para o Pofuminal perguntar o valor antes de rodar. O mesmo campo pode aparecer várias vezes; ele é perguntado uma vez só.

```sh
sudo systemctl restart {{servico}} && systemctl status {{servico}} --no-pager
```

```sh
docker logs --tail {{linhas}} -f {{container}}
```

O valor é inserido **exatamente como digitado**, sem aspas. Isso permite passar vários pacotes de uma vez (`git curl htop`), mas também significa que o texto é interpretado pelo shell. Se o valor puder ter espaços que devem ficar juntos, coloque aspas no comando: `ls -la "{{pasta}}"`.

## Ações que já vêm prontas

| Grupo | Ações |
| --- | --- |
| Energia | Desligar, Reiniciar, Desligar em… (minutos), Cancelar desligamento |
| Sistema | Informações do sistema, Uso de disco, Memória, Processos (monitor), Processos que mais usam memória, Usuários conectados, Últimos logs do sistema |
| Rede | Endereços IP, Portas abertas, Testar internet, IP público, Rotas |
| Pacotes | Atualizar o sistema, Instalar pacote, Remover pacote, Procurar pacote |
| Serviços | Serviços em execução, Status de um serviço, Reiniciar serviço, Logs de um serviço |
| Docker | Containers, Uso dos containers, Logs de container, Reiniciar container, Limpar itens sem uso |
| Arquivos | Tamanho das pastas aqui, Procurar arquivo, Maiores arquivos |

As ações de **Pacotes** descobrem sozinhas o gerenciador do dispositivo (apt, dnf, yum, pacman, apk ou zypper).

Você pode editar, excluir ou duplicar qualquer uma. **Restaurar padrões** (no rodapé do painel) traz de volta as ações padrão que você excluiu, sem mexer nas suas.

## Boas práticas

- Marque como **Perigosa** tudo que desliga, reinicia, apaga ou sobrescreve.
- Com **Transmitir** ligado, confira os terminais marcados antes de clicar: a ação vai para todos eles.
- Comandos longos e interativos (`htop`, `journalctl -f`, `docker logs -f`) ficam rodando no terminal; saia com `q` ou Ctrl+C.
- Para rodar algo sozinho, num horário, sem você no terminal, use um [fluxo](FLUXOS.md).
