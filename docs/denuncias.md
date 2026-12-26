# Denúncias

No menu de uma resposta de um bot, **Denunciar resposta** avisa quem cuida do seu servidor. Quando o anarchy tiver o endereço que recebe, a mesma denúncia chega também a quem faz o anarchy. Enquanto não houver endereço, nada é enviado, nada fica guardado para depois e a janela não fala disso.

## O que vai

Para quem cuida do servidor: a resposta, o motivo, o que você escreveu e o seu nome. Fica no servidor, em **Configurações**.

Para quem faz o anarchy, um `POST <endereço>/report` com isto e mais nada:

```json
{ "id": "…", "version": "1.4.1", "system": "linux", "app": "web", "reason": "wrong", "note": "…", "answer": "…" }
```

- `id`: um número sorteado para cada denúncia, para uma enviada duas vezes contar uma.
- `version` e `system`: a versão do programa e `linux`, `windows`, `macos` ou `docker`.
- `app`: de onde a denúncia foi feita: `web`, `android` ou `ios`.
- `reason`: `offensive`, `dangerous`, `wrong` ou `other`.
- `note`: o que você escreveu, com as palavras escondidas já cobertas.
- `answer`: a resposta do bot, **só se você ligar** "Mandar também a resposta do bot para quem faz o anarchy". Vai com as palavras escondidas cobertas e cortada em 4.000 caracteres (menos, se o envio passar de 16 KB).

Não vai nome, conta, servidor, bot, conversa, arquivo, foto nem endereço.

## Quando

Na hora, sem segurar você. Se não passar, o servidor tenta de novo depois de 1, 5 e 30 minutos e então a cada 6 horas, e desiste depois de 7 dias. No máximo 20 por dia de cada pessoa e 50 esperando; o que passar disso chega só a quem cuida do servidor. O que foi entregue some da fila. Apagar a mensagem, a conversa ou a conta apaga o que ainda esperava.

## Desligar

A denúncia é um ato de quem a faz, então desligar o [mapa de uso](mapa-de-uso.md) não a desliga. Quem hospeda com regra própria usa a variável `ANARCHY_NO_REPORTS=1` (no `install-server.sh`, `ANARCHY_NO_REPORTS=1 sh install-server.sh`; no `docker run`, `-e ANARCHY_NO_REPORTS=1`): nada é enviado a quem faz o anarchy, o que esperava é apagado e a janela não mostra a chave.

---

# Reports

**Report answer**, in the menu of a bot's answer, tells whoever takes care of your server. Once anarchy has an address to receive them, the same report also reaches who makes anarchy. While there is none, nothing is sent, nothing is kept to be sent later and the window says nothing of it.

- **To whoever takes care of the server:** the answer, the reason, what you wrote and your name. It stays on the server.
- **To who makes anarchy:** one `POST <address>/report` with `id` (random, new for each report, so that one sent twice counts once), `version`, `system`, `app` (`web`, `android` or `ios`), `reason`, `note` and, **only with the switch on**, `answer`. Hidden words are masked, the answer is cut at 4,000 characters. No name, account, server, bot, conversation, file, photo or address.
- **When:** at once, in the background; again after 1, 5 and 30 minutes and then every 6 hours, given up after 7 days. At most 20 a day for each person and 50 waiting. Erasing the message, the conversation or the account erases what waits.
- **Turning it off:** turning off the [usage map](mapa-de-uso.md) does not, as a report is the person's own act. `ANARCHY_NO_REPORTS=1` does, for who hosts with a rule of their own.
