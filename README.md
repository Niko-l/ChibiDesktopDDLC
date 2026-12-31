# ChibiDesktopDDLC 2: ChibiSnow

**English** | [Українська](README.uk.md)

It snows on your Windows desktop, and chibis from Doki Doki Literature Club have snowball fights in it. A lightweight app written in Rust: a single 1 MB file.

> **Unofficial, free fan-made project.** Not affiliated with or endorsed by Team Salvato. Characters and images belong to their respective owners. If you are a rights holder and want the images removed, please open an Issue.

## Download

Get `ChibiSnow.exe` from [Releases](https://github.com/Niko-l/ChibiDesktopDDLC/releases/latest) and run it. No installation needed (64-bit Windows 10/11). Windows may warn about an unknown publisher because the file is not signed.

Coming from ChibiDesktop 1.x? See [Updating](#updating-from-1x). Version 1.2.0, without snow, is still [available](https://github.com/Niko-l/ChibiDesktopDDLC/releases/tag/v1.2.0).

## Features

- **Snow** falls over the screen and piles up on windows and the taskbar. Drag a window and its snow slides and crumbles; close it and the snow falls down.
- **The window you work in stays clear:** snow falls behind the active window and only settles on its top edge.
- **Snow on their heads:** close, minimize or shake a snowy window above a chibi and the snow lands on her head. The pile grows while it falls, then she shakes it off. Works in taskbar and windows mode.
- **Snowball fight:** a 60-second round with a scoreboard and a saved record. Start it from the tray menu.
- **Snowballs on their own:** when there is snow, the chibis throw one at each other now and then. Can be turned off.
- **Snowfall:** off, light, steady or heavy. **Clear snow** melts everything that has piled up.
- **Taskbar and windows mode:** they walk along the taskbar and the top edges of windows, leap between them, ride a window while you drag it, and fall when it closes.
- **Desktop mode:** they stay on the desktop, below all your windows. During a fight they come out to the windows.
- **Drag them** with the mouse; click one and she jumps. Drop her at the left or right edge of the screen and she is turned off; turn her back on in the **Characters** menu.
- **Hide behind…:** choose programs the chibis stay behind.
- **Sleeps during fullscreen apps**, and optionally hides when a window is maximized.
- Choose the monitors, characters, size and speed, and whether the app starts with Windows.
- Menu languages: English, Ukrainian, Chinese, Polish.

## Settings

Click the Natsuki icon with a snow cap in the system tray, next to the clock (it may be hidden under the `^` arrow). Settings are saved to `%APPDATA%\ChibiSnow\config.txt`.

"Start with Windows" remembers where the file is. If you move the file, turn the option off and on again.

## Automatic updates

Since 2.2.0, ChibiSnow checks this repository's latest release each time it starts. If there is a newer version, it downloads it in the background, verifies its SHA-256 checksum and replaces the file; the new version runs the next time you start the app. It only contacts GitHub and sends no personal data. To turn this off, untick **Update automatically** in the tray menu.

If the app is in a folder it cannot write to, such as Program Files, update it by hand.

## Updating from 1.x

1. In the old ChibiDesktop menu, turn off **Start with Windows** if it is on, then choose **Exit**.
2. Run `ChibiSnow.exe`. On first start it copies your ChibiDesktop settings, except where the chibis walk: they now start on the taskbar and windows.
3. Delete `ChibiDesktop.exe`. If both run, you get two sets of chibis.

## Building

Requires [Rust](https://rustup.rs); Python is only needed to embed the icon.

```
cargo test
cargo build --release
copy target\release\chibi-snow.exe ChibiSnow.exe
python tools\set_icon.py assets\app.ico ChibiSnow.exe
```

## Credits

Characters: Doki Doki Literature Club! © Team Salvato, https://ddlc.moe. Not for sale.
