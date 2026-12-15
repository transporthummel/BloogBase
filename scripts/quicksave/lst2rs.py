"""Prints TASM listings as `Site`s for src-tauri/src/quicksave/patches.rs.

lst2rs.py IMAGE LISTING[:SEGMENT] ...

IMAGE is the load image of the game's executable, unpacked and without its
header: the shipped bytes come from there. SEGMENT (hexadecimal) is the code
segment the listing's offsets are in, 0 if left out.
"""

import re
import sys


def parse(path):
    """The bytes of a listing by address, and where segment words start: the
    second word of a `dw` with two, as the far call macros write them."""
    code, segments = {}, set()
    with open(path, encoding="latin-1") as listing:
        for line in listing:
            line = line.expandtabs(8)
            m = re.match(r"^[0-9 ]{3}\s*\d+ ([0-9A-F]{4})  (.*)$", line[:34])
            if not m or not m[2].strip():
                continue
            at = int(m[1], 16)
            data = bytearray()
            for token in m[2].split():
                token = token.rstrip("r").rstrip(":")
                size = 1 if len(token) == 2 else 2
                data += int(token, 16).to_bytes(size, "little")
            if re.search(r"\bdw\s+\w+\s*,\s*\w+", line[34:]) and len(data) == 4:
                segments.add(at + 2)
            for i, byte in enumerate(data):
                code[at + i] = byte
    return code, segments


def sites(path, base):
    """A listing's runs of bytes: offset into the load image, bytes, and
    where in them segment words start."""
    code, segments = parse(path)
    runs = []
    for at in sorted(code):
        if runs and runs[-1][-1] + 1 == at:
            runs[-1].append(at)
        else:
            runs.append([at])
    for run in runs:
        words = [at - run[0] for at in run if at in segments]
        yield base + run[0], bytes(code[at] for at in run), words


def array(data):
    rows = (data[i : i + 14] for i in range(0, len(data), 14))
    lines = (", ".join(f"0x{b:02X}" for b in row) for row in rows)
    return "&[\n" + "".join(f"            {line},\n" for line in lines) + "        ]"


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    with open(sys.argv[1], "rb") as f:
        image = f.read()
    for arg in sys.argv[2:]:
        # Not the colon of a drive letter.
        path, segment = re.fullmatch(r"(.*?)(?::([0-9A-Fa-f]+))?", arg).groups()
        for offset, patched, words in sites(path, int(segment or "0", 16) * 16):
            print("    Site {")
            print(f"        offset: 0x{offset:05X},")
            print(f"        original: {array(image[offset : offset + len(patched)])},")
            print(f"        patched: {array(patched)},")
            print(f"        segments: &[{', '.join(map(str, words))}],")
            print("    },")


if __name__ == "__main__":
    main()
