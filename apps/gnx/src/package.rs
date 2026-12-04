use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::{Component, Path},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u16,
    architecture: String,
    product_version: String,
    source_commit: String,
    base_image: String,
    files: Vec<Entry>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    sha256: String,
}

pub fn verify(root: &Path) -> io::Result<Vec<String>> {
    let file = fs::File::open(root.join("manifest.json"))?;
    if file.metadata()?.len() > 65536 {
        return Err(io::Error::other("manifiesto fuera de límite"));
    }
    let manifest: Manifest = serde_json::from_reader(file.take(65537))
        .map_err(|_| io::Error::other("manifiesto inválido"))?;
    if manifest.version != 1
        || manifest.architecture != "x86_64"
        || manifest.files.len() > 256
        || manifest.product_version != env!("CARGO_PKG_VERSION")
        || manifest.source_commit.len() != 40
        || !manifest
            .source_commit
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
        || !manifest.base_image.starts_with("sha256:")
        || manifest.base_image.len() != 71
        || !manifest.base_image[7..]
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
    {
        return Err(io::Error::other("paquete incompatible"));
    }
    let required = [
        "rootfs.tar",
        "images/mesh.oci.tar",
        "images/dns.oci.tar",
        "images/gateway.oci.tar",
        "images/compute.oci.tar",
        "scripts/install.run",
        "config/wsl.conf",
        "config/images.json",
        "config/lxc.json",
        "scripts/prepare-lxc.run",
        "scripts/stack-access.run",
        "scripts/enroll-stack.run",
        "scripts/install-console.run",
        "scripts/update-component.run",
        "config/update-catalog.json",
        "config/console.json",
        "console/rustfs-console-v0.1.38.zip",
        "config/compute/stack-dns.conf",
        "config/gateway/private-stack.caddy",
        "config/windows-wslconfig",
        "config/web/index.html",
        "scripts/configure.run",
        "scripts/install-pve-tls.run",
        "config/compute/pveproxy.conf",
        "config/systemd/gnx-core.target",
        "config/quadlet/gnx-core-compute.container",
        "config/quadlet/gnx-core-dns.container",
        "config/quadlet/gnx-core-mesh.container",
        "scripts/tls.run",
        "config/pki/ca.cnf",
        "config/pki/node.ext",
        "config/gateway/Caddyfile",
        "config/quadlet/gnx-core-gateway.container",
        "config/systemd/gnx-core-crl.service",
        "config/systemd/gnx-core-crl.timer",
        "config/preview-inputs.json",
        "preview/bundle.tar.gz",
        "preview/manifest.json",
        "preview/provenance.json",
        "scripts/preview-guest.run",
        "scripts/preview-register.run",
        "scripts/preview-access.run",
        "config/gateway/preview.caddy",
    ];
    for name in required {
        if !manifest.files.iter().any(|entry| entry.path == name) {
            return Err(io::Error::other(format!("paquete incompleto: {name}")));
        }
    }
    let mut seen = std::collections::HashSet::new();
    let pin: serde_json::Value =
        serde_json::from_str(include_str!("../../../config/preview-inputs.json"))
            .map_err(io::Error::other)?;
    if fs::read(root.join("config/preview-inputs.json"))?
        != include_bytes!("../../../config/preview-inputs.json")
    {
        return Err(io::Error::other(
            "input Preview difiere del aprobado al compilar",
        ));
    }
    for (path, key) in [
        ("preview/bundle.tar.gz", "bundle_sha256"),
        ("preview/manifest.json", "manifest_sha256"),
        ("preview/provenance.json", "provenance_sha256"),
    ] {
        if manifest
            .files
            .iter()
            .find(|entry| entry.path == path)
            .map(|entry| entry.sha256.as_str())
            != pin[key].as_str()
        {
            return Err(io::Error::other(
                "payload Preview no coincide con el input aprobado",
            ));
        }
    }
    let mut paths = Vec::new();
    for entry in manifest.files {
        let path = Path::new(&entry.path);
        if path.is_absolute()
            || path
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
            || entry.path.contains([':', '\\'])
            || !seen.insert(entry.path.to_ascii_lowercase())
            || entry.sha256.len() != 64
            || !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(io::Error::other("entrada de paquete inválida"));
        }
        let mut parent = root.to_path_buf();
        for part in path.components() {
            parent.push(part.as_os_str());
            let metadata = fs::symlink_metadata(&parent)?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if metadata.file_attributes() & 0x400 != 0 {
                    return Err(io::Error::other("enlace en el paquete"));
                }
            }
            if metadata.file_type().is_symlink() {
                return Err(io::Error::other("enlace en el paquete"));
            }
        }
        let mut file = fs::File::open(root.join(path))?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 65536];
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        if format!("{:x}", hash.finalize()) != entry.sha256.to_ascii_lowercase() {
            return Err(io::Error::other(format!("hash inválido: {}", entry.path)));
        }
        paths.push(entry.path);
    }
    Ok(paths)
}
