#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Hard ELF / ABI / Bidirectional CRC Gate for PKR110 oplus_bsp_hybridswap_zram.ko.

Zero third-party dependencies (pure Python stdlib). Read-only verification; exits non-zero on any failure.

Seven mandatory gates:
  1. ELF64 AArch64 + vermagic KMI (vermagic_kmi, default kmi / mod_unload / modversions / aarch64) + GPL license
  2. ABI struct layout: .gnu.linkonce.this_module == 0x600, init_module == 0x188, cleanup_module == 0x5b8
  3. Security instrumentation: init_module kCFI hash == 0x36b1c5a6, .note.gnu.property PAC=1,
     stack canary offset == 1568
  4. Upstream dependency isolation: depends only on {} or {oplus_bsp_zsmalloc}
  5. Import symbol & __versions CRC gate: all __versions CRCs non-zero, 100% match against
     PKR110 stock overrides (src/zram_lz4kds/pkr110.symvers) and build Module.symvers (if supplied)
  6. Export symbol & __kcrctab CRC gate: all 7 stock exported symbols present with exact
     export type (__ksymtab vs __ksymtab_gpl) and bit-identical CRC vs src/zram_lz4kds/pkr110_exports.json
  7. LZ4KDS functionality gate: core SDDC/LZ4KD symbols, module parameters, and sysfs strings present

Usage:
  python3 tools/verify_zram_ko.py <path/to/oplus_bsp_hybridswap_zram.ko> \
      --exports src/zram_lz4kds/pkr110_exports.json \
      --pkr-symvers src/zram_lz4kds/pkr110.symvers \
      [--build-symvers /tmp/kt/Module.symvers] \
      [--allow-stock-no-lz4kds]
"""

import argparse
import json
import re
import struct
import sys
from pathlib import Path

MRS_SP_EL0_BASE = 0xD5384100
MRS_MASK = 0xFFFFFFE0
LDR_X_UNSIGNED_BASE = 0xF9400000
LDR_MASK = 0xFFC00000

NT_GNU_PROPERTY_TYPE_0 = 5
GNU_PROPERTY_AARCH64_FEATURE_1_AND = 0xC0000000
GNU_PROPERTY_AARCH64_FEATURE_1_PAC = 1 << 1

REQUIRED_LZ4KDS_SYMS = (
    "crystal_sddc_create",
    "crystal_sddc_read_page",
    "crystal_lz4kd_encode",
    "crystal_lz4kd_decode",
    "crystal_lz4kd_encode_delta",
    "crystal_lz4kd_decode_delta",
)

REQUIRED_LZ4KDS_PARAMS = (
    "zram_algo",
    "zram_size_mb",
    "lz4kds_nodegrade",
    "selftest_codec",
    "selftest_io",
    "kcompressd_enable",
)

ALLOWED_DEPENDS = frozenset({"", "oplus_bsp_zsmalloc"})


class GateError(Exception):
    pass


def fail(msg: str) -> None:
    raise GateError(msg)


def parse_elf64(path: Path) -> dict:
    data = path.read_bytes()
    if len(data) < 64 or data[:4] != b"\x7fELF":
        fail(f"{path} is not an ELF file")
    if data[4] != 2 or data[5] != 1:
        fail(f"{path} is not ELF64 little-endian")
    e_machine, = struct.unpack_from("<H", data, 18)
    if e_machine != 183:  # EM_AARCH64
        fail(f"e_machine={e_machine}, expected EM_AARCH64 (183)")

    e_shoff, = struct.unpack_from("<Q", data, 40)
    e_shentsize, e_shnum, e_shstrndx = struct.unpack_from("<HHH", data, 58)
    shstr_sec = e_shoff + e_shstrndx * e_shentsize
    shstr_off, shstr_sz = struct.unpack_from("<QQ", data, shstr_sec + 24)
    shstrtab = data[shstr_off : shstr_off + shstr_sz]

    sections: dict[str, dict] = {}
    sec_list: list[dict] = []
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
            "type": sh_type,
            "flags": sh_flags,
            "addr": sh_addr,
            "off": sh_off,
            "size": sh_size,
            "link": sh_link,
            "info": sh_info,
            "entsize": sh_entsize,
            "data": data[sh_off : sh_off + sh_size] if sh_type != 8 else b"",
        }
        sections[name] = entry
        sec_list.append(entry)

    # .modinfo
    modinfo: dict[str, list[str]] = {}
    if ".modinfo" not in sections:
        fail("missing .modinfo section")
    for raw in sections[".modinfo"]["data"].split(b"\x00"):
        if not raw:
            continue
        s = raw.decode("utf-8", "replace")
        if "=" in s:
            k, v = s.split("=", 1)
            modinfo.setdefault(k, []).append(v)

    # .symtab
    if ".symtab" not in sections:
        fail("missing .symtab section")
    symtab = sections[".symtab"]
    strtab = sec_list[symtab["link"]]["data"]
    entsize = symtab["entsize"] or 24
    syms = []
    defined_syms: dict[str, tuple[int, int, int]] = {}
    undef_syms: set[str] = set()
    crc_abs: dict[str, int] = {}
    for p in range(0, len(symtab["data"]), entsize):
        st_name, st_info, st_other, st_shndx, st_value, st_size = struct.unpack_from(
            "<IBBHQQ", symtab["data"], p
        )
        name = strtab[st_name:].split(b"\x00", 1)[0].decode("latin1", "ignore")
        syms.append((name, st_info, st_shndx, st_value, st_size))
        if not name:
            continue
        if st_shndx == 0:
            undef_syms.add(name)
        else:
            defined_syms[name] = (st_shndx, st_value, st_size)
            if name.startswith("__crc_") and st_shndx == 0xFFF1:
                crc_abs[name[6:]] = st_value

    # __versions
    versions: list[tuple[str, int]] = []
    if "__versions" not in sections:
        fail("missing __versions section (CONFIG_MODVERSIONS disabled?)")
    vdata = sections["__versions"]["data"]
    if len(vdata) == 0 or len(vdata) % 64 != 0:
        fail(f"invalid __versions size: {len(vdata)} (must be non-empty multiple of 64)")
    for p in range(0, len(vdata), 64):
        crc, = struct.unpack_from("<Q", vdata, p)
        sym = vdata[p + 8 : p + 64].split(b"\x00", 1)[0].decode("latin1", "ignore")
        if sym:
            versions.append((sym, crc))

    # __ksymtab / __ksymtab_gpl + __kcrctab / __kcrctab_gpl
    exports: dict[str, tuple[str, int | None, int | None]] = {}
    for tab, crctab, exp_type in (
        ("__ksymtab", "__kcrctab", "EXPORT_SYMBOL"),
        ("__ksymtab_gpl", "__kcrctab_gpl", "EXPORT_SYMBOL_GPL"),
    ):
        if tab not in sections:
            continue
        t_idx = sections[tab]["idx"]
        tab_syms = []
        for name, _info, shndx, val, _sz in syms:
            if shndx == t_idx and name.startswith("__ksymtab_"):
                tab_syms.append((val, name[len("__ksymtab_") :]))
        tab_syms.sort()
        crcs = []
        if crctab in sections:
            cd = sections[crctab]["data"]
            for p in range(0, len(cd), 4):
                crcs.append(struct.unpack_from("<I", cd, p)[0])
        for idx, (_off, symname) in enumerate(tab_syms):
            kcrc = crcs[idx] if idx < len(crcs) else None
            exports[symname] = (exp_type, kcrc, crc_abs.get(symname))

    return {
        "data": data,
        "sections": sections,
        "sec_list": sec_list,
        "modinfo": modinfo,
        "syms": syms,
        "defined_syms": defined_syms,
        "undef_syms": undef_syms,
        "versions": versions,
        "exports": exports,
    }


def parse_symvers_file(path: Path) -> dict[str, int]:
    out: dict[str, int] = {}
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        parts = line.split()
        if len(parts) >= 2:
            out[parts[1]] = int(parts[0], 0)
    return out


def check_note_pac(elf: dict) -> bool:
    sec = elf["sections"].get(".note.gnu.property")
    if not sec:
        fail("missing .note.gnu.property")
    nd = sec["data"]
    off = 0
    while off + 12 <= len(nd):
        namesz, descsz, ntype = struct.unpack_from("<III", nd, off)
        off += 12
        nm = nd[off : off + namesz].rstrip(b"\x00")
        off += (namesz + 3) & ~3
        desc = nd[off : off + descsz]
        off += (descsz + 3) & ~3
        if nm == b"GNU" and ntype == NT_GNU_PROPERTY_TYPE_0:
            p = 0
            while p + 8 <= len(desc):
                pt, psz = struct.unpack_from("<II", desc, p)
                p += 8
                if pt == GNU_PROPERTY_AARCH64_FEATURE_1_AND and psz >= 4:
                    val, = struct.unpack_from("<I", desc, p)
                    if val & GNU_PROPERTY_AARCH64_FEATURE_1_PAC:
                        return True
                p += (psz + 7) & ~7
    return False


def check_stack_canary(elf: dict, expected_off: int) -> tuple[int, dict[int, int]]:
    offs: dict[int, int] = {}
    for name, sec in elf["sections"].items():
        if name not in (".text", ".init.text", ".exit.text") and not name.startswith(".text."):
            continue
        d = sec["data"]
        if len(d) < 8:
            continue
        insns = struct.unpack_from(f"<{len(d)//4}I", d, 0)
        for i in range(len(insns) - 1):
            ins = insns[i]
            if (ins & MRS_MASK) != MRS_SP_EL0_BASE:
                continue
            rt = ins & 0x1F
            nxt = insns[i + 1]
            if (nxt & LDR_MASK) != LDR_X_UNSIGNED_BASE:
                continue
            if ((nxt >> 5) & 0x1F) != rt:
                continue
            off = ((nxt >> 10) & 0xFFF) * 8
            offs[off] = offs.get(off, 0) + 1
    # High offsets (>= 1024) are per-task stack canary loads; low offsets (e.g. 16) are current->field reads.
    canary_candidates = {k: v for k, v in offs.items() if k >= 1024}
    bad = {k: v for k, v in canary_candidates.items() if k != expected_off}
    if bad:
        fail(f"stack canary offset mismatch: found {bad}, expected {expected_off}")
    if expected_off not in canary_candidates:
        fail(f"expected stack canary offset {expected_off} not found (seen {offs})")
    return canary_candidates[expected_off], offs


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description="PKR110 oplus_bsp_hybridswap_zram.ko hard gate")
    ap.add_argument("ko", help="Path to oplus_bsp_hybridswap_zram.ko")
    ap.add_argument("--exports", required=True, help="Path to src/zram_lz4kds/pkr110_exports.json")
    ap.add_argument("--pkr-symvers", required=True, help="Path to src/zram_lz4kds/pkr110.symvers")
    ap.add_argument("--build-symvers", default="", help="Optional full build Module.symvers")
    ap.add_argument(
        "--allow-stock-no-lz4kds",
        action="store_true",
        help="Self-test mode for stock PKR110 KO (skips Gate 4 isolation and Gate 7 LZ4KDS checks)",
    )
    args = ap.parse_args(argv)

    spec = json.loads(Path(args.exports).read_text(encoding="utf-8"))
    abi = spec["abi"]
    pkr_symvers = parse_symvers_file(Path(args.pkr_symvers))
    build_symvers = parse_symvers_file(Path(args.build_symvers)) if args.build_symvers else {}

    elf = parse_elf64(Path(args.ko))
    mi = elf["modinfo"]

    # Gate 1: vermagic & license
    print("== Gate 1: vermagic & license ==")
    vermagics = mi.get("vermagic", [])
    if not vermagics:
        fail("missing vermagic in .modinfo")
    vm = vermagics[0]
    kmi = spec["kmi"]
    # 单次编译产物仍是 6.6.118 树；6689 基线用 vermagic_kmi 声明构建树 token，
    # kmi 字段保留运行时目标 KMI（两者都必须是同分支 6.6-android15-8）。
    vermagic_kmi = spec.get("vermagic_kmi", kmi)
    for label, value in (("kmi", kmi), ("vermagic_kmi", vermagic_kmi)):
        if not re.fullmatch(r"6\.6\.\d+-android15-8", value):
            fail(f"{label} '{value}' is not a 6.6-android15-8 KMI")
    for token in (vermagic_kmi, "mod_unload", "modversions", "aarch64"):
        if token not in vm:
            fail(f"vermagic '{vm}' missing required token '{token}'")
    lic = mi.get("license", [""])[0]
    if "GPL" not in lic:
        fail(f"non-GPL license in .modinfo: '{lic}'")
    print(f"  PASS: vermagic='{vm}' | license='{lic}'")

    # Gate 2: ABI layout
    print("== Gate 2: this_module ABI layout ==")
    exp_tm = int(abi["this_module_size"], 0)
    exp_init = int(abi["init_module_off"], 0)
    exp_exit = int(abi["cleanup_module_off"], 0)
    tm = elf["sections"].get(".gnu.linkonce.this_module")
    if not tm or tm["size"] != exp_tm:
        fail(f".gnu.linkonce.this_module size={hex(tm['size']) if tm else None}, expected {hex(exp_tm)}")
    rtm = elf["sections"].get(".rela.gnu.linkonce.this_module")
    if not rtm:
        fail("missing .rela.gnu.linkonce.this_module")
    relocs: dict[str, int] = {}
    for p in range(0, len(rtm["data"]), 24):
        r_offset, r_info, _r_addend = struct.unpack_from("<QQq", rtm["data"], p)
        sidx = r_info >> 32
        sname = elf["syms"][sidx][0] if sidx < len(elf["syms"]) else ""
        relocs[sname] = r_offset
    if relocs.get("init_module") != exp_init:
        fail(f"init_module reloc off={relocs.get('init_module')}, expected {hex(exp_init)}")
    if relocs.get("cleanup_module") != exp_exit:
        fail(f"cleanup_module reloc off={relocs.get('cleanup_module')}, expected {hex(exp_exit)}")
    print(f"  PASS: this_module={hex(tm['size'])}, init={hex(exp_init)}, exit={hex(exp_exit)}")

    # Gate 3: kCFI / PAC / Stack Canary
    print("== Gate 3: kCFI, PAC & Stack Canary ==")
    exp_cfi = int(abi["init_kcfi_hash"], 0)
    if "init_module" not in elf["defined_syms"]:
        fail("init_module symbol not defined")
    shndx, val, _sz = elf["defined_syms"]["init_module"]
    if val < 4:
        fail(f"init_module offset {hex(val)} too small for kCFI prefix")
    cfi_word, = struct.unpack_from("<I", elf["sec_list"][shndx]["data"], val - 4)
    if cfi_word != exp_cfi:
        fail(f"init_module kCFI hash={hex(cfi_word)}, expected {hex(exp_cfi)}")
    if abi.get("pac_required", True) and not check_note_pac(elf):
        fail("PAC bit not set in .note.gnu.property")
    canary_hits, all_offs = check_stack_canary(elf, int(abi["stack_canary_off"]))
    print(f"  PASS: kCFI={hex(cfi_word)}, PAC=True, stack_canary@{abi['stack_canary_off']} ({canary_hits} sites, all={all_offs})")

    # Gate 4: Upstream dependency isolation
    print("== Gate 4: upstream dependency isolation ==")
    deps_raw = ",".join(mi.get("depends", [])).strip()
    deps = {d.strip() for d in deps_raw.split(",") if d.strip()}
    if args.allow_stock_no_lz4kds:
        print(f"  SKIP (stock self-test mode): depends={sorted(deps)}")
    else:
        extra_deps = deps - ALLOWED_DEPENDS
        if extra_deps:
            fail(f"unexpected vendor module dependencies: {sorted(extra_deps)} (allowed: {sorted(ALLOWED_DEPENDS - {''})})")
        if "oplus_bsp_zsmalloc" not in deps:
            fail(f"expected oplus_bsp_zsmalloc in depends, got {sorted(deps)}")
        print(f"  PASS: depends={sorted(deps)}")

    # Gate 5: Import symbols & __versions CRCs
    print("== Gate 5: import symbols & __versions CRCs ==")
    zero_crcs = [s for s, c in elf["versions"] if c == 0]
    if zero_crcs:
        fail(f"zero CRC imports detected ({len(zero_crcs)}): {zero_crcs[:10]}")
    mismatched = []
    unknown = []
    for sym, crc in elf["versions"]:
        if sym in pkr_symvers:
            if crc != pkr_symvers[sym]:
                mismatched.append((sym, hex(crc), hex(pkr_symvers[sym])))
        elif build_symvers:
            if sym not in build_symvers:
                unknown.append(sym)
            elif crc != build_symvers[sym]:
                mismatched.append((sym, hex(crc), hex(build_symvers[sym])))
        elif not args.allow_stock_no_lz4kds:
            unknown.append(sym)
    if mismatched:
        for sym, got, exp in mismatched[:20]:
            sys.stderr.write(f"  CRC MISMATCH (import): {sym}: got={got}, expected={exp}\n")
        fail(f"{len(mismatched)} import CRC mismatches")
    if unknown:
        sys.stderr.write(f"  UNKNOWN IMPORTS ({len(unknown)}): {unknown[:20]}\n")
        fail(f"{len(unknown)} import symbols not found in symvers baseline")
    print(f"  PASS: {len(elf['versions'])} versioned imports all non-zero & matched")

    # Gate 6: Export symbols & __kcrctab CRCs
    print("== Gate 6: 7 required export symbols & __kcrctab CRCs ==")
    req_exports = spec["required_exports"]
    exp_errors = []
    for sym, info in sorted(req_exports.items()):
        exp_type = info["export_type"]
        exp_crc = int(info["crc"], 0)
        if sym not in elf["exports"]:
            exp_errors.append(f"MISSING export: {sym} (expected {exp_type} {hex(exp_crc)})")
            continue
        got_type, got_kcrc, got_abs = elf["exports"][sym]
        got_crc = got_kcrc if got_kcrc is not None else got_abs
        if got_type != exp_type:
            exp_errors.append(f"EXPORT TYPE MISMATCH {sym}: got={got_type}, expected={exp_type}")
        if got_crc != exp_crc:
            exp_errors.append(
                f"EXPORT CRC MISMATCH {sym}: got={hex(got_crc) if got_crc is not None else None}, expected={hex(exp_crc)}"
            )
    if exp_errors:
        for e in exp_errors:
            sys.stderr.write("  " + e + "\n")
        fail(f"export symbol/CRC gate failed ({len(exp_errors)} error(s))")
    print(f"  PASS: all {len(req_exports)} required exports & __kcrctab CRCs 100% matched")

    # Gate 7: LZ4KDS functionality checks
    print("== Gate 7: LZ4KDS symbols, module params & sysfs strings ==")
    if args.allow_stock_no_lz4kds:
        print("  SKIP (stock self-test mode)")
    else:
        missing_syms = [s for s in REQUIRED_LZ4KDS_SYMS if s not in elf["defined_syms"]]
        if missing_syms:
            fail(f"missing LZ4KDS core symbols: {missing_syms}")
        parms = {p.split(":", 1)[0] for p in mi.get("parm", [])}
        missing_parms = [p for p in REQUIRED_LZ4KDS_PARAMS if p not in parms]
        if missing_parms:
            fail(f"missing required module params: {missing_parms} (have: {sorted(parms)})")
        blob = b"".join(
            sec["data"]
            for n, sec in elf["sections"].items()
            if n.startswith(".rodata") or n == ".modinfo"
        )
        for needle in (b"lz4kds\x00", b"sddc_stat\x00"):
            if needle not in blob:
                fail(f"missing expected string {needle!r} in .rodata/.modinfo")
        print(
            f"  PASS: {len(REQUIRED_LZ4KDS_SYMS)} core symbols, "
            f"{len(REQUIRED_LZ4KDS_PARAMS)} params, lz4kds + sddc_stat verified"
        )

    print("ALL GATES PASSED")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except GateError as exc:
        sys.stderr.write(f"GATE FAILED: {exc}\n")
        sys.exit(1)
