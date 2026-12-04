# Arquitectura de GnX Core

Descripción de los mecanismos implementados. El alcance y las capacidades
pendientes se definen en [scope.md](scope.md).

## Componentes e identidades

```text
Windows: CLI elevada ── pipe local ── servicio GnXCore (LocalSystem)
                                           │ token y perfil dedicados
                                           ▼
                              cuenta Windows gnxcoresvc
                                           │
                                     WSL gnx-core
                                           │
                                  systemd / Quadlets
                           ┌─────────┬───────┬─────────┐
                        Tailscale  Pi-hole  Caddy  Proxmox VE
                                            │       ▲
                          app.gnx ◄──────────┤       │ TLS
                      compute.gnx ◄──────────┴───────┘
```

| Recurso | Identificador |
| --- | --- |
| Ejecutable | `%ProgramFiles%\GnX Core\gnx.exe` |
| Servicio SCM | `GnXCore` |
| Pipe | `\\.\pipe\GnX.Core.v1` |
| Cuenta dedicada | `gnxcoresvc` |
| Distribución WSL2 | `gnx-core` |
| Estado Windows | `%ProgramData%\GnX Core` |
| Estado Linux | `/var/lib/gnx-core` |
| Target | `gnx-core.target` |

La cuenta dedicada no es administradora ni una cuenta humana: tiene derecho de
logon de servicio, denegación de inicio interactivo local/RDP y está oculta del
selector de usuarios. La ocultación no sustituye permisos. La identidad se
comprueba por SID y registro WSL, no por el nombre de la cuenta/distribución.

El servicio es LocalSystem para las operaciones Windows; sus procesos WSL se
ejecutan con token y perfil de la cuenta dedicada. Cambiar el UID Linux no cambia
al propietario Windows. No se promete aislamiento frente al administrador del host.

## Control y secretos

`apps/gnx` contiene un ejecutable Rust para CLI y servicio. La CLI verifica el
servidor del pipe; el servicio autoriza al cliente. El protocolo limita tamaños,
versiones, operaciones y tiempos. El pipe es local y administrativo, incluso para
`status`. No hay control privilegiado desde HTTP ni shell de usuario.

`enroll` y `password` leen sin eco. Los secretos llegan por el pipe y stdin
heredado a operaciones Linux fijas. La contraseña aleatoria de la cuenta Windows
se protege con DPAPI y ACL. La credencial Proxmox se conserva en un archivo Linux
protegido que consume su contenedor; administradores/root pueden acceder al
entorno del runtime. No se afirma que el secreto nunca exista en variables de entorno.

La imagen compute fijada admite `PASSWORD` y `PASSWORD_HASH`. Su entrypoint
prioriza un `PASSWORD_HASH` no vacío y establece la contraseña de root en cada
arranque del contenedor; no limita esa operación al primer bootstrap.
El comando `password` transmite la entrada sin eco al servicio. La operación
compute de GnX genera un hash y conserva `PASSWORD_HASH` en el archivo Linux
protegido que consume el Quadlet; no ofrece una contraseña en claro recuperable
para el login web. La identidad Windows dedicada es distinta de la credencial PVE.
Recrear el contenedor compute conservando sus bind mounts tampoco equivale a
retirar sus datos o a preparar un nodo nuevo: esos recursos tienen lifecycle separado.

El estado persistente Tailscale es la identidad del peer. Conservarlo evita
reenrolar en cada inicio; no equivale a implementar una distribución de keys
para futuros LXC.

## Lifecycle y aplicación del paquete

- SCM recupera el servicio Windows; systemd/Quadlets recuperan contenedores.
  Proxmox conserva su gestión nativa de guests. Rust no duplica esos supervisores.
- `gnx-core.target` agrupa los cuatro servicios. Sus dependencias de disponibilidad
  local ordenan gateway/DNS, no la autenticación mesh ni el arranque de compute.
- Cada Quadlet declara su lifecycle y `PartOf=gnx-core.target`, que propaga stop.
- `start` y `stop` delegan en systemd. La intención persistida distingue una parada
  del usuario de una caída del servicio. Sin intención previa, la preparación
  deja el target detenido hasta `gnx start`. La recuperación respeta la intención
  existente al reiniciar, actualizar o reinstalar.
- `status` no inicia una WSL detenida. Target activo no equivale a HTTPS, mesh
  o compute sanos. Un resultado ocupado o timeout no acredita éxito.
- La preparación verifica el payload y aplica scripts/configuración al instalar
  o cambiar el paquete. `applied-version` evita repetirlo en cada recuperación.
  `start` y `status` no son instaladores ni mecanismos de actualización.

La base procede de Fedora bootc por digest en `config/bootc.json`, con las
adaptaciones de `config/wsl.conf` y `config/base-masks`. Se importa un filesystem
preparado; no se implementa `bootc switch` dentro de WSL. Las imágenes de los
cuatro servicios están fijadas en `config/images.json` y los Quadlets usan
`Pull=never`. Proxmox se configura sin exigir KVM; no se prometen VMs aceleradas.

## Red y HTTPS

En Windows, una línea hosts marcada y forwards propios de `127.0.0.1:443` y
`127.0.0.1:80` dirigen tráfico a WSL. `netsh portproxy` transporta TCP sin terminar
TLS. Se verifican recibos antes de modificar forwards y no se reescribe lo que
ya coincide. No se cambia el DNS global del host.

Caddy sirve `app.gnx` y actúa como proxy de `compute.gnx` hacia Proxmox `:8006`,
verificando nombre y CA del backend. La app es HTML estático con `status.txt`:
la última fase de configuración, no salud en vivo ni una API administrativa.
La escucha del gateway se limita a sus IP NAT y mesh, no a una publicación LAN.

El stack privado registrado añade `pocket.gnx`, `rustfs.gnx`, `s3.gnx` y
`netbird.gnx` al mismo gateway y certificado. Windows gestiona los diez nombres
locales; las rutas Caddy de aplicaciones se importan solo después de registrar
el stack. DNS PVE incluye sus nombres y una reserva DHCP para la MAC registrada.
Una ruta `/32` lleva el tráfico al guest, no sustituye el gateway general del nodo.

El gateway obtiene su IP NAT mediante `ExecStartPre`. El Quadlet mesh espera
interfaz/IP con `tailscale wait`, luego reconcilia DNS y bindings mediante el
script existente. `flock` serializa el acceso; solo se reemplaza configuración o
se solicita reinicio si cambia. La espera pertenece a mesh; no bloquea app/target.

El acceso remoto requiere Split DNS de `gnx` al Pi-hole del nodo, permisos de
DNS TCP/UDP 53, HTTPS TCP 443 y HTTP TCP 80 para descargar la CRL. La confianza en
la CA privada depende de cada cliente. Esas políticas externas no las configura
el instalador y no se deducen de una comprobación local.

## PKI interna

La CA y las claves son persistentes. La instalación incorpora el certificado
público exacto al almacén raíz Windows si falta; no exige una operación manual de
certificados al usuario del host. La app normal no muestra una acción de importación.
El certificado público permanece disponible en `/gnx-labs-root.crt` para
administración: nunca se distribuyen claves privadas ni se acepta una excepción TLS.
Otros dispositivos o almacenes independientes necesitan confianza administrada
por separado, verificando la huella por un canal confiable.

`scripts/tls.run` usa OpenSSL y un bloqueo compartido. El servicio/timer
`gnx-core-crl` renueva la CRL cada seis horas y al arrancar el gateway; su vigencia
es de 24 horas. La hoja servidor se renueva cuando quedan menos de 30 días,
conservando raíz y clave. La hoja revocada no se renueva como si fuera válida.
Los montajes de directorio permiten reemplazo atómico; los servicios nativos
aplican los certificados.

La CRL firmada se publica en `http://app.gnx/pki/root.crl`; es el único recurso
HTTP permitido, los demás responden 404. Su firma aporta autenticidad sin crear
un ciclo TLS para obtenerla. No se añade OCSP ni se desactiva revocación. Los
clientes pueden cachear la CRL y no todos los navegadores la consultan.

## MSI, actualización y retirada

WiX 5 produce el MSI y Burn el EXE que lo contiene. .NET es dependencia de build,
no un runtime del producto. La transacción MSI y la preparación Linux son fases
distintas: instalación finalizada no acredita servicios disponibles.

| Capa | Responsabilidad | Límite |
| --- | --- | --- |
| EXE Burn | Entrada interactiva recomendada, presentación y ejecución del MSI incorporado. Burn gestiona su propio registro de mantenimiento y caché. | No prepara WSL, no aplica configuración Linux y no incorpora un segundo instalador del nodo ni prerrequisitos adicionales. |
| MSI | Única transacción Windows: archivos, entrada propia en el `PATH` de máquina, registro del servicio y coordinación de su retirada. También permite instalación administrativa directa. | No sustituye al servicio como preparador/supervisor del runtime. |
| Servicio Rust | Verifica propiedad, prepara cuenta/WSL, aplica el payload y delega la operación en systemd. | No duplica Windows Installer ni el lifecycle de contenedores. |

El EXE contiene el mismo MSI distribuido por separado: son alternativas offline,
no componentes acumulativos. No se debe instalar una vía sobre la otra para
completar el producto. Para mantenimiento se utiliza la entrada de Windows de la
vía elegida; cuando instala Burn, el MSI encadenado se oculta de la lista de apps.
Cambiar entre vías y el ciclo completo de mantenimiento Burn no se presentan como
aceptados por haber verificado el empaquetado o el ciclo MSI directo.

La distribución para usuarios publica únicamente `GnxCoreSetup.exe`, `GnxCore.msi`
y `SHA256SUMS.txt`. CLI, digest base, manifiesto y changelog quedan en un artefacto
técnico separado de CI. El binario versionado del repositorio sigue siendo
obligatorio; su presencia no convierte la CLI en un instalador portable.

La retirada explícita (`REMOVE=ALL` sin `UPGRADINGPRODUCTCODE`) llama a una entrada
interna que usa el pipe/servicio existentes. Confirma la parada antes de retirar
hosts, forwards y certificado Windows propios; un fallo bloquea la desinstalación.
La acción de rollback intenta aplicar la intención previa mediante el mismo pipe;
su presencia no prueba recuperación completa. Después MSI retira el servicio.
La retirada requiere `GnXCore` en ejecución y sin otra operación en curso: no
inicia automáticamente el servicio Windows si está detenido. Los requisitos y
recursos conservados están en [Mantenimiento y desinstalación](docs/uninstall.md).

Cuenta, perfil, WSL, DPAPI, CA y datos permanecen tras la desinstalación normal para reinstalar. Las actualizaciones
no reemplazan una WSL existente con el rootfs de primera instalación. No existe
una función de purga genérica. El empaquetado local y CI, sus inputs y gates se describen
en [docs/packaging.md](docs/packaging.md).

El descubrimiento y la transacción de actualización se separan de la inspección
del instalador y de las políticas de conservación/recreación. El descubrimiento HTTPS
es público y no usa sesiones de desarrollo; la inspección MSI contrasta identidad
y versión nativas. Un worker SCM temporal LocalSystem usa una copia protegida del
ejecutable para esperar la salida de la CLI y ejecutar MSI/Burn fuera de `GnXCore`.
El recibo protegido registra las fases antes de las mutaciones; un lease de archivo
serializa pipe, recuperación y worker. La entrega al worker no significa éxito.
Reinicio requerido y resultado desconocido se conservan sin repetir instaladores.

La recreación exige inventario y confirmación interactiva, revalida SID, GUID WSL,
BasePath y recibos, retira publicación propia y usa únicamente
`wsl --unregister` bajo la identidad dedicada verificada. No elimina directorios
externos por nombre. Conserva el scaffold de cuenta Windows y la transacción;
prepara WSL vacía desde el payload instalado, sin CA/mesh/credencial PVE anteriores.
La operación vuelve a requerir `password` y `enroll`; no es una actualización
conservadora ni una prueba de aceptación de ese recorrido.
La retirada destructiva no llama a la retirada conservadora ni exige PVE disponible:
elimina la WSL registrada, comprueba la ausencia del GUID y VHD anteriores y prepara la base.
Una lista de guests no observable se distingue de una actual; el alcance aprobado
es todo el VHD. Se registran errores del subproceso y no se restaura el nodo viejo.
El worker puede reconocer una retirada anterior ya consumada mediante
el recibo y la identidad Windows verificados, sin crear un perfil para observarla.
Si no existe GUID/VHD, registro GnX ni otro estado de nodo, exige `PREPARAR` y
ejecuta solo bootstrap; revalida antes de actuar y nunca repite `--unregister` en
esa rama. Un nodo nuevo/parcial exige otra autorización de recreación. El bootstrap usa el SID
de la cuenta en `NetLocalGroupAddMembers`, no un nombre relativo.
La propiedad se escribe tras importar y se reutiliza para reconocer
preparaciones parciales en retirada/recreación. La configuración Linux entra por
stdin; el payload se entrega con tar nativo y se verifica en Linux, sin depender
de DrvFS ni añadir un supervisor. SCM/pipe aportan el PID real del iniciador MSI;
lease, recibo y procesos observados protegen la retirada durante una interrupción.
Las políticas diferentes y el camino de síntesis están en [lifecycle](docs/lifecycle.md).

En las fuentes 0.0.33, `update --resume` usa el mismo worker SCM para continuar
una preparación parcial, sin descarga, MSI/Burn, catálogo de componentes ni
retirada. Una bandera opcional del recibo, ausente en los anteriores, distingue
esta operación de `force`. La primera observación exige ausencia del GUID anterior
y coincidencia del registro nuevo con `identity.json`, SID, BasePath y VHD propio
directo. El inventario confirmado fija ese GUID para posteriores continuaciones;
no inicia WSL ni presenta como actual la lista histórica de guests.

Tras `PREPARAR`, el worker revalida el nodo y detiene solo `GnXCore`. La entrada
SYSTEM instalada comparte el bootstrap, pero no crea cuenta/perfil, importa otra
WSL, reescribe `wsl.conf` ni termina la distro: exige que su configuración coincida
y rechaza la unidad de instalación Linux activa. Completa el payload y la
publicación propios; si ya está preparado con esa misma versión, no los reaplica.
Rechaza estado de despliegues o actualizaciones de componentes y nodos preparados
con otra versión. Cancelación o fallo conservan la barrera; al recuperar el
servicio solo se permite su preparación interna, no otras mutaciones hasta
completar la transacción. Este recorrido no restaura el nodo retirado ni acredita
salud o autenticación.

## Diagnóstico y límites

SCM/Visor de eventos y systemd/journal son las fuentes de diagnóstico. No se añade
otro observador ni se presenta una fase histórica como salud actual.
La CLI admite despliegue a LXC; no existe
recepción web ni puente nativo desde la página. El contrato y estado de aceptación
se detallan en [Despliegue](docs/deployment.md). Las integraciones de aplicaciones
no se acreditan por iniciar sus contenedores.

## Despliegue por Rust y PVE

La selección fija `DeployPreview` recorre CLI/pipe/servicio/WSL propia y reutiliza
`deploy.rs` para plantilla sellada verificada, reserva previa y ownership de un
LXC no privilegiado. `preview-input.json` liga SID/GUID a la carga aprobada del
MSI; el guest importa los OCI offline y preserva sus datos al repetir. El perfil
no recibe scripts ni rutas del cliente. La candidata nueva actualiza el payload
de una WSL v0.0.41 conservada, sin recrearla ni desplegar el stack privado.

El corte externo [GNX Preview Linux](stacks/preview/README.md) usa Quadlets
nativos y un manifiesto versionado sobre un LXC ya aprovisionado. El desktop
publicado se monta de solo lectura en Node fijado por digest; Memos conserva
su estado bajo `/var/lib/gnx-app/preview/`. `preview-stack.json` vincula
VMID/digest/MAC y target administrado con la CA verificada. Su reconciliador
reusa los imports Caddy, la ruta `/32` y split DNS del nodo sin reemplazar el
registro privado ni el transporte TLS de compute. La carpeta Linux independiente
no habilita una operación genérica de shell/importación por el pipe; su
aplicación/e2e se distingue de DeployPreview.

`DeployKestra` selecciona un bundle fijo incorporado en Rust: red bridge,
PostgreSQL y Kestra standalone. Antes de reservar el LXC, `kestra-input.json`
conserva archivos y secretos aleatorios bajo las ACL Windows, ligados al SID/GUID
WSL. La reinstalación/actualización reutiliza esos bytes sin rotar credenciales
ni reconciliar definiciones nuevas sobre un guest completado. El inventario de
recreación valida el ownership de esta entrada. La operación usa el despliegue
genérico no privilegiado con 2 vCPU y al menos 6 GiB RAM; systemd/Quadlet controla
lifecycle y espera la salud PostgreSQL antes de Kestra. Solo se publica el puerto
8080 en loopback del guest, sin rutas del gateway ni socket de contenedores.
Los datos son bind mounts bajo `/var/lib/gnx-app/`; los assets incorporados llegan
en el CLI del instalador, no mediante descarga de scripts.

`DeployKluster` es una selección tipada independiente en el pipe administrativo.
El servicio construye la entrada incorporada y la vincula a SID/GUID WSL en
`kluster-input.json`. Un archivo cambiado o ajeno bloquea, sin crear otro guest.
La preparación fija instala en la WSL dedicada una unidad oneshot anterior a
compute para aplicar kernel.panic=10 y vm.overcommit_memory=1, con valores
anteriores protegidos. No modifica .wslconfig ni reinicia WSL.

Este perfil usa el recorrido PVE con descripción y privilegios propios, reserva
previa del VMID, rootfs verificado transmitido por stdin y /dev/kmsg con escritura
denegada. Antes del primer arranque, la configuración nativa PVE restaura solo
CAP_SETFCAP frente a las capacidades descartadas por Fedora, conservando las otras
restricciones y un respaldo. Una política de plantilla distinta bloquea para revisión.
La entrada genérica conserva su LXC no privilegiado y las restricciones
de dispositivos. K3s usa containerd; Podman/Quadlet gobiernan el registry local.
Los binarios y el chart se verifican por SHA256; las imágenes y el servicio HTTP
se consumen por digest. La finalización exige checks del nodo, TLS, servicio HTTP y
workloads. La captura y el cliente gráfico se aceptan por separado.

La CLI recoge una carpeta administrativa y transmite un bundle acotado por el
pipe existente. SYSTEM no resuelve paths aportados por el cliente. La admisión se
repite en el servicio; se rechazan enlaces, escapes y directivas de host fuera del
subconjunto admitido. No hay scripts suministrados por el usuario en el nodo.

Rust verifica almacenamiento y base del runtime, reserva VMID/recibo antes de
mutar y llama a `pct create` con argumentos fijos. El guest genérico es no privilegiado,
con CPU/RAM/disco acotados. Un fallo preserva el recibo y el guest parcial, sin
asignar otro identificador silenciosamente. Propiedad se comprueba por SID,
digest de la entrada, VMID, descripción PVE y flag no privilegiado.

Los archivos llegan por stdin a operaciones fijas de `pct exec`. Se preparan
directorios privados, bind mounts de datos y configuración; los Quadlets los
aplica systemd del guest. No se añade un segundo supervisor ni se instalan las
aplicaciones en el núcleo. Se admiten `.container` y `.network` bridge, con alias
DNS y comprobación de referencias de red presentes en el bundle. No se compilan
Containerfiles ni se admiten todas las clases de Quadlet.

`images.rs` valida la pareja `Image`/`Pull` en la admisión de aplicaciones.
Conserva pins por digest con `missing`/`never` y permite un tag explícito plenamente
calificado solo con `newer`. No interpreta tags implícitos ni añade un supervisor:
Quadlet entrega la descarga al `podman run` generado. Esto no cambia las imágenes
del núcleo ni reconcilia guests ya completados. Los límites están en
[la política de imagen](docs/deployment.md#política-de-imagen-al-arrancar).

El filesystem LXC actual procede del mismo rootfs preparado para WSL. No contiene
por ello un despliegue bootc transaccional ni acredita rollback de la base. La base
bootc recreable con recuperación para LXC es un
[requisito pendiente](scope.md#requisitos-pendientes-autorizados), distinto de
cambiar la imagen de un contenedor Podman.

La base del sistema, la configuración y los datos persistentes son capas
distintas. Recuperar una versión de la base no implica deshacer el estado de
las aplicaciones: identidad, credenciales y datos se conservan, y cada migración
define su compatibilidad con versiones anteriores. Esta separación guía la
recuperación prevista para WSL y LXC; no acredita que ya esté implementada.

El cierre consulta `ActiveState` por cada unidad solicitada, también después de
la configuración OIDC del stack. No prueba salud funcional. Al reenviar una entrada
general completada solo se consulta `pct status`, sin reconciliar archivos ni
comprobar otra vez las unidades. El stack privado en ejecución admite la continuación
acotada de su onboarding inicial, sin reinstalar aplicaciones ni iniciar el guest.
La preparación enmascara ajuste de reloj y montajes de host incompatibles con el
guest no privilegiado; no se describe como una plantilla LXC mínima o libre de fallos.

La preparación delega la espera inicial del guest en
`systemctl is-system-running --wait`. Rust comparte un plazo total de 120 segundos
entre las consultas nativas y la espera de un segundo cuando el bus aún no existe
o rechaza conexión. Solo se repite esa lectura ante el error nativo reconocido,
no las mutaciones ni los errores desconocidos. Se acepta
fin de arranque `running`/`degraded`, no salud de las aplicaciones ni éxito de la
preparación. Los errores distinguen operaciones y solo la preparación fija sin
credenciales expone detalle nativo limitado; no se vuelcan entradas privadas ni
el journal. No hay otro supervisor ni reintentos de mutaciones desconocidas.

### Stack privado

La actualización de componentes valida un catálogo
cerrado para ocho componentes, reutilizan el pipe administrativo y su exclusión de
mutaciones, contrastan ownership y coordinan operaciones fijas por unidad con
`update-component.run`. Este script opera Podman/systemd sin gestionar otro lifecycle.
El catálogo aprobado vive en estado Windows protegido; recibos y Quadlets anteriores
quedan en `updates/` del estado Linux correspondiente. Comparar al arrancar no consulta
la red ni aplica imágenes. El contrato operativo está en [Actualizaciones](docs/updates.md).

La consola oficial se incorpora al payload como un recurso fijado y verificado.
Caddy sirve sus recursos estáticos bajo `/rustfs/console/`, conservando
API/callback/S3 en RustFS. La imagen del servidor y sus volúmenes no se reconstruyen.
La versión del frontend se identifica separadamente mediante una cabecera; el endpoint
nativo `/rustfs/console/version` continúa informando la versión del servidor.

El marcador `config/private-stack.json` selecciona una operación fija. El guest
usa `172.30.0.100/24`, configurada en PVE y NetworkManager, y los cuatro contenedores
comparten una red Podman bridge definida por `private.network`, no la red host.
Los bind mounts conservan datos bajo `/var/lib/gnx-app/`. Las imágenes oficiales
están fijadas por digest en [las definiciones](stacks/private-services/README.md).

`stack-access.run` vincula VMID, digest y MAC; verifica descripción y propiedad
PVE antes de reconciliar la ruta y publicar Caddy. El arranque compute reconcilia
ese estado mediante `ExecStartPost`, después de `Notify=healthy` y un healthcheck
nativo de la API PVE, sin otro daemon. No reemplaza una instancia
registrada para aceptar una entrada diferente.

`enroll-stack.run` se ejecuta en el guest y usa las APIs Pocket ID/NetBird. Guarda
estado privado antes de mutar, crea clientes separados y configura RustFS con
`readwrite`, no administración global. No restablece un propietario NetBird ajeno.
El guest recibe solo la CA pública; la preparación verifica nombre/cadena TLS y
la CRL firmada vigente sin rotar la raíz existente. El operador registra su passkey
real en Pocket ID. Preparar clientes OIDC no acredita autenticación humana.

Las fuentes 0.0.34 coordinan desde Rust las fases fijas `groups`, `operator` y
`netbird` del mismo script mediante `pct exec`/stdin. Cada espera humana dura hasta
120 segundos; cada operación nativa queda acotada en Rust. No se añade un supervisor.
El estado privado guarda IDs de grupos con nombres ligados al nonce de la instancia,
el único administrador humano inicial con passkey y el sujeto Dex derivado de su
ID Pocket ID y del conector propio. Las APIs añaden su pertenencia a los grupos y
la restricción de los clientes; aprueban y conceden Admin de NetBird solo a ese
sujeto, conservando la aprobación global y el propietario técnico. Membresías y
grupos permitidos se conservan; clientes previamente abiertos pasan a restringidos
durante la finalización explícita. No se asume identidad por correo o nombre.
La intención protegida de cada mutación nueva se contrasta con lecturas nativas
antes de continuar tras una interrupción. Una creación sin ID devuelto no se adopta.
La finalización se registra separadamente del despliegue y no reconcilia después
los cambios administrativos humanos. Véanse límites en [Despliegue](docs/deployment.md#onboarding-inicial-del-stack-privado).

`deploy` sin carpeta transmite una selección fija por el pipe,
no una ruta privilegiada. `deploy.rs` construye el bundle con las definiciones
incorporadas y secretos aleatorios, la CA pública propia y la plantilla NetBird.
Persiste los bytes exactos ligados al SID/GUID WSL en
`default-private-services.json` bajo las ACL administrativas Windows antes de
reservar un guest. Reutiliza el mismo recorrido LXC y no actualiza ese bundle al
reiniciar o cambiar las fuentes. La recreación inventaría ese estado propio; la
retirada conservadora no lo elimina. El pipe admite marcos de progreso solicitados
solo por deploy, correlacionados con la petición y limitados a etapas/estados sin
salida bruta de procesos. Desconectar la CLI no cancela la operación nativa.

La recuperación de una reserva incompleta es una operación explícita, distinta
de restaurar datos o adoptar un guest. El servicio contrasta inventarios PVE,
ausencia de tareas/discos y la reserva protegida; no deduce ausencia de un error
de transporte. La CLI solicita consentimiento ligado al nodo, entrada, VMID e
intento y el servicio revalida antes de archivar. El historial se conserva y el
intento avanza antes de crear otro guest, sin rotar credenciales ni eliminar
recursos nativos. Una reserva incompleta bloquea ante un stack registrado. Para un
despliegue completado cuyo guest está ausente, la misma confirmación archiva los
dos recibos y retira solo su registro privado obsoleto. Los detalles operativos
están en [Despliegue](docs/deployment.md).

Caddy transporta HTTP/2 gRPC y relay NetBird; no transporta STUN UDP. El puerto
3478 se publica en la IP del guest, no mediante el portproxy TCP Windows. Acceso
externo y conexión entre peers requieren su comprobación independiente.

Las fuentes 0.0.37 incluyen cuatro nombres para el stack OpenUI externo: f1.gnx,
intelligent.gnx, omniroute.gnx y api.gnx. Su publicación requiere el LXC y
configuración de ingress comprobados; no se despliega al instalar el núcleo.
La continuación conservadora update --resume verifica instalación, payload,
assets e identidad contra el inventario preservado y mantiene components_pending
hasta la aplicación explícita de componentes. No repite MSI ni recrea WSL.
