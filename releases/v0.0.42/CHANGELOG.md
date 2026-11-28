# GnX Core 0.0.42

- Añade `gnx deploy --stack preview`: UI GNX y Memos privado en un único LXC propio no privilegiado, con plantilla y carga offline verificadas del instalador, recibos y publicación por la CA/DNS/Caddy existentes. Repetir conserva el CT y notas; aceptación de instalación limpia, upgrade y HTTPS pendiente de la candidata exacta.

- Añade `gnx deploy --stack kestra`: Kestra 2.0.11 y PostgreSQL 16.16 mediante Quadlets en un LXC no privilegiado, con imágenes fijadas por digest, credenciales persistentes y UI solo en loopback del guest.
- Conserva configuración y recibos mediante las fronteras Rust existentes; sin socket del host ni activación al instalar el producto. Empaquetado no acredita aceptación runtime.
