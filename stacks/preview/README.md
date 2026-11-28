# GNX Preview: bundle Linux para infraestructura existente

`https://ui.kernel.gnx` sirve el escritorio publicado por gnxkernel;
`https://notas.gnx` sirve Memos privado; `https://compute.gnx` conserva el PVE real
y su transporte TLS actual. Notas y compute son servicios desplegados, no nuevas
recetas del invitado. Se conserva íntegro el perfil de sesión Debian del desktop.

Este corte es un bundle técnico independiente `gnx-preview-0.1.0.tar.gz`, no una
nueva versión del instalador. [GnxCoreSetup.exe v0.0.41](https://github.com/mayas-alas/quetzalcoatl/releases/tag/v0.0.41)
sigue siendo la vía Windows publicada. No se incorpora Kestra ni se añaden ADO,
selector, plataformas, cuentas de host, bootstrap PVE o recetas de LXC.

## Contrato y preparación

### Candidata Windows con stack integrado

Las fuentes 0.0.42 añaden una selección fija por CLI/pipe administrativo:

```powershell
& "$env:ProgramFiles\GnX Core\gnx.exe" start
& "$env:ProgramFiles\GnX Core\gnx.exe" deploy --stack preview
```

No depende del PATH ni requiere consola WSL/PVE para crear el CT. La cuenta de
servicio opera únicamente la WSL propia y el PVE `gnx-core-compute`; importa o
reutiliza la plantilla sellada `rootfs.tar` del MSI después de verificar su hash.
Reserva un VMID/recibo antes de crear un único LXC no privilegiado `gnx-preview`,
2 CPU/4 GiB/12 GiB, IP interna `172.30.0.110`. Un conflicto de registro, nombre,
dirección o propiedad bloquea sin adoptar guests ni recrear el nodo. No inicia
private-services. Una petición no puede enviar comandos, rutas o archivos a
este perfil: la carga se toma del payload protegido y su pin compilado.

[config/preview-inputs.json](../../config/preview-inputs.json) aprueba el bundle
0.1.0 exacto del run/SHA/digests revisados; MSI/Burn incorpora ese tar, manifiesto
y procedencia dentro del payload y registra sus hashes en ambos manifiestos.
No se versionan binarios en Git. La preparación de inputs comprueba que la base
sellada incluya systemd, Podman/Quadlet, jq, nmcli y herramientas de importación;
un prerrequisito ausente detiene el empaquetado, sin instalar paquetes por red.
El guest importa OCI con Podman, contrasta manifest/config ID y arquitectura y
genera los mismos Quadlets fijando el **config digest local** verificado. Esto
evita depender de skopeo o de nombres de registro tras `podman load`; conserva
los manifest digests upstream en la procedencia. `Pull=never` sigue siendo fijo.

Repetir usa `preview-input.json`, reserva/completion y el registro del mismo CT;
comprueba archivos/pins y arranca/reconcilia unidades conocidas sin reinstalar
ni borrar la base Memos. Una interrupción parcial conserva CT y recibos para
diagnóstico, sin asignar otro VMID. Una carga aprobada distinta exige migración
explícita; no crea una segunda instancia silenciosamente. La CA se compara con
el estado Windows existente antes de publicar; solo se envía su certificado
público a la comprobación, nunca su clave al guest. Caddy y DNS se reconcilian
desde la WSL del núcleo, no desde la consola de Compute. El hook de Preview no
convierte la salud de sus aplicaciones en condición de arranque de PVE.

Instalación limpia importa la base en una WSL dedicada nueva. Actualizar desde
v0.0.41 a la candidata 0.0.42 conserva WSL, SID, CA, credenciales y datos y aplica
solo el payload nuevo; no es recreación ni usa `update --force`. Sustituir una
candidata 0.0.42 por otra de la misma versión no demuestra reaplicación: el
bootstrap existente usa `applied-version`. No se atribuye esta integración al
EXE publicado v0.0.41 ni se acredita aquí aceptación limpia/upgrade/runtime.

### Bundle Linux independiente

El coordinador proporciona un **LXC nuevo, no privilegiado**, hostname
`gnx-preview`, linux/amd64, con systemd, Podman/Quadlet y skopeo ya disponibles.
Dimensionar inicialmente 2 CPU, 4 GiB RAM y 12 GiB de disco, como el recorrido de
[deployment](../../docs/deployment.md); medir para el uso real. PVE conserva
ownership, almacenamiento, restricciones y lifecycle del guest. No elevarlo para
resolver fallos de Podman. El script de instalación no crea ni adopta guests.

Las unidades `.container` y `.network` son el contrato nativo. Reutilizan las
rutas de configuración y datos y los límites de texto de deployment. El archivo
de distribución completo añade OCI y el desktop; **no se envía a `gnx deploy
<carpeta>`**, cuya admisión no admite payloads OCI/binarios ni realiza builds.
Se aplica dentro del LXC autorizado. systemd/Quadlet gobierna arranque, parada y
reinicio; journal es el diagnóstico. No hay otro supervisor.

[manifest.json](manifest.json) fija versiones, digests linux/amd64, orígenes,
puertos, rutas y volúmenes. La UI usa la imagen oficial Node
`26.13.1-bookworm-slim` y el
[desktop v0.2.0-261127-4d08ae3](https://github.com/mayas-alas/gnxkernel/releases/tag/v0.2.0-261127-4d08ae3),
SHA-256 `4af141d9a8f48cee8cd5389eed5ff5b3651f681f8c11e2039e9bdd67fd03443f`.
No hace `npm install` ni reconstruye WASM o Debian. El preflight del guest exige
esa versión de Node y las APIs JSPI `WebAssembly.Suspending/promising`.

Memos usa la imagen oficial `docker.io/neosmemo/memos:26.11.2`, resuelta por su
manifest amd64 en el Quadlet. Los pins se obtuvieron de los índices oficiales
Docker Hub de ambas versiones, no de un mirror. Las imágenes se archivan con
`skopeo --preserve-digests`; el import al storage nativo conserva la referencia
por digest y `Pull=never` impide descargas al reiniciar. Se comprueba arquitectura
en el empaquetado y existencia local al aplicar. El builder necesita red; el
despliegue consume los dos OCI y el desktop locales.

Memos monta `/var/lib/gnx-app/preview/memos` en `/var/opt/memos`, con UID/GID 10001
del guest. Su [configuración declarativa](https://usememos.com/docs/configuration/declarative-configuration)
fija acceso `PRIVATE` y deshabilita registro abierto antes de servir peticiones;
la URL canónica es `https://notas.gnx`. El primer administrador completa el setup
nativo desde un cliente autorizado. No se distribuyen contraseñas. Restringir
acceso al setup hasta finalizarlo; modo privado no reemplaza ese primer alta ni
revoca enlaces compartidos que un administrador cree posteriormente.

## Empaquetado y aplicación deliberada

La Action [GNX Preview Linux bundle](../../.github/workflows/preview-linux.yml)
valida formato/generación nativa Quadlet y empaqueta los artefactos fijados en PR, push relevante a main o
ejecución manual con `publish=false`. Esta fase de candidato no compila el
producto, no publica releases ni accede a PVE.
Para reproducir en un builder Linux con Node, curl, skopeo, GNU tar y gzip:

```sh
node stacks/preview/scripts/bundle.mjs
node stacks/preview/scripts/bundle.mjs --package
```

Se requiere checkout comprometido; en PR se usa su commit de cabecera exacto.
El directorio ignorado
`build/gnx-preview-<versión>-<commit>/` conserva el bundle, manifiesto,
`provenance.json` y `SHA256SUMS`. La procedencia identifica commit, epoch del
commit, herramientas, entradas originales y config digests OCI. Tar ordena
nombres y normaliza propietario, modo de formato y timestamps; gzip omite fecha
y nombre. Repetir el mismo commit con las mismas entradas/herramientas produce
el mismo bundle; cambiar herramientas requiere comparar hashes. La procedencia
vincula integridad y origen, no acredita aceptación ni firma de autor.

### Publicar un candidato aceptado

Después de integrar este workflow, la publicación es otra ejecución manual,
desde la rama por defecto (`main` actualmente), con `publish=true`. No vuelve a
empaquetar: selecciona exactamente el artefacto `gnx-preview-linux-<SHA>` de un
run exitoso de este mismo workflow/repositorio. El SHA debe estar integrado en
la revisión de la rama por defecto que ejecuta la publicación; si la integración
fue squash y el SHA anterior no es ancestro, revisar y aceptar el candidato nuevo
generado sobre main. No se ejecutan scripts del candidato.

Antes de dispararla, revisar el run, su artefacto no caducado (retención siete
días), `manifest.json`, `provenance.json` y `SHA256SUMS`, y comprobar el runtime
con esos mismos bytes. Registrar en un comentario de issue/PR de este repo el
SHA completo, el SHA-256 del **tar.gz interior** y las tres URLs literales
`https://ui.kernel.gnx`, `https://notas.gnx`, `https://compute.gnx`. El comentario
de aceptación debe identificar fecha/cliente confiable, CA existente y servicios
reiniciados, y resultados: UI aislada/WASM/Range/sesión Debian, Memos privado con
login y persistencia, y PVE real con TLS/login nuevo, según la lista de aceptación
de abajo. La comprobación de compute por sí sola no acepta UI/Notas. No incluir
credenciales ni claves. Ese comentario enlazado es la evidencia humana: el job
verifica su vínculo con SHA/hash/orígenes, no sustituye el e2e.

Con los valores revisados, el coordinador ejecuta (reemplazar los marcadores):

```sh
gh workflow run preview-linux.yml --repo mayas-alas/quetzalcoatl --ref main \
  -f publish=true -f candidate_run_id=RUN_ID -f candidate_sha=SHA_COMPLETO \
  -f release_tag=gnx-preview-v0.1.0 \
  -f acceptance_url=https://github.com/mayas-alas/quetzalcoatl/pull/4#issuecomment-COMENTARIO
```

Solo el job `publish` obtiene `contents:write`; PR y push ordinario no pueden
ejecutarlo. Verifica metadatos y digest ZIP de GitHub, los tres checksums de la
distribución, manifiesto contra el SHA de fuentes y procedencia exterior/interior.
El tag debe coincidir con la versión del manifiesto y usar el espacio
`gnx-preview-v…`, separado de las releases Windows. Rechaza un tag que apunte a
otro SHA y cualquier release ya existente. Crea un borrador nuevo, verifica los
cuatro assets subidos por tamaño/digest y solo entonces publica esa pre-release,
sin cambiar la release marcada latest ni reconstruir el candidato. Las notas
enlazan run, SHA, artefacto, hash y aceptación; el resumen de Actions enlaza la
release. Una operación parcial/desconocida deja tag/borrador para inspección
administrativa, sin sobrescribir assets, mover tags ni reintentar una escritura
a ciegas. No hay entorno obligatorio ni publicación implícita por integrar el PR.

Tras descargar el artefacto, el coordinador verifica el `SHA256SUMS` exterior
desde una fuente confiable, extrae el bundle, y lo transfiere al guest sin
alterarlo. Desde una consola administrativa del **guest autorizado**:

```sh
bash /ruta/bundle/scripts/install-guest.run /ruta/bundle
```

Es instalación nueva: si hay datos, configuración o unidades, se detiene. Un
fallo parcial conserva lo creado para diagnóstico; no borrar estado para
reintentar a ciegas. Una actualización exige backup de SQLite y adjuntos,
revisión de migraciones y un procedimiento aprobado aparte. Tras la primera
instalación no se ejecuta el instalador para reiniciar: usar systemd. Quadlet
genera el autostart mediante `[Install]`, sin `systemctl enable` de unidades
generadas.

## Ingress en el nodo GNX Linux existente

La vía actual es el nodo GNX que aloja `gnx-core-compute` y su gateway Caddy. Se
reutilizan `/var/lib/gnx-core/stack-gateway`, `stack-dns`, los mounts existentes
y el patrón de recibo `GnX.Core:<digest>`. No se presupone un PVE bare-metal con
esos paths: adaptar el target a otro layout es trabajo administrado separado.

El coordinador copia [target.example.json](target.example.json) **fuera de Git**,
root:root modo 0600, y reemplaza todos los `null` con evidencia del nodo: VMID,
digest del bundle (`SHA256SUMS` exterior), MAC, IP fija del guest, IP del gateway,
next hop e interfaz de la ruta `/32`. La descripción PVE debe estar vinculada a
ese digest desde la creación autorizada; no cambiar una descripción ajena para
forzar adopción. `ca_sha256` es el SHA-256 del DER de la CA **ya verificada** por
el administrador, no un pin elegido del certificado que acaba de presentar una
conexión. Este checkout no fija ni acredita esos valores.

Revisar antes: rutas y puertos libres, firewall del guest limitado al gateway,
gateway montando `stack-gateway`, PVE montando `stack-dns`, CA/CRL persistentes y
resolución confiable de `compute.gnx`. Los puertos 3000/5230 solo son backends
HTTP de la red interna; no exponerlos a clientes ni a Internet. En el **nodo
Linux GNX autorizado**, con el bundle verificado:

```sh
bash /ruta/bundle/scripts/install-ingress.run /ruta/bundle /ruta/privada/preview-target.json
```

No genera una CA: exige la CA persistente y su clave presentes; contrasta el
fingerprint administrado antes de renovar la hoja. `tls.run refresh` conserva
raíz, base de CA, CRL y clave de hoja, e incluye los nuevos SAN. La cadena/nombre
de `compute.gnx` sigue validándose con el mismo root; no se modifica su bloque
Caddy, endpoint PVE ni confianza. Nunca usar `-k` ni agregar una raíz o pin para
superar un fallo. Un target/CA no comprobados quedan pendientes y bloquean aplicar.

`preview-stack.json` registra la instancia por separado del stack privado; un
registro distinto bloquea. El reconciliador contrasta ownership PVE, flag no
privilegiado, MAC/IP, hoja/CA/CRL y estado individual de unidades. Añade solo la
ruta `/32` validada, dos entradas split DNS y un import Caddy fijo. Valida Caddy
con todos los stacks antes de activar el archivo nuevo. El drop-in post-start
del compute repite esa reconciliación al reiniciarlo, sin reemplazar sus hooks.
Un fallo preserva el registro y archivos para inspección; no hay rollback
transaccional ni eliminación automática de recursos.

Pi-hole anuncia los dos nombres a clientes mesh con la IP mesh del gateway;
dnsmasq los anuncia a la red de invitados con la IP interna administrada. La
integración Windows conserva su propia lista de hosts administrados y su
forward/almacén de CA; sus nuevas fuentes incluyen estos nombres, pero modificar
fuentes no actualiza el EXE v0.0.41 ya instalado. El corte Linux no instala ni
requiere Windows/WSL. Los clientes externos usan split DNS y la CA existente.

## Aceptación pendiente desde un cliente confiable

Después de reiniciar unidades UI/Memos, gateway, resolver y compute, comprobar:

1. Resolución de `ui.kernel.gnx`, `notas.gnx`, `compute.gnx` al gateway esperado
   en cada red usada; cadena, SAN, expiración y CRL con la CA ya confiada, sin
   excepciones TLS. HTTPS de compute sigue mostrando el PVE real y permite un
   login nuevo por su autenticación existente.
2. Escritorio carga y `crossOriginIsolated` es `true`; los módulos WASM tienen
   `application/wasm` y arrancan. Sobre la URL Debian `.erofs` que anuncia la UI:
   GET/HEAD, `Range: bytes=0-1023` → 206, `Content-Range`, longitud 1024, ETag
   estable, `If-Range`, `If-None-Match` → 304 y rango fuera de límites → 416.
   Conservar COOP `same-origin`, COEP `require-corp`, CORP `same-origin`, sin
   compresión de la imagen. Arrancar la sesión Debian publicada y su preview.
3. Memos permite setup/admin y login nuevo; en ventana anónima no revela notas
   privadas ni Explore. Guardar nota y adjunto, reiniciar Memos y el guest,
   volver a autenticar y comprobar su persistencia en `/var/opt/memos`. Confirmar
   que no hay registro público abierto.
4. Ambas unidades activas individualmente, ruta `/32`, registro e imports se
   conservan tras reiniciar compute/gateway; no hay pull de imágenes en el corte
   offline ni regresión de los otros stacks, DNS o confianza de compute.

Los checks CI solo prueban formato, integridad y empaquetado. El coordinador
ejecuta y registra ese e2e antes de decidir publicar el release versionado.

Para aceptar la candidata Windows, instalar el MSI/EXE exacto verificado desde
Actions (comando en [empaquetado](../../docs/packaging.md#candidata-windows-con-preview)),
ejecutar `deploy --stack preview`, guardar una nota, realizar `gnx stop`/`gnx start`
y repetir `deploy --stack preview`. Contrastar el mismo VMID/MAC/recibo, un solo
CT no privilegiado, nota persistente, CA sin rotación y las tres URLs con Debian,
WASM/Range y login PVE. Instalación limpia y upgrade desde v0.0.41 son recorridos
separados; los checks de fuentes/inputs no acreditan ninguno de esos e2e.

Para un instalador propio futuro podrían extraerse el preflight y el contrato de
payload; MSI/Burn, bootstrap WSL/payload, supervisión del servicio y gestión de
hosts/forward/CA pertenecen a la vía Windows. Este bundle Linux no importa esa
capa ni reproduce sus privilegios o transacción de instalación.
