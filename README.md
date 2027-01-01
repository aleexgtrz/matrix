# Matrix

Una barra, unos paneles y unos fondos animados para Windows 11, dibujados con puntos.

> [!IMPORTANT]
> **Matrix es un fork de [Smooth](https://github.com/fursonek/smooth), de [fursonek](https://github.com/fursonek) y colaboradores.**
> La base es suya: el motor gráfico, las animaciones, la barra y la mayoría de los paneles. Matrix parte de Smooth 0.7.2 y cambia el diseño, añade los fondos, Spotify, Discord y las ventanas que se pegan. No es un proyecto oficial de Smooth: los fallos de Matrix van en [este repositorio](https://github.com/aleexgtrz/matrix/issues), no en el suyo.

![La barra de Matrix con Discord a la izquierda y el panel de Spotify abierto, sobre el fondo del faro](docs/images/matrix.png)

Las imágenes las genera el propio programa, con datos de ejemplo.

## Spotify

Conecta tu cuenta y el elemento de la música se convierte en tu Spotify: listas, biblioteca y búsqueda, sin abrir la aplicación. Un clic y suena.

![El elemento de la música en la barra](docs/images/spotify-isla.png)

![El panel con una cuenta conectada: listas, biblioteca y búsqueda](docs/images/spotify.png)

Las listas, la biblioteca y la búsqueda necesitan Spotify Premium. Sin conectar nada, el elemento controla igualmente lo que suene en Windows.

## Discord

Tu foto, el micrófono y los auriculares, siempre en la barra. Con un clic te silencias o te ensordeces. En un canal de voz, los puntos se encienden cuando se te oye.

| | |
|:---:|:---:|
| ![Conectado](docs/images/discord-conectado.png)<br>Conectado | ![Hablando](docs/images/discord-hablando.png)<br>Hablando en un canal |
| ![Silenciado](docs/images/discord-silencio.png)<br>Silenciado | ![Ensordecido](docs/images/discord-sordo.png)<br>Ensordecido |

Viene apagado. Se enciende en *Ajustes → Conexiones*.

## Fondos animados

Diecisiete, en *Ajustes → Fondo de pantalla*. Cada pantalla puede tener el suyo, y se paran cuando una ventana los tapa.

| | | |
|:---:|:---:|:---:|
| ![Saludo](docs/images/fondos/greeting.jpg)<br>Saludo | ![Reloj](docs/images/fondos/clock.jpg)<br>Reloj | ![Reloj de agujas](docs/images/fondos/dial.jpg)<br>Reloj de agujas |
| ![Tocadiscos](docs/images/fondos/record.jpg)<br>Tocadiscos | ![Año](docs/images/fondos/year.jpg)<br>Año | ![Olas](docs/images/fondos/waves.jpg)<br>Olas |
| ![Lluvia](docs/images/fondos/rain.jpg)<br>Lluvia | ![Lluvia de código](docs/images/fondos/code.jpg)<br>Lluvia de código | ![La Tierra](docs/images/fondos/earth.jpg)<br>La Tierra |
| ![La Luna](docs/images/fondos/moon.jpg)<br>La Luna | ![Marte](docs/images/fondos/mars.jpg)<br>Marte | ![Sagrada Familia](docs/images/fondos/sagrada.jpg)<br>Sagrada Familia |
| ![Monte Fuji](docs/images/fondos/fuji.jpg)<br>Monte Fuji | ![Puente](docs/images/fondos/bridge.jpg)<br>Puente | ![Ciudad cyberpunk](docs/images/fondos/cyberpunk.jpg)<br>Ciudad cyberpunk |
| ![Faro](docs/images/fondos/lighthouse.jpg)<br>Faro | ![Relieve](docs/images/fondos/contours.jpg)<br>Relieve | |

Uno solo puede extenderse por todas las pantallas. El puente está pensado para dos:

![El puente, de una pantalla a otra](docs/images/puente.png)

## La barra

En elementos sueltos, de lado a lado o en vertical, a la izquierda o a la derecha.

![En elementos sueltos](docs/images/barra.png)

![De lado a lado](docs/images/barra-completa.png)

![En vertical](docs/images/barra-vertical.png)

El volumen, las notificaciones y los códigos salen dentro de la propia barra:

![El volumen en la barra](docs/images/volumen.png)

## Los paneles

Calendario y tareas, configuración rápida, inicio, tiempo, red, procesador, tarjeta gráfica, portapapeles y temporizador. Cada uno se abre desde su elemento.

![Paneles de Matrix](docs/images/paneles.png)

Además:

- **Ventanas que se pegan:** suelta una junto a otra y quedan unidas. Se mueven, se redimensionan y se minimizan juntas; con *Alt* se saca una.
- **Color y tipografía:** el acento que quieras y cualquier fuente instalada.
- **17 idiomas**, también en catalán.

## Instalarlo

Descarga **[Instalar-Matrix.exe](https://github.com/aleexgtrz/matrix/releases/latest/download/Instalar-Matrix.exe)** y ábrelo. Necesita Windows 11 de 64 bits.

El programa no está firmado, así que Windows puede avisar de que no reconoce la aplicación. Para seguir: *Más información* → *Ejecutar de todas formas*. Las sumas de comprobación están en la [página de la versión](https://github.com/aleexgtrz/matrix/releases/latest).

Se desinstala desde la *Configuración* de Windows, y la barra de Windows vuelve.

### Compilarlo

Hacen falta [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio.

```powershell
git clone https://github.com/aleexgtrz/matrix.git
cd matrix
cargo build --release --locked -p smooth-shell
```

Para probarlo junto a la barra de Windows, sin cambiar nada:

```powershell
target\release\matrix.exe --try
```

`--quit` lo cierra y `--install` lo instala.

## Conectar Spotify y Discord

Es opcional. Cada persona usa su propia aplicación, gratuita. En *Ajustes → Conexiones*:

1. **Crea tu aplicación** abre la web de Spotify o de Discord.
2. Pega allí la **dirección de redirección**. En Spotify marca *Web API*; en Discord, activa *Public Client* dentro de *OAuth2*.
3. Copia el **Client ID** en Matrix y pulsa **Conectar**. El *Client Secret* no hace falta: no lo pongas en ningún sitio.

## Privacidad

- Los ajustes y los datos se guardan en tu PC, en `%LOCALAPPDATA%\Matrix`. Los permisos de Spotify y Discord y el portapapeles, cifrados.
- Las letras de canciones vienen apagadas: al encenderlas, el título y el artista se envían a [lrclib.net](https://lrclib.net).
- La búsqueda de actualizaciones viene apagada.

## Colaborar

Lee [CONTRIBUTING.md](CONTRIBUTING.md) y [docs/DESIGN.md](docs/DESIGN.md). Si el cambio sirve también para Smooth, plantéalo mejor en [su repositorio](https://github.com/fursonek/smooth).

## Licencia y créditos

GPL-3.0, la misma que Smooth: ver [LICENSE](LICENSE). Basado en [Smooth](https://github.com/fursonek/smooth), © fursonek y colaboradores, y modificado desde diciembre de 2026. El historial del repositorio conserva la autoría de cada cambio.

Matrix no está afiliado a Smooth, Spotify, Discord ni Microsoft.
