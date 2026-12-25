# Changelog

## 1.0.9

- FreeDPI now detects the provider's Safe Internet profile in Türkiye, which can make online games disconnect, and shows how to have it turned off for free. FreeDPI cannot undo this filter itself.
- Diagnostics have a new Games section: the Safe Internet profile and a 20 second UDP test that notices when UDP works at first and then stops.
- A short internet outage no longer turns FreeDPI off. It keeps the current setting, and if you connect without internet it connects by itself once the internet is back.
- One test site that is down no longer makes every setting fail; it is left out of the check and shown on the main screen.
- A test site that only answers now and then no longer makes FreeDPI disconnect and search again while your other sites open. Fewer reconnects also mean fewer moments in which the browser can pick up a fake address from the provider.
- The README explains how to clear a fake address that the browser has remembered, which causes "Your connection is not private" even with Secure DNS off.
- Windows: if the chosen DNS server does not answer, FreeDPI switches to another one for that connection and tells you.
- Test all settings can be stopped, and no longer blocks quitting or updating.
- Diagnostics now really show when a site is blocked by IP address, and no longer report an idle VPN adapter or a single unusual certificate as a problem.
- Disconnect during an automatic reconnect now stays disconnected, and waking from sleep is noticed on Windows.
- macOS and Linux: much faster fallback when secure DNS or some Cloudflare addresses are blocked; names on your local network stay local; SSH, mail and similar connections start without a delay; uploads no longer hold up downloads; the proxy keeps its port after a reconnect; your own proxy settings are restored after disconnecting.
- Messages raised while Settings is open are now visible.

## 1.0.8

- Diagnostics now check whether secure connections are decrypted and inspected (common on school and workplace firewalls, and by some antivirus software) and name who issued the certificate, since FreeDPI cannot work on such networks.
- Diagnostics now detect a Wi-Fi sign-in page (school, hotel or café networks) and a wrong system clock, both of which make every site fail.
- Diagnostics run while FreeDPI is off now suggest connecting and running them again.
- Clearer DNS hints for school and workplace networks, and a README section on them.

## 1.0.7

- After a few successful connections, FreeDPI asks once whether you would like to star the project on GitHub. "Maybe later" asks again in a week, and "Don't show again" turns it off for good.

## 1.0.6

- Diagnostics now detect sites that are blocked by IP address and say clearly that FreeDPI cannot bypass this; Settings > Advanced > Help and the README list what FreeDPI can and cannot bypass.
- On macOS and Linux the local proxy tries all addresses of a site in parallel and, when a Cloudflare site's addresses are blocked, connects through another Cloudflare address.
- The "no setting worked" message now mentions IP blocking.

## 1.0.5

- Added a custom setting under Settings > Advanced, tried before the built-in settings: GoodbyeDPI flags on Windows, proxy options on macOS and Linux.
- Added Test all settings to Debug: it tries every setting, shows which ones work and how fast, and moves the fastest to the front.
- Added excluded sites on macOS and Linux: they always use your normal connection.
- The local proxy on macOS and Linux now also accepts SOCKS5 on the same port.
- Diagnostics on Windows now warn when Chrome, Edge, Brave, Opera, Yandex Browser or Firefox uses its own Secure DNS, which skips FreeDPI and can cause "Your connection is not private" errors.
- Added a troubleshooting entry and website FAQ for certificate errors caused by browser Secure DNS.

## 1.0.4

- Added region presets for Iran, Pakistan, Egypt and Vietnam alongside Turkey and Russia, with region-aware profile ordering on Windows, macOS and Linux.
- Added Windows GoodbyeDPI profiles using `--fake-from-hex`, `--fake-gen`, `--fake-resend` and `--frag-by-sni` for stricter DPI networks.
- Added multi-record TLS splitting (`tlsrec=a,b`) and multi-segment chunking (`chunk=N`) around the SNI in the macOS/Linux Rust proxy.
- Added an optional custom DoH server URL on macOS/Linux, IPv6 (`AAAA`) DoH fallback, and selectable Windows DNS resolvers (Yandex, Cloudflare, Quad9, AdGuard or System DNS) under Settings > Advanced.
- Expanded diagnostics block-page IP detection (including Iran `10.10.34.34`–`36` and DNS sinkholes) and wired diagnostics to test the selected DNS / custom DoH server.

## 1.0.3

- Updates now download while FreeDPI is still connected, show download progress, and keep the retry banner if downloading fails.
- macOS and Linux now clean up the system proxy on termination signals and panics, and README explains how to reset it after a force-kill.
- macOS and Linux DNS-over-HTTPS now uses RFC 8484 wire format with Cloudflare, Google, Quad9, and AdGuard, remembers the last working resolver, and warns in diagnostics if all DoH servers fail.
- Plain HTTP requests on macOS and Linux now go through DPI desync, and the local proxy enforces a 5-minute idle timeout and a 512-connection limit.
- Linux now highlights the manual proxy address when no supported desktop proxy setting is available.
- Fixed a connect/disconnect race condition, Russia QUIC-blocking profiles on Windows, dark-mode Connected badge contrast, Debug button wrapping in Russian/Turkish, Windows crash recovery, and per-process temp files.
- Added Russian to the Windows installer and a CI version-parity check.

## 1.0.2

- Other apps can hand a blocked site to FreeDPI with `--add-site <domain>`: the site is added to your list and FreeDPI connects, or reconnects if it was already on. kestrel uses this for its "Open in FreeDPI" button.

## 1.0.1

- Shows the ping to your first test site on the main screen while connected, updated every 5 seconds.
- The log uses the same setting numbers as the main screen.

## 1.0.0

- New Debug section in Settings. Debug mode shows a live log on the main screen.
- Run diagnostics checks your network, DNS, every test site and the engine, and explains each problem in plain words: DNS blocking, connection resets, timeouts, certificate errors, a VPN or another proxy in the way, Kaspersky, or another DPI tool.
- The DNS check compares your provider's DNS with secure DNS and flags fake or blocked answers.
- The site check measures DNS, TCP and HTTPS step by step, directly and through FreeDPI, so you can tell a DPI block from a site that is down.
- Copy the diagnostics report or save it as a file. Your local address is masked.
- The log now records every setting tried, how long it took and why a test site failed.

## 0.1.19

- Updates show up without restarting FreeDPI: it checks every 30 minutes and every time you open the window.
- New After VPN setting: when a VPN or a network change breaks the connection, FreeDPI reconnects on its own once the VPN is turned off or the network changes again. On by default.

## 0.1.18

- Linux support with .deb and AppImage packages.
- On Linux, FreeDPI sets the GNOME and KDE system proxy and shows the proxy address for other apps.

## 0.1.17

- Notifications when FreeDPI connects, disconnects or cannot connect.
- Turn notifications on or off under Settings > Notifications.

## 0.1.16

- Shows how long you have been connected.
- Notifies you when the connection stops working and when FreeDPI reconnects.

## 0.1.15

- Release notes now appear in the update banner.

## 0.1.14

- Choose between system, light and dark theme in Settings.

## 0.1.13

- Reconnects right after the computer wakes from sleep or the network changes.
- Connection checks are skipped while offline, so a lost Wi-Fi no longer triggers a needless search.
- New Help section under Settings > Advanced: copy diagnostics and report a problem.
- FreeDPI now keeps a log file to make bug reports easier to investigate.
- Release notes are shown in the update banner.
- Dark theme that follows the system setting.
- Screen reader improvements.

## 0.1.12

- Ice blue power button when disconnected.

## 0.1.11

- White theme and accordion settings with descriptions.

## 0.1.10

- Only test sites mode.

## 0.1.9

- Stops the WinDivert driver before installing and updating.
