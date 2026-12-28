/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Reader for `.metallib` files, which contain the compiled shaders of an app.
//!
//! Part of ipasim, not of upstream touchHLE.

use super::bitcode::Res;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Stage {
    Vertex,
    Fragment,
    Compute,
}

#[derive(Debug)]
pub struct Entry {
    pub name: String,
    pub stage: Stage,
    /// LLVM bitcode, see [super::bitcode].
    pub code: Vec<u8>,
}

pub fn is_metallib(data: &[u8]) -> bool {
    data.starts_with(b"MTLB")
}

pub fn parse(data: &[u8]) -> Res<Vec<Entry>> {
    const DAMAGED: &str = "shader library is damaged";
    let bytes = |offset: usize, size: usize| -> Res<&[u8]> {
        let end = offset.checked_add(size).ok_or(DAMAGED)?;
        Ok(data.get(offset..end).ok_or(DAMAGED)?)
    };
    let u64_at = |offset| -> Res<usize> {
        Ok(u64::from_le_bytes(bytes(offset, 8)?.try_into().unwrap()) as usize)
    };
    if !is_metallib(data) {
        return Err("not a shader library".to_string());
    }
    let list = u64_at(0x18)?;
    let code_base = u64_at(0x48)?;
    let count = u32::from_le_bytes(bytes(list, 4)?.try_into().unwrap());

    let mut res = Vec::new();
    let mut offset = list + 4;
    for _ in 0..count {
        let size = u32::from_le_bytes(bytes(offset, 4)?.try_into().unwrap()) as usize;
        let tags = bytes(offset, size.max(4))?;
        offset += size.max(4);

        let mut name = String::new();
        let mut stage = None;
        let mut code_size = None;
        let mut code_offset = 0;
        let mut pos = 4;
        while let Some(tag) = tags.get(pos..pos + 4) {
            if tag == b"ENDT" {
                break;
            }
            let size = tags.get(pos + 4..pos + 6).ok_or(DAMAGED)?;
            let size = u16::from_le_bytes(size.try_into().unwrap()) as usize;
            let content = tags.get(pos + 6..pos + 6 + size).ok_or(DAMAGED)?;
            pos += 6 + size;
            let number = |i: usize| -> Res<usize> {
                let content = content.get(i * 8..i * 8 + 8).ok_or(DAMAGED)?;
                Ok(u64::from_le_bytes(content.try_into().unwrap()) as usize)
            };
            match tag {
                b"NAME" => {
                    let end = content.iter().position(|&b| b == 0).unwrap_or(size);
                    name = String::from_utf8_lossy(&content[..end]).into_owned();
                }
                b"TYPE" => {
                    stage = match content.first() {
                        Some(0) => Some(Stage::Vertex),
                        Some(1) => Some(Stage::Fragment),
                        Some(2) => Some(Stage::Compute),
                        _ => None,
                    }
                }
                b"MDSZ" => code_size = Some(number(0)?),
                // Offsets of two kinds of metadata, then the code
                b"OFFT" => code_offset = number(2)?,
                _ => (),
            }
        }
        // Skip things like ray tracing functions.
        if let Some(stage) = stage {
            let start = code_base.checked_add(code_offset).ok_or(DAMAGED)?;
            // Old libraries don't have the size here, but it's in the header of
            // the bitcode too.
            let code_size = match code_size {
                Some(size) => size,
                None => data.len().checked_sub(start).ok_or(DAMAGED)?,
            };
            res.push(Entry {
                name,
                stage,
                code: bytes(start, code_size)?.to_vec(),
            });
        }
    }
    Ok(res)
}
