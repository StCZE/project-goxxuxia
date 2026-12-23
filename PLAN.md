# Plán na příště

Stav k 23. 12. 2026. Body 1 až 6 vyšly ve verzi 0.3.0. Bod 7 je naprogramovaný pro verzi 0.4.0, která ještě není vydaná. Věty „Už je“ popisují stav před začátkem práce na daném bodu.

## Pořadí

| Verze | Co v ní bude | Proč zrovna tak |
|---|---|---|
| **0.3.0** | automatické aktualizace, denní cyklus, vlastní obloha, gravitace a počasí ve Studiu, nové předměty v katalogu | Aktualizace jako první, ať další verze hráči dostanou sami. Obloha, den a počasí sahají na stejné místo v kódu, takže se vyplatí udělat je naráz. |
| **0.4.0** | vlastní zvuky s licencemi | Potřebují ukládání a posílání souborů, což zatím hra neumí. |

Na verzi 0.3.0 museli všichni ještě jednou přejít ručně, protože 0.2.0 se sama aktualizovat neumí. Verze 0.4.0 už přijde jako aktualizace. S 0.3.0 se po síti nedomluví, protože se změnil síťový protokol (z 6 na 7).

## 1. Automatické aktualizace

**Už je:** vydání na GitHubu s kontrolním součtem `.sha256`.

- [x] Po spuštění zjistit z GitHub Releases, jestli je novější verze. Nejvýš jednou denně a s vypínačem v Nastavení.
- [x] Ukázat okno „Je tu nová verze“ s popisem změn a tlačítky **Aktualizovat** a **Později**. Nikdy nestahovat bez souhlasu a nikdy nerušit rozehranou hru.
- [x] Stáhnout ZIP s ukazatelem průběhu, ověřit ho, vyměnit programy a spustit znovu.
- [x] Složku `userdata` nechat být.
- [x] Starou verzi si nechat, dokud se nová poprvé v pořádku nespustí. Když se nespustí, vrátit se k ní.
- [x] Hláška „Server používá jinou verzi hry“ nabídne aktualizaci rovnou.

**Bezpečnost:** kontrolní součet leží na stejném místě jako ZIP. Pozná poškozené stažení, ale ne podvržený soubor, kdyby se někdo dostal do účtu na GitHubu. Proto každé vydání podepsat vlastním klíčem a program přijme jen soubor se správným podpisem. Tajný klíč zůstane jen u tebe, nikdy nebude v repozitáři. Je potřeba ho zálohovat: bez něj by se už vydané verze nedaly aktualizovat.

**Jinak, než se plánovalo:** podpis je ECDSA P-256 a počítá ho knihovna Windows, takže nepřibyla žádná cizí závislost. Podpisový klíč už existuje a hra má v sobě jeho veřejnou část.

**Hotovo, když:** aktualizace projde z jedné zkušební verze na druhou, profil a hry zůstanou, a změněný nebo nedostažený ZIP program odmítne.

## 2. Denní cyklus (den a noc)

**Už je:** vlastnost `Lighting.ClockTime` (0 až 24), slunce se podle ní pohybuje, v noci svítí měsíc a hvězdy. Čas ale stojí, dokud ho neposune skript.

- [x] Nová vlastnost `Lighting.DayLength`: kolik minut trvá celý den, 0 = čas stojí. Výchozí 0, ať se stávající hry nezmění.
- [x] Čas počítá server, hráči ho mají stejný a pohybuje se plynule.
- [x] Obloha a mlha musí v noci samy ztmavnout. Teď zůstává barva oblohy i o půlnoci taková, jakou nastavil autor.
- [x] Plynulý přechod mezi sluncem a měsícem. Teď se směr světla a stínů přepne naráz.
- [x] Ve Studiu posuvník hodin s okamžitým náhledem a délka dne.
- [x] Skript pozná východ a západ slunce, například kvůli lampám nebo zombíkům.
- [x] Zapnout cyklus aspoň v jedné hře. Hodí se Náměstí nebo Zombie.

**Hotovo, když:** snímky z 0, 6, 12, 18 a 24 hodin navazují, bez skoků ve světle a stínech.

## 3. Obloha ve Studiu

**Už je:** barva nahoře a u obzoru, mraky, mlha a dohled. Jsou ale schované ve Vlastnostech objektu Lighting.

- [x] Nová karta v horním pásu Studia: hodiny, délka dne, obloha, mraky, mlha a počasí na jednom místě.
- [x] Hotové oblohy na jedno kliknutí: jasný den, západ slunce, noc, zataženo, vesmír, cizí planeta.
- [x] Velikost a barva slunce a měsíce, množství hvězd.
- [x] **Vlastní obloha z obrázku** (panorama 2 : 1, PNG nebo JPG). Obrázek se uloží do hry a dostanou ho i ostatní hráči.
- [x] Omezit velikost obrázku a při načtení ho zkontrolovat, protože přijde i z cizích her.
- [x] U obrázku povinné pole autor a licence, stejně jako u zvuků (bod 7).

**Jinak, než se plánovalo:** karta se jmenuje **Svět**, protože je na ní i gravitace.

**Hotovo, když:** vlastní obloha vydrží uložení, zveřejnění i připojení druhého hráče a vypadá stejně na DirectX 12, Vulkanu i OpenGL.

## 4. Gravitace ve Studiu

**Už je:** karta **Krajina → Gravitace** s předvolbami (Země, Měsíc, Mars, Jupiter, slabá, stav beztíže) a přesné číslo ve Vlastnostech objektu Workspace. Skript ji mění přes `workspace.Gravity`.

- [x] Posuvník s vlastní hodnotou přímo v nabídce, ne jen předvolby.
- [x] Přesunout nabídku tam, kde ji člověk najde. Karta Krajina k ní nesedí.
- [x] Gravitační zóna: díl, ve kterém platí jiná gravitace než v okolí.
- [x] Vyzkoušet nulovou gravitaci s postavou, auty, loděmi a volnými díly.

**Hotovo, když:** jde nastavit bez hledání ve Vlastnostech a zóna funguje stejně pro hráče i předměty.

## 5. Počasí ve Studiu

**Už je:** mraky, mlha, vlny na moři a částice (oheň, kouř, jiskry).

- [x] Počasí na výběr: jasno, zataženo, déšť, bouřka, sníh, mlha, písečná bouře. K tomu síla a vítr.
- [x] Déšť a sníh nesmí padat pod střechou. To je nejtěžší část.
- [x] Mokré plochy při dešti, blesk s hromem, vyšší vlny za bouřky, tráva a mraky ve větru.
- [x] Plynulé přechody a volba „náhodně se střídá“.
- [x] Ovládání skriptem, například `game.Lighting.Weather = "Rain"`.
- [x] V Nastavení hráče snížení nebo vypnutí efektů pro slabší počítače a možnost vypnout záblesky.

**Hotovo, když:** všichni hráči vidí stejné počasí, uvnitř budov neprší a hra zůstane plynulá.

## 6. Více předmětů v katalogu

**Už je:** 15 předmětů (10 na hlavu, 2 na obličej, 3 na záda), 8 obličejů a 8 triček. Karty podle druhu a filtr „Jen to, co ještě nemám“.

- [x] Zhruba 30 nových předmětů (je jich 44, z toho 7 za odznaky), hlavně na obličej a záda, kde je jich málo.
- [x] Nová místa na postavě: krk (šála, medaile), rameno (malý společník), kalhoty se vzorem.
- [x] Další obličeje a trička.
- [x] Řazení podle ceny, hledání a zkoušení na vlastní postavě před koupí.
- [x] Předměty za odznaky z her, které se nedají koupit.
- [x] Názvy přeložit do všech 15 jazyků.

**Zásada:** všechno vlastní návrh, nic podobného skutečným předmětům z Robloxu ani cizím značkám.

**Hotovo, když:** každý předmět vypadá dobře ze všech stran, při chůzi, v autě i při emotech.

## 7. Vlastní zvuky podle licencí

**Už je:** 22 vlastních zvuků, které si program sám počítá. Vlastní soubor zatím nahrát nejde.

- [x] Vložení zvuku ve Studiu (WAV, OGG, MP3) s ukázkou, ořezem a hlasitostí.
- [x] Zvuk a hudba dokola, zastavení a slyšitelnost podle vzdálenosti.
- [x] Povinný výběr licence u každého souboru:

  | Licence | Co po autorovi hry chceme |
  |---|---|
  | Vlastní nahrávka | potvrzení, že ji vytvořil |
  | CC0 / volné dílo | odkaz na zdroj |
  | CC BY | jméno autora, odkaz a případné úpravy |
  | CC BY-SA | totéž, jen s upozorněním, že upravený zvuk musí zůstat pod stejnou licencí |
  | Jen nekomerční (NC), bez úprav (ND) | upozornit na omezení, u ND nedovolit ořez |
  | Neznámá nebo „stažené z internetu“ | nepovolit zveřejnění hry |

- [x] Stránka **Autoři a licence** u každé hry, vyplní se sama.
- [x] Omezit délku a velikost souborů, posílat je hráčům jen jednou a poškozený soubor bezpečně odmítnout.
- [x] Hráč si může cizí zvuky ve hře ztlumit nebo vypnout.
- [x] Nové zvuky a hudba přímo v našich hrách: 12 zvuků navíc, z toho 4 skladby, a každá hra má vlastní zvukové pozadí.

**Pozor:** program licenci neověří, jen se na ni zeptá a ukáže ji. Za správnost odpovídá ten, kdo zvuk nahrál. Než se to začne dělat, přečíst si aktuální znění licencí.

**Jinak, než se plánovalo:** soubory čte nová knihovna `symphonia` (licence MPL 2.0, při vydání musí být v `THIRD-PARTY-LICENSES.txt`). „Zveřejnění“ znamená puštění hry do sítě, protože jinudy se hra k cizím hráčům nedostane. Hru se zvukem neznámého původu jde dál uložit a hrát sám. Volné dílo je samostatná volba vedle CC0.

**Hotovo, když:** hra s vlastním zvukem funguje i u připojeného hráče a stránka s autory souhlasí s tím, co autor vyplnil.

## Pro všechno

- Nové texty do všech 16 jazyků, české i anglické README a přehled pro skripty.
- Staré hry se musí otevřít a vypadat stejně jako dřív.
- Zkoušet na DirectX 12, Vulkanu i OpenGL.
- Při vydání nejdřív **Push origin**, teprve potom vytvořit vydání a značku na webu.

## Rozhodnuto

1. **Zvuky:** obojí, vkládání vlastních souborů ve Studiu i nové zvuky přímo ve hrách od nás. Knihovna na čtení souborů schválená.
