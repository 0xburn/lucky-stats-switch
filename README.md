# Lucky Stats for a modded Switch

A Skyline plugin that records your matches while you play and sends your finished Super Smash Bros. Ultimate matches to your [Lucky Stats](https://luckystats.gg) account.

> **This is an early test.** A modded console that goes online can be banned by Nintendo. This blocks Nintendo's servers, but that is no guarantee: use a console you can afford to lose.

    you play -> the plugin records the match to the SD card, and sends it as you play -> Lucky Stats

## What you need

- A Switch that already starts [Atmosphère](https://github.com/Atmosphere-NX/Atmosphere) ([NH Switch Guide](https://nh-server.github.io/switch-guide/)).
- Your own copy of Ultimate, version **13.0.5**. It says which on the title screen.
- A Lucky Stats account that has been let into the test. **Ask us first**: other accounts are told "Switch uploads aren't open to your account yet."

## Install

Turn the Switch off, put its SD card in your computer and **back up what is on it**.

### You already have Smash mods

1. Download `plugin.zip` from [Releases](../../releases) and unzip it onto the top level of the card, merging the folders. It adds two files:
   - `atmosphere/contents/01006A800016E000/romfs/skyline/plugins/liblucky_courier.nro`
   - `atmosphere/hosts/default.txt`, which blocks Nintendo. **If you already have a file there, do not replace it**: add our lines to yours. If there is an `emummc.txt` or `sysmmc.txt`, the console may read that one instead, so add them there too.
2. Check that the plugins folder above has these, and get what is missing:
   - [Skyline](https://github.com/skyline-dev/skyline) or [Ozone](https://github.com/WuBoytH/ozone/releases), [ARCropolis](https://github.com/Raytwo/ARCropolis/releases), [Smashline](https://github.com/HDR-Development/smashline/releases) and [nro_hook](https://github.com/ultimate-research/nro-hook-plugin/releases)
   - [smush_info](https://github.com/skpeter/smush_info/releases) (`smush_info-sd.zip`). It saves the match file that says who played and by which rules. Without it nothing is sent.
3. Remove `libacmd_hook.nro` and "Auto-Save Replays" if you have them. They clash with smush_info.

### You have no Smash mods yet

On a Mac or Linux, download `plugin.zip` and run `./card.sh path/to/plugin.zip`. It fetches everything else from its authors' own pages, checks each file against [parts.txt](parts.txt), and makes `out/card.zip`. Unzip that onto the top level of the card and merge the folders. It includes Atmosphère 1.12.3.

On Windows, download the files in [parts.txt](parts.txt) yourself. The third column says where each one goes.

## Test it from end to end

1. Start Atmosphère, then Ultimate, with Wi-Fi on. After about 20 seconds a code comes up.
2. Go to **[luckystats.gg/switch](https://luckystats.gg/switch)**, sign in, leave it on "My games", and enter the code. It works for 15 minutes; start the game again for a new one.
3. Play a normal match to the end and stay on the results screen for a few seconds.
4. Look at your [Personal Game Data Library](https://luckystats.gg/ult/tools/personal-replays). The match should be there within a minute, and opens in the viewer once it has been processed. There is nothing to wait for on the Switch: play on.
5. Play a second match, then close and restart the game. No code should come up, and nothing should be sent twice.

**Tell us how it went**, in an [issue](../../issues): your console and firmware version, whether the code came up and could be read, whether both matches arrived, and **whether the game kept its speed**. Add what `status.txt` and `recorder.txt` in `ultimate/lucky_courier/` on the card say. **Never share `key.txt`.**

## At a tournament

You have to run the event on Start.gg. On [luckystats.gg/switch](https://luckystats.gg/switch?for=tournament) choose **"A tournament I run"**, paste the Start.gg event, and enter the code of each setup. Its station number helps, but is optional. Nothing is set on the Switch.

Sets appear in [Live Tournaments](https://luckystats.gg/ult/tools/live-tournaments). Report them on Start.gg as usual, **with the characters**: that is how games find their set. The Switches disconnect by themselves a day after the tournament.

**A player's own Switch** that is connected already shows no code. Hold **L + R + D-pad down for three seconds**, outside a match, and it shows one for the organizer. Until the tournament is over its matches go there and not to the player's own games. Then it goes back by itself.

## If something is wrong

| `status.txt` says | What it means |
| :--- | :--- |
| `enter ... at luckystats.gg/switch` | Waiting for you to enter the code |
| `connected to Lucky Stats` | Ready: play a match |
| `friendlies mode`, `tournament mode` | Where matches go from now on |
| `for a tournament: enter ... at luckystats.gg/switch` | Waiting for the organizer to enter the code |
| `at a tournament: matches go there` | The player's own Switch is one of the tournament's until that is over |
| `sending a recording: 7 MB` | Seven parts have arrived |
| `sent 1` | The last match arrived |
| `NOT SENDING. Nintendo is not blocked` | The hosts file is not in use. Nothing is sent until it is |
| `will try again: ...` | A network problem. Matches wait on the card |
| No such file | The plugin did not start: is it in the right folder, and does Skyline work? |

`recorder.txt` says what the recorder is doing, and after a match how long it took for each frame, in microseconds (a frame has 16,667).

**If the game slows down,** put an empty file called `record.off` in `ultimate/lucky_courier/` and restart the game. Nothing is recorded then, and only the small match file is sent.

**To stop:** delete `liblucky_courier.nro`, or revoke the Switch in your account under App uploads. If you lose the card, do revoke it.

## What it sends

- To `luckystats.gg` only, over HTTPS: each match saved after you connected, as the game's own file. That has characters, costumes, name tags, stage, rules, the time and what was pressed on each frame.
- The recording of that match: what the fighters, projectiles, items, stage, camera and sound effects did on each frame, and how the fighters flashed. No video, no sound itself, nothing about your Nintendo account or console. Training is not recorded. When you watch a saved match, parts of it may be sent; they are deleted as soon as it turns out that nobody played it.
- A key that the console made up itself. It can do nothing but send matches. It is on the card as `ultimate/lucky_courier/key.txt`, unencrypted. A tournament's is beside it, as `key-tournament.txt`.
- Like any connection, your IP address.

Matches from before you connected stay on the card. Until you enter the code, only the key is sent, so that the site can give you one.

The parts by others have their own network use. smush_info shows the match that is on to anything on your Wi-Fi (port 4242, for stream overlays), Ozone offers its log there (port 6969), and ARCropolis asks GitHub for updates unless you turn that off in its menu.

**Blocking Nintendo.** Before it sends anything, the plugin looks up five of Nintendo's names and stops if one leads anywhere but back to the console. It sees what the game sees, not the rest of the system.

## The code

This repository has how the plugin connects, keeps its key, blocks Nintendo and sends the match file:

| | |
| :--- | :--- |
| `core/src/cloud.rs` | Connecting and sending: start here |
| `core/src/lib.rs` | Which files are sent, and the check that Nintendo is blocked |
| `switch/src/lib.rs` | The plugin itself: sockets, the message box, random numbers |
| `tls/src/lib.rs` | HTTPS, all in Rust, with the usual web certificates |
| `sd/` | The hosts file |

**The recorder is not in it.** The `plugin.zip` of a release is this code with our recorder added: the part that notes the match, and the part that keeps recordings on the card and sends them the same way as the match file. Those come only in that finished file. If you would rather run only what you can read, build the plugin yourself: it does all of the above except recording, and sends the small match file.

`cargo test` runs the tests on a computer. `./build.sh` makes `out/plugin.zip`; it needs `cargo install --locked cargo-skyline`, then `cargo skyline update-std`.

There are no game files here, and none are needed. Licences of the libraries in the plugin are in [THIRD-PARTY.txt](THIRD-PARTY.txt).

Not affiliated with Nintendo.
