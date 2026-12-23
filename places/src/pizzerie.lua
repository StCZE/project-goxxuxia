game:Describe{
	title = "Pizzerie U Goxe", creator = "Goxxuxia", genre = "Práce", maxPlayers = 20,
	description = "Vyber si profesi: u pokladny ber objednávky, v kuchyni peč, bal do krabic a autem je rozvez domů. Sklad doplní suroviny a vedení to celé řídí.",
	camFrom = V(78, 46, 104), camTo = V(-4, 6, 0),
}
Light.ClockTime = 14
Light.Clouds = 0.45
Light.FogEnd = 1400

-- ── Ostrov, moře a silnice ──
P("Dno", V(0, -17, 0), V(1200, 2, 1200), "#C9B684", "Sand")
P("Moře", V(0, -9, 0), V(1200, 14, 1200), "#2E86C1", "Water", { CanCollide = false, Transparency = 0.35, CastShadow = false })
P("Pláž", V(0, -9.2, 0), V(446, 15.6, 366), "#E3D3A0", "Sand")
P("Tráva", V(0, -1, 0), V(420, 2, 340), "#77B85C", "Grass")
local asfalt = "#555B65"
P("Silnice", V(0, 0.04, -88), V(266, 0.3, 16), asfalt, "Concrete")
P("Silnice", V(0, 0.04, 88), V(266, 0.3, 16), asfalt, "Concrete")
P("Silnice", V(-125, 0.05, 0), V(16, 0.3, 176), asfalt, "Concrete")
P("Silnice", V(125, 0.05, 0), V(16, 0.3, 176), asfalt, "Concrete")
P("Silnice", V(170, 0.04, 0), V(76, 0.3, 16), asfalt, "Concrete")
P("Parkoviště", V(80, 0.04, 0), V(76, 0.3, 62), "#626973", "Concrete")
P("Dvůr", V(-20, 0.04, -58), V(46, 0.3, 46), "#626973", "Concrete")
P("Příjezd ke skladu", V(-141, 0.03, 0), V(20, 0.3, 48), "#626973", "Concrete")
P("Chodník", V(0, 0.05, 55), V(16, 0.3, 52), "#D9CDB8", "Concrete")
for i = -5, 5 do
	for _, z in ipairs({ -88, 88 }) do P("Čára", V(i * 22, 0.2, z), V(9, 0.06, 0.7), "#F2F2EE", "SmoothPlastic", { CastShadow = false, CanCollide = false }) end
	if math.abs(i) < 4 then
		for _, x in ipairs({ -125, 125 }) do P("Čára", V(x, 0.21, i * 22), V(0.7, 0.06, 9), "#F2F2EE", "SmoothPlastic", { CastShadow = false, CanCollide = false }) end
	end
end
-- příboj na obou koncích pláže a ptáci v okolí
for _, x in ipairs({ -222, 222 }) do
	local b = P("Příboj", V(x, 1, 0), V(2, 2, 2), "#4DB6E8", "Water", { Transparency = 1, CanCollide = false, CastShadow = false })
	Loop("Příboj", "waves", 0.6, 300, b)
end
Loop("Ptáci", "birds", 0.14)
-- rampa do moře a cesta po dně
P("Rampa", V(247.5, -8.25, 0), V(86, 1, 16), "#8E8468", "Concrete", { Rotation = V(0, 0, -11) })
local varuj = P("Značka", V(200, 5, 11), V(0.5, 4, 8), "#E8A92C", "SmoothPlastic")
P("Sloupek", V(200.4, 1.5, 11), V(0.4, 3, 0.4), "#3A3F47", "Metal")
Sign(varuj, "Konec silnice!\nDál jen pro odvážné", "Left", 0, "#2B2F36", 90)
for i = 0, 7 do
	local k = i / 7
	P("Hvězdice", V(300 + 104 * k, -15.8, -20 - 230 * k), V(3, 0.5, 3), i % 2 == 0 and "#FF8A5C" or "#FFD25E", "Neon", { Shape = "Cylinder", CanCollide = false })
end
for i = 0, 26 do
	local a, r = i * 2.4, 250 + (i * 37) % 230
	local x, z = math.cos(a) * r, math.sin(a) * r
	if math.abs(z) > 30 or x < 0 then
		local h = 3 + (i * 13) % 7
		P("Řasa", V(x, -16 + h / 2, z), V(1, h, 1), "#3C8C5A", "Grass", { CanCollide = false, Rotation = V((i % 5 - 2) * 5, 0, (i % 3 - 1) * 7) })
	end
end
-- tajný ostrov
P("Rampa", V(410, -8.25, -262), V(18, 1, 86), "#C9B684", "Sand", { Rotation = V(11, 0, 0) })
P("Ostrůvek", V(410, -8, -336), V(76, 16.4, 76), "#E3D3A0", "Sand", { Shape = "Cylinder" })
P("Tráva", V(410, 0.4, -340), V(52, 0.8, 52), "#77B85C", "Grass", { Shape = "Cylinder" })
for _, t in ipairs({ { 398, -350 }, { 424, -346 }, { 414, -360 } }) do
	local m = New("Model", { Name = "Palma" })
	for i = 0, 4 do P("Kmen", V(t[1] + i * i * 0.18, 1.8 + i * 2.8, t[2]), V(1.5 - i * 0.12, 3, 1.5 - i * 0.12), "#8A6A42", "Wood", { Shape = "Cylinder", Rotation = V(0, 0, -i * 4) }, m) end
	for i = 0, 6 do P("List", V(0, 0, 0), V(1.8, 0.3, 7), "#3F9A45", "Grass", { CFrame = CFrame.new(t[1] + 3.2, 15, t[2]) * CFrame.Angles(0, i * 0.9, 0) * CFrame.Angles(-0.35, 0, 0) * CFrame.new(0, 0, -3.4) }, m) end
end
local truhla = New("Model", { Name = "Truhla" })
P("Bedna", V(410, 2, -340), V(6, 2.6, 4), "#8A5A2E", "Wood", nil, truhla)
P("Víko", V(410, 3.9, -340), V(6.2, 1.2, 4.2), "#A9703C", "Wood", nil, truhla)
P("Zámek", V(410, 3.2, -337.8), V(1, 1.2, 0.4), "#FFC93C", "Neon", nil, truhla)
New("ClickDetector", { MaxDistance = 14 }, truhla)
Label(truhla, "Poklad skrytého ostrova", 20, V(0, 5, 0), 45)

for _, t in ipairs({ { -196, 110 }, { -190, -40 }, { -100, 120 }, { -40, 116 }, { 40, 118 }, { 120, 122 }, { 196, 100 }, { 190, -100 }, { 100, -118 }, { -10, -120 }, { -100, -120 }, { -196, -120 },
	{ -100, 60 }, { -96, -40 }, { 100, 62 }, { 60, 66 }, { -60, 66 }, { 60, -60 }, { 100, -62 }, { -200, 34 }, { 150, 24 }, { 150, -24 } }) do
	Tree(t[1], t[2], 0.85 + (t[1] * 7 + t[2]) % 5 * 0.08)
end
for _, t in ipairs({ { -112, 76 }, { 112, 76 }, { -112, -76 }, { 112, -76 }, { 12, 76 }, { -12, 40 }, { 12, 40 }, { 44, -34 }, { 44, 36 } }) do Lamp(t[1], t[2]) end

-- ── Budova ──
local D = New("Model", { Name = "Pizzerie" })
local cihla, omitka = "#A84F3A", "#F1E3C8"
local function Zed(x1, z1, x2, z2, y1, y2, color, mat, extra)
	return P("Zeď", V((x1 + x2) / 2, (y1 + y2) / 2, (z1 + z2) / 2), V(math.max(x2 - x1, 1), y2 - y1, math.max(z2 - z1, 1)), color or omitka, mat or "SmoothPlastic", extra, D)
end
P("Podlaha", V(0, 0.3, 15.5), V(84, 0.6, 25), "#D8C6A2", "Wood", nil, D)
P("Podlaha", V(0, 0.3, -12.5), V(84, 0.6, 31), "#EEF1F2", "SmoothPlastic", nil, D)
-- dlaždice v kuchyni a podložky v barvách profesí
for i = 0, 13 do
	for j = 0, 4 do
		if (i + j) % 2 == 0 then P("Dlaždice", V(-39 + i * 6, 0.61, -25 + j * 6), V(6, 0.06, 6), "#C3CED6", "SmoothPlastic", { CanCollide = false, CastShadow = false }, D) end
	end
end
for _, r in ipairs({ { -23, -18.4, 25, 4, "#B4483A" }, { 14.5, -18, 19, 3.4, "#D99A24" }, { -4, -0.6, 56, 3, "#3D72CE" }, { 39.2, -16, 3.4, 16, "#2E9163" } }) do
	P("Podložka", V(r[1], 0.68, r[2]), V(r[3], 0.1, r[4]), r[5], "Plastic", { CanCollide = false, CastShadow = false }, D)
end
P("Strop", V(0, 16.9, 0), V(83, 0.2, 55), "#F1EADD", "SmoothPlastic", { CastShadow = false }, D)
P("Strop", V(-60, 16.9, 0), V(35, 0.2, 55), "#E4ECF2", "SmoothPlastic", { CastShadow = false }, D)
P("Podlaha", V(-60, 0.3, 0), V(36, 0.6, 56), "#B58A5A", "Wood", nil, D)
-- jih: vchod a výlohy
Zed(-42, 27.5, -9, 28.5, 0, 3.4, cihla, "Brick") Zed(9, 27.5, 42, 28.5, 0, 3.4, cihla, "Brick")
Zed(-42, 27.5, -9, 28.5, 11.4, 17) Zed(9, 27.5, 42, 28.5, 11.4, 17) Zed(-9, 27.5, 9, 28.5, 11.4, 17)
for _, x in ipairs({ -41.5, -25.5, -9.5, 9.5, 25.5, 41.5 }) do Zed(x - 0.5, 27.5, x + 0.5, 28.5, 3.4, 11.4) end
for _, x in ipairs({ -33.5, -17.5, 17.5, 33.5 }) do Zed(x - 7.5, 27.8, x + 7.5, 28.2, 3.4, 11.4, "#CFEAF7", "Glass", { Transparency = 0.7, CastShadow = false }) end
-- sever
Zed(-42, -28.5, 42, -27.5, 0, 17)
-- východ: dveře k autům
Zed(41.5, -28, 42.5, -6, 0, 17) Zed(41.5, 6, 42.5, 28, 0, 17) Zed(41.5, -6, 42.5, 6, 10.6, 17)
-- západ: průchody do zázemí
Zed(-42.5, -28, -41.5, -12, 0, 17) Zed(-42.5, -2, -41.5, 13, 0, 17) Zed(-42.5, 23, -41.5, 28, 0, 17)
Zed(-42.5, -12, -41.5, -2, 10.6, 17) Zed(-42.5, 13, -41.5, 23, 10.6, 17)
-- zázemí
Zed(-78, -28.5, -42, -27.5, 0, 17, "#DCE6EE") Zed(-78, 27.5, -42, 28.5, 0, 17, "#DCE6EE") Zed(-78.5, -28, -77.5, 28, 0, 17, "#DCE6EE")
P("Střecha", V(-18, 17.4, 0), V(122, 0.8, 58), "#7E3A2C", "Slate", nil, D)
P("Římsa", V(0, 18.6, 28.4), V(86, 1.6, 1.6), cihla, "Brick", nil, D)
local stit = P("Štít", V(0, 22.4, 27.6), V(52, 7.6, 1), "#C8321F", "SmoothPlastic", nil, D)
Sign(stit, "Pizzerie U Goxe", "Back", 6, "#FFE9B0", 400)
for _, x in ipairs({ -26.4, 26.4 }) do P("Sloupek", V(x, 21.4, 27.6), V(1, 9.6, 1.4), "#FFE9B0", "Neon", nil, D) end
-- kulatá pizza na střeše
local obri = New("Model", { Name = "Obří pizza" }, D)
P("Těsto", V(0, 31, 26.6), V(12, 1, 12), "#D9A25A", "SmoothPlastic", { Shape = "Cylinder", Rotation = V(90, 0, 0) }, obri)
P("Sýr", V(0, 31, 27.2), V(10.4, 0.5, 10.4), "#FFD25E", "SmoothPlastic", { Shape = "Cylinder", Rotation = V(90, 0, 0) }, obri)
for i = 0, 6 do
	local a, r = i * 0.9, i == 0 and 0 or 3.4
	P("Kolečko", V(math.cos(a) * r, 31 + math.sin(a) * r, 27.5), V(1.9, 0.4, 1.9), "#C8321F", "SmoothPlastic", { Shape = "Cylinder", Rotation = V(90, 0, 0) }, obri)
end
for i = -3, 3 do P("Markýza", V(i * 2.6, 11.2, 30.4), V(2.6, 0.4, 4.4), i % 2 == 0 and "#C8321F" or "#F6F0E4", "SmoothPlastic", { Rotation = V(16, 0, 0) }, D) end
for _, t in ipairs({ { -28, 18 }, { 0, 18 }, { 28, 18 }, { -30, -12 }, { -8, -12 }, { 14, -12 }, { 34, -12 }, { -60, -14 }, { -60, 12 } }) do
	local l = P("Lampa", V(t[1], 16.4, t[2]), V(3.4, 0.6, 3.4), "#FFF3D6", "Neon", { Shape = "Cylinder", CastShadow = false }, D)
	New("PointLight", { Range = 34, Brightness = 1.15, Color = C("#FFE9C8") }, l)
end
-- stolky v hale
for _, x in ipairs({ -36, 36 }) do
	P("Stůl", V(x, 3, 20), V(5, 0.4, 5), "#A9703C", "Wood", { Shape = "Cylinder" }, D)
	P("Noha", V(x, 1.7, 20), V(0.7, 2.4, 0.7), "#3A3F47", "Metal", nil, D)
	New("Seat", { Name = "Židle", Size = V(2.6, 0.5, 2.6), Color = C("#C8321F"), CFrame = CFrame.new(x, 1.8, 24) }, D)
	New("Seat", { Name = "Židle", Size = V(2.6, 0.5, 2.6), Color = C("#C8321F"), CFrame = CFrame.new(x, 1.8, 16) * CFrame.Angles(0, math.pi, 0) }, D)
end

-- ── Stanice, se kterými pracuje skript ──
local St = New("Folder", { Name = "Stanice" })
local druhy = { { "Sýrová", "#FFD25E" }, { "Šunková", "#F2938C" }, { "Hříbková", "#C9A27A" }, { "Pálivá", "#D8412F" } }

-- pult a pokladny
P("Pult", V(-6, 2, 3), V(72, 2.8, 2.6), "#8A4B32", "Wood", nil, D)
-- rádio na pultu; kliknutím se vypne nebo zapne
local radio = P("Rádio", V(26.5, 4.1, 3), V(2.6, 1.4, 0.9), "#C0392B", "SmoothPlastic", nil, D)
P("Repráček", V(25.9, 4.05, 3.48), V(0.9, 0.9, 0.12), "#2B2F36", "Metal", { CanCollide = false }, D)
P("Ladění", V(27.2, 4.3, 3.48), V(1, 0.35, 0.1), "#FFE9B0", "Neon", { CanCollide = false }, D)
P("Anténa", V(27.5, 5.6, 3), V(0.1, 1.8, 0.1), "#B9C0C8", "Metal", { CanCollide = false, Rotation = V(0, 0, -18) }, D)
Loop("Hudba", "music_cafe", 0.55, 120, radio)
New("ClickDetector", { MaxDistance = 14 }, radio)
Scr("Vypínač", radio, [[
local hudba = script.Parent.Hudba
script.Parent.ClickDetector.MouseClick:Connect(function()
	workspace:PlaySound("click", script.Parent.Position)
	if hudba.Playing then hudba:Stop() else hudba:Play() end
end)
]])
P("Deska", V(-6, 3.5, 3), V(73, 0.4, 3.4), "#F6F0E4", "SmoothPlastic", nil, D)
P("Lišta", V(-6, 1.1, 4.35), V(72, 0.5, 0.2), "#C8321F", "SmoothPlastic", nil, D)
for i, x in ipairs({ -26, -4, 18 }) do
	local m = New("Model", { Name = "Pokladna" .. i }, St)
	Sign(P("Stojan", V(x, 5.4, 2.6), V(9, 3.6, 0.4), "#2B3240", "SmoothPlastic", nil, m), "Objednávej tady", "Back", 1, "#FFE9B0", 60)
	local dis = P("Displej", V(x, 6.65, 2.35), V(8.4, 0.8, 0.2), "#16241C", "SmoothPlastic", nil, m)
	Sign(dis, "Vyber pizzu", "Front", 0, "#9BE37C", 40)
	-- z pohledu pokladní zleva doprava, dvě řady
	for k, d in ipairs({ druhy[1], druhy[2], { "Malinovka", "#E0355A", "#FFFFFF" }, druhy[3], druhy[4], { "Zaplatit", "#2FA36B", "#FFFFFF" } }) do
		local b = P(d[1], V(x + 2.85 - (k - 1) % 3 * 2.85, k <= 3 and 5.6 or 4.4, 2.3), V(2.65, 1.05, 0.3), d[2], "SmoothPlastic", nil, m)
		Sign(b, d[1], "Front", 0, d[3] or "#2B2F36", 40)
		New("ClickDetector", { MaxDistance = 14 }, b)
	end
	local c = P("Číslo", V(x, 14.6, 3), V(6.4, 1.5, 0.4), "#3D7BE0", "SmoothPlastic", nil, m)
	for _, o in ipairs({ -2.4, 2.4 }) do P("Závěs", V(x + o, 16.1, 3), V(0.16, 1.6, 0.16), "#8E98A5", "Metal", { CastShadow = false }, m) end
	Sign(c, "Pokladna " .. i, "Back", 0, nil, 90)
	Sign(c, "Pokladna " .. i, "Front", 0, nil, 90)
end

-- kuchyně
local function Stul(x, z, sx, sz, color)
	P("Stůl", V(x, 1.9, z), V(sx, 2.6, sz), color or "#AEB7C1", "Metal", nil, D)
	P("Deska", V(x, 3.3, z), V(sx + 0.4, 0.3, sz + 0.4), "#EEF1F4", "SmoothPlastic", nil, D)
end
P("Obklad", V(-19, 6.2, -27.4), V(46, 11.2, 0.3), "#D5E3E8", "SmoothPlastic", { Reflectance = 0.06 }, D)
-- 1. regál s těstem
local testo = New("Model", { Name = "Těsto" }, St)
for _, o in ipairs({ { -2.3, -1.6 }, { 2.3, -1.6 }, { -2.3, 1.6 }, { 2.3, 1.6 } }) do P("Sloupek", V(-38 + o[1], 4.1, -24.6 + o[2]), V(0.3, 7, 0.3), "#8E98A5", "Metal", nil, testo) end
for y = 0, 2 do
	P("Podnos", V(-38, 2 + y * 2, -24.6), V(4.7, 0.2, 3.5), "#C9CED6", "Metal", nil, testo)
	for i = 0, 5 do P("Bochánek", V(-39.5 + (i % 3) * 1.5, 2.55 + y * 2, -25.3 + (i // 3) * 1.5), V(1.25, 0.95, 1.25), "#F2DDB0", "SmoothPlastic", { Shape = "Ball", CastShadow = false }, testo) end
end
New("ClickDetector", { MaxDistance = 14 }, testo)
Label(testo, "Těsto", 18, V(0, 5.4, 0), 40)
-- 2. linka: prkna na straně kuchařů, přísady za nimi
P("Linka", V(-23, 1.9, -12.1), V(24, 2.6, 5.8), "#AEB7C1", "Metal", nil, D)
P("Deska", V(-23, 3.3, -12.1), V(24.6, 0.3, 6.2), "#EEF1F4", "SmoothPlastic", nil, D)
P("Police", V(-23, 3.95, -10.4), V(23, 1, 2.4), "#8E98A5", "Metal", nil, D)
for i = 1, 3 do
	local x = -32 + (i - 1) * 9
	local m = New("Model", { Name = "Prkno" .. i }, St)
	P("Prkno", V(x, 3.6, -13.4), V(5.4, 0.3, 3), "#C08A4E", "Wood", nil, m)
	P("Váleček", V(x + 3.4, 3.7, -13.4), V(0.55, 2.4, 0.55), "#E3BE8A", "Wood", { Shape = "Cylinder", Rotation = V(90, 0, 0) }, m)
	P("Bochánek", V(x, 4.2, -13.4), V(1.5, 1.1, 1.5), "#F2DDB0", "SmoothPlastic", { Shape = "Ball", Transparency = 1 }, m)
	P("Placka", V(x, 3.86, -13.4), V(2.8, 0.24, 2.8), "#F2DDB0", "SmoothPlastic", { Shape = "Cylinder", Transparency = 1 }, m)
	P("Omáčka", V(x, 3.99, -13.4), V(2.4, 0.1, 2.4), "#C8321F", "SmoothPlastic", { Shape = "Cylinder", Transparency = 1, CastShadow = false }, m)
	P("Náplň", V(x, 4.06, -13.4), V(2.2, 0.12, 2.2), "#FFD25E", "SmoothPlastic", { Shape = "Cylinder", Transparency = 1, CastShadow = false }, m)
	New("ClickDetector", { MaxDistance = 14 }, m)
	Label(m["Prkno"], "Volné místo", 16, V(0, 2.2, 0), 34)
end
for i, d in ipairs({ { "Omáčka", "#C8321F" }, druhy[1], druhy[2], druhy[3], druhy[4] }) do
	local x = -31 + (i - 1) * 4
	local m = New("Model", { Name = i == 1 and "Omáčka" or "Miska " .. d[1] }, St)
	P("Mísa", V(x, 4.75, -10.4), V(3, 0.7, 2.2), "#DDE3EA", "Metal", nil, m)
	P("Náplň", V(x, 5.1, -10.4), V(2.6, 0.2, 1.8), d[2], "SmoothPlastic", nil, m)
	if i > 1 then
		for k = 0, 4 do P("Kousek", V(x - 0.9 + k * 0.45, 5.24, -10.4 + (k % 2) * 0.7 - 0.35), V(0.5, 0.2, 0.36), d[2], "Plastic", { Rotation = V(k * 9 - 18, k * 37, 0), CastShadow = false }, m) end
	end
	local s = P("Cedulka", V(x, 3.95, -11.68), V(3.7, 0.86, 0.14), d[2], "SmoothPlastic", nil, m)
	Sign(s, d[1], "Front", 0, i == 1 and "#FFFFFF" or "#2B2F36", 60)
	New("ClickDetector", { MaxDistance = 14 }, m)
end
-- 3. pece: pizza je uvnitř vidět
for i = 1, 4 do
	local x = -22 + (i - 1) * 6
	local m = New("Model", { Name = "Pec" .. i }, St)
	P("Sokl", V(x, 1.65, -25), V(6, 2.1, 5), "#8E3A2B", "Brick", nil, m)
	for _, o in ipairs({ -2.5, 2.5 }) do P("Bok", V(x + o, 4.05, -25), V(1, 2.7, 5), "#8E3A2B", "Brick", nil, m) end
	P("Vršek", V(x, 6.4, -25), V(6, 2, 5), "#8E3A2B", "Brick", nil, m)
	P("Záda", V(x, 4.05, -27.2), V(4, 2.7, 0.4), "#2A1C16", "Slate", nil, m)
	P("Kámen", V(x, 2.8, -24.8), V(4, 0.2, 4.6), "#8D857A", "Slate", nil, m)
	local o = P("Oheň", V(x, 3.4, -26.8), V(3.8, 1, 0.4), "#3A2A22", "SmoothPlastic", { CastShadow = false }, m)
	New("PointLight", { Range = 9, Brightness = 0, Color = C("#FF9A3C") }, o)
	P("Placka", V(x, 3.04, -24.5), V(3, 0.26, 3), "#F2DDB0", "SmoothPlastic", { Shape = "Cylinder", Transparency = 1 }, m)
	P("Náplň", V(x, 3.2, -24.5), V(2.5, 0.14, 2.5), "#FFD25E", "SmoothPlastic", { Shape = "Cylinder", Transparency = 1, CastShadow = false }, m)
	P("Rám", V(x, 5.55, -22.4), V(4.6, 0.4, 0.4), "#3A3F47", "Metal", nil, m)
	for _, q in ipairs({ -2.15, 2.15 }) do P("Rám", V(x + q, 4.05, -22.4), V(0.3, 2.7, 0.4), "#3A3F47", "Metal", nil, m) end
	P("Dvířka", V(x, 4.05, -22.45), V(4, 2.6, 0.14), "#2B2F36", "Glass", { Transparency = 0.85, CastShadow = false }, m)
	P("Madlo", V(x, 2.95, -22.1), V(2.6, 0.2, 0.3), "#C9CED6", "Metal", nil, m)
	P("Pozadí", V(x - 0.4, 6.4, -22.45), V(3.9, 0.6, 0.2), "#23262B", "SmoothPlastic", nil, m)
	P("Ukazatel", V(x - 0.4, 6.4, -22.35), V(3.7, 0.4, 0.2), "#FF7A1F", "Neon", { Transparency = 1, CastShadow = false }, m)
	P("Kontrolka", V(x + 2.2, 6.4, -22.4), V(0.7, 0.7, 0.4), "#5A6068", "SmoothPlastic", { Shape = "Ball" }, m)
	New("ClickDetector", { MaxDistance = 14 }, m)
	New("BillboardGui", { Name = "Stav", Text = "Volná pec", TextSize = 17, Offset = V(0, 1.2, 0.8), MaxDistance = 42 }, m["Vršek"])
end
P("Digestoř", V(-13, 8.7, -25), V(25, 2, 5.6), "#B9C1CA", "Metal", nil, D)
P("Roura", V(-13, 13.2, -25.4), V(3.4, 7.2, 3.4), "#9AA4B0", "Metal", { Shape = "Cylinder" }, D)
local sme = P("Tabule směny", V(-13, 8.7, -22.1), V(23, 1.4, 0.2), "#23262B", "SmoothPlastic", nil, St)
Sign(sme, "Směna", "Back", 0, "#FFC93C", 110)
local kos = New("Model", { Name = "Koš" }, St)
P("Nádoba", V(-5.5, 2.1, -12), V(3, 3, 3), "#5A6068", "Metal", { Shape = "Cylinder" }, kos)
P("Víko", V(-5.5, 3.8, -12), V(3.3, 0.4, 3.3), "#2FA36B", "SmoothPlastic", { Shape = "Cylinder" }, kos)
New("ClickDetector", { MaxDistance = 14 }, kos)
Label(kos, "Koš", 15, V(0, 3, 0), 26)
-- objednávky visí nad linkou a čtou se z obou stran
local tab = P("Tabule kuchyně", V(-23, 12.4, -10.4), V(17, 6, 0.4), "#22382E", "Slate", nil, St)
for _, o in ipairs({ -7, 7 }) do P("Závěs", V(-23 + o, 16.1, -10.4), V(0.2, 1.6, 0.2), "#8E98A5", "Metal", { CastShadow = false }, D) end
Sign(tab, "Objednávky", "Back", 1.1, "#F6F0E4", 110)
Sign(tab, "Objednávky", "Front", 1.1, "#F6F0E4", 110)
local zas = P("Tabule zásob", V(-41.3, 8.6, -17), V(0.4, 6.4, 8.4), "#2B3240", "SmoothPlastic", nil, St)
Sign(zas, "Zásoby", "Right", 1.2, "#FFE9B0", 90)

-- balení
P("Pás", V(18, 2.6, -24), V(28, 0.6, 4), "#30353E", "Metal", nil, D)
P("Podstavec", V(18, 1.4, -24), V(26, 2, 2.6), "#8E98A5", "Metal", nil, D)
for i = 0, 1 do P("Lišta", V(18, 3.1, -26 + i * 4), V(28, 0.5, 0.3), "#E8A92C", "SmoothPlastic", nil, D) end
Stul(14, -12.5, 18, 5)
local kart = New("Model", { Name = "Kartony" }, St)
for i = 0, 5 do P("Karton", V(8.4, 3.65 + i * 0.36, -12.8), V(3.6, 0.34, 3.6), i % 2 == 0 and "#D9B07A" or "#C99C62", "SmoothPlastic", { Rotation = V(0, i * 4, 0) }, kart) end
New("ClickDetector", { MaxDistance = 14 }, kart)
Label(kart, "Krabice", 16, V(0, 2.6, 0), 34)
local kraj = New("Model", { Name = "Krájení" }, St)
P("Prkno", V(16, 3.6, -12.8), V(5, 0.3, 4), "#C08A4E", "Wood", nil, kraj)
P("Kolečko", V(18, 4.5, -12.8), V(1.5, 0.12, 1.5), "#DDE3EA", "Metal", { Shape = "Cylinder", Rotation = V(0, 0, 90) }, kraj)
P("Rukojeť", V(18, 4.9, -11.6), V(0.4, 0.4, 2), "#C8321F", "SmoothPlastic", { Rotation = V(-24, 0, 0) }, kraj)
New("ClickDetector", { MaxDistance = 14 }, kraj)
Label(kraj, "Krájení", 16, V(0, 2.4, 0), 34)
local led = New("Model", { Name = "Lednice" }, St)
P("Skříň", V(26.4, 4.6, -12.4), V(4.4, 8, 4), "#F2F5F8", "SmoothPlastic", nil, led)
P("Sklo", V(26.4, 4.8, -14.5), V(3.6, 6.4, 0.3), "#9AD7F0", "Glass", { Transparency = 0.4 }, led)
for i = 0, 5 do P("Lahev", V(25.3 + (i % 3) * 1.1, 3.4 + (i // 3) * 2.6, -14.75), V(0.7, 1.6, 0.7), "#E0355A", "SmoothPlastic", { Shape = "Cylinder", CastShadow = false }, led) end
local ls = P("Cedulka", V(26.4, 9.2, -14.4), V(4.4, 1.4, 0.4), "#E0355A", "SmoothPlastic", nil, led)
Sign(ls, "Malinovka", "Front", 0, nil, 60)
New("ClickDetector", { MaxDistance = 14 }, led)
local tb = P("Tabule balení", V(18, 11.4, -27.2), V(22, 5.6, 0.4), "#22382E", "Slate", nil, St)
Sign(tb, "Balení", "Back", 1.25, "#F6F0E4", 110)

-- výdej
local reg = New("Model", { Name = "Regál" }, St)
for y = 0, 2 do P("Police", V(35, 1.2 + y * 2.6, -16), V(4, 0.3, 17), "#A9703C", "Wood", nil, reg) end
for _, z in ipairs({ -24.4, -7.6 }) do P("Bok", V(35, 4, z), V(4, 7, 0.3), "#8A5A2E", "Wood", nil, reg) end
for i = 1, 8 do
	local r, s = (i - 1) // 4, (i - 1) % 4
	local b = P("Slot" .. i, V(35, 1.9 + r * 2.6, -22 + s * 4), V(3.4, 0.9, 3.2), "#D9B07A", "SmoothPlastic", { Transparency = 1, CanCollide = false }, reg)
	Sign(b, "", "Left", 0.75, "#8A2A1C", 60)
	Sign(b, "", "Right", 0.75, "#8A2A1C", 60)
end
New("ClickDetector", { MaxDistance = 16 }, reg)
local rs = P("Cedule výdeje", V(35, 10, -16), V(0.5, 2.4, 12), "#2FA36B", "SmoothPlastic", nil, St)
Sign(rs, "Výdej", "Left", 0, nil, 90)
Sign(rs, "Výdej", "Right", 0, nil, 90)
local sm = P("Šipka k autům", V(41.2, 12.6, 0), V(0.4, 2.2, 12), "#2B3240", "SmoothPlastic", nil, D)
Sign(sm, "Auta rozvozu", "Left", 0, "#9BE37C", 90)

-- ── Zázemí: výběr profese, odpočinek, obchod, vedení ──
local tymy = { { "Pokladna", "#3D7BE0" }, { "Kuchyně", "#E0533D" }, { "Balení", "#E8A92C" }, { "Rozvoz", "#2FA36B" }, { "Sklad", "#9A5BD0" }, { "Vedení", "#5B7796" }, { "Přestávka", "#8C96A3" } }
local Teams = game:GetService("Teams")
for i, t in ipairs(tymy) do
	New("Team", { Name = t[1], Color = C(t[2]) }, Teams)
	local x = -74 + (i - 1) * 4.7
	local k = P("Kruh " .. t[1], V(x, 0.75, -22), V(4.2, 0.5, 4.2), t[2], "Neon", { Shape = "Cylinder" }, St)
	New("StringValue", { Name = "Tým", Value = t[1] }, k)
	P("Lem", V(x, 0.65, -22), V(4.6, 0.4, 4.6), "#2B3240", "SmoothPlastic", { Shape = "Cylinder" }, D)
	local s = P("Cedulka", V(x, 6.6, -27.3), V(4.4, 2, 0.3), t[2], "SmoothPlastic", nil, D)
	Sign(s, t[1], "Back", 0, nil, 90)
end
local vyber = P("Nápis", V(-60, 11.4, -27.2), V(32, 3, 0.4), "#2B3240", "SmoothPlastic", nil, D)
Sign(vyber, "Vyber si profesi", "Back", 0, "#FFE9B0", 110)
P("Koberec", V(-62, 0.66, 8), V(20, 0.16, 22), "#7A2F45", "Grass", nil, D)
New("SpawnLocation", { Name = "Start", Size = V(12, 0.2, 10), Color = C("#7A2F45"), Material = "Grass", CFrame = CFrame.new(-62, 0.72, 2) }, D)
for i = 0, 1 do
	local z = 4 + i * 12
	P("Pohovka", V(-75.6, 1.6, z), V(3.6, 1.6, 9), "#46566E", "Plastic", nil, D)
	P("Opěrka", V(-77, 3.4, z), V(1, 3, 9), "#46566E", "Plastic", nil, D)
	for k = 0, 1 do New("Seat", { Name = "Místo", Size = V(3.6, 0.4, 3), Color = C("#5B6D88"), CFrame = CFrame.new(-75.2, 2.5, z - 2 + k * 4) * CFrame.Angles(0, -math.pi / 2, 0) }, D) end
end
P("Stolek", V(-68, 1.7, 10), V(5, 0.4, 8), "#A9703C", "Wood", nil, D)
P("Noha", V(-68, 1.1, 10), V(1, 1, 1), "#3A3F47", "Metal", nil, D)
for i, z in ipairs({ { "Tenisky", "rychlejší chůze", 150, "#3D7BE0" }, { "Termotaška", "uneseš 5 krabic", 250, "#2FA36B" }, { "Silný motor", "rychlejší auto", 400, "#E0533D" } }) do
	local x = -72 + (i - 1) * 10
	local b = P("Zboží" .. i, V(x, 5.4, 27.2), V(8, 5, 0.4), z[4], "SmoothPlastic", nil, St)
	Sign(b, z[1] .. "\n" .. z[2] .. "\n" .. z[3] .. " peněz", "Front", 0, nil, 70)
	New("ClickDetector", { MaxDistance = 16 }, b)
end
local ob = P("Nápis", V(-62, 9.8, 27.2), V(28, 2.4, 0.4), "#2B3240", "SmoothPlastic", nil, D)
Sign(ob, "Obchod", "Front", 0, "#FFE9B0", 90)
Stul(-47, 5.5, 4, 14, "#6B4A2E")
local vs = P("Nápis", V(-43.2, 7.6, 5.5), V(0.4, 1.8, 14), "#5B7796", "SmoothPlastic", nil, D)
Sign(vs, "Vedení", "Left", 0, nil, 90)
local di = P("Dispečink", V(-43.2, 12.6, 5.5), V(0.4, 7.6, 14), "#22382E", "Slate", nil, St)
Sign(di, "Kolik práce čeká", "Left", 1.05, "#F6F0E4", 110)
for i, z in ipairs({ { "Reklama", "víc zákazníků", "#FFC93C" }, { "Prémie", "5 peněz všem", "#7CD67A" }, { "Turbo pece", "pečou dvakrát rychleji", "#FF9A5C" } }) do
	local b = P("Páka" .. i, V(-47, 4, 1 + (i - 1) * 4.5), V(2.6, 1.1, 4), z[3], "SmoothPlastic", nil, St)
	Sign(b, z[1] .. "\n" .. z[2], "Left", 0, "#2B2F36", 40)
	Sign(b, z[1], "Top", 0, "#2B2F36", 40)
	New("ClickDetector", { MaxDistance = 14 }, b)
end

-- ── Sklad ──
local K = New("Model", { Name = "Sklad" })
local function Sk(x1, z1, x2, z2, y1, y2, color, mat, extra)
	return P("Zeď", V((x1 + x2) / 2, (y1 + y2) / 2, (z1 + z2) / 2), V(math.max(x2 - x1, 1), y2 - y1, math.max(z2 - z1, 1)), color or cihla, mat or "Brick", extra, K)
end
P("Podlaha", V(-172, 0.2, 0), V(44, 0.6, 46), "#B9BEC5", "Concrete", nil, K)
Sk(-194.5, -23, -193.5, 23, 0, 16) Sk(-194, -23.5, -150, -22.5, 0, 16) Sk(-194, 22.5, -150, 23.5, 0, 16)
Sk(-150.5, -23, -149.5, -19, 0, 16) Sk(-150.5, 19, -149.5, 23, 0, 16) Sk(-150.5, -19, -149.5, 19, 12, 16)
P("Střecha", V(-172, 16.4, 0), V(47, 0.8, 49), "#5A6068", "Metal", nil, K)
local ks = P("Štít", V(-148.8, 14, 0), V(0.5, 3.4, 26), "#9A5BD0", "SmoothPlastic", nil, K)
Sign(ks, "Sklad", "Right", 0, nil, 260)
for _, z in ipairs({ -12, 12 }) do
	local l = P("Lampa", V(-172, 15.6, z), V(3.4, 0.6, 3.4), "#FFF3D6", "Neon", { Shape = "Cylinder", CastShadow = false }, K)
	New("PointLight", { Range = 36, Brightness = 1.2, Color = C("#FFE9C8") }, l)
end
for i, z in ipairs({ { "Těsto", "#F2DDB0" }, { "Přísady", "#7CC46A" }, { "Kartony", "#C99C62" }, { "Malinovka", "#E0355A" } }) do
	local zz = -15 + (i - 1) * 10
	local k = P("Nášlap " .. z[1], V(-187, 0.75, zz), V(5, 0.5, 5), z[2], "Neon", { Shape = "Cylinder" }, St)
	New("StringValue", { Name = "Zboží", Value = z[1] }, k)
	P("Lem", V(-187, 0.62, zz), V(5.6, 0.4, 5.6), "#2B3240", "SmoothPlastic", { Shape = "Cylinder" }, K)
	local s = P("Stav " .. z[1], V(-193.2, 7.4, zz), V(0.4, 4.4, 7.4), "#2B3240", "SmoothPlastic", nil, St)
	Sign(s, z[1] .. "\n20", "Right", 0, z[2], 120)
	P("Pás", V(-167, 1.2, zz), V(28, 1, 4.6), "#30353E", "Metal", nil, K)
	P("Násypka", V(-179, 8, zz), V(4, 6, 4), "#8E98A5", "Metal", nil, K)
end
P("Zábradlí", V(-183.6, 2.2, 0), V(0.3, 0.3, 40), "#B5542E", "Metal", nil, K)
-- vykládka na dvoře
local vy = P("Vykládka", V(-20, 0.24, -56), V(22, 0.14, 28), "#E8C23C", "SmoothPlastic", nil, St)
P("Vykládka střed", V(-20, 0.3, -56), V(19, 0.1, 25), "#626973", "Concrete", nil, D)
local vz = P("Cedule vykládky", V(-20, 8, -29.2), V(18, 3, 0.4), "#9A5BD0", "SmoothPlastic", nil, D)
Sign(vz, "Vykládka zásob", "Front", 0, nil, 160)

-- ── Domy ──
local Domy = New("Folder", { Name = "Domy" })
local function Dum(n, x, z, r, zed, strecha)
	local m = New("Model", { Name = "Dům " .. n }, Domy)
	local c = CFrame.new(x, 0, z) * CFrame.Angles(0, rad(r), 0)
	local function W(name, p, s, color, mat, e)
		local q = P(name, V(0, 0, 0), s, color, mat, e, m)
		q.CFrame = c * CFrame.new(p)
		return q
	end
	W("Základ", V(0, 0.3, 0), V(28, 0.6, 22), "#B9B4AA", "Concrete")
	W("Zdi", V(0, 6, 0), V(26, 11, 20), zed, "SmoothPlastic")
	-- štíty v barvě zdí, nad nimi dvě šikmé desky střechy s přesahem
	local a, l = math.atan(0.6), 10 / math.cos(math.atan(0.6)) + 1.5
	for _, o in ipairs({ 1, -1 }) do
		local q = c * CFrame.Angles(0, o == 1 and math.pi or 0, 0)
		W("Štít", V(0, 0, 0), V(26, 6, 10), zed, "SmoothPlastic", { Shape = "Wedge" }).CFrame = q * CFrame.new(0, 14.5, -5)
		local s = q * CFrame.new(0, 17.5, 0) * CFrame.Angles(-a, 0, 0)
		W("Střecha", V(0, 0, 0), V(29, 0.7, l), strecha, "Slate").CFrame = s * CFrame.new(0, 0.35, -l / 2)
		for _, x in ipairs({ -14.6, 14.6 }) do W("Lem", V(0, 0, 0), V(0.4, 1.1, l), "#F6F0E4", "SmoothPlastic").CFrame = s * CFrame.new(x, 0.3, -l / 2) end
		W("Okap", V(0, 0, 0), V(29.6, 0.6, 0.6), "#F6F0E4", "SmoothPlastic").CFrame = s * CFrame.new(0, 0.1, -l - 0.1)
	end
	W("Hřeben", V(0, 18.15, 0), V(29.6, 0.6, 1.3), strecha, "Slate")
	W("Půda", V(13, 14.4, 0), V(0.3, 2.4, 2.4), "#9AD7F0", "Glass", { Reflectance = 0.2 })
	W("Půda", V(-13, 14.4, 0), V(0.3, 2.4, 2.4), "#9AD7F0", "Glass", { Reflectance = 0.2 })
	W("Komín", V(8, 17.2, -4), V(2.4, 6, 2.4), cihla, "Brick")
	W("Komín", V(8, 20.3, -4), V(2.9, 0.5, 2.9), "#8D857A", "Concrete")
	W("Dveře", V(0, 4.1, 10.1), V(4.4, 7, 0.4), "#6B4429", "Wood")
	W("Klika", V(1.6, 4, 10.4), V(0.4, 0.4, 0.4), "#FFC93C", "Metal", { Shape = "Ball" })
	for _, wx in ipairs({ -8, 8 }) do
		W("Rám", V(wx, 6.4, 10.1), V(5.6, 4.6, 0.3), "#F6F0E4", "SmoothPlastic")
		W("Okno", V(wx, 6.4, 10.25), V(4.8, 3.8, 0.3), "#9AD7F0", "Glass", { Reflectance = 0.2 })
	end
	local cislo = W("Číslo", V(0, 8.75, 10.4), V(3.4, 1.9, 0.4), "#2B3240", "SmoothPlastic")
	Sign(cislo, tostring(n), "Back", 0, "#FFE9B0", 260)
	W("Schod", V(0, 0.5, 12.6), V(7, 0.5, 4), "#C9C2B4", "Concrete")
	local mat = W("Rohožka", V(0, 0.86, 13), V(5.4, 0.24, 3), "#E8A92C", "Neon")
	New("IntValue", { Name = "Dům", Value = n }, mat)
	P("Cestička", (c * CFrame.new(0, 0.05, 19)).Position, r % 180 == 0 and V(5, 0.24, 11) or V(11, 0.24, 5), "#D9CDB8", "Concrete", nil, m)
end
Dum(1, 166, -56, -90, "#E8D2A6", "#7E3A2C") Dum(2, 166, 56, -90, "#BFD8E6", "#46566E")
Dum(3, 82, 130, 180, "#F0C9B0", "#5C4A3A") Dum(4, 0, 130, 180, "#CFE3BE", "#7E3A2C") Dum(5, -82, 130, 180, "#E6CBE0", "#46566E")
Dum(6, -166, 62, 90, "#F3E2A9", "#5C4A3A") Dum(7, -166, -62, 90, "#D5D9E8", "#7E3A2C") Dum(8, 46, -130, 0, "#E9BFB2", "#46566E")

-- ── Auta ──
local Auta = New("Folder", { Name = "Auta" })
local function Auto(name, x, z, r, barva, napis)
	local m = New("Model", { Name = name }, Auta)
	local c = CFrame.new(x, 0.2, z) * CFrame.Angles(0, rad(r), 0)
	local function W(n, p, s, color, mat, e, otoc, class)
		local q = P(n, V(0, 0, 0), s, color, mat, e, m)
		q.CFrame = c * CFrame.new(p) * (otoc or CFrame.new())
		return q
	end
	local function Sedadlo(class, n, p)
		local s = New(class, { Name = n, Size = V(2.6, 0.6, 2.8), Color = C("#2B2F36") }, m)
		s.CFrame = c * CFrame.new(p)
		return s
	end
	return m, W, Sedadlo
end
local function Kola(W, zs, x, d)
	for _, sx in ipairs({ -x, x }) do
		for _, z in ipairs(zs) do
			W("Kolo", V(sx, d / 2, z), V(d, 1, d), "#23262B", "Plastic", { Shape = "Cylinder" }, CFrame.Angles(0, 0, math.pi / 2))
			W("Disk", V(sx + (sx > 0 and 0.5 or -0.5), d / 2, z), V(d * 0.55, 0.12, d * 0.55), "#C9CED6", "Metal", { Shape = "Cylinder", CanCollide = false }, CFrame.Angles(0, 0, math.pi / 2))
		end
	end
end
for i, b in ipairs({ "#C8321F", "#2FA36B", "#3D7BE0", "#E8A92C" }) do
	local m, W, Sedadlo = Auto("Auto" .. i, 74, -21 + (i - 1) * 14, -90, b)
	W("Podvozek", V(0, 1.9, 0), V(7, 1.4, 15), b, "SmoothPlastic")
	W("Kapota", V(0, 3.2, -5.2), V(7, 1.2, 4.6), b, "SmoothPlastic")
	W("Kufr", V(0, 3.4, 5.5), V(7, 1.6, 4), b, "SmoothPlastic")
	for _, x in ipairs({ -3.25, 3.25 }) do W("Dveře", V(x, 3.2, 0.3), V(0.5, 1.2, 6.4), b, "SmoothPlastic") end
	W("Nárazník", V(0, 1.7, -7.7), V(7.2, 0.8, 0.5), "#3A3F47", "Metal") W("Nárazník", V(0, 1.7, 7.7), V(7.2, 0.8, 0.5), "#3A3F47", "Metal")
	for _, x in ipairs({ -2.5, 2.5 }) do
		W("Světlo", V(x, 3.1, -7.55), V(1.3, 0.8, 0.2), "#FFF3D6", "Neon", { CanCollide = false })
		W("Brzda", V(x, 3.1, 7.55), V(1.3, 0.7, 0.2), "#FF4B3A", "Neon", { CanCollide = false })
	end
	W("Sklo", V(0, 4.6, -2.8), V(6.4, 1.9, 0.25), "#BFE3F5", "Glass", { Transparency = 0.6, CanCollide = false }, CFrame.Angles(0.35, 0, 0))
	W("Volant", V(-1.6, 4.1, -1.5), V(1.6, 0.25, 1.6), "#23262B", "Plastic", { Shape = "Cylinder", CanCollide = false }, CFrame.Angles(1.1, 0, 0))
	local box = W("Box", V(0, 5.5, 5.5), V(4.6, 2.6, 3.6), "#F6F0E4", "SmoothPlastic")
	Sign(box, "Pizza", "Left", 0, "#C8321F", 90) Sign(box, "Pizza", "Right", 0, "#C8321F", 90) Sign(box, "Pizza", "Back", 0, "#C8321F", 90)
	Kola(W, { -4.8, 4.8 }, 3.4, 2.8)
	local s = Sedadlo("VehicleSeat", "Řidič", V(-1.6, 2.9, 1))
	s.MaxSpeed = 62
	s.Torque = 34
	Sedadlo("Seat", "Spolujezdec", V(1.6, 2.9, 1))
	New("ClickDetector", { MaxDistance = 16 }, m)
	P("Stání", V(74, 0.2, -21 + (i - 1) * 14), V(20, 0.06, 0.6), "#F2F2EE", "SmoothPlastic", { CanCollide = false, CFrame = CFrame.new(74, 0.2, -28 + (i - 1) * 14) })
end
do
	local m, W, Sedadlo = Auto("Valník", -143, 0, 0)
	local b = "#9A5BD0"
	W("Podvozek", V(0, 2, 0), V(8, 1.4, 22), "#3A3F47", "Metal")
	W("Kabina", V(0, 3.6, -8.6), V(8, 1.8, 4.6), b, "SmoothPlastic")
	for _, x in ipairs({ -3.75, 3.75 }) do W("Dveře", V(x, 3.4, -4.2), V(0.5, 1.4, 4.4), b, "SmoothPlastic") end
	W("Zadní stěna", V(0, 5, -1.7), V(8, 4.6, 0.5), b, "SmoothPlastic")
	W("Sklo", V(0, 5.5, -6.3), V(7.4, 2.1, 0.25), "#BFE3F5", "Glass", { Transparency = 0.6, CanCollide = false }, CFrame.Angles(0.25, 0, 0))
	W("Volant", V(-1.8, 4.6, -5.4), V(1.7, 0.25, 1.7), "#23262B", "Plastic", { Shape = "Cylinder", CanCollide = false }, CFrame.Angles(1.1, 0, 0))
	for _, x in ipairs({ -2.9, 2.9 }) do
		W("Světlo", V(x, 3.2, -10.95), V(1.3, 0.9, 0.2), "#FFF3D6", "Neon", { CanCollide = false })
		W("Brzda", V(x, 2.2, 11.05), V(1.3, 0.7, 0.2), "#FF4B3A", "Neon", { CanCollide = false })
	end
	W("Korba", V(0, 2.9, 4.8), V(8, 0.4, 12.4), "#A9703C", "Wood")
	for _, x in ipairs({ -3.8, 3.8 }) do W("Bočnice", V(x, 3.8, 4.8), V(0.4, 1.4, 12.4), "#8A5A2E", "Wood") end
	W("Čelo", V(0, 3.8, 10.8), V(8, 1.4, 0.4), "#8A5A2E", "Wood")
	for i = 0, 7 do W("Náklad" .. (i + 1), V(i % 2 == 0 and -1.8 or 1.8, 4.5, 0.4 + (i // 2) * 2.9), V(2.7, 2.7, 2.7), "#C99C62", "Wood", { Transparency = 1, CanCollide = false }) end
	Kola(W, { -7.6, 4, 7.6 }, 3.9, 3)
	local s = Sedadlo("VehicleSeat", "Řidič", V(-1.8, 3.1, -3.4))
	s.MaxSpeed = 50
	s.Torque = 24
	s.TurnSpeed = 1.4
	Sedadlo("Seat", "Spolujezdec", V(1.8, 3.1, -3.4))
	New("ClickDetector", { MaxDistance = 16 }, m)
	Label(m.Kabina, "Valník 0/8", 17, V(0, 5, 0), 70)
end
local privolej = P("Zavolat auta", V(47, 3.6, 12), V(0.6, 3, 7), "#2B3240", "SmoothPlastic", nil, St)
P("Sloupek", V(47, 1.2, 12), V(0.5, 2.2, 0.5), "#3A3F47", "Metal", nil, D)
Sign(privolej, "Vrátit prázdná auta", "Right", 0, "#FFE9B0", 60)
New("ClickDetector", { MaxDistance = 14 }, privolej)

-- ── Předloha lidí a robotů ──
local function Postava(name, avatar)
	local z = New("Model", { Name = name }, Store)
	New("Humanoid", { WalkSpeed = 11 }, z)
	local r = New("Part", { Name = "HumanoidRootPart", Size = V(2, 5, 1), Transparency = 1, Anchored = true, CanCollide = false }, z)
	New("StringValue", { Name = "Avatar", Value = avatar }, z)
	New("BillboardGui", { Name = "Řeč", Text = "", TextSize = 17, Offset = V(0, 3.9, 0), MaxDistance = 48 }, r)
	return z
end
Postava("Zákazník", "")
Postava("Robot", '{"head":[0.72,0.78,0.84],"torso":[0.55,0.6,0.68],"arms":[0.72,0.78,0.84],"legs":[0.36,0.4,0.47],"face":0,"shirt":1,"shirt_color":[1.0,0.55,0.15],"items":[5]}')

-- ── Věci do ruky ──
local Ruce = New("Folder", { Name = "Do ruky" }, Store)
local function Vec(name, tip)
	local t = New("Tool", { Name = name, ToolTip = tip, Cooldown = 0.3 }, Ruce)
	P("Handle", V(0, 0, 0), V(0.4, 0.4, 0.4), "#EEF1F4", "SmoothPlastic", { Transparency = 1 }, t)
	return t
end
local t = Vec("Těsto", "Polož ho na volné prkno")
P("Bochánek", V(0, 0.5, -1), V(1.7, 1.2, 1.7), "#F2DDB0", "SmoothPlastic", { Shape = "Ball" }, t)
t = Vec("Syrová pizza", "Dej ji do volné pece")
P("Placka", V(0, 0.3, -1.2), V(2.8, 0.3, 2.8), "#F2DDB0", "SmoothPlastic", { Shape = "Cylinder" }, t)
P("Náplň", V(0, 0.5, -1.2), V(2.3, 0.16, 2.3), "#FFD25E", "SmoothPlastic", { Shape = "Cylinder" }, t)
t = Vec("Prázdná krabice", "Vezmi pizzu z pásu")
P("Karton", V(0, 0.3, -1.4), V(3, 0.4, 3), "#C99C62", "SmoothPlastic", nil, t)
t = Vec("Otevřená krabice", "Nakrájej pizzu na prkně")
P("Karton", V(0, 0.2, -1.4), V(3, 0.3, 3), "#C99C62", "SmoothPlastic", nil, t)
P("Víko", V(0, 1.6, -2.9), V(3, 2.8, 0.2), "#D9B07A", "SmoothPlastic", { Rotation = V(-14, 0, 0) }, t)
P("Placka", V(0, 0.45, -1.4), V(2.7, 0.2, 2.7), "#D9A25A", "SmoothPlastic", { Shape = "Cylinder" }, t)
P("Náplň", V(0, 0.58, -1.4), V(2.3, 0.1, 2.3), "#FFD25E", "SmoothPlastic", { Shape = "Cylinder" }, t)
t = Vec("Zabalená pizza", "Odlož ji do regálu")
P("Karton", V(0, 0.3, -1.4), V(3, 0.6, 3), "#D9B07A", "SmoothPlastic", nil, t)
P("Pruh", V(0, 0.62, -1.4), V(1, 0.06, 3.02), "#C8321F", "SmoothPlastic", nil, t)
t = Vec("Pizzy k rozvozu", "Doruč je na rohožku")
for i = 1, 5 do P("K" .. i, V(0, 0.3 + (i - 1) * 0.66, -1.4), V(3, 0.6, 3), i % 2 == 0 and "#E3BE8A" or "#D9B07A", "SmoothPlastic", nil, t) end

local pz = New("Model", { Name = "Pizza" }, Store)
P("Těsto", V(0, 0, 0), V(3.2, 0.34, 3.2), "#D9A25A", "SmoothPlastic", { Shape = "Cylinder" }, pz)
P("Náplň", V(0, 0.2, 0), V(2.7, 0.2, 2.7), "#FFD25E", "SmoothPlastic", { Shape = "Cylinder" }, pz)
New("ClickDetector", { MaxDistance = 14 }, pz)
local bd = P("Zásilka", V(0, 0, 0), V(2.8, 2.8, 2.8), "#C99C62", "Wood", nil, Store)
Sign(bd, "", "Right", 0, "#3A2B1C", 60) Sign(bd, "", "Top", 0, "#3A2B1C", 60)

Scr("Provoz", SSS, [==[
local Players, Teams, Store = game:GetService("Players"), game:GetService("Teams"), game:GetService("ServerStorage")
local St, V = workspace.Stanice, Vector3.new
local hex = Color3.fromHex
local druhy = { "Sýrová", "Šunková", "Hříbková", "Pálivá" }
local barvy = { hex("#FFD25E"), hex("#F2938C"), hex("#C9A27A"), hex("#D8412F") }
local lide = Instance.new("Folder")
lide.Name = "Lidé"
lide.Parent = workspace

local zasoby = { ["Těsto"] = 20, ["Přísady"] = 20, ["Kartony"] = 20, ["Malinovka"] = 20 }
local poradi = { "Těsto", "Přísady", "Kartony", "Malinovka" }
local pokladnyX = { -26, -4, 18 }
local cekaji = {}   -- objednávky pro kuchyni
local pas = {}      -- pizzy na pásu: { obj, m }
local regal = {}    -- přihrádka → objednávka
local otevrene = 0  -- přijaté a nedoručené objednávky
local ruce = {}     -- hráč → { typ, obj, tool }
local naposled = {} -- hráč → čas poslední práce
local hraci = {}    -- hráč → { videl, delal, doruceno, … }
local moje = {}     -- kuchař → prkno, na kterém pracuje
local reklama, turbo = 0, 0
local smena = { cislo = 1, hotovo = 0, cil = 5 }
local prejdi
local zlata = hex("#FFD25E")

-- ── Hráči a peníze ──
local function penize(p) return p.leaderstats["Peníze"] end
local function tym(p) return p.Team and p.Team.Name or "" end
local function vTymu(jmeno)
	local r = {}
	for _, p in ipairs(Players:GetPlayers()) do if tym(p) == jmeno then table.insert(r, p) end end
	return r
end
-- Profese je krytá, když v ní někdo v poslední minutě něco udělal. Jinak zaskakuje robot.
local function kryto(jmeno)
	for _, p in ipairs(vTymu(jmeno)) do if time() - (naposled[p] or 0) < 60 then return true end end
	return false
end
-- Za odvedenou práci roste úroveň profese a s ní i výplata.
local prahy = { 8, 25, 60, 120 }
local function uroven(p, profese)
	local z, u = p:GetData("prace " .. profese) or 0, 1
	for _, n in ipairs(prahy) do if z >= n then u = u + 1 end end
	return u
end
local function plat(p, kolik, profese)
	if not p.Parent then return end
	local h, u = hraci[p], 1
	if profese then
		u = uroven(p, profese)
		kolik = kolik + u - 1
	end
	local v = penize(p)
	v.Value = v.Value + kolik
	p:SetData("penize", v.Value)
	p:Popup("+" .. kolik)
	if not h or not profese then return end
	naposled[p] = time()
	p:SetData("prace " .. profese, (p:GetData("prace " .. profese) or 0) + 1)
	local n = uroven(p, profese)
	if n > u then
		p:Notify("Nová úroveň " .. n .. " v profesi " .. profese .. "! Za každou práci dostaneš o peníz víc.")
		if p.Character then workspace:PlaySound("win", p.Character.HumanoidRootPart.Position) end
	end
	if tym(p) == profese then p.leaderstats["Úroveň"].Value = n end
	if not h.delal.prvni then
		h.delal.prvni = true
		p:AwardBadge("vyplata", "První výplata", 10)
	end
	h.delal[profese] = true
	if h.delal["Pokladna"] and h.delal["Kuchyně"] and h.delal["Balení"] and h.delal["Rozvoz"] and h.delal["Sklad"] and not h.mistr then
		h.mistr = true
		p:AwardBadge("profese", "Mistr všech profesí", 60)
	end
end
local function ukaz(p, pos, text)
	local h = hraci[p]
	if not h then return end
	local k = pos and (tostring(pos) .. text) or ""
	if h.znacka == k then return end
	h.znacka = k
	p:PointAt(pos, text)
end
local function smi(p, profese)
	if tym(p) == profese then
		naposled[p] = time()
		return true
	end
	-- Kdo sáhne na cizí práci, může se k ní rovnou přidat.
	local h = hraci[p]
	if h and not (h.ptal == profese and time() - h.ptalOd < 5) then
		h.ptal, h.ptalOd = profese, time()
		p:ShowPanel("zmena " .. profese, profese, "Tohle dělá jiná profese.\nChceš se k ní přidat?", "Přidat se")
	end
	return false
end

-- ── Tabule ──
local function pis(gui, text) if gui.Text ~= text then gui.Text = text end end
local function tabule()
	local n, t = { 0, 0, 0, 0 }, "Objednávky"
	for _, o in ipairs(cekaji) do n[o.druh] = n[o.druh] + 1 end
	for i, k in ipairs(n) do if k > 0 then t = t .. "\n" .. druhy[i] .. " × " .. k end end
	t = #cekaji > 0 and t or t .. "\nZatím klid"
	for _, g in ipairs(St["Tabule kuchyně"]:GetChildren()) do pis(g, t) end
	local v = 0
	for i = 1, 8 do if regal[i] then v = v + 1 end end
	pis(St["Tabule balení"].SurfaceGui, "Balení\nNa pásu: " .. #pas .. "\nNa výdeji: " .. v)
	local z = "Zásoby"
	for _, k in ipairs(poradi) do
		z = z .. "\n" .. k .. ": " .. zasoby[k]
		pis(St["Stav " .. k].SurfaceGui, k .. "\n" .. zasoby[k])
	end
	pis(St["Tabule zásob"].SurfaceGui, z)
	pis(St["Tabule směny"].SurfaceGui, "Směna " .. smena.cislo .. ": doručeno " .. smena.hotovo .. " z " .. smena.cil)
end
local function spotrebuj(k, p)
	if zasoby[k] <= 0 then
		if p then p:Notify("Došly zásoby: " .. k .. ". Sklad musí dovézt další.") end
		return false
	end
	zasoby[k] = zasoby[k] - 1
	return true
end

-- ── Regál a pás ──
local function regalUkaz(i)
	local s, o = St["Regál"]["Slot" .. i], regal[i]
	s.Transparency = o and 0 or 1
	for _, g in ipairs(s:GetChildren()) do g.Text = o and "Dům " .. o.dum or "" end
end
local function doRegalu(o)
	for i = 1, 8 do
		if not regal[i] then
			regal[i] = o
			regalUkaz(i)
			return true
		end
	end
	return false
end
local function zRegalu()
	local nej
	for i = 1, 8 do if regal[i] and (not nej or regal[i].od < regal[nej].od) then nej = i end end
	if not nej then return end
	local o = regal[nej]
	regal[nej] = nil
	regalUkaz(nej)
	return o
end
local function srovnej()
	for i, x in ipairs(pas) do
		local c = CFrame.new(29.5 - (i - 1) * 3.6, 3.1, -24)
		if x.i ~= i then
			x.i = i
			x.m["Těsto"]:TweenTo(c, 1.6)
			x.m["Náplň"]:TweenTo(c * CFrame.new(0, 0.2, 0), 1.6)
		end
	end
end
local zPasu
local function naPas(o)
	local m = Store.Pizza:Clone()
	m["Náplň"].Color = barvy[o.druh]
	m["Těsto"].CFrame = CFrame.new(5, 3.1, -24)
	m["Náplň"].CFrame = CFrame.new(5, 3.3, -24)
	m.Parent = St
	local x = { obj = o, m = m }
	m.ClickDetector.MouseClick:Connect(function(p) zPasu(p, x) end)
	table.insert(pas, x)
	srovnej()
	tabule()
end
local function sPasu(x)
	local i = table.find(pas, x)
	if not i then return false end
	table.remove(pas, i)
	x.m:Destroy()
	srovnej()
	return true
end

-- ── Co kdo nese ──
local function dej(p, typ, obj)
	local t = Store["Do ruky"][typ]:Clone()
	if t:FindFirstChild("Náplň") then t["Náplň"].Color = barvy[obj.druh] end
	ruce[p] = { typ = typ, obj = obj, tool = t }
	t.Parent = p.Character
end
local function poloz(p)
	local r = ruce[p]
	ruce[p] = nil
	if r and r.tool.Parent then r.tool:Destroy() end
	return r and r.obj
end
local function stoh(p)
	local r = ruce[p]
	for i = 1, 5 do r.tool["K" .. i].Transparency = i <= #r.obj and 0 or 1 end
end
-- Odloží věci tam, kam patří, aby se žádná objednávka neztratila.
local function pust(p)
	local r = ruce[p]
	if not r then return end
	local o = poloz(p)
	if r.typ == "Syrová pizza" then table.insert(cekaji, 1, o)
	elseif r.typ == "Zabalená pizza" or r.typ == "Otevřená krabice" then naPas(o)
	elseif r.typ == "Pizzy k rozvozu" then for _, x in ipairs(o) do doRegalu(x) end end
	tabule()
end
local function maVruce(p, typ) return ruce[p] and ruce[p].typ == typ end
local function volneRuce(p)
	if not ruce[p] then return true end
	p:Notify("Nejdřív odlož, co neseš. Pomůže i koš.")
	return false
end
St["Koš"].ClickDetector.MouseClick:Connect(function(p)
	if not ruce[p] then return end
	pust(p)
	workspace:PlaySound("pop", St["Koš"]["Víko"].Position, 0.8)
end)

-- ── Chůze zákazníků a robotů ──
local chodci = {}
spawn(function()
	local rs = game:GetService("RunService")
	while true do
		local dt = math.min(rs.Heartbeat:Wait(), 0.1)
		for m, ch in pairs(chodci) do
			local r = m.HumanoidRootPart
			local a, b = r.Position, ch.cesta[1]
			local d = V(b.X - a.X, 0, b.Z - a.Z)
			local krok = ch.v * dt
			if d.Magnitude <= krok then
				table.remove(ch.cesta, 1)
				if #ch.cesta == 0 then
					chodci[m] = nil
					if ch.kam then r.CFrame = CFrame.new(V(b.X, a.Y, b.Z), V(b.X, a.Y, b.Z) + ch.kam) end
				end
			else
				local n = a + d.Unit * krok
				local uvnitr = math.abs(n.Z) < 28 and n.X > -78 and n.X < 42
				local y = a.Y + ((uvnitr and 3.2 or 2.75) - a.Y) * math.min(1, dt * 10)
				n = V(n.X, y, n.Z)
				r.CFrame = CFrame.new(n, n + d)
			end
		end
	end
end)
local function jdi(m, cesta, kam, v) chodci[m] = { cesta = cesta, kam = kam, v = v or 11 } end
local function dojdi(m, pos, kam)
	jdi(m, { pos }, kam)
	while chodci[m] do wait(0.1) end
end
local function rekni(m, text) pis(m.HumanoidRootPart["Řeč"], text) end
local function pohyb(m, emote, jakDlouho)
	m.Humanoid.Emote = emote
	spawn(function()
		wait(jakDlouho)
		if m.Parent and m.Humanoid.Emote == emote then m.Humanoid.Emote = "" end
	end)
end

-- ── Zákazníci a pokladny ──
local fronty = { {}, {}, {} }
local odstiny = { "[1.0,0.83,0.67]", "[0.87,0.67,0.49]", "[0.63,0.44,0.3]", "[0.42,0.29,0.2]", "[0.98,0.88,0.76]" }
local function nahoda(t) return t[math.random(1, #t)] end
local function vzhled()
	local k, barva = nahoda(odstiny), function() return string.format("[%.2f,%.2f,%.2f]", math.random() * 0.75 + 0.12, math.random() * 0.75 + 0.12, math.random() * 0.75 + 0.12) end
	return string.format('{"head":%s,"torso":%s,"arms":%s,"legs":%s,"face":%d,"shirt":%d,"shirt_color":%s,"items":[%s]}',
		k, barva(), k, barva(), math.random(0, 5), math.random(0, 4), barva(), nahoda({ "", "", "1", "10", "11", "13", "1,13" }))
end
local dumy = {}
for _, d in ipairs(workspace.Domy:GetChildren()) do dumy[d["Rohožka"]["Dům"].Value] = d["Rohožka"] end
local function prijde()
	local nej = 1
	for i = 2, 3 do if #fronty[i] < #fronty[nej] then nej = i end end
	if #fronty[nej] >= 3 then return end
	local m = Store["Zákazník"]:Clone()
	m.Avatar.Value = vzhled()
	local strana = math.random() < 0.5 and -1 or 1
	m.HumanoidRootPart.CFrame = CFrame.new(strana * 105, 2.75, 78)
	m.Parent = lide
	local z = { m = m, druh = math.random(1, 4), piti = math.random() < 0.4, dum = math.random(1, #dumy), strana = strana }
	table.insert(fronty[nej], z)
	local i = #fronty[nej]
	z.misto = i
	jdi(m, { V(strana * 14, 0, 72), V(strana * 3, 0, 40), V(strana * 3, 0, 26), V(pokladnyX[nej], 0, 3.2 + i * 4.2) }, V(0, 0, -1), 12)
end
local function fronta(i)
	for k, z in ipairs(fronty[i]) do
		if z.misto ~= k then
			z.misto = k
			local cil = V(pokladnyX[i], 0, 3.2 + k * 4.2)
			local ch = chodci[z.m]
			if ch then ch.cesta[#ch.cesta] = cil else jdi(z.m, { cil }, V(0, 0, -1)) end
		end
	end
	local z = fronty[i][1]
	if z and not chodci[z.m] and not z.mluvi then
		z.mluvi = time()
		pohyb(z.m, "wave", 2.6)
		rekni(z.m, z.piti and druhy[z.druh] .. " + malinovka" or druhy[z.druh])
	end
end
local function prijmi(i)
	local z = table.remove(fronty[i], 1)
	table.insert(cekaji, { druh = z.druh, piti = z.piti, dum = z.dum, od = time(), vzhled = z.m.Avatar.Value })
	otevrene = otevrene + 1
	rekni(z.m, "Děkuju! Čekám doma.")
	local x = pokladnyX[i]
	jdi(z.m, { V(x + 3.4, 0, 10), V(x + 3.4, 0, 24), V(z.strana * 5, 0, 26), V(z.strana * 5, 0, 40), V(z.strana * 14, 0, 72), V(z.strana * 105, 0, 78) }, nil, 13)
	spawn(function()
		wait(4)
		rekni(z.m, "")
		while chodci[z.m] do wait(0.5) end
		z.m:Destroy()
	end)
	workspace:PlaySound("bell", V(x, 5, 3))
	tabule()
end
for i = 1, 3 do
	local kasa, vybrano, piti = St["Pokladna" .. i], nil, false
	local function displej()
		local t = vybrano and druhy[vybrano] or "Vyber pizzu"
		if piti then t = vybrano and t .. " + malinovka" or "Malinovka" end
		pis(kasa.Displej.SurfaceGui, t)
	end
	local function tlacitko(jmeno, f)
		kasa[jmeno].ClickDetector.MouseClick:Connect(function(p)
			if not smi(p, "Pokladna") then return end
			workspace:PlaySound("click", kasa.Displej.Position)
			f(p)
			displej()
		end)
	end
	for k, d in ipairs(druhy) do tlacitko(d, function() vybrano = k end) end
	tlacitko("Malinovka", function() piti = not piti end)
	tlacitko("Zaplatit", function(p)
		local z = fronty[i][1]
		if not z or not z.mluvi then
			p:Notify("U téhle pokladny teď nikdo nečeká.")
		elseif not vybrano then
			p:Notify("Nejdřív vyber pizzu.")
		elseif vybrano ~= z.druh or piti ~= z.piti then
			rekni(z.m, "To není ono!\n" .. druhy[z.druh] .. (z.piti and " + malinovka" or ""))
			pohyb(z.m, "shrug", 1.8)
			workspace:PlaySound("hit", V(pokladnyX[i], 5, 3), 0.7)
		else
			local rychle = time() - z.mluvi < 10
			prijmi(i)
			if rychle then p:Popup("Spropitné!", zlata) end
			plat(p, rychle and 12 or 8, "Pokladna")
		end
		vybrano, piti = nil, false
	end)
end

-- ── Kuchyně ──
St["Těsto"].ClickDetector.MouseClick:Connect(function(p)
	if not smi(p, "Kuchyně") or not volneRuce(p) or not spotrebuj("Těsto", p) then return end
	dej(p, "Těsto")
	workspace:PlaySound("click", St["Těsto"].Podnos.Position)
	tabule()
end)
local function vyber(druh)
	for i, o in ipairs(cekaji) do
		if o.druh == druh then return table.remove(cekaji, i) end
	end
end
local prkna = {}
local napisy = { ["volné"] = "Volné místo", ["těsto"] = "Vyválej těsto", ["vyválené"] = "Přidej omáčku", ["omáčka"] = "Přidej přísady", ["hotová"] = "Vezmi pizzu" }
local function placka(i, sirka, vyska)
	local d = prkna[i].m["Placka"]
	local dole = d.Position.Y - d.Size.Y / 2
	d.Size = V(sirka, vyska, sirka)
	d.Position = V(d.Position.X, dole + vyska / 2, d.Position.Z)
end
local function prkno(i, stav, o)
	local x = prkna[i]
	x.stav, x.obj, x.od, x.hity = stav, o, time(), 0
	local m, vyvaleno = x.m, stav ~= "volné" and stav ~= "těsto"
	if vyvaleno then placka(i, 2.8, 0.24) end
	m["Bochánek"].Transparency = stav == "těsto" and 0 or 1
	m["Placka"].Transparency = vyvaleno and 0 or 1
	m["Omáčka"].Transparency = (stav == "omáčka" or stav == "hotová") and 0 or 1
	m["Náplň"].Transparency = stav == "hotová" and 0 or 1
	if o then m["Náplň"].Color = barvy[o.druh] end
	pis(m.Prkno.BillboardGui, napisy[stav])
end
-- Každý kliknutím těsto kousek rozválí, na třetí je z něj placka.
local function valej(i)
	local x = prkna[i]
	x.hity, x.od = x.hity + 1, time()
	workspace:PlaySound("pop", x.m.Prkno.Position, 0.7 + x.hity * 0.15)
	if x.hity >= 3 then prkno(i, "vyválené") return end
	x.m["Bochánek"].Transparency = 1
	x.m["Placka"].Transparency = 0
	placka(i, 1.2 + x.hity * 0.55, 0.9 - x.hity * 0.25)
end
-- Prkno, na kterém hráč pracuje, a když tam nic takového není, tak jakékoli jiné.
local function hledej(p, stav)
	local i = moje[p]
	if i and prkna[i].stav == stav and not prkna[i].robot then return i end
	for j, x in ipairs(prkna) do if x.stav == stav and not x.robot then return j end end
end
for i = 1, 3 do
	local m = St["Prkno" .. i]
	prkna[i] = { m = m, stav = "volné", od = 0, hity = 0 }
	m.ClickDetector.MouseClick:Connect(function(p)
		if not smi(p, "Kuchyně") then return end
		local x = prkna[i]
		if x.robot then p:Notify("Na tomhle prkně zrovna pracuje robot.") return end
		if x.stav == "volné" then
			if not maVruce(p, "Těsto") then p:Notify("Nejdřív si vezmi těsto.") return end
			poloz(p)
			prkno(i, "těsto")
			workspace:PlaySound("land", m.Prkno.Position)
		elseif not volneRuce(p) then
			return
		elseif x.stav == "těsto" then
			valej(i)
		elseif x.stav == "hotová" then
			dej(p, "Syrová pizza", x.obj)
			prkno(i, "volné")
			workspace:PlaySound("click", m.Prkno.Position)
		else
			p:Notify(x.stav == "vyválené" and "Teď přidej omáčku." or "Teď přidej přísady podle tabule.")
		end
		moje[p] = i
	end)
end
St["Omáčka"].ClickDetector.MouseClick:Connect(function(p)
	if not smi(p, "Kuchyně") then return end
	local i = hledej(p, "vyválené")
	if not i then p:Notify("Nejdřív vyválej těsto na prkně.") return end
	prkno(i, "omáčka")
	moje[p] = i
	workspace:PlaySound("splash", St["Omáčka"]["Mísa"].Position, 1.6)
end)
for k, d in ipairs(druhy) do
	local miska = St["Miska " .. d]
	miska.ClickDetector.MouseClick:Connect(function(p)
		if not smi(p, "Kuchyně") then return end
		local i = hledej(p, "omáčka")
		if not i then p:Notify(hledej(p, "vyválené") and "Teď přidej omáčku." or "Nejdřív vyválej těsto na prkně.") return end
		if zasoby["Přísady"] <= 0 then spotrebuj("Přísady", p) return end
		local o = vyber(k)
		if not o then p:Notify("Tuhle teď nikdo nechce. Koukni na tabuli.") return end
		spotrebuj("Přísady")
		prkno(i, "hotová", o)
		moje[p] = i
		workspace:PlaySound("pop", miska["Mísa"].Position)
		tabule()
	end)
end
local pece = {}
local function ukazatel(x, k)
	local w = math.max(0.05, 3.7 * math.min(k, 1))
	x.pruh.Size = V(w, 0.4, 0.2)
	x.pruh.Position = V(x.x0 - 1.85 + w / 2, x.pruh.Position.Y, x.pruh.Position.Z)
end
local function pec(i, stav, obj)
	local x = pece[i]
	local m, plna, zar = x.m, stav ~= "volná", stav == "peče"
	x.stav, x.obj, x.od, x.upeceno = stav, obj, time(), 0
	m["Placka"].Transparency = plna and 0 or 1
	m["Náplň"].Transparency = plna and 0 or 1
	m["Placka"].Color = hex(stav == "peče" and "#F2DDB0" or stav == "spálená" and "#2A211C" or "#D9A25A")
	if obj then m["Náplň"].Color = stav == "spálená" and hex("#1B1714") or barvy[obj.druh] end
	m["Oheň"].Color = hex(zar and "#FF7A1F" or "#3A2A22")
	m["Oheň"].Material = zar and "Neon" or "SmoothPlastic"
	m["Oheň"].PointLight.Brightness = zar and 1.6 or 0
	m["Kontrolka"].Color = hex(zar and "#FFC93C" or stav == "hotovo" and "#5BE36A" or stav == "spálená" and "#FF3B2F" or "#5A6068")
	m["Kontrolka"].Material = plna and "Neon" or "SmoothPlastic"
	x.pruh.Transparency = plna and 0 or 1
	x.pruh.Color = m["Kontrolka"].Color
	ukazatel(x, zar and 0 or 1)
	x.dym.Enabled = stav == "spálená"
	pis(x.gui, stav == "volná" and "Volná pec" or stav == "hotovo" and "Hotovo!" or stav == "spálená" and "Spálená!" or "Peče se: " .. (time() < turbo and 4 or 8) .. " s")
end
local function vyndej(i)
	local x = pece[i]
	local o, spalena = x.obj, x.stav == "spálená"
	pec(i, "volná")
	if spalena then
		table.insert(cekaji, 1, o)
		tabule()
		return false
	end
	naPas(o)
	return true
end
for i = 1, 4 do
	local m = St["Pec" .. i]
	local dym = Instance.new("ParticleEmitter")
	dym.Style = "Smoke"
	dym.Rate = 14
	dym.Enabled = false
	dym.Parent = m["Placka"]
	pece[i] = { m = m, gui = m["Vršek"].Stav, pruh = m["Ukazatel"], x0 = m["Ukazatel"].Position.X, dym = dym, stav = "volná", od = 0, upeceno = 0 }
	m.ClickDetector.MouseClick:Connect(function(p)
		if not smi(p, "Kuchyně") then return end
		local x = pece[i]
		if x.stav == "volná" then
			if not maVruce(p, "Syrová pizza") then p:Notify("Do pece patří pizza s přísadami.") return end
			pec(i, "peče", poloz(p))
			workspace:PlaySound("sizzle", m["Placka"].Position)
		elseif x.stav == "peče" then
			p:Notify("Ještě chvilku, peče se.")
		else
			local akorat = time() - x.od < 10
			if vyndej(i) then
				if akorat then p:Popup("Akorát!", zlata) end
				plat(p, akorat and 15 or 10, "Kuchyně")
				workspace:PlaySound("bell", m["Placka"].Position)
			else
				p:Notify("Tahle se spálila. Objednávka je zpátky na tabuli.")
			end
		end
	end)
end

-- ── Balení ──
St.Kartony.ClickDetector.MouseClick:Connect(function(p)
	if not smi(p, "Balení") or not volneRuce(p) or not spotrebuj("Kartony", p) then return end
	dej(p, "Prázdná krabice")
	workspace:PlaySound("click", V(8, 4, -13))
	tabule()
end)
zPasu = function(p, x)
	if not smi(p, "Balení") then return end
	if not maVruce(p, "Prázdná krabice") then p:Notify("Nejdřív si vezmi krabici.") return end
	if not sPasu(x) then return end
	poloz(p)
	dej(p, "Otevřená krabice", x.obj)
	workspace:PlaySound("pop", V(28, 4, -24))
	tabule()
end
St["Krájení"].ClickDetector.MouseClick:Connect(function(p)
	if not smi(p, "Balení") then return end
	if not maVruce(p, "Otevřená krabice") then p:Notify("Sem polož krabici s pizzou z pásu.") return end
	local o, k = poloz(p), St["Krájení"]["Kolečko"]
	dej(p, "Zabalená pizza", o)
	workspace:PlaySound("swing", k.Position)
	k:TweenTo(CFrame.new(14.6, 4.5, -12.8) * CFrame.Angles(0, 0, math.pi / 2), 0.25)
	spawn(function()
		wait(0.4)
		k:TweenTo(CFrame.new(18, 4.5, -12.8) * CFrame.Angles(0, 0, math.pi / 2), 0.3)
	end)
	if o.piti and not o.nalito then p:Notify("K téhle pizze patří malinovka z lednice.") end
end)
St.Lednice.ClickDetector.MouseClick:Connect(function(p)
	if not smi(p, "Balení") then return end
	local r = ruce[p]
	if not r or r.typ ~= "Zabalená pizza" and r.typ ~= "Otevřená krabice" then p:Notify("Nejdřív zabal pizzu.") return end
	if not r.obj.piti or r.obj.nalito then p:Notify("K téhle pizze pití nepatří.") return end
	if not spotrebuj("Malinovka", p) then return end
	r.obj.nalito = true
	workspace:PlaySound("pop", V(26, 5, -14), 1.5)
	plat(p, 3, "Balení")
	tabule()
end)

-- ── Rozvoz ──
local function unese(p) return p:GetData("taska") and 5 or 3 end
St["Regál"].ClickDetector.MouseClick:Connect(function(p)
	if maVruce(p, "Otevřená krabice") and tym(p) == "Balení" then p:Notify("Nejdřív pizzu nakrájej.") return end
	if maVruce(p, "Zabalená pizza") and tym(p) == "Balení" then
		local o = ruce[p].obj
		if o.piti and not o.nalito then p:Notify("K téhle pizze patří malinovka z lednice.") return end
		if not doRegalu(o) then p:Notify("Regál je plný.") return end
		poloz(p)
		plat(p, 10, "Balení")
		workspace:PlaySound("click", V(35, 4, -16))
		tabule()
		return
	end
	if not smi(p, "Rozvoz") then return end
	if ruce[p] and ruce[p].typ ~= "Pizzy k rozvozu" then volneRuce(p) return end
	if ruce[p] and #ruce[p].obj >= unese(p) then p:Notify("Víc krabic už neuneseš.") return end
	local o = zRegalu()
	if not o then p:Notify("Na výdeji zatím nic není.") return end
	if not ruce[p] then dej(p, "Pizzy k rozvozu", {}) end
	table.insert(ruce[p].obj, o)
	stoh(p)
	workspace:PlaySound("pop", V(35, 4, -16))
	tabule()
end)
-- Směna: společný cíl pro všechny. Kdo při ní pracoval, dostane odměnu.
local function doruceno()
	otevrene = otevrene - 1
	for _, s in ipairs(vTymu("Vedení")) do plat(s, 3, "Vedení") end
	smena.hotovo = smena.hotovo + 1
	if smena.hotovo >= smena.cil then
		smena.cislo, smena.hotovo, smena.cil = smena.cislo + 1, 0, math.min(smena.cil + 3, 20)
		for _, p in ipairs(Players:GetPlayers()) do
			if tym(p) ~= "Přestávka" and time() - (naposled[p] or -999) < 180 then
				plat(p, 25)
				p:Notify("Směna je hotová! Kdo pracoval, dostává 25 peněz.")
				p:AwardBadge("smena", "Sehraná směna", 30)
			end
		end
		workspace:PlaySound("win", V(-13, 8, -22))
	end
	tabule()
end
-- Zákazník si pro pizzu otevře a poděkuje.
local function otevri(n, o)
	local m = Store["Zákazník"]:Clone()
	m.Avatar.Value = o.vzhled
	m.HumanoidRootPart.CFrame = dumy[n].CFrame * CFrame.new(0, 2.5, -1.9) * CFrame.Angles(0, math.pi, 0)
	m.Parent = lide
	rekni(m, "Děkuju, to voní!")
	pohyb(m, "cheer", 2.6)
	spawn(function()
		wait(5)
		m:Destroy()
	end)
end
for n, mat in pairs(dumy) do
	mat.Touched:Connect(function(hit)
		local p = Players:GetPlayerFromCharacter(hit.Parent)
		if not p or not maVruce(p, "Pizzy k rozvozu") then return end
		local ob, celkem, kusu, rychle, komu = ruce[p].obj, 0, 0, false, nil
		for i = #ob, 1, -1 do
			if ob[i].dum == n then
				komu = table.remove(ob, i)
				local vcas = time() - komu.od < 150
				rychle = rychle or vcas
				celkem = celkem + 20 + (komu.piti and 3 or 0) + (vcas and 7 or 0)
				kusu = kusu + 1
				doruceno()
			end
		end
		if kusu == 0 then return end
		if #ob == 0 then poloz(p) else stoh(p) end
		workspace:PlaySound("bell", mat.Position, 1.2)
		otevri(n, komu)
		if rychle then p:Popup("Spropitné!", zlata) end
		plat(p, celkem, "Rozvoz")
		local h = hraci[p]
		h.doruceno = h.doruceno + kusu
		p:SetData("doruceno", h.doruceno)
		if h.doruceno >= 10 then p:AwardBadge("rozvoz", "Deset doručených pizz", 40) end
		tabule()
	end)
end

-- ── Auta ──
local auta = {}
for _, m in ipairs(workspace.Auta:GetChildren()) do
	local a = { m = m, sedadla = {}, doma = {}, od = 0, rychlost = m["Řidič"].MaxSpeed }
	for _, d in ipairs(m:GetDescendants()) do
		if d:IsA("Part") or d:IsA("Seat") or d:IsA("VehicleSeat") then a.doma[d] = d.CFrame end
		if d:IsA("Seat") or d:IsA("VehicleSeat") then table.insert(a.sedadla, d) end
	end
	auta[m.Name] = a
	m.ClickDetector.MouseClick:Connect(function(p)
		if p:GetSeat() then return end
		if not m["Řidič"]:Sit(p) and not m.Spolujezdec:Sit(p) then p:Notify("V tomhle autě už není místo.") end
	end)
	m["Řidič"].Occupied:Connect(function(p)
		m["Řidič"].MaxSpeed = a.rychlost + (p:GetData("motor") and 18 or 0)
	end)
end
local function prazdne(a)
	for _, s in ipairs(a.sedadla) do if s.Occupant then return false end end
	return true
end
local function domu(a)
	for d, c in pairs(a.doma) do d.CFrame = c end
	a.od = 0
end
local function venku(a) return (a.m["Řidič"].Position - a.doma[a.m["Řidič"]].Position).Magnitude > 3 end
St["Zavolat auta"].ClickDetector.MouseClick:Connect(function(p)
	local n = 0
	for _, a in pairs(auta) do
		if prazdne(a) and venku(a) then
			domu(a)
			n = n + 1
		end
	end
	p:Notify(n > 0 and "Prázdná auta jsou zpátky na parkovišti." or "Žádné prázdné auto venku není.")
end)

-- ── Sklad a valník ──
local valnik = auta["Valník"]
local naklad, naValniku = {}, 0
local pasy = {}
local function valnikUkaz()
	for i = 1, 8 do valnik.m["Náklad" .. i].Transparency = i <= naValniku and 0 or 1 end
	pis(valnik.m.Kabina.BillboardGui, "Valník " .. naValniku .. "/8")
end
for i, k in ipairs(poradi) do
	pasy[k] = {}
	local ted, nasl = 0, St["Nášlap " .. k]
	nasl.Touched:Connect(function(hit)
		local p = Players:GetPlayerFromCharacter(hit.Parent)
		if not p or time() - ted < 1 then return end
		ted = time()
		if not smi(p, "Sklad") then return end
		if #pasy[k] >= 6 then p:Notify("Pás je plný. Přistav valník ke skladu.") return end
		local b = Store["Zásilka"]:Clone()
		b.CFrame = CFrame.new(-179, 5, nasl.Position.Z)
		for _, g in ipairs(b:GetChildren()) do g.Text = k end
		b.Parent = St
		table.insert(pasy[k], { b = b, od = time() })
		workspace:PlaySound("pop", nasl.Position, 0.8)
	end)
end
local function rozjed()
	for _, k in ipairs(poradi) do
		for i, x in ipairs(pasy[k]) do
			if x.i ~= i and time() - x.od > 0.3 then
				x.i = i
				x.tam = time() + 1.8
				x.b:TweenTo(CFrame.new(-155 - (i - 1) * 3.4, 3.1, St["Nášlap " .. k].Position.Z), 1.8)
			end
		end
		local x = pasy[k][1]
		if x and x.i and time() > x.tam and naValniku < 8 and (valnik.m.Korba.Position - V(-147, 3, 0)).Magnitude < 24 then
			table.remove(pasy[k], 1)
			naValniku = naValniku + 1
			table.insert(naklad, k)
			x.b:TweenTo(CFrame.new(valnik.m["Náklad" .. naValniku].Position), 0.5)
			spawn(function()
				wait(0.55)
				x.b:Destroy()
				valnikUkaz()
			end)
			workspace:PlaySound("click", x.b.Position)
		end
	end
end
local function vyloz()
	local d = valnik.m["Řidič"].Position - St["Vykládka"].Position
	if naValniku == 0 or math.abs(d.X) > 14 or math.abs(d.Z) > 18 then return end
	local k = table.remove(naklad)
	naValniku = naValniku - 1
	local chybi = zasoby[k] < 8
	zasoby[k] = math.min(99, zasoby[k] + 5)
	valnikUkaz()
	tabule()
	workspace:PlaySound("pop", valnik.m.Korba.Position)
	local p = valnik.m["Řidič"].Occupant
	if p then
		if chybi then p:Popup("Zrovna docházelo!", zlata) end
		plat(p, chybi and 10 or 6, "Sklad")
	end
end

-- ── Zázemí: profese, obchod, vedení, poklad ──
local mista = {
	["Pokladna"] = { V(-4, 8, 2.6), "Pokladna" }, ["Kuchyně"] = { V(-38, 8, -24.6), "Těsto" }, ["Balení"] = { V(8.4, 7, -12.8), "Krabice" },
	["Rozvoz"] = { V(35, 7, -16), "Výdej" }, ["Sklad"] = { V(-187, 6, 0), "Sklad" }, ["Vedení"] = { V(-47, 6.5, 5.5), "Vedení" },
}
local navody = {
	["Pokladna"] = "Zákazník ti řekne, co chce.\nKlikni na pizzu, případně na malinovku, a pak na Zaplatit.\nKdo obslouží rychle, dostane spropitné.",
	["Kuchyně"] = "Vezmi těsto, polož ho na prkno a třikrát klikni, ať se vyválí.\nPřidej omáčku a pak přísady podle tabule.\nUpečenou pizzu vyndej včas, jinak se spálí!",
	["Balení"] = "Vezmi krabici a klikni na pizzu na pásu.\nNakrájej ji a přidej malinovku, když k ní patří.\nHotovou krabici odlož do regálu.",
	["Rozvoz"] = "Vezmi krabice z regálu a nasedni do auta.\nŠipka tě dovede ke správnému domu.\nVystup a stoupni si na rohožku.",
	["Sklad"] = "Stoupni si na barevný kruh a zásoby vyjedou na pás.\nValníkem je odvez na vykládku za pizzerií.\nZa zboží, které dochází, dostaneš víc.",
	["Vedení"] = "Na tabuli vidíš, kde čeká nejvíc práce.\nReklama přivede zákazníky a turbo zrychlí pece.\nZa každou doručenou pizzu dostaneš 3 peníze.",
}
local obleky = {
	["Pokladna"] = '{"torso":[0.95,0.96,0.98],"legs":[0.16,0.24,0.42],"shirt":0,"items":[101,113]}',
	["Kuchyně"] = '{"torso":[0.8,0.27,0.2],"legs":[0.24,0.25,0.29],"shirt":0,"items":[5,111]}',
	["Balení"] = '{"torso":[0.97,0.95,0.89],"legs":[0.36,0.27,0.2],"shirt":0,"items":[103,112]}',
	["Rozvoz"] = '{"torso":[0.18,0.62,0.41],"legs":[0.17,0.21,0.27],"shirt":0,"items":[104,114]}',
	["Sklad"] = '{"torso":[0.55,0.33,0.76],"legs":[0.24,0.27,0.34],"shirt":0,"items":[105,114]}',
	["Vedení"] = '{"torso":[0.15,0.19,0.26],"legs":[0.12,0.14,0.19],"shirt":4,"shirt_color":[0.85,0.25,0.2]}',
}
prejdi = function(p, jmeno)
	local h = hraci[p]
	if not h or tym(p) == jmeno then return end
	if jmeno == "Vedení" and #vTymu(jmeno) > 0 then
		if time() - (h.rekl or 0) > 3 then p:Notify("Vedení už má " .. vTymu(jmeno)[1].Name .. ".") end
		h.rekl = time()
		return
	end
	pust(p)
	p.Team = Teams:FindFirstChild(jmeno)
	p.Outfit = obleky[jmeno] or ""
	p.leaderstats["Úroveň"].Value = obleky[jmeno] and uroven(p, jmeno) or 0
	naposled[p] = time()
	moje[p] = nil
	workspace:PlaySound("checkpoint", p.Character and p.Character.HumanoidRootPart.Position)
	local m = mista[jmeno]
	h.vybral, h.cesta = true, m
	if m and not h.videl[jmeno] then
		h.videl[jmeno] = true
		p:ShowPanel(jmeno, jmeno, navody[jmeno], "Jdu na to")
	elseif m then
		p:Notify("Tvoje profese: " .. jmeno)
	else
		p:Notify("Máš přestávku. Dej si oraz na pohovce.")
	end
end
for _, t in ipairs(Teams:GetChildren()) do
	St["Kruh " .. t.Name].Touched:Connect(function(hit)
		local p = Players:GetPlayerFromCharacter(hit.Parent)
		if p then prejdi(p, t.Name) end
	end)
end
local function vybava(p)
	if p.Character then p.Character.Humanoid.WalkSpeed = p:GetData("tenisky") and 21 or 16 end
end
for i, z in ipairs({ { "tenisky", 150 }, { "taska", 250 }, { "motor", 400 } }) do
	local b = St["Zboží" .. i]
	b.ClickDetector.MouseClick:Connect(function(p)
		if p:GetData(z[1]) then p:Notify("Tohle už máš.") return end
		local v = penize(p)
		if v.Value < z[2] then p:Notify("Chybí ti ještě " .. (z[2] - v.Value) .. " peněz.") return end
		v.Value = v.Value - z[2]
		p:SetData("penize", v.Value)
		p:SetData(z[1], true)
		vybava(p)
		workspace:PlaySound("buy", b.Position)
		p:Notify("Koupeno! Zůstane ti to i příště.")
	end)
end
local dalsi, pauza = { 0, 0, 0 }, { 150, 180, 120 }
for i = 1, 3 do
	local b = St["Páka" .. i]
	b.ClickDetector.MouseClick:Connect(function(p)
		if not smi(p, "Vedení") then return end
		if time() < dalsi[i] then p:Notify("Znovu to půjde za " .. math.ceil(dalsi[i] - time()) .. " s.") return end
		dalsi[i] = time() + pauza[i]
		workspace:PlaySound("win", b.Position)
		if i == 1 then reklama = time() + 60 elseif i == 3 then turbo = time() + 30 end
		for _, q in ipairs(Players:GetPlayers()) do
			if i == 1 then
				q:Notify("Běží reklama! Minutu bude chodit víc zákazníků.")
			elseif i == 3 then
				q:Notify("Turbo pece! Půl minuty pečou dvakrát rychleji.")
			elseif q ~= p and tym(q) ~= "Přestávka" then
				plat(q, 5)
				q:Notify("Vedení rozdává prémie!")
			end
		end
	end)
end
workspace.Truhla.ClickDetector.MouseClick:Connect(function(p)
	p:AwardBadge("ostrov", "Skrytý ostrov", 80)
	if p:GetData("ostrov") then p:Notify("Truhla už je prázdná.") return end
	p:SetData("ostrov", true)
	workspace:PlaySound("win", V(410, 3, -340))
	plat(p, 200)
end)

local function pridej(p)
	hraci[p] = { videl = {}, delal = {}, doruceno = p:GetData("doruceno") or 0 }
	local ls = Instance.new("Folder")
	ls.Name = "leaderstats"
	local v = Instance.new("IntValue")
	v.Name = "Peníze"
	v.Value = p:GetData("penize") or 0
	v.Parent = ls
	local u = Instance.new("IntValue")
	u.Name = "Úroveň"
	u.Parent = ls
	ls.Parent = p
	p.Team = Teams["Přestávka"]
	p.CharacterAdded:Connect(function()
		pust(p)
		vybava(p)
	end)
	p.PanelClosed:Connect(function(id, ok)
		if ok and id:sub(1, 6) == "zmena " then prejdi(p, id:sub(7)) end
	end)
	p:ShowPanel("vitej", "Vítej v pizzerii!", "Práce je rozdělená do profesí.\nStoupni si na barevný kruh a vyber si.\nKde nikdo nepracuje, tam pomáhají roboti.", "Vybrat profesi")
end
Players.PlayerAdded:Connect(pridej)
Players.PlayerRemoving:Connect(function(p)
	pust(p)
	hraci[p], naposled[p], moje[p] = nil, nil, nil
end)

-- ── Roboti: zaskakují, kde nikdo nepracuje ──
local function robot(profese, doma, kam, prace)
	spawn(function()
		local m = Store.Robot:Clone()
		m.HumanoidRootPart.CFrame = CFrame.new(doma, doma + kam)
		-- Robot nosí čepici a zástěru své profese.
		m.Avatar.Value = m.Avatar.Value:gsub('"items":%[5%]', obleky[profese]:match('"items":%[.-%]'))
		rekni(m, "Robot na výpomoc")
		local nuda = 0
		while true do
			wait(1)
			local ma = #Players:GetPlayers() > 0 and not kryto(profese)
			if ma and not m.Parent then m.Parent = lide end
			if not ma and m.Parent then m.Parent = nil end
			if ma and prace(m) then
				nuda = 0
				dojdi(m, doma, kam)
			else
				nuda = nuda + 1
			end
			-- Když dlouho nemá co dělat, zatancuje si.
			m.Humanoid.Emote = nuda > 12 and nuda % 24 > 12 and "robot" or ""
		end
	end)
end
robot("Pokladna", V(-4, 3.2, -1), V(0, 0, 1), function(m)
	for i = 1, 3 do
		local z = fronty[i][1]
		if z and z.mluvi then
			dojdi(m, V(pokladnyX[i], 0, -0.6), V(0, 0, 1))
			wait(3)
			if fronty[i][1] == z then prijmi(i) end
			return true
		end
	end
end)
local function kPeci(m, i) dojdi(m, V(-22 + (i - 1) * 6, 0, -19.6), V(0, 0, -1)) end
robot("Kuchyně", V(-27, 3.2, -18.4), V(0, 0, 1), function(m)
	local volna, volne
	for i = 4, 1, -1 do
		if pece[i].stav == "hotovo" or pece[i].stav == "spálená" then
			kPeci(m, i)
			wait(0.8)
			if pece[i].stav == "hotovo" or pece[i].stav == "spálená" then vyndej(i) end
			return true
		end
		if pece[i].stav == "volná" then volna = i end
		if prkna[i] and prkna[i].stav == "volné" then volne = i end
	end
	if not volna or not volne or #cekaji == 0 or zasoby["Těsto"] <= 0 or zasoby["Přísady"] <= 0 then return end
	local o, x = table.remove(cekaji, 1), prkna[volne]
	x.robot = true
	spotrebuj("Těsto")
	spotrebuj("Přísady")
	tabule()
	dojdi(m, V(-36.5, 0, -20.6), V(0, 0, -1))
	wait(0.8)
	dojdi(m, V(-32 + (volne - 1) * 9, 0, -17), V(0, 0, 1))
	for _, stav in ipairs({ "těsto", "vyválené", "omáčka" }) do
		prkno(volne, stav)
		wait(0.8)
	end
	prkno(volne, "hotová", o)
	wait(0.8)
	prkno(volne, "volné")
	x.robot = nil
	kPeci(m, volna)
	while pece[volna].stav ~= "volná" do wait(1) end
	pec(volna, "peče", o)
	return true
end)
robot("Balení", V(16, 3.2, -18.4), V(0, 0, -1), function(m)
	local x = pas[1]
	if not x or zasoby.Kartony <= 0 or (x.obj.piti and not x.obj.nalito and zasoby.Malinovka <= 0) then return end
	dojdi(m, V(8.4, 0, -17), V(0, 0, 1))
	wait(1)
	if not sPasu(x) then return true end
	spotrebuj("Kartony")
	tabule()
	dojdi(m, V(28, 0, -20), V(0, 0, -1))
	wait(1)
	dojdi(m, V(16, 0, -17), V(0, 0, 1))
	wait(1)
	if x.obj.piti and not x.obj.nalito then
		spotrebuj("Malinovka")
		dojdi(m, V(26.4, 0, -17), V(0, 0, 1))
		wait(0.8)
	end
	dojdi(m, V(31, 0, -17), V(1, 0, 0))
	while not doRegalu(x.obj) do wait(1) end
	tabule()
	return true
end)
robot("Rozvoz", V(38, 3.2, -4), V(-1, 0, 0), function(m)
	local o = zRegalu()
	if not o then return end
	tabule()
	dojdi(m, V(38.6, 0, -10), V(-1, 0, 0))
	wait(1.5)
	dojdi(m, V(39, 0, 0), V(1, 0, 0))
	dojdi(m, V(66, 0, 0), V(1, 0, 0))
	m.Parent = nil
	wait(18)
	doruceno()
	m.Parent = lide
	return true
end)
robot("Sklad", V(-20, 2.75, -46), V(0, 0, 1), function(m)
	local k = "Těsto"
	for _, x in ipairs(poradi) do if zasoby[x] < zasoby[k] then k = x end end
	if zasoby[k] > 12 then return end
	dojdi(m, V(-20, 0, -78), V(0, 0, -1))
	wait(6)
	dojdi(m, V(-20, 0, -33), V(0, 0, 1))
	zasoby[k] = zasoby[k] + 5
	tabule()
	return true
end)

-- ── Navádění ──
-- Šipka vede rozvoz k domům a valník mezi skladem a vykládkou. Kdo je v profesi nový, toho vede krok za krokem.
local function kamDal(p, root)
	local h, t, r = hraci[p], tym(p), ruce[p]
	if t == "Přestávka" then
		if not h.vybral then return V(-60, 2.5, -22), "Vyber si profesi" end
		return
	end
	local function blizko(a) return (V(a.X, 0, a.Z) - V(root.Position.X, 0, root.Position.Z)).Magnitude end
	if r and r.typ == "Pizzy k rozvozu" then
		local cil, nej
		for _, o in ipairs(r.obj) do
			local d = blizko(dumy[o.dum].Position)
			if not nej or d < nej then cil, nej = o.dum, d end
		end
		naposled[p] = time()
		return dumy[cil].Position + V(0, 5, 0), "Dům " .. cil
	end
	local sedi = p:GetSeat()
	if sedi and sedi == valnik.m["Řidič"] then
		if t == "Sklad" then naposled[p] = time() end
		local doma = (sedi.Position - V(-147, 3, 0)).Magnitude < 40
		if naValniku > 0 and not (doma and naValniku < 8) then return St["Vykládka"].Position + V(0, 6, 0), "Vykládka" end
		if not doma then return V(-147, 6, 0), "Sklad" end
		return
	end
	if h.cesta then
		if blizko(h.cesta[1]) > 11 then return h.cesta[1], h.cesta[2] end
		h.cesta = nil
	end
	if uroven(p, t) > 1 then return end
	if t == "Pokladna" then
		local cil, nej
		for i = 1, 3 do
			local z = fronty[i][1]
			local d = math.abs(root.Position.X - pokladnyX[i])
			if z and z.mluvi and (not nej or d < nej) then cil, nej = i, d end
		end
		if cil then return V(pokladnyX[cil], 8.2, 2.6), "Zákazník" end
	elseif t == "Kuchyně" then
		if r and r.typ == "Těsto" then
			for i, x in ipairs(prkna) do if x.stav == "volné" and not x.robot then return V(-32 + (i - 1) * 9, 7, -13.4), "Volné místo" end end
		elseif r and r.typ == "Syrová pizza" then
			for i, x in ipairs(pece) do if x.stav == "volná" then return x.m["Vršek"].Position + V(0, 3.4, 2), "Volná pec" end end
		else
			for i, x in ipairs(pece) do if x.stav == "hotovo" then return x.m["Vršek"].Position + V(0, 3.4, 2), "Hotovo!" end end
			local x = moje[p] and prkna[moje[p]]
			if x and x.stav ~= "volné" and not x.robot then
				if x.stav == "vyválené" then return St["Omáčka"]["Mísa"].Position + V(0, 2.4, 0), "Omáčka" end
				if x.stav == "omáčka" then
					local d = cekaji[1] and druhy[cekaji[1].druh]
					if d then return St["Miska " .. d]["Mísa"].Position + V(0, 2.4, 0), d end
					return
				end
				return x.m.Prkno.Position + V(0, 3.4, 0), napisy[x.stav]
			end
			if #cekaji > 0 then return mista["Kuchyně"][1], "Těsto" end
		end
	elseif t == "Balení" then
		if not r then
			if #pas > 0 then return mista["Balení"][1], "Krabice" end
		elseif r.typ == "Prázdná krabice" then
			if pas[1] then return V(29.5, 6, -24), "Pizza" end
		elseif r.typ == "Otevřená krabice" then
			return V(16, 7, -12.8), "Krájení"
		elseif r.obj and r.obj.piti and not r.obj.nalito then
			return V(26.4, 11.4, -13), "Malinovka"
		else
			return mista["Rozvoz"][1], "Výdej"
		end
	elseif t == "Rozvoz" then
		for i = 1, 8 do if regal[i] then return mista["Rozvoz"][1], "Výdej" end end
	elseif t == "Sklad" then
		local malo, kusu = poradi[1], naValniku
		for _, k in ipairs(poradi) do
			kusu = kusu + #pasy[k]
			if zasoby[k] + #pasy[k] * 5 < zasoby[malo] + #pasy[malo] * 5 then malo = k end
		end
		if kusu >= 4 then return valnik.m["Řidič"].Position + V(0, 6, 0), "Valník" end
		return St["Nášlap " .. malo].Position + V(0, 4, 0), malo
	end
end
local function dispecink()
	local lidi, vydej, dochazi = 0, 0, 0
	for i = 1, 3 do lidi = lidi + #fronty[i] end
	for i = 1, 8 do if regal[i] then vydej = vydej + 1 end end
	for _, k in ipairs(poradi) do if zasoby[k] < 8 then dochazi = dochazi + 1 end end
	pis(St["Dispečink"].SurfaceGui, "Kolik práce čeká\nPokladna: " .. lidi .. "\nKuchyně: " .. #cekaji .. "\nBalení: " .. #pas .. "\nRozvoz: " .. vydej .. "\nSklad: " .. dochazi)
end

-- ── Tep celého provozu ──
local prichod, tik = 0, 0
tabule()
valnikUkaz()
while true do
	wait(0.5)
	tik = tik + 1
	local lidi = #Players:GetPlayers()
	if lidi > 0 and time() > prichod and otevrene < 8 then
		prichod = time() + (time() < reklama and 4 or 9)
		prijde()
	end
	for i = 1, 3 do fronta(i) end
	for i, x in ipairs(pece) do
		if x.stav == "peče" then
			local v = time() < turbo and 2 or 1
			x.upeceno = x.upeceno + v / 2
			if x.upeceno >= 8 then
				pec(i, "hotovo", x.obj)
				workspace:PlaySound("bell", x.m["Placka"].Position, 0.9)
			else
				ukazatel(x, x.upeceno / 8)
				pis(x.gui, "Peče se: " .. math.ceil((8 - x.upeceno) / v) .. " s")
			end
		elseif x.stav == "hotovo" and time() - x.od > 30 then
			pec(i, "spálená", x.obj)
		end
	end
	rozjed()
	-- Rozdělaná pizza po kuchaři, který odešel, se uklidí a objednávka se vrátí.
	for i, x in ipairs(prkna) do
		if x.stav ~= "volné" and not x.robot and time() - x.od > 20 and not kryto("Kuchyně") then
			if x.obj then table.insert(cekaji, 1, x.obj) end
			prkno(i, "volné")
			tabule()
		end
	end
	for _, p in ipairs(Players:GetPlayers()) do
		local root = p.Character and p.Character:FindFirstChild("HumanoidRootPart")
		if root and hraci[p] then ukaz(p, kamDal(p, root)) end
	end
	if tik % 2 == 0 then
		vyloz()
		dispecink()
		for _, a in pairs(auta) do
			if a.m["Řidič"].Position.Y < -60 then
				for _, s in ipairs(a.sedadla) do if s.Occupant then s.Occupant:Stand() end end
				domu(a)
			elseif prazdne(a) and venku(a) then
				a.od = a.od + 1
				if a.od > 90 then domu(a) end
			else
				a.od = 0
			end
		end
	end
end
]==])
