// SPDX-License-Identifier: GPL-2.0-only
// 轻量只读 ELF64(LE, AArch64) 解析器：仅提取内核模块的 __versions 与导出符号 CRC。
// 零第三方 crate；所有越界/截断一律返回 Err，绝不 panic（Fail-Closed）。

const EM_AARCH64: u16 = 183;
const SHT_NOBITS: u32 = 8;
const SHN_ABS: u16 = 0xFFF1;
const MAX_SECTIONS: usize = 4096;

#[derive(Clone, Copy)]
pub struct Section<'a> {
    pub name: &'a str,
    pub link: u32,
    pub entsize: usize,
    pub data: &'a [u8],
}

pub struct Elf64<'a> {
    sections: Vec<Section<'a>>,
}

fn rd16(d: &[u8], o: usize) -> Option<u16> {
    let b = d.get(o..o.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn rd32(d: &[u8], o: usize) -> Option<u32> {
    let b = d.get(o..o.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn rd64(d: &[u8], o: usize) -> Option<u64> {
    let b = d.get(o..o.checked_add(8)?)?;
    Some(u64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

impl<'a> Elf64<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, &'static str> {
        if data.len() < 64 || data.get(0..4) != Some(b"\x7fELF") {
            return Err("not_elf");
        }
        if data[4] != 2 || data[5] != 1 {
            return Err("not_elf64le");
        }
        if rd16(data, 18) != Some(EM_AARCH64) {
            return Err("not_aarch64");
        }
        let shoff = rd64(data, 40).ok_or("trunc")? as usize;
        let shentsize = rd16(data, 58).ok_or("trunc")? as usize;
        let shnum = rd16(data, 60).ok_or("trunc")? as usize;
        let shstrndx = rd16(data, 62).ok_or("trunc")? as usize;
        if shnum == 0 || shnum > MAX_SECTIONS || shentsize < 64 || shstrndx >= shnum {
            return Err("bad_sht");
        }
        let table_len = shentsize.checked_mul(shnum).ok_or("bad_sht")?;
        let table_end = shoff.checked_add(table_len).ok_or("bad_sht")?;
        if table_end > data.len() {
            return Err("bad_sht");
        }
        let mut raw = Vec::with_capacity(shnum);
        for i in 0..shnum {
            let p = shoff + i * shentsize;
            let sh_name = rd32(data, p).ok_or("trunc")? as usize;
            let sh_type = rd32(data, p + 4).ok_or("trunc")?;
            let sh_off = rd64(data, p + 24).ok_or("trunc")? as usize;
            let sh_size = rd64(data, p + 32).ok_or("trunc")? as usize;
            let sh_link = rd32(data, p + 40).ok_or("trunc")?;
            let sh_entsize = rd64(data, p + 56).ok_or("trunc")? as usize;
            if sh_type != SHT_NOBITS {
                let end = sh_off.checked_add(sh_size).ok_or("bad_sec")?;
                if end > data.len() {
                    return Err("bad_sec");
                }
            }
            raw.push((sh_name, sh_type, sh_off, sh_size, sh_link, sh_entsize));
        }
        let (_, _, str_off, str_size, _, _) = *raw.get(shstrndx).ok_or("bad_sht")?;
        let str_end = str_off.checked_add(str_size).ok_or("bad_sec")?;
        let strtab = data.get(str_off..str_end).ok_or("bad_sec")?;
        let mut sections = Vec::with_capacity(shnum);
        for (sh_name, sh_type, sh_off, sh_size, sh_link, sh_entsize) in raw {
            let name_bytes = strtab.get(sh_name..).unwrap_or(&[]);
            let name_bytes = name_bytes.split(|b| *b == 0).next().unwrap_or(&[]);
            let name = std::str::from_utf8(name_bytes).unwrap_or("");
            let bytes = if sh_type == SHT_NOBITS {
                &data[0..0]
            } else {
                &data[sh_off..sh_off + sh_size]
            };
            sections.push(Section {
                name,
                link: sh_link,
                entsize: sh_entsize,
                data: bytes,
            });
        }
        Ok(Elf64 { sections })
    }

    pub fn section(&self, name: &str) -> Option<&Section<'a>> {
        self.sections.iter().find(|s| s.name == name)
    }

    /// 解析 `__versions`（每项 64 字节：u64 crc + 56 字节 NUL 结尾符号名）。
    pub fn versions(&self) -> Option<Vec<(&'a str, u64)>> {
        let sec = self.section("__versions")?;
        if sec.data.is_empty() || sec.data.len() % 64 != 0 {
            return None;
        }
        let mut out = Vec::new();
        for chunk in sec.data.chunks_exact(64) {
            let crc = u64::from_le_bytes([
                chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
            ]);
            let nm = chunk[8..].split(|b| *b == 0).next().unwrap_or(&[]);
            let nm = std::str::from_utf8(nm).ok()?;
            if !nm.is_empty() {
                out.push((nm, crc));
            }
        }
        Some(out)
    }

    /// 解析导出符号 CRC：`__ksymtab(_gpl)` 按 st_value 排序后与 `__kcrctab(_gpl)` 同索引配对，
    /// 并补充 `__crc_*`（SHN_ABS）兜底。
    pub fn export_crcs(&self) -> Vec<(&'a str, u32)> {
        let mut out = Vec::new();
        let Some(symtab) = self.section(".symtab") else {
            return out;
        };
        let Some(strsec) = self.sections.get(symtab.link as usize) else {
            return out;
        };
        let strdata = strsec.data;
        let entsize = if symtab.entsize >= 24 {
            symtab.entsize
        } else {
            24
        };
        if symtab.data.len() % entsize != 0 {
            return out;
        }
        let mut syms: Vec<(&'a str, u16, u64)> = Vec::new();
        for chunk in symtab.data.chunks_exact(entsize) {
            let Some(st_name) = rd32(chunk, 0) else {
                break;
            };
            let Some(shndx) = rd16(chunk, 6) else {
                break;
            };
            let Some(value) = rd64(chunk, 8) else {
                break;
            };
            let nm = strdata.get(st_name as usize..).unwrap_or(&[]);
            let nm = nm.split(|b| *b == 0).next().unwrap_or(&[]);
            let nm = std::str::from_utf8(nm).unwrap_or("");
            syms.push((nm, shndx, value));
        }
        for (tab, crctab) in [
            ("__ksymtab", "__kcrctab"),
            ("__ksymtab_gpl", "__kcrctab_gpl"),
        ] {
            if self.section(tab).is_none() {
                continue;
            }
            let Some(c) = self.section(crctab) else {
                continue;
            };
            let Some(tidx) = self.sections.iter().position(|s| s.name == tab) else {
                continue;
            };
            let tidx = tidx as u16;
            let mut names: Vec<(u64, &'a str)> = syms
                .iter()
                .filter(|(_, sh, _)| *sh == tidx)
                .filter_map(|(n, _, v)| n.strip_prefix("__ksymtab_").map(|nm| (*v, nm)))
                .collect();
            names.sort_by_key(|x| x.0);
            for (i, (_, nm)) in names.iter().enumerate() {
                let Some(b) = c.data.get(i * 4..i * 4 + 4) else {
                    break;
                };
                out.push((*nm, u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
            }
        }
        for (n, sh, v) in syms {
            if sh == SHN_ABS {
                if let Some(nm) = n.strip_prefix("__crc_") {
                    out.push((nm, v as u32));
                }
            }
        }
        out
    }
}
