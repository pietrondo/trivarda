r"""Check the formats of the files of the game against the copy of the player.

The rules are the ones written down in docs/formats.md. The copy is only
read: nothing is written and nothing is copied out of it.

    python tools/check-formats.py "C:\GOG Galaxy\Games\Settlers 3 Ultimate"
"""
import os
import struct
import sys
from pathlib import Path

GFX_MAGIC = 267012
SND_MAGIC = 70980
GFX_HEAD_U32 = 24

failures = []


def fail(what):
    failures.append(what)
    print("FAIL", what)


def u32(data, offset):
    return struct.unpack_from("<I", data, offset)[0]


def files_with_suffix(base, suffix):
    """The files with that extension, whatever the case of the name."""
    return sorted(p for p in base.rglob("*")
                  if p.is_file() and p.suffix.lower() == suffix)


def check_gfx(game):
    files = files_with_suffix(game / "GFX", ".dat")
    if not files:
        fail("GFX: no .dat in the copy")
        return
    pictures = programs = 0
    for path in files:
        data = path.read_bytes()
        if data[:2] == b"MZ":
            programs += 1
            if len(data) < 0x40:
                fail(f"GFX {path.name}: MZ file is shorter than the DOS header")
                continue
            if u32(data, 0x3C) and data[u32(data, 0x3C):u32(data, 0x3C) + 4] != b"PE\x00\x00":
                fail(f"GFX {path.name}: MZ without a PE header")
            continue
        pictures += 1
        if len(data) < GFX_HEAD_U32 * 4:
            fail(f"GFX {path.name}: shorter than the header")
            continue
        head = struct.unpack_from(f"<{GFX_HEAD_U32}I", data)
        if head[0] != GFX_MAGIC:
            fail(f"GFX {path.name}: magic {head[0]}, expected {GFX_MAGIC}")
            continue
        if head[12] != len(data):
            fail(f"GFX {path.name}: size field {head[12]}, file is {len(data)}")
        fixed = (head[0], head[1], head[2], head[3], head[4], head[5], head[6], head[7],
                 head[10], head[11], head[13], head[21])
        if fixed != (GFX_MAGIC, 12, 0, 84, 32, 64, 0, 16, 31, 0, 84, 6404):
            fail(f"GFX {path.name}: fixed fields {fixed}")
        if (head[8], head[9]) not in ((31744, 992), (63488, 2016)):
            fail(f"GFX {path.name}: size {head[8]}x{head[9]}")
        expected = "%x%x%x" % (head[8], head[9], head[10])
        if not path.stem.endswith("." + expected):
            fail(f"GFX {path.name}: name does not carry {expected}")
        gfx_sections = (
            (14, 0x02412, 8),
            (15, 0x11306, 8),
            (16, 0x00106, 8),
            (17, 0x03112, 8),
            (18, 0x05982, 8),
            (19, 0x21702, 8),
            (20, 0x02607, 12),
        )
        for index, magic, base_hdr in gfx_sections:
            offset = head[index]
            if not 0 < offset <= len(data) - base_hdr:
                fail(f"GFX {path.name}: pointer {index} out of the file ({offset})")
                continue
            sec_magic, table_size, count = struct.unpack_from("<IHH", data, offset)
            if sec_magic != magic:
                fail(f"GFX {path.name}: section {index} magic 0x{sec_magic:x}, expected 0x{magic:x}")
                continue
            expected_size = base_hdr + count * 4
            if table_size != expected_size or offset + expected_size > len(data):
                fail(f"GFX {path.name}: section {index} table size {table_size}, expected {expected_size}")
                continue
            entry_offsets = struct.unpack_from(f"<{count}I", data, offset + base_hdr)
            for entry_off in entry_offsets:
                if entry_off >= len(data):
                    fail(f"GFX {path.name}: section {index} entry offset {entry_off} out of file")
                    break
            else:
                if index in (16, 17, 18):
                    for entry_off in entry_offsets:
                        if entry_off + 8 > len(data):
                            fail(f"GFX {path.name}: section {index} sequence header truncated at {entry_off}")
                            break
                        seq_magic, seq_hdr, _ = struct.unpack_from("<IHH", data, entry_off)
                        if seq_magic != 0x1402 or seq_hdr != 8:
                            fail(f"GFX {path.name}: section {index} bad sequence header 0x{seq_magic:x}/{seq_hdr}")
                            break
                        frame_count = data[entry_off + 7]
                        for frame_rel in struct.unpack_from(f"<{frame_count}I", data, entry_off + 8):
                            frame_off = entry_off + frame_rel
                            if frame_off + 12 > len(data):
                                fail(f"GFX {path.name}: section {index} frame header truncated at {frame_off}")
                                break
                            fhdr, _, fw, fh = struct.unpack_from("<HHHH", data, frame_off)
                            if fhdr != 12:
                                fail(f"GFX {path.name}: section {index} frame header size {fhdr}, expected 12")
                                break
                            if index in (17, 18):
                                pos = frame_off + 12
                                rows = 0
                                while rows < fh and pos + 2 <= len(data):
                                    if data[pos + 1] & 0x80:
                                        rows += 1
                                    pos += 2
                                if rows != fh:
                                    fail(f"GFX {path.name}: section {index} frame RLE ended at row {rows}/{fh}")
                                    break
                elif index == 15 and count > 0:
                    for i, entry_off in enumerate(entry_offsets):
                        if entry_off + 10 > len(data):
                            fail(f"GFX {path.name}: section 15 image {i} header truncated")
                            break
                        w, h = struct.unpack_from("<hh", data, entry_off)
                        if w <= 0 or h <= 0:
                            fail(f"GFX {path.name}: section 15 image {i} invalid size {w}x{h}")
                            break
                        pos = entry_off + 10
                        rows = 0
                        while rows < h and pos + 2 <= len(data):
                            code = struct.unpack_from("<H", data, pos)[0]
                            pos += 2 + (code & 0xFF) * 2
                            if code & 0x8000:
                                rows += 1
                        if rows != h or pos > len(data):
                            fail(f"GFX {path.name}: section 15 image {i} RLE ended at row {rows}/{h}")
                            break
                elif index == 14 and count > 0:
                    end_14 = head[20]
                    for i, entry_off in enumerate(entry_offsets):
                        w, h = struct.unpack_from("<HH", data, entry_off)
                        nxt = entry_offsets[i + 1] if i + 1 < count else end_14
                        expected_span = 6 + w * h * 2 + h * 2
                        if nxt > entry_off and nxt - entry_off != expected_span:
                            fail(f"GFX {path.name}: section 14 tile {i} ({w}x{h}) span {nxt - entry_off}, expected {expected_span}")
                            break
    print(f"GFX: {pictures} pictures, {programs} files that are programs")


def check_snd(game):
    files = files_with_suffix(game / "SND", ".dat")
    if not files:
        fail("SND: no .dat in the copy")
        return
    for path in files:
        data = path.read_bytes()
        if len(data) < 28:
            fail(f"SND {path.name}: shorter than the header")
            continue
        head = struct.unpack_from("<7I", data)
        if head[0] != SND_MAGIC:
            fail(f"SND {path.name}: magic {head[0]}, expected {SND_MAGIC}")
        if head[3] != 28 or head[6] != 28:
            fail(f"SND {path.name}: the index does not start at 28 ({head[3]}, {head[6]})")
        if head[4] != len(data):
            fail(f"SND {path.name}: size field {head[4]}, file is {len(data)}")
    print(f"SND: {len(files)} files")


def check_maps(game):
    files = files_with_suffix(game, ".map")
    if not files:
        fail("MAP: no .map in the copy")
        return
    versions = {}
    for path in files:
        data = path.read_bytes()
        if len(data) < 12:
            fail(f"MAP {path.name}: shorter than the header")
            continue
        version = u32(data, 4)
        versions[version] = versions.get(version, 0) + 1
        if version not in (10, 11):
            fail(f"MAP {path.name}: version {version}")
        if u32(data, 8) == 0:
            fail(f"MAP {path.name}: the number after the version is zero")
        offset = 8
        saw_eof = False
        while offset + 8 <= len(data):
            chunk_type, chunk_len = struct.unpack_from("<II", data, offset)
            if chunk_len < 8 or offset + chunk_len > len(data):
                fail(f"MAP {path.name}: bad chunk at {offset} (0x{chunk_type:x}, len={chunk_len})")
                break
            if (chunk_type & 0xFFFF) == 1 and chunk_len == 32:
                key = 1
                plain = bytearray()
                for byte in data[offset + 8:offset + chunk_len]:
                    value = byte ^ key
                    plain.append(value)
                    key = ((key << 1) ^ value) & 0xFF
                sp, pc, sr = struct.unpack_from("<III", plain, 0)
                if sp not in (0, 1) or not (1 <= pc <= 20) or sr not in (0, 1, 2, 3):
                    fail(f"MAP {path.name}: chunk 1 decrypted to invalid header {(sp, pc, sr)}")
                    break
            offset += chunk_len
            if (chunk_type & 0xFFFF) == 0:
                saw_eof = True
                break
        if not saw_eof or len(data) - offset > 3:
            fail(f"MAP {path.name}: chunk stream ended improperly at {offset}/{len(data)} (eof={saw_eof})")
    print(f"MAP: {len(files)} files, versions {versions}")


def check_wav(game):
    files = files_with_suffix(game, ".wav")
    if not files:
        fail("WAV: no .wav in the copy")
        return
    for path in files:
        data = path.read_bytes()
        if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
            fail(f"WAV {path.name}: not a RIFF/WAVE file")
            continue
        offset = 12
        fmt = None
        while offset + 8 <= len(data):
            name = data[offset:offset + 4]
            size = u32(data, offset + 4)
            if name == b"fmt ":
                fmt = struct.unpack_from("<HHIIHH", data, offset + 8)
            elif name == b"data":
                if offset + 8 + size + (size & 1) != len(data):
                    fail(f"WAV {path.name}: the data chunk does not reach the end of the file")
                break
            offset += 8 + size + (size & 1)
        if fmt != (1, 1, 22050, 44100, 2, 16):
            fail(f"WAV {path.name}: format {fmt}")
    print(f"WAV: {len(files)} files")


def check_avi(game):
    files = files_with_suffix(game / "S3" / "ADD", ".dat")
    if not files:
        fail("AVI: no .DAT in S3/ADD")
        return
    for path in files:
        data = path.read_bytes()
        if data[:4] != b"RIFF" or data[8:12] != b"AVI ":
            fail(f"AVI {path.name}: not a RIFF/AVI file")
            continue
        for wanted in (b"hdrl", b"movi", b"idx1", b"JUNK"):
            if wanted not in data:
                fail(f"AVI {path.name}: no {wanted.decode()}")
    print(f"AVI: {len(files)} files")


def check_music(game):
    files = files_with_suffix(game / "MUSIC", ".ogg")
    if not files:
        fail("MUSIC: no .ogg in the copy")
        return
    for path in files:
        if path.read_bytes()[:4] != b"OggS":
            fail(f"MUSIC {path.name}: not an Ogg stream")
    print(f"MUSIC: {len(files)} tracks")


def main():
    game = Path(sys.argv[1] if len(sys.argv) > 1 else os.environ.get("TRIVARDA_TEST_GAME", ""))
    if not game.is_dir():
        print("the copy of the game is not there:", game)
        return 2
    check_gfx(game)
    check_snd(game)
    check_maps(game)
    check_wav(game)
    check_avi(game)
    check_music(game)
    if failures:
        print(f"{len(failures)} checks failed")
        return 1
    print("all the format checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
