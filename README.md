# Matrix

Una barra y unos paneles para Windows 11, dibujados con puntos: tarjetas de grafito, tipografía de matriz, blanco y un solo naranja.

![Paneles de Matrix, con datos de ejemplo](docs/images/matrix.png)
![La barra](docs/images/barra.png)
![La barra completa](docs/images/barra-completa.png)
![Los fondos animados](docs/images/fondos.png)
![Un puente que cruza de una pantalla a otra](docs/images/puente.png)

## Qué tiene

- Alfabeto de puntos propio (5×7, con acentos) para horas, cifras y títulos. El resto va en Cascadia Mono.
- Anillos, barras de progreso, gráficas y nivel de la música hechos de puntos.
- Paleta de grafito que no depende del fondo de pantalla. El acento es `#ff3d14` y se cambia en *Ajustes → Apariencia*.
- Iconos de aplicaciones y del tiempo sin color. Los de aplicaciones se pueden devolver a su color en el mismo sitio.
- La música, el temporizador y el portapapeles tienen cada uno su elemento en la barra, con su panel. El reloj abre el mes entero, con tus eventos, pendientes y notificaciones.
- Un campo de búsqueda para la barra, como el de Windows: escribes en ella y los resultados salen encima. Viene apagado y se enciende en *Ajustes → Barra*.
- Con Spotify sonando, el panel de la música muestra tus listas, tu biblioteca y una búsqueda; un clic y suena. Requiere Spotify Premium.
- Un elemento para Discord: tu foto, dos botones para silenciar el micrófono o ensordecerte y, en un canal de voz, unos puntos que se mueven cuando se te oye. Viene apagado.
- La barra flota en elementos sueltos o, si lo prefieres, va de lado a lado como la de Windows. Se elige en *Ajustes → Barra*.
- Todos los elementos de la barra miden lo mismo. El volumen y los avisos salen junto a ella, sin mover nada.
- Las ventanas se pegan: suelta una junto a otra y se colocan a la par, unidas por un borde líquido. La línea que las separa las redimensiona a la vez, y se mueven y minimizan juntas; con *Alt* se saca una. Se apaga en *Ajustes → General*.
- Diecisiete fondos de escritorio animados hechos de puntos, en *Ajustes → Fondo de pantalla*: un saludo con tu nombre que cambia
  con la hora y el idioma, reloj, reloj de agujas, tocadiscos (gira con tu música), año, olas, lluvia, lluvia de código, la Tierra (con tu país resaltado), la Luna, Marte, la Sagrada Familia, el monte Fuji, un puente colgante, una ciudad cyberpunk, un faro en un acantilado sobre el mar y relieve. Cada pantalla puede tener el suyo, o uno solo puede extenderse por todas: el puente está pensado para dos. Se paran cuando una ventana los tapa.
- Interfaz en 17 idiomas, también en catalán.
- Tus datos se quedan en `%LOCALAPPDATA%\Matrix`. Las actualizaciones vienen apagadas.

## Instalarlo

En Windows 11: abre `Instalar Matrix.exe` y sigue los tres pasos. Es `matrix.exe` con otro nombre; cualquiera que empiece por *Instalar* hace que se instale. Se quita desde *Configuración → Aplicaciones*, como cualquier otra, y la barra de Windows vuelve.

## Conectar Spotify y Discord

Es opcional. Cada persona usa su propia aplicación, gratuita, así que nadie tiene que dar de alta a nadie. En *Ajustes → Conexiones*:

1. **Crea tu aplicación** abre la web de Spotify o de Discord.
2. Pega allí la **dirección de redirección**. En Spotify marca *Web API*; en Discord, activa *Public Client* dentro de *OAuth2*.
3. Copia el **Client ID** en Matrix y pulsa **Conectar**. El *Client Secret* no hace falta: no lo pongas en ningún sitio.

El permiso se guarda cifrado en tu PC y Matrix solo habla con Spotify y con Discord.

## Probarlo

Hace falta [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio.

```powershell
cargo build -p smooth-shell --profile fast
target\fast\matrix.exe --try
```

`--try` lo abre junto a la barra de Windows sin cambiar nada; `--quit` lo cierra.

Para ver una pantalla sin abrir el programa: `matrix.exe --render home salida.png es`; un fondo es `wall-greeting`, `wall-earth`…

## Licencia

GPL-3.0: ver [LICENSE](LICENSE). Basado en [Smooth](https://github.com/fursonek/smooth) 0.6.0, de fursonek y colaboradores, y modificado desde diciembre de 2026.
