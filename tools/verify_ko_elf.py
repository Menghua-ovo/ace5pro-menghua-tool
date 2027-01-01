#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
# ============================================================================
# verify_ko_elf.py —— cvchg.ko 多 KMI ELF / ABI / CRC 强门禁
#
# 从上游 op13-cvchg v2.4.1 的 src/build.sh 内联校验逻辑抽取并加固，供本地与
# GitHub Actions 共用。只读校验，不修改 .ko。
#
# 六项门禁（任一失败即 exit 1）：
#   1. 外部未定义符号 100% 落在 GKI 11 符号白名单内（零新增）；
#   2. __versions / __version_ext_crcs 非空、格式严格对齐（len(cd)==len(names)*4）、
#      全部 CRC 非零、100% 覆盖 SHN_UNDEF 符号，并在传入 --symvers 时强校验逐位匹配；
#   3. .gnu.linkonce.this_module 大小 == --tm-size（6.1=0x440 / 6.6=0x600 /
#      6.12=0x640 / 6.18=0x680，必须精确匹配，0 不接受）；
#   4. .rela.gnu.linkonce.this_module 中 init_module / cleanup_module 重定位偏移
#      （6.6=0x188/0x5b8，6.12=0x188/0x5f8，6.18=0x178/0x600；传 0 或空串时
#      只校验两个符号的重定位存在，跳过固定偏移数值比对）；
#   5. init_module 前 4 字节 kCFI 哈希（默认 0x36b1c5a6，传 0 或空串时只校验
#      st_value >= 4 且前置 4 字节可读），且 .note.gnu.property 含 PAC 位
#      （--skip-pac-note 可跳过，供 6.12/6.18/6.1 等 SCS 构建使用）；
#   6. .modinfo/.rodata 含 ko_abi、tfg_stat、svooc_stat、pps_unlock_stat、
#      svooc_canary、pps_unlock_55w、pps_ibat_target_ma 参数（ko_abi=10）；若代码
#      存在 `mrs Xt, sp_el0` 栈保护读金丝雀，则紧随其后的 LDR 偏移必须 ==
#      --stack-canary-off（传 0 或空串时跳过偏移比对）。
#
# 用法：
#   python3 tools/verify_ko_elf.py path/to/cvchg.ko
# 默认值即 6.6-android15-8-4k 满血门禁（6 项全开）：
#   --tm-size 0x600 --init-off 0x188 --exit-off 0x5b8
#   --cfi-hash 0x36b1c5a6 --stack-canary-off 1568
# 非 6.6 KMI 示例（6.12-android16-6-4k）：
#   --tm-size 0x640 --init-off 0x188 --exit-off 0x5f8
#   --cfi-hash 0 --stack-canary-off 0 --skip-pac-note
# 参数解析自检（不读 ELF）：
#   python3 tools/verify_ko_elf.py --self-check
# 依赖：pyelftools（python3-pyelftools）
# ============================================================================
import argparse
import struct
import sys

# GKI 11 符号白名单（与 tools/gen_symvers.py 的 REQUIRED_SYMS 保持一致）
GKI66_SYMBOL_WHITELIST = {
    "module_layout",
    "_printk",
    "memset",
    "memcpy",
    "register_kprobe",
    "unregister_kprobe",
    "__stack_chk_fail",
    "alt_cb_patch_nops",
    "kstrtoint",
    "param_ops_bool",
    "param_ops_int",
}

# 必须出现在模块参数里的 7 个参数（ko_abi=10 / T_FG / SVOOC / Hook G）
REQUIRED_MODULE_PARAMS = (
    "ko_abi",
    "tfg_stat",
    "svooc_stat",
    "pps_unlock_stat",
    "svooc_canary",
    "pps_unlock_55w",
    "pps_ibat_target_ma",
)

# AArch64 指令编码常量
MRS_SP_EL0_BASE = 0xD5384100  # mrs Xt, sp_el0（Rt = 低 5 位）
LDR_X_UNSIGNED_BASE = 0xF9400000  # ldr Xt, [Xn, #imm12*8]
MRS_MASK = 0xFFFFFFE0
LDR_MASK = 0xFFC00000

# GNU property note
NT_GNU_PROPERTY_TYPE_0 = 5
GNU_PROPERTY_AARCH64_FEATURE_1_AND = 0xC0000000
GNU_PROPERTY_AARCH64_FEATURE_1_PAC = 1 << 1


class GateError(Exception):
    pass


def fail(msg):
    raise GateError(msg)


def get_section(ef, name):
    sec = ef.get_section_by_name(name)
    return sec


def parse_opt_i64(raw, name):
    """把可跳过的期望值解析为 Optional[int]：空串或 0 表示跳过该项数值比对。"""
    s = (raw or "").strip()
    if s == "":
        return None
    try:
        v = int(s, 0)
    except ValueError:
        fail("--%s 不是合法整数: %r" % (name, raw))
    if v < 0:
        fail("--%s 不能为负数: %r" % (name, raw))
    return None if v == 0 else v


def read_versions(ef):
    """读取 __versions 与 __version_ext_crcs，返回 [(name, crc), ...]。"""
    entries = []
    ver = get_section(ef, "__versions")
    if ver is not None:
        data = ver.data()
        if len(data) % 64 != 0:
            fail("__versions 节长度非法（%d B，须为 64 字节整数倍）" % len(data))
        for i in range(len(data) // 64):
            crc = struct.unpack_from("<Q", data, i * 64)[0]
            name = data[i * 64 + 8:i * 64 + 64].split(b"\0")[0].decode("utf-8", "replace")
            if name:
                entries.append((name, crc))

    ext_crcs = get_section(ef, "__version_ext_crcs")
    ext_names = get_section(ef, "__version_ext_names")
    if (ext_crcs is None) != (ext_names is None):
        fail("__version_ext_crcs 与 __version_ext_names 必须成对存在")
    if ext_crcs is not None and ext_names is not None:
        cd = ext_crcs.data()
        names = [x for x in ext_names.data().split(b"\0") if x]
        if len(cd) != len(names) * 4:
            fail("__version_ext_crcs 长度(%d B) 与 __version_ext_names 数量(%d) 不匹配（期望 %d B）"
                 % (len(cd), len(names), len(names) * 4))
        for idx, nb in enumerate(names):
            crc = struct.unpack_from("<I", cd, idx * 4)[0]
            entries.append((nb.decode("utf-8", "replace"), crc))
    return entries


def parse_symvers_file(path):
    """解析 Module.symvers / abi/*.symvers，返回 {symbol_name: crc}。"""
    out = {}
    with open(path, "r", encoding="utf-8") as fh:
        for lineno, raw in enumerate(fh, 1):
            line = raw.split("#", 1)[0].strip()
            if not line:
                continue
            parts = line.split()
            if len(parts) < 2:
                fail("symvers 第 %d 行格式非法: %r" % (lineno, raw.strip()))
            try:
                crc = int(parts[0], 0)
            except ValueError:
                fail("symvers 第 %d 行 CRC 非法: %r" % (lineno, parts[0]))
            sym = parts[1].strip()
            if not sym or crc <= 0:
                fail("symvers 第 %d 行符号或 CRC 无效: %r" % (lineno, raw.strip()))
            out[sym] = crc
    if not out:
        fail("symvers 文件为空: %s" % path)
    return out


def verify_version_coverage(undef, versions, symvers_map=None):
    """校验 __versions/__version_ext_crcs 非空、无冲突重复、全非零、100% 覆盖 SHN_UNDEF，
    并在提供 symvers_map 时强制逐位比对 CRC。"""
    if not versions:
        fail("缺少 __versions / __version_ext_crcs（MODVERSIONS 未生成）")
    ver_map = {}
    zero = []
    for name, crc in versions:
        if name in ver_map and ver_map[name] != crc:
            fail("__versions 存在冲突重复符号 %s: %#010x vs %#010x" % (name, ver_map[name], crc))
        ver_map[name] = crc
        if crc == 0:
            zero.append(name)
    if zero:
        fail("存在 0 CRC 符号: %s" % ", ".join(zero))

    missing_ver = sorted(s for s in set(undef) if s not in ver_map)
    if missing_ver:
        fail("SHN_UNDEF 符号未在 __versions/__version_ext_crcs 中覆盖: %s" % ", ".join(missing_ver))

    if symvers_map is not None:
        missing_sym = []
        mismatched = []
        for name, crc in sorted(ver_map.items()):
            if name not in symvers_map:
                missing_sym.append(name)
            elif symvers_map[name] != crc:
                mismatched.append((name, crc, symvers_map[name]))
        if missing_sym:
            fail("--symvers 缺少导入符号基线: %s" % ", ".join(missing_sym))
        if mismatched:
            detail = ", ".join(
                "%s(got=%#010x,exp=%#010x)" % (n, g, e) for n, g, e in mismatched
            )
            fail("--symvers CRC 不匹配: %s" % detail)
    return ver_map


def read_undef_symbols(ef):
    symtab = get_section(ef, ".symtab")
    if symtab is None:
        fail("缺少 .symtab，无法校验未定义符号")
    out = []
    for sym in symtab.iter_symbols():
        name = sym.name
        if not name:
            continue
        if sym["st_shndx"] == "SHN_UNDEF":
            out.append(name)
    return out


def read_note_pac(ef):
    """返回 .note.gnu.property 中是否置位 PAC。"""
    sec = get_section(ef, ".note.gnu.property")
    if sec is None:
        fail("缺少 .note.gnu.property（PAC/BTI 属性缺失）")
    data = sec.data()
    off = 0
    pac = False
    seen = 0
    while off + 12 <= len(data):
        namesz, descsz, ntype = struct.unpack_from("<III", data, off)
        off += 12
        name = data[off:off + namesz]
        off += (namesz + 3) & ~3
        desc = data[off:off + descsz]
        off += (descsz + 3) & ~3
        seen += 1
        if name.rstrip(b"\0") != b"GNU":
            continue
        if ntype != NT_GNU_PROPERTY_TYPE_0:
            continue
        p = 0
        while p + 8 <= len(desc):
            pr_type, pr_datasz = struct.unpack_from("<II", desc, p)
            p += 8
            pdata = desc[p:p + pr_datasz]
            p += (pr_datasz + 7) & ~7
            if pr_type == GNU_PROPERTY_AARCH64_FEATURE_1_AND and len(pdata) >= 4:
                val = struct.unpack_from("<I", pdata, 0)[0]
                if val & GNU_PROPERTY_AARCH64_FEATURE_1_PAC:
                    pac = True
    if seen == 0:
        fail(".note.gnu.property 为空")
    return pac


def find_symbol(ef, name):
    symtab = get_section(ef, ".symtab")
    if symtab is None:
        fail("缺少 .symtab，无法定位符号 %s" % name)
    for sym in symtab.iter_symbols():
        if sym.name == name:
            return sym
    return None


def check_stack_canary(ef, expected_off):
    """若存在 `mrs Xt, sp_el0` + `ldr Xt, [Xt, #off]` 栈保护读金丝雀，要求 off == expected_off。

    说明：`mrs Xt, sp_el0` 也被内核代码用于取 `current`（后续多为 add/mov 等，
    而非同寄存器 LDR），这类用法不属于金丝雀读取，跳过。只有“紧随其后、同寄存器
    的 LDR 无符号立即数”才判定为金丝雀读取并校验偏移。
    expected_off 为 None 时只统计命中数，不做偏移比对。
    """
    canary_hits = 0
    mrs_hits = 0
    bad = []
    for secname in (".text", ".init.text", ".exit.text"):
        sec = get_section(ef, secname)
        if sec is None:
            continue
        data = sec.data()
        for off in range(0, len(data) - 7, 4):
            insn = struct.unpack_from("<I", data, off)[0]
            if (insn & MRS_MASK) != MRS_SP_EL0_BASE:
                continue
            mrs_hits += 1
            rt = insn & 0x1F
            nxt = struct.unpack_from("<I", data, off + 4)[0]
            if (nxt & LDR_MASK) != LDR_X_UNSIGNED_BASE:
                continue
            rn = (nxt >> 5) & 0x1F
            if rn != rt:
                continue
            canary_hits += 1
            imm12 = (nxt >> 10) & 0xFFF
            if expected_off is not None and imm12 * 8 != expected_off:
                bad.append((secname, off, "canary offset=%d (expected %d)" % (imm12 * 8, expected_off)))
    if bad:
        for secname, off, why in bad:
            sys.stderr.write("   stack_canary 异常: %s+%#x: %s\n" % (secname, off, why))
        fail("stack canary 偏移门禁失败")
    return canary_hits, mrs_hits


def check_modinfo_params(ef):
    blob = b""
    for secname in (".modinfo", ".rodata", ".rodata.str1.1"):
        sec = get_section(ef, secname)
        if sec is not None:
            blob += sec.data() + b"\0"
    missing = []
    for name in REQUIRED_MODULE_PARAMS:
        marker = ("parm=" + name).encode()
        if marker not in blob and ("\0" + name + "\0").encode() not in blob:
            missing.append(name)
    if missing:
        fail("模块参数缺失: %s" % ", ".join(missing))


def build_parser():
    ap = argparse.ArgumentParser(
        description="cvchg.ko 多 KMI ELF/ABI/CRC 强门禁（默认值即 6.6-android15-8-4k 满血 6 门禁）"
    )
    ap.add_argument("ko", nargs="?", help="待校验的 .ko 路径")
    ap.add_argument("--tm-size", default="0x600", help="期望 this_module 大小（默认 0x600；不接受 0）")
    ap.add_argument("--init-off", default="0x188", help="期望 init_module 重定位偏移（默认 0x188；空/0=只校验符号存在）")
    ap.add_argument("--exit-off", default="0x5b8", help="期望 cleanup_module 重定位偏移（默认 0x5b8；空/0=只校验符号存在）")
    ap.add_argument("--cfi-hash", default="0x36b1c5a6", help="期望 init_module kCFI 哈希（默认 0x36b1c5a6；空/0=跳过数值比对）")
    ap.add_argument("--stack-canary-off", default="1568", help="期望 stack canary 偏移（默认 1568；空/0=跳过比对）")
    ap.add_argument("--allow-sym", action="append", default=[], help="额外放行的特定 KMI 标准 GKI 符号（逗号分隔或重复传入）")
    ap.add_argument("--symvers", action="append", default=[], help="强校验导入符号 CRC 的 Module.symvers / abi/*.symvers 路径（可重复传入，后者覆盖前者）")
    ap.add_argument("--skip-pac-note", action="store_true", help="跳过 .note.gnu.property PAC 位断言（6.12/6.18/6.1 等 SCS 构建）")
    ap.add_argument("--self-check", action="store_true", help="执行参数解析与门禁核心分支自检（不读外部 ELF），exit 0")
    return ap


def normalize_expectations(args):
    """把命令行参数归一化为期望值字典（self-check 与 main 共用）。"""
    exp_tm = int((args.tm_size or "").strip() or "0", 0)
    if exp_tm <= 0:
        fail("--tm-size 必须为正数（不接受 0，防止绕过 this_module 布局门禁）")
    extra_syms = set()
    for raw_s in (args.allow_sym or []):
        for tok in (raw_s or "").split(","):
            t = tok.strip()
            if t:
                extra_syms.add(t)
    return {
        "tm": exp_tm,
        "init": parse_opt_i64(args.init_off, "init-off"),
        "exit": parse_opt_i64(args.exit_off, "exit-off"),
        "cfi": parse_opt_i64(args.cfi_hash, "cfi-hash"),
        "canary": parse_opt_i64(args.stack_canary_off, "stack-canary-off"),
        "skip_pac_note": bool(args.skip_pac_note),
        "extra_syms": extra_syms,
        "symvers_files": [p for p in (args.symvers or []) if p],
    }


def self_check():
    """参数解析与核心门禁逻辑自检：覆盖 5 KMI 参数向量、ext_crcs 长度、SHN_UNDEF 覆盖与 --symvers 强校验。"""
    import os
    import tempfile

    class _MockSec:
        def __init__(self, raw):
            self._raw = raw

        def data(self):
            return self._raw

    class _MockElf:
        def __init__(self, secs):
            self._secs = secs

        def get_section_by_name(self, name):
            return self._secs.get(name)

    def _expect_fail(fn, label):
        try:
            fn()
        except GateError:
            return
        raise AssertionError("expected GateError for: " + label)

    ap = build_parser()
    cases = [
        # (argv, 期望 tm, init, exit, cfi, canary, skip_pac)
        ([], 0x600, 0x188, 0x5b8, 0x36b1c5a6, 1568, False),
        (["--tm-size", "0x640", "--init-off", "0x188", "--exit-off", "0x5f8",
          "--cfi-hash", "0", "--stack-canary-off", "0", "--skip-pac-note"],
         0x640, 0x188, 0x5f8, None, None, True),
        (["--tm-size", "0x440", "--init-off", "", "--exit-off", "",
          "--cfi-hash", "", "--stack-canary-off", "", "--skip-pac-note",
          "--allow-sym", "gic_nonsecure_priorities"],
         0x440, None, None, None, None, True),
        (["--tm-size", "0x680", "--init-off", "0x178", "--exit-off", "0x600",
          "--cfi-hash", "0", "--stack-canary-off", "0", "--skip-pac-note"],
         0x680, 0x178, 0x600, None, None, True),
    ]
    for argv, tm, init, ex, cfi, canary, skip in cases:
        args = ap.parse_args(["dummy.ko"] + argv)
        exp = normalize_expectations(args)
        assert exp["tm"] == tm, (argv, exp)
        assert exp["init"] == init and exp["exit"] == ex, (argv, exp)
        assert exp["cfi"] == cfi and exp["canary"] == canary, (argv, exp)
        assert exp["skip_pac_note"] == skip, (argv, exp)
    # 0 / 空串在跳过语义上等价
    a1 = ap.parse_args(["dummy.ko", "--cfi-hash", "0"])
    a2 = ap.parse_args(["dummy.ko", "--cfi-hash", ""])
    assert normalize_expectations(a1)["cfi"] is None
    assert normalize_expectations(a2)["cfi"] is None
    a61 = ap.parse_args(["dummy.ko", "--tm-size", "0x440", "--allow-sym", "gic_nonsecure_priorities",
                         "--symvers", "abi/6.1-android14-11-4k.symvers"])
    assert normalize_expectations(a61)["extra_syms"] == {"gic_nonsecure_priorities"}
    assert normalize_expectations(a61)["symvers_files"] == ["abi/6.1-android14-11-4k.symvers"]
    # --tm-size 0 必须拒绝
    _expect_fail(lambda: normalize_expectations(ap.parse_args(["dummy.ko", "--tm-size", "0"])), "--tm-size 0")

    # __version_ext_crcs 长度严格断言 + 成对存在断言
    good_ef = _MockElf({
        "__version_ext_crcs": _MockSec(struct.pack("<II", 0x11112222, 0x33334444)),
        "__version_ext_names": _MockSec(b"module_layout\0_printk\0"),
    })
    assert read_versions(good_ef) == [("module_layout", 0x11112222), ("_printk", 0x33334444)]

    trunc_ef = _MockElf({
        "__version_ext_crcs": _MockSec(struct.pack("<I", 0x11112222)),
        "__version_ext_names": _MockSec(b"module_layout\0_printk\0"),
    })
    _expect_fail(lambda: read_versions(trunc_ef), "truncated __version_ext_crcs")

    extra_crc_ef = _MockElf({
        "__version_ext_crcs": _MockSec(struct.pack("<III", 0x11112222, 0x33334444, 0x55556666)),
        "__version_ext_names": _MockSec(b"module_layout\0_printk\0"),
    })
    _expect_fail(lambda: read_versions(extra_crc_ef), "excess __version_ext_crcs")

    half_ef = _MockElf({
        "__version_ext_crcs": _MockSec(struct.pack("<I", 0x11112222)),
    })
    _expect_fail(lambda: read_versions(half_ef), "unpaired __version_ext_crcs")

    # SHN_UNDEF 全覆盖 + 0 CRC + --symvers 强校验
    vers_ok = [("module_layout", 0x11112222), ("_printk", 0x33334444)]
    sym_ok = {"module_layout": 0x11112222, "_printk": 0x33334444, "memset": 0xdcb764ad}
    assert verify_version_coverage(["module_layout", "_printk"], vers_ok, sym_ok) == {
        "module_layout": 0x11112222, "_printk": 0x33334444
    }
    _expect_fail(
        lambda: verify_version_coverage(["module_layout", "_printk", "memset"], vers_ok, sym_ok),
        "SHN_UNDEF missing from __versions",
    )
    _expect_fail(
        lambda: verify_version_coverage(["module_layout"], [("module_layout", 0)], sym_ok),
        "zero CRC",
    )
    _expect_fail(
        lambda: verify_version_coverage(["module_layout", "_printk"], vers_ok, {"module_layout": 0x11112222}),
        "symvers missing symbol",
    )
    _expect_fail(
        lambda: verify_version_coverage(
            ["module_layout", "_printk"],
            vers_ok,
            {"module_layout": 0x11112222, "_printk": 0x99999999},
        ),
        "symvers CRC mismatch",
    )

    # parse_symvers_file 解析与非法拦截
    fd, tmp_path = tempfile.mkstemp(prefix="verify_ko_symvers_", suffix=".symvers")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as fh:
            fh.write("# comment\n0x11112222\tmodule_layout\tvmlinux\tEXPORT_SYMBOL\n")
            fh.write("0x33334444\t_printk\tvmlinux\tEXPORT_SYMBOL\n")
        parsed = parse_symvers_file(tmp_path)
        assert parsed == {"module_layout": 0x11112222, "_printk": 0x33334444}
    finally:
        if os.path.exists(tmp_path):
            os.remove(tmp_path)

    print("SELFCHECK=ok (4 KMI 参数向量 + ext_crcs 长度断言 + SHN_UNDEF 全覆盖 + --symvers 强校验)")
    return 0


def main(argv):
    ap = build_parser()
    args = ap.parse_args(argv)
    if args.self_check:
        return self_check()
    if not args.ko:
        ap.error("必须提供待校验的 .ko 路径（或使用 --self-check）")

    try:
        from elftools.elf.elffile import ELFFile
    except ImportError:
        sys.stderr.write("错误: 缺少 pyelftools（请安装 python3-pyelftools）\n")
        return 2

    exp = normalize_expectations(args)
    exp_tm = exp["tm"]
    exp_init = exp["init"]
    exp_exit = exp["exit"]
    exp_cfi = exp["cfi"]
    exp_canary = exp["canary"]

    fh = open(args.ko, "rb")
    ef = ELFFile(fh)

    if ef["e_machine"] != "EM_AARCH64":
        fail("e_machine=%s，非 AArch64" % ef["e_machine"])

    # ---- 门禁 1：未定义符号白名单 ----
    allowed_syms = set(GKI66_SYMBOL_WHITELIST) | exp["extra_syms"]
    print("== 门禁 1：外部未定义符号白名单（GKI %d 符号） ==" % len(allowed_syms))
    undef = read_undef_symbols(ef)
    if not undef:
        fail("未找到任何未定义符号（异常：至少应引用 register_kprobe 等）")
    extra = sorted(s for s in undef if s not in allowed_syms)
    for s in sorted(undef):
        print("   %s%s" % ("OK  " if s in allowed_syms else "BAD ", s))
    if extra:
        fail("发现白名单外未定义符号: %s" % ", ".join(extra))
    print("   未定义符号 %d 个，全部在白名单内" % len(undef))

    # ---- 门禁 2：__versions 非空、全非零、SHN_UNDEF 全覆盖及 --symvers 强校验 ----
    print("== 门禁 2：__versions 非空、CRC 全非零且 100% 覆盖 SHN_UNDEF ==")
    versions = read_versions(ef)
    for name, crc in versions:
        print("   crc=%#010x  %s" % (crc, name))
    symvers_map = None
    if exp["symvers_files"]:
        symvers_map = {}
        for sp in exp["symvers_files"]:
            symvers_map.update(parse_symvers_file(sp))
        print("   已加载 --symvers 基线 %d 条（%s）" % (len(symvers_map), ", ".join(exp["symvers_files"])))
    verify_version_coverage(undef, versions, symvers_map)
    print("   __versions 条目 %d 个，全部 CRC 非零且覆盖全部 %d 个 SHN_UNDEF 符号" % (len(versions), len(undef)))

    # ---- 门禁 3：this_module 大小 ----
    print("== 门禁 3：this_module 大小 == %#x ==" % exp_tm)
    tm_sec = get_section(ef, ".gnu.linkonce.this_module")
    if tm_sec is None:
        fail("缺少 .gnu.linkonce.this_module 节")
    tm_size = tm_sec["sh_size"]
    print("   this_module_size=%#x" % tm_size)
    if tm_size != exp_tm:
        fail("this_module 大小=%#x（期望 %#x）" % (tm_size, exp_tm))

    # ---- 门禁 4：init_module / cleanup_module 重定位偏移 ----
    if exp_init is None and exp_exit is None:
        print("== 门禁 4：只校验 init_module / cleanup_module 重定位存在（偏移跳过） ==")
    else:
        print("== 门禁 4：init_module=%s / cleanup_module=%s 重定位偏移 ==" % (
            ("%#x" % exp_init) if exp_init is not None else "skip",
            ("%#x" % exp_exit) if exp_exit is not None else "skip",
        ))
    rela = get_section(ef, ".rela.gnu.linkonce.this_module")
    symtab = get_section(ef, ".symtab")
    if rela is None or symtab is None:
        fail("缺少 .rela.gnu.linkonce.this_module 或 .symtab")
    got = {}
    for rel in rela.iter_relocations():
        sname = symtab.get_symbol(rel["r_info_sym"]).name
        if sname in ("init_module", "cleanup_module"):
            got[sname] = rel["r_offset"]
    print("   reloc_offsets=%s" % {k: hex(v) for k, v in got.items()})
    if "init_module" not in got:
        fail("this_module 缺少 init_module 重定位")
    if "cleanup_module" not in got:
        fail("this_module 缺少 cleanup_module 重定位")
    if exp_init is not None and got.get("init_module") != exp_init:
        fail("init_module 偏移=%s（期望 %#x）" % (got.get("init_module"), exp_init))
    if exp_exit is not None and got.get("cleanup_module") != exp_exit:
        fail("cleanup_module 偏移=%s（期望 %#x）" % (got.get("cleanup_module"), exp_exit))

    # ---- 门禁 5：kCFI 哈希 + PAC ----
    print("== 门禁 5：init_module kCFI 哈希 == %s 且 PAC note %s ==" % (
        ("%#010x" % exp_cfi) if exp_cfi is not None else "skip(仅校验前 4 字节可读)",
        "skip" if exp["skip_pac_note"] else "必须置位",
    ))
    sym = find_symbol(ef, "init_module")
    if sym is None:
        fail("找不到 init_module 符号")
    sec_idx = sym["st_shndx"]
    if isinstance(sec_idx, str):
        fail("init_module 无有效节区")
    sec = ef.get_section(sec_idx)
    if sec is None:
        fail("无法解析 init_module 所在节区")
    off = sym["st_value"]
    if off < 4:
        fail("init_module 前 4 字节 kCFI 哈希位置非法（st_value=%#x）" % off)
    raw = sec.data()[off - 4:off]
    if len(raw) != 4:
        fail("无法读取 init_module 前 4 字节")
    got_cfi = struct.unpack("<I", raw)[0]
    print("   init_module @ %s+%#x  kcfi(prev4)=%#010x" % (sec.name, off, got_cfi))
    if exp_cfi is not None and got_cfi != exp_cfi:
        fail("init_module kCFI 哈希=%#010x（期望 %#010x）" % (got_cfi, exp_cfi))
    if exp["skip_pac_note"]:
        print("   PAC note 校验已按 --skip-pac-note 跳过（SCS 构建）")
    elif not read_note_pac(ef):
        fail(".note.gnu.property 未置位 PAC")
    else:
        print("   PAC 位已置位")

    # ---- 门禁 6：模块参数 + stack canary 偏移 ----
    print("== 门禁 6：模块参数 ko_abi/tfg_stat/svooc_stat/pps_unlock_stat/svooc_canary/pps_unlock_55w/pps_ibat_target_ma + stack canary 偏移 ==")
    check_modinfo_params(ef)
    print("   模块参数 ko_abi / tfg_stat / svooc_stat / pps_unlock_stat / svooc_canary / pps_unlock_55w / pps_ibat_target_ma 均存在")
    canary_hits, mrs_hits = check_stack_canary(ef, exp_canary)
    if exp_canary is None:
        print("   mrs sp_el0 命中 %d 处（其中金丝雀读取 %d 处），偏移比对已跳过"
              % (mrs_hits, canary_hits))
    else:
        print("   mrs sp_el0 命中 %d 处（其中金丝雀读取 %d 处），金丝雀偏移均为 %d"
              % (mrs_hits, canary_hits, exp_canary))

    print("RESULT=ok 全部 6 项 ELF/ABI/CRC 门禁通过: %s" % args.ko)
    fh.close()
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except GateError as exc:
        sys.stderr.write("GATE FAILED: %s\n" % exc)
        sys.exit(1)
