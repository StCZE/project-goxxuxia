game:Describe{
	title = "Náměstí Goxxuxia", creator = "Goxxuxia", genre = "Setkávání", maxPlayers = 20,
	description = "Místo, kde to všechno začíná. Sbírej mince, zahraj si fotbal, skoč na trampolínu nebo vylez na vyhlídku.",
	camFrom = V(66, 34, 74), camTo = V(-6, 6, -8),
}
Light.ClockTime = 14.5
Light.DayLength = 20
Light.WeatherMinutes = 4
Light.WeatherPower = 0.6
Light.Wind = V(6, 0, 3)

P("Tráva", V(0, -2, 0), V(260, 4, 260), "#6DB554", "Grass")
P("Dlažba", V(0, 0.05, 0), V(76, 0.3, 76), "#D9CDB8", "Concrete", { Shape = "Cylinder" })
for i, r in ipairs({ 0, 90 }) do
	P("Cesta", V(0, 0.02, 0), V(12, 0.24, 240), "#CBBEA6", "Concrete", { Rotation = V(0, r, 0) })
end
-- okraj mapy
for _, d in ipairs({ { 0, -131, 264, 2 }, { 0, 131, 264, 2 }, { -131, 0, 2, 260 }, { 131, 0, 2, 260 } }) do
	P("Plot", V(d[1], 2, d[2]), V(d[3], 4, d[4]), "#8A6038", "Wood")
end

-- fontána
local f = New("Model", { Name = "Fontána" })
P("Bazén", V(0, 0.9, 0), V(22, 1.8, 22), "#B9B4AA", "Slate", { Shape = "Cylinder" }, f)
P("Voda", V(0, 1.85, 0), V(20, 0.3, 20), "#4DB6E8", "Water", { Shape = "Cylinder", CanCollide = false, Transparency = 0.25 }, f)
P("Pilíř", V(0, 3.6, 0), V(3, 5, 3), "#B9B4AA", "Slate", { Shape = "Cylinder" }, f)
P("Mísa", V(0, 6.2, 0), V(9, 0.8, 9), "#B9B4AA", "Slate", { Shape = "Cylinder" }, f)
local gem = P("Kostka", V(0, 10, 0), V(3.2, 3.2, 3.2), "#FF8A1F", "Neon", { Rotation = V(35, 45, 0) }, f)
New("PointLight", { Color = C("#FF9A3D"), Range = 30, Brightness = 1.5 }, gem)
New("ParticleEmitter", { Style = "Sparkles", Color = C("#8FD9FF"), Rate = 30, Lifetime = 1.4, Speed = 8, ParticleSize = 0.7 }, f:FindFirstChild("Mísa"))
Scr("Otáčení", gem, [[
local kostka = script.Parent
local zaklad = kostka.Position
local rs = game:GetService("RunService")
while true do
	rs.Heartbeat:Wait()
	kostka.CFrame = CFrame.new(zaklad + Vector3.new(0, math.sin(time() * 2) * 0.6, 0)) * CFrame.Angles(0, time(), 0) * CFrame.Angles(math.rad(35), 0, math.rad(45))
end
]])

local spawn1 = New("SpawnLocation", { Name = "Start", Size = V(14, 0.6, 14), Color = C("#3D7BE0") })
spawn1.CFrame = CFrame.new(V(0, 0.5, 30), V(0, 0.5, 0))
local uvitani = P("Cedule", V(-13, 4, 30), V(1, 5, 9), "#2B4C8C", "SmoothPlastic")
Label(uvitani, "Vítej na náměstí!", 26, V(0, 4, 0), 70)

for i = 0, 7 do
	local a = i * math.pi / 4 + math.pi / 8
	local l = Lamp(math.cos(a) * 36, math.sin(a) * 36)["Světlo"]
	l.Material, l.Color, l.PointLight.Brightness = "Glass", C("#E9E4D6"), 0
end
Scr("Lampy", SSS, [[
-- Večer se lampy jedna po druhé rozsvítí, ráno zase zhasnou.
local L = game:GetService("Lighting")
local function lampy(sviti)
	workspace["Ptáci"].Playing = not sviti
	workspace["Cvrčci"].Playing = sviti
	for _, m in ipairs(workspace:GetChildren()) do
		if m.Name == "Lampa" then
			local s = m["Světlo"]
			s.Material = sviti and "Neon" or "Glass"
			s.Color = Color3.fromHex(sviti and "#FFE9B0" or "#E9E4D6")
			s.PointLight.Range = 34
			s.PointLight.Brightness = sviti and 1.7 or 0
			wait(0.15)
		end
	end
end
L.Sunset:Connect(function() lampy(true) end)
L.Sunrise:Connect(function() lampy(false) end)
if L.ClockTime < 6 or L.ClockTime >= 18 then lampy(true) end
]])
Bench(-16, 17, 40) Bench(16, 17, -40) Bench(-16, -17, 140) Bench(16, -17, 220)
for _, t in ipairs({ { -60, 58, 1.2 }, { -88, 40, 1 }, { -44, 92, 1.3 }, { -108, 98, 1.1 }, { 60, 100, 1.2 }, { 108, 60, 1 }, { 112, 112, 1.3 },
	{ -112, -30, 1.1 }, { -60, -112, 1.2 }, { -110, -108, 1.3 }, { 18, -112, 1 }, { 116, -20, 1.1 }, { 24, 70, 1 }, { -24, 116, 1.1 }, { -28, 62, 0.9 } }) do
	Tree(t[1], t[2], t[3])
end

-- zvuky: voda je slyšet u fontány, ptáci ve dne, cvrčci po setmění
Loop("Hudba", "music_town", 0.3)
Loop("Voda", "fountain", 0.7, 110, f["Bazén"])
Loop("Ptáci", "birds", 0.22)
Loop("Cvrčci", "crickets", 0.22).Playing = false

-- domky
local function House(x, z, r, wall, roof, name)
	local m = New("Model", { Name = name })
	local c = CFrame.new(x, 0, z) * CFrame.Angles(0, rad(r), 0)
	local function W(n, p, s, col, mat, e)
		local q = P(n, V(0, 0, 0), s, col, mat, e, m)
		q.CFrame = c * CFrame.new(p)
		return q
	end
	W("Podlaha", V(0, 0.3, 0), V(28, 0.6, 22), "#9A7048", "Wood")
	W("Zeď", V(0, 6.5, -10.5), V(28, 12, 1), wall, "Brick")
	W("Zeď", V(-13.5, 6.5, 0), V(1, 12, 20), wall, "Brick")
	W("Zeď", V(13.5, 3, 0), V(1, 5, 20), wall, "Brick")
	W("Zeď", V(13.5, 11, 0), V(1, 3, 20), wall, "Brick")
	W("Sklo", V(13.5, 7.5, 0), V(0.3, 4, 20), "#BFE6F7", "Glass", { Transparency = 0.55 })
	W("Zeď", V(-8.5, 6.5, 10.5), V(11, 12, 1), wall, "Brick")
	W("Zeď", V(8.5, 6.5, 10.5), V(11, 12, 1), wall, "Brick")
	W("Překlad", V(0, 10.5, 10.5), V(6, 4, 1), wall, "Brick")
	W("Strop", V(0, 12.8, 0), V(30, 0.6, 24), "#E8E0D0", "Concrete")
	for s = -1, 1, 2 do
		local w = W("Střecha", V(0, 0, 0), V(30, 7, 12), roof, "Slate", { Shape = "Wedge" })
		w.CFrame = c * CFrame.new(0, 16.6, s * 6) * CFrame.Angles(0, s > 0 and math.pi or 0, 0)
	end
	local l = W("Lampička", V(0, 11.8, 0), V(2, 0.6, 2), "#FFF1C9", "Neon")
	New("PointLight", { Range = 24, Brightness = 1.2 }, l)
	W("Stůl", V(-6, 2.6, -5), V(6, 0.5, 4), "#B98350", "Wood")
	W("Noha", V(-6, 1.4, -5), V(1, 2, 1), "#7A5230", "Wood")
	return m, c
end
local obchod, oc = House(-78, -2, 90, "#D98E5B", "#7B3B34", "Půjčovna")
House(-74, -70, 60, "#E3C878", "#4D5B73", "Domek")

-- půjčovna nástrojů
local function Stand(x, z, tool, text, color)
	local p = P("Podstavec", V(x, 1.3, z), V(5, 1.4, 5), color, "SmoothPlastic", { Shape = "Cylinder" })
	New("StringValue", { Name = "Nástroj", Value = tool }, p)
	Label(p, text, 20, V(0, 4, 0), 50)
	New("ParticleEmitter", { Style = "Sparkles", Color = C(color), Rate = 10, Lifetime = 1, Speed = 3, ParticleSize = 0.6 }, p)
end
Stand(-56, 8, "Bomba", "Bomba", "#444B57")
Stand(-56, -2, "Kladivo", "Gravitační kladivo", "#8B5CC7")
Stand(-56, -12, "Boty", "Rychloboty (15 s)", "#2FA36B")

local bomba = New("Tool", { Name = "Bomba", ToolTip = "Hoď ji kliknutím", Cooldown = 1.2 }, Store)
P("Handle", V(0, 0.4, -0.3), V(1.6, 1.6, 1.6), "#2A2D33", "SmoothPlastic", { Shape = "Ball" }, bomba)
P("Knot", V(0, 1.4, -0.3), V(0.25, 0.6, 0.25), "#D8B26A", "Wood", nil, bomba)
Scr("Házení", bomba, [[
local tool = script.Parent
tool.Activated:Connect(function(cil)
	local root = tool.Parent:FindFirstChild("HumanoidRootPart")
	if not root then return end
	local smer = (cil - root.Position).Unit
	local b = Instance.new("Part")
	b.Name = "Bomba"
	b.Shape = "Ball"
	b.Size = Vector3.new(2, 2, 2)
	b.Color = Color3.fromHex("#2A2D33")
	b.CFrame = CFrame.new(root.Position + smer * 3 + Vector3.new(0, 1.5, 0))
	b.Velocity = smer * 65 + Vector3.new(0, 30, 0)
	b.Parent = workspace
	for i = 1, 6 do
		b.Color = i % 2 == 0 and Color3.fromHex("#2A2D33") or Color3.fromHex("#E23B2E")
		wait(0.3)
	end
	if b.Parent then
		workspace:Explode(b.Position, 16, 85)
		b:Destroy()
	end
end)
]])
local kladivo = New("Tool", { Name = "Kladivo", ToolTip = "Odpálí tě do vzduchu", Cooldown = 1 }, Store)
P("Handle", V(0, 0.6, 0), V(0.4, 4, 0.4), "#A9703C", "Wood", nil, kladivo)
P("Hlavice", V(0, 2.8, 0), V(1.4, 1.4, 2.8), "#8B5CC7", "Neon", nil, kladivo)
Scr("Skok", kladivo, [[
local tool = script.Parent
tool.Activated:Connect(function(cil)
	local ch = tool.Parent
	local root, hum = ch:FindFirstChild("HumanoidRootPart"), ch:FindFirstChild("Humanoid")
	if not root or not hum then return end
	local s = cil - root.Position
	s = Vector3.new(s.X, 0, s.Z).Unit
	hum:Launch(s * 45 + Vector3.new(0, 85, 0))
	workspace:PlaySound("spring", root.Position)
end)
]])
Scr("Půjčovna", SSS, [[
local Players = game:GetService("Players")
local sklad = game:GetService("ServerStorage")
local pauza = {}
for _, p in ipairs(workspace:GetChildren()) do
	if p.Name == "Podstavec" then
		local co = p["Nástroj"].Value
		p.Touched:Connect(function(hit)
			local hrac = Players:GetPlayerFromCharacter(hit.Parent)
			if not hrac or pauza[hrac] then return end
			pauza[hrac] = true
			delay(1, function() pauza[hrac] = nil end)
			if co == "Boty" then
				local h = hit.Parent.Humanoid
				h.WalkSpeed = 34
				hrac:Notify("Rychloboty nazuty!")
				workspace:PlaySound("buy", p.Position)
				delay(15, function() if h.Parent then h.WalkSpeed = 16 end end)
			elseif not hrac.Backpack:FindFirstChild(co) and not hit.Parent:FindFirstChild(co) then
				sklad[co]:Clone().Parent = hrac.Backpack
				hrac:Notify("Máš nový nástroj: " .. co)
				workspace:PlaySound("buy", p.Position)
			end
		end)
	end
end
]])

-- hřiště
local hx, hz = 72, 24
P("Hřiště", V(hx, 0.05, hz), V(56, 0.3, 84), "#58A544", "Grass")
for _, l in ipairs({ { 0, 0, 54, 0.8 }, { 0, 41, 54, 0.8 }, { 0, -41, 54, 0.8 }, { 27, 0, 0.8, 82.8 }, { -27, 0, 0.8, 82.8 } }) do
	P("Čára", V(hx + l[1], 0.12, hz + l[2]), V(l[3], 0.3, l[4]), "#FFFFFF", "SmoothPlastic")
end
for s = -1, 1, 2 do
	local z = hz + s * 41
	P("Tyč", V(hx - 9, 4, z), V(0.8, 8, 0.8), "#FFFFFF", "SmoothPlastic", { Shape = "Cylinder" })
	P("Tyč", V(hx + 9, 4, z), V(0.8, 8, 0.8), "#FFFFFF", "SmoothPlastic", { Shape = "Cylinder" })
	P("Břevno", V(hx, 8, z), V(18.8, 0.8, 0.8), "#FFFFFF", "SmoothPlastic")
	P("Síť", V(hx, 4, z + s * 5), V(18, 8, 0.3), "#E8EEF4", "Glass", { Transparency = 0.6 })
	P("Gól", V(hx, 4, z + s * 2.6), V(17, 7.6, 3), "#FFFFFF", "Glass", { Transparency = 1, CanCollide = false, CastShadow = false })
end
local mic = P("Míč", V(hx, 6, hz), V(4.4, 4.4, 4.4), "#FFFFFF", "SmoothPlastic", { Shape = "Ball", Anchored = false, Elasticity = 0.75, Friction = 0.4 })
Scr("Fotbal", mic, [[
local mic = script.Parent
local start = mic.Position
local cekam = false
local function zpet()
	mic.CFrame = CFrame.new(start)
	mic.Velocity = Vector3.new(0, 0, 0)
end
for _, g in ipairs(workspace:GetChildren()) do
	if g.Name == "Gól" then
		g.Touched:Connect(function(hit)
			if hit ~= mic or cekam then return end
			cekam = true
			workspace:PlaySound("win", mic.Position)
			local n = Instance.new("Hint", workspace)
			n.Text = "GÓÓÓL!"
			wait(2.5)
			n:Destroy()
			zpet()
			cekam = false
		end)
	end
end
while true do
	wait(2)
	if (mic.Position - start).Magnitude > 75 or mic.Position.Y < -5 then zpet() end
end
]])

-- trampolíny
for i, t in ipairs({ { 30, -58, 1 }, { 44, -66, 1.15 }, { 58, -58, 1.35 } }) do
	P("Rám", V(t[1], 0.6, t[2]), V(12, 1.2, 12), "#2B4C8C", "Metal", { Shape = "Cylinder" })
	P("Trampolína", V(t[1], 1.3, t[2]), V(10, 0.4, 10), "#F2574B", "Neon", { Shape = "Cylinder", Elasticity = t[3] })
end

-- vyhlídka
local tx, tz = -8, -78
for _, c in ipairs({ { -7, -7 }, { 7, -7 }, { -7, 7 }, { 7, 7 } }) do
	P("Sloup", V(tx + c[1], 20, tz + c[2]), V(2, 40, 2), "#8A6038", "Wood")
end
for y = 13, 26, 13 do
	P("Vzpěra", V(tx, y, tz - 7), V(14, 1, 1), "#8A6038", "Wood")
	P("Vzpěra", V(tx - 7, y, tz), V(1, 1, 14), "#8A6038", "Wood")
	P("Vzpěra", V(tx + 7, y, tz), V(1, 1, 14), "#8A6038", "Wood")
end
local plos = P("Vyhlídka", V(tx, 40.5, tz), V(20, 1, 20), "#B98350", "Wood")
New("TrussPart", { Name = "Žebřík", Size = V(2, 41, 2), CFrame = CFrame.new(tx, 20.5, tz + 11) })
for _, d in ipairs({ { 0, -9.6, 20, 0.6 }, { -9.6, 0, 0.6, 20 }, { 9.6, 0, 0.6, 20 }, { -6, 9.6, 7, 0.6 }, { 6, 9.6, 7, 0.6 } }) do
	P("Zábradlí", V(tx + d[1], 42.5, tz + d[2]), V(d[3], 3, d[4]), "#8A6038", "Wood")
end
Label(plos, "Vyhlídka", 24, V(0, 8, 0), 160)
-- skluzavka
P("Skluzavka", V(0, 0, 0), V(8, 1, 62), "#F2B632", "Ice", { CFrame = CFrame.new(V(tx - 32, 21, tz)) * CFrame.Angles(0, rad(90), 0) * CFrame.Angles(rad(40), 0, 0), Velocity = V(-30, -20, 0) })
Scr("Odznak", plos, [[
local Players = game:GetService("Players")
script.Parent.Touched:Connect(function(hit)
	local p = Players:GetPlayerFromCharacter(hit.Parent)
	if p then p:AwardBadge("vyhlidka", "Nad mraky: vylezl jsi na vyhlídku", 25) end
end)
]])

-- disko
local dx, dz = 84, -84
for i = 0, 5 do
	for j = 0, 5 do
		P("Dlaždice", V(dx + i * 6 - 15, 0.3, dz + j * 6 - 15), V(5.8, 0.6, 5.8), "#5566EE", "Neon", { CastShadow = false })
	end
end
for s = -1, 1, 2 do
	P("Repro", V(dx + s * 14, 4, dz - 21), V(5, 8, 4), "#22252B", "SmoothPlastic")
	P("Membrána", V(dx + s * 14, 5, dz - 18.9), V(3, 3, 3), "#454B55", "Metal", { Shape = "Ball" })
end
Label(P("Pult", V(dx, 2, dz - 20), V(12, 4, 3), "#333844", "SmoothPlastic"), "Disko", 26, V(0, 6, 0), 90)
Scr("Disko", SSS, [[
local d = {}
for _, p in ipairs(workspace:GetChildren()) do
	if p.Name == "Dlaždice" then table.insert(d, p) end
end
while true do
	local f = math.random()
	for i, p in ipairs(d) do
		p.Color = Color3.fromHSV((f + (i * 7 % 36) / 36) % 1, 0.75, 1)
	end
	wait(0.7)
end
]])

-- mince
Scr("Mince", SSS, [[
local Players = game:GetService("Players")
local function novaMince()
	local m = Instance.new("Part")
	m.Name = "Mince"
	m.Shape = "Cylinder"
	m.Size = Vector3.new(2.4, 0.4, 2.4)
	m.Color = Color3.fromHex("#FFC93C")
	m.Material = "Metal"
	m.Reflectance = 0.2
	m.Anchored = true
	m.CanCollide = false
	local x, z
	repeat
		x, z = math.random(-118, 118), math.random(-118, 118)
		local n = workspace:Raycast(Vector3.new(x, 60, z), Vector3.new(0, -100, 0))
	until n and n.Position.Y < 1
	m.CFrame = CFrame.new(x, 2.4, z) * CFrame.Angles(math.rad(90), 0, math.random() * 6)
	m.Parent = workspace
	local hotovo = false
	m.Touched:Connect(function(hit)
		local p = Players:GetPlayerFromCharacter(hit.Parent)
		if not p or hotovo then return end
		hotovo = true
		local v = p.leaderstats.Mince
		v.Value = v.Value + 1
		p:SetData("mince", v.Value)
		workspace:PlaySound("coin", m.Position)
		if v.Value == 10 then p:AwardBadge("sberatel", "Sběratel: 10 mincí na náměstí", 20) end
		m:Destroy()
		wait(4)
		novaMince()
	end)
end
Players.PlayerAdded:Connect(function(p)
	local ls = Instance.new("Folder")
	ls.Name = "leaderstats"
	local v = Instance.new("IntValue")
	v.Name = "Mince"
	v.Value = p:GetData("mince") or 0
	v.Parent = ls
	ls.Parent = p
end)
for i = 1, 40 do novaMince() end
]])
