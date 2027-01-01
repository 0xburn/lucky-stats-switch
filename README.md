# Lucky Stats for a modded Switch

Play Super Smash Bros. Ultimate on your Switch, and every match shows up on [Lucky Stats](https://luckystats.gg) with a 3D viewer and stats. No computer, no capture card.

This works for **players** (your own games, in your private library) and for **tournament organizers** (a live page with every set).

> **This is a beta.** You need a modded Switch, and a modded Switch that goes online can be banned by Nintendo. The plugin blocks Nintendo's servers, but that is no guarantee. Use a console you can afford to lose.

**[Download plugin.zip](https://github.com/0xburn/lucky-stats-switch/releases/latest/download/plugin.zip)** · [All releases](https://github.com/0xburn/lucky-stats-switch/releases) · [Ask on Discord](https://discord.gg/m4C8udH9Yx) · [Report a problem](https://github.com/0xburn/lucky-stats-switch/issues/new/choose)

| I want to... | Go to |
| :--- | :--- |
| Set up my Switch | [Install](#1-install) |
| Record my own games | [For players](#2-for-players) |
| Use it at my tournament | [For tournament organizers](#3-for-tournament-organizers) |
| Find my games on the site | [Where everything is](#where-everything-is) |
| Fix something | [Something is wrong](#something-is-wrong) |

## Before you start

- A [Lucky Stats account](https://luckystats.gg/login). It's free.
- A Switch that already starts [Atmosphère](https://github.com/Atmosphere-NX/Atmosphere). If yours isn't modded yet, follow the [NH Switch Guide](https://nh-server.github.io/switch-guide/) first.
- Your own copy of Ultimate, version **13.0.5**. The title screen shows the version.
- Wi-Fi or a LAN adapter.

## 1. Install

Turn the Switch off, put its SD card in your computer, and **back up what's on it**.

### If you already play with Smash mods

1. Unzip [plugin.zip](https://github.com/0xburn/lucky-stats-switch/releases/latest/download/plugin.zip) onto the top level of the SD card and let the folders merge. It adds two things:
   - `atmosphere/contents/01006A800016E000/romfs/skyline/plugins/liblucky_courier.nro`, the plugin
   - `atmosphere/hosts/default.txt`, which blocks Nintendo. **If you already have this file, don't replace it.** Add our lines to yours. If the folder also has an `emummc.txt` or `sysmmc.txt`, add them there too.
2. Check that you have these, and get any that are missing:

   | You need | What for |
   | :--- | :--- |
   | [Skyline](https://github.com/skyline-dev/skyline) or [Ozone](https://github.com/WuBoytH/ozone/releases) | Loads plugins |
   | [ARCropolis](https://github.com/Raytwo/ARCropolis/releases), [Smashline](https://github.com/HDR-Development/smashline/releases), [nro_hook](https://github.com/ultimate-research/nro-hook-plugin/releases) | Needed alongside it |
   | [smush_info](https://github.com/skpeter/smush_info/releases) (`smush_info-sd.zip`) | Saves each match. **Nothing is sent without it** |

3. Delete `libacmd_hook.nro` and "Auto-Save Replays" from the plugins folder if they're there. They clash with smush_info.

### If you have no Smash mods

**Mac or Linux:** [download this repository](https://github.com/0xburn/lucky-stats-switch/archive/refs/heads/main.zip) and `plugin.zip`, then run:

```
./card.sh path/to/plugin.zip
```

It downloads everything else from its authors' own pages, checks each file, and makes `out/card.zip`. Unzip that onto the top level of the SD card and let the folders merge. It includes Atmosphère 1.12.3.

**Windows:** unzip `plugin.zip` onto the card, then download each file in [parts.txt](parts.txt). The third column says which folder it goes in.

### Updating

Replace `liblucky_courier.nro` on the SD card with the one in the new `plugin.zip`. You stay connected.

## 2. For players

**Connect once:**

1. Start Atmosphère, then Ultimate, with Wi-Fi on. After about 20 seconds a code appears on screen.
2. On your phone or computer, open **[luckystats.gg/switch](https://luckystats.gg/switch)** and sign in.
3. Leave it on **My games**, enter the code, and press Connect.

A code works for 15 minutes. For a new one, close the game and start it again.

**Then just play.** Matches are sent while you play, so there's nothing to press and nothing to wait for. Watch them in your **[Personal Game Data Library](https://luckystats.gg/ult/tools/personal-replays)**. A match is listed within about a minute of ending, and "Open viewer" appears once it's processed.

**No Wi-Fi?** Keep playing. Once your Switch has been connected, matches wait on the SD card and are sent when Wi-Fi is back and the game is open. Up to 12 recordings wait. For older matches, only the game's own small file is sent.

Only you see your library. Anyone you send a match's link to can watch that match. Matches from before you connected aren't sent, and neither is Training.

## 3. For tournament organizers

You have to be an admin of the tournament on Start.gg, with [Start.gg connected to your Lucky Stats account](https://luckystats.gg/account?tab=link).

**Before the event:**

1. Install the plugin on each setup and start Ultimate. Each one shows its own code.
2. Open **[luckystats.gg/switch?for=tournament](https://luckystats.gg/switch?for=tournament)**.
3. Paste the link of your Ultimate event, such as `start.gg/tournament/my-weekly/event/ultimate-singles`.
4. Enter a setup's code, and its station number if you use stations. Press Connect. Repeat for each setup: the event stays filled in.

**During the event,** run your bracket the way you always do. Your tournament appears in **[Live Tournaments](https://luckystats.gg/ult/tools/live-tournaments)** after the first match, and you can share that page.

**Report the characters with each set.** That's how games find their set: by the characters, who won each game, and when. If a set is reported with only a score, its games are still there to watch, marked "Not reported yet". Station numbers and in-game tags help too.

**After the event** the setups disconnect by themselves, a day after the tournament ends on Start.gg.

### Using a player's own Switch as a setup

If a player lends you a Switch that's already connected to their account, it won't show a code by itself.

1. Outside a match, hold **L + R + D-pad down** for three seconds. A code appears.
2. Enter it on the tournament page, like any other setup.

Its matches go to the tournament until it's over, and not to the player's library. Then the Switch goes back to the player's account by itself.

## Where everything is

| What | Where |
| :--- | :--- |
| Connect a Switch for your own games | [luckystats.gg/switch](https://luckystats.gg/switch) |
| Connect setups for a tournament | [luckystats.gg/switch?for=tournament](https://luckystats.gg/switch?for=tournament) |
| Your own games | [Personal Game Data Library](https://luckystats.gg/ult/tools/personal-replays) |
| Tournament sets, live and recent | [Live Tournaments](https://luckystats.gg/ult/tools/live-tournaments) |
| Rename or disconnect a Switch | [Switches](https://luckystats.gg/ult/tools/personal-replays?view=switches) in your library, or the tournament page above |
| Connect Start.gg | [Account settings](https://luckystats.gg/account?tab=link) |

## Something is wrong

The plugin writes what it's doing to the SD card, in `ultimate/lucky_courier/`. Turn the Switch off, put the card in your computer, and open these two files as text.

**`status.txt`: connecting and sending**

| It says | What to do |
| :--- | :--- |
| The file isn't there | The plugin didn't start. Check that it's in the right folder, that Skyline or Ozone is installed, and that the game is version 13.0.5 |
| `enter ... at luckystats.gg/switch` | Enter that code on the site |
| `for a tournament: enter ... at luckystats.gg/switch` | The organizer enters that code on the tournament page |
| `connected to Lucky Stats` | All good. Play a match |
| `friendlies mode` or `matches go to your own games` | All good. Matches go to your library |
| `tournament mode` or `at a tournament: matches go there` | All good. Matches go to the tournament |
| `sending a recording: 7 MB` | It's sending the match |
| `sent 1` | The last match arrived |
| `NOT SENDING. Nintendo is not blocked` | `atmosphere/hosts/default.txt` is missing or not in use. Check for an `emummc.txt` or `sysmmc.txt` beside it. Nothing is sent until this is fixed |
| `will try again: ...` | A network problem. Matches wait on the card and are sent later |

**`recorder.txt`: recording**

| It says | What it means |
| :--- | :--- |
| `ready to record` | Waiting for a match |
| `recording` | A match is on |
| `recorded 9224 frames, 53 us each, 2800 at most` | The last match was recorded, and how long that took for each frame. A frame has 16,667 us |
| `not recording...` or `this match is not recorded...` | Something stopped the recorder. Please [send us](https://github.com/0xburn/lucky-stats-switch/issues/new/choose) the whole line |

**Other problems**

- **No code appears.** Wait 20 seconds after the game starts, outside a match. The code is also in `status.txt`.
- **`sent 1`, but the match isn't in your library.** Reload the page. If the Switch is connected to a tournament, look in Live Tournaments.
- **A match stays on "Processing" for more than an hour, or says "Couldn't be processed".** [Tell us](https://github.com/0xburn/lucky-stats-switch/issues/new/choose) when you played it.
- **A tournament game says "Not reported yet".** Its set isn't reported on Start.gg, or was reported without characters.
- **The game slows down.** Put an empty file named `record.off` in `ultimate/lucky_courier/` and start the game again. That turns the recorder off, and only the small match file is sent. Please tell us, with your `recorder.txt`.
- **The game crashes.** Remove `liblucky_courier.nro` and try again. If it still crashes, it's another mod.

### Reporting a problem

**[Open an issue](https://github.com/0xburn/lucky-stats-switch/issues/new/choose)** or write on [Discord](https://discord.gg/m4C8udH9Yx). Please include:

- what you did, what you expected, and what happened
- what `status.txt` and `recorder.txt` say
- your console (original, V2, Lite or OLED), and its firmware and Atmosphère versions
- your other Smash mods
- when you played the match, and a link to it if it's on the site
- a photo or a clip, if there's something to see

**Never share `key.txt` or `key-tournament.txt`.** Whoever has them can send matches to your account. If you did share one, [disconnect that Switch](https://luckystats.gg/ult/tools/personal-replays?view=switches).

## Stop using it

Delete `liblucky_courier.nro` from the SD card. If you lose the card or sell the console, also [disconnect the Switch](https://luckystats.gg/ult/tools/personal-replays?view=switches).

## Privacy: what it sends

- Only to `luckystats.gg`, over HTTPS. Matches are only sent after you enter the code. Before that, your Switch sends its key, so that the site can give it a code.
- **The match file** that the game itself saves: characters, costumes, name tags, stage, rules, the time, and what was pressed on each frame.
- **A recording of the match:** what the fighters, projectiles, items, stage, camera and effects did on each frame. No video, no audio, and nothing about your Nintendo account. When you watch a saved match, parts of it may be sent. They're deleted once it turns out nobody played it.
- **A key** that your console makes up. It can only send matches. It's on the SD card, unencrypted.
- Like any connection, your IP address.

Before it sends anything, the plugin looks up five of Nintendo's servers, and stops if one can be reached. It sees what the game sees, not the rest of the system.

The other mods use the network too: smush_info shows the current match to devices on your Wi-Fi (port 4242, for stream overlays), Ozone offers its log there (port 6969), and ARCropolis asks GitHub for updates unless you turn that off in its menu.

## The code

This repository has how the plugin connects, keeps its key, checks that Nintendo is blocked, and sends the match file.

| | |
| :--- | :--- |
| `core/src/cloud.rs` | Connecting and sending: start here |
| `core/src/lib.rs` | Which files are sent, and the check that Nintendo is blocked |
| `switch/src/lib.rs` | The plugin itself: sockets, the message box, buttons, random numbers |
| `tls/src/lib.rs` | HTTPS, all in Rust, with the usual web certificates |
| `sd/` | The hosts file |

**The recorder isn't included.** The `plugin.zip` in a release is this code plus our recorder, which comes only as that finished file. If you'd rather run only what you can read, build it yourself: it does everything above except recording, and sends the small match file.

`cargo test` runs the tests on a computer. `./build.sh` makes `out/plugin.zip`. It needs `cargo install --locked cargo-skyline`, then `cargo skyline update-std`.

There are no game files here. Licences of the libraries in the plugin are in [THIRD-PARTY.txt](THIRD-PARTY.txt).

Not affiliated with Nintendo.
