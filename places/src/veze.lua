game:Describe{
	title = "Lávová dráha", creator = "Goxxuxia", genre = "Překážky", maxPlayers = 16,
	description = "Dvanáct stupňů nad rozpálenou lávou: trámy, mizející plošiny, skleněný most i rotující ramena. Postup se ukládá.",
	camFrom = V(46, 38, 34), camTo = V(0, 4, -44),
}
Light.ClockTime = 17.2
Light.FogColor = C("#F2C9A4")
Light.SkyHorizon = C("#F7C590")
Light.SkyTop = C("#4A6FB5")
Light.FogEnd = 700
workspace.FallHeight = -40
Loop("Hudba", "music_climb", 0.28)
Loop("Praskání", "fire", 0.12)

local colors = { "#4FA3E0", "#52B788", "#F2B632", "#EF6F53", "#9B6BD3", "#2FA6A0" }
local stage = 0
local cur = V(0, 0, 0)
local function col() return colors[(stage - 1) % #colors + 1] end
local function Check(pos)
	stage = stage + 1
	local s = New("SpawnLocation", { Name = "Stupeň" .. stage, Size = V(12, 1, 12), Color = C(col()), Studs = true, Enabled = stage == 1 })
	s.CFrame = CFrame.new(pos)
	New("IntValue", { Name = "Číslo", Value = stage }, s)
	Label(s, tostring(stage), 30, V(0, 7, 0), 120)
	P("Lem", pos + V(0, -0.8, 0), V(13, 0.8, 13), "#3A3F47", "Metal")
	cur = pos
end
local function B(off, size, color, mat, extra) return P("Díl", cur + off, size, color or col(), mat, extra) end
local function Lava(off, size, extra) return P("Láva", cur + off, size, "#FF5A1F", "Lava", extra) end

-- 1: jednoduché skoky
Check(V(0, 0, 0))
for i = 0, 3 do B(V(0, 0, -13.5 - i * 9.5), V(5, 1, 5)) end
-- 2: trám
Check(cur + V(0, 0, -55))
B(V(0, 0, -16), V(1.6, 1, 20)) B(V(5, 0, -26), V(11.6, 1, 1.6)) B(V(10, 0, -37), V(1.6, 1, 22))
-- 3: schody do výšky
Check(cur + V(10, 0, -54))
for i = 0, 5 do B(V(i % 2 == 0 and -4 or 4, 3 + i * 4, -11 - i * 5.5), V(6, 1, 5)) end
-- 4: lávové pruhy
Check(cur + V(0, 27, -52))
B(V(0, 0, -32), V(10, 1, 52), "#5A6270", "Slate")
for i = 0, 5 do Lava(V(0, 0.65, -12 - i * 8), V(10, 0.6, i > 3 and 3.4 or 2.4)) end
-- 5: žebřík
Check(cur + V(0, 0, -64))
B(V(0, 14, -14), V(14, 28, 4), "#7D5A46", "Brick")
New("TrussPart", { Name = "Žebřík", Size = V(2, 28, 2), CFrame = CFrame.new(cur + V(-3, 14.5, -11)) })
Lava(V(0, 12, -11.6), V(3, 3, 1)) Lava(V(3, 20, -11.6), V(5, 2, 1))
-- 6: mizející plošiny
Check(cur + V(0, 28, -22))
for i = 0, 4 do
	P("Mizející", cur + V(math.sin(i * 1.7) * 5, 0, -14 - i * 10), V(6, 1, 6), "#F6E27A", "Neon")
end
-- 7: jezdící plošiny
Check(cur + V(0, 0, -68))
for i = 0, 2 do
	local p = B(V(0, 0, -15 - i * 13), V(7, 1, 7), "#DDE3EA", "Metal")
	p.Name = "Jezdící"
	New("NumberValue", { Name = "Fáze", Value = i * 2.1 }, p)
end
-- 8: pás proti směru
Check(cur + V(0, 0, -56))
local pas = B(V(0, 0, -31), V(8, 1, 50), "#343A44", "Metal")
pas.Velocity = V(0, 0, 9)
Label(pas, "Běž!", 24, V(0, 5, 20), 60)
for i = 0, 4 do Lava(V(i % 2 == 0 and -2 or 2, 1.6, -14 - i * 9), V(4, 2.4, 1)) end
-- 9: trampolína
Check(cur + V(0, 0, -62))
P("Trampolína", cur + V(0, 0, -12), V(9, 1, 9), "#F2574B", "Neon", { Elasticity = 1.25 })
B(V(0, 13, -24), V(18, 27, 3), "#7D5A46", "Brick")
-- 10: rotující ramena
Check(cur + V(0, 27, -31))
for i = 0, 2 do
	local z = -17 - i * 20
	B(V(0, 0, z), V(18, 1, 18), "#5A6270", "Slate", { Shape = "Cylinder" })
	B(V(0, 1.5, z), V(2, 3, 2), "#3A3F47", "Metal", { Shape = "Cylinder" })
	local r = Lava(V(0, 1.7, z), V(17, 1, 1))
	New("NumberValue", { Name = "Otáčky", Value = (i % 2 == 0 and 1.3 or -1.6) }, r)
end
-- 11: skleněný most
Check(cur + V(0, 0, -76))
for i = 0, 5 do
	for s = -1, 1, 2 do
		local g = P("Sklo", cur + V(s * 4, 0, -12.5 - i * 8.5), V(6, 0.6, 5), "#BFE6F7", "Glass", { Transparency = 0.35 })
		New("IntValue", { Name = "Řada", Value = i * 2 + (s > 0 and 1 or 0) }, g)
	end
end
-- 12: cíl
Check(cur + V(0, 0, -68))
local cil = P("Cíl", cur + V(0, 0, -22), V(26, 1, 26), "#FFC93C", "Metal", { Shape = "Cylinder", Reflectance = 0.25 })
B(V(0, 0, -8), V(4, 1, 6))
Label(cil, "CÍL!", 40, V(0, 10, 0), 200)
for i = 0, 5 do
	local a = i * math.pi / 3
	local p = P("Pochodeň", cur + V(math.cos(a) * 11, 3, -22 + math.sin(a) * 11), V(1, 5, 1), "#7A5230", "Wood", { Shape = "Cylinder" })
	New("ParticleEmitter", { Style = "Fire", Rate = 25, ParticleSize = 1.4 }, p)
	New("PointLight", { Color = C("#FFA24D"), Range = 16 }, p)
end

P("Láva", V(5, -26, -330), V(500, 4, 1100), "#FF4A12", "Lava", { CastShadow = false })
for i = 1, 26 do
	local x = (i % 2 == 0 and 1 or -1) * (38 + (i * 37) % 60)
	P("Skála", V(x, -16 + (i * 13) % 14, 40 - i * 27), V(14 + i % 5 * 4, 30 + (i * 29) % 50, 14 + i % 4 * 4), "#6B4A3E", "Slate", { Rotation = V(0, i * 31, (i % 3 - 1) * 6) })
end

Scr("Dráha", SSS, [==[
local Players = game:GetService("Players")
local rs = game:GetService("RunService")
local jezdici, ramena, stupne = {}, {}, {}

for _, p in ipairs(workspace:GetChildren()) do
	if p.Name == "Láva" then
		p.Touched:Connect(function(hit)
			local h = hit.Parent and hit.Parent:FindFirstChild("Humanoid")
			if h then h.Health = 0 end
		end)
		if p:FindFirstChild("Otáčky") then
			table.insert(ramena, { dil = p, cf = p.CFrame, w = p["Otáčky"].Value })
		end
	elseif p.Name == "Jezdící" then
		table.insert(jezdici, { dil = p, cf = p.CFrame, f = p["Fáze"].Value })
	elseif p.Name == "Mizející" then
		local bezi = false
		p.Touched:Connect(function(hit)
			if bezi or not Players:GetPlayerFromCharacter(hit.Parent) then return end
			bezi = true
			for i = 1, 5 do
				p.Transparency = i * 0.18
				wait(0.14)
			end
			p.CanCollide = false
			p.Transparency = 1
			wait(2)
			p.CanCollide = true
			p.Transparency = 0
			bezi = false
		end)
	elseif p:FindFirstChild("Číslo") then
		stupne[p["Číslo"].Value] = p
	end
end

-- skleněný most: v každé řadě drží jen jedno sklo
local drzi = {}
for i = 0, 5 do drzi[i] = math.random(0, 1) end
for _, p in ipairs(workspace:GetChildren()) do
	if p.Name == "Sklo" then
		local r = p["Řada"].Value
		if drzi[math.floor(r / 2)] ~= r % 2 then
			p.Touched:Connect(function(hit)
				if not p.CanCollide or not Players:GetPlayerFromCharacter(hit.Parent) then return end
				p.CanCollide = false
				p.Transparency = 1
				workspace:PlaySound("pop", p.Position)
				wait(3)
				p.CanCollide = true
				p.Transparency = 0.35
			end)
		end
	end
end

local function nastav(p, n)
	p.leaderstats["Stupeň"].Value = n
	p.RespawnLocation = stupne[n]
	p:SetData("stupen", n)
end
for n, s in pairs(stupne) do
	s.Touched:Connect(function(hit)
		local p = Players:GetPlayerFromCharacter(hit.Parent)
		if p and n > p.leaderstats["Stupeň"].Value then
			nastav(p, n)
			p:Notify("Stupeň " .. n .. " z " .. #stupne)
			workspace:PlaySound("checkpoint", s.Position)
			if n == 6 then p:AwardBadge("pulka", "V půlce: stupeň 6", 20) end
		end
	end)
end
Players.PlayerAdded:Connect(function(p)
	local ls = Instance.new("Folder")
	ls.Name = "leaderstats"
	for _, n in ipairs({ "Stupeň", "Výhry" }) do
		local v = Instance.new("IntValue")
		v.Name = n
		v.Parent = ls
	end
	ls.Parent = p
	ls["Výhry"].Value = p:GetData("vyhry") or 0
	nastav(p, math.clamp(p:GetData("stupen") or 1, 1, #stupne))
end)
local pauza = {}
workspace["Cíl"].Touched:Connect(function(hit)
	local p = Players:GetPlayerFromCharacter(hit.Parent)
	if not p or pauza[p] then return end
	pauza[p] = true
	local v = p.leaderstats["Výhry"]
	v.Value = v.Value + 1
	p:SetData("vyhry", v.Value)
	p:AwardBadge("cil", "Pokořitel lávy: celá dráha", 100)
	p:Notify("Dokázal jsi to! Za 10 vteřin začínáš znovu.")
	workspace:PlaySound("win")
	wait(10)
	pauza[p] = nil
	if p.Parent then
		nastav(p, 1)
		p:LoadCharacter()
	end
end)

while true do
	rs.Heartbeat:Wait()
	local t = time()
	for _, j in ipairs(jezdici) do
		j.dil.CFrame = j.cf + Vector3.new(math.sin(t * 1.1 + j.f) * 9, 0, 0)
	end
	for _, r in ipairs(ramena) do
		r.dil.CFrame = r.cf * CFrame.Angles(0, t * r.w, 0)
	end
end
]==])
