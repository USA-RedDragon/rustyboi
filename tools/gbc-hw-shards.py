#!/usr/bin/env python3

import argparse
import json
import subprocess
from pathlib import Path

MANIFEST = Path(__file__).resolve().parent.parent / "rustyboi-test-runner/suites/gbc_hw_tests.manifest"
SHARDS = 4
TOTAL = 342
FLOOR = 338
KNOWN = {
    ("gbc-hw-tests/dma/hdma_timing_fine", "cgb", "real_gbc.sav"):
        "first mismatch at offset 0x0001: expected 0xB9, got 0xB7",
    ("gbc-hw-tests/dma/hdma_timing_fine#agb", "cgb", "real_gba_sp.sav"):
        "first mismatch at offset 0x0001: expected 0xB9, got 0xB7",
    ("gbc-hw-tests/serial/sc_change_freq_gbc#agb", "cgb", "sc_change_freq_gbc.gbasp.sav"):
        "first mismatch at offset 0x0899: expected 0xF6, got 0xB5",
    ("gbc-hw-tests/timers/tac_set_disabled#agb", "cgb", "real_gba_sp.sav"):
        "first mismatch at offset 0x638E: expected 0xFD, got 0xFC",
}


def manifest_rows():
    rows = {}
    for line in MANIFEST.read_text().splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        name, mode, grading, rom, oracle, *_ = line.split("|")
        if mode not in {"dmg", "cgb"} or grading != "sram":
            raise ValueError(f"unexpected manifest case: {name}")
        key = rom, mode, Path(oracle).name
        if key in rows:
            raise ValueError(f"duplicate manifest case: {key}")
        rows[key] = name, oracle
    known_names = {case[0] for case in KNOWN}
    known_rows = [(name, mode, oracle) for (_, mode, oracle), (name, _) in rows.items()
                  if name in known_names]
    if len(rows) != TOTAL or len(known_rows) != len(KNOWN) or set(known_rows) != set(KNOWN):
        raise ValueError("manifest does not match the recorded board inventory")
    return rows


def identity(row):
    return tuple(row[field] for field in ("rom", "mode", "oracle"))


def read_result(path, expected):
    result = json.loads(path.read_text())
    cases = {}
    for case in result["cases"]:
        key = identity(case)
        if key in cases:
            raise ValueError(f"{path}: duplicate case: {key}")
        if type(case["passed"]) is not bool:
            raise ValueError(f"{path}: invalid result for {key}")
        cases[key] = case["passed"]
    if set(cases) != set(expected):
        missing = len(set(expected) - set(cases))
        unexpected = len(set(cases) - set(expected))
        raise ValueError(f"{path}: missing {missing} cases; unexpected {unexpected} cases")
    failed = {key for key, passed in cases.items() if not passed}
    details = {}
    for failure in result["failures"]:
        key = identity(failure)
        if key in details or not isinstance(failure["detail"], str):
            raise ValueError(f"{path}: invalid or duplicate failure record for {key}")
        details[key] = failure["detail"]
    if set(details) != failed or (
        result["total"], result["passed"], result["failed"], result["skipped_roms"]
    ) != (len(cases), len(cases) - len(failed), len(failed), 0):
        raise ValueError(f"{path}: summary does not match recorded cases")
    return cases, details


def run(args, expected, rows):
    fixtures = {file for key in expected for file in (key[0], rows[key][1])}
    for name in sorted(fixtures):
        path = Path(name)
        if not path.is_file():
            raise ValueError(f"missing public fixture: {path}")
        with path.open("rb") as fixture:
            if not fixture.read(1):
                raise ValueError(f"empty public fixture: {path}")
    if args.jobs < 1:
        raise ValueError("jobs must be positive")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.unlink(missing_ok=True)
    cmd = [args.runner, "--manifest", MANIFEST, "--mode", "dmg,cgb", "--frames", "800",
           "--jobs", str(args.jobs), "--json", args.output, "--json-cases"]
    if args.shard:
        cmd.extend(("--shard", f"{args.shard}/{SHARDS}"))
    rc = subprocess.run(cmd).returncode
    if rc not in (0, 1):
        raise ValueError(f"runner exited {rc}")
    _, failures = read_result(args.output, expected)
    if rc != bool(failures):
        raise ValueError(f"runner exit {rc} does not match its failures")


def reduce(args, rows):
    expected = list(rows)
    artifacts = [args.directory / f"gbc-hw-armv7-shard-{n}" for n in range(1, SHARDS + 1)]
    if set(args.directory.iterdir()) != set(artifacts):
        raise ValueError("expected exactly four numbered ARMv7 shard artifacts")
    paths = [artifact / f"shard-{n}.json" for n, artifact in enumerate(artifacts, 1)]
    for path in paths:
        if not path.parent.is_dir() or list(path.parent.iterdir()) != [path]:
            raise ValueError(f"missing or invalid shard artifact: {path.parent}")
    cases, failures = {}, {}
    for n, path in enumerate(paths):
        part, details = read_result(path, expected[n::SHARDS])
        if cases.keys() & part.keys():
            raise ValueError(f"{path}: duplicate case across shards")
        cases.update(part)
        failures.update(details)
    passed = sum(cases.values())
    print(f"gbc_hw_tests: {passed}/{TOTAL} passed; {len(failures)} failures; floor {FLOOR}")
    unexpected = []
    for key, detail in sorted(failures.items()):
        name, oracle = rows[key]
        print(f"{name}: {detail}")
        known = KNOWN.get((name, key[1], key[2]))
        if known is None or detail != f"SRAM dump {oracle}: {known}":
            unexpected.append(name)
    if passed < FLOOR or unexpected:
        raise ValueError(f"gbc_hw_tests regression ({len(unexpected)} unexpected failures)")
    if args.compare:
        whole_cases, whole_failures = read_result(args.compare, expected)
        if (cases, failures) != (whole_cases, whole_failures):
            raise ValueError("shards differ from the unsplit case verdicts or failure details")
        print("Sharded and unsplit results agree on every case and failure detail")


def main():
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(dest="command", required=True)
    launch = commands.add_parser("run")
    launch.add_argument("--runner", type=Path, required=True)
    launch.add_argument("--output", type=Path, required=True)
    launch.add_argument("--jobs", type=int, required=True)
    launch.add_argument("--shard", type=int, choices=range(1, SHARDS + 1))
    merge = commands.add_parser("reduce")
    merge.add_argument("directory", type=Path)
    merge.add_argument("--compare", type=Path)
    args = parser.parse_args()
    try:
        rows = manifest_rows()
        if args.command == "run":
            keys = list(rows)
            run(args, keys[args.shard - 1::SHARDS] if args.shard else keys, rows)
        else:
            reduce(args, rows)
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
