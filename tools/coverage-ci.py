#!/usr/bin/env python3

import json
import os
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path.cwd()
TARGET = ROOT / "target/llvm-cov-target"
RUNNER = TARGET / "release/rustyboi-test-runner"
INVENTORY = TARGET / "coverage-tests.json"
OUTPUT = ROOT / "coverage-ci-output"
PUBLIC_TESTS = {"ext_lockstep", "wave_audio_path_equivalence"}
PUBLIC_FIXTURES = (
    "dmg-acid2/dmg-acid2.gb",
    "blargg/dmg_sound/dmg_sound.gb",
    "blargg/cgb_sound/cgb_sound.gb",
)


def inventory():
    rows = set()
    for line in sys.stdin:
        if not line.startswith("{"):
            continue
        item = json.loads(line)
        if (item.get("reason") == "compiler-artifact" and item.get("executable")
                and item["profile"]["test"]):
            executable = Path(item["executable"]).relative_to(ROOT)
            cwd = Path(item["manifest_path"]).parent.relative_to(ROOT)
            rows.add((str(executable), str(cwd), item["target"]["name"]))
    public = [name for _, _, name in rows if name in PUBLIC_TESTS]
    if sorted(public) != sorted(PUBLIC_TESTS) or not any(name == "boot_rom_hle_parity" for _, _, name in rows):
        raise SystemExit("coverage test inventory is incomplete")
    INVENTORY.write_text(json.dumps({"workspace": str(ROOT), "tests": sorted(rows)}))


def read_inventory():
    inventory = json.loads(INVENTORY.read_text())
    if inventory["workspace"] != str(ROOT):
        raise SystemExit("coverage binaries were built for a different checkout path")
    rows = inventory["tests"]
    if not rows or len(rows) != len(set(exe for exe, _, _ in rows)):
        raise SystemExit("coverage test inventory has missing or duplicate executables")
    return rows


def pack():
    version = TARGET / "coverage-rustc.txt"
    version.write_bytes(subprocess.check_output(["rustc", "-vV"]))
    with tarfile.open("coverage-build.tar", "w") as archive:
        for path in (RUNNER, INVENTORY, version, *(ROOT / exe for exe, _, _ in read_inventory())):
            archive.add(path, arcname=path.relative_to(ROOT), recursive=False)
        for path in sorted(TARGET.glob("*.profraw")):
            archive.add(path, arcname=OUTPUT.joinpath("build", path.name).relative_to(ROOT), recursive=False)


def prepare_profiles(group):
    dest = OUTPUT / group
    dest.mkdir(parents=True, exist_ok=False)
    return dest


def write_result(dest, grade):
    (dest / "profiles.json").write_text(json.dumps(sorted(path.name for path in dest.glob("*.profraw"))))
    (dest / "result").write_text(f"{grade}\n")


def run_tests(group):
    if group == "public-tests":
        for name in PUBLIC_FIXTURES:
            fixture = ROOT / "gb-test-roms" / name
            if not fixture.is_file() or fixture.stat().st_size == 0:
                raise SystemExit(f"missing public coverage fixture: {name}")
    dest = prepare_profiles(group)
    rows = [(exe, cwd, name) for exe, cwd, name in read_inventory()
            if (name in PUBLIC_TESTS) == (group == "public-tests")]
    if not rows:
        raise SystemExit("coverage test shard is empty")
    for exe, cwd, name in rows:
        prefix = Path(exe).name + "-"
        cmd = [ROOT / exe]
        if name == "boot_rom_hle_parity":
            cmd = [sys.executable, ROOT / "tools/run-coverage-test.py", *cmd]
        existing = set(dest.glob("*.profraw"))
        print(f"Running {name} coverage tests", flush=True)
        subprocess.run(cmd, cwd=ROOT / cwd, check=True,
                       env={**os.environ, "LLVM_PROFILE_FILE": str(dest / (prefix + "%p-%m.profraw"))})
        new = set(dest.glob("*.profraw")) - existing
        if not new or any(path.stat().st_size == 0 for path in new):
            raise SystemExit(f"coverage profiles missing for {name}")
    write_result(dest, 0)


def run_roms():
    dest = prepare_profiles("roms")
    rc = subprocess.run([ROOT / "tools/run-suites.sh", "all"],
                        env={**os.environ, "RB_SKIP_SETUP": "1", "RB_SKIP_BUILD": "1", "RB_SHARDS": "4",
                             "RB_BIN": str(RUNNER), "LLVM_PROFILE_FILE": str(dest / "%p-%m.profraw")}).returncode
    if rc not in (0, 1):
        raise SystemExit(f"incomplete ROM coverage (runner exit {rc})")
    suite_list = subprocess.check_output([ROOT / "tools/run-suites.sh", "list"], text=True)
    expected = 4 * (len(suite_list.splitlines()) - 1)
    files = list(dest.glob("*.profraw"))
    if expected <= 0 or len(files) != expected or any(path.stat().st_size == 0 for path in files):
        raise SystemExit(f"expected {expected} ROM coverage profiles, found {len(files)}")
    write_result(dest, rc)


def report():
    expected = (TARGET / "coverage-rustc.txt").read_bytes()
    if expected != subprocess.check_output(["rustc", "-vV"]):
        raise SystemExit("coverage report toolchain does not match the build")
    profiles = sorted((OUTPUT / "build").glob("*.profraw"))
    grade = []
    for group in ("firmware-tests", "public-tests", "roms"):
        folder = OUTPUT / group
        result = (folder / "result").read_text()
        if result not in ("0\n", "1\n"):
            raise SystemExit(f"invalid result for {group}")
        grade.append(int(result))
        shard = sorted(folder.glob("*.profraw"))
        names = json.loads((folder / "profiles.json").read_text())
        if not shard or [path.name for path in shard] != names or any(path.stat().st_size == 0 for path in shard):
            raise SystemExit(f"coverage profiles missing for {group}")
        profiles.extend(shard)
    tools = Path(subprocess.check_output(["rustc", "--print", "target-libdir"], text=True).strip()).parent / "bin"
    with tempfile.TemporaryDirectory(dir=ROOT) as tmp:
        merged = Path(tmp) / "combined.profdata"
        subprocess.run([tools / "llvm-profdata", "merge", "-sparse", "-o", merged, *profiles], check=True)
        output = Path(tmp) / "lcov.info"
        objects = [part for exe, _, _ in read_inventory() for part in ("-object", ROOT / exe)]
        with output.open("wb") as out:
            subprocess.run([tools / "llvm-cov", "export", "-format=lcov", f"-instr-profile={merged}",
                            RUNNER, *objects, r"--ignore-filename-regex=(\.cargo/registry|\.rustup/|/rustc/)"],
                           stdout=out, check=True)
        with output.open("rb") as contents:
            if not any(line.startswith(b"SF:") for line in contents):
                raise SystemExit("combined coverage report is empty")
        output.replace(ROOT / "lcov.info")
    return max(grade)


if __name__ == "__main__":
    commands = {"inventory": inventory, "pack": pack, "roms": run_roms, "report": report,
                "firmware-tests": lambda: run_tests("firmware-tests"),
                "public-tests": lambda: run_tests("public-tests")}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        raise SystemExit("expected inventory, pack, firmware-tests, public-tests, roms, or report")
    sys.exit(commands[sys.argv[1]]())
