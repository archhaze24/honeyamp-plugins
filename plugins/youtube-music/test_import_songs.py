from io import StringIO
import json
from subprocess import CompletedProcess
import unittest
from unittest.mock import patch

from import_songs import batches, request, rows, send


class ImportTests(unittest.TestCase):
    def test_quoted_and_repeated_entries(self):
        songs = rows(StringIO(
            'Video ID,Song Title,Album Title,Artist Name,Unused\r\n'
            'demo_id0001,Old,,Solo,x\r\n'
            'demo_id0002,"Sunday ""Morning""",,"Sea\nBreeze",y\r\n'
            'demo_id0001,"Mint, green",Clocks,Lime,z\r\n'
        ))
        self.assertEqual(len(songs), 2)
        self.assertEqual(songs[0], {"video": "demo_id0001", "title": "Mint, green",
                                     "album": "Clocks", "artist": "Lime"})
        self.assertEqual(songs[1]["title"], 'Sunday "Morning"')
        self.assertEqual(songs[1]["artist"], "Sea Breeze")

    def test_limit_counts_distinct_songs_and_does_not_read_later_rows(self):
        csv = ("Video ID,Song Title\ndemo_id0001,One\ndemo_id0001,First\n"
               "demo_id0002,Second\nbroken,Third\n")
        self.assertEqual([s["title"] for s in rows(StringIO(csv), 2)], ["First", "Second"])
        with self.assertRaisesRegex(ValueError, "Video ID on line 5"):
            rows(StringIO(csv))
        many = "Video ID,Song Title\n" + "".join(f"demo{i:07},Song\n" for i in range(1001))
        with self.assertRaisesRegex(ValueError, "--limit 1000"):
            rows(StringIO(many))
        self.assertEqual(len(rows(StringIO(many), 1000)), 1000)

    def test_bad_rows_do_not_start_an_import(self):
        for text in ["Title\nTest", "Video ID,Song Title\n", "Video ID,Song Title\nshort,T",
                     "Video ID,Song Title\ndemo_id0001,T,extra", "Video ID,Song Title\ndemo_id0001",
                     "Video ID,Song Title\ndemo_id0001,  ", "Video ID,Song Title\ndemo_id0001," + "б" * 257]:
            with self.subTest(text=text[:40]), self.assertRaises(ValueError):
                rows(StringIO(text))

    def test_split_before_byte_and_item_limits(self):
        songs = [{"video": f"demo{i:07}", "title": "к" * 255, "artist": "\\" * 512} for i in range(250)]
        pages = list(batches(songs))
        self.assertGreater(len(pages), 3)
        self.assertEqual([s for p in pages for s in p], songs)
        for page in pages:
            self.assertLessEqual(len(request(page)), 60 * 1024)
        self.assertEqual([len(p) for p in batches([{"title": "x"}] * 207)], [100, 100, 7])

    def test_only_a_separate_clear_request_confirms_removal(self):
        params = json.loads(request(None))["params"]
        self.assertEqual(params["method"], "clear-imported")
        self.assertEqual(params["params"], {"confirm": True})
        self.assertEqual(json.loads(request([]))["params"]["method"], "import")

    @patch("import_songs.subprocess.run")
    def test_metadata_goes_to_stdin_and_a_failed_request_stops(self, run):
        run.return_value = CompletedProcess([], 0, stdout=b'{"result":{"count":12}}')
        song = {"video": "demo_id0001", "title": "Mercury"}
        self.assertEqual(send("/path with spaces/honeyamp", [song]), 12)
        self.assertEqual(run.call_args.args[0], ["/path with spaces/honeyamp", "api", "-"])
        self.assertEqual(json.loads(run.call_args.kwargs["input"])["params"]["params"]["songs"], [song])
        run.return_value = CompletedProcess([], 1, stdout=b'{"error":{"message":"Disabled"}}')
        with self.assertRaisesRegex(ValueError, "Disabled"):
            send("honeyamp", [song])


if __name__ == "__main__":
    unittest.main()
