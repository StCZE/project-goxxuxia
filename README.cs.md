# Project Goxxuxia

[English](README.md) · **Čeština**

Vlastní herní platforma z kostek inspirovaná érou kolem roku 2016. Celá je napsaná od nuly v Rustu: vykreslování, server, síť, skripty, domovské stránky i Studio. Názvy, logo, postavy, předměty, zvuky a hry jsou původní.

## Spuštění

**[Stáhni nejnovější verzi](https://github.com/StCZE/project-goxxuxia/releases/latest)**, celý ZIP rozbal a spusť `goxxuxia.exe`. Nic se neinstaluje. Potřebuješ 64bitový Windows a grafiku s podporou DirectX 12, Vulkan nebo OpenGL 3.3. Program si vybere sám; v Nastavení se dá zvolit jiná, a kdyby se nespustila, vrátí se k té, která funguje.

Program není digitálně podepsaný, takže Windows může ukázat modré okno „Systém Windows ochránil váš počítač“. Jestli souboru věříš, zvol **Další informace** a potom **Přesto spustit**.

Profil, vlastní hry a postup se ukládají do složky `userdata` vedle programu.

### Aktualizace

Od verze 0.3.0 se hra umí aktualizovat sama. Nejvýš jednou denně se zeptá GitHubu, jestli je novější verze. Když je, ukáže okno s novinkami, a dokud nedáš **Aktualizovat**, nic nestahuje. Kontrola o tobě neposílá nic navíc proti běžnému otevření webu (GitHub uvidí třeba IP adresu) a v Nastavení se dá vypnout.

Každá aktualizace má podpis autora. Nepodepsaný, změněný nebo nedostažený soubor i starší verzi hra odmítne. Složka `userdata` zůstane beze změny. Když se nová verze nerozběhne, sama se vrátí ta předchozí.

### Sestavení ze zdrojů

Potřebuješ Windows, aktuální [Rust](https://rustup.rs) a nástroje Visual Studio C++ Build Tools. První sestavení trvá několik minut.

```powershell
cargo build --release
```

Hotový program je potom `target\release\goxxuxia.exe`. Můžeš ho zkopírovat kamkoli.

## Co v tom je

| Část | Obsah |
| --- | --- |
| Domovské stránky | Hry, katalog s 59 předměty na oblečení, postava, profil s odznaky, přátelé, tvorba, hra v síti, nastavení |
| Hry | Náměstí Goxxuxia, Perlové ostrovy, Lávová dráha, Továrna na kostky, Přežij katastrofu, Pizzerie U Goxe, Noc zombíků |
| Nabídka ve hře (Esc) | Hráči, nastavení, hlášení, nápověda, nahrávání |
| Terén a voda | Hladký terén, který jde kopat a stavět, moře s vlnami, plavání, lodě a věci, které plavou nebo se potopí podle materiálu |
| Zvuky a hudba | Vlastní zvuky a hudba v každé hře; autor hry může přidat i soubory WAV, OGG a MP3 a každá hra má stránku Autoři a licence |
| Obloha a počasí | Den a noc, déšť, bouřka, sníh, mlha a písečná bouře, všem hráčům stejně; pod střechou neprší |
| Studio | Karty Domů, Model, Krajina, Svět a Zobrazení, seznam objektů, průzkumník, vlastnosti, zvuky, otáčecí kruhy, štětce na krajinu, příkazový řádek, editor skriptů, zkouška hry, krok zpět |
| Filtr chatu | Začerní sprostá slova v 16 jazycích, opakované nadávání vypne chat, viz níže |
| Jazyky | Čeština a 15 dalších, viz níže |
| Měna | Goxy za odznaky a denní odměnu. Nic se nedá koupit za skutečné peníze. |

## Jazyky

Čeština, angličtina, španělština, portugalština, francouzština, němčina, italština, polština, islandština, ukrajinština, ruština, arabština, čínština (zjednodušená a tradiční), japonština a korejština.

Při prvním spuštění se vybere jazyk Windows. Změníš ho v úvodním okně, na stránce Nastavení nebo ve hře pod Esc → Nastavení. Přeložené jsou stránky, nabídky, Studio i vestavěné hry. Chat a jména se nepřekládají. Chyby skriptů jsou jen česky a anglicky.

U arabštiny se text píše zprava doleva, ale rozložení oken zůstává stejné jako v ostatních jazycích.

## Ovládání ve hře

| Klávesa | Akce |
| --- | --- |
| W A S D, mezerník | pohyb a skok |
| pravé tlačítko, kolečko | otáčení a přiblížení kamery (úplně blízko = pohled první osoby) |
| L | zámek kamery za postavou |
| levé tlačítko | použít nástroj nebo kliknout na díl |
| 1–9 | nástroje z batohu |
| / | chat; `/e dance` pustí emote |
| G | nabídka emotů |
| W A S D, mezerník v autě a člunu | řízení, vystoupit |
| ve vodě | mezerník tě vynese nahoru, pohledem dolů při W se potopíš, u břehu tě mezerník vyhoupne ven |
| Tab, Esc, F11 | seznam hráčů, nabídka, celá obrazovka |
| F12, F9 | snímek obrazovky (PNG), začátek a konec videa (MP4 bez zvuku) |

Snímky a videa se ukládají do složky `snimky` mezi daty hráče.

### Emoty

Do chatu napiš `/e` a název, nebo zmáčkni G a klikni. Je jich šestnáct: `dance`, `dance2`, `dance3`, `dance4`, `wave`, `cheer`, `clap`, `laugh`, `point`, `bow`, `salute`, `shrug`, `robot`, `think`, `sit` a `sleep`. Vidí je i ostatní hráči. Pohybem emote skončí.

## Perlové ostrovy

Sedm ostrovů, na kterých si vyzkoušíš terén, vodu i gravitaci. Perly, mince a nákupy se ukládají.

| Místo | Co tam je |
| --- | --- |
| Ostrovy, zátoky a jeskyně | 30 perel na kopcích, na ostrůvcích i pod vodou |
| Červené křížky | poklad v zemi, vykopeš ho lopatou; jámy se po chvíli samy zahojí |
| Molo | čtyři čluny, závod kolem ostrovů a zkouška, který materiál plave |
| Obchod v přístavu | ploutve, hledač perel, dynamit a silnější motor |
| Maják na vrcholu | na 40 sekund přepne gravitaci celého světa na Měsíc, Mars nebo Jupiter |

Zhruba každé čtyři minuty přijde bouře s vysokými vlnami a po ní zůstanou na plážích mušle.

## Pizzerie U Goxe

Profesi si vybereš na barevném kruhu v zázemí, nebo klikni na věc jiné profese a rovnou se k ní přidej. Každá profese má vlastní pracovní oblečení. Kde minutu nikdo nepracuje, tam zaskočí pomalý robot, takže jde hrát i v jednom člověku.

| Profese | Co dělá | Výplata |
| --- | --- | --- |
| Pokladna | zákazník řekne, co chce; klikni na pizzu, případně na malinovku, a pak na Zaplatit | 8 (+4 spropitné za rychlost) |
| Kuchyně | těsto polož na prkno, třemi kliknutími ho vyválej, přidej omáčku a přísady podle tabule a upeč; po půl minutě se hotová pizza spálí | 10 (+5 za včasné vyndání) |
| Balení | krabice, pizza z pásu, nakrájet, případně malinovka, regál | 10 (+3 za malinovku) |
| Rozvoz | vezmi krabice z regálu, dojeď autem k domu podle šipky a stoupni na rohožku | 20–30 |
| Sklad | barevné kruhy vyrobí bedny, valník je odveze na vykládku za pizzerií | 6 za bednu (+4, když zásoby docházejí) |
| Vedení (jen jeden) | reklama, prémie a turbo pece; tabule ukazuje, kde práce čeká | 3 za každé doručení |

Každá profese má pět úrovní a s každou je výplata v ní o peníz vyšší. Na první úrovni tě šipka vede krok za krokem. Všichni mají společný cíl směny: když se doveze dost pizz, každý, kdo pracoval, dostane 25 peněz.

Za výdělek jsou v zázemí tenisky, termotaška a silný motor. Peníze i nákupy se ukládají na serveru, kde hraješ. Autem se dá sjet i do moře.

## Zvuky ve hrách

Hra může mít kromě zvuků z programu i soubory, které do ní vložil její autor. Po připojení k cizí hře se stáhnou jen jednou a program si je nechá v paměti, dokud hru neopustíš.

- **Hlasitost:** v Nastavení a ve hře pod Esc → Nastavení jsou zvlášť posuvníky „Hudba ve hrách“ a „Zvuky vložené do her“. Když ten druhý stáhneš na nulu, soubory se ani nestáhnou.
- **Autoři a licence:** tlačítko na stránce hry a ve hře pod Esc → Nápověda. Stránka se vyplní sama z toho, co autor hry zadal ve Studiu. Odkazy se jen kopírují do schránky, program je sám neotevírá.
- **Poškozený soubor:** hra ho přeskočí, ukáže o tom oznámení a běží dál.

### Vlastní zvuk ve Studiu

Na kartě **Model** dej **Zvuky** a potom **Přidat zvuk…**, nebo soubor přetáhni do okna. Zvuk si přehraješ, ořízneš, nastavíš mu hlasitost a vybereš licenci. Tlačítko **Vložit do hry** pak přidá objekt `Sound`. Když je předtím vybraný díl, zvuk vychází z něj a s dálkou slábne, jinak je slyšet všude stejně.

| Licence | Co Studio chce |
| --- | --- |
| Vlastní nahrávka | potvrzení, že je to tvoje dílo |
| CC0, volné dílo | odkaz na zdroj |
| CC BY, CC BY-SA | jméno autora, odkaz a případné úpravy |
| CC BY-NC, CC BY-ND a jejich kombinace | totéž; u NC upozorní, že hra nemá vydělávat peníze, u ND nedovolí ořez |
| Neznámá | hru si uložíš a vyzkoušíš, ale do sítě ji nepustíš |

Jeden soubor může mít nejvýš 8 MB a 5 minut, celá hra 64 zvuků, 24 MB a 15 minut. Program licenci neověří, jen se zeptá a ukáže ji hráčům. Za správnost odpovídá ten, kdo soubor vložil. Staženo z internetu neznamená, že ho smíš použít.

## Filtr chatu

Filtr běží na serveru, takže ho nikdo nevypne úpravou svého klienta. Místo sprostého slova uvidí ostatní `####`. Pozná i háčky a čárky navíc, číslice místo písmen, mezery a tečky mezi písmeny, natahování a podobná písmena z azbuky. Kontroluje i jména hráčů.

Třetí sprostá zpráva během dvou minut vypne hráči chat na 1 minutu, potom na 5, 15 a 60. Vlastní slova přidáš do souboru `filtr.txt` ve složce, kam server ukládá data (`userdata/data` vedle programu, u samostatného serveru `server-data`). Píše se jedno slovo na řádek a hvězdička znamená libovolné pokračování, třeba `brokolic*`. Soubor se načte při startu hry.

Žádný filtr není dokonalý a kdo chce, ten ho obejde. Pro takové případy je v nabídce hry ztlumení, hlášení a vyhození hráče.

## Hra s kamarády

1. U hry zaškrtni „Pustit hráče ze sítě“ a dej Hrát. Windows se může zeptat na povolení ve firewallu.
2. Ostatní ve stejné síti hru uvidí na domovské stránce a v části „Hra v síti“.
3. Kdo ji nevidí, připojí se na adresu počítače a port z nabídky hry (Esc).

Přítele přidáš ve hře: Esc → Hráči → Přidat přítele. Druhý hráč musí souhlasit. Přátelé se poznají podle jména a na domovské stránce uvidíš, kdo z nich právě hraje ve stejné síti.

Hlášení hráče nejde žádné firmě. Uvidí ho ten, kdo spustil server, a uloží se u něj do souboru `hlaseni.txt`. Hostitel může hráče vyhodit a každý si může ztlumit cizí chat.

Všichni potřebují stejnou verzi programu. Starší verze se k téhle nepřipojí.

Spojení není šifrované a server nikoho neověřuje heslem. Hraj s lidmi, které znáš, a port nevystavuj do internetu bez rozmyslu.

Samostatný server bez okna. Ve staženém ZIPu je hned vedle `goxxuxia.exe`, takže `target\release\` vynech:

```powershell
.\target\release\goxxuxia-server.exe run veze --port 53640
```

Místo jména vestavěné hry (`namesti`, `ostrovy`, `veze`, `tovarna`, `katastrofy`, `pizzerie`, `zombici`) může být cesta k souboru `.goxx`.

## Skripty

Skripty jsou v jazyce Lua (Luau) a běží na serveru v izolovaném prostředí bez přístupu k disku a síti.

```lua
local dil = script.Parent

dil.Touched:Connect(function(jiny)
	local hrac = game.Players:GetPlayerFromCharacter(jiny.Parent)
	if hrac then
		hrac:AwardBadge("dotek", "Dotkl ses!", 10)
		workspace:PlaySound("win", dil.Position)
	end
end)
```

Pro týmy, auta a nápisy slouží tohle:

| Lua | Co udělá |
| --- | --- |
| `Seat`, `VehicleSeat` | sedačka a sedačka řidiče; díly ve stejném modelu tvoří auto. Události `Occupied(hrac)` a `Vacated(hrac)`, metoda `sedacka:Sit(hrac)` |
| `Team` ve službě `Teams`, `hrac.Team = tym` | týmy s barvou, žebříček se podle nich rozdělí a sečte |
| `SurfaceGui` v dílu | nápis na stěně dílu (`Text`, `Face`, `TextSize`, 0 = vyplnit stěnu) |
| `hrac:Popup("+10")` | vyskakovací odměna v rohu |
| `hrac:ShowPanel(id, nadpis, text, tlacitko)` | panel s výukou, odpověď přijde událostí `hrac.PanelClosed(id, ok)` |
| `postava.Humanoid.Emote = "dance"` | pustí emote postavě hráče i vlastní figurce, prázdný text ho zastaví; když ho pustí hráč, přijde událost `hrac.Emoted(nazev)` |
| `hrac:PointAt(poloha, text)` | šipka k cíli se vzdáleností, bez polohy zmizí |
| `game:FilterText(text)` | vrátí text se začerněnými sprostými slovy |

Obloha, počasí a gravitace. Ve Studiu je to všechno na kartě **Svět**. Kde není napsáno jinak, jde o vlastnosti a události `game.Lighting`:

| Lua | Co udělá |
| --- | --- |
| `ClockTime`, `DayLength` | hodina od 0 do 24 a kolik minut trvá celý den; 0 = čas stojí |
| `Sunrise`, `Sunset` | události v 6:00 a 18:00, hodí se třeba na lampy |
| `Weather` | `Clear`, `Cloudy`, `Rain`, `Storm`, `Snow`, `Fog` nebo `Sandstorm`; mění se plynule |
| `WeatherPower`, `Wind` | síla od 0 do 1, směr a rychlost větru jako `Vector3` |
| `WeatherMinutes` | po kolika minutách se počasí samo změní, 0 = nikdy |
| `WeatherChanged(nazev)` | událost při změně počasí |
| `SunSize`, `SunColor`, `MoonSize`, `Stars` | vzhled slunce, měsíce a hvězd |
| `workspace.Gravity` | gravitace celého světa, Země má 196,2; záporná táhne vzhůru |
| `GravityZone` | díl s vlastní `Gravity` pro všechno, co je uvnitř |

Vlastní obrázek oblohy vložíš na kartě Svět: PNG nebo JPG, dvakrát širší než vyšší. Studio se zeptá na autora a licenci a hráči obojí uvidí v nápovědě hry. Program licenci neověří, proto používej jen obrázky, na které máš právo.

Zvuky:

| Lua | Co udělá |
| --- | --- |
| `workspace:PlaySound(nazev, poloha, vyska)` | přehraje zvuk jednou; bez polohy je slyšet všude, výška 1 je běžná. Název je zvuk z programu, nebo soubor vložený do hry |
| `Sound` | objekt se zvukem: `SoundId` je zvuk z programu, `SoundFile` název vloženého souboru (má přednost). K tomu `Volume` a `Pitch` |
| `Sound.Looped`, `Sound.Playing` | hraje dokola a hraje právě teď; uslyší ho i hráč, který se připojí později |
| `Sound.MaxDistance` | jak daleko je zvuk slyšet, když je uvnitř dílu |
| `zvuk:Play()`, `zvuk:Stop()` | pustí a zastaví |

Zvuky z programu: `click`, `coin`, `jump`, `land`, `hit`, `boom`, `win`, `lose`, `swing`, `pop`, `buy`, `checkpoint`, `spring`, `alarm`, `death`, `notify`, `engine`, `horn`, `sizzle`, `bell`, `splash`, `dig`, `rain`, `wind`, `thunder` a `growl`. Dokola se hodí `waves`, `birds`, `crickets`, `fountain`, `fire`, `machine`, `rumble` a hudba `music_town`, `music_climb`, `music_cafe` a `music_night`.

Terén a voda:

| Lua | Co udělá |
| --- | --- |
| `workspace.Terrain:FillBall(stred, polomer, "Rock")` | přidá kouli terénu, `"Air"` ji naopak vykope; stejně `FillBlock(cframe, rozmery, material)` a `FillCylinder(cframe, vyska, polomer, material)`. Vrátí `true`, když se terén opravdu změnil |
| `:Flatten(bod, polomer, material)`, `:Smooth(bod, polomer)`, `:Paint(bod, polomer, material)` | zarovná, vyhladí, přebarví |
| `:Restore(bod, polomer)`, `:Clear()` | vrátí terén do podoby ze začátku hry, smaže ho |
| `:Generate("Island", 7)` | vytvoří krajinu: `Meadow`, `Hills`, `Mountains`, `Island`, `Archipelago`; číslo určuje podobu |
| `:GetHeight(x, z)`, `:GetMaterial(bod)` | výška povrchu, materiál nebo `"Air"` |
| `Terrain.WaterEnabled`, `WaterLevel`, `WaterColor`, `WaterTransparency`, `WaveSize`, `WaveSpeed` | moře |
| `workspace:GetWaterHeight(bod)` | hladina nad bodem, nebo `nil` |
| `workspace:Explode(bod, polomer, sila, true)` | výbuch, který v terénu nechá kráter |
| `dil.Density` | hustota proti vodě, pod 1 plave; 0 = podle materiálu |
| `sedacka.Floats = true` u `VehicleSeat` | z modelu bude loď |

Materiály terénu: `Grass`, `Rock`, `Ground`, `Sand`, `Snow`, `Ice`, `Concrete`, `Lava`.

Další ukázky najdeš ve Studiu pod tlačítkem Stavebnice a v kopiích hotových her (Tvorba → Hotové hry k rozebrání).

## Pro vývoj

```
crates/goxx-core     datový model, fyzika, skripty, síť, server
crates/goxx-client   okno: vykreslování, stránky, hra, Studio
crates/goxx-client/lang   překlady, jeden soubor JSON na jazyk
crates/goxx-server   samostatný server a sestavování her
crates/goxx-update   aktualizace: podpis, stažení, výměna souborů; nástroj na podepsání vydání
places/src           zdroje vestavěných her v Lua
places               sestavené hry
```

```powershell
cargo test --workspace
```

Delší zkoušky: roboti v pizzerii zvládnou celý provoz sami (asi 100 s) a na ostrovech jde dojet závod, přečkat bouři a vykopat všechny poklady (asi 65 s):

```powershell
cargo test -p goxx-core --test pizzerie -- --ignored
```

```powershell
cargo test -p goxx-core --test places -- --ignored
```

Texty v kódu jsou česky a slouží jako klíče překladů. Nový text dej do `t("…")` nebo `tr!("…")` a přidej ho do všech souborů v `lang`. Když někde chybí, test to ohlásí.

Po úpravě zdrojů her je znovu sestav:

```powershell
cargo run -p goxx-server -- build places/src/namesti.lua places/src/ostrovy.lua places/src/veze.lua places/src/tovarna.lua places/src/katastrofy.lua places/src/pizzerie.lua places/src/zombici.lua --out places
```

Klient umí pořídit kontrolní snímek bez klikání, například `goxxuxia.exe --play veze --lang de --wait 3 --shot snimek.png`. Stránku s autory hry ukáže `--page autori:veze`.

### Podepsání vydání

Hra nainstaluje jen aktualizaci podepsanou soukromým klíčem, který nikdy neopustí počítač svého majitele. Klíč se vytváří jen jednou. Uloží se do složky `goxxuxia-klic` ve složce uživatele a jeho veřejná část do `crates/goxx-client/update-key.pub`:

```powershell
cargo run -p goxx-update -- novy-klic
```

Klíč zálohuj. Bez něj už vydané verze nikdy nepůjde aktualizovat. Když je `update-key.pub` prázdný, jsou aktualizace vypnuté. Hotový ZIP podepíšeš takhle:

```powershell
cargo run -p goxx-update -- podepsat goxxuxia-0.4.0-windows-x64.zip 0.4.0 novinky.json
```

Když máš klíč jen na flashce, nastav předtím proměnnou prostředí `GOXX_KLIC` na cestu k jeho souboru.

V `novinky.json` je popis změn podle kódu jazyka, například `{"cs": "…", "en": "…"}`. Vzniklý `update.txt` nahraj k vydání vedle ZIPu. Značka vydání musí být samotné číslo verze, třeba `0.4.0`.

## Licence

Projekt je pod [licencí MIT](LICENSE). Můžeš ho používat, upravovat i šířit, a to i komerčně, když zachováš údaj o autorovi a text licence.

Použité knihovny a písma mají vlastní licence. Ve staženém ZIPu jsou v souboru `THIRD-PARTY-LICENSES.txt`.
