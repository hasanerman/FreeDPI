<p align="center">
  <img src="src-tauri/icons/128x128.png" width="96" alt="FreeDPI logo" />
</p>

<h1 align="center">FreeDPI</h1>

<p align="center">
  One-click DPI bypass for Windows, macOS and Linux.<br />
  Opens Discord and other sites blocked by your internet provider, without a VPN.
</p>

<p align="center">
  <a href="https://hasanerman.github.io/FreeDPI/"><strong>Website</strong></a> ·
  <a href="https://hasanerman.github.io/FreeDPI/tr/"><strong>Türkçe</strong></a> ·
  <a href="../../releases/latest"><strong>Download</strong></a>
</p>

<p align="center">
  <a href="../../releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/hasanerman/FreeDPI?label=release" /></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-informational" />
  <a href="../../releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/hasanerman/FreeDPI/total?label=downloads" /></a>
  <a href="../../stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/hasanerman/FreeDPI?style=flat" /></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/github/license/hasanerman/FreeDPI" /></a>
</p>

<p align="center">
  <img src="docs/screenshots/off.png" width="230" alt="FreeDPI when disconnected" />
  <img src="docs/screenshots/connecting.png" width="230" alt="FreeDPI while searching for a working setting" />
  <img src="docs/screenshots/connected.png" width="230" alt="FreeDPI when connected" />
</p>

---

## Overview

Many internet providers block websites with Deep Packet Inspection (DPI). The filter reads the name of the site in the first packet your computer sends and cuts the connection when it matches a blocklist.

FreeDPI changes how that first packet is sent so the filter can no longer read it, while your traffic still goes directly to the real server. There is no remote server, no account and no speed loss.

You press one button. FreeDPI tries its built-in settings one by one, checks that the sites you chose really open, and keeps the first one that works. Next time it starts with that setting.

## Features

- **One button.** Finds a working setting for your network automatically.
- **Self-healing.** While connected, FreeDPI checks the connection every 45 seconds and switches to another setting if your provider changes its filter. It also reconnects right after your computer wakes from sleep or joins another network, and after a VPN that broke the connection is turned off.
- **Connection at a glance.** The main screen shows how long you have been connected, which setting is in use and the ping to your first test site.
- **Diagnostics.** Debug mode shows a live log and checks your network, DNS, every test site and the engine step by step, then explains each problem in plain words.
- **Notifications** when FreeDPI connects, disconnects, loses the connection or reconnects on its own. They can be turned off.
- **Runs in the background.** Closing the window keeps FreeDPI running in the system tray on Windows and in the menu bar on macOS. Connect, disconnect, open and quit from the tray menu.
- **Start with system.** Optionally starts when you log in and connects on its own.
- **Works for every site.** FreeDPI is not limited to a list. The test sites under Settings > Advanced are only used to check which setting works on your network, and you can add any domain as a test site.
- **DNS protection.** Name lookups avoid your provider's DNS, so poisoned answers cannot redirect you to a block page.
- **Automatic updates.** FreeDPI checks for new versions every 30 minutes and whenever you open the window, announces them inside the app and installs them with one click. Every update is signed and verified before it is installed.
- **Installer.** Start menu and desktop shortcuts on Windows, a standard app bundle on macOS, and a clean uninstaller.
- **English, Turkish and Russian** interface, chosen automatically from your system language.
- **Works with other apps.** Other programs can hand a blocked site to FreeDPI (see [Command line](#command-line)); [kestrel](https://github.com/hasanerman/kestrel) uses this for its "Open in FreeDPI" button.
- **Light and dark theme.** Follows your system setting by default, or pick one under Settings > Theme.

## Supported

| | |
| --- | --- |
| **Windows** | Windows 10 and 11, 64-bit |
| **macOS** | macOS 11 Big Sur or later, Apple Silicon and Intel |
| **Linux** | 64-bit Debian, Ubuntu, Kali and other distributions (.deb or AppImage) |
| **Sites** | Every site. Discord, YouTube, Roblox and Wattpad are built-in test sites, and you can add your own |
| **Regions** | Auto, Türkiye, Russia, Iran, Pakistan, Egypt, Vietnam, Other |
| **Languages** | English, Türkçe, Русский |

FreeDPI has been tested on Turkish providers, including Superonline. Other providers and countries are supported through the general setting list. If FreeDPI does not work on your network, please [open an issue](../../issues) and mention your country and provider.

<p align="center">
  <img src="docs/screenshots/settings.png" width="260" alt="FreeDPI settings" />
</p>

## Install

Download the latest version from the [website](https://hasanerman.github.io/FreeDPI/), which picks the right file for your system, or from [Releases](../../releases/latest).

### Windows

1. Download `FreeDPI_x.y.z_x64-setup.exe` and run it.
2. If Windows SmartScreen shows "Windows protected your PC", click **More info** and then **Run anyway**. This appears because the app is not code-signed yet.
3. Open FreeDPI from the Start menu or the desktop shortcut. It asks for administrator permission once at launch, which the network driver needs.

### macOS

1. Download `FreeDPI_x.y.z_universal.dmg`, open it and drag FreeDPI into Applications.
2. The first time you open it, macOS says the developer cannot be verified. Open **System Settings > Privacy & Security** and click **Open Anyway**. This appears because the app is not notarized yet.
3. Connect with the power button. macOS may ask for your password once so FreeDPI can set the system proxy.

### Linux

1. Download `FreeDPI_x.y.z_amd64.deb` (Debian, Ubuntu, Kali) or `FreeDPI_x.y.z_amd64.AppImage` (any distribution).
2. Install the .deb from a terminal in the download folder: `sudo apt install ./FreeDPI_*_amd64.deb`. For the AppImage, run `chmod +x FreeDPI_*.AppImage` and open it.
3. Connect with the power button. On GNOME and KDE, FreeDPI sets the system proxy for you. On other desktops such as Xfce, Firefox picks it up through the GNOME proxy settings, and FreeDPI shows the proxy address (`127.0.0.1:18080`) for apps that need it. Use **Open Discord with FreeDPI** for Discord.

## Linux notes

FreeDPI on Linux uses the same built-in engine as on macOS: a local proxy on `127.0.0.1:18080` that splits the first TLS packet. It needs no root rights and no kernel module.

**Which apps use it automatically.** FreeDPI sets the system proxy through GNOME settings and, on KDE, through the KDE proxy settings. Apps that follow the system proxy pick it up when they start:

| Desktop | Firefox | Chromium, Chrome, Brave | Discord |
| --- | --- | --- | --- |
| GNOME | Automatic | Automatic | Open Discord with FreeDPI |
| KDE Plasma | Automatic | Automatic | Open Discord with FreeDPI |
| Xfce (Kali default), others | Automatic | Start it with `--proxy-server=http://127.0.0.1:18080` | Open Discord with FreeDPI |

Restart a browser after connecting if it was already open.

**Manual proxy.** While connected, the main screen shows the proxy address. Any app with proxy settings can use it as an HTTP and HTTPS proxy.

**Discord.** The **Open Discord with FreeDPI** button finds Discord installed from the .deb package, a tarball in `/opt`, or Flatpak, closes it, and opens it again through FreeDPI.

**Tray icon.** The tray menu needs a system tray. GNOME needs the AppIndicator extension; Xfce, KDE and most other desktops show it out of the box.

**Start with system** adds `~/.config/autostart/freedpi.desktop`.

**Uninstall.** Remove the FreeDPI package with your package manager (`dpkg -l | grep -i freedpi` shows its name, then `sudo apt remove <name>`), or delete the AppImage. Settings and logs are in `~/.config/com.freedpi.desktop` and `~/.local/share/com.freedpi.desktop`.

**Updates.** The AppImage updates itself like the Windows and macOS versions. For the .deb package, download the new .deb from Releases and install it over the old one.

## macOS notes

**Keystroke permission prompt.** macOS may show a dialog saying FreeDPI wants to receive keystrokes from any application. Click **Deny**. FreeDPI never reads your keyboard and does not need this permission. The prompt is triggered by the desktop framework the app is built on, not by FreeDPI itself. Denying it does not affect any feature, and macOS stops asking after you deny it.

**Open FreeDPI before Discord.** On macOS, FreeDPI works through the system proxy, so apps pick it up when they start. Connect FreeDPI first and then open Discord. If Discord was already open, use the **Open Discord with FreeDPI** button in the app, or quit Discord and open it again. Turning on **Start with system** makes this automatic after a restart.

## Settings

**Region** decides which settings are tried first. Auto tries all of them and works everywhere, so you only need to change it if connecting takes long.

**Test sites**, under **Advanced**, are the sites FreeDPI opens to confirm that a setting works. They do not limit what gets unblocked: once connected, FreeDPI works for every site. Turn on the sites you care about most, and add a domain if a site you use is blocked but not in the list.

**Only test sites**, also under **Advanced**, applies the bypass only to the test sites and their related domains. The rest of your traffic is left completely untouched. Blocked sites that are not in the list will not open while this is on. It is off by default.

**Custom setting**, also under **Advanced**, is tried before the built-in settings. On Windows it takes GoodbyeDPI flags (for example `-5 --set-ttl 5`); on macOS and Linux it takes proxy options such as `tlsrec=sni+1 split=2 disorder=1 chunk=40 delay=5`. FreeDPI manages the DNS and site-list flags itself, so those are not accepted.

**Excluded sites** (macOS and Linux), also under **Advanced**, always use your normal connection. Use it for banking or work sites that break when their traffic is changed.

**Local proxy** (macOS and Linux): FreeDPI listens on `127.0.0.1:18080` for both HTTP and SOCKS5, so apps that only support SOCKS5 can use it too.

**Help**, also under **Advanced**, has a button that copies diagnostics (version, settings, status and recent log lines, with no personal data) and a button that opens a new issue on GitHub.

**Debug** is for finding out why something does not open. Turning on **Debug mode** shows a live log under the power button. **Run diagnostics** checks, in one go:

- your network: internet, IPv6, an active VPN, another system proxy,
- DNS: your provider's answer compared with secure DNS, so fake or blocked answers stand out,
- every test site, step by step (DNS, TCP, HTTPS) and with timings, directly and through FreeDPI,
- games: whether Safe Internet is on (Türkiye) and whether UDP stays up for 20 seconds,
- the engine: GoodbyeDPI and the WinDivert driver on Windows, the local proxy and system proxy on macOS and Linux, plus Kaspersky or other DPI tools that get in the way.

**Test all settings**, next to Run diagnostics, tries every setting while FreeDPI is off and shows which ones work and how fast. The fastest one is tried first from then on. Press it again to stop the test.

Each problem comes with a short explanation, such as "connection reset: most likely DPI blocking". The report can be copied or saved as a file to attach to an issue. Your local IP address is masked in it.

<p align="center">
  <img src="docs/screenshots/debug.png" width="260" alt="FreeDPI debug mode with live log" />
</p>

**After VPN** reconnects FreeDPI on its own when a VPN or another network change has broken the connection. As soon as the VPN is turned off or the network changes again, FreeDPI connects again without a click. It is on by default.

**Notifications** turns the connect, disconnect and reconnect notifications on or off.

**Language** switches between English, Turkish and Russian.

The GitHub icon at the bottom of Settings opens this repository.

## Antivirus warnings

A few antivirus engines may flag the Windows installer. On VirusTotal, version 0.1.5 was flagged by 2 of 71 engines, both machine-learning based (SecureAge and Trapmine). Major engines such as Microsoft Defender, Kaspersky, BitDefender, ESET and Avast reported it as clean.

This is a false positive. Machine-learning scanners judge files by how they look rather than by known threats, and the FreeDPI installer has several traits they weigh as risky:

- It is a new file with no reputation yet, and every release produces a new one.
- It is an installer that unpacks other programs, including a network driver, and asks for administrator rights.
- It is not code-signed yet.

The full source code is in this repository, and the bundled third-party binaries are listed with their checksums in [third_party](third_party/README.md), so you can verify everything yourself. Code signing is planned and should remove most of these warnings.

## How it works

| | Windows | macOS and Linux |
| --- | --- | --- |
| Engine | [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) with the WinDivert driver | Built-in engine written in Rust |
| Scope | All apps, transparently | Apps that use the system proxy, including browsers and Discord |
| DNS | Selectable resolver (Yandex, Cloudflare, Quad9, AdGuard or System DNS) | DNS over HTTPS (Cloudflare, Google, Quad9, AdGuard or custom) |
| Permissions | Administrator, once at launch | macOS: your password, once, to set the system proxy. Linux: none |

The macOS engine runs a local proxy on `127.0.0.1:18080`. It splits the first TLS packet (the ClientHello) into several TCP segments or TLS records, so the site name never appears in one piece, and it can send the first segment out of order. The same engine is covered by tests on both platforms in CI.

## What FreeDPI can and cannot bypass

FreeDPI works on your own computer and connects straight to the site. It does not send your traffic through any server, so it can only beat blocks that look at the content of your connection.

| Block | What it does | FreeDPI |
| --- | --- | --- |
| DPI / SNI filtering | Reads the site name in the connection and cuts it | Bypassed: the connection is split and reordered so the filter cannot read it |
| DNS blocking | Your provider's DNS returns a fake address | Bypassed: FreeDPI uses its own DNS (secure DNS on macOS and Linux) |
| Plain HTTP filtering | Reads the Host header of `http://` sites | Bypassed |
| QUIC / HTTP/3 blocking | Drops UDP traffic to sites | Handled: browsers fall back to normal HTTPS, which FreeDPI covers |
| Partial IP blocking on Cloudflare | Only some Cloudflare addresses of a site are blocked | Helps on macOS and Linux: FreeDPI tries other Cloudflare addresses |
| Full IP blocking | Every address of the site is unreachable | **Not possible.** Only a VPN or a proxy server abroad helps |
| Safe Internet (Türkiye) and cut UDP | The provider filters the line; online games may disconnect after a few seconds | **Not possible**, but FreeDPI detects it and shows how to have it turned off for free |
| Whitelists and shutdowns | Only approved sites work, or the internet is cut | **Not possible** |
| Strict stateful DPI with active probing | Reassembles split packets and tests the server | Partly: try **Test all settings** and a **Custom setting**; often a VPN is needed |

In practice FreeDPI works well in countries that rely on DPI and DNS blocking, such as Turkey and Russia. In China, Iran and Turkmenistan most large services are blocked by IP address, so FreeDPI alone is not enough there. Run diagnostics tells you when a site is blocked by IP, so you know when FreeDPI cannot help.

## Privacy

FreeDPI has no accounts, analytics or telemetry. It only connects to:

- the sites you selected, to check that they open and to measure ping,
- a DNS resolver to look up site addresses: on Windows, Yandex DNS (`77.88.8.8:1253`) by default or your chosen resolver under Settings > Advanced; on macOS and Linux, Cloudflare, Google, Quad9, AdGuard or your custom DNS over HTTPS server,
- GitHub, to check for new versions,
- `aileprofili.com`, the test pages of the official Safe Internet service, only when your region is Türkiye, or Auto with the app in Turkish: when FreeDPI starts, when the network changes and when you ask for a check,
- a few well-known servers (Cloudflare, Google, Quad9, Microsoft) to tell an internet outage from a block, and public STUN servers of Google and Cloudflare for the UDP test, which runs with diagnostics and once per network when Safe Internet is on.

FreeDPI is not a VPN. It does not hide your IP address or encrypt your traffic beyond what the sites themselves already do. Your provider can still see which servers you connect to; FreeDPI only stops its filter from blocking them. On Windows, DNS lookups are sent to the resolver unencrypted.

## Troubleshooting

**"No setting worked on this network."** Check that your internet connection works, then try again. Choosing your region in Settings can help. A test site that does not answer at all is left out of the check when another one opens. If it still fails, open an issue with your country and provider.

**Windows: nothing works and Kaspersky is installed.** Kaspersky blocks the WinDivert network driver. Uninstalling Kaspersky completely is required. Disabling it is not enough.

**Windows: "Your connection is not private" (`NET::ERR_CERT_AUTHORITY_INVALID`) on a site that should open.** Your browser uses its own Secure DNS, which skips FreeDPI. Turn it off: in Chrome, Edge or Brave open **Settings > Privacy and security > Security > Use secure DNS**; in Firefox open **Settings > Privacy & Security > DNS over HTTPS** and choose **Off**. Run diagnostics shows a warning when a browser has it on.

**Online games disconnect or lose packets after a few seconds (Türkiye).** New internet lines often come with the provider's Safe Internet (Güvenli İnternet) profile on, and it can get in the way of games. FreeDPI checks for it and shows a notice. FreeDPI cannot bring back packets your provider drops; have the profile turned off, which is free:
1. Open the [regulator's page](https://www.guvenlinet.org.tr/basvuru), find your provider and use one of the listed ways (text message, phone or online account).
2. Wait a few minutes and restart the modem.
3. Press **Check again** in FreeDPI, with FreeDPI disconnected on Windows.

The UDP test only covers UDP in general. If it passes and one game still disconnects, that game's server or port may be blocked on its own.

**The same error with Secure DNS off.** Some providers answer blocked names with the address of their own block page, whose certificate is not valid. If the browser asked while FreeDPI was off or reconnecting, it can keep that answer for several minutes. Open `chrome://net-internals/#dns` and press **Clear host cache**, then `chrome://net-internals/#sockets` and press **Flush socket pools**, or restart the browser completely. Do not click through the warning. Connecting FreeDPI before you open the browser avoids it.

**School or workplace networks.** These usually sit behind a firewall (FortiGate, Sophos, Palo Alto and similar) that is stricter than an internet provider. Run diagnostics on that network and look for:
- *Secure connections are decrypted and inspected*: the network (or an antivirus) reads your HTTPS traffic. FreeDPI cannot work there.
- *All secure DNS servers were blocked* or *the DNS server FreeDPI uses on Windows cannot be reached*: choose **System DNS** under **Settings > Advanced** and connect again.
- *Blocked by IP address*: the network only lets approved sites through. FreeDPI cannot help.
- *This network sends you to a sign-in page*: log in to the Wi-Fi in your browser first.
- *System clock is wrong*: turn on automatic date and time; a wrong clock breaks every secure site.
- Otherwise try **Test all settings** and a **Custom setting**. On Windows you also need administrator rights, which school computers often do not give.

Whether you use FreeDPI on a network you do not own is your decision; it may break that network's rules.

**macOS: a site opens in the browser but not in an app.** The app was probably started before FreeDPI connected. Quit the app and open it again.

**macOS or Linux: no internet after FreeDPI was force-killed.** Opening FreeDPI again resets the system proxy automatically, or restores the proxy you had before. If you need to reset it manually (for example after `kill -9`):
- **macOS:** turn off Web Proxy and Secure Web Proxy in **System Settings > Network > Wi-Fi > Details > Proxies**, or run `networksetup -setwebproxystate Wi-Fi off` and `networksetup -setsecurewebproxystate Wi-Fi off` (replace `Wi-Fi` with your service name from `networksetup -listallnetworkservices`).
- **Linux (GNOME):** run `gsettings set org.gnome.system.proxy mode none`.
- **Linux (KDE):** run `kwriteconfig6 --file kioslaverc --group "Proxy Settings" --key ProxyType 0` (or `kwriteconfig5`).

**Discord voice channels.** Discord voice uses UDP. FreeDPI does not change it on any system: the Windows engine works on web and DNS traffic, and the proxy on macOS and Linux only carries TCP. If text chat works but voice does not, please open an issue with your provider.

**Log files.** FreeDPI writes a log to `%LOCALAPPDATA%\com.freedpi.desktop\logs` on Windows, `~/Library/Logs/com.freedpi.desktop` on macOS and `~/.local/share/com.freedpi.desktop/logs` on Linux. The Copy diagnostics button and the Debug report include the most recent lines.

**Discord stays on "Starting..." or a black screen while FreeDPI is connected.** If Run diagnostics shows every Discord site as OK, the network is fine and the Discord installation itself is stuck. Quit Discord from the tray, delete `%LOCALAPPDATA%\Discord` and `%APPDATA%\discord`, and install Discord again. Your account and servers are not affected.

**Removing all data.** The Windows uninstaller has a "Delete the application data" checkbox that also removes settings and logs.

**Another DPI tool is running.** Close GoodbyeDPI, zapret or similar tools before connecting. FreeDPI stops an old GoodbyeDPI service automatically on Windows.

## Status and bug reports

FreeDPI is under active development. Bugs are fixed as they are reported, and fixes reach you through the automatic updater. If something does not work, please [open an issue](../../issues) with:

- your operating system and FreeDPI version (shown next to the GitHub icon at the bottom of Settings),
- your country and internet provider,
- what you expected and what happened,
- the output of **Settings > Advanced > Copy diagnostics**.

Planned next: code signing for Windows and macOS, and an Android version.

Linux support is new. If something does not work on your distribution or desktop, please open an issue and mention both.

## Translations

The website is available in English, Türkçe, Русский, Deutsch, 简体中文, العربية, فارسی, Tiếng Việt and اردو, and anyone can add a language or fix a translation:

- **Small fix:** open the file for your language in [`langs/`](langs/), click the pencil icon, change the text and open a pull request. No setup needed.
- **New language:** copy [`langs/en.json`](langs/en.json) to a file named after your language code (for example `es.json`), translate the texts and open a pull request.
- **Bigger changes:** fork the repository, change the language files, the site template in [`scripts/build-site.mjs`](scripts/build-site.mjs) or the app texts, preview with `npm run site`, and open a pull request with everything at once.

[`langs/README.md`](langs/README.md) explains every field. The app itself is translated in [`src/i18n.ts`](src/i18n.ts) and [`src-tauri/src/i18n.rs`](src-tauri/src/i18n.rs); new app languages are welcome too.

## Command line

| Argument | What it does |
| --- | --- |
| `--tray` | Starts hidden in the tray and connects. Used by Start with system. |
| `--add-site <domain>` | Adds the domain to your test sites and connects, or reconnects if FreeDPI is already on. If FreeDPI is already running, the running copy handles it. |

```
FreeDPI.exe --add-site example.com
```

## Changelog

See [CHANGELOG.md](CHANGELOG.md). The notes for each version are also shown in the app when an update is available.

## Build from source

Requirements: Node.js 22 or later, Rust stable, and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your operating system.

```
npm install
npm run tauri dev
```

Run the tests:

```
cargo test --manifest-path src-tauri/Cargo.toml
```

Debug builds on Windows do not request administrator rights, so the engine only starts in a release build or from an elevated terminal. Release installers are built by GitHub Actions.

### Project layout

```
src/                     User interface (TypeScript, no framework)
src-tauri/src/
  controller.rs          Connect, disconnect and self-healing logic
  catalog.rs             Regions, setting lists and test sites
  probe.rs               Checks whether the selected sites open
  network.rs             Sleep and network change detection, ping
  log.rs                 Log file with levels and live log
  diag.rs                Debug mode diagnostics (network, DNS, sites, engine)
  safenet.rs             Safe Internet and UDP checks
  notify.rs              Desktop notifications
  tray.rs                Tray icon and menu
  autostart.rs           Start with system (Task Scheduler, LaunchAgent)
  updater.rs             Signed automatic updates
  engine/driver.rs       Windows engine (GoodbyeDPI)
  engine/proxy/          Cross-platform proxy engine (TLS split, DNS over HTTPS)
  engine/sysproxy.rs     macOS system proxy
  engine/linuxproxy.rs   Linux system proxy (GNOME, KDE)
src-tauri/resources/     Bundled GoodbyeDPI and WinDivert binaries for Windows
third_party/             Licenses and checksums of bundled components
docs/                    Website (GitHub Pages), live demo, screenshots and social preview
langs/                   Website translations, one JSON file per language
scripts/build-site.mjs   Builds the website pages from langs/
```

## Disclaimer

FreeDPI is a general-purpose networking tool made for education, research and personal use. It changes how your own computer sends its packets. It does not host, provide or distribute any content, and it does not route your traffic through any third-party server.

You are responsible for how you use FreeDPI and for following the laws and regulations that apply where you live. The authors do not encourage any use that breaks local law.

FreeDPI is provided "as is", without warranty of any kind, as described in the GNU General Public License v3.0. The authors are not liable for any damage or legal consequence arising from its use.

## License

FreeDPI is released under the [GNU General Public License v3.0](LICENSE).

Bundled third-party components keep their own licenses. See [third_party](third_party/README.md) for details and checksums.

FreeDPI is an independent project and is not affiliated with GoodbyeDPI or its authors. Thanks to [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) and [WinDivert](https://github.com/basil00/WinDivert), which power the Windows engine.
