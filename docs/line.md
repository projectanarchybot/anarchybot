# The line, version 1

How a computer at home is reached from anywhere without opening a port in the router. The computer (the **home**) opens one connection to a **bridge**, and the bridge passes the connections of visitors into it. The bridge never ends the TLS of a visitor: it reads the name in the greeting and passes bytes, so what goes through it is closed to it.

`crates/line` is this document in code, for both sides.

## Names

The service has a domain. The bridge answers at `bridge.<domain>`, and every home that joined an account has a name of one label under the same domain, such as `q4x7.<domain>`. A label is 1 to 63 of `a-z`, `0-9` and `-`, neither starting nor ending in `-`, and is not `bridge`. A home refuses any other name given to it. A name is given to one home and never to another, even after it left.

## The bridge and the visitors

The bridge listens on port 443 and reads the server name of each TLS greeting:

- `bridge.<domain>` with the ALPN `anarchy-line/1` is a line of a home.
- The name of a home with a line up is a visitor of it: the bridge opens a connection inside that line and passes every byte both ways, the greeting included, whatever its ALPN. The certificate of the name is asked with the `tls-alpn-01` validation, which arrives this way too.
- Anything else is closed.

The bridge tells the home the address of each visitor. The home uses it only to limit how often one address may try to get in.

## The connection

TLS 1.3 to `bridge.<domain>:443`, ALPN `anarchy-line/1`. The home checks the certificate of the bridge as any client would. Both sides send frames:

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
{ "type": "welcome", "name": "q4x7.<domain>", "label": "Home", "ticketKey": "<public key>", "time": 1760000000 }
{ "type": "unlinked", "time": 1760000000 }
{ "type": "refused", "reason": "version" }
```

- `welcome`: the home is of an account. `label` is what the person calls this computer there, `ticketKey` checks the tickets of its visitors, and `time` is the clock of the service, in seconds since 1970, so that a home with a wrong clock can still judge tickets. It may be sent again when something in it changes.
- `unlinked`: the home is of no account. It may also arrive later, when the computer is taken out of the account on the site. The home then forgets its name.
- `refused`: then the bridge closes. `reason` is `version`, `proof`, `expired` (the code of joining) or `busy`.

### Joining an account

A home of no account makes a code of 6 characters out of `23456789ABCDEFGHJKMNPQRSTUVWXYZ`, sends

```json
{ "type": "join", "code": "KD74MQ" }
```

and opens `https://<domain>/link#KD74MQ.Zmh6rfhivXdsj8GL` for the person, who signs in there and checks that the site shows the same code. Both go in the fragment of the address, which browsers do not send to servers on their own. Once confirmed, the bridge sends `welcome` on the same line. A code is good for one line and for 10 minutes.

What follows the code is the **mark** of the home's key: the first 12 bytes of the SHA-256 of the 32 bytes of its public key, in base64url without padding (16 characters). The service of the accounts links a code only to a key of that mark. It compares them itself, with the key the bridge says is showing the code, and never takes the word of the bridge for it: so a bridge that was taken cannot link another computer in place of this one. A code that arrives without a mark, such as one typed by hand, is refused, since the bridge knows the code too and nothing else could tell whose it is.

### Leaving

```json
{ "type": "leave" }
```

The bridge takes the home out of the account and answers `unlinked`. From the site it is the `unlinked` alone.

### Where the home is

After `welcome`, and whenever it changes:

```json
{ "type": "reach", "house": "192.168.0.10", "internet": "2001:db8::7" }
```

`house` is the address of the home in its own network, `internet` a public IPv6 address of it; each is left out when there is none. A service may use them to point the name of the home straight at it. It should only publish `internet` after reaching the home there from outside.

### The account at the certificate authority

```json
{ "type": "issuer", "account": "<ACME account URL>", "proof": "<signature>" }
```

`proof` signs `anarchy-line issuer\n` followed by the URL. A service that controls the DNS of the names can publish a CAA record with `accounturi` and `validationmethods=tls-alpn-01`, so that no one else is given a certificate of that name. It should let nobody certify a name until it knows the account: the home waits ten seconds between saying it and asking for the certificate.

## Tickets

A visitor arrives through `https://<name>/enter?ticket=<ticket>`. The service of the accounts makes the ticket after the person signs in:

```
base64url(json) "." base64url(signature)
```

where `json` is `{"home": "<public key of the home>", "id": "<another every time>", "until": <seconds since 1970>, "near": "<city, optional>"}` and the signature is over `anarchy-line ticket\n` followed by the bytes of the JSON, with the key whose public half went in `ticketKey`.

The home takes a ticket of its own key, not past `until` and with no more than 120 seconds left of it, once. A ticket brings a visitor to the door; who gets in is decided by the home, which asks the person on a device already in, or for the code of its window.

## The public records

The domain is of the service, so whoever took it could have an authority certify the name of a home. Every certificate browsers take is written in public logs. A home with a name reads, a few times a day and each at times of its own, what a public search of those logs has for its name, wildcards that cover it included: today the search of Cert Spotter, `GET /v1/issuances?domain=<name>&match_wildcards=true`, a page after another with `after`. It asks for no account, and nothing but the name goes in the request.

The home writes down the SHA-256 of the public key of every certificate it asks for, before asking, and tells its owner when one with another key is there. None of this passes by the bridge.

A service therefore never has a certificate made that covers the name of a home, such as one for `*.<domain>`: a home takes any it did not ask for as someone pretending to be it.
