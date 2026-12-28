# LMB Smoove

An unofficial build of [larp-more-better (LMB)](https://github.com/larp-more-better/larp-more-better) 0.8.1 
It fixes flicker, blinking lamps and blurry textures, sharpens ray-traced shadows, and comes with a launcher that explains every setting.

![The LMB Smoove launcher](docs/launcher.png)

> **No game files are included.** You need your own legally obtained Xbox Series copy of the game. This project has nothing to do with the makers of any game, with Microsoft or with the LMB team. Please report problems with this build here, not to them.

## Download

Get `LMB-Smoove-<version>.zip` from [Releases](../../releases/latest).

1. Unpack it into a new folder. Do not copy it over another LMB.
2. Start `larp-launcher.exe` and choose the folder of your game.
3. Pick a preset and press **Play**. The first start takes longer, because the shaders are built once.

In the game, **F10** opens the settings and **F9** the frame rate display. Coming from another LMB: **Tools > Import Saves & Settings**, or copy your old `data` folder.

The launcher looks for new versions here, and checks each download before it installs it.

## What is different from LMB 0.8.1

- **Shadows:** smooth edges on ray-traced sun and lamp shadows, hair that casts shadows, fence shadows that no longer flicker, and many lamps that used to shine through walls and cars.
- **Reflections and bounced light:** rough surfaces no longer reflect like polished ones, and Ray Reconstruction loses its picture less often.
- **World:** near buildings and roads load their sharp textures from 300 m on. Full trees reach two and a half times as far.
- **HDR:** Musa Haji's RenoDX mod is built in, with all its sliders and RenoDX's film grain.
- **Sound:** real 3D sound with DTS Headphone:X, Dolby Atmos or Windows Sonic.
- **Speed and stability:** no more drops to single-digit frames in crowded places, and several crashes fixed.
- **Launcher:** what each setting does, what it costs, and a warning only where a wrong value does harm.

[CHANGELOG.md](CHANGELOG.md) has every change, and says which ones were seen in the game and which were only tested.

## Presets

| Preset | For |
|---|---|
| **It's Over (High End PC)** | The strongest cards. Everything on; made on an RTX 5090 at 4K |
| **PS5 Pro** | The console's own settings, with all its ray-traced shadows at the console's ray counts |
| **PS5 Pro Lite (No RT Shadows)** | The same with large, repaired shadow maps instead of ray-traced shadows |
| **Series X, Series S, Low-Spec 8GB** | Weaker cards |

The PS5 Pro values come from a datamine that has not been officially confirmed.

## Requirements

- Windows 10 or 11, 64-bit, and **an AMD Zen 5 processor** (Ryzen 9000, for example). The download is built for Zen 5 only. For any other processor, build it yourself (below).
- A Direct3D 12 card with ray tracing. **Built and played on one PC only, with an RTX 5090.** Other cards should work as they do with LMB, but nobody has tried this build on them yet.
- NVIDIA driver 621.01 or newer.

## Intel XeFG instead of DLSS frame generation (optional)

For RTX 40 and 50 cards. In our tests Intel's XeFG made the better frames, so there is a second download, `XeFG-for-LMB-Smoove-<version>.zip`. Unpack it over the LMB Smoove folder and leave the frame generation backend in the launcher on **Auto**. The launcher then shows "Intel XeFG".

It contains [OptiScaler](https://github.com/optiscaler/OptiScaler) and [dlssg-to-xefg by Valarck](https://github.com/Valarck82/xefg-FakeMichau-tuned-by-Valarck), after [FakeMichau's](https://github.com/FakeMichau/dlssg-to-xefg). Newer versions are on their pages.

Back to DLSS: set `FGNvngxReplacement=None` in `bin\OptiScaler.ini`, or delete `bin\dxgi.dll`.

## Build it yourself

You need Rust (the version in `rust-toolchain.toml` installs itself), Visual Studio's C++ build tools, and [DXC](https://github.com/microsoft/DirectXShaderCompiler/releases) 1.8 or newer.

```powershell
$env:DXC_RENODX = "C:\path\to\dxc.exe"
$env:RUSTFLAGS  = "-C target-cpu=znver5"         # any other processor with AVX2: x86-64-v3
cargo build --profile release-znver5 --locked --target x86_64-pc-windows-msvc -p larp

Remove-Item Env:RUSTFLAGS
cd launcher
cargo build --release --locked -p larp-launcher
```

The program is `target\x86_64-pc-windows-msvc\release-znver5\larp.exe`. Put it into `bin` of the download: as `larp-znver5.exe` on Zen 5, as `larp.exe` on any other processor. The launcher takes the one that fits.

The replaced shaders appear in `target\shader-replace` and belong in `bin\shader-replace`. `docs` is LMB's own documentation.

## Credits and licence

This build stands on other people's work: the larp-more-better team and CuddlyBlanket's larp-frontier, Musa Haji and ShortFuse (RenoDX), Fidelity and 808squigg's Fidelity on Hustler, Beer, Suspect, crsN, PengVIn, Kelvaroq and many more; OptiScaler, FakeMichau and Valarck for XeFG. [CREDITS.md](CREDITS.md) says what came from whom.

GPL-3.0-or-later, as LMB itself: see [LICENSE](LICENSE). Parts under other licences are named in [THIRD-PARTY.txt](packaging/THIRD-PARTY.txt).
