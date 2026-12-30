"""Makes packets of made-up mail to try the window with: OLDMILL.QWK, OLDMILL.QW1 (the next one, with some of the same
messages), HARBOUR.QWK (a plain old board: no long names, no TOREADER.EXT), MILLROAD.QWK and MILLROAD.QW1 (another board that calls itself
OLDMILL for short; in QW2 and QW3 it has other SysOps) GALLERY.QWK (its areas in a tree, as Reframe sends it), CANAL.QWK (by hand from the
board the trial can call, with another SysOp), LONG.QWK (lines as long as their paragraphs, as Reframe sends them over the line) and SPITE.QWK (what somebody might post to do harm).

    python tools/demo-packets.py FOLDER

The boards, the people and what they say are invented.
"""
import io
import re
import struct
import sys
import zipfile
from datetime import datetime, timedelta
from pathlib import Path

ESC = "\x1b["


def field(value: str, size: int) -> bytes:
    return value.encode("cp437", "replace")[:size].ljust(size)


def message(number, area, when, to, sender, subject, body, reply=0, private=False, long_names=True) -> bytes:
    top = "".join(f"{k}: {v}\n" for k, v in (("To", to), ("From", sender), ("Subject", subject)) if long_names and len(v) > 25)
    text = ((top + "\n" if top else "") + body + "\n").encode("cp437", "replace").replace(b"\n", b"\xe3")
    blocks = 1 + -(-len(text) // 128)
    head = (b"+" if private else b" ") + field(str(number), 7) + field(when.strftime("%m-%d-%y%H:%M"), 13) + field(to, 25) + field(sender, 25)
    head += field(subject, 25) + b" " * 12 + field(str(reply or ""), 8) + field(str(blocks), 6) + b"\xe1" + struct.pack("<H", area) + b"   "
    return head + text.ljust((blocks - 1) * 128)


def packet(code, name, town, sysop, member, areas, flags, mail, long_names=True, pages=(), tree="") -> bytes:
    rows = [name, town, "", f"{sysop}, Sysop", f"00000,{code}", "12-29-2026,08:00:00", member, "", "0", str(len(mail)), str(len(areas) - 1)]
    for number, title in areas:
        rows += [str(number), title]
    files = {"CONTROL.DAT": "\r\n".join(rows + ["HELLO", "NEWS", "GOODBYE", ""]).encode("cp437"),
             "MESSAGES.DAT": "Made up for NoCarrier".encode().ljust(128) + b"".join(message(*m[:7], **m[7], long_names=long_names) for m in mail)}
    if flags:
        files["TOREADER.EXT"] = "\r\n".join([f"AREA {n} a{f}" for n, f in flags] + ["BULL BLT-1.1 House rules"]).encode() + b"\r\n"
    files.update((file, text.replace("\n", "\r\n").encode("cp437")) for file, text in pages)
    if tree:
        files["AREATREE.DAT"] = tree.replace("\n", "\r\n").encode()
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zf:
        for file, data in files.items():
            zf.writestr(file, data)
    return out.getvalue()


def picture() -> str:
    """A water mill at night, in the PC's sixteen colours."""
    def c(*codes):
        return ESC + ";".join(map(str, codes)) + "m"
    sky, star, moon, roof, wall, lit, wheel, water, bank = c(0, 36), c(0, 1, 37), c(0, 1, 33), c(0, 31), c(0, 33), c(0, 1, 33), c(0, 1, 30), c(0, 1, 36), c(0, 32)
    rows = [
        f"{sky}╔════════════════════════════════════════════════════════════╗",
        f"{sky}║ {star}·          .              *                 .        {moon}▄██▄  {sky} ║",
        f"{sky}║      {star}.             *                 ·               {moon}▐████▌ {sky} ║",
        f"{sky}║  {star}*          {roof}▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄         {star}.             {moon} ▀██▀  {sky} ║",
        f"{sky}║            {roof}▄█████████████████▄   {star}.                      *   {sky}║",
        f"{sky}║ {star}  .      {roof}▄█████████████████████▄          {star}·                {sky}║",
        f"{sky}║          {wall} ▓▓▓{lit}▄▄{wall}▓▓▓▓▓{lit}▄▄{wall}▓▓▓▓▓▓▓   {wheel}▄▀▀▀▄                    {sky}║",
        f"{sky}║          {wall} ▓▓▓{lit}██{wall}▓▓▓▓▓{lit}██{wall}▓▓▓▓▓▓▓ {wheel}▄▀ \\│/ ▀▄                  {sky}║",
        f"{sky}║          {wall} ▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒{wheel}▄█ ──┼── █                  {sky}║",
        f"{sky}║          {wall} ▒▒▒▒▒{c(0, 31)}██{wall}▒▒▒▒▒▒▒▒▒▒▒▒ {wheel}▀▄ /│\\ ▄▀                  {sky}║",
        f"{sky}║ {bank}▄▄▄▄▄▄▄▄▄{wall}░░░░░░{c(0, 31)}██{wall}░░░░░░░░░░░░   {wheel}▀▄▄▄▀{bank} ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄ {sky}║",
        f"{sky}║ {bank}█████████████████████████████{water}▒▒░░▒▒▓▓▒▒░░{bank}█████████████████ {sky}║",
        f"{sky}║ {water}░░▒▒▓▓▒▒░░░░▒▒▒▒░░▒▒▓▓▓▓▒▒░░░░▒▒▓▓▒▒░░▒▒░░░░▒▒▓▓▒▒░░▒▒▒▒░░ {sky}║",
        f"{sky}╚════════════════════════════════════════════════════════════╝",
        "",
        f"{c(0, 1, 37)}      T H E   O L D   M I L L   {c(0, 36)}· always turning, sometimes working",
        ESC + "0m",
        "Drawn on the train. Comments welcome, kind ones first.",
        "",
        "Wren",
    ]
    # the right hand side of the frame stands straight, whatever is drawn before it
    frame = lambda row: re.sub(r" *" + re.escape(sky) + r" *\u2551$", "", row)
    framed = [frame(r) + " " * (61 - len(re.sub(r"\x1b\[[\d;]*m", "", frame(r)))) + sky + "\u2551" if n in range(1, 13) else r for n, r in enumerate(rows)]
    return "\n".join(framed)


def old_mill(next_one=False) -> bytes:
    day = datetime(2026, 12, 26, 9, 12)

    def at(days, hours=0, minutes=0):
        return day + timedelta(days=days, hours=hours, minutes=minutes)
    ann = "Ann Example"
    mail = [
        (2101, 0, at(0, 1), ann, "Miller", "Your account", "Hello Ann,\n\nYour time limit is 90 minutes a day now. Say if it is not enough.\n\nThe Miller", dict(private=True)),
        (2102, 0, at(1, 4, 20), ann, "Corin Tarn", "That modem you were after", "Ann,\n\nI found it in the loft, with its power supply and the manual. It answers to\nATZ, which is more than I do before nine.\n\nYours for the postage. Shall I bring it to the Thursday chat, or post it?\n\nCorin", dict(private=True)),
        (2110, 1, at(0, 2), "All", "Wren", "What are you all reading over the holidays?", "I have finished the pile by the bed and I am looking for the next one.\nFiction for choice, but nothing with a map at the front.", {}),
        (2111, 1, at(0, 3, 5), "Wren", "Corin Tarn", "Re: What are you all reading over the holidays?", "-=> Wren wrote to All <=-\n\n Wr> Fiction for choice, but nothing with a map at the front.\n\nThat rules out half my shelves. Try the one about the lighthouse keeper: it is\nshort, and nobody in it has a sword.\n\n--- MillMail 2.1", dict(reply=2110)),
        (2112, 1, at(0, 5, 44), "Corin Tarn", "Wren", "Re: What are you all reading over the holidays?", "-=> Corin Tarn wrote to Wren <=-\n\n CT> Try the one about the lighthouse keeper\n\nOrdered. If there turns out to be a sword I shall want a word.", dict(reply=2111)),
        (2113, 1, at(1, 0, 12), "Wren", "somebody_with_a_long_name@lemmy.example", "Re: What are you all reading over the holidays?", "Seconded. I read it in one evening, with the line down and the kettle on.", dict(reply=2112)),
        (2114, 1, at(1, 2, 30), "Wren", "Miller", "Re: What are you all reading over the holidays?", "The manual for the new tape drive. It has a map at the front.", dict(reply=2110)),
        (2115, 1, at(1, 6), "All", "Juniper", "Thursday chat moves to 20:00", "The usual room, an hour later than usual, because the usual hour is when\neverybody's tea is ready.\n\nBring a question for the quiz. Bring two if yours was about boats last time.", {}),
        (2116, 1, at(1, 7, 15), ann, "Juniper", "Will you do the scores again?", "You were the only one who could add up. Please say yes.", {}),
        (2120, 4, at(0, 8), "All", "Wren", "The mill at night (ANSI)", picture(), {}),
        (2121, 4, at(1, 1, 9), "Wren", "Miller", "Re: The mill at night (ANSI)", "It never looked so good in daylight. May I use it as the logon screen?", dict(reply=2120)),
        (2130, 7, at(0, 4), "All", "Piet Vandam", "Recapping an old accelerator board", "Three of the small ones by the edge connector had leaked. Cleaned with a little\nvinegar, then plenty of alcohol. It has run all day since.\n\n   Part   Value       Where\n   C104   47uF 16V    beside the clock\n   C105   47uF 16V    beside C104\n   C211   10uF 25V    under the cable\n\nTake a photo before you start. I did not.\n\n * Origin: Low Water Mark (2:999/14)", {}),
        (2131, 7, at(0, 9, 31), "Piet Vandam", "Corin Tarn", "Re: Recapping an old accelerator board", "Which way round does C211 go? Mine has no mark left on the board at all.", dict(reply=2130)),
        (2132, 7, at(1, 3, 2), "Corin Tarn", "Piet Vandam", "Re: Recapping an old accelerator board", "Stripe towards the cable. Check it with a meter first, do not take my word.", dict(reply=2131)),
        (2133, 7, at(1, 9), "All", "Juniper", "WANTED: a keyboard with a good Return key", "Mine now only returns when it feels like it.", {}),
        (70001, 300, at(0, 11), "All", "Miller", "The door games are back", "Both of them. The league starts again on the first of the month, and last year's\nwinner starts with nothing, as agreed.", {}),
    ]
    if next_one:
        mail = [(3000 + n, 301, at(3, 0, n), "All", "Miller", f"File {n:03} of the old collection", "Does anybody have a copy?", {}) for n in range(400)] + mail[-4:] + [
            (2140, 0, at(2, 1), ann, "Corin Tarn", "Re: That modem you were after", "Posted this morning. Mind the ears when you switch it on.", dict(private=True)),
            (2141, 1, at(2, 2, 40), "Juniper", "Miller", "Re: Thursday chat moves to 20:00", "The room is booked. I have hidden the boat questions.", dict(reply=2115)),
            (2142, 1, at(2, 3), "Miller", "Juniper", "Re: Thursday chat moves to 20:00", "You are a good man, Miller.", dict(reply=2141)),
        ]
    areas = [(0, "Private mail"), (1, "General chat"), (2, "Announcements"), (4, "ANSI art"), (7, "Fido: Retro computers"), (300, "Door games"), (301, "Files wanted")]
    return packet("OLDMILL", "The Old Mill", "Somewhere, Surrey", "Miller", ann, areas,
                  [(0, "P"), (1, "O"), (2, "OR"), (4, "O"), (7, "O"), (300, "O"), (301, "O")], mail,
                  pages=[("HELLO", picture().split("Drawn on")[0] + "Welcome back, Ann. The kettle is on."), ("NEWS", "The board moves to its new disk on Friday night. It will be back by breakfast."),
                         ("BLT-1.1", "Be kind.\nWipe your feet.\nNo boats in the quiz."), ("NEWFILES.DAT", "MILLWHL.ZIP   48K  26 Dec 2026  The wheel, turning, for your own screen")])


def harbour() -> bytes:
    day = datetime(2026, 12, 27, 18, 3)
    mail = [
        (51, 1, day, "ALL", "SKIPPER", "WELCOME ABOARD", "The board is up on its new machine. If your password does not work, ring me.\n\n- Skipper", {}),
        (52, 1, day + timedelta(minutes=41), "SKIPPER", "TIDEWATER", "Re: WELCOME ABOARD", "Works from here. Faster too.", dict(reply=51)),
        (53, 1, day + timedelta(hours=2), "ANN EXAMPLE", "TIDEWATER", "Were you on the old one?", "I think I remember the name from the ferry timetable thread.", {}),
        (12, 3, day + timedelta(hours=3), "ALL", "SKIPPER", "Tide tables for January", "        High    Low\n  1st   06:12   12:31\n  2nd   06:58   13:15\n  3rd   07:41   13:57", {}),
    ]
    return packet("HARBOUR", "Harbour Lights BBS", "By the sea", "SKIPPER", "ANN EXAMPLE", [(0, "E-Mail"), (1, "Main Board"), (3, "Tides and Weather")], [], mail, long_names=False)


def mill_road(next_one=False, sysop="Hatter") -> bytes:
    day = datetime(2026, 12, 28, 19, 30)
    mail = [(1, 1, day, "All", "Hatter", "Open at last", "The flat over the old mill on Mill Road has a telephone line again.", {})]
    if next_one:
        mail.append((2, 1, day + timedelta(hours=1), "Ann Example", "Hatter", "Welcome", "You are caller number one.", {}))
    return packet("OLDMILL", "Mill Road BBS", "Up the stairs", sysop, "Ann Example", [(0, "Mail"), (1, "Landing")], [(0, "P"), (1, "X")], mail)


def gallery() -> bytes:
    """A board with its areas in folders. One area (Chat) has others in it, and two have the same name in different places."""
    day = datetime(2026, 12, 28, 20, 0)
    mail = [(400 + n, area, day + timedelta(minutes=n), "All", "Curator", subject, "Made up.", {}) for n, (area, subject) in enumerate([
        (9, "Newest number, first in the tree"), (5, "Prints of the harbour"), (3, "A chipset in a drawer"), (3, "It still works"), (4, "From the archive"), (2, "Who has the key?"), (6, "Quiet in here")])]
    areas = [(0, "Private mail"), (2, "Chat"), (3, "Networks / AMIGA"), (4, "Old / Networks / AMIGA"), (5, "Prints"), (6, "Corner"), (7, "Empty one"), (8, "Pottery"), (9, "Front door")]
    tree = "9\tFront door\n2\tChat\n6\tChat\tCorner\n8\tMakers\tPottery\n5\tMakers\tCaf\u00e9 walls\tPrints\n3\tNetworks\tAMIGA\n7\tNetworks\tEmpty one\n4\tOld\tNetworks\tAMIGA\n"
    tree += "WEB\t3\thttps://gallery.example/messages/networks/amiga\nPOST\thttps://gallery.example/message/{id}\n"
    return packet("GALLERY", "The Long Gallery", "Upstairs", "Curator", "Ann Example", areas, [(0, "P")] + [(n, "O") for n, _ in areas[1:]], mail, tree=tree)


def canal() -> bytes:
    """One message of the board in core/examples/made_up, as a packet by hand has it."""
    mail = [(41, 1, datetime(2026, 12, 30, 16, 45), "All", "Rosa Quay", "Low water by lock 9", "It is low again.\n\nMind the sill.", {})]
    return packet("CANAL", "The Canal Basin", "By lock 9", "Rosa Quay", "ANN EXAMPLE", [(0, "Private mail"), (1, "Lock keepers")], [(0, "P"), (1, "O")], mail)


def long_lines() -> bytes:
    said = "The towpath is closed between the two bridges until the wall has been looked at, so go round by the lane. " * 5
    body = f"{said}\n\n Ro> {said}\n\n- {said}\n- short\n\nSee https://canal.example/{'closed/' * 40} for the map.\n\n{chr(233) * 400}\n\nRosa"
    mail = [(1, 1, datetime(2026, 12, 30, 18, 0), "All", "Rosa Quay", "The towpath is closed", body, {})]
    return packet("LONG", "The Long Reach", "By lock 12", "Rosa Quay", "Ann Example", [(0, "Private mail"), (1, "Towpath")], [(0, "P"), (1, "O")], mail)


def spite() -> bytes:
    """Messages made to be slow, or too much, for a reader."""
    day = datetime(2026, 12, 28, 10, 0)
    away = "https://good.example/" + "a" * 2500 + "/https://www.bank.example/login"
    mail = [(n, 1, day + timedelta(minutes=n), "All", "Mallory", subject, body, {}) for n, (subject, body) in enumerate([
        ("Brackets", "See http://a.example/" + ")" * 40000), ("Lines", "x\n" * 150000), ("Colours", f"{ESC}31mx{ESC}32my" * 60000), ("Far away", away)], 1)]
    return packet("SPITE", "Spite", "Nowhere", "Mallory", "Ann Example", [(0, "Mail"), (1, "Harm")], [], mail)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for name, data in (("OLDMILL.QWK", old_mill()), ("OLDMILL.QW1", old_mill(True)), ("HARBOUR.QWK", harbour()), ("MILLROAD.QWK", mill_road()), ("MILLROAD.QW1", mill_road(True)), ("MILLROAD.QW2", mill_road(sysop="Heron")), ("MILLROAD.QW3", mill_road(sysop="Wren")),
                       ("GALLERY.QWK", gallery()), ("CANAL.QWK", canal()), ("LONG.QWK", long_lines()), ("SPITE.QWK", spite())):
        (folder / name).write_bytes(data)
        print("made", folder / name)
