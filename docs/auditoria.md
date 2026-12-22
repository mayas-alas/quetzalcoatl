# Auditoría del core de Quetzalcóatl

[Índice](README.md) · [Arquitectura objetivo](arquitectura.md) · [Datos y seguridad](datos-y-seguridad.md)

## Base y fuerza de la evidencia

- **Quetzalcóatl:** [`e4af9d76743e99d8588349f98803a14b89d3fa63`][base], antiguo `main`, fuentes **GnX Core 0.0.43**. El [workflow Windows installers][ci] terminó en éxito en esa revisión; el resultado corresponde al preview **borrador**, no a una entrega aceptada. Las releases existentes y sus tags no forman parte del corte.
- **Quetzal:** [`caa046c850361344fe6aa436bdb360164138bbbc`][quetzal]; referencias a Runtime/Access de esa revisión. La [guía de Runtime][q-runtime] distingue anfitrión Linux x86_64 de clientes multiplataforma.
- **Método:** lectura estática de los contratos, rutas de instalación, autorización, transferencia, despliegue, datos y publicación; contraste con metadatos Git/GitHub. No se ejecutó instalador, servicio de Windows, WSL, PVE, LXC ni workload; no se probó recuperación, autenticación humana ni acceso entre redes. No es una certificación de seguridad ni una revisión exhaustiva de dependencias o del historial de secretos.

| Inventario histórico | Medición en la revisión base |
| --- | ---: |
| Archivos versionados / bytes de blobs del árbol | 256 / 91.779.883 |
| Rust | 27 archivos / 10.659 líneas |
| Operaciones Linux (`.run`) | 22 archivos / 1.734 líneas |
| PowerShell | 8 archivos / 592 líneas |
| Auxiliar Go del túnel | 1 archivo / 100 líneas |
| Ejecutables `.exe` | 29 archivos / 89.296.896 bytes |
| Intermedios versionados en `installer/obj/` | 10 archivos / 812.335 bytes |

Líneas físicas, incluidos comentarios y blancos; no son complejidad ni cobertura. Los bytes corresponden al árbol, no al tamaño de `.git`. Eliminar binarios del árbol actual no reduce necesariamente el tamaño de un clon con historia completa.

## Recorridos trazados

| Frontera | Implementación histórica | Límite observado y decisión |
| --- | --- | --- |
| Instalación Windows | [Burn][burn] encadena un único [MSI][msi]. MSI instala archivos, `PATH`, eventos y registra `GnXCore` con recuperación SCM como LocalSystem. | SCM en `Running` no es pipe listo ni preparación Linux. No sustituir MSI/SCM con shell; si la nueva entrega se limita a un guest preparado, la transacción Windows queda fuera. |
| Autorización y cuenta | [El pipe][pipe] es local y administrativo; el servidor autoriza al cliente por su token efectivo y el cliente contrasta la identidad del servidor con SCM. [Bootstrap][boot] crea o comprueba `gnxcoresvc` por SID, con inicio de servicio y sin login local/RDP; DPAPI y ACL protegen su contraseña. | LocalSystem no es el dueño de la distro: [ejecuta WSL con token/perfil dedicados][identity]. Ni UID root en Linux ni nombre de distro validan propiedad. No es aislamiento frente al administrador de Windows. |
| Preparación y versión | [Verificación][pkg] comprueba manifiesto, versión, rutas y hashes. El `rootfs.tar` inicial se importa desde un archivo Windows; después el payload se transmite por stdin de `tar` a WSL y se vuelve a verificar antes de aplicar. [El instalador Linux][install] aplica recursos fijos y usa Podman/systemd. | No se monta una carpeta de intercambio para entregar el payload. Actualizar no reimporta rootfs sobre una WSL existente. Conservar verificación y staging en la parte que se porte; definir origen de confianza separado del archivo recibido. |
| Runtime del nodo | `gnx-core.target` agrupa mesh, DNS, gateway y [compute][compute]. SCM, systemd y PVE gobiernan capas distintas. Compute, dentro de WSL, es un contenedor Podman privilegiado con `REQUIRE_KVM=N`; administra guests, no acredita KVM. | Estado del target no prueba salud de HTTPS, DNS, mesh o aplicación. No heredar la configuración privilegiada de compute en un workload. |
| Admisión y guest | [Admisión Rust][admission] limita entradas de texto a `.container`, `.network` bridge y `config/` (hasta 32 archivos, 48 KiB total, 16 KiB por archivo). [El despliegue][deploy] revalida, reserva VMID/recibo, crea guest no privilegiado por PVE y transfiere por stdin a `pct exec`. | Rechaza dispositivos, capacidades adicionales y operaciones arbitrarias del host. No es un validador completo de Quadlet ni asegura referencias de configuración antes de crear. No ofrece build OCI desde carpeta, recepción web ni actualización genérica de un guest existente. |
| Propiedad y fallos | [Contrato de despliegue][d-deploy]: SID, digest de entrada, VMID, descripción y flags; se conserva el fallo parcial. Recuperar una reserva exige constatar ausencia de guest, tareas y discos y confirmar; repetir una entrada idéntica completa no reinstala. | Diferenciar ausente, ajeno, parcial y desconocido. No adoptar por nombre, asignar otro VMID ni repetir una mutación por un timeout. Una unidad activa no acredita salud. |
| Acceso y PKI | [Gateway y PKI][arch] separan forward TCP loopback de Windows, terminación TLS de Caddy, CA/CRL y DNS dividido por mesh. Las rutas privadas son específicas del stack y contrastan identidad del guest. | Confianza en CA, ACL mesh y DNS externos requieren configuración/validación independiente. HTTP de CRL no implica que todos los clientes comprueben revocación. STUN UDP no cruza el forward TCP. |
| Update, desinstalación y recuperación | [Mantenimiento][uninstall] conserva WSL/VHD, cuenta, CA y datos en retirada normal. [Actualización][updates] usa un worker SCM, recibos y exclusión; la recreación explícita revalida SID/GUID/BasePath y vuelve a preparar una WSL nueva. | Desinstalar exige el servicio existente y no purga. Recrear el VHD propio elimina sus guests; continuar una preparación parcial no los restaura. `update`, retirada y reset no son nombres para una misma operación. |

## Qué aportan los stacks

| Stack histórico | Útil para el rediseño | No confundir con |
| --- | --- | --- |
| [Kestra][kestra] | Guest no privilegiado, dependencias nativas, datos separados y UI solo en loopback del guest. Es la referencia más próxima de un workload acotado. | Publicación remota, soporte de KVM o aceptación del producto. |
| [Servicios privados][priv] | Podman bridge, persistencia local, Pocket ID/OIDC, RustFS/S3 y NetBird; publicación fija tras registrar VMID/digest/MAC. | Alta humana concluida, CRUD S3, conectividad entre peers o un catálogo reutilizable. OIDC y S3 no son un canal administrativo. |
| [Kluster][kluster] | Ejemplo de perfil de propósito específico con su propia aceptación. | El guest genérico: usa LXC privilegiado, ajustes de kernel compartido y acceso acotado a `/dev/kmsg`; no otorga KVM. |
| [OpenUI][openui] y [Agent][agent] | Integraciones experimentales separadas del core; registran dependencias de ingress, modelo y almacenamiento. | Quetzal Runtime o una admisión genérica. Agent usa privilegio extra dentro de su guest para su escritorio; no se hereda. |
| [Conexión a VM104][vm104] | Ejemplo histórico de acceso SSH autenticado y fijado para un laboratorio. | Interfaz de despliegue LXC o transferencia general de usuarios. |

## Hallazgos que cambian el diseño

1. **Bloqueante: Quetzal Runtime no encaja en el LXC genérico actual.** Su [instalador][q-installer] comprueba Linux x86_64 y KVM; [`doctor`][q-doctor] abre `/dev/kvm`, y el [runtime de red][q-net] necesita TAP, forwarding y nftables. El LXC genérico no recibe KVM. Quadlet no cambia esa frontera. Probar Access dentro del LXC contra un host KVM separado, no habilitar privilegios para aparentar equivalencia.
2. **Alto: pérdida de estado si se equiparan payload, imagen y datos.** El VHD histórico puede contener guests y persistencia. Un LXC nuevo, un `podman load` o un bucket no restaura ni identidades ni snapshots de Quetzal. Backups y restauración se aceptan por separado antes de incorporar cualquier operación destructiva.
3. **Alto: no portar la frontera administrativa a una carpeta mutable o a HTTP.** El pipe y Rust resuelven autorización Windows, ownership y operaciones acotadas. Shell se limita a preparar un guest ya autorizado con configuración fija; no reemplaza esos controles. El [alcance de Access][q-access] distingue publicar un servicio concreto de publicar un plano de control.
4. **Medio: documentación y gates de entrega no son equivalentes.** [Empaquetado][pack] presenta comprobaciones OCI; la [preparación de CI][prep-ci] valida ZIP/configuración y el ID efectivo se comprueba al [aplicar con Podman][install]. No tomarlo por inspección independiente de plataforma/ID de cada archivo OCI. [Build][build] entrega a WiX el MSI verificado, pero eso no demuestra el ciclo Burn ni una extracción y comparación independiente del MSI desde el EXE final. Los hashes no sustituyen firma ni procedencia.
5. **Medio: no copiar promesas de actualización sin sus condiciones.** La [guía][updates] debe leerse junto al [worker][worker]: aplicar catálogo está condicionado a actualización conservadora no-resume con intención de arranque. Una preparación tras ausencia observada no es lo mismo que continuar un nodo parcial existente. El [plan de síntesis histórico][life] no es funcionalidad implementada.

[base]: https://github.com/mayas-alas/quetzalcoatl/tree/e4af9d76743e99d8588349f98803a14b89d3fa63
[ci]: https://github.com/mayas-alas/quetzalcoatl/actions/runs/47441369998
[burn]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/installer/bundle/Bundle.wxs#L2-L6
[msi]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/installer/Product.wxs#L23-L44
[pipe]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/apps/gnx/src/windows/pipe.rs#L29-L79
[boot]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/apps/gnx/src/windows/bootstrap.rs#L189-L353
[identity]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/apps/gnx/src/windows/identity.rs#L178-L299
[pkg]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/apps/gnx/src/package.rs#L26-L121
[install]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/scripts/install.run#L32-L83
[compute]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/config/quadlet/gnx-core-compute.container
[admission]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/apps/gnx/src/deployment.rs
[deploy]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/apps/gnx/src/windows/deploy.rs#L1144-L1294
[d-deploy]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/docs/deployment.md
[arch]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/architecture.md
[uninstall]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/docs/uninstall.md
[updates]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/docs/updates.md
[kestra]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/stacks/kestra/README.md
[priv]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/stacks/private-services/README.md
[kluster]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/stacks/kluster/README.md
[openui]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/stacks/openui/README.md
[agent]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/stacks/agent/README.md
[vm104]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/docs/connect-vm104.md
[pack]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/docs/packaging.md
[prep-ci]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/scripts/prepare-ci-payload.ps1
[build]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/scripts/build.ps1#L194-L229
[worker]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/apps/gnx/src/windows/product_update.rs#L1158-L1177
[life]: https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/docs/lifecycle.md
[quetzal]: https://github.com/mayas-alas/quetzal/tree/caa046c850361344fe6aa436bdb360164138bbbc
[q-runtime]: https://github.com/mayas-alas/quetzal/blob/caa046c850361344fe6aa436bdb360164138bbbc/apps/runtime/README.md
[q-installer]: https://github.com/mayas-alas/quetzal/blob/caa046c850361344fe6aa436bdb360164138bbbc/scripts/install.sh#L3-L22
[q-doctor]: https://github.com/mayas-alas/quetzal/blob/caa046c850361344fe6aa436bdb360164138bbbc/apps/runtime/src/doctor.rs
[q-net]: https://github.com/mayas-alas/quetzal/blob/caa046c850361344fe6aa436bdb360164138bbbc/apps/runtime/src/net.rs
[q-access]: https://github.com/mayas-alas/quetzal/blob/caa046c850361344fe6aa436bdb360164138bbbc/apps/access/README.md
