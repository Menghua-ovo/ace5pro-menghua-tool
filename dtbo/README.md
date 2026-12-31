# DTBO

本目录只放 5A PPS 的早期 dtbo 补丁脚本与说明，不包含任何分区镜像。

> 完整功能（5A PPS、公版 UFCS 7A、标准 ≤144Hz 与超限 AD296 真物理 218Hz 双模式刷新率超频、免禁 AVB `vbmeta` 重摆、OTA 系统包提取）请使用独立离线项目 **萤律 DTBO**
> （[`ace5pro-dtbo-tweaker`](https://github.com/Menghua-ovo/ace5pro-dtbo-tweaker)，仅面向一加 Ace 5 Pro `PKR110`）；若只需免改分区使用 5A PPS，主力模块 **梦华萤律** 已默认开启内核 Hook G 自动适配。
> 本目录的 `tools/build_final_dtbo.mjs` 只做早期 PPS 侧 8 个属性的原地替换留档，
> 不包含 `ufcs_charge_third_strategy` 改动，也不会重摆 vbmeta。

## 关于 UFCS 两条路径

- **官方 100W 私有 UFCS**（`ufcs_charge_oplus_strategy`）：原厂已是 9100mA /
  `ufcs_ibat_over_oplus=10500`（约 11V/9.1A），**不需要修改 dtbo**，本目录脚本也不碰它。
- **公版 / 第三方 UFCS**（`ufcs_charge_third_strategy`）：原厂
  `ufcs_ibat_over_third=5400`、阶梯 3000mA 起；可放开到 7A（阈值 7500、阶梯
  7000mA 起）。这一项由 **萤律 DTBO**（`ace5pro-dtbo-tweaker`）完成，**本目录脚本不包含**。
- 不要把网上来源不明的「公版 7A + 5A PPS」镜像直接当成品刷入：不同镜像的
  entry 0 / entry 1、阈值与阶梯可能不匹配，应以本机提取 / OTA 提取后重新生成、
  备份原镜像再进行。

完整的 dtbo 说明、AVB 风险与恢复命令见仓库根目录 `README.md` 的
「环境要求」与「关联项目」两节，以及下方「刷入与恢复」。

## 需要禁用 AVB 吗？

**不需要全局禁用 AVB。** 在当前 PKR110 固件和本目录提供的已重签镜像下，未执行
`--disable-verity` / `--disable-verification`，也未刷空 `vbmeta`：

- Bootloader 已解锁，允许刷入自定义签名镜像。
- DTBO 已用设备端 `obk` 以自定义 AVB key 重签，镜像自身 AVB footer/hash 自洽。
- 当前固件顶层 `vbmeta_a` 不包含 DTBO hash，不会触发 vbmeta 链校验失败。
- A 槽镜像已实机刷入并正常开机，`dmesg` 已确认 5A 参数生效。

仅适用于 `PKR110_17.0.0.101(CN01)`。其他固件请先确认顶层 `vbmeta` 是否包含
DTBO hash；Bootloader 必须保持解锁，OTA 前恢复原厂 DTBO，B 槽需按相同流程重签。
**不建议把“禁用 AVB”作为常规方案。**

## 生成

```bash
node tools/build_final_dtbo.mjs dtbo_a_full.img dtbo_a_final_data.img
node tools/build_final_dtbo.mjs dtbo_b_full.img dtbo_b_final_data.img
```

补丁只做属性值原地替换，保持 FDT 结构、条目顺序和容器大小不变。生成后必须用
设备端 `obk` 以自定义 AVB key 重签：

```bash
obk --root /data/local/tmp/obkroot \
    --profiles /data/local/tmp/obk_profiles \
    avb sign --in dtbo_a_final_data.img --out dtbo_a_final_signed.img \
    --partition-size 25165824
```

## 刷入与恢复

```bash
adb reboot bootloader
fastboot flash dtbo_a dtbo_a_final_signed.img
fastboot reboot
```

恢复原厂：

```bash
fastboot flash dtbo_a dtbo_a_stock_signed.img
```

> 仅适用于一加 Ace 5 Pro（PKR110）对应固件。刷写前务必备份原机 dtbo，并确认
> Bootloader 已解锁。OTA 前请先恢复原厂 DTBO。
