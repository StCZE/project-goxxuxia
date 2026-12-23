game:Describe{
	title = "Perlové ostrovy", creator = "Goxxuxia", genre = "Dobrodružství", maxPlayers = 16,
	description = "Potápěj se pro perly, vykopej poklady, projeď závod člunů a přežij bouři. Na majáku si přepneš gravitaci.",
	camFrom = V(118, 34, 372), camTo = V(-6, 34, 60),
}
Light.ClockTime = 16.95
Light.Clouds = 0.5
Light.FogEnd = 2600

-- ── Ostrovy a moře ──
local T = workspace.Terrain
T:Generate("Archipelago", 1)
T.WaterEnabled = true
T.WaveSize = 0.7
local H = V(0, 6, 184)       -- přístav
local M = V(60, 82, 40)      -- maják
T:Flatten(H, 50, "Sand")
T:Flatten(H, 50, "Sand")
T:Flatten(M, 22, "Grass")
T:Flatten(M, 22, "Grass")
-- cesta z přístavu na vrchol
local cesta = { V(-6, 6, 158), V(-30, 11, 152), V(-52, 22, 140), V(-40, 32, 122), V(-24, 43, 108), V(-8, 54, 92), V(8, 62, 78), V(26, 71, 66), V(44, 79, 54), V(54, 82, 46) }
for i = 1, #cesta - 1 do
	local a, b = cesta[i], cesta[i + 1]
	local n = math.ceil((b - a).Magnitude / 4)
	for k = 0, n do T:Flatten(a + (b - a) * (k / n), 9, "Ground") end
end
-- jeskyně s podmořským vchodem na severu ostrova
local chodba = { V(108, -12, -230), V(102, -11, -204), V(94, -7, -182), V(86, 3, -160) }
for i = 1, #chodba - 1 do
	local a, b = chodba[i], chodba[i + 1]
	for k = 0, 10 do T:FillBall(a + (b - a) * (k / 10), 7, "Air") end
end
T:FillBall(V(82, 6, -148), 15, "Air")
T:FillBall(V(78, -8, -140), 11, "Sand")

local function zem(x, z) return T:GetHeight(x, z) or 0 end
local function mimo(x, z)
	if (V(x, 0, z) - V(H.X, 0, H.Z)).Magnitude < 58 or (V(x, 0, z) - V(M.X, 0, M.Z)).Magnitude < 24 then return false end
	for i = 1, #cesta - 1 do
		for k = 0, 4 do
			local c = cesta[i] + (cesta[i + 1] - cesta[i]) * (k / 4)
			if (V(x, 0, z) - V(c.X, 0, c.Z)).Magnitude < 13 then return false end
		end
	end
	return true
end
local function svah(x, z)
	return math.max(math.abs(zem(x + 4, z) - zem(x - 4, z)), math.abs(zem(x, z + 4) - zem(x, z - 4))) / 8
end

-- ── Stromy, palmy a kameny ──
local Priroda = New("Folder", { Name = "Příroda" })
local function Strom(x, z, s, odstin)
	local y = zem(x, z) - 0.6
	local m = New("Model", { Name = "Strom" }, Priroda)
	P("Kmen", V(x, y + 5 * s, z), V(1.7 * s, 10 * s, 1.7 * s), "#6E4A2C", "Wood", { Shape = "Cylinder" }, m)
	for i, k in ipairs({ { 0, 12, 0, 9.5 }, { 2.6, 10, 1.6, 7 }, { -2.4, 10.4, -1.8, 7.4 }, { 0.4, 15.4, -0.4, 6.4 } }) do
		P("Koruna", V(x + k[1] * s, y + k[2] * s, z + k[3] * s), V(k[4], k[4], k[4]) * s, odstin[(i - 1) % #odstin + 1], "Leaves", { Shape = "Ball", CanCollide = false }, m)
	end
end
local function Palma(x, z, r)
	local y = zem(x, z) - 0.5
	local m = New("Model", { Name = "Palma" }, Priroda)
	local c = CFrame.new(x, y, z) * CFrame.Angles(0, r, 0)
	for i = 0, 3 do
		c = c * CFrame.Angles(0.09, 0, 0)
		P("Kmen", V(0, 0, 0), V(1.5 - i * 0.18, 4.2, 1.5 - i * 0.18), i % 2 == 0 and "#9A7B52" or "#8B6D47", "Wood", { Shape = "Cylinder", CFrame = c * CFrame.new(0, 2, 0) }, m)
		c = c * CFrame.new(0, 3.9, 0)
	end
	for i = 0, 6 do
		local l = c * CFrame.Angles(0, i * math.pi * 2 / 7, 0) * CFrame.Angles(0.35, 0, 0)
		P("List", V(0, 0, 0), V(1.7, 0.25, 4.4), "#5DAA3C", "Grass", { CanCollide = false, CFrame = l * CFrame.new(0, 0, -2.1) }, m)
		P("List", V(0, 0, 0), V(1.2, 0.22, 4), "#4F9A35", "Grass", { CanCollide = false, CFrame = l * CFrame.new(0, 0, -4.1) * CFrame.Angles(-0.75, 0, 0) * CFrame.new(0, 0, -1.8) }, m)
	end
end
math.randomseed(20)
local ostrovy = { { 0, 0, 195, 46 }, { -126, -364, 62, 9 }, { 308, -266, 60, 9 }, { 372, 14, 50, 7 }, { -224, 290, 66, 10 }, { 190, 350, 56, 8 }, { -398, 5, 26, 2 } }
local zelene = { { "#4E8F33", "#5EA03C", "#447F2D" }, { "#6FA53A", "#7FB445", "#5F9432" }, { "#3F7F3A", "#4D8F45", "#356F31" } }
for _, o in ipairs(ostrovy) do
	local n, pokus = 0, 0
	while n < o[4] and pokus < 700 do
		pokus = pokus + 1
		local a, r = math.random() * math.pi * 2, math.sqrt(math.random()) * o[3]
		local x, z = o[1] + math.cos(a) * r, o[2] + math.sin(a) * r
		local y = zem(x, z)
		if y > 7 and y < 70 and mimo(x, z) and svah(x, z) < 0.75 then
			Strom(x, z, 0.9 + math.random() * 0.8, zelene[math.random(1, 3)])
			n = n + 1
		end
	end
	n, pokus = 0, 0
	while n < math.ceil(o[4] / 3) + 1 and pokus < 900 do
		pokus = pokus + 1
		local a, r = math.random() * math.pi * 2, o[3] * (0.8 + math.random() * 0.5)
		local x, z = o[1] + math.cos(a) * r, o[2] + math.sin(a) * r
		local y = zem(x, z)
		if y > 1.4 and y < 5 and svah(x, z) < 0.5 and mimo(x, z) then
			Palma(x, z, math.random() * 6)
			n = n + 1
		end
	end
end
for _, k in ipairs({ { -196, 96, 9 }, { -188, 110, 6 }, { 196, 60, 8 }, { 206, 72, 12 }, { -70, -200, 8 }, { 40, -206, 10 }, { 140, 210, 11 }, { 128, 222, 7 }, { -92, 214, 8 }, { 262, -190, 9 }, { 330, 70, 8 }, { -170, -320, 10 } }) do
	P("Balvan", V(k[1], math.max(zem(k[1], k[2]) + k[3] * 0.2, -3), k[2]), V(k[3], k[3], k[3]), "#7E8086", "Rock", { Shape = "Ball" }, Priroda)
end

-- ── Přístav ──
local Pristav = New("Model", { Name = "Přístav" })
local start = New("SpawnLocation", { Name = "Start", Size = V(14, 0.6, 14), Color = C("#3D7BE0") })
start.CFrame = CFrame.new(V(0, 6.4, 172), V(0, 6.4, 220))
local drevo, tmave = "#A9774A", "#7B5432"
P("Molo", V(0, 5.6, 256), V(12, 0.8, 92), drevo, "Wood", nil, Pristav)
for z = 214, 298, 6 do P("Prkno", V(0, 6.04, z), V(12.2, 0.12, 0.5), tmave, "Wood", { CanCollide = false }, Pristav) end
for z = 216, 300, 14 do
	for _, x in ipairs({ -6, 6 }) do
		P("Pilota", V(x, -14, z), V(1.5, 44, 1.5), tmave, "Wood", { Shape = "Cylinder" }, Pristav)
	end
end
for _, z in ipairs({ 230, 265, 299 }) do
	for _, x in ipairs({ -6, 6 }) do
		P("Sloupek", V(x, 10, z), V(0.5, 5, 0.5), "#3A3F47", "Metal", { Shape = "Cylinder" }, Pristav)
		local l = P("Lucerna", V(x, 12.9, z), V(1.4, 1.4, 1.4), "#FFD98A", "Neon", { Shape = "Ball" }, Pristav)
		if x < 0 then New("PointLight", { Range = 28, Brightness = 1.3, Color = C("#FFC873") }, l) end
	end
end
Bench(-14, 206, 180) Bench(14, 206, 180)
-- příboj je slyšet na molu a na plážích, na vrcholu už jen ptáci
Loop("Příboj", "waves", 0.7, 380, Pristav.Molo)
for _, k in ipairs({ { -190, 100 }, { 200, 66 }, { -20, -205 }, { 134, 216 } }) do
	local b = P("Příboj", V(k[1], 0, k[2]), V(2, 2, 2), "#4DB6E8", "Water", { Transparency = 1, CanCollide = false, CastShadow = false }, Priroda)
	Loop("Příboj", "waves", 0.6, 260, b)
end
Loop("Ptáci", "birds", 0.16)
local brana = P("Brána", V(0, 18, 212), V(22, 5, 1), "#22466E", "SmoothPlastic", nil, Pristav)
Sign(brana, "Perlové ostrovy", "Back", 0, "#FFE9B0", 260)
Sign(brana, "Přístav", "Front", 0, "#FFE9B0", 260)
for _, x in ipairs({ -10, 10 }) do P("Sloup", V(x, 11, 212), V(1.4, 14, 1.4), tmave, "Wood", { Shape = "Cylinder" }, Pristav) end

-- obchod
local Obchod = New("Model", { Name = "Obchod" })
P("Podlaha", V(36, 6.2, 178), V(20, 0.6, 26), tmave, "Wood", nil, Obchod)
P("Zeď", V(45.5, 11, 178), V(1, 10, 26), "#E7D3AC", "Wood", nil, Obchod)
for _, z in ipairs({ 165.5, 190.5 }) do
	P("Zeď", V(39, 11, z), V(13, 10, 1), "#E7D3AC", "Wood", nil, Obchod)
	P("Sloup", V(27, 11, z), V(1, 10, 1), tmave, "Wood", nil, Obchod)
end
P("Střecha", V(36, 18.4, 171), V(24, 5, 16), "#C24E36", "Slate", nil, Obchod).CFrame = CFrame.new(36, 18.4, 170.5)
Obchod["Střecha"].Shape = "Wedge"
P("Střecha 2", V(0, 0, 0), V(24, 5, 16), "#C24E36", "Slate", { Shape = "Wedge", CFrame = CFrame.new(36, 18.4, 185.5) * CFrame.Angles(0, math.pi, 0) }, Obchod)
local cedule = P("Cedule", V(26, 15, 178), V(0.6, 2.6, 15), "#22466E", "SmoothPlastic", nil, Obchod)
Sign(cedule, "Výbava", "Left", 0, "#FFE9B0", 160)
local svetlo = P("Světlo", V(37, 15.6, 178), V(3, 0.5, 3), "#FFF1C9", "Neon", nil, Obchod)
New("PointLight", { Range = 26, Brightness = 1.2 }, svetlo)
local function Zbozi(z, jmeno, cena, popis, barva)
	local p = P(jmeno, V(38, 7.9, z), V(3.6, 3, 3.6), barva, "SmoothPlastic", { Shape = "Cylinder" }, Obchod)
	New("ClickDetector", { MaxDistance = 18 }, p)
	New("IntValue", { Name = "Cena", Value = cena }, p)
	Label(p, jmeno .. "\n" .. popis .. "\n" .. cena .. " mincí", 17, V(0, 4.2, 0), 42)
	return p
end
Zbozi(169, "Ploutve", 100, "rychlejší plavání", "#2FA36B")
Zbozi(175, "Hledač perel", 150, "šipka k nejbližší perle", "#8B5CC7")
Zbozi(181, "Dynamit", 200, "vyhodí do vzduchu kus kopce", "#D8402F")
Zbozi(187, "Silnější motor", 300, "tvůj člun pojede rychleji", "#F0912B")

-- ── Zkouška vztlaku ──
local Vztlak = New("Model", { Name = "Vztlak" })
P("Plošina", V(14, 5.6, 226), V(16, 0.8, 12), drevo, "Wood", nil, Vztlak)
for _, z in ipairs({ 221, 231 }) do P("Pilota", V(21, -8, z), V(1.3, 28, 1.3), tmave, "Wood", { Shape = "Cylinder" }, Vztlak) end
local tlacitko = P("Shodit bedny", V(20, 8.4, 226), V(1, 4, 9), "#22466E", "SmoothPlastic", nil, Vztlak)
Sign(tlacitko, "Co plave? Klikni!", "Left", 0, "#FFFFFF", 90)
New("ClickDetector", { MaxDistance = 20 }, tlacitko)

-- ── Čluny ──
local Cluny = New("Folder", { Name = "Čluny" })
local function Clun(jmeno, x, z, barva)
	local m = New("Model", { Name = jmeno }, Cluny)
	local c = CFrame.new(x, 0, z) * CFrame.Angles(0, math.pi, 0)
	local function W(n, p, s, col, mat, e, r)
		local q = P(n, V(0, 0, 0), s, col, mat, e, m)
		q.CFrame = c * CFrame.new(p) * (r or CFrame.new())
		return q
	end
	W("Trup", V(0, 0, 1), V(7, 2.2, 14), barva, "SmoothPlastic")
	W("Příď", V(0, 0, -8.5), V(7, 2.2, 5), barva, "SmoothPlastic", { Shape = "Wedge" }, CFrame.Angles(0, 0, math.pi))
	W("Paluba", V(0, 1.2, 1), V(6, 0.3, 13), "#B98350", "Wood")
	for _, s in ipairs({ -3.3, 3.3 }) do W("Bok", V(s, 1.9, 0), V(0.5, 1.8, 16), "#F2F2EE", "SmoothPlastic") end
	W("Záď", V(0, 1.9, 8), V(7, 1.8, 0.5), "#F2F2EE", "SmoothPlastic")
	W("Kapota", V(0, 1.9, -8.2), V(6.4, 1.6, 4.6), "#F2F2EE", "SmoothPlastic")
	W("Sklo", V(0, 3.5, -5.6), V(6, 1.9, 0.25), "#BFE3F5", "Glass", { Transparency = 0.6, CanCollide = false }, CFrame.Angles(0.35, 0, 0))
	W("Volant", V(-1.5, 3.1, -4.4), V(1.5, 0.25, 1.5), "#23262B", "Plastic", { Shape = "Cylinder", CanCollide = false }, CFrame.Angles(1, 0, 0))
	W("Motor", V(0, 2.3, 9.1), V(2.2, 2.8, 1.8), "#2B3037", "Metal")
	W("Vrtule", V(0, -0.8, 9.3), V(0.8, 2.6, 0.8), "#4A515B", "Metal", { CanCollide = false })
	local function Sed(t, n, p)
		local q = New(t, { Name = n, Size = V(2.4, 0.8, 2.4), Color = C("#3A3F47") }, m)
		q.CFrame = c * CFrame.new(p)
		return q
	end
	local r = Sed("VehicleSeat", "Řidič", V(-1.5, 1.8, -2))
	r.Floats = true
	r.MaxSpeed = 58
	r.Torque = 22
	r.TurnSpeed = 1.5
	Sed("Seat", "Spolujezdec", V(1.5, 1.8, -2))
	Sed("Seat", "Vzadu", V(0, 1.8, 3.6))
	New("ClickDetector", { MaxDistance = 24 }, m)
end
Clun("Červený člun", 13, 250, "#D8402F")
Clun("Modrý člun", 13, 280, "#2E6FB5")
Clun("Zelený člun", -13, 250, "#2FA36B")
Clun("Žlutý člun", -13, 280, "#F0B52B")
local vratit = P("Vrátit čluny", V(-5.6, 8.6, 240), V(0.6, 3, 7), "#2B3240", "SmoothPlastic", nil, Pristav)
Sign(vratit, "Vrátit prázdné čluny", "Right", 0, "#FFE9B0", 60)
New("ClickDetector", { MaxDistance = 16 }, vratit)

-- ── Závod kolem ostrovů ──
local Zavod = New("Folder", { Name = "Závod" })
local function Branka(i, x, z, smer)
	local m = New("Model", { Name = "Branka " .. i }, Zavod)
	local c = CFrame.new(V(x, 0, z), V(x, 0, z) + smer)
	for _, s in ipairs({ -19, 19 }) do
		local b = P("Bóje", V(0, 0, 0), V(5, 5, 5), i == 1 and "#F2F2EE" or "#F0642B", "SmoothPlastic", { Shape = "Cylinder", CFrame = c * CFrame.new(s, 0.5, 0) }, m)
		P("Stožár", V(0, 0, 0), V(0.8, 8, 0.8), "#3A3F47", "Metal", { Shape = "Cylinder", CFrame = c * CFrame.new(s, 6, 0) }, m)
		P("Světlo", V(0, 0, 0), V(2.4, 2.4, 2.4), i == 1 and "#7CFFB2" or "#FFC24A", "Neon", { Shape = "Ball", CFrame = c * CFrame.new(s, 10.6, 0) }, m)
	end
	local q = P("Střed", V(x, 1, z), V(1, 1, 1), "#FFFFFF", "Plastic", { Transparency = 1, CanCollide = false, CastShadow = false }, m)
	Label(q, i == 1 and "Start a cíl" or tostring(i), 24, V(0, 12, 0), 420)
end
do
	local body = { V(0, 0, 345) }
	-- Úhel a vzdálenost od středu; přímá cesta mezi brankami vede všude hlubokou vodou.
	for _, b in ipairs({ { 78, 520 }, { 58, 550 }, { 36, 520 }, { 8, 510 }, { -18, 530 }, { -44, 535 }, { -70, 520 }, { -98, 570 }, { -122, 570 }, { -152, 520 }, { 178, 515 }, { 146, 525 }, { 126, 540 }, { 104, 505 } }) do
		table.insert(body, V(math.cos(rad(b[1])) * b[2], 0, math.sin(rad(b[1])) * b[2]))
	end
	for i, b in ipairs(body) do
		local pred, po = body[(i - 2) % #body + 1], body[i % #body + 1]
		Branka(i, b.X, b.Z, i == 1 and V(0, 0, 1) or (po - pred).Unit)
	end
end
local tabule = P("Tabule závodu", V(5.7, 9.2, 290), V(0.6, 4.6, 10), "#22466E", "SmoothPlastic", nil, Pristav)
Sign(tabule, "Závod kolem ostrovů\nProjeď bránou Start a cíl", "Left", 0, "#FFE9B0", 110)

-- ── Maják a gravitace ──
local Majak = New("Model", { Name = "Maják" })
P("Základ", M + V(0, 0.6, 0), V(22, 2, 22), "#8C8B88", "Concrete", { Shape = "Cylinder" }, Majak)
for i, k in ipairs({ { 13, 14, "#F2F2EE" }, { 11.6, 12, "#D8402F" }, { 10.4, 12, "#F2F2EE" }, { 9.4, 10, "#D8402F" } }) do
	local y = ({ 8.6, 21.6, 33.6, 44.6 })[i]
	P("Věž", M + V(0, y, 0), V(k[1], k[2], k[1]), k[3], "SmoothPlastic", { Shape = "Cylinder" }, Majak)
end
P("Ochoz", M + V(0, 50, 0), V(15, 0.8, 15), "#3A3F47", "Metal", { Shape = "Cylinder" }, Majak)
local lampa = P("Lampa", M + V(0, 53.4, 0), V(6, 6, 6), "#FFE08A", "Neon", { Shape = "Cylinder" }, Majak)
New("PointLight", { Range = 60, Brightness = 2, Color = C("#FFD98A") }, lampa)
P("Kopule", M + V(0, 57, 0), V(8, 8, 8), "#D8402F", "SmoothPlastic", { Shape = "Ball" }, Majak)
local function Paka(dx, jmeno, hodnota, barva)
	local p = P(jmeno, M + V(dx, 4.6, 14.5), V(6, 6, 1), barva, "SmoothPlastic", nil, Majak)
	Sign(p, jmeno, "Back", 0, "#FFFFFF", 90)
	New("ClickDetector", { MaxDistance = 18 }, p)
	New("NumberValue", { Name = "Gravitace", Value = hodnota }, p)
end
Paka(-7, "Měsíc", 32.4, "#5B6C8F")
Paka(0, "Mars", 74.4, "#B4532E")
Paka(7, "Jupiter", 420, "#A9824A")
local stav = P("Stav", M + V(0, 9.4, 14.5), V(20, 2.6, 0.8), "#1E242C", "SmoothPlastic", nil, Majak)
Sign(stav, "Gravitace: Země", "Back", 0, "#7CFFB2", 140)
local balvany = P("Balvany", M + V(-16, 3.6, -6), V(1, 4, 7), "#5A4634", "Wood", nil, Majak)
Sign(balvany, "Pustit balvany!", "Right", 0, "#FFE9B0", 60)
New("ClickDetector", { MaxDistance = 16 }, balvany)

-- ── Vrak, korály, klády ──
do
	local x, z = -46, 292
	local c = CFrame.new(x, zem(x, z) + 3, z) * CFrame.Angles(0.12, 0.7, 0.38)
	local m = New("Model", { Name = "Vrak" })
	local function W(n, p, s, col, r) P(n, V(0, 0, 0), s, col, "Wood", { CFrame = c * CFrame.new(p) * (r or CFrame.new()) }, m) end
	W("Dno", V(0, 0, 0), V(12, 1.2, 38), "#5B4128")
	for i = -2, 2 do
		if i ~= 1 then W("Bok", V(6, 4, i * 7.6), V(0.8, 8, 6.4), i % 2 == 0 and "#6B4C2F" or "#5B4128", CFrame.Angles(0, 0, -0.25)) end
		if i ~= -1 then W("Bok", V(-6, 4, i * 7.6), V(0.8, 8, 6.4), i % 2 == 0 and "#5B4128" or "#6B4C2F", CFrame.Angles(0, 0, 0.25)) end
		W("Žebro", V(0, 1, i * 7.6 + 3.8), V(12, 1, 0.8), "#4A3420")
	end
	W("Paluba", V(0, 7.4, 13), V(13, 0.8, 11), "#6B4C2F")
	W("Stěžeň", V(0, 9, -4), V(1.4, 22, 1.4), "#4A3420", CFrame.Angles(0.3, 0, 0.5))
end
for i = 1, 34 do
	local x, z = math.random(-70, 90), math.random(226, 330)
	local y = zem(x, z)
	if y < -7 and math.abs(x) > 9 then
		local b = ({ "#FF6F91", "#FF9671", "#F9C74F", "#9B5DE5", "#43C6AC" })[math.random(1, 5)]
		local v = 2 + math.random() * 4
		if i % 3 == 0 then
			P("Korál", V(x, y + 0.6, z), V(v, v, v), b, "SmoothPlastic", { Shape = "Ball" }, Priroda)
		else
			for k = 0, 2 do
				P("Korál", V(x, y, z), V(0.8, v * 1.4, 0.8), b, "SmoothPlastic", { Shape = "Cylinder", CFrame = CFrame.new(x, y, z) * CFrame.Angles(0, k * 2.1 + i, 0) * CFrame.Angles(0.45, 0, 0) * CFrame.new(0, v * 0.6, 0) }, Priroda)
			end
		end
	end
end
for i, k in ipairs({ { -40, 236, 0.4 }, { -48, 250, 1.3 }, { 44, 246, 2.2 }, { 52, 262, 0.1 }, { 40, 280, 1 } }) do
	local l = P("Kláda", V(k[1], 1, k[2]), V(2.8, 13, 2.8), "#7B5432", "Wood", { Shape = "Cylinder", Anchored = false })
	l.CFrame = CFrame.new(k[1], 1, k[2]) * CFrame.Angles(0, k[3], 0) * CFrame.Angles(math.pi / 2, 0, 0)
end
for i, k in ipairs({ { 30, 236 }, { 34, 240 }, { -30, 262 } }) do
	P("Sud", V(k[1], 2, k[2]), V(3, 4, 3), "#A9774A", "Wood", { Shape = "Cylinder", Anchored = false, Density = 0.35 })
end

-- ── Perly ──
local Perly = New("Folder", { Name = "Perly" })
local mista = {
	{ -150, -150 }, { -70, -84 }, { 112, 0 }, { 140, -28 }, { -168, 28 }, { -140, 84 }, { 70, -126 }, { -98, 126 }, { 84, 98 }, { -20, -196 },
	{ -126, -364 }, { -100, -330 }, { 308, -266 }, { 290, -300 }, { 372, 14 }, { 352, -20 }, { -224, 290 }, { -190, 252 }, { 190, 350 }, { -398, 5 },
	{ 26, 252 }, { -46, 292 }, { 66, 300 }, { -70, 330 }, { 140, -232 }, { 262, 120 }, { -300, 150 }, { -262, -190 }, { 300, 200 }, { 80, -141 },
}
for i, k in ipairs(mista) do
	local y = zem(k[1], k[2])
	if i == 30 then y = 1.5 elseif i == 22 then y = y + 3 end
	local p = P("Perla " .. i, V(k[1], y + 3, k[2]), V(2.6, 2.6, 2.6), "#FBF3FF", "SmoothPlastic", { Shape = "Ball", CanCollide = false, Reflectance = 0.35 }, Perly)
	New("ParticleEmitter", { Style = "Sparkles", Color = C("#FFE6FF"), Rate = 7, Lifetime = 1.3, Speed = 3, ParticleSize = 0.6 }, p)
end
for i, k in ipairs({ { 76, 3, -156, "#7CF5FF" }, { 92, 2, -146, "#C38BFF" }, { 82, 17, -140, "#7CF5FF" }, { 71, 8, -143, "#FF9BE2" } }) do
	local q = P("Krystal", V(k[1], k[2], k[3]), V(1.6, 5.5, 1.6), k[4], "Neon", { CFrame = CFrame.new(k[1], k[2], k[3]) * CFrame.Angles(i, i * 2, 0.5) })
	New("PointLight", { Range = 22, Brightness = 1.4, Color = C(k[4]) }, q)
end
local vJeskyni = P("Jeskyně", V(82, 6, -146), V(20, 14, 20), "#FFFFFF", "Plastic", { Transparency = 1, CanCollide = false, CastShadow = false })

-- ── Nástroje ──
local lopata = New("Tool", { Name = "Lopata", ToolTip = "Klikni na zem a kopej. Poklady hledej pod křížky.", Cooldown = 0.35 }, Starter)
P("Handle", V(0, 0.8, 0), V(0.35, 4.6, 0.35), "#A9774A", "Wood", nil, lopata)
P("List", V(0, 3.6, 0), V(1.5, 1.9, 0.3), "#9AA3AE", "Metal", nil, lopata)
local dynamit = New("Tool", { Name = "Dynamit", ToolTip = "Hoď ho kliknutím a uteč", Cooldown = 5 }, Store)
P("Handle", V(0, 0.5, 0), V(0.8, 2.2, 0.8), "#D8402F", "SmoothPlastic", { Shape = "Cylinder" }, dynamit)

Scr("Ostrovy", SSS, [==[
local Players, RS = game:GetService("Players"), game:GetService("RunService")
local sklad, svetlo = game:GetService("ServerStorage"), game:GetService("Lighting")
local T, V, hex = workspace.Terrain, Vector3.new, Color3.fromHex
local hraci = {}

local function vsem(text) for _, p in ipairs(Players:GetPlayers()) do p:Notify(text) end end
local function koren(p) return p.Character and p.Character:FindFirstChild("HumanoidRootPart") end
local function mince(p, n)
	local v = p.leaderstats.Mince
	v.Value = v.Value + n
	p:SetData("mince", v.Value)
	if n > 0 then p:Popup("+" .. n) end
end
local function dalka(a, b) return V(a.X - b.X, 0, a.Z - b.Z).Magnitude end

-- ── Hráč ──
local function vybav(p)
	local h = hraci[p]
	local ch = p.Character
	if not h or not ch then return end
	if p:GetData("Ploutve") then ch:WaitForChild("Humanoid").WalkSpeed = 21 end
	if p:GetData("Dynamit") and not p.Backpack:FindFirstChild("Dynamit") then sklad.Dynamit:Clone().Parent = p.Backpack end
end
Players.PlayerAdded:Connect(function(p)
	local ls = Instance.new("Folder")
	ls.Name = "leaderstats"
	local nalezene, n = {}, 0
	for c in string.gmatch(p:GetData("perly") or "", "%d+") do nalezene[tonumber(c)] = true n = n + 1 end
	for _, k in ipairs({ { "Perly", n }, { "Mince", p:GetData("mince") or 0 } }) do
		local v = Instance.new("IntValue")
		v.Name = k[1]
		v.Value = k[2]
		v.Parent = ls
	end
	ls.Parent = p
	hraci[p] = { perly = nalezene, brana = 0, od = 0, hleda = p:GetData("Hledač perel") == true }
	p.CharacterAdded:Connect(function() wait(0.2) vybav(p) end)
	wait(1)
	vybav(p)
	if not p:GetData("uvod") then
		p:ShowPanel("uvod", "Vítej na Perlových ostrovech!", "Najdi všech 30 perel. Jsou na kopcích, na ostrůvcích i pod vodou.\nVe vodě plaveš: mezerník tě vynese nahoru, pohledem dolů se potopíš.\nLopatou kopej u červených křížků a k ostrůvkům dojeď člunem z mola.", "Jdu na to!")
	end
end)
Players.PlayerAdded:Connect(function(p)
	p.PanelClosed:Connect(function(id) if id == "uvod" then p:SetData("uvod", true) end end)
end)
Players.PlayerRemoving:Connect(function(p) hraci[p] = nil end)

-- ── Perly ──
local CELKEM = #workspace.Perly:GetChildren()
for i = 1, CELKEM do
	local perla = workspace.Perly["Perla " .. i]
	perla.Touched:Connect(function(hit)
		local p = Players:GetPlayerFromCharacter(hit.Parent)
		local h = p and hraci[p]
		if not h or h.perly[i] then return end
		h.perly[i] = true
		local s, n = {}, 0
		for k in pairs(h.perly) do table.insert(s, tostring(k)) n = n + 1 end
		p:SetData("perly", table.concat(s, ","))
		p.leaderstats.Perly.Value = n
		mince(p, 15)
		workspace:PlaySound("win", perla.Position)
		p:Notify("Našel jsi perlu! Máš " .. n .. " z " .. CELKEM .. ".")
		if n == 1 then p:AwardBadge("perla", "První perla", 10) end
		if n == 15 then p:AwardBadge("perly15", "Potápěč: 15 perel", 40) end
		if n == CELKEM then p:AwardBadge("perly30", "Lovec perel: všech 30", 120) end
	end)
end
workspace["Jeskyně"].Touched:Connect(function(hit)
	local p = Players:GetPlayerFromCharacter(hit.Parent)
	if p and hraci[p] and not hraci[p].jeskyne then
		hraci[p].jeskyne = true
		p:AwardBadge("jeskyne", "Podmořská jeskyně", 40)
	end
end)

-- ── Obchod ──
for _, z in ipairs(workspace.Obchod:GetChildren()) do
	local cena = z:FindFirstChild("Cena")
	if cena then
		z.ClickDetector.MouseClick:Connect(function(p)
			local h = hraci[p]
			if not h then return end
			if p:GetData(z.Name) then
				if z.Name == "Hledač perel" then
					h.hleda = not h.hleda
					if not h.hleda then p:PointAt() end
					p:Notify(h.hleda and "Hledač perel je zapnutý." or "Hledač perel je vypnutý.")
				else
					p:Notify("Tohle už máš.")
				end
			elseif p.leaderstats.Mince.Value < cena.Value then
				p:Notify("Chybí ti " .. (cena.Value - p.leaderstats.Mince.Value) .. " mincí.")
			else
				mince(p, -cena.Value)
				p:SetData(z.Name, true)
				if z.Name == "Hledač perel" then h.hleda = true end
				workspace:PlaySound("buy", z.Position)
				vybav(p)
			end
		end)
	end
end

-- ── Kopání: jámy se po čase samy zahojí ──
local jamy = {}
local chranene = { { V(0, 0, 184), 64 }, { V(60, 0, 40), 30 } }
local function chrani(pos)
	for _, c in ipairs(chranene) do if dalka(pos, c[1]) < c[2] then return true end end
	return false
end
local poklady = {}
local function jama(pos, r, cas) table.insert(jamy, { pos = pos, r = r, cas = time() + cas }) end
local function odkryte(p)
	for _, k in ipairs(poklady) do
		if k.truhla and T:GetMaterial(k.truhla.Position) == "Air" then
			local t = k.truhla
			k.truhla = nil
			if k.kriz then k.kriz:Destroy() k.kriz = nil end
			workspace:PlaySound("win", t.Position)
			local o = hraci[p]
			mince(p, 45)
			p:Notify("Vykopal jsi poklad!")
			if o then
				local n = (p:GetData("poklady") or 0) + 1
				p:SetData("poklady", n)
				if n == 1 then p:AwardBadge("poklad", "Kopáč: první poklad", 20) end
				if n == 10 then p:AwardBadge("poklad10", "Pirát: deset pokladů", 70) end
			end
			local e = Instance.new("ParticleEmitter")
			e.Style, e.Color, e.Rate, e.Lifetime, e.Speed, e.ParticleSize = "Sparkles", hex("#FFD34D"), 60, 1.2, 12, 0.8
			e.Parent = t
			delay(6, function() t:Destroy() k.cas = time() + 20 end)
		end
	end
end
local function lopata(tool)
	tool.Activated:Connect(function(cil)
		local p = Players:GetPlayerFromCharacter(tool.Parent)
		local r = p and koren(p)
		if not r or (cil - r.Position).Magnitude > 16 then return end
		if chrani(cil) then
			if T:GetMaterial(cil - V(0, 1.5, 0)) ~= "Air" then p:Notify("Tady se kopat nesmí.") end
			return
		end
		if not T:FillBall(cil, 4.6, "Air") then return end
		jama(cil, 7, 80)
		workspace:PlaySound("dig", cil)
		odkryte(p)
	end)
end
local function hlidej(kde) kde.ChildAdded:Connect(function(n) if n:IsA("Tool") and n.Name == "Lopata" and not n:FindFirstChild("Zapojeno") then local z = Instance.new("BoolValue") z.Name = "Zapojeno" z.Parent = n lopata(n) end end) end
Players.PlayerAdded:Connect(function(p) hlidej(p:WaitForChild("Backpack")) p.CharacterAdded:Connect(hlidej) if p.Character then hlidej(p.Character) end end)

local function hod(tool)
	tool.Activated:Connect(function(cil)
		local p = Players:GetPlayerFromCharacter(tool.Parent)
		local r = p and koren(p)
		if not r then return end
		local smer = (cil - r.Position).Unit
		local b = Instance.new("Part")
		b.Name, b.Shape, b.Size, b.Color = "Nálož", "Cylinder", V(1.2, 3, 1.2), hex("#D8402F")
		b.CFrame = CFrame.new(r.Position + smer * 3 + V(0, 1.5, 0))
		b.Velocity = smer * 55 + V(0, 26, 0)
		b.Parent = workspace
		for i = 1, 8 do
			b.Color = i % 2 == 0 and hex("#D8402F") or hex("#FFE08A")
			wait(0.3)
		end
		if not b.Parent then return end
		local kde = b.Position
		b:Destroy()
		if chrani(kde) then
			workspace:Explode(kde, 12, 50)
		else
			workspace:Explode(kde, 14, 80, true)
			jama(kde, 20, 60)
			odkryte(p)
		end
	end)
end
local function hlidejDynamit(kde) kde.ChildAdded:Connect(function(n) if n:IsA("Tool") and n.Name == "Dynamit" and not n:FindFirstChild("Zapojeno") then local z = Instance.new("BoolValue") z.Name = "Zapojeno" z.Parent = n hod(n) end end) end
Players.PlayerAdded:Connect(function(p) hlidejDynamit(p:WaitForChild("Backpack")) end)

spawn(function()
	while true do
		wait(1)
		for i = #jamy, 1, -1 do
			local j = jamy[i]
			if time() > j.cas then
				local volno = true
				for _, p in ipairs(Players:GetPlayers()) do
					local r = koren(p)
					if r and (r.Position - j.pos).Magnitude < j.r + 7 then volno = false end
				end
				if volno then
					T:Restore(j.pos, j.r)
					table.remove(jamy, i)
				else
					j.cas = time() + 5
				end
			end
		end
	end
end)

-- ── Poklady pod křížky ──
local schovky = { V(-126, 0, -350), V(-140, 0, -380), V(300, 0, -250), V(322, 0, -280), V(368, 0, 30), V(380, 0, -4), V(-240, 0, 300), V(-210, 0, 270), V(196, 0, 336), V(180, 0, 362), V(-150, 0, 20), V(120, 0, -60), V(-70, 0, -150), V(-110, 0, 100) }
local obsazene = {}
local function schovej(k)
	local i
	repeat i = math.random(1, #schovky) until not obsazene[i]
	if k.misto then obsazene[k.misto] = nil end
	k.misto, obsazene[i], k.cas = i, true, nil
	local s = schovky[i]
	local y = T:GetHeight(s.X, s.Z) or 5
	local t = Instance.new("Part")
	t.Name, t.Size, t.Color, t.Material, t.Anchored = "Truhla", V(4.4, 3, 3), hex("#C98A2B"), "Wood", true
	t.Position = V(s.X, y - 6.5, s.Z)
	t.Parent = workspace
	k.truhla = t
	local m = Instance.new("Model")
	m.Name = "Křížek"
	for a = -1, 1, 2 do
		local d = Instance.new("Part")
		d.Name, d.Size, d.Color, d.Anchored, d.CanCollide, d.Material = "Křížek", V(1.1, 0.5, 8), hex("#D8402F"), true, false, "SmoothPlastic"
		d.CFrame = CFrame.new(s.X, y + 0.4, s.Z) * CFrame.Angles(0, a * math.pi / 4, 0)
		d.Parent = m
	end
	m.Parent = workspace
	k.kriz = m
end
for i = 1, 5 do poklady[i] = {} schovej(poklady[i]) end
spawn(function()
	while true do
		wait(2)
		for _, k in ipairs(poklady) do if k.cas and time() > k.cas then schovej(k) end end
	end
end)

-- ── Co plave ──
local tlacitko, dalsi = workspace.Vztlak["Shodit bedny"], 0
tlacitko.ClickDetector.MouseClick:Connect(function(p)
	if time() < dalsi then p:Notify("Počkej, až bedny doplavou.") return end
	dalsi = time() + 22
	workspace:PlaySound("click", tlacitko.Position)
	for i, k in ipairs({ { "Dřevo", "Wood", "#A9774A" }, { "Led", "Ice", "#BFE6F7" }, { "Plast", "Plastic", "#F0B52B" }, { "Kov", "Metal", "#8E96A0" }, { "Skála", "Rock", "#7E8086" }, { "Cihly", "Brick", "#B4533A" } }) do
		local b = Instance.new("Part")
		b.Name, b.Material, b.Color, b.Size = "Bedna", k[2], hex(k[3]), V(3.6, 3.6, 3.6)
		b.Position = V(28 + (i - 1) % 3 * 7, 14 + i * 1.5, 222 + (i > 3 and 8 or 0))
		local g = Instance.new("BillboardGui")
		g.Text, g.TextSize, g.Offset, g.MaxDistance = k[1], 18, V(0, 3.4, 0), 90
		g.Parent = b
		b.Parent = workspace
		delay(20, function() b:Destroy() end)
		wait(0.25)
	end
end)

-- ── Čluny ──
local cluny = {}
for _, m in ipairs(workspace["Čluny"]:GetChildren()) do
	local a = { m = m, sedadla = {}, doma = {}, od = 0 }
	for _, d in ipairs(m:GetDescendants()) do
		if d:IsA("Part") or d:IsA("Seat") or d:IsA("VehicleSeat") then a.doma[d] = d.CFrame end
		if d:IsA("Seat") or d:IsA("VehicleSeat") then table.insert(a.sedadla, d) end
	end
	table.insert(cluny, a)
	m.ClickDetector.MouseClick:Connect(function(p)
		if p:GetSeat() then return end
		if not m["Řidič"]:Sit(p) and not m.Spolujezdec:Sit(p) and not m.Vzadu:Sit(p) then p:Notify("V tomhle člunu už není místo.") end
	end)
	m["Řidič"].Occupied:Connect(function(p) m["Řidič"].MaxSpeed = p:GetData("Silnější motor") and 78 or 58 end)
end
local function prazdny(a)
	for _, s in ipairs(a.sedadla) do if s.Occupant then return false end end
	return true
end
local function domu(a)
	for d, c in pairs(a.doma) do d.CFrame = c end
	a.od = 0
end
local function venku(a) return dalka(a.m["Řidič"].Position, a.doma[a.m["Řidič"]].Position) > 6 end
workspace["Přístav"]["Vrátit čluny"].ClickDetector.MouseClick:Connect(function(p)
	local n = 0
	for _, a in ipairs(cluny) do if prazdny(a) and venku(a) then domu(a) n = n + 1 end end
	p:Notify(n > 0 and "Čluny jsou zpátky u mola." or "Všechny volné čluny už jsou u mola.")
end)

-- ── Závod ──
local branky, rekord = {}, nil
for i = 1, #workspace["Závod"]:GetChildren() do branky[i] = workspace["Závod"]["Branka " .. i]["Střed"].Position end
local napis = workspace["Přístav"]["Tabule závodu"].SurfaceGui
local function cas(s) return string.format("%d:%04.1f", s // 60, s % 60) end
local function krok(p, h)
	local s = p:GetSeat()
	local ridi = s and s:IsA("VehicleSeat")
	if not ridi then
		if h.brana > 0 then
			h.brana = 0
			p:PointAt()
			p:Notify("Závod skončil, vystoupil jsi z člunu.")
		end
		return
	end
	local cil = h.brana == 0 and 1 or h.brana
	local d = dalka(s.Position, branky[cil])
	-- Po dojetí začne nový závod, až člun od brány odjede.
	if h.dojel and d > 60 then h.dojel = false end
	if d > 21 or h.dojel then return end
	if h.brana == 0 then
		h.od, h.brana = time(), 2
		workspace:PlaySound("alarm", s.Position)
		p:Notify("Závod začal! Jeď za šipkou.")
	elseif h.brana == 1 then
		local t = time() - h.od
		h.brana, h.dojel = 0, true
		p:PointAt()
		local prvni, nejlepsi = not p:GetData("zavod"), p:GetData("zavod")
		if prvni or t < nejlepsi then p:SetData("zavod", t) end
		mince(p, prvni and 80 or 40)
		workspace:PlaySound("win", s.Position)
		p:Notify("Cíl! Tvůj čas je " .. cas(t) .. ".")
		if prvni then p:AwardBadge("zavod", "Kapitán: dokončený závod", 40) end
		if not rekord or t < rekord then
			rekord = t
			napis.Text = "Nejrychlejší kapitán\n" .. p.Name .. "  " .. cas(t)
		end
		return
	else
		workspace:PlaySound("checkpoint", s.Position)
		h.brana = h.brana == #branky and 1 or h.brana + 1
	end
	p:PointAt(branky[h.brana] + V(0, 6, 0), h.brana == 1 and "Cíl" or "Branka " .. h.brana)
end
spawn(function()
	local n = 0
	while true do
		wait(0.1)
		n = n + 1
		for p, h in pairs(hraci) do
			krok(p, h)
			-- šipka k nejbližší nenalezené perle
			if n % 10 == 0 and h.hleda and h.brana == 0 then
				local r, nej, kde = koren(p), 1e9, nil
				for i = 1, CELKEM do
					local q = workspace.Perly["Perla " .. i].Position
					local d = r and not h.perly[i] and (q - r.Position).Magnitude or 1e9
					if d < nej then nej, kde = d, q end
				end
				if kde then p:PointAt(kde, "Perla") else p:PointAt() h.hleda = false end
			end
		end
		if n % 20 == 0 then
			for _, a in ipairs(cluny) do
				if prazdny(a) and venku(a) then
					a.od = a.od == 0 and time() or a.od
					if time() - a.od > 90 then domu(a) end
				else
					a.od = 0
				end
			end
		end
	end
end)

-- ── Gravitace ──
local ZEME = workspace.Gravity
local panel = workspace["Maják"].Stav.SurfaceGui
local meni = false
for _, k in ipairs(workspace["Maják"]:GetChildren()) do
	local g = k:FindFirstChild("Gravitace")
	if g then
		k.ClickDetector.MouseClick:Connect(function(p)
			if meni then p:Notify("Gravitace se právě mění, počkej chvíli.") return end
			meni = true
			workspace.Gravity = g.Value
			workspace:PlaySound("alarm", k.Position)
			vsem("Gravitace: " .. k.Name)
			p:AwardBadge("majak", "Strážce majáku", 20)
			for s = 40, 1, -1 do
				panel.Text = "Gravitace: " .. k.Name .. " " .. s .. " s"
				wait(1)
			end
			workspace.Gravity = ZEME
			panel.Text = "Gravitace: Země"
			vsem("Gravitace: Země")
			wait(3)
			meni = false
		end)
	end
end
local balvany, volne = workspace["Maják"].Balvany, 0
balvany.ClickDetector.MouseClick:Connect(function(p)
	if time() < volne then p:Notify("Balvany se teprve chystají.") return end
	volne = time() + 20
	workspace:PlaySound("boom", balvany.Position)
	for i = 1, 6 do
		local b = Instance.new("Part")
		local v = 4 + math.random() * 4
		b.Name, b.Shape, b.Material, b.Color, b.Size = "Balvan", "Ball", "Rock", hex("#7E8086"), V(v, v, v)
		b.Position = V(30 - i % 3 * 6, 92 + i * 3, 24 - i * 3)
		b.Velocity = V(-28, 0, -8 + i * 3)
		b.Parent = workspace
		delay(18, function() b:Destroy() end)
		wait(0.2)
	end
end)

-- ── Bouře ──
local KLID, MLHA, MRAKY = T.WaveSize, svetlo.FogEnd, svetlo.Clouds
local function pocasi(k)
	T.WaveSize = KLID + (3 - KLID) * k
	svetlo.FogEnd = MLHA + (900 - MLHA) * k
	svetlo.Clouds = MRAKY + (1 - MRAKY) * k
end
local plaz = { V(-140, 0, 182), V(-98, 0, 190), V(-196, 0, 60), V(-182, 0, 70), V(-182, 0, 84), V(182, 0, 28), V(196, 0, 0), V(182, 0, 56), V(154, 0, -70), V(168, 0, -56), V(-196, 0, -84), V(-168, 0, -112) }
spawn(function()
	while true do
		wait(170)
		vsem("Blíží se bouře! Moře se zvedá.")
		svetlo.Weather = "Storm"
		for i = 1, 40 do pocasi(i / 40) wait(0.2) end
		wait(40)
		for i = 39, 0, -1 do pocasi(i / 40) wait(0.2) end
		vsem("Bouře přešla a na pláže vyplavila mušle.")
		svetlo.Weather = "Clear"
		for _, m in ipairs(plaz) do
			local y = T:GetHeight(m.X, m.Z)
			if y then
				local s = Instance.new("Part")
				s.Name, s.Shape, s.Size, s.Color, s.Anchored, s.CanCollide = "Mušle", "Ball", V(1.8, 1.8, 1.8), hex("#FFB7C9"), true, false
				s.Position = V(m.X, math.max(y, -1) + 1, m.Z)
				local hotovo = false
				s.Touched:Connect(function(hit)
					local p = Players:GetPlayerFromCharacter(hit.Parent)
					if not p or hotovo then return end
					hotovo = true
					mince(p, 10)
					workspace:PlaySound("coin", s.Position)
					s:Destroy()
				end)
				s.Parent = workspace
				delay(100, function() if s.Parent then s:Destroy() end end)
			end
		end
	end
end)
]==])
