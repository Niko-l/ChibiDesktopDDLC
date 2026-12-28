# ChibiDesktopDDLC

**English** | [Українська](README.uk.md)

Chibis from Doki Doki Literature Club walk around your Windows desktop. A lightweight app written in Rust: a single 1 MB file that uses about 15 MB of memory.

> **Unofficial, free fan-made project.** Not affiliated with or endorsed by Team Salvato. Characters and images belong to their respective owners. If you are a rights holder and want the images removed, please open an Issue.

## Download

Get `ChibiDesktop.exe` from [Releases](https://github.com/Niko-l/ChibiDesktopDDLC/releases/latest) and run it. No installation needed (64-bit Windows 10/11). Windows may warn about an unknown publisher because the file is not signed.

## Features

- Sayori, Natsuki, Yuri and Monika walk, run and hop around. Click one and she jumps twice with a different face.
- **Desktop mode:** they stay on the desktop, below all your windows.
- **Taskbar and windows mode:** they walk along the taskbar and the top edges of windows, leap between them, ride a window while you drag it, and fall when it closes.
- **Drag them:** hold and move a chibi anywhere. In taskbar and windows mode, drop one on a window and she hops onto its top edge. Drop her at the left or right edge of the screen and she slides out and is turned off; turn her back on in the **Characters** menu.
- **Hide behind…:** choose programs the chibis stay behind (File Explorer by default).
- **Sleeps during fullscreen apps:** 0% CPU and under 1 MB of memory in use while you play.
- Optionally hides when a window is maximized.
- Choose the characters, size and speed, and whether the app starts with Windows.
- Menu languages: English, Ukrainian, Chinese, Polish.

## Settings

Click the Sayori icon in the system tray, next to the clock (it may be hidden under the `^` arrow). Settings are saved to `%APPDATA%\ChibiDesktop\config.txt`.

"Start with Windows" remembers where the file is. If you move the file, turn the option off and on again.

The chibis stay on the primary monitor.

## Building

Requires [Rust](https://rustup.rs); Python is only needed to embed the icon.

```
cargo test
cargo build --release
python tools\set_icon.py assets\app.ico target\release\chibi-desktop.exe
```

## Credits

Characters: Doki Doki Literature Club! © Team Salvato, https://ddlc.moe. Not for sale.