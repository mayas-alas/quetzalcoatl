# Datos, secretos y transferencias

[Índice](README.md) · [Arquitectura objetivo](arquitectura.md) · [Auditoría](auditoria.md)

## Separar flujos y autoridades

| Flujo | Recorrido histórico | Contrato propuesto |
| --- | --- | --- |
| Instalador / payload offline | MSI/Burn instala archivos de Windows y el servicio verifica el paquete. Rootfs inicial por importación WSL; resto por tar/stdin y staging local verificado. | Fuente y versión explícitas; manifiesto de confianza o firma aguas arriba cuando exista; rechazar bytes, enlaces o paths fuera de lo esperado. Verificar antes de aplicar; no tratar un hash descargado del mismo origen no confiable como autenticidad. |
| Configuración del guest | CLI administrativa lee texto; pipe local transmite bytes y valida antes de orquestar; `pct exec` entrega a operaciones fijas de guest. | Solo configuración declarada desde un origen administrativo de confianza. Reemplazo atómico cuando corresponda, paths propios, permisos restrictivos y sin scripts arbitrarios aportados por usuarios. No se implementa recepción web. |
| Imágenes OCI y binarios | Seed offline del núcleo y pulls de registros para workloads; hay perfiles específicos con registro local. | Fijar versión/digest y comprobar arquitectura. Seleccionar explícitamente offline o registro autorizado antes de la instalación. Transferir artefactos no autoriza arranque, publicación o actualización automática. |
| Secretos de plataforma | DPAPI y ACL para la cuenta Windows; `stdin` y archivos Linux protegidos para otras credenciales; certificados de CA y claves privadas separados. | Secretos fuera de Git, imágenes, argv, URLs y logs. Credenciales de aplicación limitadas al uso que las necesita. La contraseña de VNC, el token de administración, el material mesh y la cuenta Windows no son intercambiables. No copiar una identidad enrolada a otro nodo. |
| Sesiones y datos de trabajo | Quetzal mantiene discos/snapshots y su política de salida en Runtime; noVNC es interacción remota. RustFS/S3 es una interfaz de objetos de otro stack. | Mantener datos de sesión en Runtime; no montar el VHD/FS del host dentro del LXC. Cualquier intercambio de archivos de usuario es una capacidad separada y no aprobada aquí: requiere identidad, rutas o prefijos permitidos, límites de tamaño, registro sin contenido, retención y revocación. NoVNC o un túnel no equivalen a esa capacidad. |
| Publicación y salida | Gateway histórico verifica TLS del backend; mesh/DNS controla descubrimiento y alcance; Quetzal tiene autenticación/API y egress por sesión. | No heredar forwards ciegamente. Si se publica noVNC, usar su camino autorizado; si se publica el panel, tratarlo como control administrativo, preservar `Host` y WebSocket y verificar TLS. Comprobar el rechazo desde fuera del alcance. El acceso privado no cambia el egress de la microVM. |

## Estado y continuidad

- **Configuración reproducible:** archivos de setup, versiones/digests y política; puede revisarse en Git sin valores de credenciales. Estar en un manifiesto no demuestra que se aplicó.
- **Identidad privada:** claves, CA privada, estado mesh, registro WSL y credenciales propias; guardar en superficies protegidas y con ownership observable. Distribuir únicamente certificados públicos por un canal de confianza verificado, cuando se requiera.
- **Datos persistentes:** volúmenes de aplicaciones, discos de sesiones y snapshots requieren inventario, backup y restauración probada en un destino autorizado. Reinstalar una unidad o restaurar una imagen no recupera estos datos.
- **Evidencia:** registrar versión/digest, identidad del recurso, operación, resultado y datos preservados sin capturar secretos. Resultado desconocido no es éxito ni permiso para repetir una mutación. Desinstalar normal, restaurar y destruir deben ser autorizaciones distintas.

No se promete aislamiento del administrador del host ni cifrado en reposo implícito. Las políticas de acceso, almacenamiento, backup y alarma se aceptan en las fronteras reales de la instalación.
