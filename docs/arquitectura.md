# Arquitectura objetivo

[Índice](README.md) · [Auditoría histórica](auditoria.md) · [Plan](plan.md)

**Propuesta, no implementación.** Quetzalcóatl orquesta las fronteras del nodo; Quetzal conserva sus binarios, protocolo y ciclo de publicación. La primera implementación que se evalúa es **configuración declarativa y shell fijo** en un LXC ya provisionado, no un reemplazo línea por línea de GnX Core.

```mermaid
flowchart LR
    Admin[Operador autorizado] --> Host[Plano administrativo del host]
    Host --> Guest[LXC no privilegiado]
    Guest --> Units[systemd / Podman Quadlets]
    Units --> Access[Quetzal Access o publicador existente]
    Access -->|Ruta privada autorizada| Runtime[Quetzal Runtime en Linux x86_64 con KVM]
    Runtime --> Sessions[MicroVMs y almacenamiento de sesiones]
```

| Frontera | Propietario | Contrato mínimo |
| --- | --- | --- |
| Host Windows, cuando se use la plataforma histórica | Administración Windows y mecanismos nativos | Cuenta no humana y dedicada para la WSL2 de servicio, separada de la WSL personal; verificar SID/GUID/ruta. Instalación MSI/Burn y operación SCM siguen siendo capacidades históricas, no se reimplementan en shell. En Linux nativo el piloto no requiere WSL ni cuenta Windows. |
| PVE/LXC | Administrador de esa plataforma | Crear el LXC no privilegiado, aplicar recursos y red explícitos, mantener propiedad y evidencia de cambios. No requiere adoptar un guest ni ampliar permisos con el perfil Kluster. |
| Workload | systemd, Podman y su Quadlet en el LXC | Instalar artefactos de Quetzal existentes verificando procedencia e integridad; aplicar configuración de un servicio fijo y no meter credenciales en las unidades. El proceso de shell finaliza; la unidad nativa mantiene el servicio. Sin socket de motor del host, dispositivos arbitrarios ni supervisor paralelo. |
| Runtime y estado de sesiones | Quetzal, en un host Linux x86_64 con KVM habilitado y autorizado | Usar su paquete y servicio nativos. Runtime administra Firecracker, TAP, firewall y almacenamiento. No poner al LXC genérico a operar microVMs ni trasladar ahí sus discos. |
| Acceso remoto | Operador de la ruta privada | Publicar solo el servicio aprobado, con identidad y confianza verificadas. API del panel, visor noVNC, MCP/CDP y egress de la microVM son superficies distintas. El visor compartido no entrega el token de administración. |

## Mantener, simplificar o excluir

- **Mantener:** instalación verificada y de origen explícito, propiedad antes de mutar, identidad dedicada donde corresponda, recibos verificables de operaciones con efectos, intención de parada, TLS con verificación, datos fuera de configuración y diagnóstico nativo. Preservar invariantes aunque no se preserve cada aplicación.
- **Simplificar:** un perfil conocido de guest y un recorrido de configuración aprobado. systemd/Quadlets para convergencia nativa y reinicio; no duplicar logs, healthchecks, orquestación o máquina de estados genéricos. El shell aplica archivos propios de forma repetible; el administrador mantiene el lifecycle del LXC fuera del guest.
- **Excluir del primer corte ejecutable:** un nuevo MSI/Burn, reemplazo del pipe, nuevos protocolos de transferencia, onboarding OIDC automático, mesh o CA por defecto, Kubernetes, stacks de demo, build de imágenes web, catálogo de updates, reset/purga automática, acceso root remoto y exposición de puertos sin autorización. La compatibilidad con un host Windows históricamente instalado debe evaluarse como integración separada.

Si el único host disponible es la WSL/PVE histórica, el piloto queda limitado a **Access** u otra función de cliente contra un Runtime externo. Ejecutar Runtime dentro de otra frontera exigiría una decisión y pruebas de KVM, TAP y red específicas; no se incluye como modo alternativo tácito.
