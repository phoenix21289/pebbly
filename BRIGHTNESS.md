# Pebbly+ v1.1.0 · Battery and brightness

An independent Windows x64 fork maintained by [phoenix21289](https://github.com/phoenix21289), based on [nixesty/pebbly](https://github.com/nixesty/pebbly).

## Language in the v1.1.0 source

Open **Settings → General → Interface language** and select **English** or **العربية**. The change is saved automatically. English is the default on a fresh install. Turkish and Automatic remain available, and existing language choices are respected.

## Build on Windows

1. Install stable Rust for Windows MSVC, Visual Studio C++ Build Tools and the Windows SDK.
2. Download this fork using **Code → Download ZIP** and extract it to a short, writable path. Keep the hidden `.cargo` folder.
3. Run `Build-Pebbly.cmd` in the project root. The first build needs internet access for dependencies.
4. Exit Pebbly and its settings window, then run `target\quick\pebbly-setup.exe` to install or upgrade.

The installer is unsigned. Install this version manually over Pebbly 0.6.2 to switch to the Pebbly+ update channel. It uses the same installation and data folders. Future updates are checked against [this fork’s releases](https://github.com/phoenix21289/pebbly/releases).

## Adjust your battery alerts
Open Settings → System → Battery thresholds in the right pane. Drag each slider or point at the slider and use the mouse wheel for one percentage point at a time. Settings save automatically.

Full threshold   100% by default. A lower value such as 80% shows “Target reached” when connected to power. The physical charging limit stays under the control of your laptop. At 100%, the status reads “Fully charged”.
Low battery       15% by default. The amber warning applies at or below this level on battery.
Critical battery   5% by default. The red warning takes priority if the charge drops directly into this range.

Critical must stay below Low, and Low below Full. To move Low beyond the current range, move the neighboring threshold first. Changes affect the state immediately. Notifications fire on a new power transition or a threshold crossing.

In Battery, choose whether to show popups when connecting or disconnecting power, reaching the target, and crossing warning levels. Battery display controls the Now Brief row and the optional persistent entry in the pill stack. The Settings previews use example levels of 80% and 62%.

Click the taskbar clock to open Now Brief. Click Battery below Screen time, or click a battery pill while it is visible. Each notification stays in front for four seconds. The dashboard shows your selected levels and the last 24 hours of local samples. Green bars indicate external power, blue indicates battery power, amber indicates Low, and red indicates Critical. Dots mark missing hours. The chart fills in while Pebbly+ runs.

Battery history uses %LOCALAPPDATA%\Pebbly\battery.json and contains only timestamps, charge percentages and power source. Session statistics restart when the power source changes or Pebbly+ starts. Screen time uses Digital Wellbeing when enabled. Average drain requires at least ten minutes and a drop in charge. Time to target is estimated after observing charging for five minutes with a rise in charge. Remaining time, health and cycle count depend on driver support. The battery row hides when no valid battery reading is available.

## Brightness

Settings → System → Brightness enables a separate brightness indicator for displays that report brightness changes to Windows. External monitor buttons may not report changes. The Windows flyout remains unchanged.

## Source and credits

Based on nixesty/pebbly 0.6.0, commit 8268e468188ecd08da68eb5655cdef45ca8f660b. Modified 18 December 2026 to add brightness and battery features, the Pebbly+ name and independent updates. This repository contains the corresponding Rust and Slint code, the original GPL-3.0 license and third-party notices. See [README.en.md](README.en.md) for upstream details and exceptions.
