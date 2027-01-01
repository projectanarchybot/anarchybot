# What whoever reviews the app is given

The app opens by signing in to an account, and then reaches the person's own server. The reviewer gets a test account with one server on it: the real program with the imitated engine, so that it costs nothing and reaches no AI, with invented bots.

Every `<blank>` below is filled in the Play Console when the app is sent, never in this file. No password, e-mail box or account that is real goes here.

## Before sending, by whoever sends the app

1. Make an account for the review only, with an e-mail box made for it that asks for nothing but its password, and confirm the account.
2. On a Linux computer with Rust and Node 24, start the server and leave it running:

   ```sh
   git clone https://github.com/projectanarchybot/anarchybot && cd anarchybot
   cargo build --locked --bin anarchy-bot --bin fake-cli --bin fake-voice
   (cd web && npm ci && npm run build)
   ANARCHY_WEB=$PWD/web/dist android/ci/reviewer 4317
   ```

3. Open `http://127.0.0.1:4317` on that computer, come in with the code the script printed and sign that server in to the test account.
4. In **People**, invite `Marina` and keep the link for `<invitation>`.

The first device that comes in within 30 minutes of step 3 is let in without the second step. The reviewer comes later and goes through it.

## What to write in the Play Console (App access)

```
This app is a client of the person's own server, reached by signing in to an account. A test account with a test server is running for you.

1. Open the app. E-mail: <test e-mail>. Password: <test password>. Tap "Sign in". The one server of the account opens by itself.
2. Second step: when the app says "Check your e-mail", open <address of the webmail>, enter with <test e-mail> and <password of the e-mail box>, and tap "It was me" in the message. The app then comes in by itself.
3. What to look at:
   - "Nina" and "Tobias" are bots. The server uses an imitated AI, so answers are fixed: type "echo hello" and the bot answers "hello".
   - Report an answer: hold the bot's name above an answer and choose "Report answer".
4. Erase an account: it is offered to members, not to the owner of a server. Open this link in a browser, once, and use Settings, "Erase the account": <invitation>
```

The invitation works once and ends by itself: make another in **People** if it is used.

A password typed wrong many times locks signing in for a while: that is the account protecting itself.
