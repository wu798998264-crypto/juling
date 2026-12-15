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


def run_one(name):
    try:
        result = subprocess.run(
            ["cargo", "test", "--lib", "--locked", "--", "--exact", name, "--test-threads=1"],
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
    verified = 0
    for case in cases:
        status = run_one(case)
        print(f"Isolated lock diagnostic {status} {case}", flush=True)
        verified += status == "passed"
    print(f"Isolated passes {verified}/{len(cases)}. Original test result unchanged.")
    sys.exit(int(verified != len(cases)))
