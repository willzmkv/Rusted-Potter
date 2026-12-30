#!/usr/bin/env python3
"""The game's 3,827 texts in a page of the browser, to translate or put right: who speaks on the left, the line on the
right, under the English and the Portuguese that the game's own files have.

    python3 tools/texts/edit.py [--game DIR] [--file textos.toml] [--port N] [--no-browser]

What is typed goes to textos.toml, next to the settings file. The game shows it when Settings, System, Game texts is on
"Yours", and reads it again as it changes, also while it runs. Needs Python 3.11, and nothing else.
"""

import argparse
import json
import os
import re
import struct
import tempfile
import threading
import tomllib
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
FONTS = ROOT / "rust/crates/hp2-ui/assets/fonts"
HEAD = "# The player's own texts, by the game's numbers; tools/texts/edit.py writes this file."
# The game draws the pad's buttons as letters of its own.
GLYPHS = {"\u1701": "[A]", "\u1702": "[X]", "\u1703": "[B]", "\u1704": "[Y]", "\u1705": "[L]", "\u1706": "[R]", "\u1707": "[BACK]", "\u1710": "[HAND]"}
# English, Portuguese
NAMES = {
    "nar": ("Narrator", "Narrador"), "dob": ("Dobby",), "hry": ("Harry",), "ron": ("Ron", "Rony"), "her": ("Hermione",),
    "frd": ("Fred",), "grg": ("George", "Jorge"), "gin": ("Ginny", "Gina"), "mol": ("Mrs. Weasley", "Sra. Weasley"),
    "gnm": ("Gnome", "Gnomo"), "luc": ("Lucius Malfoy", "Lúcio Malfoy"), "bor": ("Mr. Borgin", "Sr. Borgin"),
    "hag": ("Hag", "Bruxa velha"), "as1": ("Shop assistant 1", "Balconista 1"), "as2": ("Shop assistant 2", "Balconista 2"),
    "gaj": ("Gambol and Japes", "Gambol & Japes"), "tom": ("Tom, the landlord", "Tom, o taberneiro"), "dig": ("Dedalus Diggle", "Dédalo Diggle"),
    "wz1": ("Wizard 1", "Bruxo 1"), "wz2": ("Wizard 2", "Bruxo 2"), "fab": ("Flourish and Blotts", "Floreios e Borrões"),
    "hgd": ("Hagrid",), "gil": ("Gilderoy Lockhart",), "pho": ("Photographer", "Fotógrafo"), "drc": ("Draco",), "goy": ("Goyle",),
    "snp": ("Snape",), "pcy": ("Percy",), "nhn": ("Nearly Headless Nick", "Nick Quase Sem Cabeça"), "luv": ("Student (luv)", "Estudante (luv)"),
    "fat": ("The Fat Lady", "Mulher Gorda"), "nev": ("Neville",), "hch": ("Madam Hooch", "Madame Hooch"), "mcg": ("McGonagall",),
    "flt": ("Flitwick",), "dum": ("Dumbledore",), "sor": ("Sorting Hat", "Chapéu Seletor"), "bas": ("Basilisk", "Basilisco"),
    "owd": ("Oliver Wood", "Olívio Wood"), "myr": ("Moaning Myrtle", "Murta Que Geme"), "tmr": ("Tom Riddle",), "fud": ("Fudge",),
    "ara": ("Aragog", "Aragogue"), "lee": ("Lee Jordan", "Lino Jordan"), "gob": ("Goblin", "Duende"), "pre": ("Prefect", "Monitor"),
    "stu": ("Student", "Estudante"), "wiz": ("Wizard", "Bruxo"),
}


def table(d: bytes) -> dict[int, str]:
    """A text*.bin: version 1, how many, then for each its number and where its UTF-16 text begins."""
    if len(d) < 4 or struct.unpack_from("<H", d)[0] != 1:
        return {}
    out = {}
    for i in range(struct.unpack_from("<H", d, 2)[0]):
        number, at = struct.unpack_from("<II", d, 4 + 8 * i)
        end = at
        while d[end : end + 2] not in (b"\0\0", b""):
            end += 2
        out[number] = d[at:end].decode("utf-16-le", "replace")
    return out


def texts(game: Path, names: tuple[str, ...]) -> dict[int, str]:
    for name in names:
        found: dict[int, str] = {}
        for f in sorted((game / name).glob("text*.bin")):
            found.update(table(f.read_bytes()))
        if found:
            return found
    return {}


def shown(s: str) -> str:
    return "".join(GLYPHS.get(c, c) for c in s)


def for_game(s: str) -> str:
    for c, token in GLYPHS.items():
        s = s.replace(token, c)
    return s.replace("\r\n", "\n").strip()


def speakers() -> dict[int, tuple[str, bool]]:
    """By the text's number: who, and whether that is only a guess."""
    out = {}
    for line in (HERE / "speakers.txt").read_text("utf-8").splitlines():
        if line and not line.startswith("#"):
            who, *runs = line.split()
            for run in runs:
                first, _, last = run.partition("-")
                for n in range(int(first), int(last or first) + 1):
                    out[n] = (who.rstrip("?"), who.endswith("?"))
    return out


def quoted(s: str) -> str:
    return json.dumps(s, ensure_ascii=False).replace("\x7f", "\\u007f")


def write(path: Path, own: dict[int, str], who: dict[int, str]) -> None:
    """All at once, so that neither the game nor a crash ever meets half a file."""
    lines = [HEAD, "[texts]"]
    lines += [f"{n} = {quoted(for_game(s))}" for n, s in sorted(own.items()) if s.strip()]
    lines += ["", "[speakers]"] + [f"{n} = {quoted(s.strip())}" for n, s in sorted(who.items()) if s.strip()]
    data = "\n".join(lines) + "\n"
    tomllib.loads(data)
    f = tempfile.NamedTemporaryFile("w", encoding="utf-8", dir=path.parent, prefix=path.name, delete=False)
    try:
        with f:
            f.write(data)
        os.chmod(f.name, 0o644)
        os.replace(f.name, path)
    except BaseException:
        os.unlink(f.name)
        raise


def read(path: Path) -> tuple[dict[int, str], dict[int, str], str]:
    """The player's texts and speakers, and which writing of the file that is."""
    if not path.exists():
        return {}, {}, ""
    d = tomllib.loads(path.read_text("utf-8"))
    mine = [{int(n): str(s) for n, s in d.get(part, {}).items()} for part in ("texts", "speakers")]
    return mine[0], mine[1], str(path.stat().st_mtime_ns)


def keep(path: Path, shown_here, own: dict[int, str], who: dict[int, str]) -> None:
    """What the page does not show is kept: other numbers as they are, a file written by hand as a copy beside this one."""
    if not path.exists():
        return
    if not path.read_text("utf-8").startswith(HEAD):
        path.with_name(path.name + ".bak").write_bytes(path.read_bytes())
    for mine, sent in zip(read(path), (own, who)):
        sent.update((n, s) for n, s in mine.items() if n not in shown_here)


def default_file() -> Path:
    """Next to the settings, where the game started from this folder looks for them."""
    return (Path.cwd() if Path("hpcos.toml").is_file() else ROOT / "rust/target/release") / "textos.toml"


class Page(BaseHTTPRequestHandler):
    game: Path
    file: Path
    lock = threading.Lock()

    def log_message(self, *_):
        pass

    def reply(self, code: int, body: bytes, kind: str = "application/json"):
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def ours(self) -> bool:
        """Only this very page may read and write: not another site open in the same browser."""
        port = self.server.server_address[1]
        hosts = {f"127.0.0.1:{port}", f"localhost:{port}"}
        origin = self.headers.get("Origin")
        return self.headers.get("Host") in hosts and (origin is None or origin.removeprefix("http://") in hosts)

    def do_GET(self):
        if not self.ours():
            return self.reply(403, b"{}")
        if self.path == "/":
            return self.reply(200, (HERE / "edit.html").read_bytes(), "text/html; charset=utf-8")
        if self.path == "/texts":
            return self.reply(200, json.dumps(self.everything()).encode())
        font = re.fullmatch(r"/fonts/([\w-]+\.ttf)", self.path)
        if font and (FONTS / font[1]).is_file():
            return self.reply(200, (FONTS / font[1]).read_bytes(), "font/ttf")
        self.reply(404, b"{}")

    def everything(self) -> dict:
        english, portuguese, who = texts(self.game, ("_USA", "_UK")), texts(self.game, ("_BRA", "_POR")), speakers()
        own, named, stamp = read(self.file)
        rows = []
        for n in sorted(english.keys() | portuguese.keys()):
            code, guess = who.get(n, ("", False))
            rows.append([n, code, guess, shown(english.get(n, "")), shown(portuguese.get(n, "")), named.get(n, ""), shown(own.get(n, ""))])
        return {"rows": rows, "names": {c: [n[0], n[-1]] for c, n in NAMES.items()}, "stamp": stamp, "file": str(self.file)}

    def do_POST(self):
        size = int(self.headers.get("Content-Length") or 0)
        if not self.ours() or self.path != "/save" or self.headers.get("Content-Type") != "application/json" or size > 1 << 25:
            return self.reply(403, b"{}")
        try:
            sent = json.loads(self.rfile.read(size))
            own, who = ({int(n): str(s) for n, s in sent[part].items()} for part in ("texts", "speakers"))
            with self.lock:
                if read(self.file)[2] != sent["stamp"]:
                    return self.reply(409, b"{}")  # something else has written it since the page read it
                keep(self.file, texts(self.game, ("_USA", "_UK")).keys(), own, who)
                write(self.file, own, who)
                stamp = read(self.file)[2]
            self.reply(200, json.dumps({"stamp": stamp}).encode())
        except (ValueError, KeyError, AttributeError, TypeError, OSError) as e:
            self.reply(500, json.dumps({"error": str(e)}).encode())


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--game", type=Path, default=Path(os.environ.get("HP2_GAME_DIR", ROOT / "game")), help="the folder with default.xbe")
    a.add_argument("--file", type=Path, help="the player's texts; the usual place is next to hpcos.toml")
    a.add_argument("--port", type=int, default=0)
    a.add_argument("--no-browser", action="store_true")
    a = a.parse_args()
    Page.game, Page.file = a.game, (a.file or default_file()).resolve()
    if not texts(a.game, ("_USA", "_UK")):
        raise SystemExit(f"No texts in {a.game}/_USA: point --game at the folder of your own copy of the game.")
    try:
        read(Page.file)
    except ValueError as e:
        raise SystemExit(f"{Page.file} has a mistake in it, and was left alone: {e}")
    Page.file.parent.mkdir(parents=True, exist_ok=True)
    server = ThreadingHTTPServer(("127.0.0.1", a.port), Page)
    address = f"http://127.0.0.1:{server.server_address[1]}/"
    print(f"{address}  writes {Page.file}  (Ctrl+C ends it)", flush=True)
    if not a.no_browser:
        webbrowser.open(address)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
