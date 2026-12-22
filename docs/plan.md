# Plan y criterios de aceptación

[Índice](README.md) · [Contrato MVP](MVP.md) · [Registro de capacidades](CAPACIDADES.md)

| Orden | Resultado esperado |
| --- | --- |
| B0 · Viabilidad | Observar Windows/WSL, PVE propio y LXC no privilegiado con KVM/TAP/firewall/disco; arrancar un escritorio antes de empaquetar. Si falla, esa topología no va a release. |
| B1 · Artefactos | Fijar, construir e inspeccionar la entrega offline, las raíces e imágenes, y verificar el layout, identidad y firma de los instaladores. |
| B2 · Nodo offline | Probar Windows limpio con prerrequisitos preparados, red exterior cortada, identidad dedicada, pipe administrativo y HTTPS local. |
| B3 · Stack real | Probar dos escritorios independientes, salida acotada, retirada del acceso y estado recuperable en el guest real. |
| B4 · Ciclo de vida | Probar reinicio, reinstalación, upgrade manual, retirada conservadora y restauración sin perder identidad o estado. |
| B5 · Publicación | Vincular las pruebas a los bytes exactos y marcar Latest solo después de aceptar el candidato. |

Pages es una entrega independiente: publicar este diseño no autoriza un build o instalación del producto, no habilita una descarga y no cambia Latest. No restablecer el runtime completo ni sus demos al implementar un criterio.
