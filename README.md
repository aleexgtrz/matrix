# Matrix

A bar, panels and live wallpapers for Windows 11, drawn in dots.

> [!NOTE]
> Matrix is a fork of [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek).

![Matrix with Spotify and Discord connected](docs/images/matrix.png)

**[Download for Windows 11](https://github.com/ne0kx/matrix/releases/latest/download/Install-Matrix.exe)** and open it. It is not signed, so Windows may warn you: *More info* → *Run anyway*.

## Spotify

Your playlists, library and search, right from the bar. Needs Spotify Premium.

![Playlists, library and search](docs/images/spotify.png)

## Discord

Your picture, microphone and headphones, one click away. The dots light up when you are heard.

| | |
|:---:|:---:|
| ![Connected](docs/images/discord.png)<br>Connected | ![Talking](docs/images/discord-talking.png)<br>Talking |
| ![Muted](docs/images/discord-muted.png)<br>Muted | ![Deafened](docs/images/discord-deafened.png)<br>Deafened |

## Games

Your games from Steam, Epic, Riot and other launchers in one place, one click away. Nothing to connect.

![Games with their covers, and a tab for each launcher](docs/images/games.png)

## Live wallpapers

Seventeen of them. They pause when a window covers them.

| | | |
|:---:|:---:|:---:|
| ![Code rain](docs/images/wallpapers/code.gif) | ![Moon](docs/images/wallpapers/moon.gif) | ![Cyberpunk](docs/images/wallpapers/cyberpunk.gif) |

## Bar and panels

Floating, full width or upright.

![The bar](docs/images/bar.png)

![The panels](docs/images/panels.png)

## Connecting Spotify and Discord

In *Settings → Connections*:

1. Create a free app on the Spotify or Discord site, and paste the redirect address shown there. On Spotify tick *Web API*; on Discord switch on *Public Client*.
2. Paste its **Client ID** into Matrix and connect. The client secret is never needed.

## Building

With [Rust](https://rustup.rs) and the Visual Studio C++ build tools:

```powershell
cargo build --release --locked -p smooth-shell
```

## License

[GPL-3.0](LICENSE), like Smooth. Not affiliated with Smooth, Spotify, Discord, Valve or Microsoft.
