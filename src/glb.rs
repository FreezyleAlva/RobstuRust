//! Lossless packaging for uncompressed glTF 2.0 scene data. External resource
//! files are streamed in chunks. No network or launching external converters.
use crate::AppResult;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::{Component, Path, PathBuf},
};

enum Source {
    Local(PathBuf),
    Inline(Vec<u8>),
}
struct Entry {
    offset: u64,
    len: u64,
    source: Source,
}
#[derive(Default)]
struct Bin {
    cursor: u64,
    entries: Vec<Entry>,
}
const LIMIT: &str = "Batas GLB 32 bit terlampaui. Ekspor map per bagian.";
fn align(n: u64) -> u64 {
    (n + 3) & !3
}
fn relative(root: &Path, uri: &str) -> AppResult<PathBuf> {
    let mut bytes = uri.as_bytes().iter().copied();
    let mut result = Vec::new();
    while let Some(c) = bytes.next() {
        if c == b'%' {
            let mut digit = || {
                bytes
                    .next()
                    .and_then(|b| (b as char).to_digit(16))
                    .ok_or("Escape URI tidak valid.")
            };
            result.push((digit()? * 16 + digit()?) as u8);
        } else {
            result.push(c);
        }
    }
    let raw = String::from_utf8(result)
        .map_err(|_| "URI harus UTF-8.")?
        .replace('\\', "/");
    let sub = Path::new(&raw);
    if raw.contains([':', '?', '#', '\0'])
        || sub
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err("Hanya aset lokal di dalam direktori ekspor yang didukung.".into());
    }
    let path = fs::canonicalize(root.join(sub))
        .map_err(|_| "Resource ekspor tidak ditemukan. Sertakan .bin dan tekstur asli.")?;
    if !path.starts_with(root) || !path.is_file() {
        return Err("Resource berada di luar folder ekspor.".into());
    }
    Ok(path)
}
fn read_source(
    root: &Path,
    uri: String,
    image: bool,
) -> AppResult<(Source, u64, Option<&'static str>)> {
    let (source, len, prefix) = if uri.starts_with("data:") {
        let (kind, content) = uri.split_once(',').ok_or("Data URI tidak lengkap.")?;
        let valid = if image {
            matches!(kind, "data:image/png;base64" | "data:image/jpeg;base64")
        } else {
            matches!(
                kind,
                "data:application/octet-stream;base64" | "data:application/gltf-buffer;base64"
            )
        };
        if !valid {
            return Err("Tipe data URI belum didukung.".into());
        }
        // Consume the JSON string, then decode into its own allocation.
        // A 64 KiB encoded block always ends on a four-character boundary.
        // Validate padding at the end of the entire asset, not each block.
        let start = uri.len() - content.len();
        if content.len() % 4 != 0
            || content.trim_end_matches('=').contains('=')
            || content.len() - content.trim_end_matches('=').len() > 2
        {
            return Err("Base64 tidak valid.".into());
        }
        let mut bytes = uri.into_bytes();
        let mut block = vec![0u8; 48 * 1024];
        let mut pos = 0;
        for at in (start..bytes.len()).step_by(64 * 1024) {
            let end = (at + 64 * 1024).min(bytes.len());
            let used = STANDARD
                .decode_slice(&bytes[at..end], &mut block)
                .map_err(|_| "Base64 tidak valid.")?;
            bytes[pos..pos + used].copy_from_slice(&block[..used]);
            pos += used;
        }
        bytes.truncate(pos);
        let first = bytes.iter().take(8).copied().collect::<Vec<_>>();
        let n = bytes.len() as u64;
        (Source::Inline(bytes), n, first)
    } else {
        let path = relative(root, &uri)?;
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if (image && !matches!(ext.as_str(), "png" | "jpg" | "jpeg")) || (!image && ext != "bin") {
            return Err("Hanya .bin, .png, .jpg dan .jpeg yang dapat dikemas.".into());
        }
        let f = File::open(&path).map_err(|e| e.to_string())?;
        let n = f.metadata().map_err(|e| e.to_string())?.len();
        let mut head = vec![];
        f.take(8)
            .read_to_end(&mut head)
            .map_err(|e| e.to_string())?;
        (Source::Local(path), n, head)
    };
    if len == 0 || len > u32::MAX as u64 {
        return Err("Ukuran resource tidak valid.".into());
    }
    let mime = if !image {
        None
    } else if prefix.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if prefix.starts_with(&[255, 216, 255]) {
        Some("image/jpeg")
    } else {
        return Err("Tekstur bukan PNG atau JPEG.".into());
    };
    Ok((source, len, mime))
}

impl Bin {
    fn push(&mut self, source: Source, len: u64) -> AppResult<u64> {
        let offset = align(self.cursor);
        if offset + len > u32::MAX as u64 {
            return Err(LIMIT.into());
        }
        self.entries.push(Entry {
            offset,
            len,
            source,
        });
        self.cursor = offset + len;
        Ok(offset)
    }
    fn write(&self, writer: &mut impl Write) -> io::Result<()> {
        let mut pos = 0;
        let mut scratch = vec![0u8; 128 * 1024];
        for item in &self.entries {
            writer.write_all(&[0; 3][..(item.offset - pos) as usize])?;
            match &item.source {
                Source::Inline(bytes) => writer.write_all(bytes)?,
                Source::Local(path) => {
                    let mut f = File::open(path)?;
                    if f.metadata()?.len() != item.len {
                        return Err(io::Error::other("Resource berubah saat diproses."));
                    }
                    let mut left = item.len;
                    while left > 0 {
                        let n = scratch.len().min(left as usize);
                        f.read_exact(&mut scratch[..n])?;
                        writer.write_all(&scratch[..n])?;
                        left -= n as u64;
                    }
                }
            }
            pos = item.offset + item.len;
        }
        writer.write_all(&[0; 3][..(align(pos) - pos) as usize])
    }
}

fn prepare(root: &Path, doc: &mut Value) -> AppResult<Bin> {
    if doc.pointer("/asset/version").and_then(Value::as_str) != Some("2.0") {
        return Err("Dibutuhkan berkas glTF 2.0.".into());
    }
    for key in ["extensionsUsed", "extensionsRequired"] {
        if doc.get(key).and_then(Value::as_array).is_some_and(|ext| {
            ext.iter().any(|v| {
                matches!(
                    v.as_str(),
                    Some(
                        "EXT_meshopt_compression"
                            | "KHR_meshopt_compression"
                            | "KHR_texture_basisu"
                            | "EXT_texture_webp"
                    )
                )
            })
        }) {
            return Err("Ekspor ulang tanpa kompresi meshopt atau tekstur ekstensi.".into());
        }
    }
    let mut bin = Bin::default();
    let mut locations = vec![];
    let buffers = doc
        .get_mut("buffers")
        .and_then(Value::as_array_mut)
        .ok_or("Bagian buffers tidak ditemukan.")?;
    for buffer in buffers.iter_mut() {
        let Some(Value::String(uri)) = buffer.as_object_mut().and_then(|b| b.remove("uri")) else {
            return Err("URI buffer tidak ada.".into());
        };
        let (src, len, _) = read_source(root, uri, false)?;
        if buffer["byteLength"].as_u64() != Some(len) {
            return Err("Panjang buffer berbeda dari byteLength.".into());
        }
        locations.push((bin.push(src, len)?, len));
    }
    if locations.is_empty() {
        return Err("Buffer kosong.".into());
    }
    let mut views = doc
        .as_object_mut()
        .and_then(|o| o.remove("bufferViews"))
        .unwrap_or_else(|| json!([]));
    let views = views.as_array_mut().ok_or("bufferViews harus array.")?;
    for view in views.iter_mut() {
        let index = view["buffer"].as_u64().ok_or("Indeks buffer tidak ada.")?;
        let (base, capacity) = *locations
            .get(index as usize)
            .ok_or("Indeks buffer di luar batas.")?;
        let offset = match view.get("byteOffset") {
            Some(v) => v.as_u64().ok_or("byteOffset tidak valid.")?,
            None => 0,
        };
        let size = view["byteLength"]
            .as_u64()
            .ok_or("byteLength tidak valid.")?;
        if size == 0 || offset > capacity || size > capacity - offset {
            return Err("bufferView melewati batas buffer.".into());
        }
        view["buffer"] = json!(0);
        view["byteOffset"] = json!(offset + base);
    }
    let original_view_count = views.len();
    let mut textures = HashMap::<String, (usize, Option<&'static str>)>::new();
    if let Some(images) = doc.get_mut("images") {
        for image in images
            .as_array_mut()
            .ok_or("images harus array.")?
            .iter_mut()
        {
            if let Some(resource) = image.as_object_mut().and_then(|v| v.remove("uri")) {
                let Value::String(uri) = resource else {
                    return Err("URI tekstur tidak valid.".into());
                };
                if image.get("bufferView").is_some() {
                    return Err("Gambar memiliki dua sumber.".into());
                }
                // Only identical local URIs may share a bufferView. Keep
                // separate image and texture objects, samplers and materials.
                let key = (!uri.starts_with("data:")).then(|| uri.clone());
                let (index, mime) = if let Some(cached) = key.as_ref().and_then(|v| textures.get(v))
                {
                    *cached
                } else {
                    let (source, len, mime) = read_source(root, uri, true)?;
                    let offset = bin.push(source, len)?;
                    let view = views.len();
                    views.push(json!({"buffer":0,"byteOffset":offset,"byteLength":len}));
                    if let Some(key) = key {
                        textures.insert(key, (view, mime));
                    }
                    (view, mime)
                };
                image["mimeType"] = json!(mime);
                image["bufferView"] = json!(index);
            } else if image["bufferView"]
                .as_u64()
                .is_none_or(|v| v >= original_view_count as u64)
                || !matches!(image["mimeType"].as_str(), Some("image/jpeg" | "image/png"))
            {
                return Err("bufferView atau tipe gambar belum didukung.".into());
            }
        }
    }
    doc["buffers"] = json!([{"byteLength":bin.cursor}]);
    if !views.is_empty() {
        doc["bufferViews"] = Value::Array(std::mem::take(views));
    }
    Ok(bin)
}

pub fn pack(input: &Path, out: &Path) -> AppResult<u64> {
    if !input
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("gltf"))
        || !out
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("glb"))
    {
        return Err("Gunakan input .gltf dan output .glb.".into());
    }
    if out.exists() {
        return Err("Output sudah ada. Pilih nama GLB baru.".into());
    }
    let full = fs::canonicalize(input).map_err(|e| e.to_string())?;
    let root = full.parent().ok_or("Tidak ada folder sumber.")?;
    let file = File::open(&full).map_err(|e| e.to_string())?;
    const MAX_JSON: u64 = 128 * 1024 * 1024;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    if !full.is_file() || len > MAX_JSON {
        return Err("Batas JSON 128 MiB. Pisahkan map atau gunakan buffer eksternal.".into());
    }
    // Parse a bounded slice for ordinary scenes. In contrast to a byte-at-a-time
    // reader, serde_json can scan unescaped strings in long contiguous spans.
    // Drop the input before decoding resources. Above 40 MiB prefer a stream.
    let mut doc: Value = if len <= 40 * 1024 * 1024 {
        let mut bytes = vec![0u8; len as usize];
        let mut file = file;
        file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        if file.metadata().map_err(|e| e.to_string())?.len() != len {
            return Err("JSON berubah saat dibaca.".into());
        }
        serde_json::from_slice(&bytes)
    } else {
        serde_json::from_reader(io::BufReader::new(file.take(MAX_JSON + 1)))
    }
    .map_err(|e| e.to_string())?;
    let bin = prepare(root, &mut doc)?;
    let json = serde_json::to_vec(&doc).map_err(|e| e.to_string())?;
    let size = align(json.len() as u64);
    let binary = align(bin.cursor);
    let total = 28 + size + binary;
    if total > u32::MAX as u64 {
        return Err(LIMIT.into());
    }
    let output = File::create_new(out).map_err(|e| e.to_string())?;
    let result = (|| -> io::Result<()> {
        let mut writer = BufWriter::new(output);
        for n in [0x46546c67, 2, total as u32, size as u32, 0x4e4f534a] {
            writer.write_all(&n.to_le_bytes())?;
        }
        writer.write_all(&json)?;
        writer.write_all(&[32; 3][..size as usize - json.len()])?;
        writer.write_all(&(binary as u32).to_le_bytes())?;
        writer.write_all(b"BIN\0")?;
        bin.write(&mut writer)?;
        writer.flush()
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(out);
        return Err(e.to_string());
    }
    Ok(total)
}
