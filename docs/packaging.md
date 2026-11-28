# Compilación y empaquetado

El [bundle técnico GNX Preview Linux](../stacks/preview/README.md) tiene versión y
workflow propios: valida y archiva el desktop publicado y dos imágenes OCI por
digest, sin recompilar el núcleo ni cambiar GnxCoreSetup.exe v0.0.41. Conserva
manifiesto, checksums y procedencia; PR y push solo generan candidatos. Su
publicación usa el job manual separado `publish`, desde la rama por defecto,
con run/SHA/tag y comentario de aceptación de las tres URLs: valida el artefacto
existente sin reconstruirlo. Solo ese job tiene escritura. El comando y gates
están en el README del bundle; las reglas MSI/EXE de este documento siguen
rigiendo la vía Windows.

## Herramientas y salidas

### Candidata Windows con Preview

La vía es el empaquetador común `scripts/build.ps1 -Package -Preview`, sin adoptar
un CLI canónico ni publicar la candidata. El coordinador puede compilar la rama
del PR con el workflow Windows existente, sin depender de la rama del PATH:

```sh
gh workflow run installers.yml --repo mayas-alas/quetzalcoatl \
  --ref mayas-alas/gnx-preview-https -f cli_mode=preview \
  -f payload_release=offline-inputs-v0.0.22 \
  -f payload_sha256=0ce6e8842caa14321b73e3c1ca38016f1425a49452190a71871c0cf213ea5a11 \
  -f publish_release=false
```

El workflow descarga el ZIP base fijado y el input Preview aprobado por
`config/preview-inputs.json`, verifica hashes/procedencia y presencia de los
prerrequisitos del guest en el rootfs limpio, y llama al mismo build MSI/Burn.
No descarga componentes al desplegar. En un host de build con inputs locales,
preparar el ZIP base con `prepare-ci-payload.ps1 -Preview` y el ZIP aprobado con
`prepare-preview-payload.ps1 -Archive <archivo>` antes del build común.

La candidata queda en un borrador **sin publicar** `ci-branch-<SHA>-<run>-<intento>`
con MSI/EXE/SHA256SUMS; el artefacto pequeño de Actions conserva manifiesto,
`build-provenance.json` con `preview_input` y hashes. No se ejecuta este build
completo como parte de las comprobaciones del PR. Los límites originales de
disco, WiX, MSI incorporado, hashes y 2 GiB por asset siguen siendo obligatorios.
El input aprobado de Actions vence a los siete días: si falta/caduca, se detiene
en vez de elegir `latest`; otro input exige revisar y cambiar el pin. Publicar
el bundle Linux aceptado y promover ese input a almacenamiento duradero son
acciones posteriores del coordinador, no una publicación implícita de Windows.

La aplicación manual de esta candidata distingue upgrade v0.0.41→0.0.42, que
preserva la WSL existente, de instalación limpia sobre infraestructura Windows
preparada. Ninguna implica recreación destructiva; la prueba de uno no acredita
el otro. El recorrido de aceptación y los límites están en el README de Preview.

- Windows x64, Rust/Cargo compatible con `Cargo.toml` y `Cargo.lock`.
- .NET SDK 8 para WiX 5.0.2 y Burn; no es requisito runtime del producto.
- Inputs offline preparados y confiables, sin secretos ni identidades de instancias.
- Espacio libre suficiente para payload, CAB, validación MSI y bundle EXE. CI exige
  al menos 12 GiB libres antes de descargar; paquetes mayores pueden necesitar más.

El build canónico es `scripts/build.ps1`. Las salidas quedan en
`build/releases/v<versión>/`: `GnxCore.msi`, `GnxCoreSetup.exe` y `gnx.exe`.
El directorio `releases/v<versión>/` conserva CLI y changelog versionados, no MSI/EXE.

## Responsabilidades y distribución

| Pieza | Contrato |
| --- | --- |
| `GnxCoreSetup.exe` | Entrada interactiva recomendada. Burn ejecuta el MSI incorporado y gestiona el mantenimiento del bundle; no contiene otro provisioning. |
| `GnxCore.msi` | Instalación administrativa directa. Es el único paquete dueño de archivos, servicio y transacción Windows. |
| Servicio `GnXCore` | Preparación y operación de la identidad/WSL y aplicación Linux, fuera de la transacción de copia del MSI. |

Ambas descargas incluyen el mismo payload offline. Un tamaño similar no implica
dos núcleos distintos ni obliga a instalar ambas. No se añaden descargas,
prerrequisitos ni lógica en el EXE para justificar artificialmente su existencia.
El usuario mantiene/desinstala mediante la entrada de Windows de la vía elegida.
La aceptación MSI no acredita el ciclo completo de mantenimiento Burn.

La release de usuario contiene exactamente tres assets: setup EXE, MSI y
`SHA256SUMS.txt` con dos entradas. `gnx.exe` no es portable ni se publica suelto
como una tercera opción. Digest base, manifiesto y CLI permanecen en el artefacto
técnico; los inputs offline pertenecen a su release de CI, no a la de instalación.
GitHub añade enlaces «Source code» automáticamente: son fuentes, no instaladores.

## Compilar el CLI

```powershell
./scripts/build.ps1
```

El script compila con `cargo build --release --locked`, comprueba `--version`,
exige el changelog de la versión y conserva el CLI en `releases/v<versión>/gnx.exe`.
Rechaza un binario distinto si esa versión ya existe. Un cambio del binario exige
nueva versión; no eliminar ni sustituir el existente para eludir el gate.
La versión procede del workspace `Cargo.toml`.

Desde 0.0.40, compilar desde fuentes para Windows x64 también requiere el
toolchain oficial Go **1.27.1** (`go` en PATH o `GNX_GO` con ruta absoluta).
Cargo compila el adaptador Tailcat fijado y verificado por `go.sum` y lo
incorpora al CLI; Go no se instala en el equipo de usuario. `-UseVersionedBinary`
no requiere Go. Los [avisos de terceros](../apps/gnx/tunnel/THIRD_PARTY_NOTICES.txt)
también se incluyen en el binario (`gnx connect --licenses`).

## Inputs offline

El checkout no contiene los archivos grandes de empaquetado:

```text
build/payload/rootfs.tar
build/payload/images/mesh.oci.tar
build/payload/images/dns.oci.tar
build/payload/images/gateway.oci.tar
build/payload/images/compute.oci.tar
build/payload/console/rustfs-console-v0.1.38.zip
build/releases/v<versión>/base-image.digest
```

`rootfs.tar` es el filesystem preparado para WSL2, con systemd, Podman y dependencias.
Las imágenes corresponden a `config/images.json`. `base-image.digest` identifica
la imagen base sellada que produjo ese filesystem: `sha256:` y 64 caracteres hex
minúsculos, sin salto de línea. No es el hash del archivo `rootfs.tar`.

La preparación de esos inputs es responsabilidad del mantenedor; no existe una
descarga pública implícita. Se distribuyen como un asset de una release de inputs
del mismo repositorio, independiente de los instaladores. Deben proceder de bases
limpias, no de una WSL enrolada. Antes de distribuir, comprobar origen, licencias,
arquitectura e IDs OCI frente a la configuración del checkout. Los hashes prueban
integridad, no que un filesystem sea seguro o esté libre de secretos.

El catálogo incorporado debe coincidir con las fuentes de `config/images.json`
y los Quadlets del stack privado. Los IDs de las cuatro imágenes del núcleo
también deben coincidir con sus Quadlets y con los archivos OCI linux/amd64.
Cambiar un pin del núcleo exige preparar su nuevo archivo OCI y un ZIP de inputs
coherente; conservar la misma base no permite reutilizar un ZIP con imágenes
anteriores. El build comprueba esa coherencia sin omitir gates.

Los cuatro archivos OCI del ZIP son la semilla offline del núcleo. Las imágenes
del [stack privado](../stacks/private-services/README.md) se fijan por digest en
sus Quadlets y requieren conectividad a sus registros; no forman parte de ese ZIP.

Desde las fuentes 0.0.20 se incluye también el ZIP oficial de consola definido en
`config/console.json`. El mantenedor lo prepara en la ruta indicada y contrasta su
SHA-256; el build local no lo descarga. CI lo obtiene del release HTTPS oficial y
verifica el pin en un paso explícito. Se copia sin modificar al payload y su hash
forma parte del manifiesto; no es un asset adicional de la release de usuario.
El ZIP de inputs de ocho archivos descrito abajo conserva su formato: CI prepara
la consola aparte desde el pin del checkout.

`-SealBase` es una operación de mantenimiento existente: exige
`build/tools/crane/crane.exe`, usa `config/bootc.json` y prepara la base sellada.
No obtiene las otras cuatro imágenes ni es un bootstrap completo de CI.

Con los inputs preparados:

```powershell
# Compila y empaqueta; exige coincidencia con el CLI versionado si ya existe.
./scripts/build.ps1 -Package

# Solo empaqueta el CLI ya versionado, sin recompilarlo.
./scripts/build.ps1 -Package -UseVersionedBinary
```

Ambas rutas verifican versión, hashes del CLI, manifiesto del payload y versión/hash
del CLI incorporado al MSI antes de construir el EXE. WiX mantiene sus validaciones.
La segunda ruta evita confundir una recompilación con otro toolchain con el binario
canónico; no demuestra que las fuentes actuales se hayan recompilado.

### CI online y host con inputs locales

Son dos lugares de construcción del mismo producto: ambos generan MSI/EXE
autocontenidos mediante el build canónico, no un instalador web y otro producto
offline. La ruta CI descarga inputs publicados y verificados; la ruta del host
consume los archivos locales descritos arriba. Ejecutar ambas vías no implica
que los instaladores sean idénticos byte a byte.

Para construir sin red en el host también deben estar disponibles el toolchain,
las dependencias Cargo y las de .NET/WiX/Burn. Tener los archivos OCI/rootfs no
prepara esas cachés. No omitir un gate porque falte una dependencia o espacio.

Si CI ya compiló el CLI canónico de una versión nueva, conservar el artefacto
técnico, verificar sus hashes, versión y procedencia, y recuperar `gnx.exe` como
`releases/v<versión>/gnx.exe` solo si no existe o coincide exactamente. Después el
host puede empaquetarlo con `-Package -UseVersionedBinary`. No sobrescribir uno
distinto ni exigir que una recompilación local con otro toolchain produzca el
mismo binario. La adopción en Git, el push y la publicación siguen siendo acciones
explícitas; CI no los hace automáticamente.

## GitHub Actions

[Windows installers](../.github/workflows/installers.yml) se ejecuta con cada push
a `main`, sin filtros de rutas, y conserva `workflow_dispatch` con inputs tipados.
Ambos llaman al [empaquetado común](../.github/workflows/package-windows.yml) en
`windows-2022` (.NET 8, WiX 5.0.2 y Go fijado para compilar fuentes). No instala
el producto. Todas las ejecuciones comparten un grupo de concurrencia para
serializar las escrituras de candidatos y releases oficiales entre refs y tags.
La [cola nativa `queue: max`](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency)
conserva hasta 100 runs pendientes, sin reemplazar el pendiente anterior con
cada push. Si se llena, GitHub cancela los runs adicionales; no es una cola ilimitada.

El push usa exclusivamente [inputs fijados en Git](../config/ci-offline-inputs.json):
tag `offline-inputs-v0.0.22`, asset `gnx-offline-inputs.zip`, 1531027888 bytes y
SHA-256 `0ce6e8842caa14321b73e3c1ca38016f1425a49452190a71871c0cf213ea5a11`.
No necesita inputs manuales ni secretos configurados. Utiliza el token
automático; tamaño, checksum, allowlist ZIP, configuración,
digest base, IDs OCI y catálogo siguen siendo obligatorios. Cambiar la configuración
de inputs puede exigir actualizar este pin mediante revisión, nunca elegir `latest`.

Cada push compila las fuentes de su commit, comprueba formato, Clippy y los checks
de normalización existentes y ejecuta `scripts/build.ps1 -Package -Preview`.
La preview conserva la versión del workspace y su changelog, pero guarda el CLI y
MSI/EXE en `build/previews/v<versión>/` y el payload en
`build/package/preview/v<versión>-<commit>/payload`. No adopta ni modifica
`releases/v<versión>/gnx.exe`. Verifica versión/hash del CLI compilado, payload,
MSI incorporado, versión MSI y bundle con los mismos gates canónicos; Burn recibe
la ruta explícita del MSI preview. Es validación de construcción, no una entrega
canónica o un instalador aceptado para instalar sobre el producto de igual versión.

Cada preview correcta conserva MSI, EXE y `SHA256SUMS.txt` en un **borrador sin
publicar** de GitHub Releases, con nombre único
`ci-main-<commit completo>-<run>-<intento>`. Su destino es el commit exacto del
push, nunca `main` resuelto más tarde. El resumen del run enlaza el candidato;
los propietarios con permiso de escritura pueden descargarlo desde Releases.
El script contrasta los dos hashes locales y los tres tamaños/digests SHA-256
remotos. No modifica/elimina candidatos anteriores, no hace push de tags ni
publica. Un fallo o respuesta incierta deja el candidato parcial para inspección
y hace fallar el run; un nuevo intento usa otro nombre, sin sobrescribirlo.
No hay limpieza automática de candidatos ni promoción de previews a `v<versión>`.

El CLI preview queda solo en el runner; el artefacto
`gnx-preview-<commit>-<run>-<intento>` contiene únicamente manifiesto, changelog,
digest, procedencia y hashes, con tope de **1 MiB** y retención de **1 día**.
Los ~3 GB de instaladores usan almacenamiento de Releases, separado de la cuota
de artifacts. La procedencia identifica el commit, la compilación desde fuentes,
modo preview, pin de inputs y hashes del CLI/instaladores. No se atribuye una
instalación o aceptación runtime a estos candidatos de igual versión.

El workflow parte de `contents: read`; los jobs de empaquetado requieren
`contents: write` para adjuntar los instaladores grandes en el mismo runner sin
transferirlos por artifacts. El token se expone a `gh` solo en los pasos que lo
necesitan y checkout no conserva credenciales. La única escritura automática es
crear/subir un candidato nuevo sin publicar; todas las rutas de **publicación**
exigen explícitamente `workflow_dispatch` y `publish_release`. El borrador manual
y la publicación requieren el tag `v<versión>` coincidente con el commit y no reemplazan
una release publicada/inmutable. El job opcional publica únicamente una pre-release
tras completar los gates. Se conserva el mínimo inicial de 12 GiB antes de descargar
y se registra el espacio restante tras preparar inputs/toolchains y analizar fuentes,
sin exigir una segunda reserva fija. Fallos de checksum, disco,
toolchain, red o empaquetado hacen fallar el run; no se omiten validaciones.

En la ejecución manual, `cli_mode` distingue dos rutas:

- **`versioned`** (predeterminada): exige el CLI canónico y changelog del checkout;
  ejecuta `-Package -UseVersionedBinary`, sin recompilar Rust.
- **`source`**: exige una versión nueva y su changelog, sin CLI canónico existente
  en esa ruta. Comprueba formato y Clippy, y ejecuta `-Package`, que compila con
  Cargo y genera `releases/v<versión>/gnx.exe` antes de empaquetar. No sustituye
  binarios versionados para acomodar otro toolchain.

El artefacto técnico conserva el CLI, los hashes y `build-provenance.json` con
commit, modo y toolchain del runner. En modo `versioned`, ese toolchain no se
atribuye a la compilación del CLI reutilizado. La procedencia no acredita
instalación, aceptación ni que el binario generado haya sido incorporado a Git.
Se descarga desde el run como `gnx-technical-v<versión>-<run>-<intento>` y se retiene
30 días. Incluye `canonical-build-provenance.json` del build canónico y una copia
de los hashes de los instaladores para vincular el CLI con la entrega de ese run.
Para igualdad byte a byte local/nube, descargar los instaladores de esa release
y verificar `SHA256SUMS.txt`; no recompilarlos ni reempaquetarlos localmente.

### Preparar el ZIP de inputs

El ZIP debe contener exactamente estos ocho archivos, sin directorio envolvente
ni entradas de directorio adicionales:

```text
rootfs.tar
images/mesh.oci.tar
images/dns.oci.tar
images/gateway.oci.tar
images/compute.oci.tar
base-image.digest
config/images.json
config/bootc.json
```

Las dos configuraciones son copias exactas de las del checkout, para detectar
incompatibilidades del paquete. Los scripts y configuración runtime se toman del
repositorio, no del ZIP. No incluir el payload de una instalación ni su estado.

Ejemplo en un equipo de preparación, con inputs ya disponibles, desde la raíz
del repositorio. Obtener la versión del workspace, no de una release anterior:

```powershell
$metadata = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'No se obtuvo la versión del workspace' }
$version = ($metadata.packages | Where-Object name -eq 'gnx').version
$archive = Join-Path $PWD 'build/gnx-offline-inputs.zip'
tar.exe -a -cf $archive -C build/payload rootfs.tar images/mesh.oci.tar images/dns.oci.tar images/gateway.oci.tar images/compute.oci.tar -C "../releases/v$version" base-image.digest -C ../../.. config/images.json config/bootc.json
if ($LASTEXITCODE) { throw 'No se creó el ZIP de inputs' }
Get-FileHash -LiteralPath $archive -Algorithm SHA256
```

Adjuntar ese ZIP como `gnx-offline-inputs.zip` a una release de inputs del mismo
repositorio. La Action descarga mediante `gh` y su token automático, también en
repositorios privados. No introducir tokens en parámetros ni hacer público el
repositorio para habilitar descargas. Conservar el SHA-256 por un canal confiable.

Los inputs correspondientes a esta configuración se identifican con el tag
[offline-inputs-v0.0.22](https://github.com/mayas-alas/quetzalcoatl/releases/tag/offline-inputs-v0.0.22),
asset `gnx-offline-inputs.zip`, SHA-256
`0ce6e8842caa14321b73e3c1ca38016f1425a49452190a71871c0cf213ea5a11`. La generación
con múltiples archivos usa `tar.exe -a`; un empaquetador por plataforma que escriba
separadores Windows (`config\...`) produce entradas rechazadas por el verificador.
Ese tag identifica los inputs, no la versión obligatoria del CLI: solo se pueden
reutilizar mientras coincidan configuración, arquitectura, IDs OCI y contrato de
integridad del checkout.

### Ejecutar y descargar

1. Asegurar que el ref elegido contiene el changelog de la versión del workspace,
   la configuración compatible y todos los scripts runtime. Para `versioned`,
   también el CLI canónico; para `source`, una versión nueva sin CLI previo.
2. En GitHub, abrir **Actions → Windows installers → Run workflow**.
3. Elegir `cli_mode` e indicar `payload_release` (tag de la release de inputs) y `payload_sha256`
   (hash del ZIP completo). La Action descarga, verifica y extrae solo los archivos permitidos.
4. Se ejecuta la ruta canónica seleccionada, sin reemplazar un CLI versionado distinto.
5. Los instaladores no se suben como artifacts de Actions por su tamaño. Los artifacts
   `gnx-technical-*` vencen por la retención nativa, sin purgar otros runs. El job
   de empaquetado, con `publish_release` activado, crea
   la release borrador `v<versión>` con exactamente tres assets de usuario: MSI,
   setup EXE y `SHA256SUMS.txt`. El CLI canónico, `build-provenance.json`,
   `BUILD-SHA256SUMS.txt` y la procedencia se conservan en el artefacto técnico
   descargable del run, separado de los instaladores de usuario. El resumen
   registra también sus hashes; no son componentes adicionales del producto.
6. Opcionalmente, activar `publish_release` y ejecutar desde el tag `v<versión>`
   previamente creado sobre el commit elegido. El segundo job descarga los tres
   assets del borrador, verifica hashes y coincidencia tag/commit (que sean del
   mismo run) y solo entonces la publica como pre-release. Si esa verificación
   falla, la release queda borrador y se puede repetir el job dentro del mismo run
   sin recompilar. El borrador debe registrar la identidad de ese run.

No se suben resultados parciales si falla el empaquetado. Los instaladores no se
firman con Authenticode por este workflow. Los hashes no sustituyen una firma de
código. No se afirma equivalencia byte a byte de MSI/EXE entre ejecuciones.
Un mismo CLI y payload no demuestran que se haya instalado el MSI/EXE exacto
publicado: la comprobación local y la del instalador distribuido deben identificarse
por separado. `source_commit` registra el HEAD al empaquetar, no el diff sin commit;
contrastar también el árbol de trabajo antes de atribuir un compilado a unas fuentes.

## Comprobación y limpieza

Empaquetado correcto no acredita instalación, URLs disponibles, login o recuperación.
Esas comprobaciones requieren un host autorizado y se informan por separado.
No instalar en el runner para fingir aceptación ni reutilizar un host personal como CI.
La retirada tiene requisitos propios: [Mantenimiento y desinstalación](uninstall.md).
No iniciarla como parte implícita de una auditoría de empaquetado.

El build elimina únicamente copias MSI/EXE intermedias idénticas a la salida y
CAB cuya incorporación se verifica en el MSI. Para setups antiguos,
`scripts/clean-release-exes.ps1` muestra el plan; `-Apply` conserva el setup más
reciente verificado, todos los MSI y CLI versionados. No limpia datos ni cachés
de Windows Installer.
"- Build local (host): usa recursos locales \`build/payload/\` (rootfs.tar, images/*.oci.tar) sin descargar offline-inputs." 
