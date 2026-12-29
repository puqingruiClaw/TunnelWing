<img src="assets/AppIcon.png" width="96" alt="TunnelWing app icon">

# TunnelWing

Manage SSH tunnels from the macOS menu bar. TunnelWing uses the same OpenSSH client as Terminal, so it can reuse your host aliases, private keys, and jump hosts. The native interface is built with Rust and AppKit.

**Upgrading from MyTunnel?** Quit MyTunnel before opening TunnelWing. TunnelWing uses your existing Rust profiles, language setting, and Keychain references. [Upgrade instructions](docs/guides/rust-app.md#upgrade-from-mytunnel)

![TunnelWing's main window with tunnel search by name, host, or tag, forwarding rules, and connection controls](docs/guides/rust-main-window.png)

## Quick start

On an Apple Silicon Mac running macOS 14 or later, download the DMG from [GitHub Releases](https://github.com/puqingruiClaw/TunnelWing/releases/latest). Starting with 0.2.2, the release app and disk image are signed with Developer ID. The DMG carries an Apple notarization ticket.

Quit any running copy of TunnelWing before upgrading. Open the DMG, drag `TunnelWing.app` to Applications, and launch it from there. Reconnect any tunnels that do not start automatically.

Building from source requires macOS 14 or later, the Xcode Command Line Tools, and Rust 1.89 or later. From the repository root, build and open the release app:

```sh
make app-open
```

To create a local disk image, run `make dmg`. Local builds in `dist/rust/` use an ad-hoc signature by default and have not been notarized by Apple. For direct distribution, [sign and notarize a disk image](#sign-and-notarize-a-disk-image).

Choose **TunnelWing → Language → English** or **Simplified Chinese** to switch languages at any time. On first launch, TunnelWing uses your macOS language preferences. It remembers subsequent selections.

## Connect your first tunnel

1. Choose **File → Import SSH Config…** and select a trusted SSH configuration file, such as `~/.ssh/config`. TunnelWing keeps the alias and file path. When you connect, OpenSSH reads the file's `Include`, `ProxyJump`, and identity settings.
2. If the host already defines a `LocalForward`, `RemoteForward`, or `DynamicForward`, you can connect immediately. For an alias without forwarding rules, click **Edit → Add Rule**, choose **Local**, enter `15432` for the listen address and `db.internal:5432` for the destination.
3. Click **Connect**. For this example, point your database client at `127.0.0.1:15432`. After you close the main window, you can still check status, stop a tunnel, or reconnect from the menu bar.

To create a tunnel manually, enter `user@host` or an SSH alias in **SSH address**, add a forwarding rule, and save. The name defaults to the hostname. The **Advanced** tab contains the SSH port, jump hosts, private key, and reconnect settings. [Create and edit tunnels](docs/guides/rust-app.md#create-your-first-tunnel)

Use **Enable all tunnels** above the search field to start or stop the full list. The switch stays on while any tunnel is connecting, connected, or waiting to retry. To start the remaining tunnels without interrupting active connections, choose **Connect Remaining Tunnels** from the menu bar icon.

Press **Command-F** to find a tunnel by name, host, or tag. A single match opens automatically. Click the star next to the tunnel name to pin it to **Favorites**. To connect or disconnect another tunnel without changing the selection, hover over its sidebar row and click the control that replaces the status dot.

Select a connected tunnel to see the session timer, first-hop latency, transfer rates, and totals. Click the connection status to open the session log or the copy icon beside a listening address to copy it. The animated background follows the system appearance and respects **Reduce motion**.

Open **…** in the tunnel details and choose **Duplicate…** to edit a copy or **Export…** to save that tunnel as JSON. Use the **File** menu to export all tunnels or import a saved file. [Copy and transfer saved tunnels](docs/guides/rust-app.md#copy-and-transfer-saved-tunnels)

When migrating scripts, open the tunnel details to copy the equivalent SSH command, compare the forwarding rules that OpenSSH confirmed, and inspect the connection in the session log. [Check the SSH command and forwarding rules](docs/guides/rust-app.md#check-the-ssh-command-and-forwarding-rules)

New profiles require a known host key by default. Verify the fingerprint before connecting to a new host for the first time. Passwords and private-key passphrases are stored in the macOS login keychain. [User guide](docs/guides/rust-app.md)

## Migrate from the Swift app or Core Tunnel

If you used the Swift version of MyTunnel, quit it first. In the new app, choose **File → Import MyTunnel Swift Database…** and select `store.sqlite`. TunnelWing opens the old database read-only and saves imported tunnels in a separate store. [Legacy migration guide](docs/guides/rust-app.md#migrate-from-the-swift-version-of-mytunnel)

If you are moving from Core Tunnel, reuse your OpenSSH configuration or create local, remote, and SOCKS forwards manually. Proprietary `.coretunnel` backups, cloud sync, and AppleScript automation are currently unsupported.

## Development and verification

| Command | Purpose |
| --- | --- |
| `cargo run --locked` | Run the development build. |
| `make test` | Run the Rust unit tests. |
| `make lint` | Check formatting with rustfmt and lint with Clippy. |
| `scripts/test-signing.sh <image.dmg>` | Verify the ticket and check the signed image and its app with Gatekeeper. |
| `python3 scripts/test-rust-ssh.py` | Start isolated local services and test SSH data transfer and authentication. Requires `asyncssh` and `bcrypt` in the test Python environment. |

## Sign and notarize a disk image

For distribution outside the Mac App Store, install Xcode and a [Developer ID Application](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/) certificate with its private key. Run `security find-identity -v -p codesigning`. If you have several Developer ID Application identities, set `CODESIGN_ID` to the full certificate name or its SHA-1 fingerprint.

| Command | Output |
| --- | --- |
| `make app-signed` | A signed app with Hardened Runtime and a secure timestamp in `dist/signed/`. |
| `make dmg-signed` | A fresh signed app and a signed disk image in `dist/signed/`. |
| `make notarize` | A fresh signed disk image submitted to Apple, with the verified result in `dist/notarized/`. |

Signing contacts Apple's timestamp service. Only `make notarize` sends the disk image to Apple. These commands leave the installed app and GitHub releases unchanged.

Before the first submission, save a [notarytool profile](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow) in your login keychain. Replace the account and team placeholders below. Enter an [app-specific password](https://support.apple.com/en-us/102654) at the secure prompt.

```sh
xcrun notarytool store-credentials TunnelWing --apple-id "<apple-account>" --team-id "<team-id>"
make notarize
```

Set `NOTARY_PROFILE` to use another saved profile. After Apple returns `Accepted`, the script attaches the notarization ticket to the DMG so Gatekeeper can check it offline. It verifies the ticket and checks both the disk image and the app mounted from it before writing the final DMG to `dist/notarized/`.

To resume an interrupted wait without another upload, use the original signed DMG and the submission ID printed after upload.

```sh
scripts/notarize.sh dist/signed/TunnelWing-0.3.0.dmg "<submission-id>"
```

[Project status and verification](ROADMAP.md) · [Development guidelines](AGENTS.md)
