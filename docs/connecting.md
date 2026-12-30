# How NoCarrier calls a board

For who runs a board or writes its software. A member needs none of this.

A packet opened by hand needs nothing special: any QWK or QWKE packet will do. Get and Send reaches a board in one of two ways.

## FTP

The board has the member's packet as `CODE.qwk` in the root of its FTP server, and takes `CODE.rep` there. `CODE` is the short name from
`CONTROL.DAT`. The member signs in with their own name and password.

- One sign in for each call: the replies go in one file, then the packet is fetched, then goodbye. A password is never tried a second time by itself.
- `AUTH TLS`, TLS from the first word (port 990), or no protection when the member chose that. The name and password go only after the board has shown its
  certificate. The member is asked once about one that nobody vouches for, and another one later stops the call. RSA keys from 1024 bits are taken from
  a certificate the member said yes to.
- `EPSV` or `PASV`, or `EPRT` or `PORT` when the member chose active.
- A 550 for the packet means there is nothing new. So does a packet with no messages.
- A packet is kept as it came until all in it is stored, as many boards throw theirs away once it was sent.
- FTP does not say what became of each reply: what the board took counts as sent. When the line breaks before the board has said so, NoCarrier asks the
  member before it sends the same replies again.

## The web, as Reframe does it

Reframe is a community server, https://reframe.foo. Any other board may do the same: this is all of it.

The board shows the member one line to paste, such as `https://bbs.example/mailer#ABCD2345`. The part after the # is a code that works once and for a short
time. The path may be longer, but ends in `/mailer`. NoCarrier takes https, or plain http to this computer or a home address in numbers, after a warning. It follows no redirect.

The program swaps the code for a key of its own, and sends that in `Authorization: Bearer`. It never has the password. Questions and answers are JSON, but
for the packet and the file of replies. An answer other than 200 has `{"detail": "words for the member"}`.

| Address | Sent | Answer |
|---|---|---|
| `GET /mailer` | nothing, no key | `mailer` (1, the version of this agreement), `name`, `packet` (the short name of its packets) |
| `POST /mailer/connect` | `code`, `program`, `computer`, no key | `member`, `name`, `location`, `sysop`, `packet`, `mark` (what is fetched counts as read there too) and `key`. With `look` true there is no key, and the code still works |
| `POST /mailer/get` | `everything` and `back` (below) | the packet. `X-Count` is how many messages, `X-Left` how many wait after it, `X-Packet` its name |
| `POST /mailer/have` | `packet`, the name | `{}`. Now it counts as fetched. 409 when that is not the one waiting |
| `POST /mailer/send` | the `.REP` file | `replies`, one for each in the file and in its order: `state` (`posted`, `waiting` for approval, `again` when it had it, `refused`), and `why` for one that was refused. 400 when the file is no good, and then nothing is posted |
| `POST /mailer/leave` | nothing | `{}`, and the key is gone |

- 401 with a `detail`: the key is not known there now. 403: not now, and why. 429: too many tries.
- With nothing new, `get` gives a packet with the areas and no messages, and there is nothing to `have`.
- A packet that was not said to be had comes again under the same name.
- `send` has to know a reply it has had, as NoCarrier sends the same file again when the line broke before the answer.

**`everything`** asks also for what the member has read there and what they wrote, from the last days. Those messages have `Read: true` in `HEADERS.DAT`, and come
in as read. A board that does this says so with `X-Everything: true`. **`back`** asks it to start again from that many days back, whatever was fetched before.
NoCarrier sends it until an answer has had that header, and again after a new connection. A board that knows neither word can pass over both.

**Every letter there is.** These packets are in UTF-8. In `HEADERS.DAT` each message has `Utf8: true`, and `To`, `Sender` and `Subject` whole. Its lines end with LF and not
the byte 227, which is the first byte of many letters in UTF-8. The replies come the same way: a `HEADERS.DAT` in the `.REP`, with `[offset]` in hexadecimal, `Utf8: true`, `To` and `Subject`.

## AREATREE.DAT

QWK gives an area a number and a name and nothing else, so a long list loses its tree. A packet may have this file to give it back, whichever way it came.
UTF-8, a row for each area in the order of the tree, the parts of a row separated by a tab (`<TAB>` here):

```
12<TAB>FidoNet<TAB>AMIGA
7<TAB>General Discussion
WEB<TAB>12<TAB>https://bbs.example/messages/fidonet/amiga
POST<TAB>https://bbs.example/message/{id}
```

- An area's number, the titles of the areas it is in from the top down, then its own title.
- `WEB`: an area's number and its page on the web. `POST`: where a message's page is, with its number in place of `{id}`. Both may be left out.
- A row of another kind is passed over.