"""Audit the calls of the translated guest: the ones with a name and the ones through a pointer."""
import argparse
import bisect
import re
import struct
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("--game", type=Path, required=True, help="the folder of the copy of the game")
parser.add_argument(
    "--guest",
    type=Path,
    default=Path("target/bench/data/build"),
    help="the guest that the last build wrote",
)
args = parser.parse_args()

parts = sorted(args.guest.glob("part_*/src/lib.rs"))
assert parts, "no guest found in %s" % args.guest
text = "".join(part.read_text(encoding="utf-8", errors="replace") for part in parts)
blocks = sorted(set(int(m, 16) for m in re.findall(r"pub fn bb_([0-9A-Fa-f]{8})", text)))
direct = sorted(set(int(m, 16) for m in re.findall(r"run_from\(cpu, 0x([0-9A-Fa-f]{8})\)", text)))
targets = re.findall(r"let __target = (.*);", text)
print(
    "blocks: %d, direct call targets: %d, calls through a pointer: %d"
    % (len(blocks), len(direct), len(targets))
)

kinds = {}
for target in targets:
    load = re.match(r"cpu\.load\((Some\(Reg::\w+\)|None), (Some\(Reg::\w+\)|None), \d+, (-?\d+)i64, (\d+)\)", target)
    if load:
        base, index, offset, size = load.group(1), load.group(2), int(load.group(3)), int(load.group(4))
        if base == "None" and index == "None":
            kind = "global variable"
        elif index != "None":
            kind = "indexed load"
        elif size == 4 and offset % 4 == 0 and 0 <= offset <= 128:
            kind = "method table"
        else:
            kind = "other load"
    elif target.startswith("cpu.r(") or target.startswith("cpu.sr("):
        kind = "register"
    else:
        kind = "other"
    kinds[kind] = kinds.get(kind, 0) + 1
for kind in sorted(kinds, key=lambda k: -kinds[k]):
    print("  %5d  %s" % (kinds[kind], kind))

known = set(blocks)
missing = [address for address in direct if address not in known]
print("direct targets that are not the start of a block: %d" % len(missing))
for address in missing:
    at = text.find("run_from(cpu, 0x%08X)" % address)
    start = text.rfind("pub fn bb_", 0, at)
    holder = re.match(r"pub fn bb_([0-9A-F]{8})", text[start:])
    references = len(re.findall(r"Flow::Next\(0x%08X\)" % address, text))
    print(
        "  0x%08X in the block %s, jumps of the guest to it: %d"
        % (address, holder.group(1) if holder else "?", references)
    )

data = (args.game / "S3.EXE").read_bytes()
pe = struct.unpack_from("<I", data, 0x3C)[0]
coff = pe + 4
sections = struct.unpack_from("<H", data, coff + 2)[0]
optional = struct.unpack_from("<H", data, coff + 16)[0]
header = coff + 20
base = struct.unpack_from("<I", data, header + 28)[0]
table = []
offset = header + optional
for _ in range(sections):
    name = data[offset : offset + 8].rstrip(b"\0").decode("latin1")
    size, address, raw, pointer = struct.unpack_from("<IIII", data, offset + 8)
    flags = struct.unpack_from("<I", data, offset + 36)[0]
    table.append((name, address, size, raw, pointer, flags))
    offset += 40

pointers = set()
for name, address, size, raw, pointer, flags in table:
    if flags & 0x20:
        continue
    chunk = data[pointer : pointer + raw]
    for index in range(0, len(chunk) - 3, 4):
        value = struct.unpack_from("<I", chunk, index)[0]
        inside = any(
            flags & 0x20 and start <= (value - base) & 0xFFFFFFFF < start + size
            for name2, start, size, raw, pointer, flags in table
        )
        if inside:
            pointers.add(value)
print("pointers of the data that name the code: %d" % len(pointers))
middle = sorted(value for value in pointers if value not in known)
print("  of them, the start of a translated block: %d" % (len(pointers) - len(middle)))
print("  the others name the middle of a block: %d" % len(middle))
for value in middle:
    where = bisect.bisect_right(blocks, value) - 1
    print("    0x%08X (+%d from the block 0x%08X)" % (value, value - blocks[where], blocks[where]))
