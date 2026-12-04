use super::{
    installer_package, maintenance,
    recreation::{self, Inventory},
    release_source::{self, wide},
    security,
};
use crate::protocol::{NodeState, Operation, SERVICE, invalid};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, IsTerminal, Read},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use windows_service::{
    define_windows_service,
    service::{
        ServiceAccess, ServiceControl, ServiceControlAccept, ServiceErrorControl, ServiceExitCode,
        ServiceInfo, ServiceStartType, ServiceState, ServiceStatus, ServiceType,
    },
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher,
    service_manager::{ServiceManager, ServiceManagerAccess},
};
use windows_sys::Win32::{
    Foundation::{FILETIME, LocalFree, WAIT_OBJECT_0},
    System::Threading::{
        GetCurrentProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SYNCHRONIZE, WaitForSingleObject,
    },
    UI::Shell::CommandLineToArgvW,
};

const WORKER: &str = "GnXCoreUpdate";
const RECEIPT: &str = "product-update.json";
const HELPER: &str = "product-update.exe";
const MSI: &str = "product-update.msi";
const BUNDLE: &str = "product-update-bundle.exe";

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Asset {
    name: String,
    hash: String,
    size: u64,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Transaction {
    schema: u16,
    phase: String,
    target: String,
    force: bool,
    install: bool,
    bundle: bool,
    binary: PathBuf,
    parent: u32,
    parent_created: u64,
    assets: Vec<Asset>,
    inventory: Option<Inventory>,
    #[serde(default)]
    unresolved_recreation: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    resume: bool,
    message: String,
}
fn save(transaction: &Transaction) -> io::Result<()> {
    maintenance::write(
        RECEIPT,
        &serde_json::to_vec(transaction).map_err(io::Error::other)?,
    )
}
fn read() -> io::Result<Transaction> {
    let value: Transaction = serde_json::from_slice(&security::read_private(RECEIPT, 256 * 1024)?)
        .map_err(|_| invalid("transacción de producto inválida"))?;
    if value.schema != 1
        || value.parent == 0
        || value.parent_created == 0
        || value.assets.iter().any(|a| {
            ![HELPER, MSI, BUNDLE].contains(&a.name.as_str())
                || a.size == 0
                || a.hash.len() != 64
                || !a
                    .hash
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        })
        || value.assets.iter().filter(|a| a.name == HELPER).count() != 1
        || value.assets.iter().filter(|a| a.name == MSI).count() != usize::from(value.install)
        || value.assets.iter().filter(|a| a.name == BUNDLE).count() != usize::from(value.bundle)
        || (value.bundle && !value.install)
        || (value.resume
            && (value.force
                || value.install
                || value.bundle
                || !value.unresolved_recreation
                || value.inventory.is_none()))
    {
        return Err(invalid("transacción no reconocida"));
    }
    release_source::version(&value.target)?;
    Ok(value)
}
fn phase(transaction: &mut Transaction, value: &str, message: &str) -> io::Result<()> {
    transaction.phase = value.into();
    transaction.message = message.into();
    save(transaction)?;
    super::service::report_information(&format!(
        "Actualización {}: {value}; {message}",
        transaction.target
    ));
    Ok(())
}
pub(super) fn receipt() -> io::Result<Option<String>> {
    match read() {
        Ok(t) => Ok(Some(format!(
            "Transacción de producto {}: {}; {}{}",
            t.target,
            t.phase,
            t.message,
            if t.unresolved_recreation && t.phase != "complete" {
                "; recreación anterior pendiente: cancelar esta solicitud no libera otras mutaciones"
            } else {
                ""
            }
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub(super) fn permit(operation: Option<Operation>) -> io::Result<()> {
    if matches!(operation, Some(Operation::Status | Operation::UpdateCheck)) {
        return Ok(());
    }
    match read() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(t)
            if t.phase == "complete"
                || (t.phase == "components_pending"
                    && matches!(
                        operation,
                        None | Some(Operation::Start | Operation::Stop | Operation::UpdateApply)
                    ))
                || ((!t.resume || operation.is_none())
                    && ["starting_service", "applying_components"].contains(&t.phase.as_str()))
                || (!t.unresolved_recreation
                    && ["cancelled", "failed_before_native"].contains(&t.phase.as_str())) =>
        {
            Ok(())
        }
        _ => Err(invalid(
            "mantenimiento de producto pendiente; consultar update --check y SCM, no repetir mutaciones",
        )),
    }
}
struct RuntimeHold {
    cancel: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

pub(super) fn permit_retire(client_pid: u32) -> io::Result<()> {
    if permit(Some(Operation::Retire)).is_ok() {
        return Ok(());
    }
    let previous = read()?;
    if !previous.force
        || previous.install
        || !["interrupted", "cancelled", "failed_before_native"].contains(&previous.phase.as_str())
    {
        return Err(invalid(
            "transacción desconocida/activa; no se retira el producto",
        ));
    }
    worker_absent()?;
    // The native installer client is distinct from this SCM process. Exclude
    // only its observed SYSTEM PID; reject any remaining bootstrap/worker child.
    security::require_idle_maintenance(
        &service_binary()?,
        &super::bootstrap::private_root()?.join(HELPER),
        Some(client_pid),
    )
}

pub(super) fn retirement_owner() -> io::Result<Option<super::identity::Ownership>> {
    let previous = match read() {
        Ok(value) => value,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !previous.force
        || previous.install
        || !(previous.phase == "interrupted"
            || (previous.unresolved_recreation
                && ["cancelled", "failed_before_native"].contains(&previous.phase.as_str())))
    {
        return Err(invalid(
            "retirada parcial sin transacción propia reconocida",
        ));
    }
    recreation::pending_target(
        previous
            .inventory
            .as_ref()
            .ok_or_else(|| invalid("falta inventario propio"))?,
    )
}
impl RuntimeHold {
    fn new() -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let thread = std::thread::spawn(move || {
            let _ = super::identity::Ownership::read()
                .and_then(|owner| super::identity::Identity::open(&owner))
                .and_then(|identity| identity.keep_alive(&stop));
        });
        Self {
            cancel,
            thread: Some(thread),
        }
    }
}
impl Drop for RuntimeHold {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
fn hash(file: &mut File) -> io::Result<(u64, String)> {
    let mut digest = Sha256::new();
    let mut length = 0;
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
        length += count as u64;
    }
    Ok((length, format!("{:x}", digest.finalize())))
}
fn verify(asset: &Asset) -> io::Result<()> {
    let (size, digest) = hash(&mut security::private_file(&asset.name)?)?;
    if size != asset.size || digest != asset.hash {
        return Err(invalid("archivo de transacción cambió; no se ejecuta"));
    }
    Ok(())
}
fn manager(access: ServiceManagerAccess) -> io::Result<ServiceManager> {
    ServiceManager::local_computer(None::<&str>, access).map_err(io::Error::other)
}
fn service_command(name: &str, argument: &str) -> io::Result<PathBuf> {
    let service = manager(ServiceManagerAccess::CONNECT)?
        .open_service(name, ServiceAccess::QUERY_CONFIG)
        .map_err(io::Error::other)?;
    let config = service.query_config().map_err(io::Error::other)?;
    if config.service_type != ServiceType::OWN_PROCESS
        || config.account_name.as_ref().is_some_and(|s| {
            !["localsystem", "nt authority\\system"]
                .contains(&s.to_string_lossy().to_ascii_lowercase().as_str())
        })
    {
        return Err(invalid(
            "identidad SCM no coincide con el servicio del producto",
        ));
    }
    let mut count = 0;
    let args = unsafe {
        CommandLineToArgvW(
            wide(&config.executable_path.to_string_lossy()).as_ptr(),
            &mut count,
        )
    };
    if args.is_null() {
        return Err(io::Error::last_os_error());
    }
    let result = (|| {
        if count != 2 {
            return Err(invalid("línea de servicio no reconocida"));
        }
        let strings: Vec<_> = unsafe { std::slice::from_raw_parts(args, count as usize) }
            .iter()
            .map(|&arg| {
                let mut length = 0;
                while unsafe { *arg.add(length) } != 0 {
                    length += 1;
                }
                String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(arg, length) })
            })
            .collect();
        if strings[1] != argument {
            return Err(invalid("entrada SCM no pertenece al servicio GnX"));
        }
        fs::canonicalize(&strings[0])
    })();
    unsafe {
        LocalFree(args.cast());
    }
    result
}
fn service_binary() -> io::Result<PathBuf> {
    service_command(SERVICE, "--service")
}
fn created(handle: windows_sys::Win32::Foundation::HANDLE) -> io::Result<u64> {
    let mut creation: FILETIME = unsafe { std::mem::zeroed() };
    let mut exit = creation;
    let mut kernel = creation;
    let mut user = creation;
    if unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime))
}
fn worker_absent() -> io::Result<()> {
    match manager(ServiceManagerAccess::CONNECT)?.open_service(WORKER, ServiceAccess::QUERY_STATUS)
    {
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1060) => Ok(()),
        _ => Err(invalid(
            "worker previo existente o no observable; comprobar SCM antes de repetir",
        )),
    }
}
fn clean_previous(
    force: bool,
    binary: &Path,
    resume: bool,
) -> io::Result<(Option<Inventory>, bool)> {
    worker_absent()?;
    match read() {
        Err(e) if e.kind() == io::ErrorKind::NotFound && !resume => Ok((None, false)),
        Err(e) => Err(e),
        Ok(previous) => {
            if resume {
                if (!previous.force && !previous.resume)
                    || (!previous.resume
                        && previous.phase != "interrupted"
                        && !previous.unresolved_recreation)
                    || previous.install
                    || previous.bundle
                    || !["interrupted", "cancelled", "failed_before_native"]
                        .contains(&previous.phase.as_str())
                    || previous.inventory.is_none()
                    || service_binary()? != previous.binary
                {
                    return Err(invalid(
                        "sin recreación interrumpida propia y sin instalador pendiente no se continúa la preparación",
                    ));
                }
                let main = manager(ServiceManagerAccess::CONNECT)?
                    .open_service(SERVICE, ServiceAccess::QUERY_STATUS)
                    .map_err(io::Error::other)?;
                security::require_idle_maintenance(
                    binary,
                    &super::bootstrap::private_root()?.join(HELPER),
                    main.query_status().map_err(io::Error::other)?.process_id,
                )?;
            }
            let unresolved = previous.phase == "interrupted"
                || (previous.unresolved_recreation && previous.phase != "complete");
            let new_destructive_request = force
                && previous.force
                && !previous.install
                && unresolved
                && ["interrupted", "cancelled", "failed_before_native"]
                    .contains(&previous.phase.as_str());
            if (unresolved
                || !["complete", "cancelled", "failed_before_native"]
                    .contains(&previous.phase.as_str()))
                && !new_destructive_request
                && !resume
            {
                return Err(invalid(
                    "transacción previa pendiente, desconocida o con reinicio requerido; no se repite automáticamente",
                ));
            }
            if new_destructive_request {
                let expected = previous
                    .inventory
                    .as_ref()
                    .ok_or_else(|| invalid("falta identidad de la retirada anterior"))?;
                if super::bootstrap::owned_account_sid()? != expected.sid {
                    return Err(invalid(
                        "la instancia anterior cambió; no se adopta otra para borrar",
                    ));
                }
                match super::identity::Ownership::read() {
                    Ok(owner) if owner.sid == expected.sid => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {} // Worker must prove removal before offering bootstrap only.
                    _ => return Err(invalid("propiedad del nodo divergente; no se continúa")),
                }
                let service = manager(ServiceManagerAccess::CONNECT)?
                    .open_service(SERVICE, ServiceAccess::QUERY_STATUS)
                    .map_err(io::Error::other)?;
                security::require_idle_maintenance(
                    binary,
                    &super::bootstrap::private_root()?.join(HELPER),
                    service.query_status().map_err(io::Error::other)?.process_id,
                )?;
                println!(
                    "La operación anterior no se completó. Se comprobará si el nodo sigue presente o si solo falta prepararlo; requiere otra confirmación, sin reintento automático."
                );
            }
            for asset in &previous.assets {
                verify(asset)?;
            }
            let root = super::bootstrap::private_root()?;
            for asset in &previous.assets {
                fs::remove_file(root.join(&asset.name))?;
            }
            // Keep the prior barrier on disk throughout staging. The atomic save
            // of the replacement carries it through cancellation/early failure.
            let mut inventory = previous.inventory;
            if resume && !previous.resume {
                // The first continuation must prove the OLD GUID is absent.
                // Only a ready continuation binds partial=true to its new GUID.
                if let Some(inventory) = &mut inventory {
                    inventory.partial = false;
                }
            }
            Ok((inventory, unresolved || resume))
        }
    }
}
fn stage_download(name: &str, asset: &release_source::Asset, expected: &str) -> io::Result<Asset> {
    let path = super::bootstrap::private_root()?.join(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&path)?;
    let result = (|| {
        let (size, digest) =
            release_source::transfer(&asset.browser_download_url, &mut file, asset.size)?;
        file.sync_all()?;
        if size != asset.size || digest != expected {
            return Err(invalid("hash/tamaño de instalador no coincide"));
        }
        Ok(Asset {
            name: name.into(),
            size,
            hash: digest,
        })
    })();
    drop(file);
    if result.is_err() {
        fs::remove_file(path)?;
    }
    result
}
pub fn apply(force: bool, discover: bool) -> io::Result<bool> {
    apply_inner(force, discover, false)
}

pub fn resume() -> io::Result<bool> {
    security::effective_admin()?;
    let previous = read()?;
    if !previous.force
        && !previous.resume
        && !previous.unresolved_recreation
        && previous.install
        && previous.inventory.is_some()
        && ["interrupted", "components_pending"].contains(&previous.phase.as_str())
        && (previous.phase == "components_pending"
            || previous.message
                == "producto instalado; componentes no confirmados, consultar recibos y eventos")
    {
        let _lease = maintenance::lease()?;
        worker_absent()?;
        let binary = service_binary()?;
        if fs::canonicalize(std::env::current_exe()?)? != binary
            || previous.binary != binary
            || installer_package::installed()? != env!("CARGO_PKG_VERSION")
            || release_source::version(&previous.target)?
                > release_source::version(env!("CARGO_PKG_VERSION"))?
        {
            return Err(invalid(
                "continuación exige CLI/MSI instalados coherentes, sin downgrade",
            ));
        }
        let main = manager(ServiceManagerAccess::CONNECT)?
            .open_service(SERVICE, ServiceAccess::QUERY_STATUS)
            .map_err(io::Error::other)?;
        security::require_idle_maintenance(
            &binary,
            &super::bootstrap::private_root()?.join(HELPER),
            main.query_status().map_err(io::Error::other)?.process_id,
        )?;
        for asset in &previous.assets {
            verify(asset)?;
        }
        crate::package::verify(
            &binary
                .parent()
                .ok_or_else(|| invalid("ruta instalada inválida"))?
                .join("payload"),
        )?;
        if security::read_private("prepared", 16)? != b"1" {
            return Err(invalid("nodo no preparado"));
        }
        let applied = security::read_private("applied-version", 64)?;
        if applied != previous.target.as_bytes() && applied != env!("CARGO_PKG_VERSION").as_bytes()
        {
            return Err(invalid("versión aplicada no coincide con la transacción"));
        }
        let owner = super::identity::Ownership::read()?;
        let inventory = previous
            .inventory
            .as_ref()
            .ok_or_else(|| invalid("falta inventario conservado"))?;
        if inventory.sid != owner.sid
            || inventory.distribution != owner.distribution_id
            || inventory.removed
            || inventory.partial
        {
            return Err(invalid("inventario e identidad del nodo difieren"));
        }
        if super::bootstrap::owned_account_sid()? != owner.sid {
            return Err(invalid("identidad divergente"));
        }
        super::security::enable_profile_privileges()?;
        let _identity = super::identity::Identity::open(&owner)?;
        let mut transaction = previous;
        phase(
            &mut transaction,
            "components_pending",
            "instalación verificada; arranque y aplicación explícita de componentes pendientes; datos conservados",
        )?;
        println!(
            "Instalación reconciliada sin reinstalar ni recrear WSL. Reinicia GnXCore para preparar el payload instalado, ejecuta gnx start y aplica explícitamente el catálogo instalado."
        );
        return Ok(true);
    }
    apply_inner(false, false, true)
}

pub(super) fn finish_components(state: NodeState) -> io::Result<()> {
    let mut transaction = match read() {
        Ok(value) => value,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if transaction.phase == "components_pending" && state == NodeState::Active {
        phase(
            &mut transaction,
            "complete",
            "instalación y componentes reconciliados explícitamente; datos conservados; salud se verifica por separado",
        )?;
    }
    Ok(())
}

fn apply_inner(force: bool, discover: bool, resume: bool) -> io::Result<bool> {
    security::effective_admin()?;
    let binary = service_binary()?;
    if fs::canonicalize(std::env::current_exe()?)? != binary
        || installer_package::installed()? != env!("CARGO_PKG_VERSION")
    {
        return Err(invalid(
            "ejecuta la CLI instalada que coincide con su MSI; un CLI técnico no es portable",
        ));
    }
    let mut transaction = Transaction {
        schema: 1,
        phase: "staging".into(),
        target: env!("CARGO_PKG_VERSION").into(),
        force,
        install: false,
        bundle: false,
        binary,
        parent: std::process::id(),
        parent_created: created(unsafe { GetCurrentProcess() })?,
        assets: Vec::new(),
        inventory: None,
        unresolved_recreation: false,
        resume,
        message: String::new(),
    };
    // Discovery and integrity failures occur before touching SCM or the node.
    let source = if discover {
        let (repository, msi) = release_source::source()?;
        let release = release_source::latest(&repository)?;
        let hashes = release.hashes(&repository, &msi)?;
        if release.number()? < release_source::version(env!("CARGO_PKG_VERSION"))? {
            return Err(invalid("release anterior a la CLI; downgrade rechazado"));
        }
        transaction.install =
            release.number()? > release_source::version(env!("CARGO_PKG_VERSION"))?;
        transaction.target = release.tag_name.trim_start_matches('v').into();
        Some((repository, msi, release, hashes))
    } else {
        None
    };
    if !transaction.install && !force && !resume {
        let result = super::update(
            Operation::UpdateApply,
            Some(crate::updates::Catalog::builtin()?),
        )?;
        println!("{}", result.message);
        return Ok(result.ok);
    }
    if (force || resume) && !io::stdin().is_terminal() {
        return Err(invalid(
            "la recreación o continuación requiere consola interactiva e inventario confirmado; sin confirmación implícita",
        ));
    }
    let lease = maintenance::lease()?;
    (transaction.inventory, transaction.unresolved_recreation) =
        clean_previous(force, &transaction.binary, resume)?;
    for name in [HELPER, MSI, BUNDLE] {
        match fs::symlink_metadata(super::bootstrap::private_root()?.join(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            _ => {
                return Err(invalid(
                    "archivo reservado existente sin retirada verificada; no se adopta ni sobrescribe",
                ));
            }
        }
    }
    if let Some((repository, msi, release, hashes)) = source.filter(|_| transaction.install) {
        println!("Descargando y verificando MSI de {}...", release.tag_name);
        transaction.assets.push(stage_download(
            MSI,
            release.asset(&msi, &repository)?,
            &hashes[&msi],
        )?);
        installer_package::inspect(
            &super::bootstrap::private_root()?.join(MSI),
            &transaction.target,
        )?;
        transaction.bundle = installer_package::uses_bundle()?;
        if transaction.bundle {
            transaction.assets.push(stage_download(
                BUNDLE,
                release.asset("GnxCoreSetup.exe", &repository)?,
                &hashes["GnxCoreSetup.exe"],
            )?);
        }
    }
    let root = super::bootstrap::private_root()?;
    let mut input = File::open(&transaction.binary)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(root.join(HELPER))?;
    io::copy(&mut input, &mut output)?;
    output.sync_all()?;
    drop(output);
    let (size, digest) = hash(&mut security::private_file(HELPER)?)?;
    transaction.assets.push(Asset {
        name: HELPER.into(),
        size,
        hash: digest,
    });
    save(&transaction)?;
    let service = manager(ServiceManagerAccess::CREATE_SERVICE)?
        .create_service(
            &ServiceInfo {
                name: WORKER.into(),
                display_name: "GnX explicit product update".into(),
                service_type: ServiceType::OWN_PROCESS,
                start_type: ServiceStartType::OnDemand,
                error_control: ServiceErrorControl::Normal,
                executable_path: root.join(HELPER),
                launch_arguments: vec!["--product-update-worker".into()],
                dependencies: vec![],
                account_name: None,
                account_password: None,
            },
            ServiceAccess::START | ServiceAccess::QUERY_STATUS,
        )
        .map_err(io::Error::other)?;
    drop(lease);
    service.start::<&str>(&[]).map_err(io::Error::other)?;
    let started = Instant::now();
    loop {
        let observed = read()?;
        match observed.phase.as_str() {
            "ready" => {
                transaction = observed;
                break;
            }
            "failed_before_native" | "interrupted" => {
                return Err(io::Error::other(observed.message));
            }
            _ => {}
        }
        if started.elapsed() > Duration::from_secs(180) {
            return Err(io::Error::other(
                "inventario no confirmado; worker no autorizado a instalar; comprobar transacción",
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if force || resume {
        let inventory = transaction
            .inventory
            .as_ref()
            .ok_or_else(|| invalid("falta inventario"))?;
        let confirmed = if resume {
            recreation::confirm_preparation(inventory)?
        } else {
            recreation::confirm(inventory)?
        };
        if !confirmed {
            let message = if transaction.unresolved_recreation {
                "nueva solicitud cancelada; la recreación anterior sigue sin resolver y bloquea otras mutaciones"
            } else {
                "no se autorizó ninguna instalación ni recreación"
            };
            phase(&mut transaction, "cancelled", message)?;
            return Ok(false);
        }
    }
    phase(
        &mut transaction,
        "authorized",
        "esperando salida de la CLI iniciadora; sin reinicio de Windows",
    )?;
    println!(
        "Transacción {} entregada al worker SCM. Esta CLI debe salir antes de sustituir archivos. Consulta gnx update --check y el Visor de eventos; este mensaje no confirma instalación ni recreación.",
        transaction.target
    );
    Ok(true)
}

define_windows_service!(ffi_worker, worker_main);
pub fn dispatch() -> io::Result<()> {
    service_dispatcher::start(WORKER, ffi_worker).map_err(io::Error::other)
}
fn worker_main(_: Vec<OsString>) {
    let Ok(handle) = service_control_handler::register(WORKER, |control| match control {
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    }) else {
        return;
    };
    let status = |state, code| ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: ServiceControlAccept::empty(),
        exit_code: ServiceExitCode::Win32(code),
        checkpoint: 0,
        wait_hint: Duration::ZERO,
        process_id: None,
    };
    if handle
        .set_service_status(status(ServiceState::Running, 0))
        .is_err()
    {
        return;
    }
    let result = worker();
    if let Err(error) = &result {
        super::service::report_error(error);
    }
    // Only the service started from this protected transaction deletes itself.
    if service_command(WORKER, "--product-update-worker").is_ok_and(|path| {
        std::env::current_exe()
            .and_then(fs::canonicalize)
            .is_ok_and(|current| current == path)
    }) {
        if let Ok(manager) = manager(ServiceManagerAccess::CONNECT) {
            if let Ok(service) = manager.open_service(WORKER, ServiceAccess::DELETE) {
                let _ = service.delete();
            }
        }
    }
    let _ = handle.set_service_status(status(
        ServiceState::Stopped,
        if result.is_ok() { 0 } else { 1 },
    ));
}
fn stop_main() -> io::Result<()> {
    let service = manager(ServiceManagerAccess::CONNECT)?
        .open_service(SERVICE, ServiceAccess::STOP | ServiceAccess::QUERY_STATUS)
        .map_err(io::Error::other)?;
    match service
        .query_status()
        .map_err(io::Error::other)?
        .current_state
    {
        ServiceState::Stopped | ServiceState::StopPending => {}
        ServiceState::Running => {
            service.stop().map_err(io::Error::other)?;
        }
        _ => return Err(invalid("estado SCM no admite parada confirmada")),
    }
    let start = Instant::now();
    while service
        .query_status()
        .map_err(io::Error::other)?
        .current_state
        != ServiceState::Stopped
    {
        if start.elapsed() > Duration::from_secs(240) {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "parada SCM desconocida; no se sustituye el producto",
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}
fn native(program: &Path, args: &[&str], seconds: u64) -> io::Result<u32> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return status
                .code()
                .map(|v| v as u32)
                .ok_or_else(|| io::Error::other("resultado nativo sin código"));
        }
        if start.elapsed() > Duration::from_secs(seconds) {
            // In particular, never kill or retry an MSI whose outcome is unknown.
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "operación nativa sigue sin resultado confirmado; no se repite ni se reinicia Windows",
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
fn worker() -> io::Result<()> {
    security::require_system()?;
    security::enable_identity_privileges()?;
    let mut transaction = read()?;
    let result = (|| {
        if transaction.phase != "staging" {
            return Err(invalid("worker no admite reintentar una fase existente"));
        }
        if fs::canonicalize(std::env::current_exe()?)?
            != fs::canonicalize(super::bootstrap::private_root()?.join(HELPER))?
        {
            return Err(invalid("ruta del worker no coincide"));
        }
        for asset in &transaction.assets {
            verify(asset)?;
        }
        let _guards: Vec<_> = transaction
            .assets
            .iter()
            .map(|a| security::private_file(&a.name))
            .collect::<io::Result<_>>()?;
        if service_binary()? != transaction.binary {
            return Err(invalid("servicio cambió antes de iniciar"));
        }
        let parent = security::Handle(unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                transaction.parent,
            )
        });
        if parent.0.is_null() || created(parent.0)? != transaction.parent_created {
            return Err(invalid("proceso iniciador no confirmado"));
        }
        let lease = maintenance::lease()?;
        let inventory = if transaction.resume {
            recreation::preparation_inventory(
                transaction
                    .inventory
                    .as_ref()
                    .ok_or_else(|| invalid("falta identidad de preparación pendiente"))?,
            )?
        } else if transaction.force {
            recreation::force_inventory(
                transaction.inventory.as_ref(),
                transaction.unresolved_recreation,
            )?
        } else {
            recreation::inventory()?
        };
        if !transaction.force
            && !transaction.resume
            && inventory.guests.iter().any(|g| g.status != "stopped")
        {
            return Err(invalid(
                "hay guests activos; detenerlos explícitamente en PVE antes de actualizar sin fuerza",
            ));
        }
        transaction.inventory = Some(inventory);
        phase(
            &mut transaction,
            "ready",
            "inventario observado; esperando autorización del iniciador",
        )?;
        let start = Instant::now();
        loop {
            let next = read()?;
            if next.parent != transaction.parent
                || next.parent_created != transaction.parent_created
                || next.target != transaction.target
                || next.inventory != transaction.inventory
                || next.force != transaction.force
                || next.install != transaction.install
                || next.bundle != transaction.bundle
                || next.binary != transaction.binary
                || next.assets != transaction.assets
                || next.unresolved_recreation != transaction.unresolved_recreation
                || next.resume != transaction.resume
            {
                return Err(invalid("handoff de transacción divergente"));
            }
            match next.phase.as_str() {
                "authorized" => {
                    transaction = next;
                    break;
                }
                "cancelled" => return Ok(()),
                "ready" => {}
                _ => return Err(invalid("fase de handoff no reconocida")),
            }
            if start.elapsed() > Duration::from_secs(300) {
                return Err(invalid(
                    "autorización agotó su plazo; no se instala ni recrea",
                ));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        if unsafe { WaitForSingleObject(parent.0, 30000) } != WAIT_OBJECT_0 {
            return Err(invalid("la CLI iniciadora no salió; no se reemplaza"));
        }
        if transaction.resume {
            recreation::verify_preparation(
                transaction
                    .inventory
                    .as_ref()
                    .ok_or_else(|| invalid("falta nodo parcial confirmado"))?,
            )?;
        } else if transaction.force {
            recreation::verify_target(
                transaction
                    .inventory
                    .as_ref()
                    .ok_or_else(|| invalid("falta destino confirmado"))?,
            )?;
        } else if let Some(field) = recreation::inventory()?.difference(
            transaction
                .inventory
                .as_ref()
                .ok_or_else(|| invalid("falta inventario confirmado"))?,
        ) {
            return Err(invalid(&format!(
                "inventario cambió después de confirmar: {field}"
            )));
        }
        if service_binary()? != transaction.binary {
            return Err(invalid("servicio divergente"));
        }
        if installer_package::installed()? != env!("CARGO_PKG_VERSION") {
            return Err(invalid(
                "la instalación cambió durante el handoff; no se mantiene una versión ajena",
            ));
        }
        for asset in &transaction.assets {
            verify(asset)?;
        }
        // Only conservative updates need a live runtime across SCM maintenance.
        // Force must not start a cold WSL merely to keep the old node alive.
        let mut runtime_hold = (!transaction.force && !transaction.resume).then(RuntimeHold::new);
        phase(
            &mut transaction,
            "stopping_service",
            "handoff confirmado; iniciando mantenimiento SCM",
        )?;
        stop_main()?;
        let root = super::bootstrap::private_root()?;
        if transaction.install {
            installer_package::inspect(&root.join(MSI), &transaction.target)?;
            phase(
                &mut transaction,
                "installing",
                "instalador nativo iniciado; resultado aún desconocido",
            )?;
            let code = if transaction.bundle {
                native(&root.join(BUNDLE), &["/quiet", "/norestart"], 3600)?
            } else {
                let system = PathBuf::from(
                    std::env::var_os("SystemRoot").ok_or_else(|| invalid("SystemRoot ausente"))?,
                )
                .join("System32/msiexec.exe");
                native(
                    &system,
                    &[
                        "/i",
                        &root.join(MSI).to_string_lossy(),
                        "/qn",
                        "/norestart",
                        "REBOOT=ReallySuppress",
                    ],
                    3600,
                )?
            };
            if code == 3010 || code == 1641 {
                phase(
                    &mut transaction,
                    "reboot_required",
                    "instalador requiere reinicio; no se reinicia ni se continúa con recreación/componentes",
                )?;
                return Ok(());
            }
            if code != 0 {
                return Err(io::Error::other(format!(
                    "instalador devolvió {code}; inspeccionar estado nativo, no repetir"
                )));
            }
            if installer_package::installed()? != transaction.target {
                return Err(invalid("versión MSI instalada no coincide"));
            }
            stop_main()?; // MSI may have started its service while the lease blocked recovery.
        }
        let binary = service_binary()?;
        if binary != transaction.binary {
            return Err(invalid(
                "MSI cambió la ubicación del servicio inesperadamente",
            ));
        }
        if native(
            &binary,
            &[
                "--verify-package",
                &binary
                    .parent()
                    .ok_or_else(|| invalid("ruta instalada inválida"))?
                    .join("payload")
                    .to_string_lossy(),
            ],
            300,
        )? != 0
        {
            return Err(invalid("payload instalado no verificado"));
        }
        let manifest_path = binary
            .parent()
            .ok_or_else(|| invalid("ruta instalada inválida"))?
            .join("payload/manifest.json");
        let manifest_file = File::open(manifest_path)?;
        if manifest_file.metadata()?.len() > 1024 * 1024 {
            return Err(invalid("manifiesto instalado fuera de límite"));
        }
        let manifest: serde_json::Value = serde_json::from_reader(manifest_file)
            .map_err(|_| invalid("manifiesto instalado inválido"))?;
        if manifest["product_version"].as_str() != Some(transaction.target.as_str()) {
            return Err(invalid("payload instalado no corresponde a la release"));
        }
        if transaction.resume {
            recreation::verify_preparation(
                transaction
                    .inventory
                    .as_ref()
                    .ok_or_else(|| invalid("falta nodo parcial confirmado"))?,
            )?;
            phase(
                &mut transaction,
                "preparing",
                "continuación del nodo parcial confirmado; sin unregister ni reinstalación Windows",
            )?;
            let code = native(&binary, &["--product-resume"], 2100)?;
            if code != 0 {
                return Err(invalid(&format!(
                    "preparación devolvió {code}; consultar eventos antes de solicitar otra continuación"
                )));
            }
        } else if transaction.force {
            // The package has not bootstrapped while our lease was held. Recheck
            // the owned target before invoking recreation in the installed binary.
            recreation::verify_target(
                transaction
                    .inventory
                    .as_ref()
                    .ok_or_else(|| invalid("falta destino confirmado"))?,
            )?;
            let message = if transaction
                .inventory
                .as_ref()
                .is_some_and(|inventory| inventory.removed)
            {
                "continuación de bootstrap; WSL anterior ausente, sin repetir unregister"
            } else {
                "retirada exclusiva de la WSL verificada y su estado; sin rollback de datos"
            };
            phase(&mut transaction, "recreating", message)?;
            // Import (600s), payload/install (1200s), configuration and validation.
            let code = native(&binary, &["--product-recreate"], 2100)?;
            if code != 0 {
                return Err(invalid(&format!(
                    "recreación devolvió {code}; consultar el error específico en eventos, no repetir a ciegas"
                )));
            }
        }
        phase(
            &mut transaction,
            "starting_service",
            "instalador terminado; preparando recuperación del servicio",
        )?;
        drop(lease);
        let service = manager(ServiceManagerAccess::CONNECT)?
            .open_service(SERVICE, ServiceAccess::START | ServiceAccess::QUERY_STATUS)
            .map_err(io::Error::other)?;
        service.start::<&str>(&[]).map_err(io::Error::other)?;
        let start = Instant::now();
        loop {
            if service
                .query_status()
                .map_err(io::Error::other)?
                .current_state
                == ServiceState::Running
                && security::read_private("applied-version", 64)
                    .is_ok_and(|v| v == transaction.target.as_bytes())
            {
                break;
            }
            if start.elapsed() > Duration::from_secs(900) {
                return Err(invalid(
                    "preparación del servicio no confirmada; consultar eventos",
                ));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        // SCM Running/applied-version can precede recovery releasing its semaphore.
        let ready = Instant::now();
        loop {
            let observed = super::client(Operation::Status)?;
            if !matches!(observed.state, NodeState::Busy | NodeState::Starting) {
                if !observed.ok || !matches!(observed.state, NodeState::Active | NodeState::Stopped)
                {
                    return Err(invalid(
                        "recuperación del servicio no confirmada por el pipe",
                    ));
                }
                break;
            }
            if ready.elapsed() > Duration::from_secs(900) {
                return Err(invalid("servicio ocupado tras recuperación"));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        drop(runtime_hold.take());
        let running_intent = security::read_private("intent", 16)? == b"running";
        if !transaction.force && !transaction.resume && running_intent {
            phase(
                &mut transaction,
                "applying_components",
                "aplicando catálogo incorporado en el payload instalado",
            )?;
            let catalog = binary
                .parent()
                .ok_or_else(|| invalid("ruta de payload ausente"))?
                .join("payload/config/update-catalog.json");
            if native(
                &binary,
                &["update", "--apply", &catalog.to_string_lossy()],
                3600,
            )? != 0
            {
                return Err(invalid(
                    "producto instalado; componentes no confirmados, consultar recibos y eventos",
                ));
            }
        }
        let message = if transaction.resume {
            "preparación del nodo propio completada; sin restaurar datos del nodo retirado; salud/login no aceptados"
        } else if transaction.force {
            "nodo recreado vacío; usa gnx start antes de configurar password y enroll; login y salud no aceptados"
        } else {
            "instalación y aplicación nativas terminadas; salud/login y rollback de migraciones no acreditados"
        };
        phase(&mut transaction, "complete", message)
    })();
    if let Err(error) = &result {
        let before =
            ["staging", "ready", "authorized", "cancelled"].contains(&transaction.phase.as_str());
        let _ = phase(
            &mut transaction,
            if before {
                "failed_before_native"
            } else {
                "interrupted"
            },
            &error.to_string(),
        );
    }
    result
}
pub fn recreate_installed() -> io::Result<()> {
    security::require_system()?;
    security::enable_identity_privileges()?;
    let transaction = read()?;
    if !transaction.force
        || transaction.resume
        || transaction.phase != "recreating"
        || service_binary()? != fs::canonicalize(std::env::current_exe()?)?
    {
        return Err(invalid("recreación interna no autorizada por transacción"));
    }
    let service = manager(ServiceManagerAccess::CONNECT)?
        .open_service(SERVICE, ServiceAccess::QUERY_STATUS)
        .map_err(io::Error::other)?;
    if service
        .query_status()
        .map_err(io::Error::other)?
        .current_state
        != ServiceState::Stopped
    {
        return Err(invalid("servicio principal no está detenido"));
    }
    recreation::execute(
        transaction
            .inventory
            .as_ref()
            .ok_or_else(|| invalid("falta inventario confirmado"))?,
    )
}

pub fn resume_installed() -> io::Result<()> {
    security::require_system()?;
    security::enable_identity_privileges()?;
    let transaction = read()?;
    if !transaction.resume
        || transaction.phase != "preparing"
        || transaction.target != env!("CARGO_PKG_VERSION")
        || installer_package::installed()? != transaction.target
        || service_binary()? != fs::canonicalize(std::env::current_exe()?)?
    {
        return Err(invalid(
            "continuación interna no autorizada por transacción",
        ));
    }
    let service = manager(ServiceManagerAccess::CONNECT)?
        .open_service(SERVICE, ServiceAccess::QUERY_STATUS)
        .map_err(io::Error::other)?;
    if service
        .query_status()
        .map_err(io::Error::other)?
        .current_state
        != ServiceState::Stopped
    {
        return Err(invalid("servicio principal no está detenido"));
    }
    let expected = transaction
        .inventory
        .as_ref()
        .ok_or_else(|| invalid("falta nodo parcial confirmado"))?;
    recreation::verify_preparation(expected)?;
    let owner = super::identity::Ownership::record()?;
    super::bootstrap::resume(&owner)?;
    let prepared = super::identity::Ownership::read()?;
    if prepared.sid != expected.sid || prepared.distribution_id != expected.distribution {
        return Err(invalid("identidad cambió durante la preparación"));
    }
    Ok(())
}
