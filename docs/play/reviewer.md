# A server for whoever reviews the app

The app needs a server to open. This starts one for the review: the real program with the imitated engine, so that it costs nothing and reaches no AI, with invented bots. Its code is made when it starts and is written nowhere in this repository.

On a small Linux machine with a name on the internet, with Rust and Node 24:

```sh
git clone https://github.com/projectanarchybot/anarchybot && cd anarchybot
cargo build --locked --bin anarchy-bot --bin fake-cli --bin fake-voice
(cd web && npm ci && npm run build)
ANARCHY_WEB=$PWD/web/dist android/ci/reviewer 4317 https://review.example.com
```

Put anything that gives HTTPS in front of port 4317, for instance `caddy reverse-proxy --from review.example.com --to 127.0.0.1:4317`. The program keeps running; if it is started again, the code changes and has to be changed in the Play Console too.

## What to write in the Play Console (App access)

```
This app is a client of a self-hosted server. A test server is running for you.
1. Open the app. In "Address" type: <address>
2. In the six boxes type: <code>
3. You are in. "Nina" and "Tobias" are bots; the server uses an imitated AI, so answers are fixed:
   type "echo hello" and the bot answers "hello".
4. Report an answer: hold the bot's name above an answer and choose "Denunciar resposta" / "Report answer".
5. Erase an account: it is offered to members, not to the owner of a server. Open this link in a
   browser, once, and use Settings, "Erase account": <invitation>
```

Fill `<address>`, `<code>` and `<invitation>` with what the script printed. The invitation works once and ends by itself: make another in **People** if it is used.

A code typed wrong many times locks entering for a while: that is the server protecting itself.
