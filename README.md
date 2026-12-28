<div align="center">

<img src="res/batteryhub.png" width="96" alt="">

# BatteryHub

**The battery of your mouse, headset, keyboard and controller, right on the Windows taskbar.**<br>
No more dead mouse in the middle of a game.

[![Download](https://img.shields.io/github/v/release/ferloom/Wireless-Device-Battery-Monitor?style=for-the-badge&label=Download&labelColor=191C1F&color=2EA043)](../../releases/latest)
[![Website](https://img.shields.io/badge/Website-191C1F?style=for-the-badge)](https://batteryhub.dev)
[![Discord](https://img.shields.io/badge/Discord-191C1F?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/aVp2E7a9tb)
[![AlternativeTo: Rate & Review](https://img.shields.io/badge/AlternativeTo-Rate_%26_Review-0289D6?style=for-the-badge&logo=alternativeto&logoColor=white&labelColor=191C1F)](https://alternativeto.net/software/batteryhub/about/)

<sub>Windows 10 and 11 · free, open source · no telemetry, accounts or ads</sub>

<a href="https://trendshift.io/repositories/375846"><img src="https://trendshift.io/api/badge/trendshift/repositories/375846/daily?language=Rust&amp;theme=dark" width="250" height="55" alt="Trendshift: #9 Rust repository of the day"></a><br>
<sub>Trendshift, Rust: <a href="https://trendshift.io/repositories/375846">#9 of the day</a> on 1 December 2026 · <a href="https://trendshift.io/weekly/2026/49?language=Rust">#22 of the week</a> in week 49 of 2026</sub>

<a href="https://youtu.be/PNVMvNpPEqY"><img src="res/video.jpg" width="820" alt="A mouse at 3%, never again: the levels of a mouse, a headset, a keyboard, a controller and earbuds on the taskbar"></a><br>
<sub><a href="https://youtu.be/PNVMvNpPEqY">▶ Watch the video</a></sub>

</div>

## What it does

- **On the taskbar.** Every device gets its own small widget: a percentage, a ring or a bar. Drag it anywhere, on any monitor.
- **Time left.** Point at a device to see how long it will last, its last 12 hours and a forecast of the next 12.
- **Alerts.** A warning level for each device, with a notification, a sound or an evening reminder to charge.
- **History.** 30 days of charts, charging sessions and statistics; up to 5 years for a device you choose it for.
- **Device settings.** DPI, polling rate and sleep for many mice, noise cancelling on Sony headphones, tests for buttons and sticks.
- **Your look.** 28 themes, 23 languages, your own icons.

<p align="center"><img src="res/screenshot-cards.png" width="820" alt="Hover cards of headphones with noise control, a keyboard's charge and earbuds with their case: level, time left, the last 12 hours and a forecast"></p>

<p align="center"><img src="res/screenshot-dashboard.png" width="820" alt="The dashboard: four devices with their levels and charts, the chosen mouse at 30%, 30 h left, and its last 24 hours"></p>

Every feature and setting is explained in the [**guide**](docs/GUIDE.md).

## Download

1. Get the setup from the [**latest release**](../../releases/latest). Most PCs need `BatteryHub-Taskbar-Setup`, Windows on ARM needs the `arm64` one.
2. Run it and click **Install**. It needs no administrator rights.

The program is signed, but the certificate is new, so SmartScreen may still ask: *More info* → *Run anyway*. The ARM64 version has not been tested on ARM hardware yet.

Something broke after an update? You can always [go back to an older version](docs/GUIDE.md#problem-with-a-new-version-downgrade-and-report-it).

> [!WARNING]
> **BatteryHub is free and always will be.** People have been caught selling it. If you paid for it, you were scammed: ask for a refund. The only official place to get it is [this page](../../releases/latest).

## Supported devices

<a id="unsupported-devices"></a>

Logitech, Razer, SteelSeries, Corsair, HyperX, Sony, AirPods, Xbox and PlayStation controllers, and many more.

[**Search the full list**](https://batteryhub.dev/devices-list) by name, brand or VID:PID. It also shows what can't be supported for now, and why. Many devices were added from public protocols and not tried on real hardware here.

Yours is missing? Right-click BatteryHub → *Help* → *Request support for a device...*

## Add-ons

Extra widgets that you switch on only if you want them.

- **Music:** what is playing, with the player's buttons and the lyrics.
- **Components:** CPU, GPU, RAM, network, disks and temperatures.
- **Microphone:** mute and unmute with a click.
- **Ping:** the ping of your servers, by [KimberlyWay](https://github.com/KimberlyWay).

<p align="center"><img src="res/screenshot-music.png" width="640" alt="The looks of the music widget off the taskbar, with the lyrics of the song"></p>

An add-on is a small program in any language: [write your own](docs/ADDONS.md).

## Small and light

BatteryHub is written in Rust. Version 3.1, measured on a 12-thread PC with Windows 11:

| | Add-ons off | Four add-ons on, music playing |
|:---|---:|---:|
| Memory (Task Manager) | **2.18 MB** | 4.70 MB |
| Processor | **0.03%** | 0.20% |

[How it was measured, and the comparison with the C++ version](docs/PERFORMANCE.md)

## Privacy

BatteryHub has no telemetry, accounts or ads. Battery levels, history and settings stay on your PC. It sends nothing about you or your devices, only its own version number.

<details>
<summary><b>Every connection it can make</b></summary>

- **Release list for the *Help* menu**: read from GitHub when BatteryHub starts, and again when you open the menu, normally at most once an hour.
- **Updates and *Other versions...***: the version list, checksums and setups come from GitHub (`api.github.com`, `github.com` and GitHub's download servers). The update check at startup is off until you turn it on. GitHub sees your IP address, as with any download: [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
- **CPU temperature** (in the Components add-on, off by default): switching it on installs the [PawnIO](https://pawnio.eu) driver with Microsoft's winget, unless you have it.
- **Add-ons**: the official ones are downloaded from GitHub when you install them, and once after an update from 2.9 if you had the PC sensors on. With any installed, BatteryHub looks on GitHub for newer ones when it starts (*Update add-ons when BatteryHub starts*). The Music add-on has two switches that go online, both off until you turn them on. *Show song lyrics* sends the title, artist and length to [lrclib.net](https://lrclib.net). *Sharper covers* sends the title and artist to Apple's iTunes search, only when the player gives a small cover. An unofficial add-on is a program of its own and may use the internet: its page says so if its author declared it.
- **Ping** (an add-on, only when you install it): it pings the servers on its list, at first Cloudflare's 1.1.1.1, Google's 8.8.8.8 and Quad9's 9.9.9.9, every second or as you choose.
- **Links in the menu** (GitHub, Discord, tip page, speed test) open in your browser. A device request is only copied; you post it yourself.

</details>

## Support the project

BatteryHub is made in our spare time. A tip is always voluntary, and it lets ferloom spend more time on new devices and updates. Reporting a device or telling a friend helps just as much.

If you use BatteryHub, an honest review or a like on [AlternativeTo](https://alternativeto.net/software/batteryhub/about/) helps other people find it.

[![Donate](https://img.shields.io/badge/Donate-191C1F?style=for-the-badge)](https://ferloom.lol/donate)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-191C1F?style=for-the-badge&logo=kofi&logoColor=FF5E5B)](https://ko-fi.com/ferloom)

## More

| For everyone | For developers |
|:---|:---|
| [Guide: every feature and setting](docs/GUIDE.md) | [Write an add-on](docs/ADDONS.md) |
| [Install, update, uninstall](docs/GUIDE.md#setup-install--update--uninstall) | [Build from source, tests, JSON output](docs/BUILDING.md) |
| [Add or fix a language](docs/TRANSLATIONS.md) | [Memory and CPU measurements](docs/PERFORMANCE.md) |
| [Report a problem](../../issues/new) | [What changed in each version](RELEASE_NOTES.md) |

## Authors

<table align="center">
<tr>
<td align="center" width="190"><a href="https://github.com/ferloom"><img src="https://github.com/ferloom.png?size=96" width="64" height="64" alt="ferloom"><br><b>ferloom</b></a><br><sub>Main creator and developer</sub></td>
<td align="center" width="190"><a href="https://github.com/s1xrr"><img src="https://github.com/s1xrr.png?size=96" width="64" height="64" alt="s1xrr"><br><b>s1xrr</b></a><br><sub>UI creator, helps develop device support</sub></td>
<td align="center" width="190"><a href="https://github.com/ner0nch"><img src="https://github.com/ner0nch.png?size=96" width="64" height="64" alt="ner0nch"><br><b>ner0nch</b></a><br><sub>UI creator, helps develop device support</sub></td>
<td align="center" width="190"><b>Claude</b><br><sub>AI developer (Anthropic)</sub></td>
</tr>
<tr>
<td align="center" colspan="4"><a href="https://github.com/KimberlyWay"><img src="https://github.com/KimberlyWay.png?size=96" width="64" height="64" alt="KimberlyWay"><br><b>KimberlyWay</b></a><br><sub>Author of the Ping add-on</sub></td>
</tr>
</table>

<a id="contributors"></a>

<p align="center">...and <a href="CONTRIBUTORS.md">more than 300 people</a> who helped with code, devices and tests. Thank you!</p>

**BatteryHub is a recode in Rust of [krisgfx9's C++ BatteryHub](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor)**, not a fork and not the original. The idea, the look of the taskbar strip and the first device protocols come from that project, and the credit for them goes to its authors.

## Code signing policy

**Version 3.0 is the first signed release;** 2.9 and older, and test builds, are not signed. From 3.0 on:

- **Committer, reviewer and approver:** [@ferloom](https://github.com/ferloom). Pull requests from anyone else are reviewed before they are merged, and every release is approved for signing by hand.
- Only files built from this repository are signed: the program, its setup and the official add-ons.
- Report a problem with a signed file in the [issues](../../issues).

## License

GPL-3.0-or-later, the same as the original project. See [LICENSE](LICENSE). The PawnIO modules in [addons/components/pawnio](addons/components/pawnio) are namazso's, LGPL-2.1-or-later.
