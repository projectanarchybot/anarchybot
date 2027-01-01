# The line, version 1

How a computer at home is reached from anywhere without opening a port in the router. The computer (the **home**) opens one connection to a **bridge**, and the bridge passes the connections of visitors into it. The bridge never ends the TLS of a visitor: it reads the name in the greeting and passes bytes, so what goes through it is closed to it.

`crates/line` is this document in code, for both sides.

## Names

The service has a domain, `anarchybot.click` in the program as it is shipped; the tests imitate a service of their own, on their own machine. The bridge answers at `bridge.<domain>`, and every home that joined an account has a name of one label under the same domain, such as `q4x7.<domain>`. A label is 1 to 63 of `a-z`, `0-9` and `-`, neither starting nor ending in `-`, and is not `bridge`. A home refuses any other name given to it. A name is given to one home and never to another, even after it left.

## The bridge and the visitors

The bridge listens on port 443, or on 4443 on a machine whose 443 is of other sites, and reads the server name of each TLS greeting:

- `bridge.<domain>` with the ALPN `anarchy-line/1` is a line of a home.
- `<domain>` is the site of the accounts, which answers on the same port.
- The name of a home with a line up is a visitor of it: the bridge opens a connection inside that line and passes every byte both ways, the greeting included, whatever its ALPN.
- Anything else is closed.

The bridge tells the home the address of each visitor. The home uses it only to limit how often one address may try to get in.

## The connection

TLS 1.3 to `bridge.<domain>`, ALPN `anarchy-line/1`. The home dials port 443 and, where no bridge answers there with a good certificate and that ALPN, port 4443 at once; it begins the next time with the one that answered, after a restart too. Nobody is asked for a port. The home checks the certificate of the bridge as any client would. Both sides send frames:

| Field | Size | |
| --- | --- | --- |
| kind | 1 byte | below |
| stream | 4 bytes, big endian | the connection, or 0 for the line itself |
| length | 2 bytes, big endian | at most 16384 |
| payload | `length` bytes | |

| Kind | Name | Stream | Payload |
| --- | --- | --- | --- |
| 0 | Message | 0 | a message, in JSON |
| 1 | Open | new | the address of the visitor, such as `203.0.113.5:49152` or `[2001:db8::1]:49152` |
| 2 | Data | its own | bytes of the connection |
| 3 | Window | its own | 4 bytes, big endian: how many more bytes may be sent to who says it |
| 4 | End | its own | nothing: no more bytes come from who says it |
| 5 | Reset | its own | nothing: the connection is gone, both ways |
| 6 | Ping | 0 | anything, at most 16384 bytes |
| 7 | Pong | 0 | what the Ping carried |

A frame of an unknown kind, too long, or of a stream its kind does not go with ends the line.

### Connections inside the line

Only the bridge opens them, each with a stream number never used before in that line. A side may answer an Open with a Reset when it has no room. A frame of a connection that is gone is dropped.

Each side may send 65536 bytes of a connection before the other grants more with Window. Sending past what was granted, or granting more than 16 MiB ahead, ends the line. The frames of the line go before the bytes of connections, and connections take turns.

End closes one direction, as in TCP. A connection is over when both sides sent End, or when either sends Reset.

### Staying up

The home sends a Ping every 45 seconds; the other side answers with a Pong. A side that hears nothing for 100 seconds lets the line go. A home whose line fell tries again after 1 second, then twice as long each time, up to 5 minutes, each wait shortened by chance by up to half. A line that lasted a minute starts the count again.

A side that is leaving says `bye`: nothing new is opened, what is open ends, and then the connection closes. Who hears it opens nothing more, and closes its end once nothing is open. Who said it goes on writing until the other side closed its end or said `bye` too, so that a connection opened while the `bye` was on its way is answered with a Reset and nobody is left waiting.

## The port of the site

The site of the accounts answers on the **same port** the bridge does: whoever has one at 4443 has both there. That port is the one where the bridge answered with a good certificate and the ALPN of the line.

A home puts it in every address of the site it gives (`/join`, `/link`, `/confirm` and `/sure`, and where the screen says the accounts are): `https://<domain>:4443/...`, and with no port when it is 443. It sends nobody to the site before the bridge answers, since an address with another port is of whatever else is there: while none does, the screen says there is no internet and the home goes on trying. Nobody is shown or asked a port.

The apps find the site the same way, with no line: `https://<domain>` first and, where no answer of the service comes from there (no certificate of the domain, or not an answer of the table of the apps below), `https://<domain>:4443`. An app keeps the one that answered and begins there the next time, going back to the other when it stops answering.

## Messages

Every message is an object with a `type`.

### Who the home is

The home has an Ed25519 key, made on it, that never leaves it. Its first message is:

```json
{ "type": "hello", "version": 1, "key": "<public key>", "proof": "<signature>" }
```

`proof` signs `anarchy-line hello\n` followed by 32 bytes that the TLS session of the line exports with the label `EXPORTER-anarchy-line` and no context (RFC 8446, section 7.5). Who sees the line cannot use the proof in another one. Keys and signatures are written in base64url without padding.

The bridge answers with one of:

```json
{ "type": "welcome", "name": "q4x7.<domain>", "label": "Home", "port": 4443, "ticketKey": "<public key>", "time": 1760000000 }
{ "type": "unlinked", "time": 1760000000 }
{ "type": "refused", "reason": "version" }
```

- `welcome`: the home is of an account. `label` is what the person calls this computer there, `port` is where the bridge takes its visitors (443 when left out), which every address of the name then carries, `ticketKey` checks the tickets of its visitors and never changes while the home is of that account, and `time` is the clock of the service, in seconds since 1970, so that a home with a wrong clock can still judge tickets. It may be sent again when something in it changes. A home keeps the `ticketKey` of the day it joined, and closes a line that brings another: a bridge that was taken would bring its own, to let anybody in. A service that loses that key has every computer join again. A home no person asked to join takes no `welcome` either: it answers `leave`, and asks for anything else only after the `unlinked` that comes of it.
- `unlinked`: the home is of no account. It may also arrive later, when the computer is taken out of the account on the site. The home then forgets its name.
- `refused`: then the bridge closes. `reason` is `version`, `proof`, `expired` (what a joining was asked with) or `busy`.

### Joining an account

The person signs in on the site and does nothing else. There are two ways, by where the home is.

**With a browser on the same computer.** A page of the home, open on that computer and already in, asks it to join. The home makes a **secret** of 32 random bytes, keeps it for that page alone, and sends the browser to

```
https://<domain>/join#<mark>.<challenge>.<back>
```

`mark` is the first 12 bytes of the SHA-256 of the 32 bytes of the public key of the home, `challenge` is the SHA-256 of the 32 bytes of the secret (not of how they are written), both in base64url without padding, and `back` is `localhost` or `127.0.0.1`, a colon and the port the page of the home is at. All of it goes in the fragment, which browsers do not send to servers on their own. The site takes no other `back`: it never sends anybody to an address that is not of their own computer.

Once the person is in the account, the site makes a **grant**: random, good once and for two minutes, tied to the account, the mark and the challenge. It sends the browser to `http://<back>/#/joined/<grant>`, and the page that asked takes it to the home, which sends

```json
{ "type": "join", "grant": "<grant>", "secret": "<the secret>" }
```

The service, never the bridge, checks that the grant is good, that the secret is that of its challenge, and that the key of the line is that of its mark. Then `welcome` comes on the same line; anything else is `refused` with `expired`.

- A link somebody sends brings their computer into nobody's account: the grant goes to the computer of who opened it, where no page asked for one, or asked with another secret.
- Who sees the link or the grant cannot use either without the secret, which only leaves the home inside the line.
- A bridge that was taken sees the grant and the secret together, once, and has no home of that mark to use them with.

The site always says whose account it is before going on, even of who is already in, and `welcome` carries `"account"`, the e-mail of it with its middle left out, for the home to show: in a browser left in the account of somebody else, a home would otherwise be theirs without anybody seeing it.

A home takes a grant only from the page it made the secret for, and forgets the secret at the first answer, at another joining, or after 15 minutes.

**From a terminal, on a server with no browser.** The home makes a code of 6 characters out of `23456789ABCDEFGHJKMNPQRSTUVWXYZ`, sends

```json
{ "type": "join", "code": "KD74MQ" }
```

and prints `https://<domain>/link#KD74MQ.<mark>`. Whoever opens it signs in and checks that the site shows the code the terminal does, since here the browser and the home are apart and nothing else ties them. A code is good for one line and for 10 minutes. The service links it only to a key of that mark, comparing them itself with the key the bridge says is showing the code; a code without a mark is refused, since the bridge knows the code too. No page of the home shows a code: this way is of the terminal alone.

### Leaving

```json
{ "type": "leave" }
```

The bridge takes the home out of the account and answers `unlinked`. From the site it is the `unlinked` alone.

### Where the home is

After `welcome`, and whenever it changes:

```json
{ "type": "reach", "house": "192.168.0.10", "housePort": 4318, "internet": "2001:db8::7" }
```

`program`, sent only to a service whose `welcome` says `servers`, is the version of the program there.

`house` is the address of the home in its own network, `internet` a public IPv6 address of it; each is left out when there is none. `housePort` is where the home answers there with the certificate of its name, and is left out when it does not. A service may use them to point the name of the home straight at it. It should only publish `internet` after reaching the home there from outside. `house` is told only to the apps of the account, which try it first and go on only if the certificate there is that of the name: at home the bytes do not leave it, and an address of another network reaches nobody.

### The servers of an account

A service that says `"servers": true` in `welcome` answers what follows. A home sends none of it to one that does not, since a message a bridge does not know ends the line.

```json
{ "type": "servers" }
{ "type": "serversAre", "list": [{ "name": "b2.<domain>", "label": "Loja", "port": 443, "online": true, "seenAt": 1760000000, "program": "1.4.0" }] }
```

The list is of the other homes of the same account: never the one that asks, never one of another account.

```json
{ "type": "introduce", "to": "b2.<domain>" }
{ "type": "introduced", "to": "b2.<domain>", "pass": "<pass>" }
```

The pass lets the home that asked come to that one. It is written as a ticket, with `{ "home": "<key of the target>", "from": "<key of who asked>", "id", "until" }`, signed over `anarchy-line pass\n` with the key of the tickets, and lives no more than 60 seconds. `pass` is left out when the name is not of this account. A pass opens no screen and is never a ticket.

The home that brings a pass also signs it with its own key over `anarchy-line bearer\n`, and the target checks both: who saw a pass cannot use it. It connects through the bridge, as a visitor of the name, and checks the certificate of the name: what passes between the two is closed to the service. A home takes a pass only while it takes getting in by e-mail (`sure`): one whose person does not want the service to let anybody in takes no pass either.

#### Copies kept by another of them

The person chooses by its name the home that keeps the copies of theirs, and the two agree by themselves. The home that asks comes with a pass, as above, to `POST /peer/copies/hello`, and the other signs that pass with its own key over `anarchy-line keeper\n`: the asker checks it against the key the pass names, keeps that key, and from then on sends nothing to a home of that name that shows another, unless its owner, in the program and never asked by a bot or by the other home, confirms that it is theirs; the new key then takes the place of the old for that name alone. With a second pass it then sends what its copies are locked with to `POST /peer/copies`, inside that same connection, so the bridge and the service never see it; both keep it. The copies go locked to `/copies`, asked with a key made from that one, which is therefore all that is needed to bring them back. A home that already keeps the copies of another says no until its owner stops that. What remains to trust is that the service, which makes the list and the passes, names the right home the first time.

```json
{ "type": "invite" }
{ "type": "invited", "word": "<word>", "seconds": 600 }
{ "type": "join", "invite": "<word>" }
```

A word puts one new computer in the account of the home that asked for it. It is good once and for no more than 10 minutes, and `join` with it is answered with `welcome`, or `refused` with `expired`.

### A copy brought to an empty home

A home with no bot may ask another home of the account for the copy it keeps, also when the home that made it is gone. It comes with a pass to `POST /peer/copies/held`, which answers with the name of the home the copy is of and its date, and nothing else; then, when the person chooses it, to `POST /peer/copies/ask`, which gives back a secret of that asking. The keeper puts the asking before its owner, on the screens already in, with the name of who asks. Only an owner's yes there, never a bot's and never the other home's, lets `POST /peer/copies/take` answer that secret with what the copies are locked with, for an hour and inside the connection between the two homes. An asking waits 15 minutes, and one waits at a time.

Once the copy arrived whole and opens, and while the new home still has no bot, it says so with the same secret to `POST /peer/copies/taken`. The keeper then takes its next copies from it instead of the home they were of, which the owner read before saying yes. A refused asking, or a copy cut short or that does not open, changes nothing. The key of the copies stays the same, so that the copies already kept still open: a home of before that is still on keeps that key.

So two things are needed, and neither is enough alone. The account has the new home in it: that is the pass, which a home takes only while it takes getting in by e-mail. And the owner of the keeper says yes as someone who got in to it, by one of the three ways of "Who gets in", which include "it is me" in the e-mail. The copy itself then goes by `/copies` as it always did, and takes the place of the database of the new home only at a start of it, which is refused once it has a bot. The service can make a pass for a home of its own: it still needs the yes, which it can only give by letting itself in to the keeper, as it already could there (see "Who gets in"); a person who turns `sure` off has neither.

## The certificate

The home asks an authority for the certificate of its own name, with a key that never leaves it, by the `dns-01` validation: it needs no port, so it is the same wherever the bridge is. It says first which account it has there:

```json
{ "type": "issuer", "account": "<ACME account URL>", "proof": "<signature>" }
```

`proof` signs `anarchy-line issuer\n` followed by the URL. The service keeps it, and lets no name be certified by a line whose home did not say it. The domain has a CAA record that allows one authority, by `dns-01` alone and with no wildcard, so that whoever answers at the port 80 or 443 of the bridge's machine is given no certificate of a home. A service with a DNS of its own may also publish one for each name, with that `accounturi`. Then

```json
{ "type": "certify", "value": "<the digest of the challenge, 43 characters of base64url>", "proof": "<signature>" }
{ "type": "certifying", "value": "<the same>" }
{ "type": "certified" }
```

The `proof` of `certify` is required, and signs `anarchy-line certify\n` followed by the name of the home (as in `welcome`, with no port), `\n` and the value. Whoever writes the DNS checks it with the key it has of the home of that name, so that a bridge that was taken can have no value put at the name of a home but one that home asked for.

The home sends `certify`; the bridge answers `certifying` once every name server of the domain gives that value at `_acme-challenge.<name>`, the name of that line and never one the home says; the home tells the authority to look, and sends `certified` when it is over, however it went. One value stands at a time for each name, and none for more than 10 minutes. A value that is not 43 characters of base64url, or a proof that does not hold, ends the line.

## Tickets

A visitor arrives through `https://<name>/enter?ticket=<ticket>`. The service of the accounts makes the ticket after the person signs in:

```
base64url(json) "." base64url(signature)
```

where `json` is `{"home": "<public key of the home>", "id": "<another every time>", "until": <seconds since 1970>, "near": "<city, optional>", "sure": <true, only as said below>}` and the signature is over `anarchy-line ticket\n` followed by the bytes of the JSON, with the key whose public half went in `ticketKey`.

The home takes a ticket of its own key, not past `until` and with no more than 120 seconds left of it, once. A ticket brings a visitor to the door; who gets in is decided by the home, as said below.

### Who gets in

Nobody ever has to touch the computer of the home, which may have no screen. A visitor with a good ticket gets in in one of three ways, whichever comes first:

- **It is the first.** A home that has just joined takes the first visitor without asking anybody, once, within 30 minutes of the joining: that is the telephone of who installed it. The time ends at that visitor, at a visitor the person says is not them, and when the program starts again.
- **By the e-mail of the account.** As soon as a visitor waits, the site sends an e-mail that says which device, near where and into which computer, with a link to a page of the site with "it is me" and "it is not me". Opening the link is not enough, since programs that check e-mails open links too. Once the person says it is them, the site gives that same browser or app, and no other, a second ticket with `"sure": true` in its JSON, with which it gets in at once. The page is good once and for 15 minutes; "it is not me" ends the session of that device in the account and offers to change the password. An app asks for that second ticket itself. A browser cannot: while it waits it is on a page of the home, where the site cannot reach it. So the door says where on the site it goes for it, `https://<domain>/sure#<mark>`, which the page opens in another tab while the first one goes on asking. The site goes on only with the mark of a home of that account, sends the e-mail, and once the person says it is them sends that browser to `https://<name>/enter?ticket=<ticket>` with the second ticket.
- **On a device already in**, with a touch on the notice.

The devices already in are always told who got in, with a way to take it back. So who holds both the password and the e-mail of the account gets in, as with any account, and the service could let itself in: a person who does not want that turns `sure` off for their home, on it, and is left with the other two ways.

### The person, again

Some of what a home does asks whether the person is really there, such as opening a terminal. The page asks the home, which makes a secret for that page and that action, and goes to `https://<domain>/confirm#<mark>.<challenge>.<back>`, where `back` may here also be the name of the home and its port. The site goes on only with the mark of a home of that account, and only back to that computer or to the name of that very home. The site asks for the password even of who is already in, and sends the browser back to `/#/confirmed/<confirmation>`: written as a ticket, with `"of": "<challenge>"` in the JSON in the place of `near`, no more than 60 seconds long, and signed over `anarchy-line confirm\n` in the place of `anarchy-line ticket\n`. So neither passes for the other. The home takes it once, from the page that asked, for the action it was asked for.

## The apps

The app of a telephone has the e-mail and the password typed in it and speaks with the site, in JSON over HTTPS, with no cookies. What fails answers `{ "error": "<word>" }` with a status that is not of success; the words are those of the site.

| Asked | With | Answered |
| --- | --- | --- |
| `POST /api/app/sign-in` | `{ "email", "password", "device": "Android phone" }` | `{ "token" }` |
| `POST /api/app/sign-out` | the token | nothing |
| `GET /api/app/computers` | the token | `{ "computers": [{ "id", "label", "address", "online", "seenAt", "house"? }] }` |
| `POST /api/app/ticket` | the token, `{ "id" }` | `{ "ticket" }` |
| `POST /api/app/sure` | the token, `{ "id" }` | `{ "ticket" }` once the person said in the e-mail that it is them, `{ "waits": true }` until then; the first asking sends the e-mail |
| `POST /api/app/confirm` | the token, `{ "id", "password", "of" }` | `{ "confirmation" }` |

The token goes in `Authorization: Bearer`, is random, is kept by the site only as its hash, and is one of the devices of the account, which the person may end there. The app keeps it, and never the password, in the safe of the telephone. `address` is `https://<name>`, with the port when it is not 443, and `house` the address and port in its own network.

The app sends the ticket in the body of `POST <address>/enter`, `{ "ticket" }` with `Content-Type: application/json`, and not in an address, which is written in more places. The home answers how it stands at the door, and the app asks again until it is in, as the browser does, with `GET <address>/session` and the cookie it was given. Who is in is answered 204 with the cookie of the device; who is not, 401 and

```json
{ "door": "account", "arrival": "waiting", "computer": "Home", "site": "https://<domain>/", "sure": "https://<domain>/sure#<mark>" }
```

`arrival` is `waiting`, `refused` or `none` (nobody waits: the ticket was not good, or it took more than 5 minutes). `sure` is left out when the home takes no confirmation by e-mail, and then nobody is asked for one. Once in, it holds the key of a device of the home, and needs the site no more to come back.

## The public records

The domain is of the service, so whoever took it could have an authority certify the name of a home. Every certificate browsers take is written in public logs. A home with a name reads, a few times a day and each at times of its own, what a public search of those logs has for its name, wildcards that cover it included: today the search of Cert Spotter, `GET /v1/issuances?domain=<name>&match_wildcards=true`, a page after another with `after`. It asks for no account, and nothing but the name goes in the request.

The home writes down the SHA-256 of the public key of every certificate it asks for, before asking, and tells its owner when one with another key is there. None of this passes by the bridge.

A service therefore never has a certificate made that covers the name of a home, such as one for `*.<domain>`: a home takes any it did not ask for as someone pretending to be it.

## Going out by another home

A person with two homes in one account, say a server in a data centre and a computer in their house, may have the browser of a bot of the first go out by the internet of the second. The second **lends** its internet only after its owner turned that on, there. Nothing of it is typed: the homes learn of each other from the service.

### What the service tells

A home that lends says `"lends": true` in its `reach`, and drops the field when it no longer does. A service that knows of it puts in every `welcome` of the account:

- `homes`: the list of the **other** homes of the account, written as a ticket is (`base64url(json) "." base64url(signature)`, signed with the key of `ticketKey` over `anarchy-line homes\n` followed by the bytes of the JSON), where `json` is `{"home": "<public key of who is told>", "made": <seconds since 1970>, "homes": [{"key": "<public key>", "name": "q4x7.<domain>", "port": 443, "label": "Casa", "lends": true}]}`. It is at most 14 KiB, and is sent again whenever it changes.
- `from`: the address the bridge sees the home come from.

A home takes a list only when it is signed with the key of the day it joined, is for its own key and was made no earlier than the last it took. So a bridge that was taken can neither put a home in an account nor bring one back that left it. A service that knows nothing of this leaves both fields out, and then no home offers another anything; a home that knows nothing of it ignores them.

### The connection

The home that asks connects to the name of the home that lends, at its port, as a visitor does: through the bridge, or straight to it. It speaks TLS 1.3 with the ALPN `anarchy-way/1` and checks the certificate of the name. The bridge passes the bytes like those of any visitor: it can neither read nor change them, nor learn where they go. A home that does not speak it refuses the greeting, or answers with another protocol, and is left alone.

Inside, both sides send the frames of the line. The home that asks is the one that opens connections here. Its first message is a `hello`, whose `proof` signs `anarchy-line way\n` followed by 32 bytes that this TLS session exports with the label `EXPORTER-anarchy-line`. The home that lends answers with its own `hello`, signed over `anarchy-line lend\n` and the same bytes, so that each knows the other by the keys of the list, or with `refused`: `proof` for a key that is not in its list, `off` while it does not lend, `over` when what it lends a month is used up.

Each connection opened begins with the place wanted, `host:port` and a line feed, with `host` as it is written in an address. The home answers one byte, and after `0` every byte goes both ways:

| Byte | Meaning |
| --- | --- |
| 0 | Connected |
| 1 | This home opens no such place |
| 2 | The place did not answer |
| 3 | What is lent this month is used up |

The visitor of an Open frame here means nothing, and is `0.0.0.0:0`.

### What a home never opens

Only the home decides, and trusts nothing it is told. It resolves the name itself, once, and connects only to the addresses it checked, so that a name that changes in the middle reaches nothing. It opens ports 80 and 443 alone, and refuses a name when any address of it is not of the public internet (loopback, private, link-local, carrier, IPv6 unique local and the like), is one of its own, is in the same /64 of IPv6 as its own, or is the one the bridge sees it come from; and it refuses its own names.

It bounds how many connections are open at once and how many bytes pass a month, and sends no faster than a pace that leaves the house its connection. Turning lending off cuts at once what is open. Of who used it, it keeps the computer, when and how much: never a site.
