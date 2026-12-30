"""Writes THIRD-PARTY.txt: the licences of all that is inside the program, from the crates cargo has fetched and the fonts.

    python tools/notices.py

Run it when Cargo.lock changes. It says which crates come without the text of their licence.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGETS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"]
FONTS = [("Jersey 10", "Jersey10-OFL.txt", "SIL Open Font Licence 1.1"), ("Cascadia Mono", "CascadiaMono-OFL.txt", "SIL Open Font Licence 1.1"),
         ("Web437 IBM VGA 8x16, from The Ultimate Oldschool PC Font Pack by VileR, https://int10h.org/oldschool-pc-fonts/", "Web437_IBM_VGA_8x16-LICENSE.txt", "Creative Commons BY-SA 4.0")]
HEAD = """NoCarrier is under the MIT licence, in LICENSE. It has the work of others in it, each under a licence of its own. They are named here,
with the text of each licence once.

The text of the Mozilla Public License 2.0 is not repeated: https://www.mozilla.org/MPL/2.0/ has it. The crates under it are used as they
are published, and their source is on https://crates.io under the name and version given here.

SQLite, inside rusqlite, is in the public domain. Rust's own library is under MIT or Apache 2.0, and copyright the Rust project's contributors.
"""


def crates() -> list[tuple[str, str, str]]:
    """Name, version and licence of each crate in the program, on either system. What only builds it is left out."""
    found = set()
    for target in TARGETS:
        out = subprocess.run(["cargo", "tree", "--locked", "--offline", "-p", "nocarrier", "-e", "normal,no-proc-macro", "--target", target, "--prefix", "none", "-f", "{p}\t{l}"],
                             cwd=ROOT, capture_output=True, encoding="utf-8", check=True).stdout
        for row in out.splitlines():
            crate, _, licence = row.replace(" (*)", "").partition("\t")
            name, version = crate.split()[:2]
            if not name.startswith("nocarrier"):
                found.add((name, version[1:], licence))
    return sorted(found)


def texts(folder: Path, licence: str) -> list[str]:
    """The licence files of a crate. Of a choice that has MIT in it, MIT."""
    files = sorted(f for f in folder.iterdir() if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|copyright|notice|unlicense)", f.name))
    if re.search(r" OR |/", licence) and " AND " not in licence:
        files = [f for f in files if "mit" in f.name.lower()] or files
    return [f.read_text(encoding="utf-8", errors="replace").replace("\r", "").strip("\n") for f in files]


def authors(folder: Path) -> str:
    found = re.search(r"(?ms)^authors = \[(.*?)\]", (folder / "Cargo.toml").read_text(encoding="utf-8"))
    return "by " + ", ".join(re.findall(r'"([^"<]+?) *(?:<[^"]*)?"', found[1])) if found else "authors not named"


def main() -> None:
    sources = list((Path.home() / ".cargo" / "registry" / "src").iterdir())
    out, once, bare = [HEAD], {}, []
    for name, version, licence in crates():
        folder = next(s / f"{name}-{version}" for s in sources if (s / f"{name}-{version}").is_dir())
        found = [] if licence == "MPL-2.0" else texts(folder, licence)
        if not found and licence != "MPL-2.0":
            bare.append(f"{name} {version} ({licence}), {authors(folder)}")
        for text in found:
            once.setdefault(" ".join(text.split()), (text, []))[1].append(f"{name} {version}")
        out.append(f"{name} {version}: {licence}")
    out.append("\nThese are published without the text of their licence, which is that of others below:\n" + "\n".join(bare))
    out.append("webview2-com-sys has Microsoft's WebView2Loader in it, copyright Microsoft Corporation, under its licence of the BSD kind:\nhttps://www.nuget.org/packages/Microsoft.Web.WebView2")
    line = "\n\n" + "=" * 100 + "\n"
    for name, file, licence in FONTS:
        out.append(f"{line}The font {name}\n{licence}\n\n" + (ROOT / "ui" / "fonts" / file).read_text(encoding="utf-8").replace("\r", "").strip("\n"))
    for text, names in once.values():
        out.append(f"{line}{', '.join(names)}\n\n{text}")
    (ROOT / "THIRD-PARTY.txt").write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
    print(len(once), "texts. With none of their own:", *bare, sep="\n")


if __name__ == "__main__":
    sys.exit(main())