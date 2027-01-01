#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Compile and run the host C unit test for src/cvchg.c Hook G.

Extracts the live Hook G type definitions and state machine directly from
src/cvchg.c (or a caller-supplied C source via --cvchg) and compiles
tools/test_cvchg_hook_g.c with -Wall -Wextra -Werror -Wno-unused-parameter.

Usage:
  python3 tools/test_cvchg_hook_g.py [--cvchg path/to/cvchg.c]
"""

import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path


def extract_between(text: str, begin: str, end: str) -> str:
    i = text.find(begin)
    if i < 0:
        raise ValueError(f"missing begin marker: {begin}")
    j = text.find(end, i + len(begin))
    if j < 0:
        raise ValueError(f"missing end marker: {end}")
    return text[i + len(begin) : j]


def extract_hook_g_source(cvchg_text: str) -> str:
    """Extract Hook G types + logic from cvchg.c.

    Uses explicit markers on the fixed tree, and falls back to exact function
    boundaries so pre-fix baselines (e.g. git show HEAD:src/cvchg.c) can also
    be compiled to prove red-before-fix / green-after-fix.
    """
    if "/* CVCHG_HOOK_G_TYPES_BEGIN */" in cvchg_text:
        types_part = extract_between(
            cvchg_text,
            "/* CVCHG_HOOK_G_TYPES_BEGIN */",
            "/* CVCHG_HOOK_G_TYPES_END */",
        )
        logic_part = extract_between(
            cvchg_text,
            "/* CVCHG_HOOK_G_LOGIC_BEGIN */",
            "/* CVCHG_HOOK_G_LOGIC_END */",
        )
        return types_part + "\n" + logic_part

    # Fallback for pre-marker baselines (e.g., HEAD)
    t_begin = "#define PPS_IBAT_TARGET_2S"
    t_end = "/* 识别写通用目的寄存器的 ARM64 序言指令"
    l_begin = "static void pps_ibat_restore_locked("
    l_end = "static void __init pps_ibat_init_hook("
    ti = cvchg_text.find(t_begin)
    tj = cvchg_text.find(t_end, ti)
    li = cvchg_text.find(l_begin)
    lj = cvchg_text.find(l_end, li)
    if min(ti, tj, li, lj) < 0:
        raise ValueError("unable to locate Hook G sections in cvchg source")
    return cvchg_text[ti:tj] + "\n" + cvchg_text[li:lj]


def main(argv: list[str]) -> int:
    repo = Path(__file__).resolve().parent.parent
    ap = argparse.ArgumentParser(description="Run Hook G host C regression tests")
    ap.add_argument(
        "--cvchg",
        default=str(repo / "src" / "cvchg.c"),
        help="Path to cvchg.c source (default: src/cvchg.c)",
    )
    ap.add_argument("--cc", default=os.environ.get("CC", "gcc"), help="Host C compiler")
    args = ap.parse_args(argv)

    cvchg_path = Path(args.cvchg)
    harness_path = repo / "tools" / "test_cvchg_hook_g.c"
    extracted = extract_hook_g_source(cvchg_path.read_text(encoding="utf-8"))

    with tempfile.TemporaryDirectory(prefix="cvchg_hook_g_test_") as td:
        inc_path = Path(td) / "hook_g_extracted.inc"
        bin_path = Path(td) / "test_cvchg_hook_g"
        inc_path.write_text(extracted, encoding="utf-8", newline="\n")

        cmd = [
            args.cc,
            "-std=gnu11",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Wno-unused-parameter",
            "-I",
            td,
            str(harness_path),
            "-o",
            str(bin_path),
        ]
        comp = subprocess.run(cmd, capture_output=True, text=True)
        if comp.returncode != 0:
            sys.stderr.write(f"compile failed ({args.cc}):\n{comp.stderr}\n")
            return comp.returncode

        run = subprocess.run([str(bin_path)], capture_output=True, text=True)
        if run.stdout:
            sys.stdout.write(run.stdout)
        if run.stderr:
            sys.stderr.write(run.stderr)
        return run.returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
