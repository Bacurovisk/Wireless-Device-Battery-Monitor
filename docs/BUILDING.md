[← BatteryHub](../README.md)

# Building from source

Requirements: Rust 1.99 or newer (stable, MSVC toolchain; the crates use the 2024 edition) and Visual Studio Build Tools with the Windows SDK (`rc.exe` embeds the icon). The ARM64 setup also needs `rustup target add aarch64-pc-windows-msvc` and the Visual Studio component *MSVC ARM64/ARM64EC build tools*.

```powershell
.\build-release.ps1
```

This builds the official add-ons, the program, which knows the add-ons' checksums, and a setup with that program embedded (`installer/`, `BH_PAYLOAD_DIR`), for x64 and for ARM64 (native `aarch64-pc-windows-msvc`). It writes `release\BatteryHub-Taskbar-Setup-v3.1.exe`, `BatteryHub-Setup-v3.1-arm64.exe` and `SHA256SUMS.txt`, and the add-ons to `addons\dist\v3.1`. With `-Sign <thumbprint>` everything is signed with that certificate from your Windows certificate store. The version comes from the `VERSION` file (up to four parts, e.g. `1.0.1.1`).

| Path | Contents |
|---|---|
| `src/` | Library: HID layer, device drivers, BLE watcher, settings, update check, UI and setup helpers |
| `src/bin/taskbar.rs` | The taskbar program |
| `src/bin/json.rs` | `batteryhub-json`: one-shot JSON output for scripts and other apps |
| `installer/` | The setup (`src/setup.rs`) |
| `addons/` | The official add-ons, each a project of its own; `addons/dist/` holds the built files BatteryHub downloads |
| `docs/ADDONS.md` | How to write an add-on |
| `res/` | Icon (`make_icon.py` draws it), manifest, resource script, README screenshots |
| `bench/` | Resource measurement scripts and results |
| `.github/workflows/ci.yml` | CI: tests and builds on every push |
| `examples/list.rs` | Console diagnostics: `cargo run --example list -- --dump --ble`, `-- --update` |

## Reading battery levels from scripts

Build `batteryhub-json` separately from the setup. With Cargo's default target directory, run it from the repo root:

```powershell
cargo build --release --locked --bin batteryhub-json
.\target\release\batteryhub-json.exe
```

The program prints one JSON array and exits. Each device's `measuredAt` is the battery timestamp in Unix seconds, or `null` when BatteryHub has no timestamp for the reading. For cached data, this can be earlier than the CLI run. Use it alongside `connected` and `asleep` to decide whether to act on a reading.

## Testing

- **Unit tests** (`cargo test --lib`) decode recorded device reports without the hardware: SteelSeries Arctis Nova status blocks, DualSense / DualShock 4 input reports, AirPods proximity broadcasts, Google Fast Pair battery fields, Logitech voltage curves and receiver grouping, and the report decoders of every vendor driver (frames taken from the protocol sources). They also cover the 24-hour history, the card's blur, when a device is removed or shown as asleep, warning levels, colours, menu ids, the GitHub release parser, SHA-256 and version comparison.
- The **setup** has its own tests (autostart matching never touches the original app, version handling).
- **CI** ([GitHub Actions](../.github/workflows/ci.yml)) runs all tests and builds the program and the setup on every push.
- **Resource usage** is measured with [bench/compare.ps1](../bench/compare.ps1) (two programs side by side) and [bench/measure.ps1](../bench/measure.ps1).
