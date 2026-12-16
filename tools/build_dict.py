#!/usr/bin/env python3
"""
Compile Rime Cantonese (jyut6ping3) dictionary + essay frequencies into
CantoInput's compact, zero-copy binary dictionary (assets/canto.dict).

Binary format (CNTO v1, little-endian):
  Header (24 bytes):
    0..4   magic: b"CNTO"
    4..8   version: u32 = 1
    8..12  entry_count: u32 = N
    12..16 key_pool_offset: u32
    16..20 text_pool_offset: u32
    20..24 jyut_pool_offset: u32

  Entries (N * 16 bytes, sorted by (key_bytes ASC, weight DESC)):
    0..4   key_off: u32   (offset into key_pool)
    4..8   text_off: u32  (offset into text_pool)
    8..12  jyut_off: u32  (offset into jyut_pool; length-prefixed u8)
    12..14 weight: u16    (0..65535, higher = more frequent)
    14     key_len: u8
    15     text_len: u8
"""

import math
import os
import re
import struct
import sys
import urllib.request
from pathlib import Path

BASE_URL = "https://raw.githubusercontent.com/rime/rime-cantonese/main"
FILES = {
    "chars.yaml": f"{BASE_URL}/jyut6ping3.chars.dict.yaml",
    "words.yaml": f"{BASE_URL}/jyut6ping3.words.dict.yaml",
    "phrase.yaml": f"{BASE_URL}/jyut6ping3.phrase.dict.yaml",
    "essay.txt": f"{BASE_URL}/essay-cantonese.txt",
}

TONE_RE = re.compile(r"[1-6]")


def ensure_sources(cache_dir: Path):
    cache_dir.mkdir(parents=True, exist_ok=True)
    for name, url in FILES.items():
        dest = cache_dir / name
        if not dest.exists():
            print(f"Downloading {url} -> {dest}")
            urllib.request.urlretrieve(url, dest)


def load_essay(path: Path) -> dict[str, int]:
    freq: dict[str, int] = {}
    with path.open("r", encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) >= 2:
                try:
                    freq[parts[0]] = int(parts[1])
                except ValueError:
                    pass
    return freq


def parse_dict_yaml(path: Path, is_char_table: bool, essay: dict[str, int]):
    entries = []
    in_body = False
    with path.open("r", encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\r\n")
            if not in_body:
                if line == "...":
                    in_body = True
                continue
            if not line or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) < 2:
                continue
            text = parts[0].strip()
            jyut = " ".join(parts[1].strip().lower().split())
            if not text or not jyut:
                continue

            # Toneless concatenated ASCII key
            key = TONE_RE.sub("", jyut).replace(" ", "")
            if not key.isascii() or not key.isalpha():
                continue
            key_b = key.encode("ascii")
            text_b = text.encode("utf-8")
            jyut_b = jyut.encode("ascii", errors="ignore")
            if len(key_b) > 64 or len(text_b) > 96 or len(jyut_b) > 120:
                continue

            # Base frequency from essay corpus
            base_freq = essay.get(text, 0)

            # Optional percentage weight in chars.yaml (e.g. "3%" or "0%")
            pct_mult = 1.0
            if len(parts) >= 3 and parts[2].strip().endswith("%"):
                try:
                    pct = float(parts[2].strip()[:-1])
                    if pct <= 0.0:
                        pct_mult = 0.05
                    else:
                        pct_mult = min(pct / 100.0, 1.0)
                except ValueError:
                    pass

            # Log-scale frequency into u16 (0..65535)
            # Boost common single chars slightly when matching single syllables,
            # while keeping high-freq words competitive.
            eff = base_freq * pct_mult
            if eff > 0:
                score = int(min(65000, 5000 + math.log1p(eff) * 3200))
            else:
                score = 800 if is_char_table else 400
                if pct_mult < 0.1:
                    score = 50

            entries.append((key_b, text_b, jyut_b, score))
    return entries


def build_dict(cache_dir: Path, out_path: Path):
    ensure_sources(cache_dir)
    essay = load_essay(cache_dir / "essay.txt")
    print(f"Loaded {len(essay)} essay frequency entries")

    raw_entries = []
    raw_entries.extend(parse_dict_yaml(cache_dir / "chars.yaml", True, essay))
    raw_entries.extend(parse_dict_yaml(cache_dir / "words.yaml", False, essay))
    raw_entries.extend(parse_dict_yaml(cache_dir / "phrase.yaml", False, essay))

    # Deduplicate by (key, text), keeping highest weight & best jyutping
    best: dict[tuple[bytes, bytes], tuple[bytes, int]] = {}
    for key_b, text_b, jyut_b, score in raw_entries:
        k = (key_b, text_b)
        prev = best.get(k)
        if prev is None or score > prev[1]:
            best[k] = (jyut_b, score)

    # Sort by (key_b ASC, weight DESC, text_b ASC)
    sorted_entries = sorted(
        ((k[0], k[1], v[0], v[1]) for k, v in best.items()),
        key=lambda e: (e[0], -e[3], e[1]),
    )
    print(f"Compiled {len(sorted_entries)} deduplicated entries")

    # Build deduplicated string pools
    key_pool = bytearray()
    key_map: dict[bytes, int] = {}
    text_pool = bytearray()
    text_map: dict[bytes, int] = {}
    jyut_pool = bytearray()
    jyut_map: dict[bytes, int] = {}

    index_buf = bytearray()
    for key_b, text_b, jyut_b, score in sorted_entries:
        key_off = key_map.get(key_b)
        if key_off is None:
            key_off = len(key_pool)
            key_map[key_b] = key_off
            key_pool.extend(key_b)

        text_off = text_map.get(text_b)
        if text_off is None:
            text_off = len(text_pool)
            text_map[text_b] = text_off
            text_pool.extend(text_b)

        jyut_off = jyut_map.get(jyut_b)
        if jyut_off is None:
            jyut_off = len(jyut_pool)
            jyut_map[jyut_b] = jyut_off
            jyut_pool.append(len(jyut_b))
            jyut_pool.extend(jyut_b)

        index_buf.extend(
            struct.pack(
                "<IIIHBB",
                key_off,
                text_off,
                jyut_off,
                score,
                len(key_b),
                len(text_b),
            )
        )

    header_size = 24
    key_pool_offset = header_size + len(index_buf)
    text_pool_offset = key_pool_offset + len(key_pool)
    jyut_pool_offset = text_pool_offset + len(text_pool)

    header = struct.pack(
        "<4sIIIII",
        b"CNTO",
        1,
        len(sorted_entries),
        key_pool_offset,
        text_pool_offset,
        jyut_pool_offset,
    )

    out_path.parent.mkdir(parents=True, exist_ok=True)
    with out_path.open("wb") as f:
        f.write(header)
        f.write(index_buf)
        f.write(key_pool)
        f.write(text_pool)
        f.write(jyut_pool)

    size_mb = out_path.stat().st_size / (1024 * 1024)
    print(f"Wrote {out_path} ({size_mb:.2f} MB)")


if __name__ == "__main__":
    cache = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/canto_dict_src")
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else Path("assets/canto.dict")
    build_dict(cache, out)
