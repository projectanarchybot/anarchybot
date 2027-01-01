# anarchy — privacy policy

[Português](privacidade.md) · Last change: 2027-01-01

This is the privacy policy of **anarchy**, the Android app (phone and Wear OS watch), the iPhone app and the program they talk to, all of the open source project [anarchy-bot](https://github.com/projectanarchybot/anarchybot).

## The short of it

anarchy is a client of **your own server**: the program runs on a computer that you, or somebody you know, takes care of. The project receives nothing you write, say or show, except what you report ([below](#reporting-an-answer)). The app has no advertising and no analytics library.

## Your account

To come in without typing where your server is, the project's service of accounts keeps your e-mail, your password (only its proof) and which computers are yours. It does not see what goes between your phone and your server. You can delete the account in the site where you made it.

The iPhone app, when you open its settings or it is older than the server, asks Apple's App Store whether there is a newer version of it, saying only which app it is and the country of the phone.

## What stays on your phone

The address of your server and the key of this device's session, your choices (language, theme, lock), what is needed to draw the screens and widgets, and what you wrote while there was no network, until it is sent. The system's backup of the app is off. **Leave this server**, in Settings, forgets it.

## What goes to your server

Only to the server whose address you gave:

- what you write, the files and photos you attach and what you share to the app from other apps;
- what you fill in to link an e-mail or a calendar (address, password), and the e-mails you write on the Mail screen;
- what you say: voice messages and calls. Speech is turned into text by a program on the server itself;
- what the camera sees during a call, only while its button is on. Reading the code of a server with the camera stays on the phone;
- your location, only when a bot asks and you approve that request, rounded to the city, the neighbourhood or the street, as asked;
- what is needed to notify you (the address your notification service gives to this phone).

The connection is encrypted (HTTPS) over the internet. A server on your home network may be reached by plain HTTP; the app refuses plain HTTP to any other address.

Whoever takes care of the server can read what is kept on it. Other people of the same server see the conversations they share with you.

## What goes to the AI

The bots answer through **Claude Code** (Anthropic) or **Codex** (OpenAI), with the account linked on that server. What a bot needs to answer goes from the server to that company, under the terms of that account: your messages, attachments, pictures and what the bot reads to help you (its memory, files, and the e-mail, calendar or pages it was allowed to read).

What you link on the server (e-mail, calendar, other services, Telegram or WhatsApp) receives what your bots send there.

## Google's and other services on the phone

- **Watch.** The phone and the watch talk through Google Play services, which pair them: the invitation to come in, the text of notices and calls that ring, and what you answer.
- **Updates.** The app of the store is updated by Google Play.
- **Notifications.** If you turn them on, they arrive through the notification app you chose (UnifiedPush), encrypted by your server for this phone.
- **Android Auto and the assistant button.** If you use them, what you say goes to your server, as above. As the phone's assistant the app does not read your screen.

## Permissions

Camera (codes, photos, camera of a call), microphone (voice and calls), approximate and precise location (only as above), notifications, exact alarms (alarms you ask a bot for), calls and full-screen notice (a bot calling you), biometrics (lock of the app, checked by the phone). Each is asked when first needed and may be refused.

## The daily signal of a server

A server can tell, once a day, that it exists, without saying whose it is: the version, the system and whether it is the first time of the day, week, month or ever. Today there is no address to receive it, so nothing is sent. How to turn it off: [usage map](../mapa-de-uso.md). The app itself sends no such signal.

## Reporting an answer

In the menu of an answer, **Report answer** sends the answer, the reason you chose, what you wrote and your name to whoever takes care of your server. Once the project has an address to receive them (today it has none, and nothing is sent), the reason and what you write also reach who makes anarchy, without your name or anything that says who you are or which server it is; the bot's answer goes too only if you turn that on in the window. What goes and how to turn it off: [reports](../denuncias.md).

## How long it is kept, and deleting your account

What is on the server stays until somebody of the server removes it.

**In the app:** Settings → **Erase account** (for everybody but whoever takes care of the server). The same is in the settings of the web page of your server.

**Without the app:** open your server in a browser and use the settings, or ask whoever takes care of it to remove you (**People**).

Before erasing, **Download my data** gives you a file with what is yours, which opens without the program. The account is erased 7 days after you ask; until then you only read, your routines and automations stand still and you can change your mind. Your devices, notices, calendars, e-mail and linked services, passwords, card, conversations that are only yours, memory, files and photos go. What you said in conversations with other people stays, without your name, and the folders you shared pass to whoever takes care of the server. An old backup keeps the data until it goes itself; going back to one erases again what was erased.

The record of who entered (the device, whether it was at home or from outside, and what was refused) is kept for 90 days. No network address is kept in it.

Whoever takes care of a server deletes everything by deleting its data folder.

## Children

anarchy is not directed to children.

## Contact

The project's [page of issues](https://github.com/projectanarchybot/anarchybot/issues) (public: write nothing private there). About what is kept on a server, ask whoever takes care of it.
