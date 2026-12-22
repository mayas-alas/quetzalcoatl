# Plan y criterios de aceptación

[Índice](README.md) · [Arquitectura objetivo](arquitectura.md) · [Datos y seguridad](datos-y-seguridad.md)

| Fase | Entrega | Señal de cierre |
| --- | --- | --- |
| 0 · Documentación | `main` con Markdown y HTML estático; rama `legacy` en la revisión 0.0.43 y puntas de trabajo preservadas por tags. | Árbol y enlaces verificables; nada de runtime, instaladores ni workflows en `main`. Los PR históricos mantenidos abiertos son excepciones de archivo, no entradas al `main` documental. |
| 1 · Compatibilidad del lab | Inventario aprobado: LXC no privilegiado, versión de PVE, Podman/Quadlet y systemd, arquitectura del guest y ruta privada. Un Runtime existente en Linux x86_64 con KVM aparte. | Observar con mecanismos nativos los requisitos del guest y del host por separado. No añadir KVM/capacidades al LXC ni tocar un nodo existente para obtener un resultado favorable. Si no hay Runtime externo, documentar el bloqueo. |
| 2 · Setup reproducible | Revisar una propuesta concreta de config/Quadlet y script fijo para que el LXC opere como cliente o publicador autorizado. Obtener el artefacto exacto de Quetzal sin fork ni recompilación en el guest. | Instalación nueva y segunda aplicación sin duplicar unidades ni sobrescribir secretos/datos; rechazo de artefacto incorrecto y de recurso ajeno. systemd registra fallos y respeta parada explícita. No ampliar a una segunda aplicación por conveniencia. |
| 3 · Acceso y conservación | Prueba coordinada entre el Runtime KVM y el LXC, más un operador autorizado. | Probar el servicio esperado, el rechazo sin autorización y la retirada verificable; si el piloto comparte escritorio, abrir dos sesiones independientes y revocar una sin afectar la otra. Comprobar reinicio/rollback declarados y restaurar datos sintéticos con backup en entorno aislado. Ningún servicio administrativo queda expuesto accidentalmente. |
| 4 · Decisión de producto | Comparar el recorrido probado con el core histórico y aprobar alcance expandido o mantener lo excluido. | Evidencia por revisión, artefacto, entorno y frontera; distinguir fuentes, build, paquete, instalado, aplicado y aceptado. Cualquier entrega binaria o migración tiene su propio PR, aprobación y verificación. |

## Qué no entra automáticamente

Nada de instalar en el host actual, publicar Pages o releases, adquirir una identidad nueva en mesh, migrar VHD/guests ni eliminar datos. No trasladar líneas de Rust a shell para conservar funciones que no necesita el recorrido aprobado. Si una capacidad fuera necesaria (por ejemplo, instalar Windows en equipos limpios o actualizar LXC existentes), precisar su dueño y aceptación antes de implementar.

El objetivo de la primera prueba es acotar **una** operación útil y su límite, no demostrar paridad completa con GnX Core ni convertir Quetzal Access en una VPN de dispositivo.
