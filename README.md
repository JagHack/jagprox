# JagProx - A Powerful Hypixel Proxy

![GitHub repo size](https://img.shields.io/github/repo-size/JagHack/jagprox?style=for-the-badge&color=B33BFF) ![License](https://img.shields.io/github/license/JagHack/jagprox?style=for-the-badge&color=B33BFF) ![CodeRabbit Pull Request Reviews](https://img.shields.io/coderabbit/prs/github/JagHack/jagprox?utm_source=oss&utm_medium=github&utm_campaign=JagHack%2Fjagprox&labelColor=171717&color=B33BFF&link=https%3A%2F%2Fcoderabbit.ai&label=CodeRabbit+Reviews)

**Disclaimer:** This is a third-party tool and is not affiliated with, endorsed, or supported by Hypixel Inc. Use at your own risk.

JagProx is a powerful, local Hypixel proxy that enhances your gameplay experience by adding custom quality-of-life features, advanced statistical analysis, and powerful automation tools directly to your Minecraft client, all managed through a sleek desktop launcher or the `jagprox` command. Since 3.0 it is written in Rust: a ~10 MB download instead of ~150 MB, a fraction of the memory, and it runs on Windows, macOS and Linux.

See what changed in each release in the [changelog](CHANGELOG.md).

---

# Join the [Discord](https://discord.gg/ZQ46u4NhVt)!

---

## Key Features

- **In-Game Stat Command (`/sc`):**  
  Check detailed stats for any player in any gamemode directly from your chat, complete with an ASCII art avatar.

- **Advanced Friend Notifications (`/superf`):**  
  Track specific "super friends." Get custom, multi-line notifications when they log in or out. When they join, their stats for your predefined gamemodes are automatically fetched and displayed.

- **Party Stat Check (`/psc`):**

  Checks the stats of all players in your party for a specified game mode. If no game mode is provided, it defaults to the current game or Bedwars. This is useful for quickly assessing your party's skill level before starting a game.

  * `/psc [gamemode]`

- **Modern Desktop Launcher:**  
  A sleek, standalone launcher to manage the proxy, view logs, and access tools without cluttering your game.
  - **Start & Stop Control:** Easily launch and stop the proxy with a single click.
  - **Live Log & Chat Monitor:** Keep an eye on system logs and the in-game chat in real-time.
  - **Integrated Settings:** Manage your API key, command aliases, and other settings directly within the launcher.
  - **Player Search Tools:** Look up detailed player stats and online status for any player on Hypixel.

- **The `jagprox` command:**  
  `jagprox stats Notch`, `jagprox status Notch`, `jagprox launch proxy` and more, from any terminal on any OS.

- **Secure & Local:**  
  The proxy runs entirely on your own machine. You sign in to your Minecraft account directly with Microsoft; your login is never sent to a third party.

---

## Installation Guide

Download JagProx from the [latest release](https://github.com/JagHack/jagprox/releases/latest):

| System | Download | `jagprox` command |
|---|---|---|
| Windows 10/11 | `JagProx-Setup-<version>.exe` | added to PATH by the installer (open a new terminal) |
| macOS 10.15+ | `JagProx-<version>-universal.dmg` (right-click the app → Open the first time) | Settings → Install Command |
| Debian, Ubuntu, Mint, Pop!_OS | `jagprox_<version>_amd64.deb` (`arm64` for ARM) | included |
| Fedora, openSUSE, RHEL | `jagprox-<version>-1.x86_64.rpm` (`aarch64` for ARM) | included |
| Arch, Manjaro, EndeavourOS | the `PKGBUILD` from the release (AUR: `jagprox-bin`) | included |
| NixOS / Nix | `nix profile install github:JagHack/jagprox` — or `nix run github:JagHack/jagprox` to try it | included |
| Any other Linux | `JagProx-<version>-x86_64.AppImage` | Settings → Install Command |
| Terminal only, any Linux | `curl -fsSL https://github.com/JagHack/jagprox/releases/latest/download/install.sh \| sh` | `~/.local/bin/jagprox` |

**On NixOS**, use the flake above rather than the AppImage — it runs natively with no `appimage-run` or FHS setup. `nix run github:JagHack/jagprox` to try it, `nix profile install github:JagHack/jagprox` to keep it, or add it as a flake input / via `overlays.default`. A `nix profile` install has no in-app self-update (the store is read-only), so `jagprox update` just points you back to Nix. To keep it current automatically, run once:

```bash
nix run github:JagHack/jagprox#enable-auto-update
```

which installs a systemd **user** timer that runs `nix profile upgrade` daily. Stop it with `systemctl --user disable --now jagprox-update.timer`.

Already on JagProx 2? It offers the update itself; your login, settings and aliases carry over. Updates after that come from the launcher (Settings → Check for Updates) or `jagprox update`.

You also need a Minecraft: Java Edition account, and for stats a Hypixel API key from the [Hypixel Developer Dashboard](https://developer.hypixel.net/) (save it in the launcher's Settings or with `jagprox key <key>`).

### The `jagprox` command

```
jagprox                      open the terminal UI
jagprox launch launcher      open the launcher window
jagprox launch proxy         run the proxy in this terminal (Ctrl+C stops it)
jagprox stats Notch [mode]   stats (Bed Wars by default; `jagprox modes` lists the rest)
jagprox status Notch         is a player online, and where?
jagprox playercount sumo     players in a Duels mode
jagprox gametrack day        your tracked wins and losses
jagprox login | logout       your JagProx account
jagprox config               open config.yml
jagprox update               update to the latest version
jagprox version 3.0.0        install a specific version
```

`jagprox --help` lists everything; add `--json` for script-friendly output.

### Configuration

On first launch, `config.yml` and `aliases.json` are created in the JagProx data folder (`%APPDATA%\jagprox-launcher` on Windows, `~/.config/jagprox-launcher` on Linux, `~/Library/Application Support/jagprox-launcher` on macOS). The copies in this repository are only the defaults. Auto GG, Discord RPC, your API key and aliases can be edited from the launcher; changes reach a running proxy within a few seconds.

Notable `config.yml` options:

- `port` / `host`: where the proxy listens (default `127.0.0.1:2107`, so only your own PC can connect). Changing them needs a proxy restart.
- `queue_stats`: per-game automatic lobby stat checks (`bw`, `skywars`, `duels`). With `bw` on, anyone who chats in a Bed Wars pre-game lobby is also stat-checked once.
- `auto_dodge`: leave a game before it starts when an opponent is too strong.
  - `enabled` / `fkdr` / `stars`: Bed Wars pre-game dodge by the chatter's stats (0 = no limit).
  - `ranks`: a Duels prequeue list of network ranks to dodge, read straight from the hidden opponents' scoreboard colours — no stats fetch. Keys: `non`, `vip`, `mvp`, `mvppp`, `yt` (e.g. `ranks: [mvppp, yt]`). Works in every Duels mode, Bed Wars Duels and Bed Rush Duels included.
  - `nicks`: dodge a Duels prequeue with a nicked opponent.
  - `requeue`: after dodging, leave to the lobby and re-queue the same game.
- `debug_mode`: extra diagnostic lines in the log.
- `stats_telemetry`: off by default. When on, `/sc` shares the looked-up player's win count with the JagProx website.

### Building from source

With [Rust](https://rustup.rs) installed (and on Linux the launcher's OpenGL/Wayland/X11 dev libraries, e.g. `libgl1-mesa-dev libxkbcommon-dev libwayland-dev libxcursor-dev libxrandr-dev libxi-dev libx11-dev libfontconfig1-dev`):

```bash
git clone https://github.com/JagHack/jagprox.git
cd jagprox
cargo test --workspace                     # tests
cargo run -p jagprox-cli -- --help         # the jagprox command
cargo run -p jagprox-gui                   # the launcher
```

---

## Detailed Usage Guide

For a comprehensive guide on all features of the Jagprox Launcher, please refer to the [GUIDE.md](GUIDE.md) file.

---

### 3. In-Game Commands

* `/sc <gamemode> <player>`
  Check stats for a player. Modes include whole games (`bedwars`, `duels`), Bed Wars modes (`bw1`–`bw4`, `bw4v4`, `rush2`, …), SkyWars `swsolo`/`swteams` and every Duels mode (`combo`, `bridge3`, `uhc2`, …). `/sc ?` lists them all; `/sc ? duels` filters.
  *Example:* `/sc bedwars Notch`

* `/q <mode>`
  Quick-queue a game. The same alias as `/sc` means the same mode (`/q bw1`, `/q combo`, `/q swsolo`). `/q ?` lists them; `/q ? duels` filters.

* `/status <player>`
  Check if a player is online and what game they are playing.
  *Example:* `/status Notch`

* `/superf <add|remove|list> [player] [gamemodes...]`
  Get notified when a friend joins one of the given games (checked once a minute; use `any` for every game).
  *Example:* `/superf add Steve bedwars skywars duels`

* `/psc [gamemode]`
  Fetch and display stats for everyone in your current party.

* `/divisions`
  Opens your top 5 Duels titles with your leaderboard `#` on each. Hypixel's API doesn't have the `#`, so JagProx reads it from your chat: select a title with its `#` shown and send one message. Positions are saved per Minecraft account in your JagProx account.

* `/calc <expression>`
  Calculates, with `+ - * / % ^` (`%` is the remainder), brackets and decimals. Only you see the answer.
  *Example:* `/calc (2+3)*4`

* `/rq`
  Re-queues the last `/play` command you used.

* `/alert <add|remove|list> [player]`
  Get a notification when a specific player appears in your lobby.

* `/nickname <add|remove|list> [player] [nickname]`
  Set a local, client-side nickname for a player that appears in chat and the tab list.

* `/drpc`
  Toggles the discord rich presence.

* `/goal <set|view|cancel>`
  Sets a stat goal, e.g. `/goal set bedwars fkdr 5`.

* `/jagprox`
  Displays the list of available custom commands.

* `/jsettings` (or `/jagprox settings`)
  Opens a settings menu: left-click a setting to step it forward, right-click to step back, shift-click to reset it. The bottom row opens pages for your aliases, nicknames, alerts, super friends, player notes and watch list (click an entry to use it, shift-click to remove it, the emerald to add one). Also there: auto requeue, auto dodge (Bed Wars prequeue by FKDR or stars, and Duels prequeue by rank or nick, with optional re-queue), clickable names in chat and Record Games. The name tag lets you type your own Auto GG message in chat.

* `/note <player> [text] | remove <player> | list`
  Private notes about players. They show up when that player is in your lobby, in game stats, and when you click their name.

* `/jreplay [id]`
  Watch a recorded game: reconnect and you float around it, with `/pause`, `/skip 30`, `/back 10`, `/speed 2`, `/tp`, `/restart` and `/leave` (or the clickable controls). Turn on **Record Games** in `/jsettings` to record yours; they're uploaded, kept for 30 days and searchable at [jagprox.jaghack.com/replays](https://jagprox.jaghack.com/replays).

* `/bc allow|disallow <player>`, `/bc list`, `/bc chat <message>`
  Your watch list (people who may always watch your broadcast, no prompt), and talking to your spectators. A watch request also has an **[Always allow]** button.

* `/alias <add|remove|list> [args]`
  Your own command shortcuts, saved to `aliases.json`. Words after an alias are passed on.
  *Example:* `/alias add w /msg`, then `/w Steve hi` sends `/msg Steve hi`.

* `/gt | /gametrack [hour|day|log] [hour count if used with hour]`
  Shows you the stats for the given hours/day or logs your last games.

* `/daily | /weekly | /monthly [mode]`
  Your stats for today, this week or this month in the last mode you played (Duels uses the sub-mode from your last `/play`), or in the mode you name, e.g. `/daily bedwars` (finals, FKDR, WLR, ...) or `/daily combo`. Counts from the first time JagProx saw your stats in that day/week/month.

* `/bc <on|off|accept|deny|status>`
  Live game broadcasting: let a friend spectate your Hypixel game through your proxy, peer-to-peer, with Hypixel only ever seeing you. `/bc on` starts broadcasting; a join request shows a clickable **[Accept]**/**[Deny]**. See [BROADCASTING.md](BROADCASTING.md).

* `/watch <player>`
  Spectate a friend's live broadcast (reconnect to JagProx to apply; reconnect again to return to Hypixel).

* `/follow <player>`
  Like `/watch`, but it waits until they're live and rejoins by itself when a new game or a relog interrupts the broadcast. Disconnect to stop.

---

## Contributing

Contributions are welcome and have already been made! Huge shoutout to Yanice and TheMackabu for helping me with some stuff. If you have ideas for new features or find bugs, feel free to open an issue or submit a pull request on the GitHub repository.

If your change is something users will notice, add a line under **Unreleased** in [CHANGELOG.md](CHANGELOG.md).

---

## Credits

Made by JagHack. Thanks to Yanice, whose tips and help shaped JagProx in its early days.

## License

JagProx is licensed under the [Apache License 2.0](LICENSE): use, change and share it however you like, including commercially. If you redistribute it or build on it, keep the [NOTICE](NOTICE) file so JagHack stays credited.
