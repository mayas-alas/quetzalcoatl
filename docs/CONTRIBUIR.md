# Contribuir a Quetzalcóatl

[Índice](README.md) · [Plan](plan.md)

## Ramas y PR

Adoptamos el [flujo de Quetzal](https://github.com/mayas-alas/quetzal/blob/caa046c850361344fe6aa436bdb360164138bbbc/CONTRIBUITE.md): **`main` es la única rama activa permanente**. `legacy` es una rama de archivo inmutable, no una base para cambios nuevos. Los borradores históricos [#4](https://github.com/mayas-alas/quetzalcoatl/pull/4) y [#5](https://github.com/mayas-alas/quetzalcoatl/pull/5) conservan sus ramas; no se fusionan contra el árbol documental.

| Prefijo | Trabajo |
| --- | --- |
| `docs/` | Revisión de Markdown o HTML. |
| `feat/`, `fix/` | Capacidad aprobada o corrección; no habilitan runtime en el corte documental. |
| `refactor/`, `perf/`, `test/` | Reorganización, rendimiento o evidencia automatizada, respectivamente. |
| `ci/`, `chore/` | Automatización o mantenimiento aprobado. |
| `release/` | Preparación temporal de una entrega aprobada, con versión completa sin `v`. No aplica todavía. |

Nombres cortos con minúsculas, números y guiones. Abrir una rama desde `origin/main` actualizado; un objetivo por PR. Indicar qué se conserva, qué cambia y cómo se comprobó. Usar squash; retirar ramas integradas y podar referencias después. No forzar `main` ni `legacy`. No borrar ramas con PR o trabajo local sin respaldo y decisión explícita. Estos son controles del flujo; la comprobación de nombres y de release del repo Quetzal no se copia como CI a este `main`.

```sh
git fetch --prune origin
git switch --no-track -c docs/criterios-lxc origin/main
```

## Contrato de documentación

- `docs/README.md` es el índice de GitHub; `docs/index.html` es la entrada estática local. Enlaces relativos a documentos del proyecto y fuentes técnicas vinculadas a revisiones auditadas.
- Markdown mantiene el contenido canónico. HTML muestra el mapa de revisión, no una segunda copia de la auditoría ni una interfaz administrativa. No requiere JavaScript, build ni dependencias remotas.
- Antes de integrar, comprobar que el árbol contiene solo `.md` y `.html` bajo `docs/`, que los enlaces locales resuelven y que el HTML puede abrirse en escritorio y móvil. Distinguir observaciones y propuestas. No construir ni instalar el producto para un PR documental.
- No añadir código, binarios, scripts o workflows hasta que se apruebe el siguiente corte. No publicar credenciales, información de instancias reales ni evidencias con datos privados.

## Archivo y recuperación del código

`legacy` conserva el árbol de [0.0.43](https://github.com/mayas-alas/quetzalcoatl/tree/e4af9d76743e99d8588349f98803a14b89d3fa63). Los tags `archive/pre-docs/<rama-anterior>` conservan las puntas exactas de las siete ramas auxiliares, incluso si no eran ancestros de `main`. Los tags de archivo no son releases. No se reescribió la historia: mantener `legacy` y tags preserva también acceso al código y binarios históricos.

```sh
git fetch origin legacy --tags
git show origin/legacy:architecture.md
git show archive/pre-docs/feat/kluster-service:stacks/kluster/README.md
```
