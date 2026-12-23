# Project Goxxuxia

**English** · [Čeština](README.cs.md)

A brick-built game platform inspired by the era around 2016. Everything is written from scratch in Rust: rendering, server, networking, scripting, the home pages and the Studio. The names, logo, characters, items, sounds and games are original.

## Getting started

**[Download the latest version](https://github.com/StCZE/project-goxxuxia/releases/latest)**, unpack the whole ZIP and start `goxxuxia.exe`. There is nothing to install. You need 64-bit Windows and a graphics card that supports DirectX 12, Vulkan or OpenGL 3.3. The program picks one by itself; you can choose another in Settings, and if it does not start, the program falls back to one that works.

The program isn't digitally signed, so Windows may show a blue "Windows protected your PC" window. If you trust the download, choose **More info** and then **Run anyway**.

Your profile, your own games and your progress are stored in the `userdata` folder next to the program.

### Updates

From version 0.3.0 on, the game can update itself. At most once a day it asks GitHub whether there is a newer version. If there is one, a window shows what's new, and nothing is downloaded until you press **Update**. The check sends nothing about you beyond what any web request does, such as your IP address, and you can turn it off in Settings.

Every update carries the author's signature. The game refuses a file that is unsigned, altered or incomplete, and an older version too. Your `userdata` folder stays untouched. If the new version doesn't start, the previous one comes back by itself.

The program picks up the language of Windows on first start. To switch it, use the welcome window, the Settings page or Esc → Settings in a game.

### Building from source

You need Windows, a current version of [Rust](https://rustup.rs) and the Visual Studio C++ Build Tools. The first build takes a few minutes.

```powershell
cargo build --release
```

The finished program is `target\release\goxxuxia.exe`. You can copy it anywhere.

## What's inside

| Part | Contents |
| --- | --- |
| Home pages | Games, catalog with 59 items to wear, avatar, profile with badges, friends, create, network play, settings |
| Games | Seven built-in games, listed below |
| In-game menu (Esc) | Players, settings, report, help, recording |
| Terrain and water | Smooth terrain you can dig and build, a sea with waves, swimming, boats, and objects that float or sink depending on their material |
| Sound and music | Original sounds and music in every game; game authors can add WAV, OGG and MP3 files, and every game has a Credits and licenses page |
| Sky and weather | Day and night, rain, storm, snow, fog and sandstorm, the same for all players; it doesn't rain under a roof |
| Studio | Home, Model, Terrain, World and View tabs, object list, explorer, properties, sounds, rotation rings, terrain brushes, command bar, script editor, play testing, undo |
| Chat filter | Masks swear words in 16 languages, repeated swearing turns chat off, see below |
| Languages | Czech and 15 others, see below |
| Currency | Gox, earned from badges and the daily reward. Nothing can be bought with real money. |

### Built-in games

The ID is the name used on the command line and in the source files. The IDs are Czech.

| Game | ID | What you do |
| --- | --- | --- |
| Goxxuxia Plaza | `namesti` | collect coins, play football, bounce on the trampoline, climb the lookout |
| Pearl Islands | `ostrovy` | dive, dig, sail and change gravity |
| Lava Run | `veze` | twelve stages over hot lava, your progress is saved |
| Brick Factory | `tovarna` | claim a plot, run the machines and build the biggest factory |
| Survive the Disaster | `katastrofy` | a different map and disaster each round, try to be the last one standing |
| Gox's Pizzeria | `pizzerie` | run a pizzeria together |
| Zombie Night | `zombici` | take a sword and survive as many waves as you can |

## Languages

Czech, English, Spanish, Portuguese, French, German, Italian, Polish, Icelandic, Ukrainian, Russian, Arabic, Chinese (Simplified and Traditional), Japanese and Korean.

The pages, menus, Studio and built-in games are translated. Chat and player names are not. Script errors are available in Czech and English only.

Arabic text runs from right to left, but the window layout stays the same as in the other languages.

## Controls

| Key | Action |
| --- | --- |
| W A S D, Space | move and jump |
| right mouse button, wheel | turn and zoom the camera (fully zoomed in = first person) |
| L | lock the camera behind your character |
| left mouse button | use a tool or click a part |
| 1–9 | tools from the backpack |
| / | chat; `/e dance` plays an emote |
| G | emote menu |
| W A S D, Space in a car or boat | drive, get out |
| in water | Space takes you up, holding W while looking down makes you dive, Space near the shore lifts you out |
| Tab, Esc, F11 | player list, menu, full screen |
| F12, F9 | screenshot (PNG), start and stop video (MP4 without sound) |

Screenshots and videos are saved to the `snimky` folder inside the player data.

### Emotes

Type `/e` and a name in the chat, or press G and click. There are sixteen: `dance`, `dance2`, `dance3`, `dance4`, `wave`, `cheer`, `clap`, `laugh`, `point`, `bow`, `salute`, `shrug`, `robot`, `think`, `sit` and `sleep`. The other players see them too. Moving ends the emote.

## Pearl Islands

Seven islands where you can try out the terrain, water and gravity. Pearls, coins and purchases are saved.

| Place | What's there |
| --- | --- |
| Islands, bays and a cave | 30 pearls on the hills, on the islets and under water |
| Red crosses | buried treasure, dig it up with the shovel; the holes heal by themselves after a while |
| Pier | four boats, a race around the islands and a test of which materials float |
| Harbour shop | flippers, pearl finder, dynamite and a stronger motor |
| Lighthouse on the hilltop | switches the gravity of the whole world to the Moon, Mars or Jupiter for 40 seconds |

A storm with high waves arrives roughly every four minutes and leaves shells on the beaches.

## Gox's Pizzeria

Pick a job on a coloured circle in the back room, or click something that belongs to another job and join it on the spot. Each job has its own work clothes. If a job is empty for a minute, a slow robot fills in, so you can also play alone.

| Job | What you do | Pay |
| --- | --- | --- |
| Register | the customer says what they want; click the pizza, the raspberry soda if ordered, then Pay | 8 (+4 tip for quick service) |
| Kitchen | put dough on a board, click three times to roll it, add sauce and the ordered toppings, bake; a finished pizza burns after half a minute | 10 (+5 when taken out in time) |
| Packing | box, pizza from the belt, cutting, raspberry soda if ordered, shelf | 10 (+3 for the soda) |
| Delivery | take boxes from the shelf, drive to the house shown by the arrow and step on the doormat | 20–30 |
| Warehouse | coloured circles make crates, the truck takes them to the unloading bay behind the pizzeria | 6 per crate (+4 when supplies are low) |
| Management (one player only) | adverts, bonuses and turbo ovens; a board shows where work is waiting | 3 per delivery |

Every job has five levels. Each level adds one coin to the pay for that job. An arrow guides you step by step on the first level. Everyone shares a shift goal: when enough pizzas are delivered, everyone who worked gets 25 coins.

The back room sells sneakers, a thermal bag and a strong engine. Money and purchases are saved on the server you play on. You can also drive the car into the sea.

## Sounds in games

Besides the sounds of the program, a game can contain files added by its author. When you join someone else's game, they are downloaded just once, and the program keeps them in memory until you leave.

- **Volume:** Settings, and Esc → Settings in a game, have separate sliders for "Music in games" and "Sounds added to games". With the second one at zero, the files aren't downloaded at all.
- **Credits and licenses:** a button on the game's page and under Esc → Help in a game. The page fills itself in from what the author entered in the Studio. Links are only copied to the clipboard; the program never opens them.
- **Damaged file:** the game skips it, shows a notice and carries on.

### Your own sound in the Studio

On the **Model** tab, press **Sounds** and then **Add a sound…**, or drag a file into the window. You can listen to the sound, trim it, set its volume and choose a license. **Add to game** then creates a `Sound` object. If a part is selected at that moment, the sound comes from the part and fades with distance; otherwise it is heard equally everywhere.

| License | What the Studio asks for |
| --- | --- |
| My own recording | a confirmation that it is your own work |
| CC0, public domain | a link to the source |
| CC BY, CC BY-SA | the author's name, a link and any changes |
| CC BY-NC, CC BY-ND and their combinations | the same; NC adds a warning that the game shouldn't make money, ND turns trimming off |
| Unknown | you can save and test the game, but not open it to the network |

A single file can have up to 8 MB and 5 minutes, a whole game up to 64 sounds, 24 MB and 15 minutes. The program can't check the license; it only asks for it and shows it to the players. Whoever adds the file is responsible for it. Being downloaded from the internet doesn't mean you may use it.

## Chat filter

The filter runs on the server, so nobody can turn it off by modifying their own client. Other players see `####` instead of the swear word. It also recognises added accents, digits in place of letters, spaces and dots between letters, stretched words and lookalike Cyrillic letters. Player names are checked too.

The third message with a swear word within two minutes turns the player's chat off for 1 minute, then for 5, 15 and 60. To add your own words, put them in a file named `filtr.txt` in the folder where the server stores its data (`userdata/data` next to the program, `server-data` for the standalone server). Write one word per line; an asterisk stands for any ending, for example `broccol*`. The file is read when a game starts.

No filter is perfect, and someone determined will get around it. For those cases the in-game menu lets you mute, report and kick players.

## Playing with friends

1. Tick "Allow players from the network" on the game's page and press Play. Windows may ask for permission in the firewall.
2. Others on the same network see the game on their home page and under "Network play".
3. Anyone who doesn't see it can connect to the computer's address and the port shown in the in-game menu (Esc).

To add a friend while playing, go to Esc → Players → Add Friend. The other player has to agree. Friends are recognised by name, and the home page shows which of them are playing on the same network.

Reports don't go to any company. Whoever started the server sees them, and they are saved there in the file `hlaseni.txt`. The host can kick players, and everyone can mute someone else's chat.

Everyone needs the same version of the program. Older versions can't connect to this one.

> [!WARNING]
> The connection is not encrypted and the server doesn't check passwords. Play with people you know, and think twice before exposing the port to the internet.

### Standalone server

It runs without a window. In the downloaded ZIP it sits right next to `goxxuxia.exe`, so leave out `target\release\`:

```powershell
.\target\release\goxxuxia-server.exe run veze --port 53640
```

| Command or option | Meaning |
| --- | --- |
| `list` | print the IDs of the built-in games |
| `run <game>` | ID of a built-in game or a path to a `.goxx` file |
| `--port N` | port to listen on, 53640 by default |
| `--players N` | maximum number of players |
| `--data FOLDER` | where to store progress, reports and `filtr.txt`, `server-data` by default |

The server prints its messages in Czech. Stop it with Ctrl+C.

## Scripting

Scripts are written in Lua (Luau) and run on the server, in a sandbox with no access to the disk or the network.

```lua
local part = script.Parent

part.Touched:Connect(function(other)
	local player = game.Players:GetPlayerFromCharacter(other.Parent)
	if player then
		player:AwardBadge("touch", "You touched it!", 10)
		workspace:PlaySound("win", part.Position)
	end
end)
```

### Teams, cars and signs

| Lua | What it does |
| --- | --- |
| `Seat`, `VehicleSeat` | a seat and a driver's seat; the parts in the same model form the car. Events `Occupied(player)` and `Vacated(player)`, method `seat:Sit(player)` |
| `Team` in the `Teams` service, `player.Team = team` | teams with a colour; the leaderboard is grouped and summed by team |
| `SurfaceGui` inside a part | text on a side of the part (`Text`, `Face`, `TextSize`, 0 = fill the side) |
| `player:Popup("+10")` | a reward popping up in the corner |
| `player:ShowPanel(id, title, text, button)` | a panel with instructions; the answer arrives in the event `player.PanelClosed(id, ok)` |
| `character.Humanoid.Emote = "dance"` | plays an emote on a player's or your own figure, an empty text stops it; when a player starts one, `player.Emoted(name)` fires |
| `player:PointAt(position, text)` | an arrow to a target with the distance; call it without a position to hide it |
| `game:FilterText(text)` | returns the text with swear words masked |

### Sky, weather and gravity

In the Studio, all of this is on the **World** tab. These are properties and events of `game.Lighting` unless stated otherwise.

| Lua | What it does |
| --- | --- |
| `ClockTime`, `DayLength` | time of day from 0 to 24, and how many minutes a full day takes; 0 = time stands still |
| `Sunrise`, `Sunset` | events at 6:00 and 18:00, handy for lamps |
| `Weather` | `Clear`, `Cloudy`, `Rain`, `Storm`, `Snow`, `Fog` or `Sandstorm`; the change is gradual |
| `WeatherPower`, `Wind` | strength from 0 to 1, direction and speed of the wind as a `Vector3` |
| `WeatherMinutes` | after how many minutes the weather changes by itself, 0 = never |
| `WeatherChanged(name)` | event fired when the weather changes |
| `SunSize`, `SunColor`, `MoonSize`, `Stars` | look of the sun, moon and stars |
| `workspace.Gravity` | gravity of the whole world, 196.2 on Earth; a negative value pulls upward |
| `GravityZone` | a part with its own `Gravity` for everything inside it |

You can add your own sky picture on the World tab: a PNG or JPG that is twice as wide as it is tall. The Studio asks for its author and license, and players see both in the in-game help. The program can't check the license, so only use pictures you have the right to use.

### Sounds

| Lua | What it does |
| --- | --- |
| `workspace:PlaySound(name, position, pitch)` | plays a sound once; without a position it is heard everywhere, a pitch of 1 is normal. The name is a sound of the program or a file added to the game |
| `Sound` | an object with a sound: `SoundId` is a sound of the program, `SoundFile` the name of an added file, which takes priority. It also has `Volume` and `Pitch` |
| `Sound.Looped`, `Sound.Playing` | plays over and over, and is playing right now; players who join later hear it too |
| `Sound.MaxDistance` | how far the sound carries when it is inside a part |
| `sound:Play()`, `sound:Stop()` | starts and stops it |

Sounds of the program: `click`, `coin`, `jump`, `land`, `hit`, `boom`, `win`, `lose`, `swing`, `pop`, `buy`, `checkpoint`, `spring`, `alarm`, `death`, `notify`, `engine`, `horn`, `sizzle`, `bell`, `splash`, `dig`, `rain`, `wind`, `thunder` and `growl`. These are made for looping: `waves`, `birds`, `crickets`, `fountain`, `fire`, `machine`, `rumble` and the music `music_town`, `music_climb`, `music_cafe` and `music_night`.

### Terrain and water

| Lua | What it does |
| --- | --- |
| `workspace.Terrain:FillBall(center, radius, "Rock")` | adds a ball of terrain, `"Air"` digs it out instead; `FillBlock(cframe, size, material)` and `FillCylinder(cframe, height, radius, material)` work the same way. Returns `true` if the terrain really changed |
| `:Flatten(point, radius, material)`, `:Smooth(point, radius)`, `:Paint(point, radius, material)` | flattens, smooths, repaints |
| `:Restore(point, radius)`, `:Clear()` | returns the terrain to how it was when the game started, removes all terrain |
| `:Generate("Island", 7)` | creates a landscape: `Meadow`, `Hills`, `Mountains`, `Island` or `Archipelago`; the number picks the variant |
| `:GetHeight(x, z)`, `:GetMaterial(point)` | height of the surface, material or `"Air"` |
| `Terrain.WaterEnabled`, `WaterLevel`, `WaterColor`, `WaterTransparency`, `WaveSize`, `WaveSpeed` | the sea |
| `workspace:GetWaterHeight(point)` | water level above the point, or `nil` |
| `workspace:Explode(point, radius, force, true)` | an explosion that leaves a crater in the terrain |
| `part.Density` | density compared to water, below 1 it floats; 0 = by material |
| `seat.Floats = true` on a `VehicleSeat` | turns the model into a boat |

Terrain materials: `Grass`, `Rock`, `Ground`, `Sand`, `Snow`, `Ice`, `Concrete`, `Lava`.

The water level is fixed. Water doesn't flow, so digging a channel from the sea won't make it pour in.

You'll find more examples in the Studio under the Toolbox button and in copies of the finished games (Create → Finished games to take apart).

## Development

```
crates/goxx-core     data model, physics, scripting, networking, server
crates/goxx-client   window: rendering, pages, game, Studio
crates/goxx-client/lang   translations, one JSON file per language
crates/goxx-server   standalone server and game builder
crates/goxx-update   updates: signature, download, swapping files; tool for signing releases
places/src           sources of the built-in games in Lua
places               built games
```

```powershell
cargo test --workspace
```

Two longer test runs are skipped by default. In the first, robots run the whole pizzeria on their own (about 100 s):

```powershell
cargo test -p goxx-core --test pizzerie -- --ignored
```

In the second, a player finishes the island race, sails through a storm and digs up every treasure (about 65 s):

```powershell
cargo test -p goxx-core --test places -- --ignored
```

The code comments are in Czech. So are the texts in the code, because they double as translation keys. Put a new text into `t("…")` or `tr!("…")` and add it to every file in `lang`. If a translation is missing, a test reports it.

After changing the source of a game, build the games again:

```powershell
cargo run -p goxx-server -- build places/src/namesti.lua places/src/ostrovy.lua places/src/veze.lua places/src/tovarna.lua places/src/katastrofy.lua places/src/pizzerie.lua places/src/zombici.lua --out places
```

### Signing a release

The game only installs updates signed with a private key that never leaves its owner's computer. The key is created once. It is saved to `goxxuxia-klic` in the user's home folder, and its public part goes to `crates/goxx-client/update-key.pub`:

```powershell
cargo run -p goxx-update -- novy-klic
```

Back the key up. Without it, versions that are already out can never be updated again. If `update-key.pub` is empty, updates are switched off. When the ZIP is ready, sign it:

```powershell
cargo run -p goxx-update -- podepsat goxxuxia-0.4.0-windows-x64.zip 0.4.0 news.json
```

If the key is only on a USB drive, set the `GOXX_KLIC` environment variable to the path of the key file first.

The file `news.json` holds the release notes by language code, for example `{"en": "…", "cs": "…"}`. Upload the resulting `update.txt` to the release next to the ZIP. The tag of the release has to be the bare version number, such as `0.4.0`.

### Screenshots

The client can take a screenshot without any clicking, for example `goxxuxia.exe --play veze --lang en --wait 3 --shot screenshot.png`. Use `--page autori:veze` for the credits page of a game.

## License

The project is available under the [MIT License](LICENSE). You can use, modify and share it, including commercially, as long as you keep the copyright notice and the license text.

The libraries and fonts it uses have their own licenses. The downloadable ZIP lists them in `THIRD-PARTY-LICENSES.txt`.
