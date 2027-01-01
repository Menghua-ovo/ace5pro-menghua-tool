#!/usr/bin/env node
/*
 * PKR110 55W PPS DTBO 早期宿主机离线补丁辅助工具（不打包进模块发布 ZIP）
 *
 * 定位说明：
 *   本脚本仅供宿主机离线研究/对比参考，主模块已内置免改 DTBO 的 Hook G 5A PPS 解锁；
 *   实机完整多模式 DTBO 修改（5A PPS / 公版 UFCS 7A / 标准 ADFR ≤144Hz 与超限 AD296 218Hz）
 *   请使用独立离线项目「萤律 DTBO」（Menghua-ovo/ace5pro-dtbo-tweaker）。
 *
 * 用法：
 *   node build_final_dtbo.mjs <dtbo_a_full.img> <dtbo_a_final_data.img> [dtbo_b_full.img] [dtbo_b_final_data.img]
 *
 * 只替换目标属性值，保持 FDT 结构、条目顺序和容器大小不变。补丁完成后必须用
 * 设备端 obk 以自定义 AVB key 重签，并校验嵌入 vbmeta 的 DTBO hash 后再刷入（严禁回锁 BL）。
 *
 * 作者：酷安@使一颗心免于哀伤_ / GitHub@Menghua-ovo
 * 源码来源：https://github.com/aapplle/op13-cvchg（原作者 aapplle）
 */
import { readFileSync, writeFileSync } from "node:fs";

const TARGET = "/fragment@79/__overlay__/oplus,pps_charge";
const DTBO_MAGIC = 0xd7b7ab1e;
const FDT_MAGIC = 0xd00dfeed;

// 55W = 11V bus × 5A adapter current。原厂高温降流保持不动：
// pps_strategy_high_current / pps_strategy_batt_high_temp / pps_over_high_or_low_current
// 均保持原值，只提升常温 5A 档与 4560mV 满充阈值。
const EDITS = [
  ["oplus,curr_max_ma", [5000]],
  ["oplus,pps_strategy_normal_current", [5000]],
  ["oplus,pps_ibat_over_oplus", [6400]],
  ["oplus,pps_ibat_over_third", [6400]],
  ["oplus,pps_full_normal_sw_vbat", [4560]],
  ["oplus,pps_full_normal_hw_vbat", [4580]],
  ["oplus,pps_full_normal_sw_vbat_third", [4560]],
  ["oplus,pps_full_normal_hw_vbat_third", [4580]],
];

const be32 = (b, o) => b.readUInt32BE(o);
function cstr(b, o) {
  if (!Number.isInteger(o) || o < 0 || o >= b.length) {
    throw new Error(`cstr offset out of bounds: ${o} (len=${b.length})`);
  }
  let s = "";
  let p = o;
  while (p < b.length && b[p] !== 0) {
    s += String.fromCharCode(b[p++]);
  }
  if (p >= b.length) {
    throw new Error(`unterminated FDT string at offset 0x${o.toString(16)}`);
  }
  return s;
}

function patchFdt(fdt, label) {
  const b = Buffer.from(fdt);
  if (be32(b, 0) !== FDT_MAGIC) throw new Error(`${label}: bad FDT magic`);
  const offStruct = be32(b, 8);
  const offStrings = be32(b, 12);
  const sizeStruct = be32(b, 36);
  let p = offStruct;
  const stack = [];
  const seen = new Map();
  let inTarget = false;
  while (p < offStruct + sizeStruct) {
    const token = be32(b, p); p += 4;
    if (token === 1) {
      const name = cstr(b, p); p += name.length + 1; p = (p + 3) & ~3;
      stack.push(name);
      inTarget = ("/" + stack.filter(Boolean).join("/")) === TARGET;
    } else if (token === 2) {
      stack.pop();
      inTarget = ("/" + stack.filter(Boolean).join("/")) === TARGET;
    } else if (token === 3) {
      const len = be32(b, p), nameOff = be32(b, p + 4); p += 8;
      const pname = cstr(b, offStrings + nameOff);
      if (inTarget) {
        const edit = EDITS.find(([n]) => n === pname);
        if (edit) {
          const want = edit[1];
          const need = want.length * 4;
          if (len !== need) throw new Error(`${label}: ${pname} len=${len}, expected ${need}`);
          for (let i = 0; i < want.length; i++) b.writeUInt32BE(want[i], p + i * 4);
          seen.set(pname, want);
        }
      }
      p += len; p = (p + 3) & ~3;
    } else if (token === 4) {
      // nop
    } else if (token === 9) {
      break;
    } else {
      throw new Error(`${label}: unknown FDT token ${token} at 0x${(p - 4).toString(16)}`);
    }
  }
  const missing = EDITS.filter(([n]) => !seen.has(n)).map(([n]) => n);
  if (missing.length) throw new Error(`${label}: missing props: ${missing.join(", ")}`);
  return { buf: b, seen };
}

function build(srcName, outName) {
  const full = readFileSync(srcName);
  if (be32(full, 0) !== DTBO_MAGIC) throw new Error(`${srcName}: bad DTBO magic`);
  const total = be32(full, 4);
  const entryOff = be32(full, 12);
  const count = be32(full, 16);
  const entrySize = be32(full, 20);
  if (total === 0 || total > full.length) {
    throw new Error(`${srcName}: invalid DTBO total_size=${total} (file len=${full.length})`);
  }
  console.log(`${srcName}: len=${full.length} total=${total} count=${count}`);
  const out = Buffer.from(full.subarray(0, total));
  let changed = 0;
  for (let i = 0; i < count; i++) {
    const e = entryOff + i * entrySize;
    if (e + 16 > full.length) {
      throw new Error(`${srcName}: entry ${i} header out of bounds at 0x${e.toString(16)}`);
    }
    const size = be32(full, e);
    const offset = be32(full, e + 4);
    const id = be32(full, e + 8);
    const rev = be32(full, e + 12);
    if (size < 4 || offset + size > full.length || offset + size > out.length) {
      throw new Error(`${srcName}: entry ${i} slice out of bounds (offset=${offset} size=${size})`);
    }
    const fdt = full.subarray(offset, offset + size);
    if (be32(fdt, 0) !== FDT_MAGIC) {
      console.log(`  entry ${i}: size=${size} id=${id} rev=${rev} -> not FDT, skip`);
      continue;
    }
    const { buf, seen } = patchFdt(fdt, `${srcName} entry ${i}`);
    buf.copy(out, offset);
    changed++;
    console.log(`  entry ${i}: patched ${JSON.stringify(Object.fromEntries(seen))}`);
  }
  if (!changed) throw new Error(`${srcName}: no FDT patched`);
  let diff = 0;
  for (let i = 0; i < out.length; i++) if (out[i] !== full[i]) diff++;
  console.log(`  bytes_changed=${diff}`);
  writeFileSync(outName, out);
  console.log(`wrote ${outName} (${out.length} bytes)`);
}

const args = process.argv.slice(2);
if (args.length < 2 || args.length % 2 !== 0) {
  console.error("usage: node build_final_dtbo.mjs <in_a.img> <out_a.img> [<in_b.img> <out_b.img>]");
  process.exit(2);
}
for (let i = 0; i < args.length; i += 2) build(args[i], args[i + 1]);
