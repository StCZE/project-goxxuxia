game:Describe{
	title = "Přežij katastrofu", creator = "Goxxuxia", genre = "Přežití", maxPlayers = 16,
	description = "Každé kolo jiná mapa a jiná pohroma: meteory, stoupající láva, kyselý déšť nebo zemětřesení. Kdo zůstane stát?",
	camFrom = V(50, 34, 52), camTo = V(0, 12, 0),
}
Light.ClockTime = 15.5
workspace.FallHeight = -60

P("Ostrov", V(0, -3, 0), V(110, 6, 110), "#6DB554", "Grass", { Shape = "Cylinder" })
P("Skála", V(0, -14, 0), V(92, 16, 92), "#7C6A58", "Slate", { Shape = "Cylinder" })
P("Moře", V(0, -26, 0), V(900, 2, 900), "#2E86C1", "Water", { CastShadow = false })
for i = 0, 6 do
	local a = i * 0.9 + 0.4
	Tree(math.cos(a) * 47, math.sin(a) * 47, 0.8 + (i % 3) * 0.15)
end
-- věž s čekárnou
P("Věž", V(0, 14, 112), V(26, 80, 26), "#8C7B6B", "Brick")
P("Čekárna", V(0, 54.5, 112), V(40, 1, 40), "#B98350", "Wood")
for _, d in ipairs({ { 0, -19.5, 40, 1 }, { 0, 19.5, 40, 1 }, { -19.5, 0, 1, 40 }, { 19.5, 0, 1, 40 } }) do
	P("Sklo", V(d[1], 58, 112 + d[2]), V(d[3], 6, d[4]), "#BFE6F7", "Glass", { Transparency = 0.6 })
end
New("SpawnLocation", { Name = "Čekárna start", Size = V(20, 0.4, 20), Color = C("#3D7BE0"), CFrame = CFrame.new(V(0, 55.2, 112), V(0, 55.2, 0)) })

-- v čekárně hraje hudba, dole je slyšet moře a při pohromě dunění
Loop("Hudba", "music_cafe", 0.45, 70, workspace["Čekárna"])
Loop("Příboj", "waves", 0.18)
Loop("Dunění", "rumble", 0.5).Playing = false

local mapy = New("Folder", { Name = "Mapy" }, Store)
-- mapa 1: dům
local dum = New("Model", { Name = "Panelák" }, mapy)
for f = 0, 2 do
	local y = f * 9
	P("Podlaha", V(-6, y + 0.4, 0), V(28, 0.8, 26), "#B98350", "Wood", nil, dum)
	P("Podlaha", V(14, y + 0.4, -5), V(12, 0.8, 16), "#B98350", "Wood", nil, dum)
	for i = -1, 1 do
		P("Zeď", V(i * 13.3, y + 4.8, -12.5), V(13.2, 8, 1), "#D98E5B", "Brick", nil, dum)
		if f > 0 or i ~= 0 then P("Zeď", V(i * 13.3, y + 4.8, 12.5), V(13.2, 8, 1), "#D98E5B", "Brick", nil, dum) end
	end
	for s = -1, 1, 2 do
		P("Zeď", V(s * 19.5, y + 4.8, -6), V(1, 8, 12), "#C97C4A", "Brick", nil, dum)
		P("Okno", V(s * 19.5, y + 4.8, 6), V(0.4, 8, 12), "#BFE6F7", "Glass", { Transparency = 0.5 }, dum)
	end
	for k = 0, 8 do
		P("Schod", V(14, y + 1.3 + k, 11 - k * 1.5), V(8, 1, 1.6), "#8A6038", "Wood", nil, dum)
	end
end
P("Střecha", V(-6, 27.4, 0), V(28, 0.8, 26), "#6B727D", "Slate", nil, dum)
P("Střecha", V(14, 27.4, -5), V(12, 0.8, 16), "#6B727D", "Slate", nil, dum)
P("Komín", V(-12, 30.5, -6), V(4, 6, 4), "#7B3B34", "Brick", nil, dum)
-- mapa 2: hrad
local hrad = New("Model", { Name = "Hrad" }, mapy)
for _, c in ipairs({ { -22, -22 }, { 22, -22 }, { -22, 22 }, { 22, 22 } }) do
	for y = 0, 3 do
		P("Bašta", V(c[1], 3 + y * 6, c[2]), V(9, 6, 9), "#9AA0A8", "Slate", nil, hrad)
	end
	P("Cimbuří", V(c[1], 24.6, c[2]), V(11, 1.2, 11), "#7E848C", "Slate", nil, hrad)
	New("TrussPart", { Name = "Žebřík", Size = V(2, 25, 2), CFrame = CFrame.new(c[1] - 5.5 * (c[1] > 0 and 1 or -1), 12.6, c[2]) }, hrad)
end
for i = -1, 1 do
	for y = 0, 1 do
		P("Hradba", V(i * 11.6, 3.5 + y * 7, -22), V(11.4, 7, 4), "#AEB4BC", "Slate", nil, hrad)
		P("Hradba", V(-22, 3.5 + y * 7, i * 11.6), V(4, 7, 11.4), "#AEB4BC", "Slate", nil, hrad)
		P("Hradba", V(22, 3.5 + y * 7, i * 11.6), V(4, 7, 11.4), "#AEB4BC", "Slate", nil, hrad)
		if i ~= 0 or y == 1 then P("Hradba", V(i * 11.6, 3.5 + y * 7, 22), V(11.4, 7, 4), "#AEB4BC", "Slate", nil, hrad) end
	end
end
P("Studna", V(0, 1.5, 0), V(8, 3, 8), "#7E848C", "Slate", { Shape = "Cylinder" }, hrad)
P("Stříška", V(0, 9, 0), V(11, 1, 11), "#7B3B34", "Wood", nil, hrad)
P("Kůl", V(-4.5, 5, 0), V(1, 8, 1), "#8A6038", "Wood", nil, hrad)
P("Kůl", V(4.5, 5, 0), V(1, 8, 1), "#8A6038", "Wood", nil, hrad)

Scr("Kola", SSS, [==[
local Players = game:GetService("Players")
local Debris = game:GetService("Debris")
local Lighting = game:GetService("Lighting")
local mapy = game:GetService("ServerStorage").Mapy:GetChildren()
local napis = Instance.new("Hint")
napis.Parent = workspace
local mapa, hraje = nil, {}

Players.PlayerAdded:Connect(function(p)
	local ls = Instance.new("Folder")
	ls.Name = "leaderstats"
	local v = Instance.new("IntValue")
	v.Name = "Přežito"
	v.Value = p:GetData("prezito") or 0
	v.Parent = ls
	ls.Parent = p
end)

-- uvolní zasažené díly a všechno, co stálo na nich
local function zborit(dily, stred, sila)
	for _, d in ipairs(dily) do
		if mapa and d:IsDescendantOf(mapa) and d.Anchored then
			local pos, vel = d.Position, d.Size
			d.Anchored = false
			for _, o in ipairs(mapa:GetChildren()) do
				if o:IsA("BasePart") and o.Anchored and o.Position.Y > pos.Y + 1 then
					local r = o.Position - pos
					if math.abs(r.X) < (vel.X + o.Size.X) / 2 - 0.5 and math.abs(r.Z) < (vel.Z + o.Size.Z) / 2 - 0.5 then
						o.Anchored = false
					end
				end
			end
		end
	end
end

local pohromy = {}
pohromy["Déšť meteorů"] = function(bezi)
	while bezi() do
		local m = Instance.new("Part")
		m.Name = "Meteor"
		m.Shape = "Ball"
		local s = 3 + math.random() * 3
		m.Size = Vector3.new(s, s, s)
		m.Color = Color3.fromHex("#5A3B30")
		m.Material = "Lava"
		m.CFrame = CFrame.new(math.random(-40, 40), 130, math.random(-40, 40))
		m.Velocity = Vector3.new(math.random(-25, 25), -70, math.random(-25, 25))
		local f = Instance.new("ParticleEmitter")
		f.Rate = 40
		f.ParticleSize = 2.4
		f.Parent = m
		m.Parent = workspace
		Debris:AddItem(m, 8)
		local pryc = false
		m.Touched:Connect(function(hit)
			if pryc or hit.Name == "Meteor" then return end
			pryc = true
			local kde = m.Position
			m:Destroy()
			zborit(workspace:FindPartsInRadius(kde, 7))
			wait()
			for _, d in ipairs(workspace:Explode(kde, 11, 70)) do
				if d.Name == "HumanoidRootPart" then
					d.Parent.Humanoid:TakeDamage(75 * (1 - math.min((d.Position - kde).Magnitude / 12, 0.8)))
				end
			end
		end)
		wait(0.45)
	end
end
pohromy["Stoupající láva"] = function(bezi)
	workspace["Dunění"]:Play()
	local l = Instance.new("Part")
	l.Name = "Láva"
	l.Anchored = true
	l.CanCollide = false
	l.Material = "Lava"
	l.Color = Color3.fromHex("#FF4A12")
	l.Size = Vector3.new(130, 30, 130)
	l.CFrame = CFrame.new(0, -15.5, 0)
	l.Parent = workspace
	l:TweenTo(CFrame.new(0, 7, 0), 32)
	while bezi() do
		for _, c in pairs(hraje) do
			local r, h = c:FindFirstChild("HumanoidRootPart"), c:FindFirstChild("Humanoid")
			if r and h and r.Position.Y - 2.4 < l.Position.Y + 15 then h:TakeDamage(20) end
		end
		wait(0.2)
	end
	workspace["Dunění"]:Stop()
	l:Destroy()
end
pohromy["Kyselý déšť"] = function(bezi)
	local puvodni = Lighting.SkyHorizon
	Lighting.SkyHorizon = Color3.fromHex("#9CCB6B")
	while bezi() do
		for i = 1, 5 do
			local k = Instance.new("Part")
			k.Name = "Kapka"
			k.Size = Vector3.new(0.4, 2.4, 0.4)
			k.Color = Color3.fromHex("#A6F03C")
			k.Material = "Neon"
			k.CanCollide = false
			k.CFrame = CFrame.new(math.random(-50, 50), 70, math.random(-50, 50))
			k.Velocity = Vector3.new(0, -90, 0)
			k.Parent = workspace
			Debris:AddItem(k, 1.1)
		end
		for _, c in pairs(hraje) do
			local r, h = c:FindFirstChild("HumanoidRootPart"), c:FindFirstChild("Humanoid")
			if r and h and not workspace:Raycast(r.Position + Vector3.new(0, 3.5, 0), Vector3.new(0, 80, 0), { c }) then
				h:TakeDamage(3)
			end
		end
		wait(0.2)
	end
	Lighting.SkyHorizon = puvodni
end
pohromy["Zemětřesení"] = function(bezi)
	workspace["Dunění"]:Play()
	while bezi() do
		workspace:PlaySound("boom", nil, 0.5)
		local d = {}
		for _, p in ipairs(mapa:GetChildren()) do
			if p:IsA("BasePart") and p.Anchored then table.insert(d, p) end
		end
		for i = 1, 3 do
			if #d > 0 then zborit({ d[math.random(#d)] }) end
		end
		for _, p in ipairs(mapa:GetChildren()) do
			if p:IsA("BasePart") and not p.Anchored then
				p:ApplyImpulse(Vector3.new(math.random(-9, 9), math.random(4, 14), math.random(-9, 9)) * p:GetMass())
			end
		end
		for _, c in pairs(hraje) do
			local h = c:FindFirstChild("Humanoid")
			if h then h:Launch(Vector3.new(math.random(-14, 14), 16, math.random(-14, 14))) end
		end
		wait(1.6)
	end
	workspace["Dunění"]:Stop()
end
local jmena = {}
for n in pairs(pohromy) do table.insert(jmena, n) end
table.sort(jmena)

local kolo = math.random(0, 3)
while true do
	while #Players:GetPlayers() == 0 do wait(0.5) end
	kolo = kolo + 1
	mapa = mapy[kolo % #mapy + 1]:Clone()
	mapa.Parent = workspace
	for i = 10, 1, -1 do
		napis.Text = "Další mapa: " .. mapa.Name .. "  ·  začátek za " .. i
		wait(1)
	end
	hraje = {}
	for _, p in ipairs(Players:GetPlayers()) do
		local c = p.Character
		local h = c and c:FindFirstChild("Humanoid")
		if h and h.Health > 0 then
			hraje[p] = c
			h.Health = 100
			c.HumanoidRootPart.CFrame = CFrame.new(math.random(-8, 8), 4, math.random(26, 34))
		end
	end
	local jmeno = jmena[math.random(#jmena)]
	napis.Text = "Připrav se…"
	wait(4)
	workspace:PlaySound("alarm")
	local konec = time() + 38
	spawn(function() pohromy[jmeno](function() return time() < konec end) end)
	while time() < konec do
		local n = 0
		for p, c in pairs(hraje) do
			local h = c.Parent and c:FindFirstChild("Humanoid")
			if h and h.Health > 0 and c.HumanoidRootPart.Position.Y > -14 then
				n = n + 1
			else
				hraje[p] = nil
			end
		end
		napis.Text = jmeno .. "!  ·  " .. math.ceil(konec - time()) .. " s  ·  naživu " .. n
		if n == 0 then konec = time() end
		wait(0.25)
	end
	local prezili = {}
	for p, c in pairs(hraje) do
		if p.Parent then
			table.insert(prezili, p.Name)
			local v = p.leaderstats["Přežito"]
			v.Value = v.Value + 1
			p:SetData("prezito", v.Value)
			p:AwardBadge("prvni", "Přeživší: první zvládnutá katastrofa", 20)
			if v.Value == 10 then p:AwardBadge("deset", "Nezničitelný: 10 katastrof", 80) end
		end
	end
	if #prezili > 0 then
		napis.Text = "Přežili: " .. table.concat(prezili, ", ")
		workspace:PlaySound("win")
	else
		napis.Text = jmeno .. " nikdo nepřežil."
		workspace:PlaySound("lose")
	end
	wait(5)
	for p, c in pairs(hraje) do
		if p.Parent then p:LoadCharacter() end
	end
	hraje = {}
	mapa:Destroy()
	mapa = nil
	for _, d in ipairs(workspace:GetChildren()) do
		if d.Name == "Meteor" or d.Name == "Kapka" then d:Destroy() end
	end
end
]==])
