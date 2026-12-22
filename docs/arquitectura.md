# Arquitectura del nodo

[Índice](README.md) · [MVP](MVP.md) · [Datos y seguridad](datos-y-seguridad.md)

**Diseño propuesto.** El MVP mantiene las fronteras del nodo completo y reduce el número de perfiles, servicios y formas de aplicar cambios.

```mermaid
flowchart LR
    Admin[Operador Windows] -->|CLI y pipe local| Host[SCM / servicio administrativo]
    Host -->|Cuenta y registro propios| WSL[WSL2 Debian 13]
    Admin -->|HTTPS local| Caddy[Caddy en WSL]
    WSL --> Caddy
    WSL --> PVE[Imagen propia Proxmox]
    PVE --> LXC[LXC no privilegiado Debian 13]
    Caddy -->|Upstream verificado| LXC
    LXC --> Runtime[Quetzal Runtime / systemd]
    LXC --> Access[Quetzal Access / Quadlet]
    Runtime -->|KVM y red| VM[MicroVMs]
```

| Frontera | Responsabilidad que conservamos | Lo que no implica |
| --- | --- | --- |
| Windows | Burn/MSI administra instalación; SCM supervisa el servicio. El pipe autentica ambos extremos y la WSL usa cuenta y perfil dedicados. | HTTP no administra Windows. No se apropia una WSL por nombre ni se retira estado ajeno. |
| WSL | systemd y Quadlets operan Caddy y la imagen propia de Proxmox; el nodo conserva identidad, PKI y almacenamiento. | Instalar userspace Debian no cambia el kernel WSL ni vuelve soportado cualquier perfil PVE. |
| PVE y guest | PVE crea el LXC no privilegiado con propiedad observable. El guest corre su propio Podman y systemd. | La base histórica no pasa KVM al guest. Un LXC privilegiado para una demo no valida el perfil beta. |
| Quetzal | Runtime usa las unidades nativas y mantiene sesiones; Access usa un Quadlet separado sin dispositivos del Runtime. | Access no es VPN de dispositivo ni reemplaza Runtime. Un Quadlet no confiere KVM o TAP. |
| Red | Caddy publica en loopback, verifica el backend y conserva el origen y WebSocket necesarios. | Compartir un visor no publica API/MCP/CDP ni concede egress. |

El requisito de Runtime dentro del LXC no se da por resuelto; hay que comprobar KVM, red y disco desde el entorno de ejecución exacto. Un Runtime externo sería otro diseño, no aceptación del MVP.
