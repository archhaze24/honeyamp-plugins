"""Send song metadata from a YouTube Music library CSV to the running player."""

import argparse
import csv
import json
from pathlib import Path
import re
import subprocess
import sys


def rows(stream, limit=None):
    reader = csv.DictReader(stream, strict=True)
    names = reader.fieldnames or []
    if not {"Video ID", "Song Title"}.issubset(names) or len(names) != len(set(names)):
        raise ValueError("Choose a songs CSV with Video ID and Song Title columns.")
    songs = {}
    for row in reader:
        if None in row or None in row.values():
            raise ValueError(f"Check the number of fields on line {reader.line_num}.")
        video = row["Video ID"].strip()
        if not re.fullmatch(r"[a-zA-Z0-9_-]{11}", video):
            raise ValueError(f"Check Video ID on line {reader.line_num}. "
                             "Use 11 letters A to Z, digits, hyphens or underscores.")
        song = {"video": video}
        for key, header in (("title", "Song Title"), ("album", "Album Title"), ("artist", "Artist Name")):
            song[key] = " ".join(row.get(header, "").split())
        subtitle = " · ".join(s for s in (song["artist"], song["album"]) if s)
        if not song["title"] or any(len(s.encode()) > 512 for s in (song["title"], subtitle)):
            raise ValueError(f"Check the title, artist and album on line {reader.line_num}.")
        songs[video] = song
        if len(songs) > 1000:
            raise ValueError("This file has more than 1,000 songs. Add --limit 1000 to take the first 1,000.")
        if len(songs) == limit:
            break
    if not songs:
        raise ValueError("No songs in this CSV.")
    return list(songs.values())


def request(batch):
    if batch is None:
        params = {"id": "honeyamp.youtube-music", "method": "clear-imported", "params": {"confirm": True}}
    else:
        params = {"id": "honeyamp.youtube-music", "method": "import", "params": {"songs": batch}}
    return json.dumps({"api": 1, "id": 1, "method": "plugins.call", "params": params},
                      ensure_ascii=False, separators=(",", ":")).encode()


def batches(songs):
    # Leave space for the player's request envelope within the 64 KiB limit.
    batch = []
    size = len(request([]))
    for song in songs:
        length = len(json.dumps(song, ensure_ascii=False, separators=(",", ":")).encode()) + 1
        if len(batch) == 100 or size + length > 60 * 1024:
            yield batch
            batch = []
            size = len(request([]))
        batch.append(song)
        size += length
    if batch:
        yield batch


def send(player, batch):
    result = subprocess.run([player, "api", "-"], input=request(batch), capture_output=True, timeout=60)
    if not result.stdout:
        raise ValueError("Start honeyamp and enable the YouTube Music plugin.")
    reply = json.loads(result.stdout)
    if "error" in reply:
        raise ValueError(reply["error"]["message"])
    count = reply.get("result", {}).get("count")
    if result.returncode or not isinstance(count, int):
        raise ValueError("The player did not confirm the import.")
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    files = parser.add_mutually_exclusive_group(required=True)
    files.add_argument("csv", type=Path, nargs="?", help="YouTube Music library songs CSV")
    files.add_argument("--clear-imported", action="store_true",
                       help="remove all imported songs from honeyamp and keep bookmarks")
    parser.add_argument("--player", default="honeyamp", help="path to the honeyamp executable")
    parser.add_argument("--limit", type=int, help="take only the first N distinct songs in the file (1 to 1000)")
    args = parser.parse_args()
    if args.limit is not None and (args.clear_imported or not 1 <= args.limit <= 1000):
        parser.error("--limit requires a CSV file and a number between 1 and 1000.")
    done = 0
    try:
        if args.clear_imported:
            if send(args.player, None) != 0:
                raise ValueError("Check Imported songs and try again.")
            print("Cleared imported songs. Bookmarks are unchanged.")
            return 0
        with args.csv.open(encoding="utf-8-sig", newline="") as stream:
            songs = rows(stream, args.limit)
        for batch in batches(songs):
            count = send(args.player, batch)
            done += len(batch)
    except (OSError, ValueError, csv.Error, subprocess.TimeoutExpired) as error:
        print(f"Import stopped. {done} songs confirmed. {error}", file=sys.stderr)
        return 1
    print(f"Processed {done} songs. The list now has {count}.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
