#!/usr/bin/env python3
"""Compile Luau, decompile the bytecode, run both and compare what they print.

    cargo build --release
    LUAU_DIR=/path/to/luau python3 tests/roundtrip/run.py             # cases/
    LUAU_DIR=/path/to/luau python3 tests/roundtrip/run.py --fuzz 500  # random programs

LUAU_DIR holds `luau` and `luau-compile` from
https://github.com/luau-lang/luau/releases (or put them on PATH).
"""

import argparse
import concurrent.futures
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

from generate import generate

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
EXE = ".exe" if os.name == "nt" else ""
# optimization and debug levels of luau-compile
FLAGS = [("O0", "g0"), ("O1", "g0"), ("O1", "g1"), ("O1", "g2"), ("O2", "g0"), ("O2", "g2")]


def tool(name):
    directory = os.environ.get("LUAU_DIR")
    path = os.path.join(directory, name + EXE) if directory else shutil.which(name)
    if not path or not os.path.exists(path):
        sys.exit(f"{name} not found: set LUAU_DIR")
    return path


def run(command, timeout=10):
    try:
        return subprocess.run(command, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return None


def check(case, level, debug, tools, work):
    """Returns (name, problem or None), or None if the program itself fails."""
    luau, compiler, medal = tools
    # -O2 inlining can change the evaluation order, so the original has to run
    # at the level that the bytecode was compiled with
    expected = run([luau, f"-{level}", str(case)])
    if expected is None or expected.returncode != 0:
        return None
    name = f"{case.stem}.{level}{debug}"
    bytecode, source = work / f"{name}.bytecode", work / f"{name}.luau"
    bytecode.write_bytes(run([compiler, "--binary", f"-{level}", f"-{debug}", str(case)]).stdout)
    # plain luau-compile output is not encoded, unlike Roblox bytecode
    result = run([medal, "decompile", "-i", str(bytecode), "-o", str(source), "-e", "1"], 60)
    if result is None:
        return name, "decompiler timed out"
    if result.returncode != 0 or not source.exists():
        return name, "decompiler crashed"
    text = source.read_bytes()
    if b"-- failed to decompile" in text or b"-- Decompilation failed" in text:
        return name, "decompiler failed"
    actual = run([luau, str(source)])
    if actual is None:
        return name, "output timed out"
    if actual.returncode != 0:
        return name, "output raised an error"
    if actual.stdout != expected.stdout:
        return name, "output differs"
    return name, None


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--fuzz", type=int, metavar="N", help="test N random programs")
    parser.add_argument("--seed", type=int, default=0, help="first seed for --fuzz")
    parser.add_argument("--medal", default=str(ROOT / "target" / "release" / f"medal{EXE}"))
    args = parser.parse_args()

    tools = (tool("luau"), tool("luau-compile"), args.medal)
    if not os.path.exists(args.medal):
        sys.exit(f"{args.medal} not found: run `cargo build --release` first")
    work = pathlib.Path(tempfile.mkdtemp(prefix="shiny-roundtrip-"))
    if args.fuzz:
        cases = []
        for seed in range(args.seed, args.seed + args.fuzz):
            case = work / f"seed{seed:05d}.luau"
            case.write_text(generate(seed))
            cases.append(case)
    else:
        cases = sorted((HERE / "cases").glob("*.luau"))

    jobs = [(case, level, debug) for case in cases for level, debug in FLAGS]
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        results = [r for r in pool.map(lambda job: check(*job, tools, work), jobs) if r]

    failures = [(name, problem) for name, problem in results if problem]
    for name, problem in failures:
        print(f"FAIL {name}: {problem}")
    print(f"{len(results) - len(failures)}/{len(results)} passed")
    if failures:
        print(f"programs, bytecode and output are in {work}")
        sys.exit(1)
    shutil.rmtree(work)


if __name__ == "__main__":
    main()
