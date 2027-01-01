#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
「萤律」（梦华萤律 · Menghua Tempo）APK 构建脚本（无 Gradle，直接用 SDK 工具链）

跨平台：Windows 本地 / Linux CI 均可运行。

依赖：
  - JDK 17（javac / keytool，从 PATH 或 JAVA_HOME 找）
  - Android SDK（从 ANDROID_HOME / ANDROID_SDK_ROOT 找，含 build-tools 与 platforms）
  - Pillow（可选：若缺失且仓库内各密度 mipmap PNG 已就绪则直接使用既有资源）

环境变量（CI / 正式签名）：
  KS_PASS      签名密码（必填，禁止硬编码默认口令）
  KS_ALIAS     签名别名，默认 menghua
  KS_PATH      签名密钥路径，默认 apk/menghua.jks（保持原有签名密钥不变）

可选命令行参数：
  --icon-variant 1A|1B|1C
      1A：Android 8+ Adaptive Icon 分层图标 + 充电闪电通知/磁贴图标（ic_tile_charge）
      1B（默认）：Android 8+ Adaptive Icon 分层图标 + 「萤翼」纯白单色剪影通知/磁贴图标（ic_wing_mono）
      1C：纯静态方底桌面图标（禁用 mipmap-anydpi-v26 分层）+ 充电闪电通知/磁贴图标
  --out <path>
      自定义签名 APK 输出路径（指定时不会删除 apk/ 目录下的主构建产物）
  --init-keystore
      密钥缺失时显式新建签名密钥（默认缺失直接报错失败）
"""

import atexit
import glob
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PROJECT = os.path.dirname(HERE)


# ==================== 参数解析 ====================

def parse_args(argv):
    variant = '1B'
    out_override = None
    init_ks = False
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == '--icon-variant' and i + 1 < len(argv):
            variant = argv[i + 1].strip().upper()
            i += 2
        elif a.startswith('--icon-variant='):
            variant = a.split('=', 1)[1].strip().upper()
            i += 1
        elif a == '--out' and i + 1 < len(argv):
            out_override = argv[i + 1]
            i += 2
        elif a.startswith('--out='):
            out_override = a.split('=', 1)[1]
            i += 1
        elif a == '--init-keystore':
            init_ks = True
            i += 1
        else:
            raise SystemExit('未知参数: %s' % a)
    if variant not in ('1A', '1B', '1C'):
        raise SystemExit('--icon-variant 仅支持 1A | 1B | 1C，收到: %s' % variant)
    return variant, out_override, init_ks


# ==================== 工具定位 ====================

def _is_windows():
    return os.name == 'nt'


def find_sdk():
    """定位 Android SDK 根目录。"""
    for key in ('ANDROID_HOME', 'ANDROID_SDK_ROOT', 'ANDROID_SDK'):
        v = os.environ.get(key)
        if v and os.path.isdir(v):
            return v
    for c in (r'D:\android-sdk', r'C:\android-sdk',
              os.path.expanduser(r'~\AppData\Local\Android\Sdk')):
        if os.path.isdir(c):
            return c
    raise SystemExit('找不到 Android SDK：请设置 ANDROID_HOME 或 ANDROID_SDK_ROOT')


def find_build_tools(sdk):
    """在 build-tools 下挑一个版本（优先 34.x，否则取最高的）。"""
    root = os.path.join(sdk, 'build-tools')
    if not os.path.isdir(root):
        raise SystemExit('缺少 %s' % root)
    versions = sorted(
        [d for d in os.listdir(root) if os.path.isdir(os.path.join(root, d))],
        key=lambda s: [int(x) if x.isdigit() else 0 for x in s.replace('-', '.').split('.')],
        reverse=True,
    )
    if not versions:
        raise SystemExit('build-tools 为空')
    pref = [v for v in versions if v.startswith('34.')]
    return os.path.join(root, (pref or versions)[0])


def find_android_jar(sdk):
    """找 platform 的 android.jar（优先 34）。"""
    root = os.path.join(sdk, 'platforms')
    if not os.path.isdir(root):
        raise SystemExit('缺少 %s' % root)
    plats = sorted(os.listdir(root), reverse=True)
    pref = [p for p in plats if p == 'android-34'] or [p for p in plats if p.startswith('android-')]
    for p in pref:
        jar = os.path.join(root, p, 'android.jar')
        if os.path.isfile(jar):
            return jar
    raise SystemExit('找不到 android.jar')


def tool(build_tools, name):
    """解析 SDK 工具的可执行文件名（Windows 有 .exe/.bat 差异）。"""
    if _is_windows():
        for ext in ('.exe', '.bat', '.cmd'):
            p = os.path.join(build_tools, name + ext)
            if os.path.isfile(p):
                return p
    p = os.path.join(build_tools, name)
    if os.path.isfile(p):
        return p
    p = os.path.join(build_tools, name + '.exe')
    if os.path.isfile(p):
        return p
    raise SystemExit('找不到工具 %s（在 %s）' % (name, build_tools))


def find_jdk_tool(name):
    """优先 PATH，其次 JAVA_HOME，最后 Windows 本地路径。"""
    p = shutil.which(name)
    if p:
        return p
    jh = os.environ.get('JAVA_HOME')
    if jh:
        for ext in ('.exe', ''):
            c = os.path.join(jh, 'bin', name + ext)
            if os.path.isfile(c):
                return c
    if _is_windows():
        c = os.path.join(r'C:\Program Files\Microsoft\jdk-17.0.21.103-hotspot', 'bin', name + '.exe')
        if os.path.isfile(c):
            return c
    raise SystemExit('找不到 %s：请设置 JAVA_HOME 或确保在 PATH 中' % name)


def make_work_dir():
    """aapt2 不支持中文路径：每次构建使用独立的纯 ASCII 临时目录（并发安全、构建完自动清理）。"""
    candidates = []
    if _is_windows() and os.path.isdir(r'D:\temp'):
        candidates.append(r'D:\temp')
    candidates.append(tempfile.gettempdir())
    candidates.append(r'C:\temp' if _is_windows() else '/tmp')
    root = None
    for c in candidates:
        try:
            c.encode('ascii')
        except UnicodeEncodeError:
            continue
        if os.path.isdir(c):
            root = c
            break
    if root is None:
        root = tempfile.gettempdir()
    work = tempfile.mkdtemp(prefix='mht_apk_', dir=root)
    work.encode('ascii')
    return work


FIXED_ZIP_TIME = (1980, 1, 1, 0, 0, 0)


def write_deterministic_apk(base_apk, dex_file, out_apk):
    """以固定 ZIP 条目时间戳重新打包 base.apk + classes.dex，保证同工具链重复构建产物确定。"""
    import zipfile
    with zipfile.ZipFile(base_apk, 'r') as zin, zipfile.ZipFile(out_apk, 'w') as zout:
        for info in zin.infolist():
            zi = zipfile.ZipInfo(info.filename, date_time=FIXED_ZIP_TIME)
            zi.compress_type = info.compress_type
            zi.external_attr = info.external_attr
            zi.internal_attr = info.internal_attr
            zi.create_system = 0
            zout.writestr(zi, zin.read(info.filename))
        with open(dex_file, 'rb') as df:
            dex = df.read()
        zi = zipfile.ZipInfo('classes.dex', date_time=FIXED_ZIP_TIME)
        zi.compress_type = zipfile.ZIP_DEFLATED
        zi.external_attr = 0o600 << 16
        zi.create_system = 0
        zout.writestr(zi, dex)


# ==================== 主流程辅助 ====================

def log(msg):
    print(msg, flush=True)


def run(cmd, check=True):
    if isinstance(cmd, str):
        cmd = [cmd]
    r = subprocess.run(cmd, capture_output=True, text=True,
                       encoding='utf-8', errors='replace')
    if r.stdout.strip():
        for line in r.stdout.strip().split('\n')[:30]:
            log('  ' + line)
    if r.returncode != 0:
        if r.stderr.strip():
            for line in r.stderr.strip().split('\n')[:30]:
                log('  [err] ' + line)
        if check:
            raise SystemExit('命令失败 (%d): %s' % (r.returncode, ' '.join(cmd[:3])))
    return r


def read_version():
    """从 apk/shell.prop 读 APK 壳自身的 version / versionCode。"""
    prop = os.path.join(HERE, 'shell.prop')
    if not os.path.isfile(prop):
        raise SystemExit('找不到 apk/shell.prop（壳版本文件）')
    vals = {}
    with open(prop, encoding='utf-8') as f:
        for line in f:
            line = line.strip()
            if line.startswith('versionName='):
                vals['version'] = line.split('=', 1)[1].strip()
            elif line.startswith('versionCode='):
                vals['versionCode'] = line.split('=', 1)[1].strip()
    if 'version' not in vals or 'versionCode' not in vals:
        raise SystemExit('apk/shell.prop 缺少 versionName / versionCode')
    return vals['version'], vals['versionCode']


def read_module_version():
    """从 module.prop 读模块 version / versionCode（仅用于输出文件名）。"""
    prop = os.path.join(PROJECT, 'module.prop')
    if not os.path.isfile(prop):
        raise SystemExit('找不到 module.prop')
    vals = {}
    with open(prop, encoding='utf-8') as f:
        for line in f:
            line = line.strip()
            if line.startswith('version='):
                vals['version'] = line.split('=', 1)[1].strip()
            elif line.startswith('versionCode='):
                vals['versionCode'] = line.split('=', 1)[1].strip()
    if 'version' not in vals:
        raise SystemExit('module.prop 缺少 version')
    return vals['version'], vals.get('versionCode', '0')


def make_icons(dst_res, manifest_path, variant):
    log('\n=== 处理图标资源 (variant=%s) ===' % variant)
    legacy_sizes = {'mdpi': 48, 'hdpi': 72, 'xhdpi': 96, 'xxhdpi': 144, 'xxxhdpi': 192}
    adaptive_sizes = {'mdpi': 108, 'hdpi': 162, 'xhdpi': 216, 'xxhdpi': 324, 'xxxhdpi': 432}

    try:
        from PIL import Image
        has_pil = True
    except ImportError:
        has_pil = False

    if has_pil:
        assets_dir = os.path.join(PROJECT, 'assets')
        master_legacy = os.path.join(assets_dir, 'icon.png')
        if not os.path.isfile(master_legacy):
            raise SystemExit('找不到图标源文件 assets/icon.png')
        img_legacy = Image.open(master_legacy).convert('RGBA')

        master_round = os.path.join(assets_dir, 'icon_round.png')
        img_round = Image.open(master_round).convert('RGBA') if os.path.isfile(master_round) else None

        master_bg = os.path.join(assets_dir, 'icon_adaptive_bg.png')
        master_fg = os.path.join(assets_dir, 'icon_adaptive_fg.png')
        img_bg = Image.open(master_bg).convert('RGBA') if os.path.isfile(master_bg) else None
        img_fg = Image.open(master_fg).convert('RGBA') if os.path.isfile(master_fg) else None

        for density, size in legacy_sizes.items():
            d = os.path.join(dst_res, 'mipmap-' + density)
            os.makedirs(d, exist_ok=True)
            img_legacy.resize((size, size), Image.LANCZOS).save(
                os.path.join(d, 'ic_launcher.png'), 'PNG', optimize=True)
            if img_round is not None:
                img_round.resize((size, size), Image.LANCZOS).save(
                    os.path.join(d, 'ic_launcher_round.png'), 'PNG', optimize=True)
            if variant in ('1A', '1B') and img_bg is not None and img_fg is not None:
                asize = adaptive_sizes[density]
                img_bg.resize((asize, asize), Image.LANCZOS).save(
                    os.path.join(d, 'ic_launcher_background.png'), 'PNG', optimize=True)
                img_fg.resize((asize, asize), Image.LANCZOS).save(
                    os.path.join(d, 'ic_launcher_foreground.png'), 'PNG', optimize=True)
            log('  mipmap-%-8s legacy=%dpx adaptive=%s' % (
                density, size, '%dpx' % adaptive_sizes[density] if variant in ('1A', '1B') else 'off'))
    else:
        log('  [info] Pillow 未安装，直接复用 res/mipmap-* 预置高清 PNG')
        for density in legacy_sizes:
            p = os.path.join(dst_res, 'mipmap-' + density, 'ic_launcher.png')
            if not os.path.isfile(p):
                raise SystemExit('缺少预置图标且未安装 Pillow: %s' % p)

    # 变体路由：
    # 1B -> 通知小图标与快捷磁贴切换为萤翼纯白单色剪影 ic_wing_mono.xml
    if variant == '1B':
        wing_mono = os.path.join(dst_res, 'drawable', 'ic_wing_mono.xml')
        tile_icon = os.path.join(dst_res, 'drawable', 'ic_tile_charge.xml')
        if not os.path.isfile(wing_mono):
            raise SystemExit('缺少 drawable/ic_wing_mono.xml')
        shutil.copy2(wing_mono, tile_icon)
        log('  [1B] 已将通知小图标与快捷磁贴切换为「萤翼」单色剪影 (ic_wing_mono)')
    elif variant == '1C':
        # 1C -> 纯静态方底图标（移除 mipmap-anydpi-v26、分层 PNG 与 roundIcon 引用）
        anydpi = os.path.join(dst_res, 'mipmap-anydpi-v26')
        if os.path.isdir(anydpi):
            shutil.rmtree(anydpi)
        mono_xml = os.path.join(dst_res, 'drawable', 'ic_launcher_monochrome.xml')
        if os.path.isfile(mono_xml):
            os.remove(mono_xml)
        for density in legacy_sizes:
            d = os.path.join(dst_res, 'mipmap-' + density)
            for fn in ('ic_launcher_background.png', 'ic_launcher_foreground.png', 'ic_launcher_round.png'):
                fp = os.path.join(d, fn)
                if os.path.isfile(fp):
                    os.remove(fp)
        with open(manifest_path, encoding='utf-8') as mf:
            mt = mf.read()
        mt = re.sub(r'\s*android:roundIcon="@mipmap/ic_launcher_round"', '', mt)
        with open(manifest_path, 'w', encoding='utf-8', newline='\n') as mf:
            mf.write(mt)
        log('  [1C] 已切换为纯静态方底桌面图标模式（禁用 Adaptive 分层）')
    else:
        log('  [1A] 已启用 Adaptive 分层自适应图标 + 充电闪电通知/磁贴图标')


def main():
    variant, out_override, init_ks = parse_args(sys.argv[1:])
    log('「萤律」（梦华萤律 · Menghua Tempo）APK 构建 [icon=%s]' % variant)

    shell_version, shell_code = read_version()
    module_version, module_code = read_module_version()
    log('壳版本: %s (%s)' % (shell_version, shell_code))
    log('模块版本（仅命名）: %s (%s)' % (module_version, module_code))

    sdk = find_sdk()
    bt = find_build_tools(sdk)
    android_jar = find_android_jar(sdk)
    aapt2 = tool(bt, 'aapt2')
    d8 = tool(bt, 'd8')
    zipalign = tool(bt, 'zipalign')
    apksigner = tool(bt, 'apksigner')
    javac = find_jdk_tool('javac')
    keytool = find_jdk_tool('keytool')

    log('\n=== 工具链 ===')
    for n, p in [('sdk', sdk), ('build-tools', bt), ('aapt2', aapt2),
                 ('d8', d8), ('zipalign', zipalign), ('apksigner', apksigner),
                 ('javac', javac), ('android.jar', android_jar)]:
        log('  %-12s %s' % (n, p))

    # ---- 工作目录（独立纯 ASCII 临时目录，规避 aapt2 中文路径报错与并发互删） ----
    work = make_work_dir()
    atexit.register(shutil.rmtree, work, True)
    log('\n=== 使用临时工作目录 ===')
    log('  %s' % work)

    src_dir = os.path.join(work, 'src')
    res_dir = os.path.join(work, 'res')
    shutil.copytree(os.path.join(HERE, 'src'), src_dir)
    shutil.copytree(os.path.join(HERE, 'res'), res_dir)
    manifest = os.path.join(work, 'AndroidManifest.xml')
    shutil.copy2(os.path.join(HERE, 'AndroidManifest.xml'), manifest)

    try:
        with open(manifest, encoding='utf-8') as mf:
            mtext = mf.read()
        mtext = re.sub(r'android:versionCode="[^"]*"', 'android:versionCode="%s"' % shell_code, mtext)
        mtext = re.sub(r'android:versionName="[^"]*"', 'android:versionName="%s"' % shell_version, mtext)
        with open(manifest, 'w', encoding='utf-8', newline='\n') as mf:
            mf.write(mtext)
    except Exception as e:
        log('  [warn] manifest 版本写入失败: %s' % e)

    build = os.path.join(work, 'build')
    os.makedirs(build, exist_ok=True)

    make_icons(res_dir, manifest, variant)

    # ---- 编译资源 ----
    log('\n=== 编译资源 ===')
    compiled = os.path.join(build, 'compiled.zip')
    run([aapt2, 'compile', '--dir', res_dir, '-o', compiled])
    log('  compiled.zip  %d B' % os.path.getsize(compiled))

    log('\n=== 链接资源 ===')
    gen = os.path.join(build, 'gen')
    os.makedirs(gen, exist_ok=True)
    base_apk = os.path.join(build, 'base.apk')
    run([aapt2, 'link', '-o', base_apk,
         '-I', android_jar,
         '--manifest', manifest,
         '--java', gen,
         '--min-sdk-version', '29',
         '--target-sdk-version', '34',
         '--version-code', shell_code,
         '--version-name', shell_version,
         '--auto-add-overlay',
         compiled])
    log('  base.apk      %d B' % os.path.getsize(base_apk))

    # ---- 编译 Java（严格 Java 8，零 Lambda 校验） ----
    log('\n=== 编译 Java ===')
    java_files = []
    for root, _d, fs in os.walk(src_dir):
        java_files += [os.path.join(root, x) for x in fs if x.endswith('.java')]
    for root, _d, fs in os.walk(gen):
        java_files += [os.path.join(root, x) for x in fs if x.endswith('.java')]
    log('  源文件 %d 个' % len(java_files))

    classes = os.path.join(build, 'classes')
    os.makedirs(classes, exist_ok=True)
    r = subprocess.run([javac, '-encoding', 'UTF-8', '-source', '8', '-target', '8',
                        '-bootclasspath', android_jar, '-d', classes, '-nowarn'] + java_files,
                       capture_output=True, text=True, encoding='utf-8', errors='replace')
    if r.returncode != 0:
        for line in (r.stderr or r.stdout).split('\n')[:40]:
            log('  [err] ' + line)
        raise SystemExit('Java 编译失败')
    n = sum(len([x for x in fs if x.endswith('.class')]) for _r, _d, fs in os.walk(classes))
    log('  生成 class %d 个' % n)

    # ---- dex ----
    log('\n=== 转换为 dex ===')
    dex_dir = os.path.join(build, 'dex')
    os.makedirs(dex_dir, exist_ok=True)
    class_files = []
    for root, _d, fs in os.walk(classes):
        class_files += [os.path.join(root, x) for x in fs if x.endswith('.class')]
    run([d8, '--min-api', '29', '--lib', android_jar, '--output', dex_dir] + class_files)
    dex_file = os.path.join(dex_dir, 'classes.dex')
    if not os.path.isfile(dex_file):
        raise SystemExit('d8 未生成 classes.dex')
    log('  classes.dex   %d B' % os.path.getsize(dex_file))

    # ---- 打包 ----
    log('\n=== 打包 APK ===')
    unsigned = os.path.join(build, 'unsigned.apk')
    write_deterministic_apk(base_apk, dex_file, unsigned)
    log('  unsigned.apk  %d B' % os.path.getsize(unsigned))

    # ---- 签名（保持原有 apk/menghua.jks 不变） ----
    log('\n=== 对齐与签名 ===')
    ks_pass = os.environ.get('KS_PASS', '')
    if not ks_pass:
        raise SystemExit('缺少环境变量 KS_PASS（签名密钥密码），请先设置后再构建')
    ks_alias = os.environ.get('KS_ALIAS', 'menghua')
    ks_path = os.environ.get('KS_PATH', os.path.join(HERE, 'menghua.jks'))

    if not os.path.isfile(ks_path):
        if not init_ks:
            raise SystemExit('签名密钥不存在: %s；如确需新建请显式传入 --init-keystore' % ks_path)
        log('  密钥不存在，按 --init-keystore 生成新密钥: %s' % ks_path)
        run([keytool, '-genkeypair', '-keystore', ks_path,
             '-alias', ks_alias, '-keyalg', 'RSA', '-keysize', '2048',
             '-validity', '10000',
             '-storepass:env', 'KS_PASS', '-keypass:env', 'KS_PASS',
             '-dname', 'CN=Menghua, OU=Ace5Pro, O=Menghua, L=CN, ST=CN, C=CN'])

    aligned = os.path.join(build, 'aligned.apk')
    run([zipalign, '-f', '-p', '4', unsigned, aligned])
    log('  aligned.apk   %d B' % os.path.getsize(aligned))

    out_name = 'menghua-tempo-%s.apk' % module_version
    out = os.path.abspath(out_override) if out_override else os.path.join(HERE, out_name)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    run([apksigner, 'sign', '--ks', ks_path, '--ks-key-alias', ks_alias,
         '--ks-pass', 'env:KS_PASS', '--key-pass', 'env:KS_PASS',
         '--out', out, aligned])
    log('  已签名        %d B' % os.path.getsize(out))

    log('\n=== 校验签名 ===')
    run([apksigner, 'verify', '--print-certs', out])

    if not out_override:
        for pat in ('menghua-tempo-*.apk', 'menghua-ace5pro-toolbox-*.apk'):
            for old in glob.glob(os.path.join(HERE, pat)):
                if os.path.abspath(old) != os.path.abspath(out):
                    try:
                        os.remove(old)
                    except OSError:
                        pass

    shutil.rmtree(work, ignore_errors=True)

    log('\n=== 构建完成 ===')
    log('  输出: %s' % out)
    log('  大小: %.1f KB' % (os.path.getsize(out) / 1024.0))

    if os.environ.get('GITHUB_OUTPUT') and not out_override:
        with open(os.environ['GITHUB_OUTPUT'], 'a') as f:
            f.write('apk=%s\n' % out_name)
            f.write('apk_size_kb=%d\n' % (os.path.getsize(out) // 1024))


if __name__ == '__main__':
    main()
