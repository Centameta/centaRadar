#!/usr/bin/env python3
"""Verify workspace boundaries and the crates.io lockfile cooldown."""

import concurrent.futures
import datetime
import json
import subprocess
import tomllib
import urllib.request
from pathlib import Path


def index_path(name):
    match len(name):
        case 1 | 2:
            return f"{len(name)}/{name}"
        case 3:
            return f"3/{name[0]}/{name}"
        case _:
            return f"{name[:2]}/{name[2:4]}/{name}"


def check_publication(package, cutoff):
    name = package["name"]
    version = package["version"]
    with urllib.request.urlopen(
        f"https://index.crates.io/{index_path(name)}", timeout=30
    ) as response:
        for line in response:
            entry = json.loads(line)
            if entry["vers"] == version:
                published = datetime.datetime.fromisoformat(entry["pubtime"])
                if published > cutoff:
                    return f"{name} {version}: published less than three days ago"
                return None
    return f"{name} {version}: missing from crates.io"


def main():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"],
        text=True,
    ))
    execution = {"nautilus-execution", "nautilus-live", "nautilus-interactive-brokers"}
    research = {"trader-ingest", "trader-pit-store", "trader-mcp", "trader-agents"}
    errors = []
    for package in metadata["packages"]:
        crate = package["name"]
        for dependency in package["dependencies"]:
            name = dependency["name"]
            if (
                (crate == "trader-domain" and (
                    name in {"tokio", "rig-core"} or name.startswith("nautilus-")
                ))
                or (crate == "trader-strategy" and name in {"tokio", "rig-core"})
                or (crate in research and name in execution)
            ):
                errors.append(f"{crate}: forbidden direct dependency {name}")

    lock = tomllib.loads(Path("Cargo.lock").read_text())
    registry = "registry+https://github.com/rust-lang/crates.io-index"
    packages = [package for package in lock["package"] if "source" in package]
    crates_io = [package for package in packages if package["source"] == registry]
    for package in packages:
        if package["source"] != registry:
            errors.append(f"{package['name']}: only crates.io registry dependencies are allowed")
    for name in ("nautilus-core", "nautilus-model"):
        versions = {package["version"] for package in crates_io if package["name"] == name}
        if len(versions) != 1:
            errors.append(f"{name}: expected one locked version, found {sorted(versions)}")

    cutoff = datetime.datetime.now(datetime.UTC) - datetime.timedelta(days=3)
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        errors.extend(filter(None, pool.map(lambda p: check_publication(p, cutoff), crates_io)))
    if errors:
        raise SystemExit("\n".join(errors))
    print(f"Dependency boundaries and three-day cooldown passed ({len(crates_io)} packages).")


if __name__ == "__main__":
    main()
