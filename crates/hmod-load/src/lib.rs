//! Leitura do `.hmod` no mesmo espírito do carregador WASM do Horizon.

mod parts;

pub use parts::check_block_parts;

use sha2::{Digest, Sha512};
use std::io::{Cursor, Read};
use std::path::Path;
use zip::ZipArchive;

const WASM_MAGIC: &[u8] = b"\0asm";
const EXPORTS: [&str; 3] = ["horizon_layout", "horizon_in", "horizon_hook"];

#[derive(Debug)]
pub struct LoadReport {
    pub id: String,
    pub sha512: String,
    pub wasm_bytes: usize,
}

#[derive(Debug)]
pub struct LoadError(pub String);

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

pub fn load_hmod(bytes: &[u8]) -> Result<LoadReport, LoadError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|err| LoadError(format!("o .hmod não é um zip: {err}")))?;
    let manifest = read_entry(&mut archive, "horizon-mod.toml")?;
    let manifest = String::from_utf8(manifest)
        .map_err(|_| LoadError("horizon-mod.toml não é UTF-8".into()))?;
    let id = field(&manifest, "id")?;
    let expected = wasm_sha(&manifest)?;
    let wasm = read_entry(&mut archive, "mod.wasm")?;
    if wasm.len() < 8 || &wasm[..4] != WASM_MAGIC {
        return Err(LoadError("mod.wasm não é WebAssembly".into()));
    }
    let actual = hex_sha512(&wasm);
    if actual != expected {
        return Err(LoadError(format!(
            "SHA-512 do mod.wasm não confere com [wasm]\n  manifesto: {expected}\n  arquivo:   {actual}"
        )));
    }
    for name in EXPORTS {
        if !contains_export(&wasm, name) {
            return Err(LoadError(format!(
                "mod.wasm não exporta `{name}`, que o Horizon liga na carga"
            )));
        }
    }
    Ok(LoadReport {
        id,
        sha512: actual,
        wasm_bytes: wasm.len(),
    })
}

pub fn load_hmod_file(path: &Path) -> Result<LoadReport, LoadError> {
    let bytes = std::fs::read(path)
        .map_err(|err| LoadError(format!("não li {}: {err}", path.display())))?;
    load_hmod(&bytes)
}

fn read_entry<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Result<Vec<u8>, LoadError> {
    let mut entry = archive
        .by_name(name)
        .map_err(|_| LoadError(format!("falta `{name}` no pacote")))?;
    let mut bytes = Vec::new();
    entry
        .read_to_end(&mut bytes)
        .map_err(|err| LoadError(format!("não li `{name}`: {err}")))?;
    Ok(bytes)
}

fn field(manifest: &str, key: &str) -> Result<String, LoadError> {
    manifest
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| unquote(value.trim()))
        })
        .filter(|value| !value.is_empty())
        .ok_or_else(|| LoadError(format!("horizon-mod.toml sem `{key}`")))
}

fn wasm_sha(manifest: &str) -> Result<String, LoadError> {
    let mut in_wasm = false;
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_wasm = trimmed == "[wasm]";
            continue;
        }
        if in_wasm {
            if let Some(value) = trimmed.strip_prefix("sha512") {
                let value = value.trim().trim_start_matches('=').trim();
                let value = unquote(value);
                if value.len() == 128 && value.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Ok(value.to_ascii_lowercase());
                }
                return Err(LoadError("sha512 do [wasm] não tem 128 hex".into()));
            }
        }
    }
    Err(LoadError("o manifesto não tem [wasm] sha512".into()))
}

fn unquote(value: &str) -> String {
    value
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_string()
}

fn hex_sha512(bytes: &[u8]) -> String {
    let digest = Sha512::digest(bytes);
    let mut out = String::with_capacity(128);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn contains_export(wasm: &[u8], name: &str) -> bool {
    wasm.windows(name.len())
        .any(|window| window == name.as_bytes())
}
