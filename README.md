# NoCarrier

An offline mailer for BBS callers, from [Reframe](https://reframe.foo). Fetch your messages, hang up, read and answer in your own time, and send your
replies with the next call. It is for Windows and Linux, free, and open source.

![Reading a thread](docs/pictures/reading.png)

It works with any board that makes QWK packets. On a Reframe board, or one that gives its packets out by FTP, one button does the whole call:
**Get and Send**.

> This is a beta, so back up your messages now and then: [how to do that](#back-up-your-messages).

## What it does

- Opens `.QWK`, `.QW0` to `.QW9` and `.ZIP` packets: from the button, dropped on the window, or by double-click. Every board is kept apart, and a message that is
  already here is not added again.
- Threads or a flat list, in three layouts, with panes you can size and put away.
- Mail to you from every board in one place, starred messages, and each board's welcome, news and bulletins.
- ANSI pictures in a PC font, and QWKE, CP437, Latin-1 and UTF-8 messages.
- Searches everything you have.
- Keeps the newest 500 messages of each area, or as many as you like, for as many days as you like. Or only the last packet, or everything. Starred and private
  messages always stay.
- Replies, private replies, new messages and forwarding, with quoting, drafts, an outbox, a signature and taglines. While you type it shows which letters the
  board has not got, and what they become.
- Nothing is lost or posted twice without a word when the line breaks.

| ANSI art | Writing a reply |
|---|---|
| ![ANSI art in a message](docs/pictures/ansi.png) | ![Writing a reply](docs/pictures/writing.png) |

The boards and people in the pictures are made up.

## Install

You need 64-bit Windows 10 (1709 or later) or 11, or a 64-bit Linux like Ubuntu 24.04 or Mint 22. The installers are on the [Releases page](../../releases).

**Windows:** run `NoCarrier_X_x64-setup.exe`. It is not signed yet, so Windows may say it protected your PC. If you got the file from this project's own Releases page,
choose More info, then Run anyway.

**Linux:** in the folder you saved it to,

```sh
sudo apt install ./nocarrier_X_amd64.deb
```

X is the version.

## Use

**With packets by hand:** download a packet from your board and open it with **Open packet**. When you have answered, **Save replies** makes a `.REP` file to upload there.

**With one button:** choose **Connect a board** at the bottom left.

- *Reframe:* on the board's web site open Account, Offline mail, and make a code. Paste the line it gives you. NoCarrier never has your password.
- *FTP:* the board's address, and your name and password there. The board has to give out QWK packets by FTP: its SysOp can tell you. Tried with Synchronet 3.22a and
  Mystic 1.12 A48.

## Your mail and your passwords

- NoCarrier goes on the network only to call the boards you connected, when you press Get and Send, or when it starts if you tick that in Settings. It has no accounts,
  counts nothing and sends nothing home. A web address in a message opens in your browser, after you say yes.
- A board's key or password is in Windows Credential Manager or the Linux desktop's keyring, and nowhere else.
- FTP without protection sends your password so that others on the way can read it. NoCarrier says so before it does that.

## Back up your messages

Your messages, drafts and signature are in one file on your computer. Close NoCarrier, then copy that file somewhere safe. To go back to it, close NoCarrier and
put the copy in its place.

- Windows: `%LOCALAPPDATA%\foo.reframe.nocarrier\nocarrier.sqlite3`
- Linux: `~/.local/share/foo.reframe.nocarrier/nocarrier.sqlite3`

Keys and passwords for your boards are not in it, nor how you set up the window. On another computer you connect to your boards again.

## Something wrong?

Open an issue. Say which version you have (it is at the bottom left), Windows or Linux, and which board software. **Don't attach a packet of your own:** it has
other people's messages in it, and private ones. The names of the files inside it, and what you saw, are a good start.

For a fault that puts somebody's mail or password at risk, please use *Report a vulnerability* on the Security tab instead, which is private.

## Build it

You need [Rust](https://rustup.rs), and the Tauri command (`cargo install tauri-cli --locked`). On Linux also
`libwebkit2gtk-4.1-dev build-essential libssl-dev librsvg2-dev`.

```sh
cargo tauri build
```

The installer lands in `target/release/bundle`. There is no bundler and nothing to fetch for the page: `ui/` is plain web files.

The tests:

```sh
cargo test --workspace
node --test tests
```

On Windows, `tools\trial.ps1 -Out FOLDER` also uses the whole window by script, in a Chrome with no screen, and takes a picture of each. It needs Python for the made-up packets.

Everything in the tests is made up, and so are the certificate and key in `core/examples/made_up`, which open nothing. Tests marked `ignored` need a real board,
or go on the internet.

| Where | What |
|---|---|
| `core/` | All that has to do with mail, with no window: packets in and replies out (`qwk.rs`), the messages in SQLite (`store.rs`), calls to a board (`line.rs`, `ftp.rs`), ANSI, letters and threads |
| `src-tauri/` | The program round it: windows, files, the network, and where keys are kept |
| `ui/` | The page |
| `docs/connecting.md` | What NoCarrier and a board say to each other, for who writes board software |
| `tools/` | The trial, the made-up packets, the icon, and `notices.py`, which writes `THIRD-PARTY.txt` |

Every packet is taken as hostile: it is read in memory with limits, no name in it is used as a path, and its text only reaches the page as text.

NoCarrier was made with Claude, Anthropic's AI.

## Licence

MIT: see [LICENSE](LICENSE). The crates and fonts inside have licences of their own, all in [THIRD-PARTY.txt](THIRD-PARTY.txt). The fonts are Jersey 10 and Cascadia Mono
(SIL Open Font Licence), and [IBM VGA 8x16 by VileR](https://int10h.org/oldschool-pc-fonts/) (CC BY-SA 4.0). They are in `ui/fonts`, and MIT does not cover them.