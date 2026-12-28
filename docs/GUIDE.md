[← BatteryHub](../README.md)

# BatteryHub guide

Everything BatteryHub does, and every setting.

- [Which file to download](#which-file-to-download)
- [Features](#features)
- [Using it](#using-it)
- [Device not shown?](#device-not-shown)
- [Setup: install, update, uninstall](#setup-install--update--uninstall)
- [Problem with a new version?](#problem-with-a-new-version-downgrade-and-report-it)
- [Taskbar compatibility](#taskbar-compatibility)

## Which file to download

Get **`BatteryHub-Taskbar-Setup-v3.1.exe`** (or the ARM64 one, see below) from the [**latest release**](https://github.com/ferloom/Wireless-Device-Battery-Monitor/releases/latest), run it and click **Install**. To put it in another folder, click *Change folder...* first.

- No administrator rights needed (per-user install).
- **Which file?** Normal PCs (Intel / AMD, x64): `BatteryHub-Taskbar-Setup-v3.1.exe`. Windows on ARM (Snapdragon and the like; *Settings → System → About → System type* says "ARM-based"): `BatteryHub-Setup-v3.1-arm64.exe`. Updates and *Install another version...* fetch the file of the same kind. The ARM64 build is made from the same source but has **not been tested on ARM hardware yet**; the CPU temperature there is the hottest thermal zone Windows reports (the whole chip's, not a core's), without a driver, and only where the PC has such zones.
- Already installed? Use *Check for updates...* in the right-click menu, or run the new setup and click **Update**.
- It does not interfere with the original C++ BatteryHub if you have that installed too.
- **Signed:** the program, the setup and the official add-ons are code-signed (see the [code signing policy](../README.md#code-signing-policy)). The certificate is new, so SmartScreen may still ask at first: *More info* → *Run anyway*.

## Features

### On the taskbar

- **On the taskbar, next to the clock:** one icon and percentage per device (`🎧 27%  🖱 96%`), in the original's look (Segoe Fluent Icons, Segoe UI Variable, ClearType), following light / dark mode and DPI; optionally a small **connection icon** on the corner of the ring, or right after the percentage in the other styles (Wi-Fi with a bolt for LIGHTSPEED, Wi-Fi for Wi-Fi / 2.4 GHz, the Bluetooth logo for BT, plus USB / HID icons); it fades in when switched on. You can also use **your own ICO / PNG icon** per device.
- **Each device as its own widget**: the mouse, the headset and every other device get a widget of their own, to drag anywhere on its own. A widget you put somewhere by hand makes way for the taskbar's icons and comes back when they leave.
- **Move several at once** (*Settings* → *Taskbar* → *Move several at once*): tick the widgets, then pick where they go (right, next to the icons, left, before the icons) or *Where I click*, which makes them follow the mouse side by side until you click. *Reset widget positions* in the same menu puts every widget back next to the clock.
- **Charging at a glance:** green ⚡ while charging, blue ⚡ at 100%, red percentage at or below the device's warning level (earbuds: each bud on its own).
- **Colour by level** (optional, *Settings* → *Widget* → *Colour by level*): the percentage and the ring's arc turn green, yellow or red with the level: red at or below the device's warning level, yellow up to twice it, green above (with the default 15%: 0–15 / 16–30 / 31–100%). The icon keeps its own colour and on power the bolt stays green / blue; earbuds: each bud on its own.
- **More monitors:** show the widget on all monitors, the main one only, or only one other monitor; on every taskbar it sits right next to that taskbar's clock and appears at the same moment.
- **Notification-area icons instead** (optional): one icon per device that Windows itself places, so it can be dragged between other tray icons and never overlaps other taskbar widgets.
- **Widgets anywhere:** drag a widget off the taskbar onto the desktop, join several into one, lock them, show them on every monitor or hide them in full screen. Drag one back to the taskbar to return it.
- **Next to other taskbar widgets:** when another program places its own widget in the taskbar (network or CPU meters...), BatteryHub sits left of it instead of on top of it. The same goes for the taskbar's own items next to the clock, such as the Windows widgets (weather) button when the taskbar icons are aligned left; it never moves past the task buttons.
- **Keep a device on the taskbar when it disconnects** (device menu, off by default): it stays, dimmed, with its last level.
- **Not enough room:** the widget first switches to the narrower ring style; only when that does not fit either does it hide, and with no room on any taskbar the levels become notification-area icons.
- **Different widgets per monitor:** with *Mirror other widgets* off, each monitor's widget has its own place, order, style, background, connection icons, CPU / GPU / RAM and shown devices.
- **Position and background:** move the widget further from the clock or up / down (presets, or in 10 px steps), and an optional plate behind it for transparent taskbars.
- **Hide a device from the taskbar** (per device, from its menu): BatteryHub keeps monitoring it for battery alerts and history and lists it in the menu.
- **Your order:** drag a device along the widget to another place (the others slide aside), or use *Move left / Move right* in its menu; every device keeps its place, and a device seen for the first time starts on the far left.
- **Not enough room on the taskbar?** When the widget would cover task buttons, it hides on that taskbar (each monitor on its own); when no taskbar has room, the levels move to notification-area icons, said in a notification the first time only, and the widget comes back as soon as there is room.
- **Windows 11 style menu:** the right-click menu is drawn like Windows 11's own context menus, dark or light like the taskbar.
- **Left or right taskbar** (Windows 11): the widget becomes a column above the notification area, and the hover card opens beside the taskbar.
- **Safe fallback** to notification-area icons on an unknown Explorer layout.

### Hover card, history and dashboard

- **Hover a device** for a card with its name, level, **estimated time left** (or time to full while charging), connection and a chart of the **last 12 hours with now in the middle and a forecast of the next 12** (dashed; charging in blue), fading in and cross-fading between devices like the taskbar's window previews; the widget lights up like the taskbar's own buttons.
- **Passing over the widget on the way to the tray?** Try *Settings → Taskbar → Hover delay → 300 ms*. The device lights up at once, but its card or tooltip waits for the pointer to rest on it. To open a card only with a left click, choose *Card on click* under *My devices → your device → Information display*.
- **Move the mouse onto the card** and it stays open: along the chart it shows the time to the minute with the level then and its change over the hour before (the mouse wheel steps one minute), measured in the past and forecast ahead. The estimate is made from what has been measured so far, from a 2% drop over half an hour on, and gets more exact over time; once there is an hour of data with a 5% drop, the average of all measured stretches on battery is used, in which a stretch counts half as much for every week it lies back, so the figure follows how the device is used now. Readings that disagree have rules too: a sudden jump of the level (over 10% at once on a device that moves in small steps) is not counted as use, with three stretches or more one that drains over three times faster or slower than usual is left out, and when the rest still differs a lot the dashboard gives the time left with its range.
- **Earbuds** (AirPods, SteelSeries GameBuds): their own icon, with the bud that does not report (in its case, or off) greyed out; the taskbar shows both levels, or, from the device menu (*Earbuds battery layout*), left and right apart, with bars, in two lines (ring style: two rings) or only the lower percentage; the card shows each bud's level next to the name (`L 80%  R 75%`) and a chart per bud (left over right), and so does the dashboard. AirPods are re-read every 10 s, so a bud taken out of the case shows within seconds.
- **Device dashboard** (right-click a device → *Dashboard...*): a bar of all devices at the top to switch between them, level and state, a 24 h / 3-day / 7-day / 30-day chart (up to 5 years, as long as the device's history is kept) with charging marked, the charge and discharge sessions, and statistics (typical battery life, time left, charge and discharge rates per hour). Where there is too little data it says so instead of guessing.
- **Battery history:** one point per change (at least every 10 minutes), kept 30 days, or 1, 2, 3 or 5 years for a device you choose it for (its settings, *Advanced* → *Keep the battery history for*), in `%LOCALAPPDATA%\BatteryHub\Taskbar\History.bin`. Of what is older than 30 days only the changes are kept; a year is 1 MB at most for most devices. The statistics are about the last 30 days. Choosing a shorter time deletes the older data; it asks twice. Times when BatteryHub was not running are crossed by a dashed line: nothing is filled in. Times are stored in UTC and shown in the time zone Windows is set to, so moving to another country or a daylight-saving switch does not shift the history.
- **Reset measurements** of a device (its menu, or the dashboard): after a warning, its history and statistics are deleted and measuring starts again.

### Alerts

- **Evening charging reminder** (off by default: *Settings* → *System* → *Evening charging reminder*): from the hour you choose (16:00–23:00) until 4 in the morning it tells you once which device is at or below your level (20–70%) and not charging. *Not while playing* and *Not while watching a video* (both **on**) hold it back until the game or the video is over, and it waits until you are at the computer; a voice call does not hold it back.
- **Battery alerts** let you choose a Windows notification threshold per device (5% by default) independently of the icon colour, or turn the notification off. XInput controllers can also use a configurable vibration alert with a test button.
- **Per-device warning level:** 50 / 40 / 30 / 20 / 15 / 10 / 5%.

### Devices and their settings

- **Two connections of one device** (e.g. Bluetooth and 2.4 GHz of the same keyboard) can be joined from the device menu: one reading wins, and both connections share one history and statistics (#644). They can be separated again at any time, which brings back their settings and their history from before the join; joining two different kinds of device asks with a warning first. When two live connections show the same name, the app offers that join once per pair; the offer can be turned off in any device's right-click menu.
- **Rename a device** (shown everywhere in BatteryHub only; the device itself is not changed).
- **Reacts at once** when a receiver, cable or Bluetooth device connects or disconnects, and within ~10 s when a headset on a 2.4 GHz dongle is switched on or off.
- **Refresh interval** of 1 / 5 / 10 / 30 minutes or 1 hour.
- **Mouse settings** in the device's window, for mice whose protocol is known: DPI stages, polling rate, lift-off distance, auto sleep and the low battery threshold. Only what the mouse offers on its current connection is shown, and a value counts as changed once the mouse confirms it. Most models were not tried on hardware here.
- **Keyboard settings:** key mapping and lighting on a PMO Wave 75 (over USB with its VIA firmware) and the MCHOSE G75 PRO V2.
- **Sony headphones:** noise cancelling, ambient sound or off, from the device's window.
- **Tests** for a mouse, a keyboard and a gamepad: buttons, scrolling, chatter, polling rate, stick drift. Input is read only while the window is in front.
- **Gone devices are forgotten:** a device not connected for 7 days loses its history, place, name and settings, so a device plugged in once does not stay around.
- **Don't read this device** (at the bottom of the device's settings; receiver, cable or Bluetooth): BatteryHub leaves the device alone, with everything else on the same receiver. *Settings* → *My devices* lists what is turned off and brings it back.
- **Delete device** (dashboard, disconnected devices): after a warning, BatteryHub forgets the device altogether: its history, statistics and settings. If it connects again, it shows up as new.
- **Request support for a device** from the menu: pick a device that is not shown; the request is copied with what is needed to add it, and the device-requests forum on [Discord](https://discord.gg/ST5YWwcCxb) opens: make a new post for the device and paste it there.
- **Mouse DPI** on the hover card (Razer, Logitech), shown when the mouse is awake; *Settings → System → Mouse DPI on the hover card* turns it off, and mice are then not asked for it; *Show DPI on the hover card* in a mouse's own menu hides it for that mouse only. Razer: the on-board stages as chips, the one in use highlighted; a left click switches to a stage, a right click → *Modify DPI* edits its value (100–20000, stored on the mouse); tried on a Viper Ultimate by its author. Logitech (HID++ `2201` / `2202`, as [Solaar](https://github.com/pwr-Solaar/Solaar) uses them): the DPI in use next to 400 / 800 / 1600 / 3200, as far as the mouse supports them; a click sets one, *Modify DPI* takes any value (the nearest supported one is used). New and not tried on a Logitech mouse here; a mouse running its on-board profile may refuse the change.

### Add-ons

- **Add-ons** (*Add-ons* in BatteryHub's window), each switched on, updated and removed on its own:
  - **Components:** CPU, GPU, RAM, network speed, how busy each disk is, and the temperatures of the processor, the graphics card and the disks, each a widget of its own with a card of the last five minutes. GPU load is the busiest engine of any graphics card, as Windows counts it for Task Manager; network speed counts active hardware adapters, without counting a VPN's virtual adapter twice.
  - **Music:** what is playing, with the player's buttons, in four looks off the taskbar or on the whole screen, and the song's lyrics if you switch them on.
  - **Microphone:** a click mutes and unmutes it.
  - **Ping:** the ping of up to eight servers of yours, the slowest or each, with a card that has a bar for every answer. The list of servers is in its settings. Made by [KimberlyWay](https://github.com/KimberlyWay).
  - **Your own:** an add-on is a small program in any language that tells BatteryHub what to show. The guide is [docs/ADDONS.md](ADDONS.md). Unofficial add-ons are not checked by BatteryHub: use only those you trust.
- **CPU and GPU temperatures** (in the *Components* add-on, off by default). The processor's temperature is not something Windows offers. Switching it on asks once for administrator rights: the add-on then installs the [PawnIO](https://pawnio.eu) driver with winget (unless you have it), in a window that shows the progress; if winget fails, it offers to open pawnio.eu so you can install the driver yourself, and a small helper in Program Files that only reads the temperature and runs only while the temperature is shown (AMD Zen and Intel; on ARM there is no driver to install: Windows' own thermal zones are read; *Remove the CPU temperature driver...* in the widget's menu or uninstalling BatteryHub removes both, PawnIO only if BatteryHub installed it). The graphics card's is read from Windows' graphics kernel, as Task Manager shows it, while the adapter is powered on and doing work.

### The program itself

- **28 colour themes**, 14 dark and 14 light, for the cards and windows.
- **Start with Windows** and **automatic update check** switched on or off right from the menu.
- **Check for updates** from the menu, with a SHA-256-verified download.
- **23 languages** (English, বাংলা, Polski, Deutsch, Français, Español, Português (Brasil), Română, Italiano, Nederlands, Čeština, Magyar, Svenska, Русский, Українська, Türkçe, 日本語, 한국어, 简体中文, 繁體中文, Tiếng Việt, Bahasa Indonesia, ไทย), following the Windows display language or chosen in the menu, and **your own**: *Language → Create your own language...* writes a file with every text to translate (see [Your own language](TRANSLATIONS.md)).
- **Small:** about 2 MB of RAM (Task Manager "Memory") and 0.2 s of CPU time per minute without add-ons ([measured](PERFORMANCE.md)).
- **One copy only:** starting BatteryHub again while it runs does nothing.

## Using it

| On the strip | Meaning |
|---|---|
| **Red** percentage | At or below the device's warning level (default 15%) |
| **Yellow** / **green** percentage | With *Settings* ▸ *Widget* ▸ *Colour by level* on: up to twice the warning level / above it (the ring's arc too) |
| **Green ⚡** | Plugged in and charging |
| **Blue ⚡** | Plugged in and charged to 100% |
| Dimmed | Asleep (receiver still plugged in), showing the last known value |

Left click does nothing (on purpose: the strip stays out of the way). **Right click** opens the menu.

### Every menu item, explained

| Menu item | What it does |
|---|---|
| *Devices* ▸, *Widgets* ▸, *Add-ons* ▸, *Refresh* ▸ | Keep the menu short: the devices, the add-ons' readings, each add-on's switches and the three *Refresh* commands open to the side. A single device stands in the menu itself |
| *Devices* ▸ *Device name (level, state; earbuds: L: / R:)* ▸ | *Dashboard...* and *Settings*, the device's page under *My devices*: *Battery history*, *Statistics* (the dashboard on that tab), *Rename device...*, *Red warning at or below* 50 / 40 / 30 / 20 / **15** / 10 / 5%, *Battery alerts...* (notifications on at 5% by default, vibration off by default), *Red icon at the warning level* (off by default; earbuds: each bud on its own), *Icon colour* (the taskbar's, the brand's, e.g. Razer green or Logitech blue, six ready-made colours or your own), *Custom icon...* and *Use the built-in icon*, *Card background...* (a picture of your own behind this device's hover card, covered by the card colour at 30 / 45 / **60** / 75 % so the text stays readable; *Use the plain card background* brings the plain card back; *Card colour over the picture* sets the strength) (the reset entry is always listed and clickable once your icon is set; it is also a button in the dashboard; an ICO / PNG / BMP / GIF / JPEG file is scaled to the strip, card and dashboard, or to the centre of the ring; the built-in icon is used again if the file cannot be read), *Join with another connection* ▸ (two connections of one physical device become one; their readings, history, settings and the 7-day chart are combined under the chosen connection; a connection that is off right now can be chosen too, e.g. a receiver while the device is on Bluetooth, #818; *Separate the connections again* undoes it, but deletes their battery history; #644), and *Show on the taskbar* (**on** by default; turned off, the device leaves the strip, its tooltip and the hover card but stays in this menu, still read, with its history and battery alerts), *Information display* ▸ (*On hover* shows *Card with details* by default or *Only the name and level (tooltip)* after the chosen *Hover delay*. *Card on click* pins the card immediately with a left click. *Nothing* keeps only the highlight. *Battery chart on the card* and *Time left on the card* are both **on** by default), *Battery only (no history, statistics or forecast)* (off by default; turning it on asks first, deletes the device's history and statistics, and from then on nothing is recorded or worked out for it, only its level is shown), *Glowing icon* (off by default: a soft glow around its icon, in the icon's colour), *Move left* / *Move right* (its place on the strip; dragging it there works too) and *Reset measurements...* (asks first, then deletes the device's history and statistics) |
| *Refresh* ▸ *Refresh devices* | Full rescan; devices that are gone disappear |
| *Refresh* ▸ *Refresh battery levels* | Reads the levels again |
| *Settings* ▸ *Taskbar* ▸ *Show the icon when no device is connected* | **On** by default: with no device the strip shows a grey battery, so there is always something to right-click. Turned off, the strip stays empty then and BatteryHub's own icon appears in the notification area instead (right-click it for this menu) |
| *Settings* ▸ *Widget* ▸ *Icons above percentages (narrower)* | **Off** by default. Each device's icon above its level, so the strip takes about half the width (when the taskbar is tall enough; by [DyAvr](https://github.com/DyAvr), #456) |
| *Settings* ▸ *Taskbar* ▸ *Show as notification-area icons (Windows arranges them)* | **Off** by default. Instead of the strip, one notification-area icon per device with its level drawn in it. Windows places these icons like any other: drag them to reorder or in and out of the hidden icons. New icons start hidden behind ^ (Windows 11 does that for every app): drag them onto the taskbar or turn them on in *Settings → Personalization → Taskbar → Other system tray icons* once; Windows remembers it per device |
| *Settings* ▸ *Taskbar* ▸ *Background behind taskbar text (for translucent taskbars)* | **Off** by default. A rounded plate in the taskbar's colour behind the widget, so it stays readable on a transparent taskbar (TranslucentTB, Windhawk Taskbar Styler...) |
| *Settings* ▸ *Taskbar* ▸ *Hover delay* | **Instant** by default, 300 ms, 500 ms or 1 s. Devices with their own delay keep it, including *Instant*. To follow the shared setting again, choose *Taskbar* (shown with its current delay) under *My devices → your device → Information display → Hover delay*. |
| *Settings* ▸ *Widget* ▸ *Ring style* | **Off** by default. Each device as its icon inside a ring filled clockwise to its level: green on power, red when low (with *Colour by level*: the colour of the level), otherwise in the icon's colour; the level is spread over the arc left after the top gap opens (87% fills 87% of the visible ring, never the whole thing), and the top arc opens with rounded ends and a green bolt moves into the gap, with unplugging playing the same one-second animation backwards; a custom icon sits in the middle of the ring |
| *Settings* ▸ *Widget* ▸ *Show battery bar* | **Off** by default. A small bar of the level under the percentage, or in its place; with the ring style, beside the ring (by [huantuoshen-prog](https://github.com/huantuoshen-prog), #1012) |
| *Settings* ▸ *Widget* ▸ *Show battery percentage* | The level in figures: **on** by default, and **off** by default beside a ring (each style has its own choice). A level that is not known keeps its `?` |
| *Settings* ▸ *Widget* ▸ *Show temperatures and percentages (add-ons only)* | The same for what the add-ons measure (CPU, temperatures, ping...): **on** by default, **off** beside a ring and in *Icon only* |
| *Settings* ▸ *Widget* ▸ *Percentage text size* ▸ | 12 to 16 px (**13**), *Bold percentage text*, *Hide the % sign*, and *Smaller, grey % sign* (all **off** by default) |
| *Settings* ▸ *Widget* ▸ *Captions for devices of the same kind* | **On** by default. With two or more devices of one kind on the strip, each icon gets up to 3 letters from the device's name in its corner (`MX`, `V2`; renaming the device changes them), or a number when the names don't tell them apart. Not in the ring style or on a vertical taskbar (asked for in #1026) |
| *Settings* ▸ *Widget* ▸ *Show connection icons* | **Off** by default. A single small icon on the lower right corner of the ring, where it takes no room, or right after the percentage in the other styles: Wi-Fi with a bolt for LIGHTSPEED, Wi-Fi for Wi-Fi / 2.4 GHz, the Bluetooth logo for BT, USB or HID glyphs for cable / HID. It fades in on enable and, on the ring, fades out on disable |
| *Settings* ▸ *Widget* ▸ *Charging animation* | **Off** by default. A green light passes over every charging device |
| *Settings* ▸ *Widget* ▸ *Colour by level (green, yellow, red)* | **Off** by default. The percentage and the ring's arc in the colour of the level: red at or below the device's warning level, yellow up to twice it, green above (default warning 15%: 0–15 / 16–30 / 31–100%). The icon keeps its colour, the bolt and the ring on power stay green / blue, each bud of earbuds on its own; CPU / GPU / RAM are not coloured. With *Mirror other widgets* off, each monitor's widget has its own setting |
| *Settings* ▸ *Taskbar* ▸ *Widget position* ▸ | **Right** (default, next to the clock), **Next to the icons** (right after the last task button, also when they are centred), **Before the icons** (right before the first task button; centred taskbar icons only) or **Left**: right after the last taskbar icon when they are aligned left, or at the taskbar's left end (after the widgets / weather button, never on top of it) when they are centred; it follows as icons come and go. Horizontal taskbars only; *Position on the taskbar* applies to the right side |
| *Settings* ▸ *Taskbar* ▸ *Position on the taskbar* ▸ | **Next to the notification area** or 20 to 200 px to the left of it (in 20 px steps), e.g. to make room for another taskbar widget (iCUE, network meters...). *Move 10 px left / right* at the bottom moves it in 10 px steps to any place (shown as *Custom*). **Change position** lets the widget follow the mouse anywhere along the taskbar; a click puts it down (right-click: back where it was). Also applies on other monitors (unless *Mirror other widgets* is off) |
| *Settings* ▸ *Taskbar* ▸ *Height on the taskbar* ▸ | 5 / 10 / 15 px up, **Centred**, or 5 / 10 / 15 px down; *Move 10 px up / down* at the bottom moves it in 10 px steps (up to 40 px, shown as *Custom*). Also applies on other monitors |
| *Settings* ▸ *Taskbar* ▸ *Show widget on* ▸ | Only with more than one monitor: *All monitors* / **Main monitor only** / *Display 2 (left) only*... The monitor is remembered by its identity, not its number; while it is unplugged the widget is on the main taskbar. Other monitors need *Show my taskbar on all displays* in Windows (taskbars of other programs, e.g. DisplayFusion, are not supported) |
| *Settings* ▸ *Taskbar* ▸ *Mirror other widgets* | **On** by default (with more than one monitor): every taskbar's widget has the same place, height and device order. Off: each taskbar's widget is on its own; right-click it on its monitor to change its place and height there, and drag its devices into an order of their own. Either way each widget is drawn for its own monitor's scaling and resolution |
| *Settings* ▸ *Taskbar* ▸ *Lock device positions* | **Off** by default. The devices can't be dragged on the strip or moved with *Move left / right* |
| *Add-ons* ▸ *Components* | Each sensor on or off, *Temperature unit* (**°C** or °F), *Turn red from* 60 to 90 °C or never (**80 °C**), *Load and temperature in one widget* (*In one widget, the ring shows* the load or the temperature; the hover card has both charts), *New values every* **2**, 5, 10 or 30 s, and *Hover card shows the programs using the most* |
| *Settings* ▸ *System* ▸ *Disconnect idle Bluetooth controllers* ▸ | Drops the Bluetooth link of a gamepad with no button, stick or trigger input for 10, 15, 30 or 60 minutes (off by default); the pairing stays |
| *Settings* ▸ *System* ▸ *Refresh battery every* ▸ | **1 minute** / 5 / 10 / 30 minutes / 1 hour |
| *Settings* ▸ *System* ▸ *Refresh when a device connects or disconnects* | **On** by default; see below |
| *Settings* ▸ *System* ▸ *Pause battery reads while a game is full screen* | **Off** by default. When on, no reads while a full-screen or borderless full-screen program has the focus (they make some games stutter), one read as soon as it no longer does; low-battery alerts wait until then; *Refresh* in the menu still reads at once (#1036) |
| *Settings* ▸ *System* ▸ *Notify when fully charged* | One notification when a device seen charging becomes full (off by default) |
| *Settings* ▸ *System* ▸ *Low-battery sound* ▸ | **Off** by default. Plays a sound once when a device drops to 20% and once at 10% (again only after it has risen above 25% / 15%); not while charging, not for CPU / GPU / RAM. Windows' own *low battery* sound, or an imported `.wav`; *Test sound* and *Reset to Windows default*. By [huantuoshen-prog](https://github.com/huantuoshen-prog), #1013 |
| *Settings* ▸ *System* ▸ *Language* ▸ | **Windows language (...)** (the default, with the language it resolves to in brackets: the Windows *display* language, or English when BatteryHub has no translation for it), or one of the languages listed. The region and format setting (date, number format) does not count: with an English Windows and Polish formats, BatteryHub is in English until you pick *Polski*. *Create your own language...* and *Open the languages folder*: see [Your own language](TRANSLATIONS.md) |
| *Settings* ▸ *System* ▸ *Automatically start with Windows* | Adds or removes BatteryHub's autostart entry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\BatteryHub Taskbar`) |
| *Settings* ▸ *System* ▸ *Automatically check for updates* | **Off** by default. When on, BatteryHub checks GitHub once, about 2 s after it starts (not while it runs; if the network is not up yet it tries again every 15 s, up to 8 times); if there is a new version you get the same question as with *Check for updates...* |
| *Settings* ▸ *System* ▸ *Install updates silently* | **Off** by default; needs the automatic check. When the check finds a new version, BatteryHub downloads it, verifies its SHA-256 checksum and installs it in the background: no question, no setup window, no "Update finished" message. Settings and autostart are kept. |
| *Help* ▸ *Check for updates...* | "No new updates", or "A new update is available: v1.1 → v1.x - update now?". *Yes* downloads the setup, checks it against the release's SHA-256 checksum and starts it; it updates and restarts BatteryHub, keeping your settings and autostart |
| *Help* ▸ *Install another version...* | Opens the setup's list of all releases on GitHub, to go back to an older one (or install a newer one) |
| *Help* ▸ *Request support for a device...* | Lists every device BatteryHub can see (HID, USB and Bluetooth; vendor-specific and audio devices first). Pick yours, check the name and type, add notes, and *Send* copies exactly what the window shows (name, type, your name (optional, the request is public), notes, vendor / product id, HID and USB interface summary, Windows build) and opens the device-requests forum on [BatteryHub's Discord](https://discord.gg/ST5YWwcCxb), where you make a new post for the device (its name as the title) and paste it; nothing is sent from the app. *Copy full report* copies the same plus the list of all devices. Also available as `batteryhub-taskbar.exe --report` |
| *Help* ▸ | Also *Go to the GitHub page*, *Join the Discord server*, *BatteryHub is free and will stay free* (opens the page for a voluntary tip), and the latest five releases: each opens its release notes on GitHub |
| *Exit* | Closes BatteryHub |

In Appearance, **System**, **Dark** and **Light** choose the window theme. **Taskbar** makes hover cards match the taskbar colour and uses neutral window colours matching the Windows app setting. Grey hover card still takes priority.

**When a device comes or goes** (with *Refresh when a device connects or disconnects* on):

| Event | Shown after |
|---|---|
| USB receiver / cable plugged in or removed | ~1–3 s (Windows device notifications; every read also checks whether the set of HID devices changed) |
| Bluetooth device (AirPods, headphones, controllers) connects or disconnects | a few seconds (connections are checked every 3 s); AirPods only while connected to this PC |
| Headset on a 2.4 GHz dongle switched on or off | ~10 s (headset dongles are checked every 10 s) |
| Mouse / keyboard asleep, receiver still plugged in | stays, dimmed, with its last level |
| PC wakes up | a few seconds |

## Device not shown?

Device not shown? Use *Request support for a device...* in the right-click menu (see above). More brands from the original project can be added as one file each in `src/drivers/`; pull requests are welcome (the ROCCAT, FNATIC BOLT and HyperX Cloud Flight drivers came from them). Devices can be excluded with *Don't read this device* in the same window, or with `HKCU\Software\WirelessBattery\IgnoreDevices` (`VID:PID` list, the same setting as the original).

## Setup: Install / Update / Uninstall

Since v1.6 the setup is a Windows 11 style window. It first checks what is on this PC (the installed version and where, whether it is running, the original C++ BatteryHub, which it never touches) and offers the one action that fits:

| Button | When | What it does |
|---|---|---|
| **Install** | not installed | Installs, with a Start menu shortcut, and the choices *Desktop shortcut*, *Start automatically when I sign in to Windows* and *Start BatteryHub when setup is done*. *Change folder...* at the bottom chooses where it goes (on the command line: `/DIR=D:\Apps`); updates stay in that folder |
| **Update to ...** | an older version is installed | Replaces the program and keeps your settings, history and autostart; restarts it if it was running |
| **Reinstall** | the same version is installed | Writes the program again (repairs a damaged install) |
| **Go back to ...** | a newer version is installed | Installs this setup's older version, keeping your settings |
| **Other versions...** | always | Lists every release on GitHub; the chosen one is downloaded, checked against its SHA-256 checksum and installed |
| **Uninstall...** | installed | Closes BatteryHub, removes its own per-user autostart entry, the shortcuts, files and the Settings → Apps entry. Your settings and battery history **stay** unless you tick *Also remove my settings and battery history* |

The new program file is written next to the old one, read back and checked (SHA-256) before it replaces it, so a failed write never leaves a broken install. Only BatteryHub processes started from the install folder are closed. *Show details* shows the log, also saved to `%TEMP%\BatteryHub-Setup.log`.

BatteryHub also appears in **Settings → Apps → Installed apps** (name, version, publisher, size), where *Uninstall* opens the same window.

Command line for scripts: `/install`, `/update`, `/uninstall`, `/S` (silent), `/autostart=yes|no`, `/desktop=yes|no`, `/nolaunch`, `/nonotify` (no "Update finished" message afterwards), `/purge` (uninstall: also remove settings and history), `/versions` (open the version list).

### Where the files and settings go

| Where the files go | |
|---|---|
| Program | `%LOCALAPPDATA%\Programs\BatteryHub\Taskbar\batteryhub-taskbar.exe`, plus `BatteryHub-Setup.exe` (a copy of the setup that *Uninstall* in Settings runs; a running program cannot delete itself, so uninstalling moves it to `%TEMP%\BatteryHub-Setup-uninstalled.exe`) |
| Settings → Apps entry | `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\BatteryHub Taskbar` |
| Shortcuts | Desktop and `Start Menu\Programs\BatteryHub\BatteryHub Taskbar.lnk` |
| Settings | `HKCU\Software\BatteryHub\Taskbar`: `Thresholds` (per device), `RefreshMinutes`, `RefreshOnDeviceChange`, `SameNameJoinPrompt` (DWORD, 0 = no same-name offer, default on), `TaskbarOffset` (DWORD, gap from the clock in pixels), `TaskbarOffsetY` (DWORD, up / down shift in pixels, + = down), `WidgetMonitor` (`all`, `main` or a monitor id), `WidgetBackground`, `AutoCheckUpdates`, `SilentUpdates`, `NotificationIcons`, `ConnectionIcons` (DWORD), `History` (binary, levels an older version left; the 30-day history is in `History.bin`); per device also `IconFile` (path of a custom icon) and the `Merged` subkey (joined connections); `SameNameAsked` remembers pairs whose one-time join offer was already shown, each under its own subkey |
| Autostart | `HKCU\...\Run` → `BatteryHub Taskbar` (if you chose it) |

The original C++ BatteryHub uses different names (`Program Files\BatteryHub`, `HKCU\Software\WirelessBattery`, autostart `WirelessBattery`) and its files and settings are never touched. Only one of the two runs at a time: when both are started, BatteryHub asks which one to keep.

## Problem with a new version? Downgrade and report it

If something breaks after an update, you can always go back to an older version:

- **From v1.6 on:** right-click BatteryHub → *Install another version...* (or *Other versions...* in the setup window) lists every release from GitHub; pick one and click **Go back to ...**. It is downloaded and checked against its SHA-256 checksum like an update.
- **By hand:** open [**Releases**](https://github.com/ferloom/Wireless-Device-Battery-Monitor/releases), download the setup of an earlier version (e.g. `BatteryHub-Taskbar-Setup-v1.5.exe`) and run it. It finds the newer version you have installed and offers to reinstall with its own (older) version.

Your warning levels, device names, options and battery history are kept either way.

*Check for updates* never offers an older version, so the downgrade stays in place until you update again. Versions before v1.1 do not have *Check for updates*; to come back later, run the newer setup.

**Please also report the problem** in [**Issues**](https://github.com/ferloom/Wireless-Device-Battery-Monitor/issues/new) so it can be fixed in the next version. It helps to include:

- the version that has the problem and the one that works (both are shown at the top of the setup window);
- Windows version and taskbar (Windows 11, Windows 10, ExplorerPatcher: normal or small taskbar);
- your devices (e.g. "Logitech PRO 2 LIGHTSPEED on its receiver", "AirPods over Bluetooth");
- what happened and what you expected, ideally with a screenshot of the taskbar.

## Taskbar compatibility

The strip is a small layered window placed inside the taskbar, left of the notification area, the same technique the original uses. It depends on Explorer's window layout, so BatteryHub checks it every second and falls back safely:

| Situation | What BatteryHub does |
|---|---|
| Windows 11, Windows 10, ExplorerPatcher (also the small Windows 10 taskbar) | Strip next to the clock; on the Windows 10 layout the task buttons are narrowed so they never slide under it |
| Explorer restarts | Recreates exactly one strip on the new taskbar (stray strip windows are removed every second) |
| Taskbar height, DPI or theme changes (e.g. after leaving full screen) | Re-renders the strip |
| Vertical taskbar (left or right, Windows 11) | Strip as a column above the notification area; the hover card opens beside the taskbar |
| Unknown Explorer layout, or the strip cannot be placed for 3 s | **One notification-area icon per device** (level drawn in the icon, a short tooltip and the same menu), back to the strip when possible |

### Place the interactive widget inside the notification area (Windows 11)

On a horizontal primary taskbar, the strip can occupy up to eight adjacent notification-area slots while keeping its usual hover cards and right-click menu. It releases spare slots as the strip gets narrower and adds them back when needed. To try this placement:

1. Turn off **Settings → Taskbar → Show as notification-area icons (Windows arranges them)**.
2. Set the DWORD `WidgetInsideTray` to `1` under `HKEY_CURRENT_USER\Software\BatteryHub\Taskbar`, then restart BatteryHub.
3. In Windows taskbar settings, enable the entries named `BatteryHub widget 1/8` through `8/8` as they appear. Keep the active slots together where you want the widget.

If the slots are hidden, separated, or too narrow for the strip, BatteryHub uses its usual placement. To release the slots and return to that placement, set `WidgetInsideTray` to `0` and restart BatteryHub.
