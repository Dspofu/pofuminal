# Termos de Uso do Pofuminal

**Versão 1.0 — 16 de dezembro de 2026**

Leia com atenção antes de usar. Ao instalar ou usar o Pofuminal você declara que leu, entendeu e aceita estes termos. Se não concordar, não instale nem use o programa.

## 1. O que é o Pofuminal

O Pofuminal é um software livre para acessar e administrar dispositivos pela rede usando o protocolo SSH. Ele abre terminais remotos, executa ações e fluxos automatizados e permite gerenciar arquivos nos dispositivos conectados (via SFTP).

## 2. O Pofuminal faz alterações reais nos dispositivos

Tudo o que você manda pelo Pofuminal é executado de verdade no dispositivo de destino, com as permissões do usuário com que você se conectou. Em especial:

- **Comandos e ações prontas** podem desligar ou reiniciar o dispositivo, instalar, atualizar ou remover programas, reiniciar serviços, apagar containers e imagens e alterar configurações do sistema.
- **Transmissão para vários terminais** envia o mesmo texto ou comando para todos os terminais marcados ao mesmo tempo. Um erro digitado é repetido em todos eles.
- **O gerenciador de arquivos** pode criar, renomear, sobrescrever e excluir arquivos e pastas. Exclusões por SFTP são **permanentes**: não existe lixeira.
- **O editor de arquivos** grava o conteúdo diretamente no dispositivo, substituindo o arquivo original.
- **Transferências** (enviar e baixar) podem sobrescrever arquivos com o mesmo nome, tanto no dispositivo quanto neste computador.
- **Fluxos programados** rodam sozinhos, sem confirmação a cada passo, no horário agendado, enquanto o Pofuminal estiver aberto (inclusive minimizado na bandeja do sistema). Eles podem executar comandos, mover, copiar e excluir arquivos, iniciar e encerrar programas e transferir arquivos em todos os dispositivos escolhidos.
- **Programas iniciados por fluxos** podem continuar rodando no dispositivo depois que o fluxo termina, até serem encerrados.

Os avisos de confirmação do programa são uma ajuda, não uma garantia. Revise comandos, ações personalizadas e fluxos antes de usá-los.

## 3. Responsabilidades de quem usa

Você é o único responsável:

- por ter **autorização** para acessar e modificar cada dispositivo que cadastrar. Acessar sistemas de terceiros sem permissão pode ser crime (no Brasil, inclusive pela Lei 12.737/2012);
- por todos os comandos, ações, fluxos e alterações de arquivos feitos pelo programa a seu pedido;
- por manter **cópias de segurança** dos dados importantes dos dispositivos;
- por conferir a **impressão digital da chave do servidor** quando o programa pedir. Aceitar uma chave sem conferir pode expor você a ataques do tipo “homem no meio”;
- por proteger o acesso a este computador, já que quem usar a sua conta do Windows poderá usar as senhas salvas no Pofuminal.

## 4. Senhas, chaves e dados guardados

- Senhas e senhas de chaves privadas que você pedir para lembrar ficam no **cofre do sistema operacional** (Gerenciador de Credenciais do Windows, Keychain no macOS ou Secret Service no Linux), nunca no arquivo de configuração.
- Dispositivos, ações, fluxos e preferências ficam num arquivo de configuração local (`config.json`) na pasta de dados do programa. As chaves de servidores que você confirmou ficam no arquivo `known_hosts` dessa mesma pasta. O programa também lê, sem alterar, o seu `~/.ssh/known_hosts` e as suas chaves em `~/.ssh` para autenticação automática.
- Para reexibir o terminal quando você o destaca em outra janela, o programa mantém na memória (não em disco) uma parte recente do que apareceu em cada terminal enquanto ele está aberto.
- Fluxos que iniciam programas gravam a saída deles em arquivos de log no próprio dispositivo (em `/tmp`).
- O Pofuminal **não envia dados para os autores** nem para terceiros: não há telemetria, propaganda ou coleta de uso. Ele só se comunica com os dispositivos que você mandar conectar. Algumas ações prontas acessam serviços externos a partir do dispositivo, por exemplo “IP público” (ifconfig.me) e “Testar internet” (1.1.1.1).

## 5. Software livre e licença

O Pofuminal é distribuído sob a **Licença Pública Geral GNU, versão 3 ou posterior (GPL-3.0-or-later)**. Você pode usar, estudar, copiar, modificar e redistribuir o programa. Se distribuir versões modificadas ou derivadas (forks), elas também precisam ser distribuídas sob a GPL-3.0 ou posterior, com o código-fonte disponível. O texto completo da licença está no arquivo `LICENSE` do código-fonte e em https://www.gnu.org/licenses/gpl-3.0.html.

## 6. Sem garantia

O programa é fornecido **“como está”**, sem garantia de qualquer tipo, expressa ou implícita, incluindo garantias de funcionamento, de adequação a um propósito específico ou de ausência de erros, nos termos das seções 15 e 16 da GPL-3.0.

## 7. Limitação de responsabilidade

Na máxima extensão permitida pela lei, os autores e colaboradores do Pofuminal não respondem por danos de qualquer natureza decorrentes do uso ou da impossibilidade de uso do programa, incluindo perda de dados, interrupção de serviços, dispositivos desligados ou inacessíveis, falhas de fluxos agendados (por exemplo, quando o computador está desligado) ou acesso indevido causado por credenciais mal protegidas.

## 8. Alterações destes termos

Estes termos podem mudar quando o programa ganhar novos recursos. A versão e a data ficam no topo do documento. Quando houver uma nova versão, o Pofuminal pedirá que você leia e aceite novamente antes de continuar.

## 9. Contato

Dúvidas, problemas e sugestões: abra uma *issue* em https://github.com/Dspofu/pofuminal/issues.
