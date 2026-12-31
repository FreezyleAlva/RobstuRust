use robsturust::glb::pack;
use serde_json::{json, Value};
use std::{fs, path::PathBuf};
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "robsturust-glb-{}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            std::thread::current().id()
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn word(data: &[u8], i: usize) -> usize {
    u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) as usize
}
#[test]
fn correct_chunk_layout_padding_references_and_no_overwrite() {
    let d = Scratch::new();
    d.write("test file.bin", [1, 2, 3]);
    let doc = json!({"asset":{"version":"2.0"},"buffers":[{"byteLength":3,"uri":"test%20file.bin"},{"byteLength":2,"uri":"data:application/octet-stream;base64,BAU="}],"bufferViews":[{"buffer":1,"byteLength":2}],"images":[{"uri":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="}]});
    let input = d.write("map.gltf", doc.to_string());
    let out = d.0.join("map.glb");
    let len = pack(&input, &out).unwrap();
    let bytes = fs::read(&out).unwrap();
    assert_eq!(&bytes[..4], b"glTF");
    assert_eq!(word(&bytes, 4), 2);
    assert_eq!(len as usize, word(&bytes, 8));
    assert_eq!(bytes.len(), len as usize);
    let end = 20 + word(&bytes, 12);
    assert_eq!(end % 4, 0);
    assert_eq!(&bytes[16..20], b"JSON");
    let meta: Value = serde_json::from_slice(&bytes[20..end]).unwrap();
    assert_eq!(meta["bufferViews"][0]["byteOffset"], 4);
    assert_eq!(meta["bufferViews"][1]["byteOffset"], 8);
    assert_eq!(meta["images"][0]["mimeType"], "image/png");
    assert_eq!(meta["images"][0]["bufferView"], 1);
    assert!(meta["images"][0].get("uri").is_none());
    assert_eq!(&bytes[end + 4..end + 8], b"BIN\0");
    assert_eq!(&bytes[end + 8..end + 16], &[1, 2, 3, 0, 4, 5, 0, 0]);
    assert!(pack(&input, &out).is_err());
    assert_eq!(fs::read(&out).unwrap(), bytes);
}
#[test]
fn rejects_invalid_uri_and_invalid_byte_length_without_writes() {
    let d = Scratch::new();
    d.write("a.bin", [1, 2, 3]);
    let out = d.0.join("map.glb");
    for uri in [
        "../x.bin",
        "%2e%2e%2fsecret.bin",
        "c:/map.bin",
        "//network/a.bin",
        "https://host/a.bin",
        "file:///a.bin",
        "a.bin",
        "data:application/octet-stream;base64,abs!",
        "bad%XX.bin",
    ] {
        let doc = json!({"asset":{"version":"2.0"},"buffers":[{"byteLength":4,"uri":uri}]});
        assert!(pack(&d.write("map.gltf", doc.to_string()), &out).is_err());
        assert!(!out.exists());
    }
}
#[test]
fn invalid_view_offset_or_type_does_not_create_output() {
    let d = Scratch::new();
    d.write("a.bin", [1, 2, 3]);
    let out = d.0.join("map.glb");
    for view in [
        json!({"buffer":0,"byteOffset":1,"byteLength":3}),
        json!({"buffer":1,"byteLength":1}),
        json!({"buffer":0,"byteLength":0}),
        json!({"buffer":0,"byteOffset":-1,"byteLength":1}),
    ] {
        let doc = json!({"asset":{"version":"2.0"},"buffers":[{"byteLength":3,"uri":"a.bin"}],"bufferViews":[view]});
        assert!(pack(&d.write("map.gltf", doc.to_string()), &out).is_err());
        assert!(!out.exists());
    }
}

#[test]
fn image_payload_is_shared_without_changing_metadata_or_samplers() {
    let d = Scratch::new();
    let png = b"\x89PNG\r\n\x1a\nabcdefghijklmnop";
    d.write("same.png", png);
    d.write("data.bin", [1u8, 2, 3, 4]);
    let doc = json!({"asset":{"version":"2.0"},"buffers":[{"byteLength":4,"uri":"data.bin"}],
        "images":[{"name":"first","uri":"same.png"},{"name":"second","uri":"same.png"}],
        "textures":[{"sampler":0,"source":0},{"sampler":1,"source":1}]});
    let out = d.0.join("out.glb");
    pack(&d.write("input.gltf", doc.to_string()), &out).unwrap();
    let bytes = fs::read(&out).unwrap();
    let end = 20 + word(&bytes, 12);
    let parsed: Value = serde_json::from_slice(&bytes[20..end]).unwrap();
    assert_eq!(parsed["textures"], doc["textures"]);
    assert_eq!(
        parsed["images"][0]["bufferView"],
        parsed["images"][1]["bufferView"]
    );
    assert_eq!(parsed["images"][1]["name"], "second");
    assert_eq!(&bytes[end + 12..], png);
}
#[test]
fn inline_buffer_decodes_across_chunk_boundary_and_rejects_midstream_padding() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let d = Scratch::new();
    for n in [49151, 49152, 49153, 99888] {
        let data: Vec<_> = (0..n).map(|i| (i % 245) as u8).collect();
        let input = json!({"asset":{"version":"2.0"},"buffers":[{"byteLength":n,"uri":format!("data:application/octet-stream;base64,{}",STANDARD.encode(&data))}]});
        let output = d.0.join(format!("{n}.glb"));
        pack(&d.write("b.gltf", input.to_string()), &output).unwrap();
        let bytes = fs::read(output).unwrap();
        let start = 28 + word(&bytes, 12);
        assert_eq!(&bytes[start..start + n], &data);
    }
    let invalid = json!({"asset":{"version":"2.0"},"buffers":[{"byteLength":2,"uri":"data:application/octet-stream;base64,QQ==Qg=="}]});
    assert!(pack(
        &d.write("bad.gltf", invalid.to_string()),
        &d.0.join("bad.glb")
    )
    .is_err());
}
