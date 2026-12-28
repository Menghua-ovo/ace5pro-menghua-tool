#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Generate Kbuild Module.symvers for PKR110 (6.6.118-android15-8-4k).

Combines:
  1. GKI abi.stg from OnePlusOSS/android_kernel_common_oneplus_sm8750
     (covers all ~10k GKI symbols, including any symbols newly referenced by LZ4KD/SDDC);
  2. Verified PKR110 stock overrides from src/zram_lz4kds/pkr110.symvers
     (288 vmlinux + 11 oplus_bsp_zsmalloc CRCs extracted during Stage L0).

Usage:
  python3 tools/gen_zram_symvers.py <kernel_tree_or_abi.stg> <out/Module.symvers> --override src/zram_lz4kds/pkr110.symvers
"""

import argparse
import re
import sys
from pathlib import Path

REQUIRED_ZSMALLOC_SYMS = (
    "zs_create_pool_oplus",
    "zs_destroy_pool_oplus",
    "zs_malloc_oplus",
    "zs_free_oplus",
    "zs_map_object_oplus",
    "zs_unmap_object_oplus",
    "zs_get_total_pages_oplus",
    "zs_huge_class_size_oplus",
    "zs_compact_oplus",
    "zs_pool_stats_oplus",
)


def locate_stg(src: Path) -> Path:
    if src.is_file():
        return src
    if src.is_dir():
        for rel in ("gki/aarch64/abi.stg", "android/abi_gki_aarch64.stg"):
            cand = src / rel
            if cand.is_file():
                return cand
    raise FileNotFoundError(
        f"cannot locate GKI abi.stg under {src} (checked gki/aarch64/abi.stg & android/abi_gki_aarch64.stg)"
    )


def parse_abi_stg(stg_text: str) -> dict[str, tuple[int, str, str]]:
    """Extract {symbol_name: (crc, module, export_type)} for defined elf_symbol blocks."""
    by_name: dict[str, tuple[int, str, str]] = {}
    in_sym = False
    name = None
    is_defined = False
    crc = None

    name_re = re.compile(r'^\s*name:\s*"([^"]+)"\s*$')
    crc_re = re.compile(r'^\s*crc:\s*(0x[0-9a-fA-F]+|\d+)\s*$')

    for line in stg_text.splitlines():
        s = line.strip()
        if s == "elf_symbol {":
            in_sym = True
            name = None
            is_defined = False
            crc = None
            continue
        if not in_sym:
            continue
        if s == "}":
            if is_defined and name is not None and crc is not None and crc != 0:
                by_name[name] = (crc, "vmlinux", "EXPORT_SYMBOL_GPL")
            in_sym = False
            continue
        if s == "is_defined: true":
            is_defined = True
            continue
        if name is None:
            m = name_re.match(line)
            if m:
                name = m.group(1)
                continue
        m = crc_re.match(line)
        if m:
            crc = int(m.group(1), 0)

    return by_name


def parse_override_symvers(path: Path) -> dict[str, tuple[int, str, str]]:
    overrides: dict[str, tuple[int, str, str]] = {}
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        parts = line.split()
        if len(parts) >= 2:
            crc = int(parts[0], 0)
            sym = parts[1].strip()
            mod = parts[2].strip() if len(parts) >= 3 else "vmlinux"
            exp = parts[3].strip() if len(parts) >= 4 else "EXPORT_SYMBOL_GPL"
            if crc != 0 and sym:
                overrides[sym] = (crc, mod, exp)
    return overrides


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description="Generate Module.symvers for PKR110 zram build")
    ap.add_argument("source", help="Path to kernel tree directory or abi.stg file")
    ap.add_argument("output", help="Output Module.symvers path")
    ap.add_argument("--override", required=True, help="PKR110 verified symvers override file")
    args = ap.parse_args(argv)

    stg_path = locate_stg(Path(args.source))
    by_name = parse_abi_stg(stg_path.read_text(encoding="utf-8"))
    if len(by_name) < 1000:
        sys.stderr.write(f"error: parsed too few symbols ({len(by_name)}) from {stg_path}\n")
        return 1

    ov_path = Path(args.override)
    overrides = parse_override_symvers(ov_path)
    diff_cnt = 0
    added_cnt = 0
    for sym, entry in overrides.items():
        if sym in by_name:
            if by_name[sym][0] != entry[0]:
                diff_cnt += 1
        else:
            added_cnt += 1
        by_name[sym] = entry

    print(
        f"loaded {len(by_name)} symbols ({stg_path.name} + {len(overrides)} overrides: "
        f"crc_updated={diff_cnt}, vendor_added={added_cnt})"
    )

    missing = [s for s in ("module_layout", *REQUIRED_ZSMALLOC_SYMS) if s not in by_name]
    if missing:
        sys.stderr.write(f"error: missing required symbols: {missing}\n")
        return 1

    out_path = Path(args.output)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    lines = [
        f"{crc:#010x}\t{name}\t{mod}\t{exp}\t\n"
        for name, (crc, mod, exp) in sorted(by_name.items())
    ]
    out_path.write_text("".join(lines), encoding="utf-8", newline="\n")
    print(f"wrote {out_path} ({len(lines)} lines)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
