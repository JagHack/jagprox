# Changelog

All notable changes to JagProx. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

When you change something users will notice, add a line under **Unreleased**.
When you bump the version, rename **Unreleased** to the new version and date:
the release workflow refuses a tag with no entry here and copies the entry into
the GitHub release notes.

## [3.11.3] - 2027-01-02

### Changed

- Nick auto-dodge now works in Bed Wars Duels and Bed Rush. Those modes hide the
  opponent with no rank-coloured prequeue teams, so the earlier team-based dodge
  never fired there. A nicked player's "has joined" line carries the name in an
  obfuscated (§k) run where a real player's is plain — that is now the nick
  signal, so `auto_dodge.nicks` leaves (and optionally re-queues) the moment a
  nick joins. Enable it in `/jsettings` → Dodge Nicks. Rank dodge still needs the
  rank-coloured teams, which only the other Duels modes send.

## [3.11.2] - 2027-01-02

### Fixed

- Bed Wars Duels opponent auto stat-check. Entering from the Duels lobby, the
  start banner arms `/who` while still keyed `duels`, then the `BED WARS`
  scoreboard changed the game key and wiped the armed trigger before it could
  fire. The arming now survives that key change, and `/who` always runs once a
  start banner is seen (the banner only appears in Bed Wars/SkyWars, never in
  plain Duels), so the opponent is stat-checked.

## [3.11.1] - 2027-01-02

### Added
- The Duels rank/nick auto-dodge is now in `/jsettings`: a "Dodge Ranks" preset
  picker, plus "Dodge Nicks" and "Dodge Requeue" toggles.

## [3.11.0] - 2027-01-02

### Added
- Duels prequeue auto-dodge (`auto_dodge.ranks` / `auto_dodge.nicks`): leave before
  the game starts when a hidden opponent has a blacklisted network rank (`non`, `vip`,
  `mvp`, `mvppp`, `yt`) or is nicked. The rank is read from the opponent's scoreboard
  team colour, so there is no stats fetch — it works in every Duels mode, Bed Wars
  Duels and Bed Rush Duels included. With `auto_dodge.requeue`, it leaves to the lobby
  (`/limbo` → `/lobby`) and re-queues the same game.

## [3.10.3] - 2027-01-02

### Fixed
- Bed Wars Duels still didn't auto stat-check the opponent: Hypixel teleports you
  into the map *before* the start banner there, so the /who trigger (which waited
  for a post-banner teleport) never fired. It now also fires on the /wtfmap map
  line, which always arrives after the banner.

## [3.10.2] - 2027-01-02

### Added
- `bwd` (Bed Wars Duels) and `bwr` (Bed Rush Duels) as shorter aliases for `/sc`
  and `/q`.

## [3.10.1] - 2027-01-02

### Fixed
- Bed Wars Duels never auto stat-checked: its start banner says "destroy the enemy
  bed" (singular, one bed) but the trigger only matched the plural "beds", so the
  whole queue-stats flow (/who and the opponent check) never ran.

## [3.10.0] - 2027-01-02

### Added
- `/follow <player>` is `/watch` that keeps going: it waits until they're live and
  rejoins by itself when a new game or a relog interrupts the broadcast.

### Changed
- Someone you let watch can rejoin that broadcast without asking again. `/bc deny`
  or `/bc disallow` takes that back, and a new broadcast asks again.

### Fixed
- The auto stat check of your Duels opponent skipped anyone with a rank (so most Bed
  Wars Duels): the rank in "Opponent: [MVP+] Name" was read as part of the name.

## [3.9.0] - 2027-01-02

### Added
- `/calc <expression>` calculates in chat, e.g. `/calc (2+3)*4`. It knows
  `+ - * / % ^`, brackets and decimals.
- `/divisions` opens your top 5 Duels titles, like the list Hypixel removed, with
  your `#` on each. Select a title with its `#` shown and chat once to save that
  position; it's kept in your JagProx account.

### Changed
- `/jtitles` shows one title per game, as Hypixel does, instead of one per mode
  (Bridge Duel, Bridge Doubles, …), sorted best first, and includes your overall title.

### Fixed
- `/jtitles` showed titles that were too low in Bridge, Boxing, Mega Walls, NoDebuff
  and Parkour, which need half the wins, and stopped at Ascended V.

## [3.8.0] - 2026-12-26

### Added
- `mwd` is short for Mega Walls Duels in `/sc` and `/q`.

### Changed
- `blitz` now means Blitz Duels in `/sc` and `/q`. Blitz SG is `blitzsg` (`/sc sg`
  still works). If you set `blitz` under `queue_stats` or for a super friend,
  change it to `blitzsg`.

## [3.7.1] - 2026-12-10

### Changed
- `/status online|busy|away|offline` is passed on to Hypixel.
- `/sc <mode>` with no player checks your own stats.

### Fixed
- Spectators of a broadcast saw the broadcaster disappear after a world change.
- The Windows build failed because replays need `flate2` on every platform.

## [3.7.0] - 2026-12-10

### Added
- Game recording and replay: turn on **Record Games** and each game is uploaded
  to the JagProx website for 30 days. `/jreplay <id>` plays one back in game,
  with `/pause`, `/skip`, `/back`, `/speed`, `/tp`, `/restart`, `/leave` and
  clickable controls.
- Broadcast watch list: `/bc allow|disallow|list`, and an **[Always allow]**
  button on watch requests, let friends watch without a prompt.
- Spectator chat reaches the other spectators, and `/bc chat` talks to them.
- Auto Requeue: queues the same mode again when a game ends, after a set delay.
- Auto Dodge: requeues out of a Bed Wars prequeue when someone who chats is over
  your FKDR or star limit.
- Threat summary: the top threats, likely nicks and noted players of a game.
- Nick detection: players with no Minecraft account or Hypixel profile are
  tagged `[NICK]`.
- Player notes: `/note <player> <text>`, shown when they're in your lobby.
- Clickable names: click a name in chat for stats, `/wdr`, a note or an alert.
- The in-game settings menu has list pages for aliases, nicknames, tab alerts,
  super friends, player notes and the watch list.

### Changed
- The launcher always uses the dark theme, even when Windows is in light mode.

## [3.6.1] - 2026-12-10

### Added
- More in-game settings, all on by default: prequeue rank announcements,
  tab-list stat tags, the "through JagProx!" tab header, the map under the tab
  list, and hiding Hypixel's Mod API hello (keeps Lunar/Feather Freelook on).
- A custom Auto GG message: click the name tag in the settings menu and type it.

### Changed
- Queue stats wording now says "prequeue"; long setting descriptions wrap.

## [3.6.0] - 2026-12-10

Tagged but never published; its changes shipped in 3.6.1.

### Added
- `/jsettings` (or `/jagprox settings`) opens an in-game settings menu:
  left-click steps a setting forward, right-click back, shift-click resets it.
- `/alias add|remove|list` edits your aliases in game.

### Changed
- Words after an alias are passed on (`/alias add w /msg`, then `/w Steve hi`).

## [3.5.2] - 2026-12-05

### Changed
- Hypixel's `hypixel:hello` Mod API packet is hidden from the client, so Lunar
  and Feather keep Freelook on.

## [3.5.1] - 2026-12-05

Tagged but never published (the x86_64 AppImage build failed); see 3.5.2.

## [3.5.0] - 2026-11-29

### Added
- Auto stat check in Bed Wars pre-game chat: whoever chats gets a `/sc bw` once.
- Every live mode in `/sc` and `/q`: all Bed Wars, SkyWars and Duels modes, with
  matching aliases. `/sc ?` and `/q ?` take a filter (`/q ? duels`).

### Removed
- Misleading `/q` aliases (`sw1`, `doubles`, `op1`, `uhc1`, `bowduel`, ...) and
  retired modes (Prototype Tower Wars, Sheep Wars).

### Fixed
- Wrong stats for Mega Walls Duels, Bed Wars Rush Duels, Bridge 3v3 and Parkour.
- Duels per-mode winstreaks showed 0 or "API disabled".

## [3.4.0] - 2026-11-29

### Added
- `/daily`, `/weekly` and `/monthly`: your stats gained since the start of the
  day, week or month, for the last mode played or any `/sc` mode.

## [3.3.0] - 2026-11-25

### Added
- Cookie login: `jagprox account cookie <cookies.txt>` imports a Microsoft
  session from a browser cookie export. It can't refresh itself, so re-import
  it when it expires.

## [3.2.3] - 2026-11-21

### Added
- `auto_broadcast` setting and a `/bc on|off` tip.

### Fixed
- 48 issues from a full audit across the proxy, broadcasting, the updater,
  storage, the CLI and the launcher.

## [3.2.2] - 2026-11-21

### Added
- Spectators see the broadcaster's real armor and held item.

## [3.2.1] - 2026-11-21

### Fixed
- Starting `/bc` mid-game showed spectators an empty world.

## [3.2.0] - 2026-11-21

### Added
- Live game broadcasting: `/bc` to broadcast, `/watch <player>` to spectate.
  See [BROADCASTING.md](BROADCASTING.md).
- Nix auto-update.

### Changed
- The launcher shows the JagProx logo.

## [3.1.0] - 2026-11-20

### Added
- A terminal launcher: `jagprox` or `jagprox launch tui`.
- The launcher has an aliases editor and an in-app update check.

### Changed
- The launcher is now a native app instead of a WebView.

## [3.0.1] - 2026-11-20

### Added
- A Nix flake (`nix run`, `nix profile install`).
- The tab header shows that you are playing through JagProx.

### Removed
- The old JavaScript/Electron implementation.

## [3.0.0] - 2026-11-19

JagProx rewritten in Rust: one small native program instead of Electron.

### Added
- The `jagprox` command: `jagprox update`, `jagprox version`,
  `jagprox install-cli` and the terminal commands.
- Installers for Windows, macOS, Debian/Ubuntu, Fedora, Arch (AUR) and any
  Linux (AppImage), with signed release metadata.
- Updates from the launcher, with an Update Available prompt.

### Changed
- Every module and in-game command was ported.
- Your JagProx 2 login, settings and aliases carry over; JagProx 2 is removed.
- Licensed under the Apache License 2.0.

### Fixed
- Prequeue ranks.

## [2.6.1] - 2026-10-09

### Fixed
- The settings page layout; the Linux build has the JagProx icon.

## [2.6.0] - 2026-10-09

### Fixed
- Everything from a full code review: security, crashes, broken features and
  rate limits.

## [2.5.15] - 2026-10-09

### Added
- Rank tracker for obfuscated (§k) players, announced in queue lobbies until the
  game starts.

## [2.5.14] - 2026-04-05

### Fixed
- Crash when a Bed Wars game started.

## [2.5.13] - 2026-03-30

### Fixed
- Stats not showing in Duels.

## [2.5.12] - 2026-03-29

### Fixed
- Minor fixes.

## [2.5.11] - 2026-03-29

### Fixed
- Minor fixes.

## [2.5.10] - 2026-03-28

### Fixed
- Minor fixes.

## [2.5.9] - 2026-03-21

### Added
- Level and map in the tab-list queue stats.

## [2.5.8] - 2026-03-17

### Fixed
- Regressions from 2.5.7.

## [2.5.7] - 2026-03-17

### Fixed
- Crash when queueing a Duels game.

## [2.5.6] - 2026-03-17

### Changed
- Bed Wars queue stats show the level first: `[level] ign | fkdr`.

### Fixed
- `/status` rank formatting.

## [2.5.5] - 2026-03-15

### Fixed
- A syntax error in 2.5.4.

## [2.5.4] - 2026-03-15

### Changed
- Bed Wars auto queue stats are more reliable and recheck on every `/who`.

## [2.5.3] - 2026-03-14

### Fixed
- Bed Wars queue stats for some players.

## [2.5.2] - 2026-03-14

### Changed
- A better updater.

## [2.5.1] - 2026-03-14

### Added
- Auto Bed Wars stats.

## [2.5.0] - 2026-03-13

### Added
- A silent auto-updater.

## [2.4.9] - 2026-03-13

### Changed
- Better Bed Wars stats lookup.

## [2.4.8] - 2026-03-12

### Added
- `/playercount`, `/jtitles` and `/spread`.

### Changed
- Auto stat check works with `/nickname add`.

## [2.4.7] - 2026-03-12

### Added
- Winstreak check.

## [2.4.6] - 2026-03-11

### Changed
- A new look for most of the app.

## [2.4.5] - 2026-03-04

### Fixed
- Commands could not be run.

## [2.4.4] - 2026-03-04

### Added
- Wins progression graph data for `/sc`.

## [2.4.3] - 2026-02-24

### Added
- A leaderboard command and a server logo.

## [2.4.2] - 2026-02-19

### Added
- All remaining Duels modes.

## [2.4.1] - 2026-02-19

### Changed
- Lower memory use.

## [2.4.0] - 2026-02-18

### Fixed
- A memory leak.

## [2.3.9] - 2026-02-18

### Added
- A detailed guide ([GUIDE.md](GUIDE.md)).

### Changed
- Memory use dropped from about 3 GB to 200 MB.

### Fixed
- The Copy Logs button; a Minecraft version error.

## [2.3.8] - 2025-12-29

### Fixed
- `/gametrack` could be triggered by a chat message.

## [2.3.7] - 2025-12-28

### Changed
- `/gametrack` works while nicked; the stats check warning is gone.

## [2.3.6] - 2025-12-27

No changes.

## [2.3.4] - 2025-12-27

### Fixed
- Rank display.

## [2.3.3] - 2025-12-27

### Added
- Auto queue stats.

### Changed
- Launcher tweaks.

## [2.2.3] - 2025-12-27

### Fixed
- The loss handler.

## [2.2.2] - 2025-12-27

### Added
- `/gametrack`.

## [2.1.2] - 2025-12-26

### Added
- A real cloud API key.

## [2.1.1] - 2025-12-25

### Fixed
- The auto-updater.

## [2.1.0] - 2025-12-25

### Added
- Cloud API key: register at jagprox.jaghack.com, paste your key in account
  settings and log in from the launcher.

## [2.0.0] - 2025-12-23

### Added
- A login system (groundwork).

## [1.9.7] - 2025-11-25

### Changed
- MVP rank color is aqua instead of green.

## [1.9.5] - 2025-11-21

### Fixed
- Authentication, and `/sc`.

## [1.9.4] - 2025-10-23

### Added
- `/psc` works with nicknames.

### Fixed
- Authentication.

## [1.9.3] - 2025-10-20

### Added
- `/psc [gamemode]`.

## [1.9.2] - 2025-10-14

### Added
- Bed Wars 4s mode.

## [1.9.1] - 2025-10-12

### Added
- A Discord Rich Presence toggle.

### Fixed
- Discord Rich Presence.

## [1.9.0] - 2025-10-07

### Added
- Discord Rich Presence.

## [1.8.1] - 2025-10-06

### Fixed
- Auto GG didn't type in all chat when another chat was selected; the
  notification app id.

## [1.8.0] - 2025-10-01

### Changed
- Better Duels stats display.

## [1.7.0] - 2025-09-13

### Fixed
- `/psc`.

## [1.6.0] - 2025-09-13

### Added
- Every game mode in `/q`.

## [1.5.0] - 2025-09-13

### Changed
- `/q` is a real command instead of an alias.

## [1.4.0] - 2025-09-13

### Added
- `/sc ?` listing every game mode, and `/goal`.

### Fixed
- Quake stats.

## [1.3.0] - 2025-09-13

### Added
- Auto-updater: Settings → Check for Updates.

## [1.2.1] - 2025-09-13

### Changed
- Code moved into separate modules.

## [1.2.0] - 2025-09-13

### Added
- Auto GG / Auto L.

## [1.1.0] - 2025-09-09

First tagged release.

[Unreleased]: https://github.com/JagHack/jagprox/compare/v3.9.0...HEAD
[3.9.0]: https://github.com/JagHack/jagprox/compare/v3.8.0...v3.9.0
[3.8.0]: https://github.com/JagHack/jagprox/compare/v3.7.1...v3.8.0
[3.7.1]: https://github.com/JagHack/jagprox/compare/v3.7.0...v3.7.1
[3.7.0]: https://github.com/JagHack/jagprox/compare/v3.6.1...v3.7.0
[3.6.1]: https://github.com/JagHack/jagprox/compare/v3.6.0...v3.6.1
[3.6.0]: https://github.com/JagHack/jagprox/compare/v3.5.2...v3.6.0
[3.5.2]: https://github.com/JagHack/jagprox/compare/v3.5.1...v3.5.2
[3.5.1]: https://github.com/JagHack/jagprox/compare/v3.5.0...v3.5.1
[3.5.0]: https://github.com/JagHack/jagprox/compare/v3.4.0...v3.5.0
[3.4.0]: https://github.com/JagHack/jagprox/compare/v3.3.0...v3.4.0
[3.3.0]: https://github.com/JagHack/jagprox/compare/v3.2.3...v3.3.0
[3.2.3]: https://github.com/JagHack/jagprox/compare/v3.2.2...v3.2.3
[3.2.2]: https://github.com/JagHack/jagprox/compare/v3.2.1...v3.2.2
[3.2.1]: https://github.com/JagHack/jagprox/compare/v3.2.0...v3.2.1
[3.2.0]: https://github.com/JagHack/jagprox/compare/v3.1.0...v3.2.0
[3.1.0]: https://github.com/JagHack/jagprox/compare/v3.0.1...v3.1.0
[3.0.1]: https://github.com/JagHack/jagprox/compare/v3.0.0...v3.0.1
[3.0.0]: https://github.com/JagHack/jagprox/compare/v2.6.1...v3.0.0
[2.6.1]: https://github.com/JagHack/jagprox/compare/v2.6.0...v2.6.1
[2.6.0]: https://github.com/JagHack/jagprox/compare/v2.5.15...v2.6.0
[2.5.15]: https://github.com/JagHack/jagprox/compare/v2.5.14...v2.5.15
[2.5.14]: https://github.com/JagHack/jagprox/compare/v2.5.13...v2.5.14
[2.5.13]: https://github.com/JagHack/jagprox/compare/v2.5.12...v2.5.13
[2.5.12]: https://github.com/JagHack/jagprox/compare/v2.5.11...v2.5.12
[2.5.11]: https://github.com/JagHack/jagprox/compare/v2.5.10...v2.5.11
[2.5.10]: https://github.com/JagHack/jagprox/compare/v2.5.9...v2.5.10
[2.5.9]: https://github.com/JagHack/jagprox/compare/v2.5.8...v2.5.9
[2.5.8]: https://github.com/JagHack/jagprox/compare/v2.5.7...v2.5.8
[2.5.7]: https://github.com/JagHack/jagprox/compare/v2.5.6...v2.5.7
[2.5.6]: https://github.com/JagHack/jagprox/compare/v2.5.5...v2.5.6
[2.5.5]: https://github.com/JagHack/jagprox/compare/v2.5.4...v2.5.5
[2.5.4]: https://github.com/JagHack/jagprox/compare/v2.5.3...v2.5.4
[2.5.3]: https://github.com/JagHack/jagprox/compare/v2.5.2...v2.5.3
[2.5.2]: https://github.com/JagHack/jagprox/compare/v2.5.1...v2.5.2
[2.5.1]: https://github.com/JagHack/jagprox/compare/v2.5.0...v2.5.1
[2.5.0]: https://github.com/JagHack/jagprox/compare/v2.4.9...v2.5.0
[2.4.9]: https://github.com/JagHack/jagprox/compare/v2.4.8...v2.4.9
[2.4.8]: https://github.com/JagHack/jagprox/compare/v2.4.7...v2.4.8
[2.4.7]: https://github.com/JagHack/jagprox/compare/v2.4.6...v2.4.7
[2.4.6]: https://github.com/JagHack/jagprox/compare/v2.4.5...v2.4.6
[2.4.5]: https://github.com/JagHack/jagprox/compare/v2.4.4...v2.4.5
[2.4.4]: https://github.com/JagHack/jagprox/compare/v2.4.3...v2.4.4
[2.4.3]: https://github.com/JagHack/jagprox/compare/v2.4.2...v2.4.3
[2.4.2]: https://github.com/JagHack/jagprox/compare/v2.4.1...v2.4.2
[2.4.1]: https://github.com/JagHack/jagprox/compare/v2.4.0...v2.4.1
[2.4.0]: https://github.com/JagHack/jagprox/compare/v2.3.9...v2.4.0
[2.3.9]: https://github.com/JagHack/jagprox/compare/v2.3.8...v2.3.9
[2.3.8]: https://github.com/JagHack/jagprox/compare/v2.3.7...v2.3.8
[2.3.7]: https://github.com/JagHack/jagprox/compare/v2.3.6...v2.3.7
[2.3.6]: https://github.com/JagHack/jagprox/compare/v2.3.4...v2.3.6
[2.3.4]: https://github.com/JagHack/jagprox/compare/v2.3.3...v2.3.4
[2.3.3]: https://github.com/JagHack/jagprox/compare/v2.2.3...v2.3.3
[2.2.3]: https://github.com/JagHack/jagprox/compare/v2.2.2...v2.2.3
[2.2.2]: https://github.com/JagHack/jagprox/compare/v2.1.2...v2.2.2
[2.1.2]: https://github.com/JagHack/jagprox/compare/v2.1.1...v2.1.2
[2.1.1]: https://github.com/JagHack/jagprox/compare/v2.1.0...v2.1.1
[2.1.0]: https://github.com/JagHack/jagprox/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/JagHack/jagprox/compare/v1.9.7...v2.0.0
[1.9.7]: https://github.com/JagHack/jagprox/compare/v1.9.5...v1.9.7
[1.9.5]: https://github.com/JagHack/jagprox/compare/v1.9.4...v1.9.5
[1.9.4]: https://github.com/JagHack/jagprox/compare/v1.9.3...v1.9.4
[1.9.3]: https://github.com/JagHack/jagprox/compare/v1.9.2...v1.9.3
[1.9.2]: https://github.com/JagHack/jagprox/compare/v1.9.1...v1.9.2
[1.9.1]: https://github.com/JagHack/jagprox/compare/v1.9.0...v1.9.1
[1.9.0]: https://github.com/JagHack/jagprox/compare/v1.8.1...v1.9.0
[1.8.1]: https://github.com/JagHack/jagprox/compare/v1.8.0...v1.8.1
[1.8.0]: https://github.com/JagHack/jagprox/compare/v1.7.0...v1.8.0
[1.7.0]: https://github.com/JagHack/jagprox/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/JagHack/jagprox/compare/v1.5.0...v1.6.0
[1.5.0]: https://github.com/JagHack/jagprox/compare/v1.4.0...v1.5.0
[1.4.0]: https://github.com/JagHack/jagprox/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/JagHack/jagprox/compare/v1.2.1...v1.3.0
[1.2.1]: https://github.com/JagHack/jagprox/compare/v1.2.0...v1.2.1
[1.2.0]: https://github.com/JagHack/jagprox/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/JagHack/jagprox/releases/tag/v1.1.0
