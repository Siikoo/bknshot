<div align="center">

<img src="crates/infrastructure/assets/logo.png" width="180" alt="Logotipo de bknshot">

# bknshot

**Capturas de pantalla para Windows con anotaciones cuidadas y personalizables.**<br>
Todo es local: sin subidas, sin cuentas y sin telemetría.

[![Compilar](https://github.com/Siikoo/bknshot/actions/workflows/build.yml/badge.svg)](https://github.com/Siikoo/bknshot/actions/workflows/build.yml)
[![Versión](https://img.shields.io/github/v/release/Siikoo/bknshot?label=versi%C3%B3n)](https://github.com/Siikoo/bknshot/releases/latest)
[![Licencia MIT](https://img.shields.io/badge/licencia-MIT-blue)](LICENSE)

### [Descargar para Windows](https://github.com/Siikoo/bknshot/releases/latest/download/bknshot-instalador.exe)

</div>

![Editor con una captura anotada](docs/editor.jpg)

## Características

- **Flechas a tu gusto:** cuerpo, punta, cola, grosor, contorno y sombra, con estilos que se guardan.
- **Anotaciones editables:** formas, lápiz, marcador, texto, pasos numerados, iconos, desenfoque,
  pixelado y foco. Se pueden mover y cambiar en cualquier momento.
- **Todos los monitores a la vez,** aunque tengan escalas distintas.
- **Copiar el texto de una imagen** con el reconocimiento de Windows, sin conexión.
- **Marco con fondo** para presentar la captura.
- **Ligero:** unos 14 MB de memoria en reposo.

![Formas de flecha](docs/flechas.jpg)

## Instalación

Windows 10 u 11 de 64 bits. En [Releases](https://github.com/Siikoo/bknshot/releases/latest):

| Archivo | Para qué |
|---|---|
| `bknshot-instalador.exe` | Instala para tu usuario, sin permisos de administrador |
| `bknshot.exe` | Portátil: se abre sin instalar |
| `SHA256SUMS.txt` | Sumas para comprobar las descargas |

El programa no tiene firma digital, así que Windows puede mostrar «Windows protegió su PC». Se
continúa con *Más información* → *Ejecutar de todas formas*.

<details>
<summary>Comprobar la descarga con SHA256</summary>

En PowerShell, desde la carpeta de descarga:

```powershell
Get-FileHash .\bknshot-instalador.exe -Algorithm SHA256
```

El resultado debe coincidir con la línea de ese archivo en `SHA256SUMS.txt`, sin importar mayúsculas.

</details>

## Uso

bknshot vive en la bandeja del sistema: clic izquierdo para capturar, clic derecho para el menú.

![Pantalla al empezar una captura](docs/inicio.jpg)

| Atajo global (configurable) | Acción |
|---|---|
| `Impr Pant` | Capturar zona |
| `Mayús + Impr Pant` | Guardar la pantalla completa |
| `Ctrl + Impr Pant` | Repetir la última zona |

Abrir el ejecutable por segunda vez también inicia una captura.

## Si `Impr Pant` abre otro programa

El instalador trae marcada la casilla **Usar Impr Pant para bknshot**. Si la tecla la sigue teniendo
Recortes o Lightshot, bknshot lo avisa en Ajustes. Con otros programas avisa de que el atajo está
ocupado. En cualquier caso se puede elegir otro atajo.

### Se abre la herramienta Recortes

Windows 11 lo hace por defecto. En Ajustes de bknshot, pulsa **Usar Impr Pant para bknshot**. Si
Recortes se sigue abriendo, cierra sesión y vuelve a entrar. Al desinstalar, Windows recupera su
comportamiento por defecto.

La versión portátil no tiene desinstalador. Para devolverle la tecla a Recortes, activa en la
configuración de Windows **Usar la tecla Imprimir pantalla para abrir la captura de pantalla**: está
en *Bluetooth y dispositivos* → *Teclado* o en *Accesibilidad* → *Teclado*, según la versión.

<img src="docs/ayuda-recortes.png" width="600" alt="Aviso de bknshot con el botón para usar Impr Pant">

### Se abre Lightshot

Desmarcar sus atajos puede no bastar. Lo recomendable es desinstalarlo desde *Configuración* →
*Aplicaciones*. Si prefieres conservarlo, elige otro atajo para bknshot.

<img src="docs/ayuda-lightshot.png" width="600" alt="Aviso de bknshot que recomienda desinstalar Lightshot">

### En el editor

| Tecla | Acción | Tecla | Acción |
|---|---|---|---|
| `V` | Seleccionar y mover | `Ctrl+C` / `Intro` | Copiar |
| `A` `L` | Flecha, línea | `Ctrl+S` | Guardar |
| `R` `E` | Rectángulo, elipse | `Ctrl+Mayús+S` | Guardar como |
| `P` `M` | Lápiz, marcador | `Ctrl+T` | Copiar el texto (OCR) |
| `T` | Texto (doble clic para editar) | `Ctrl+P` | Imprimir |
| `N` `I` | Pasos numerados, iconos | `Ctrl+Z` / `Ctrl+Y` | Deshacer, rehacer |
| `B` `X` | Desenfocar, pixelar | `Ctrl+D` / `Supr` | Duplicar, eliminar |
| `F` | Foco | | |

`Mayús` restringe ángulos y proporciones, la rueda cambia el tamaño, las flechas del teclado mueven
la zona y `Esc` retrocede un paso.

La captura cubre todos los monitores a la vez, aunque tengan escalas distintas. Al elegir la zona:

- Arrastra donde quieras. Cerca del borde de un monitor, la zona se pega a él.
- `Ctrl+A` elige el monitor bajo el puntero; si lo repites, todos.
- `Ctrl` + clic elige una ventana.
- Con la lupa activada en Ajustes (viene desactivada), `C` copia el color bajo el puntero.

Los avisos pueden ser los de Windows, unos propios más discretos o ninguno (Ajustes → Sistema). Los
errores se muestran siempre.

> Para ocultar contraseñas o datos sensibles usa un rectángulo con relleno sólido. El desenfoque y
> el pixelado de texto se pueden llegar a revertir.

## Compatibilidad

- Windows 10 u 11 de 64 bits. El ejecutable no necesita instalar nada más.
- Los monitores se detectan en cada captura: cuántos hay, su posición, su giro y su escala.
- Prueba tres motores gráficos y se queda con el primero que funcione: OpenGL, DirectX 12 y dibujo
  por procesador. `BKNSHOT_SKIP_GRAPHICS=opengl` salta uno que dé problemas.
- El dibujo por procesador es solo un último recurso: funciona, pero responde con lentitud,
  sobre todo con varios monitores.
- Si el escritorio completo supera el tamaño máximo de textura de la tarjeta (16384 píxeles de ancho
  en casi todas), se captura solo el monitor donde está el puntero.

## Desarrollo

Con [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio:

```
cargo run --release
```

La arquitectura, las pruebas y cómo publicar una versión están en
[docs/DESARROLLO.md](docs/DESARROLLO.md). Los cambios de cada versión, en [CHANGELOG.md](CHANGELOG.md).

## Licencia

[MIT](LICENSE)
