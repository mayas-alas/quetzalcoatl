# Quetzalcóatl

Nodo privado para operar Quetzal desde Windows. El proyecto conserva la instalación Windows, el control local privilegiado, una WSL2 dedicada, HTTPS administrado y workloads con Quadlets. El MVP reduce eso a Debian 13, Proxmox en WSL y un solo stack Quetzal en LXC. No hay instalador beta aceptado: **KVM dentro del LXC sigue siendo bloqueante**.

| Leer | Para qué |
| --- | --- |
| [Proyecto 360° en GitHub Pages](https://mayas-alas.github.io/quetzalcoatl/) | Recorrido visual, inventario filtrable, arquitectura por capas y gates de entrega. |
| [MVP](MVP.md) | Contrato de construcción, controles, pruebas y publicación. |
| [Registro de capacidades](CAPACIDADES.md) | Inventario amplio de 0.0.43, las dependencias Quetzal y su disposición. |
| [Arquitectura](arquitectura.md) · [Datos y seguridad](datos-y-seguridad.md) | Fronteras y responsabilidades de cada capa. |
| [Plan](plan.md) · [Contribuir](CONTRIBUIR.md) | Orden de trabajo, verificación, exportación local y ramas. |
| [Auditoría anterior](auditoria.md) | Resultado de la revisión estática que precedió al diseño. No se distribuye en Pages. |

## Ver el sitio sin conexión

```sh
python docs/local/build.py --export sitio-quetzalcoatl
```

La ruta de salida debe ser nueva. Abre `sitio-quetzalcoatl/index.html`. No requiere servidor, CDN, acceso al código histórico ni conexión con `app.gnx`. El exportador valida y genera el mismo conjunto de HTML/CSS/JS que usa Pages.
