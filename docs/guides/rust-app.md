# TunnelWing user guide

TunnelWing manages SSH tunnels from the macOS main window and menu bar. The disk image contains the complete application, which uses the system OpenSSH client. Development builds are ad-hoc signed and have not been notarized by Apple.

![Tunnel list, connection controls, and local forwarding rules in the TunnelWing main window](rust-main-window.png)

## Upgrade from MyTunnel

TunnelWing is the new name for MyTunnel starting with version 0.2.0. If you used the Rust app, your saved tunnels are ready to use. You do not need to export or import them.

1. Note which tunnels are running, then quit MyTunnel. Quitting closes the SSH connections. Running both apps at once can cause port conflicts.
2. Open the new DMG and drag `TunnelWing.app` to Applications. The new name means the installer leaves `MyTunnel.app` in place. Update any login items or scripts that launch the old app.
3. Open TunnelWing. Tunnels with **Connect on launch** start automatically. Reconnect other tunnels as needed. Check that the forwarding rules you use are listed under **Confirmed Forwards**.

Both versions read the same `~/Library/Application Support/MyTunnel/Rust/` directory. Leave it in place even if you remove the old application. It contains the profiles and language choice. TunnelWing keeps the notification preference and looks up existing passwords and passphrases in the same login keychain. macOS may ask you to authorize access again.

If your profiles are in the original Swift app, follow [the Swift migration steps](#migrate-from-the-swift-version-of-mytunnel) instead.

## Switch the interface language

Open **Language** in the application menu or the menu bar icon's menu. Choose **Simplified Chinese** or **English**. Open windows and the session log switch immediately. Active tunnels keep running, and the editor preserves unsaved changes.

On first launch, TunnelWing uses whichever of Chinese or English appears first in your macOS preferred languages. It defaults to English if neither appears. Your manual selection persists across launches. macOS controls the language of system buttons in file pickers and permission dialogs.

## Create your first tunnel

1. Click **+** in the sidebar or choose **File → New Tunnel…**. In **SSH address**, enter the alias, hostname, or `user@host` you normally pass to `ssh`, such as `developer@bastion.dev`. The name defaults to the hostname if you leave it blank.
2. In the first rule, select **Local**, enter `15432` for the listen address and `db.internal:5432` for the destination. Click **Add Rule** for additional ports.
3. Click **Save**, then **Connect**. Once the status reads **Connected**, point your database client at `127.0.0.1:15432`.

![General tab in the tunnel editor, forwarding local port 15432 to a development database](rust-tunnel-editor.png)

Use **Advanced** to set the SSH port, jump hosts, private key, credentials, tags, automatic reconnection, and whether to connect on launch. Leave the credential fields blank to use your SSH agent or an identity from your configuration file. A blank SSH port uses the OpenSSH configuration.

New profiles select **Require a known host key** by default. Before the first connection, verify the host fingerprint with your administrator and register it by running `ssh host-alias` in Terminal. Clearing the checkbox trusts new keys on first use. A change to a previously seen key still stops the connection.

## Control all tunnels and read session activity

Turn on **Enable all tunnels** above the search field to start every saved tunnel, including entries hidden by a search. The switch stays on while any tunnel is connecting, connected, or waiting to retry. The count shows only connections confirmed by OpenSSH.

For example, if you disconnect one of three active tunnels, the count drops to two and the switch stays on. Choose **Connect Remaining Tunnels** from the menu bar icon to start the others without interrupting active connections. Turning the switch off stops all tunnels and cancels pending retries. Each profile keeps its own **Connect on launch** setting.

If every tunnel was active before an upgrade, quit TunnelWing and run `open /Applications/TunnelWing.app --args --connect-all-once` to start all saved tunnels for that session. The next normal launch uses the saved **Connect on launch** settings.

Click a tunnel's name to view its details. To start or stop a different tunnel without leaving this view, move the pointer over its sidebar row and click the play or stop icon in place of its status dot.

The sidebar groups tunnels by their first nonempty tag. Click the star beside a tunnel's name to move it to **Favorites**. Favorites stay on this Mac and are excluded from JSON exports. Press **Command-F** to search by name, host, or any tag. A single match opens automatically. Searching never starts or stops a connection.

The session timer starts when OpenSSH confirms the connection. The background follows the light or dark appearance of macOS and animates only while a connected tunnel is selected and the window is visible. **Reduce motion** pauses the animation. **Increase contrast** hides the scene.

Select a connected tunnel to see its first-hop TCP round-trip time, total bytes received and sent, and current transfer rates. For a direct connection the first hop is the SSH host. With a jump host it is the first TCP peer. Totals include SSH protocol overhead and start again on each connection. Rates appear after two samples. A shared proxy or another transport that macOS cannot attribute to this tunnel shows **Statistics unavailable**.

The graphs show up to 48 recent samples of latency, receive rate, and send rate for the selected tunnel. Switching tunnels starts a new graph. To copy a listening address, click the copy icon beside the address.

## Copy and transfer saved tunnels

Select a tunnel and choose **… → Duplicate…**. The editor opens a separate copy with the source's SSH settings, forwarding rules, tags, and startup options. Change the name or endpoints, then click **Save** to add it to the list. **Cancel** discards the draft. If both tunnels will run at once, give each a free listening port or choose automatic allocation where supported.

Choose **… → Export…** in a tunnel’s details to save that tunnel as JSON. To back up the full list, choose **File → Export All Tunnels…**. The export includes tunnels hidden by the current search.

Choose **File → Import Tunnels…** and select a TunnelWing or MyTunnel JSON export. TunnelWing adds new tunnels and skips IDs already in your list, preserving your local edits. If the file includes SSH configuration paths or tunnels that connect on launch, review the confirmation before importing.

The default filename for a full export is `TunnelWing.json`. It retains the `MyTunnel` format identifier so versions that support MyTunnel JSON exports can still open it. Copies and JSON exports carry settings. For tunnels that used a Keychain password or key passphrase, enter it under **Advanced** on the copy or imported tunnel. When moving between Macs, provide private keys and trusted SSH configuration files at the referenced paths.

## Forwarding rules

| Type | Listen address | Destination |
| --- | --- | --- |
| Local | `15432` | `db.internal:5432` |
| Remote | `18080` | `127.0.0.1:8080` |
| SOCKS | `1080` | Set by the SOCKS client |

When you enter only a port, the listen address defaults to `127.0.0.1` and the destination host defaults to `localhost`. You can also enter a full address such as `[::1]:8080`. Local forwards reach the destination from the SSH server. Remote forwards reach it from your Mac and require the server to allow remote forwarding.

## Use an existing SSH configuration

Choose **File → Import SSH Config…** and select a trusted configuration file. TunnelWing previews explicitly named hosts and retains the alias and source path. At connection time, OpenSSH reads the file's `Include`, `ProxyJump`, identity files, and forwarding rules. Keep the file at its original path.

If an alias already defines forwarding rules, the editor indicates that it will use the SSH file's rules. Save and connect directly. If the file defines only a host, select it and choose **Edit → Add Rule**. The preview does not execute commands. During connection, OpenSSH can execute local commands specified by the trusted configuration.

## Check the SSH command and forwarding rules

Select a tunnel and choose **… → SSH Command… → Copy Command**. Compare the `-L`, `-R`, `-D`, jump-host, and keepalive arguments with your old script. For an active tunnel, the command reflects the settings used when it started and the listen ports actually allocated by the app. Edits saved during the connection take effect the next time the tunnel starts.

Imported tunnels use their original host alias and configuration file. After connecting, check **Confirmed Forwards** in the details for each listen address, port, and destination, including rules inherited through `Include`. Running the command in Terminal reads the file as it exists at that moment. A `RemoteForward` configured with port 0 requests a new port on each run.

To reproduce a connection in Terminal, copy the command and disconnect the app's tunnel to release its listen ports. If the app uses a keychain password or private-key passphrase, enter it at the terminal prompt. TunnelWing manages automatic reconnection.

## Menu bar, reconnection, and diagnostics

The status dot turns green once OpenSSH confirms forwarding. A failed connection shows red, including the wait before an automatic retry. Disconnected tunnels and attempts in progress show gray. Select a tunnel to see its status or failure reason. Search tunnels by name, host, or tag.

After closing the main window, you can start or stop individual tunnels from the menu bar or reopen the window. **Connect on launch** attempts a connection the next time the app starts.

Automatic reconnection responds to interrupted SSH connections. The delay increases after consecutive failures. Set the maximum retry count to 0 to keep trying indefinitely. Stopping a tunnel manually cancels pending retries. For authentication or host-key failures, fix the cause and retry manually.

Click the connection status above the tunnel name to see its session log. Choose **Window → Session Log…** to see all tunnels. Each entry includes a timestamp and tunnel name. Look here for authentication, forwarding requests and confirmations, the stage of a failure, and the next retry number and delay. The log retains the latest 2,000 entries in memory and clears on quit.

To receive notifications, choose **TunnelWing → Connection Notifications** and grant the macOS notification permission. Quitting the app stops all tunnels.

![Session log showing successful SSH authentication and the local listen port and destination confirmed by OpenSSH](rust-session-log.png)

## Migrate from the Swift version of MyTunnel

Quit the Swift version first. In the new app, choose **File → Import MyTunnel Swift Database…** and select `~/Library/Application Support/MyTunnel/store.sqlite`. Confirm the preview to write the configured tunnels to the new store. Repeated imports skip identical records.

The new store is `~/Library/Application Support/MyTunnel/Rust/profiles.json`. The original database stays intact. Passwords and passphrases remain in the login keychain. macOS may ask you to authorize the new app to use an existing entry.

The importer reads configured tunnels. For standalone host records, import the original SSH configuration again. If the old configuration stored separate passwords or private-key passphrases for individual jump hosts, configure a usable identity for each hop in OpenSSH and connect using the host alias. Importing Core Tunnel's proprietary `.coretunnel` backups is currently unsupported.
