<!-- Added below every release's changes by .github/workflows/release.yml, which fills in @VERSION@. Keep in step with "Download" in README.md. -->

## Download

Download the file for your system (or find it under _Assets_ below).
BloogBase is a free fan project, so its installers aren't signed with paid
certificates; your system will ask once before the first start:

- **Windows:** [`BloogBase_@VERSION@_x64-setup.zip`](https://github.com/transporthummel/BloogBase/releases/download/v@VERSION@/BloogBase_@VERSION@_x64-setup.zip).
  Open the ZIP and start the installer in it. If "Windows protected your PC"
  appears, click _More info_ → _Run anyway_. Or install BloogBase with winget,
  which gets new versions a little later:
  `winget install transporthummel.BloogBase`.
- **macOS:** [`BloogBase_@VERSION@_aarch64.dmg`](https://github.com/transporthummel/BloogBase/releases/download/v@VERSION@/BloogBase_@VERSION@_aarch64.dmg) (Apple Silicon) or
  [`BloogBase_@VERSION@_x64.dmg`](https://github.com/transporthummel/BloogBase/releases/download/v@VERSION@/BloogBase_@VERSION@_x64.dmg) (Intel).
  Move BloogBase to Applications and start it. When macOS blocks it, open
  _System Settings → Privacy & Security_ and click _Open Anyway_.
- **Linux** (Ubuntu 22.04, Debian 12 or newer): [`BloogBase_@VERSION@_amd64.AppImage`](https://github.com/transporthummel/BloogBase/releases/download/v@VERSION@/BloogBase_@VERSION@_amd64.AppImage) (make it executable and
  start it) or [`BloogBase_@VERSION@_amd64.deb`](https://github.com/transporthummel/BloogBase/releases/download/v@VERSION@/BloogBase_@VERSION@_amd64.deb) for Debian/Ubuntu.

After that, BloogBase keeps itself up to date.
