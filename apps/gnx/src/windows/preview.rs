use super::{
    deploy::command,
    identity::{Identity, Ownership},
    security,
};
use crate::{
    deployment::{Bundle, File},
    protocol::{DISTRO, invalid},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    time::Duration,
};

const PIN: &str = include_str!("../../../../config/preview-inputs.json");
const INPUT: &str = "preview-input.json";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Input {
    version: u16,
    owner: Ownership,
    bundle: Bundle,
}

fn fixed_bundle() -> Bundle {
    let files = [
        (
            "preview.network",
            include_str!("../../../../stacks/preview/quadlets/preview.network"),
        ),
        (
            "preview-ui.container",
            include_str!("../../../../stacks/preview/quadlets/preview-ui.container"),
        ),
        (
            "preview-memos.container",
            include_str!("../../../../stacks/preview/quadlets/preview-memos.container"),
        ),
        ("config/preview-inputs.json", PIN),
    ]
    .into_iter()
    .map(|(path, contents)| File {
        path: path.into(),
        contents: contents.into(),
    })
    .collect();
    Bundle { files }
}

fn saved() -> io::Result<Input> {
    let input: Input = serde_json::from_slice(&security::read_private(INPUT, 128 * 1024)?)
        .map_err(|_| invalid("entrada Preview inválida; no se sustituye"))?;
    if input.version != 1 || input.bundle.digest()? != fixed_bundle().digest()? {
        return Err(invalid(
            "Preview registrado usa otra carga; requiere migración explícita, no otro LXC",
        ));
    }
    input.bundle.validate()?;
    Ok(input)
}

pub(super) fn validate_owner(sid: &str) -> io::Result<()> {
    if saved()?.owner.sid != sid {
        return Err(invalid("entrada Preview ajena"));
    }
    Ok(())
}

pub(super) fn bundle() -> io::Result<Bundle> {
    security::require_system()?;
    let owner = Ownership::read()?;
    match saved() {
        Ok(input) => {
            if input.owner.sid != owner.sid || input.owner.distribution_id != owner.distribution_id
            {
                return Err(invalid("Preview pertenece a otra WSL; no se adopta"));
            }
            return Ok(input.bundle);
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let input = Input {
        version: 1,
        owner,
        bundle: fixed_bundle(),
    };
    input.bundle.validate()?;
    let _directory = security::private_directory()?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(security::state_dir()?.join(INPUT))?;
    file.write_all(&serde_json::to_vec(&input).map_err(io::Error::other)?)?;
    file.sync_all()?;
    Ok(input.bundle)
}

fn pin_hash() -> io::Result<String> {
    let pin: serde_json::Value = serde_json::from_str(PIN).map_err(io::Error::other)?;
    let hash = pin["bundle_sha256"]
        .as_str()
        .ok_or_else(|| invalid("pin Preview inválido"))?;
    if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(invalid("hash Preview inválido"));
    }
    Ok(hash.into())
}

pub(super) fn install(identity: &Identity, id: &str, payload: &Path) -> io::Result<()> {
    let path = payload.join("preview/bundle.tar.gz");
    let mut file = fs::File::open(&path)?;
    let mut hash = Sha256::new();
    let mut bytes = [0u8; 65536];
    loop {
        let n = file.read(&mut bytes)?;
        if n == 0 {
            break;
        }
        hash.update(&bytes[..n]);
    }
    if format!("{:x}", hash.finalize()) != pin_hash()? {
        return Err(invalid("carga Preview difiere del pin aprobado"));
    }
    command(
        identity,
        &[
            "pct",
            "exec",
            id,
            "--",
            "/usr/bin/install",
            "-d",
            "-m",
            "0700",
            "/var/lib/gnx-preview-input",
        ],
        None,
        15,
    )?;
    let file = fs::File::open(path)?;
    let copied = identity.run_pipe(
        &[
            "--distribution",
            DISTRO,
            "--exec",
            "/usr/bin/podman",
            "exec",
            "-i",
            "gnx-core-compute",
            "pct",
            "exec",
            id,
            "--",
            "/usr/bin/dd",
            "of=/var/lib/gnx-preview-input/bundle.tar.gz",
            "status=none",
        ],
        &file,
        Duration::from_secs(300),
    )?;
    if copied.code != 0 {
        return Err(invalid(
            "transferencia Preview no confirmada; conservar recibo",
        ));
    }
    command(
        identity,
        &[
            "pct",
            "exec",
            id,
            "--",
            "/usr/bin/bash",
            "-s",
            "--",
            "install",
            &pin_hash()?,
        ],
        Some(include_bytes!("../../../../scripts/preview-guest.run")),
        600,
    )?;
    Ok(())
}

pub(super) fn finish(identity: &Identity, id: &str, digest: &str) -> io::Result<()> {
    command(
        identity,
        &[
            "pct",
            "exec",
            id,
            "--",
            "/usr/bin/bash",
            "-s",
            "--",
            "check",
            &pin_hash()?,
        ],
        Some(include_bytes!("../../../../scripts/preview-guest.run")),
        120,
    )?;
    let root = identity.run(
        &[
            "--distribution",
            DISTRO,
            "--exec",
            "/usr/bin/cat",
            "/var/lib/gnx-core/tls/root.crt",
        ],
        Duration::from_secs(15),
    )?;
    let trusted = security::read_private("root.crt", 16384)?;
    if root.code != 0
        || root.text().trim()
            != std::str::from_utf8(&trusted)
                .map_err(|_| invalid("CA pública inválida"))?
                .trim()
    {
        return Err(invalid(
            "CA persistente de WSL no coincide con la confianza Windows; no se publica",
        ));
    }
    let input = serde_json::to_vec(&serde_json::json!({"vmid": id.parse::<u32>().map_err(io::Error::other)?, "digest": digest})).map_err(io::Error::other)?;
    let result = identity.run_payload(
        &[
            "--distribution",
            DISTRO,
            "--exec",
            "/usr/bin/bash",
            "/etc/gnx-core/preview-register.run",
        ],
        &input,
        Duration::from_secs(120),
    )?;
    if result.code != 0 {
        return Err(invalid(
            "publicación Preview no confirmada; preservar guest y recibos",
        ));
    }
    Ok(())
}
