# Matriz

Una barra y unos paneles para Windows 11, dibujados con puntos: tarjetas de grafito, tipografía de matriz, blanco y un solo naranja.

![Paneles de Matriz, con datos de ejemplo](docs/images/matriz.png)
![La barra](docs/images/barra.png)
![Los fondos animados](docs/images/fondos.png)

**Matriz es una versión modificada de [Smooth](https://github.com/fursonek/smooth), de fursonek y sus colaboradores.** El
programa es suyo; aquí cambia sobre todo el aspecto. Todo lo que sabe hacer está en su [guía original](docs/SMOOTH.md).

## Qué cambia

- Alfabeto de puntos propio (5×7, con acentos) para horas, cifras y títulos. El resto va en Cascadia Mono.
- Anillos, barras de progreso, gráficas y nivel de la música hechos de puntos.
- Paleta de grafito que no depende del fondo de pantalla. El acento es `#ff3d14` y se cambia en *Configuración → Apariencia*.
- Iconos de aplicaciones y del tiempo sin color. Los de aplicaciones se pueden devolver a su color en el mismo sitio.
- Cada panel de la barra lleva el número de su posición.
- La música tiene su propio elemento en la barra, con su panel. El saludo ya no está: el panel de inicio se abre desde el reloj.
- Un campo de búsqueda para la barra, como el de Windows. Viene apagado y se enciende en *Configuración → Barra*.
- Todos los elementos de la barra miden lo mismo. El volumen y los avisos salen junto a ella, sin mover nada.
- Veintidós fondos de escritorio animados hechos de puntos, en *Configuración → Fondo de pantalla*: un saludo con tu nombre que cambia
  con la hora y el idioma, reloj, despertador, tocadiscos (gira con tu música), año, olas, lluvia, la Tierra (con tu país resaltado), la Luna, Marte, la Sagrada Familia, la torre Eiffel, el Coliseo, el Big Ben (da la hora), la Estatua de la Libertad, Giza, el monte Fuji, un bosque de noche, una ciudad cyberpunk, una tortuga gigante que camina con un pueblo encima, una ventana con el tiempo de tu ciudad y relieve. Cada pantalla puede tener el suyo. Se paran cuando una ventana los tapa.
- Interfaz también en catalán.
- Nombre, icono y carpeta de datos propios (`%LOCALAPPDATA%\Matriz`). Las actualizaciones vienen apagadas.

## Probarlo

Hace falta [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio.

```powershell
cargo build -p smooth-shell --profile fast
target\fast\matriz.exe --try
```

`--try` lo abre junto a la barra de Windows sin cambiar nada; `--quit` lo cierra. No conviene tener Smooth y Matriz abiertos a la
vez como barra principal: los dos ocultan la de Windows.

Para ver una pantalla sin abrir el programa: `matriz.exe --render home salida.png es`; un fondo es `wall-greeting`, `wall-earth`…

## Traer novedades de Smooth

```powershell
git remote add upstream https://github.com/fursonek/smooth
git fetch upstream
git merge upstream/main
```

## Licencia

GPL-3.0, como el original: ver [LICENSE](LICENSE). Modificado desde Smooth 0.6.0 en diciembre de 2026.
