# Mapa de uso

Um servidor do anarchy avisa uma vez por dia que existe, sem dizer de quem é, para dar para saber quantos são usados por dia, semana e mês. Enquanto o anarchy não tiver o endereço que recebe o aviso, nada é enviado e nada disso aparece.

## O que vai

Um `POST` com isto e mais nada:

```json
{ "version": "1.4.1", "system": "linux", "first": { "day": true, "week": false, "month": false, "ever": false } }
```

- `version`: a versão do programa.
- `system`: `linux`, `windows`, `macos` ou `docker`.
- `first`: se é o primeiro aviso deste dia, desta semana, deste mês, e o primeiro de todos.

Não vai nome, e-mail, conta, endereço do servidor, idioma, quantos bots ou pessoas há, nem número nenhum que diga que é você. Em **Configurações**, **Ver o que vai** mostra os valores do próximo aviso.

O país, e no Brasil o estado, vêm do endereço da sua internet quando o aviso chega. O endereço não é guardado.

## Quando

Uma vez por dia (pelo dia UTC). O primeiro só sai depois que você passa pelo último passo da preparação do servidor, ou, num servidor preparado sem a tela, 24 horas depois de ligado pela primeira vez. Sem resposta, tenta de novo na hora seguinte, sem avisar você.

## Desligar

Vale na hora, por qualquer um destes caminhos:

- Na preparação do servidor ou em **Configurações**, a chave **Aparecer no mapa de uso** (dono e administradores).
- No terminal, com o servidor ligado ou parado: `anarchy-bot mapa desligar` (e `mapa ligar`). Com outra pasta de dados, junte `--data <pasta>`.
- No Docker: `docker exec -u anarchy <nome> anarchy-bot mapa desligar --data /data/private`.
- Antes do primeiro início, para quem instala muitos: a variável `ANARCHY_NO_MAP=1` (no instalador do Linux, `curl ... | ANARCHY_NO_MAP=1 sh`; no do Windows, `$env:ANARCHY_NO_MAP=1` antes; no `docker run`, `-e ANARCHY_NO_MAP=1`).

---

# Usage map

A server says once a day that it exists, without saying whose it is, so that the servers in use each day, week and month can be counted. While there is no address to receive it, nothing is sent and none of this is shown.

- **What goes:** one `POST` with the version, the system (`linux`, `windows`, `macos` or `docker`) and whether it is the first signal of the day, week, month and ever. No name, account, server address, language, counts, nor any number that says it is you. **See what goes**, in the settings, shows the next one.
- **Country:** the country, and in Brazil the state, come from your internet address when the signal arrives. The address is not kept.
- **When:** once a UTC day; the first only after the last step of preparing the server or, without the screen, 24 hours after the first start.
- **Turning it off**, at once: the switch in the preparation or the settings (owner and administrators); `anarchy-bot map off`, with the server running or stopped (with `--data <folder>` if yours is elsewhere; in Docker, `docker exec -u anarchy <name> anarchy-bot map off --data /data/private`); or `ANARCHY_NO_MAP=1` before the first start.
