[← BatteryHub](../README.md)

# Resource usage vs. the original

Both programs running **side by side on the same PC** (Windows 11 build 26300, x64, 12 threads, two monitors), the same devices connected, default refresh (every minute), sampled every 2 s for 2 minutes after 35 s to start, on 23 December 2026. BatteryHub ran twice: with its add-ons off, and with all three on (the processor's load on the taskbar, the music widget off it on both monitors). Method, raw samples and older runs: [bench/RESULTS.md](../bench/RESULTS.md).

| | **BatteryHub (Rust) 3.0**, add-ons off | **BatteryHub (Rust) 3.0**, add-ons on | BatteryHub (C++) 1.1.5 |
|---|---:|---:|---:|
| **RAM in Task Manager** ("Memory" column), median | **1.54 MB** | 3.95 MB | 2.79 MB |
| RAM in Task Manager, average / max | **1.43 / 2.69 MB** | 3.61 / 5.39 MB | 2.74 / 3.56 MB |
| Working set incl. shared system DLLs | **5.32 MB** | 10.35 MB | 10.55 MB |
| Private bytes (commit) | **5.4 MB** | 10.1 MB | 6.4 MB |
| CPU time per minute | **1.27 s** | 1.81 s | 1.88 s |
| Of the whole processor | **0.18%** | 0.25% | 0.26% |
| Threads | **17** | 25 | 18 |
| Handles | 426 | 675 | **390** |
| Program file | 6,413 KB | 6,413 KB | **4,201 KB** |

**Version 3.1**, measured on 26 December 2026 on the same PC, without the C++ version beside it: the installed test build (170), sampled every 2 s for 2 minutes after 35 s to start. First with its add-ons off, then with all four on (loads, temperatures and two disks from *Components*, music with lyrics, microphone, ping), while a song played.

| | **BatteryHub (Rust) 3.1**, add-ons off | **BatteryHub (Rust) 3.1**, four add-ons on, music playing |
|---|---:|---:|
| **RAM in Task Manager**, median | **2.18 MB** | 4.70 MB |
| RAM in Task Manager, average / max | 2.07 / 2.55 MB | 4.54 / 5.31 MB |
| Private bytes (commit) | 5.8 MB | 12.9 MB |
| CPU time per minute | **0.22 s** | 1.47 s |
| Of the whole processor | **0.03%** | 0.20% |

3.1 needs less processor time than 3.0 and keeps a little more memory: it no longer hands memory back to Windows several times a second only to fetch it again, keeps the settings in memory, and redraws only what changed.

The C++ version showed only the devices' batteries. Version 3.0 is heavier than 2.2 (0.44 MB and 0.44 s a minute on 30 November): it draws and moves the widgets itself on every monitor, and runs add-ons.

## What keeps it small, and what changed since v2.0

Since v2.0, on the same PC (a 12-thread processor):

- v2.2 keeps *Memory* in Task Manager under 1 MB: a small thread looks every 10 ms and hands back to Windows whatever goes over 0.7 MB, from the first moment. The pages come back from Windows' standby list without touching the disk, which costs a little processor time. What the program has committed (4 MB) stays the same. For moments of a few milliseconds a read can still hold up to 2 MB.
- With the PC sensors on (now the Components add-on): the graphics load now comes from Windows' graphics kernel, as in Task Manager, instead of NVIDIA's `nvml.dll`, which took about 20 MB at start. Each graphics card is asked once, and only about the engines in use. Measured with those sensors on, two monitors: 1 of 95 once-a-second looks was over 1 MB, at 1.06 MB (before: 28 MB at start, then 2.4 MB median); at start the busiest second took about 1.5% of the processor instead of 5–7%, later about 1.2 s of CPU time a minute.
- The release list of the *Help* menu and the automatic update check run in short-lived processes of their own, so the network libraries stay out of the widget.
- The taskbar is checked far less after windows open and close: with a window opened and closed every 15 s, CPU time went from 1.06 s to 0.17 s a minute.
- With the PC sensors on a nearly full taskbar, the widget could redraw itself in a loop (the code v2.0 shipped had it): reproduced at 58 s of CPU a minute, 0.55 s after the fix.

What keeps it small: the taskbar is looked at only when it can have changed, and in one call; settings are cached; Bluetooth LE is listened to only while reading; the device list is cached and rescanned only when it changes; only Bluetooth device nodes are enumerated; the Xbox input APIs and WinHTTP are loaded only when needed; the release list and the automatic update check run in processes that end right after; memory that was needed only for a moment is handed back; Windows' segment heap.

**To be fair:** the original has brand colours and options this version doesn't have. Part of the difference is less code doing less work, not only the language.
