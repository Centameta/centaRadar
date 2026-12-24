#!/usr/bin/env python3
"""Measure the production news normalizer on local UTF-8 HTML fixtures."""

import argparse
import subprocess
from pathlib import Path

import tiktoken


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--extractor", required=True, type=Path)
    parser.add_argument("fixtures", type=Path, nargs="+")
    args = parser.parse_args()
    tokenizer = tiktoken.get_encoding("cl100k_base")

    raw_total = clean_total = 0
    print(f"Tokenizer: {tokenizer.name} (tiktoken {tiktoken.__version__})")
    for path in args.fixtures:
        raw = path.read_bytes()
        clean = subprocess.run(
            [args.extractor.resolve()], input=raw, check=True, stdout=subprocess.PIPE
        ).stdout.decode("utf-8").removesuffix("\n")
        raw_count = len(tokenizer.encode_ordinary(raw.decode("utf-8")))
        clean_count = len(tokenizer.encode_ordinary(clean))
        if not raw_count or not clean_count:
            raise SystemExit(f"{path}: fixture or extract has no tokens")
        raw_total += raw_count
        clean_total += clean_count
        print(f"{path}: {raw_count} raw, {clean_count} clean")

    reduction = 100 * (raw_total - clean_total) / raw_total
    print(f"Total: {raw_total} raw, {clean_total} clean; {reduction:.2f}% reduction")
    if 100 * clean_total > 15 * raw_total:
        raise SystemExit("News token reduction is below 85%")


if __name__ == "__main__":
    main()
