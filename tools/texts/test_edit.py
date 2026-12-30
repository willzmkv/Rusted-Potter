"""python3 -m unittest discover tools/texts"""

import json
import struct
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.request
from http.server import ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import edit


def packed(texts):
    head, body = struct.pack("<HH", 1, len(texts)), b""
    for n, s in texts.items():
        head += struct.pack("<II", n, 4 + 8 * len(texts) + len(body))
        body += s.encode("utf-16-le") + b"\0\0"
    return head + body


class Texts(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = Path(d.name)
        for name, s in (("_USA", "Press \u1701, Harry."), ("_BRA", "Aperte \u1701, Harry.")):
            (self.dir / name).mkdir()
            (self.dir / name / "text.bin").write_bytes(packed({13: s}))
        edit.Page.game, edit.Page.file = self.dir, self.dir / "textos.toml"
        server = ThreadingHTTPServer(("127.0.0.1", 0), edit.Page)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        self.at = f"http://127.0.0.1:{server.server_address[1]}"

    def ask(self, path, body=None, **headers):
        r = urllib.request.Request(self.at + path, body and json.dumps(body).encode(), {"Content-Type": "application/json", **headers})
        try:
            with urllib.request.urlopen(r) as f:
                return f.status, json.load(f)
        except urllib.error.HTTPError as e:
            e.close()
            return e.code, {}

    def test_what_is_typed_comes_back_and_the_game_gets_its_own_letters(self):
        text = 'Diga "\\oi\\",\n[A] é %a \x7f'
        _, first = self.ask("/texts")
        self.assertEqual(first["rows"], [[13, "hry", False, "Press [A], Harry.", "Aperte [A], Harry.", "", ""]])
        code, saved = self.ask("/save", {"texts": {"13": text}, "speakers": {"13": "Tiago"}, "stamp": first["stamp"]})
        self.assertEqual(code, 200)
        self.assertEqual(edit.read(edit.Page.file)[:2], ({13: text.replace("[A]", "\u1701")}, {13: "Tiago"}))
        self.assertEqual(self.ask("/texts")[1]["rows"][0][5:], ["Tiago", text])
        old = {"texts": {}, "speakers": {}, "stamp": first["stamp"]}
        self.assertEqual(self.ask("/save", old)[0], 409, "the file is newer than what the page read")
        self.assertEqual([p.name for p in self.dir.iterdir() if p.is_file()], ["textos.toml"])
        self.assertTrue(saved["stamp"])

    def test_a_file_written_by_hand_is_not_lost(self):
        by_hand = '# mine\n[texts]\n99999 = "x"\n[notes]\na = 1\n'
        edit.Page.file.write_text(by_hand)
        body = {"texts": {"13": "y"}, "speakers": {}, "stamp": self.ask("/texts")[1]["stamp"]}
        self.assertEqual(self.ask("/save", body)[0], 200)
        self.assertEqual(edit.read(edit.Page.file)[0], {13: "y", 99999: "x"})
        self.assertEqual((self.dir / "textos.toml.bak").read_text(), by_hand)

    def test_other_sites_are_turned_away(self):
        body = {"texts": {"13": "x"}, "speakers": {}, "stamp": ""}
        self.assertEqual(self.ask("/save", body, Origin="http://evil.example")[0], 403)
        self.assertEqual(self.ask("/texts", Host="evil.example")[0], 403)
        self.assertFalse(edit.Page.file.exists())

    def test_every_speaker_has_a_name(self):
        self.assertEqual({who for who, _ in edit.speakers().values()} - edit.NAMES.keys(), set())


if __name__ == "__main__":
    unittest.main()
