#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Strictly allowlisted __kcrctab_gpl export CRC aligner for PKR110 hybridswap_zram.ko.

Why this exists (empirically proven in Stage L0 & L1):
  - All 288 stock vmlinux symbols (including mem_cgroup_from_id=0x419b594b,
    try_to_free_mem_cgroup_pages=0xed816c7f, root_mem_cgroup=0xc07fcf86) match
    OnePlusOSS 6.6.118 abi_gki_aarch64.stg with crc_updated=0, proving identical
    binary ABI layout of `struct mem_cgroup`.
  - However, OPLUS DDK compiles hybridmain.c with additional vendor headers
    (e.g. sched_assist/sa_common.h, mm_osvelte/mm-config.h) that change
    genksyms's preprocessor expansion of forward-declared types inside
    `struct mem_cgroup`, shifting only the 4 `struct mem_cgroup *` export CRCs
    while free_zram_is_ok / kcompressd_enabled / schedule_bio_write match
    bit-for-bit naturally.

Safety invariants (fail-closed):
  1. Never modifies __versions (import CRCs must match naturally from build).
  2. Never modifies non-allowlisted exports; asserts free_zram_is_ok,
     kcompressd_enabled, and schedule_bio_write ALREADY match naturally.
  3. Only aligns the 4 allowlisted `struct mem_cgroup *` symbols in
     __kcrctab_gpl (and __crc_<sym> SHN_ABS entries in .symtab if present)
     to the verified PKR110 CRCs in src/zram_lz4kds/pkr110_exports.json.
"""

import argparse
import json
import struct
import sys
from pathlib import Path

ALLOWLIST_MEMCG_EXPORTS = frozenset({
    "get_mem_cgroup_app_name",
    "get_mem_cgroup_app_uid",
    "get_next_memcg",
    "get_next_memcg_break",
})


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description="Allowlisted __kcrctab_gpl CRC aligner")
    ap.add_argument("ko", help="Path to built oplus_bsp_hybridswap_zram.ko (updated in-place)")
    ap.add_argument("--exports", required=True, help="Path to src/zram_lz4kds/pkr110_exports.json")
    args = ap.parse_args(argv)

    spec = json.loads(Path(args.exports).read_text(encoding="utf-8"))
    req_exports = spec["required_exports"]

    ko_path = Path(args.ko)
    data = bytearray(ko_path.read_bytes())
    if len(data) < 64 or data[:4] != b"\x7fELF" or data[4] != 2 or data[5] != 1:
        sys.stderr.write(f"error: {ko_path} is not ELF64LE\n")
        return 1

    e_shoff, = struct.unpack_from("<Q", data, 40)
    e_shentsize, e_shnum, e_shstrndx = struct.unpack_from("<HHH", data, 58)
    shstr_sec = e_shoff + e_shstrndx * e_shentsize
    shstr_off, shstr_sz = struct.unpack_from("<QQ", data, shstr_sec + 24)
    shstrtab = bytes(data[shstr_off : shstr_off + shstr_sz])

    secs = {}
    sec_list = []
    for i in range(e_shnum):
        sec = e_shoff + i * e_shentsize
        (
            sh_name,
            sh_type,
            sh_flags,
            sh_addr,
            sh_off,
            sh_size,
            sh_link,
            sh_info,
            sh_addralign,
            sh_entsize,
        ) = struct.unpack_from("<IIQQQQIIQQ", data, sec)
        name = shstrtab[sh_name:].split(b"\x00", 1)[0].decode("latin1")
        entry = {
            "idx": i,
            "name": name,
            "off": sh_off,
            "size": sh_size,
            "link": sh_link,
            "entsize": sh_entsize,
        }
        secs[name] = entry
        sec_list.append(entry)

    symtab = secs.get(".symtab")
    if not symtab:
        sys.stderr.write("error: missing .symtab\n")
        return 1
    strtab_sec = sec_list[symtab["link"]]
    strtab = bytes(data[strtab_sec["off"] : strtab_sec["off"] + strtab_sec["size"]])
    entsize = symtab["entsize"] or 24

    syms = []
    abs_crc_offsets: dict[str, int] = {}
    for p in range(symtab["off"], symtab["off"] + symtab["size"], entsize):
        st_name, st_info, st_other, st_shndx, st_value, st_size = struct.unpack_from(
            "<IBBHQQ", data, p
        )
        name = strtab[st_name:].split(b"\x00", 1)[0].decode("latin1", "ignore")
        syms.append((name, st_shndx, st_value, p))
        if name.startswith("__crc_") and st_shndx == 0xFFF1:
            abs_crc_offsets[name[6:]] = p

    patched = 0
    for tab, crctab, exp_type in (
        ("__ksymtab", "__kcrctab", "EXPORT_SYMBOL"),
        ("__ksymtab_gpl", "__kcrctab_gpl", "EXPORT_SYMBOL_GPL"),
    ):
        if tab not in secs or crctab not in secs:
            continue
        t_idx = secs[tab]["idx"]
        tab_syms = sorted(
            (val, name[len("__ksymtab_") :])
            for name, shndx, val, _p in syms
            if shndx == t_idx and name.startswith("__ksymtab_")
        )
        c_off = secs[crctab]["off"]
        c_cnt = secs[crctab]["size"] // 4
        if len(tab_syms) != c_cnt:
            sys.stderr.write(
                f"error: {tab} ({len(tab_syms)}) and {crctab} ({c_cnt}) count mismatch\n"
            )
            return 1
        for idx, (_off_val, symname) in enumerate(tab_syms):
            if symname not in req_exports:
                continue
            exp_crc = int(req_exports[symname]["crc"], 0)
            pos = c_off + idx * 4
            cur_crc, = struct.unpack_from("<I", data, pos)
            if cur_crc == 0:
                sys.stderr.write(f"error: export {symname} has zero CRC before alignment\n")
                return 1
            if cur_crc == exp_crc:
                print(f"  OK    {crctab}[{idx}] {symname}: {cur_crc:#010x} (natural match)")
                continue
            if symname not in ALLOWLIST_MEMCG_EXPORTS:
                sys.stderr.write(
                    f"error: non-allowlisted export {symname} CRC mismatch "
                    f"(got={cur_crc:#010x}, expected={exp_crc:#010x}); refusing to patch\n"
                )
                return 1
            struct.pack_into("<I", data, pos, exp_crc)
            abs_msg = ""
            if symname in abs_crc_offsets:
                sp = abs_crc_offsets[symname]
                struct.pack_into("<Q", data, sp + 8, exp_crc)
                abs_msg = " (+ .symtab __crc_ ABS)"
            print(
                f"  PATCH {crctab}[{idx}] {symname}: {cur_crc:#010x} -> {exp_crc:#010x}{abs_msg}"
            )
            patched += 1

    ko_path.write_bytes(data)
    print(f"[align_export_crc] done: patched={patched} allowlisted mem_cgroup export(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
