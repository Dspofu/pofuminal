# Fluxos programados

Um fluxo é uma receita de passos que o Pofuminal executa sozinho em um ou mais dispositivos: “conectar, mover o arquivo X, ligar o programa Y até as 18h, avisar quando terminar”. A tela de **Fluxos** mostra a receita como um diagrama de cima para baixo:

```
Quando  →  Onde  →  passo 1  →  passo 2  →  …  →  Fim
```

## Quando roda

| Gatilho | Como funciona |
| --- | --- |
| **Manual** | Só quando você clica em **Rodar agora**. |
| **Dia e hora** | Todo dia no horário escolhido. Marque dias da semana para limitar (nenhum marcado = todos os dias). |
| **Intervalo** | A cada N minutos, contados a partir do relógio (não do momento em que o app abriu). A primeira execução acontece no próximo intervalo, nunca no instante em que o programa abre. |
| **Data única** | Uma vez, na data e hora escolhidas. |

Regras importantes:

- O agendador só funciona **com o Pofuminal aberto**. Ative “Manter na bandeja ao fechar” em Configurações para fechar a janela sem parar os agendamentos. Se o computador estiver desligado ou em suspensão no horário, a execução daquele horário é perdida (não roda atrasada).
- Um fluxo nunca roda duas vezes ao mesmo tempo. Se o horário chegar enquanto a execução anterior ainda não terminou, esse horário é pulado.
- O interruptor **Agendamento ligado/desligado** no topo do fluxo desliga só o gatilho; **Rodar agora** continua funcionando.

## Onde roda

Escolha um ou mais dispositivos cadastrados. Por padrão eles rodam **ao mesmo tempo**; marque **um de cada vez** para rodar em sequência (útil para atualizar servidores de um cluster sem derrubar todos juntos).

Cada execução abre uma conexão SSH própria, separada dos seus terminais. Por isso:

- o dispositivo precisa ter a **senha salva** (ou usar chave sem senha / chave com senha salva). Fluxos não podem parar para perguntar nada;
- a chave do servidor precisa já ter sido **confirmada** uma vez (conecte manualmente antes). Se a chave mudar, o fluxo falha nesse dispositivo em vez de aceitar sozinho.

## Tipos de passo

| Passo | O que faz | Detalhes |
| --- | --- | --- |
| **Executar comando** | Roda um comando e espera terminar. | Falha se o código de saída não for 0. Limite de tempo configurável (padrão 10 min). A saída aparece no registro. |
| **Enviar arquivo** | Copia um arquivo ou pasta deste computador para uma pasta do dispositivo. | Pastas são enviadas com todo o conteúdo. Sobrescreve arquivos com o mesmo nome. |
| **Baixar arquivo** | Copia um arquivo ou pasta do dispositivo para uma pasta deste computador. | Cria a pasta local se não existir. Sobrescreve. |
| **Mover / renomear** | `mv -f` no dispositivo. | Sobrescreve o destino. |
| **Copiar no dispositivo** | `cp -rf` no dispositivo. | Copia pastas inteiras. |
| **Criar pasta** | `mkdir -p`. | Cria as pastas intermediárias. |
| **Excluir** | Apaga o arquivo ou a pasta (com tudo dentro) via SFTP. | **Permanente.** Recusa caminhos vazios, `/` e a própria pasta do usuário. |
| **Aguardar** | Espera alguns segundos. | |
| **Aguardar até horário** | Espera até a próxima vez que o relógio marcar o horário (se já passou hoje, é amanhã). | Usa o relógio **deste computador**. |
| **Iniciar programa** | Liga um comando em segundo plano (`nohup`) e segue para o próximo passo. | A saída vai para `/tmp/pofuminal-<fluxo>-<passo>.log` no dispositivo. O programa continua rodando depois do fim do fluxo. |
| **Rodar programa até** | Liga o programa, espera até o horário e o encerra (`kill`). | Se o fluxo for cancelado, o programa é encerrado na hora. |
| **Encerrar programa** | Sem texto: encerra o último programa iniciado por este fluxo. Com texto: `pkill -f` em todos os processos cuja linha de comando contém o texto. | Cuidado com textos genéricos no `pkill -f`. |
| **Avisar** | Mostra uma notificação no Pofuminal. | |

Opções de cada passo:

- **Continuar se falhar**: o fluxo segue para o próximo passo mesmo se este der erro. Sem ela, o fluxo para naquele dispositivo.
- **Desativar**: o passo fica no diagrama mas é pulado.

Caminhos no dispositivo podem começar com `~/` para indicar a pasta do usuário (`~/backups/app.tar.gz`).

## `sudo` em fluxos

Não existe terminal para digitar senha durante um fluxo. Se um comando usar `sudo` e o sudo pedir senha, o passo falha. Duas saídas:

1. Use `sudo -n` (não interativo) e libere **apenas os comandos necessários** sem senha no dispositivo, com `sudo visudo -f /etc/sudoers.d/pofuminal`:

   ```
   seu_usuario ALL=(root) NOPASSWD: /usr/bin/apt-get update, /usr/bin/apt-get upgrade -y, /usr/sbin/reboot
   ```

2. Ou conecte com um usuário que já tenha as permissões necessárias para aquela tarefa (por exemplo, dono da pasta da aplicação), sem precisar de `sudo`.

Evite liberar `NOPASSWD: ALL`: quem tiver acesso à conta passa a ter acesso total à máquina.

## Registro de execuções

O painel **Execuções** mostra cada passo em cada dispositivo, com a saída dos comandos e o motivo de cada falha. Os passos no diagrama ganham marcas verdes (ok), vermelhas (erro) ou animadas (rodando) da última execução. O registro fica na memória enquanto o programa está aberto.

## Exemplos

O Pofuminal vem com dois fluxos de exemplo, **desligados**, para você adaptar:

- **Atualizar servidores de madrugada**: atualiza os pacotes às 03:00 de segunda a sexta e reinicia só se o sistema pedir.
- **Programa em horário comercial**: às 08:00 de segunda a sexta liga um programa e o encerra às 18:00.

Uma ideia de backup diário (gatilho **Dia e hora**, 23:30):

1. **Executar comando**: `tar -czf ~/backup-hoje.tar.gz -C ~/app dados`
2. **Baixar arquivo**: caminho no dispositivo `~/backup-hoje.tar.gz`, pasta local `D:\Backups\servidor`
3. **Excluir**: `~/backup-hoje.tar.gz`
4. **Avisar**: “Backup do servidor baixado”

Passos de arquivo não aceitam curingas (`*.log`). Para vários arquivos, junte-os antes num `.tar.gz` com um passo de comando, como acima.
