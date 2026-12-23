/* 梦华 Ace 5 Pro 工具箱 WebUI 构建脚本
 * 将 webroot-src/js/main.js 及其 ES 模块依赖打包为单一 IIFE，输出到既有路径 webroot/app.js。
 * 约束：零第三方依赖、未压缩可读、UTF-8 纯 LF、确定性输出（CI 用 git diff --exit-code 校验一致）。
 */
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const entry = resolve(root, "webroot-src/js/main.js");
const outfile = resolve(root, "webroot/app.js");

const result = await Bun.build({
  entrypoints: [entry],
  format: "iife",
  target: "browser",
  minify: false,
  sourcemap: "none",
  banner: "/* 梦华 Ace 5 Pro 工具箱 MIUIX WebUI 前端控制逻辑（由 webroot-src 构建生成，请勿直接修改） */"
});

if (!result.success) {
  for (const log of result.logs) console.error(String(log));
  process.exit(1);
}

const text = (await result.outputs[0].text()).replace(/\r\n?/g, "\n");
if (text.indexOf("\uFFFD") >= 0) {
  console.error("构建产物不是合法 UTF-8 文本，已中止");
  process.exit(1);
}

writeFileSync(outfile, text, "utf8");
const check = readFileSync(outfile);
if (check.indexOf(0x0d) >= 0) {
  console.error("构建产物仍包含 CR，已中止");
  process.exit(1);
}
console.log("webroot/app.js: " + check.length + " bytes, " + text.split("\n").length + " lines");
