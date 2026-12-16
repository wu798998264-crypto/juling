"""Diagnose secondary Rust test panics. The original CI gate stays failed."""

from pathlib import Path
import re
import subprocess
import sys


def poisoned_tests(log):
    names = set()
    lines = log.splitlines()
    for header, error in zip(lines, lines[1:]):
        if "PoisonError" not in error:
            continue
        match = re.search(r"thread '([a-zA-Z0-9_:]+)' (?:\(\d+\) )?panicked at ", header)
        if match:
            names.add(match.group(1))
    return sorted(names)


def test_program(log, workspace):
    # Only accept Cargo's Juling library test binary, under this checkout.
    # Use the file that just ran instead of starting a build for each case.
    log = re.sub(r"\x1b\[[0-9;]*m", "", log)
    match = re.search(r"Running unittests src/lib\.rs \(([^\n]+)\)", log)
    if not match:
        raise ValueError("Missing Cargo test program")
    program = Path(match.group(1)).resolve(strict=True)
    relative = program.relative_to(workspace.resolve() / "target" / "debug")
    if not re.fullmatch(
        r"(?:build/juling/([a-f0-9]{16})/out/juling_lib-\1|deps/juling_lib-[a-f0-9]{16})",
        relative.as_posix(),
    ) or not program.is_file():
        raise ValueError("Unexpected Juling test program")
    return program


def run_one(program, name):
    try:
        result = subprocess.run(
            [str(program), "--exact", name, "--test-threads=1"],
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=90,
            encoding="utf-8", errors="replace",
        )
    except subprocess.TimeoutExpired:
        return "timeout"
    if result.returncode == 0 and "test result: ok. 1 passed; 0 failed;" in result.stdout:
        return "passed"
    if "test result: FAILED." in result.stdout:
        return "failed"
    return "unverified"


if __name__ == "__main__":
    log = Path(sys.argv[1]).read_text(encoding="utf-8", errors="replace")
    cases = poisoned_tests(log)
    program = test_program(log, Path(__file__).resolve().parents[1]) if cases else None
    verified = 0
    for case in cases:
        status = run_one(program, case)
        print(f"Isolated lock diagnostic {status} {case}", flush=True)
        verified += status == "passed"
    print(f"Isolated passes {verified}/{len(cases)}. Original test result unchanged.")
    sys.exit(int(verified != len(cases)))
