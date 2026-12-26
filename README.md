<img src="assets/AppIcon.png" width="96" alt="TunnelWing app icon">

# TunnelWing

Manage SSH tunnels from the macOS menu bar. TunnelWing uses the same OpenSSH client as Terminal, so it can reuse your host aliases, private keys, and jump hosts. The native interface is built with Rust and AppKit.

**Upgrading from MyTunnel?** Quit MyTunnel before opening TunnelWing. TunnelWing uses your existing Rust profiles, language setting, and Keychain references. [Upgrade instructions](docs/guides/rust-app.md#upgrade-from-mytunnel)

![TunnelWing's main window with tunnel search by name, host, or tag, forwarding rules, and connection controls](docs/guides/rust-main-window.png)

## Quick start

Building from source requires macOS 14 or later, the Xcode Command Line Tools, and Rust 1.89 or later. From the repository root, build and open the release app:

```sh
make app-open
```

If you downloaded the DMG, open it and drag `TunnelWing.app` to Applications. To create a disk image for drag-and-drop installation in Applications, run `make dmg`. The output is in `dist/rust/`. Local builds use an ad-hoc signature by default and have not been notarized by Apple.

Choose **TunnelWing → Language → English** or **Simplified Chinese** to switch languages at any time. On first launch, TunnelWing uses your macOS language preferences. It remembers subsequent selections.

## Connect your first tunnel

1. Choose **File → Import SSH Config…** and select a trusted SSH configuration file, such as `~/.ssh/config`. TunnelWing keeps the alias and file path. When you connect, OpenSSH reads the file's `Include`, `ProxyJump`, and identity settings.
2. If the host already defines a `LocalForward`, `RemoteForward`, or `DynamicForward`, you can connect immediately. For an alias without forwarding rules, click **Edit → Add Rule**, choose **Local**, enter `15432` for the listen address and `db.internal:5432` for the destination.
3. Click **Connect**. For this example, point your database client at `127.0.0.1:15432`. After you close the main window, you can still check status, stop a tunnel, or reconnect from the menu bar.

To create a tunnel manually, enter `user@host` or an SSH alias in **SSH address**, add a forwarding rule, and save. The name defaults to the hostname. The **Advanced** tab contains the SSH port, jump hosts, private key, and reconnect settings. [Create and edit tunnels](docs/guides/rust-app.md#create-your-first-tunnel)

Use **Enable all tunnels** above the search field to start or stop the full list. The switch stays on while any tunnel is connecting, connected, or waiting to retry. To start the remaining tunnels without interrupting active connections, choose **Connect Remaining Tunnels** from the menu bar icon.

Resize the main window to see more tunnels and forwarding rules. Select a tunnel to see its first-hop latency, live transfer rates, and session totals.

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
| `python3 scripts/test-rust-ssh.py` | Start isolated local services and test SSH data transfer and authentication. Requires `asyncssh` and `bcrypt` in the test Python environment. |

[Project status and verification](ROADMAP.md) · [Development guidelines](AGENTS.md)
