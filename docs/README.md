# Quetzalcóatl

Documentación para rediseñar el nodo privado que prepara y opera servicios con Podman y systemd. El objetivo del primer corte es conservar los contratos útiles de GnX Core y decidir qué parte de Quetzal puede ejecutarse dentro de un LXC no privilegiado.

**Este `main` no instala ni ejecuta nada.** El código, instalador, workflows y notas de GnX Core 0.0.43 están en [`legacy`](https://github.com/mayas-alas/quetzalcoatl/tree/legacy). Quetzal Runtime y Quetzal Access siguen en su [repositorio propio](https://github.com/mayas-alas/quetzal). No hay una versión nueva de ninguno de los dos productos por este corte.

| Documento | Qué responde |
| --- | --- |
| [Auditoría del core](auditoria.md) | Qué existe, qué evidencia lo respalda y qué no está demostrado. |
| [Arquitectura objetivo](arquitectura.md) | Qué queda en el host, qué entra en LXC y dónde corre Quetzal Runtime. |
| [Datos, secretos y transferencias](datos-y-seguridad.md) | Quién puede entregar qué, por qué canal y con qué persistencia. |
| [Plan de implementación y aceptación](plan.md) | Qué hacer primero, qué no entra y cómo comprobar cada frontera. |
| [Contribuir](CONTRIBUIR.md) | Ramas, revisión, estructura y tratamiento de `legacy`. |
| [Índice HTML](index.html) | Vista estática del mapa de revisión. Abrir el archivo desde un checkout, o descargar `docs/` completo. GitHub no ejecuta el HTML en la vista de código. |

Para revisar sin clonar, abre los Markdown desde [`docs/` en GitHub](https://github.com/mayas-alas/quetzalcoatl/tree/main/docs). No se publica en Pages en este corte. La [licencia del código histórico](https://github.com/mayas-alas/quetzalcoatl/blob/e4af9d76743e99d8588349f98803a14b89d3fa63/LICENSE) se conserva con el código.
