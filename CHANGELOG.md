# Changelog

Each section becomes the text of its GitHub Release.

## 0.1.3

- RAM is released on its own. Studio gives it back as soon as you work in another program for 3 seconds, or pause for a moment. No click and no minimizing needed.
- A Studio window that keeps changing size in memory is no longer skipped forever. It is released after one minute at the latest when you are away from it.
- New one-line installer that needs neither Node.js nor Rust.
- New ZIP download for a double-click start.
- `start --always` also turns on start with Windows.
- Releases are now built and published automatically after the tests pass.

## 0.1.2

- `start` lives in the notification area next to the clock and stays on until you quit.
- Menu with Active, Release RAM now, Always on and Quit.
- RAM is released from open windows, not only minimized ones. New Studio windows join automatically.
- Warning when Windows kernel memory, not Studio, is using the RAM.

## 0.1.1

- Boost releases the physical RAM of minimized editors. `--keep-ram` turns it off.

## 0.1.0

- First public release with Boost, trace, bench, analysis, doctor and GLB packing.
