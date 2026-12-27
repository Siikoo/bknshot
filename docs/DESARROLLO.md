# Desarrollo de bknshot

## Arquitectura

Cada capa es un crate, así que el compilador impide que una dependencia apunte hacia fuera.

| Crate | Contiene | Depende de |
|---|---|---|
| `domain` | Geometría, estilos, anotaciones, documento con historial | nada |
| `application` | Sesión del editor, casos de uso y puertos (traits) | `domain` |
| `infrastructure` | Captura, portapapeles, disco, OCR, atajos, bandeja, motor de dibujo | `application` |
| `app` | Interfaz egui y composición de los puertos en `main.rs` | todas |

Un único motor (`infrastructure/src/render`) dibuja la vista previa, las miniaturas de los menús y
la imagen exportada: lo que se ve es lo que se guarda.

El mismo ejecutable funciona como dos procesos. El **residente** (`app/src/resident.rs`) solo tiene la
bandeja y los atajos y ocupa unos 14 MB. El de **interfaz** se abre al capturar y se cierra tras 10 s
sin nada abierto, porque el controlador gráfico ocupa más de 100 MB y no los devuelve de otra forma.
Se hablan con líneas de texto por la entrada y salida estándar (`application/src/command.rs`).

## Pruebas y herramientas

```
cargo test --workspace
cargo run -p bknshot --example preview -- <carpeta>   # interfaz en PNG, sin abrir ventanas
cargo run -p bknshot --example preview -- <carpeta> captura.png   # imágenes del README
cargo run -p bknshot --example icon                   # logotipo e icono desde assets/logo.jpg
```

Con la variable `BKNSHOT_INSTANCE=prueba` se puede abrir una compilación nueva junto a la que está en
uso, con sus propios ajustes. Los ajustes se guardan en `%APPDATA%\bknshot\config\settings.json`.

## Publicar una versión

1. Cambia `version` en `Cargo.toml`, compila para actualizar `Cargo.lock` y anota los cambios en
   `CHANGELOG.md`.
2. Sube los cambios y después la etiqueta: `git tag v0.1.0 && git push origin v0.1.0`.

GitHub Actions la prueba, la compila y publica el instalador, el ejecutable y `SHA256SUMS.txt`.

`instalador/crear.ps1` crea el instalador y el ejecutable en tu equipo y los deja en `dist`, sin rutas
personales dentro. Necesita Inno Setup 6.
