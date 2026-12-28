#!/usr/bin/env python3

import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def main():
    binary = Path(sys.argv[1]).resolve()
    if not binary.name.startswith("boot_rom_hle_parity-") or len(sys.argv) != 2:
        os.execv(binary, [str(binary), *sys.argv[2:]])

    with tempfile.TemporaryDirectory() as tmp:
        scratch = Path(tmp)
        patched = scratch / binary.name
        shutil.copy2(binary, patched)
        patcher = Path(__file__).with_name("deatomize-coverage.py")
        report = subprocess.check_output([sys.executable, patcher, patched], text=True)
        print(report, end="", flush=True)
        if not re.search(r"de-atomized [1-9][0-9]* coverage counter increments\b", report):
            raise SystemExit("no boot/HLE coverage counter updates were patched")

        listing = subprocess.check_output(
            [patched, "--list", "--format=terse"],
            env={**os.environ, "LLVM_PROFILE_FILE": str(scratch / "list.profraw")},
            text=True,
        )
        tests = [
            line.removesuffix(": test")
            for line in listing.splitlines()
            if line.endswith(": test")
        ]
        if not tests or len(tests) != len(set(tests)):
            raise SystemExit("could not enumerate distinct boot/HLE tests")
        profiles = Path(os.environ["LLVM_PROFILE_FILE"]).parent.resolve()

        def run(test):
            fd, name = tempfile.mkstemp(prefix="boot-hle-", suffix=".profraw", dir=profiles)
            os.close(fd)
            print(f"Running boot/HLE coverage test: {test}", flush=True)
            result = subprocess.run(
                [patched, "--exact", test, "--test-threads=1"],
                env={**os.environ, "LLVM_PROFILE_FILE": name},
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
            )
            sys.stdout.buffer.write(result.stdout)
            sys.stdout.buffer.flush()
            if result.returncode == 0 and b"test result: ok. 1 passed; 0 failed; 0 ignored;" not in result.stdout:
                print(f"No passing test for {test}", file=sys.stderr)
                return 1
            if Path(name).stat().st_size == 0:
                print(f"No coverage profile for {test}", file=sys.stderr)
                return 1
            return result.returncode

        with ThreadPoolExecutor(max_workers=min(4, len(os.sched_getaffinity(0)))) as pool:
            failed = any(list(pool.map(run, tests)))
        return int(failed)


if __name__ == "__main__":
    sys.exit(main())
