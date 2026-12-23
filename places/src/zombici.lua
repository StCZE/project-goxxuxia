game:Describe{
	title = "Noc zombíků", creator = "Goxxuxia", genre = "Boj", maxPlayers = 8,
	description = "Vezmi meč a přežij co nejvíc vln. Po každé vlně jich přijde víc a jsou rychlejší.",
	camFrom = V(38, 22, 44), camTo = V(-4, 3, -6),
}
Light.ClockTime = 20.2
Light.Ambient = C("#5B6485")
Light.SkyTop = C("#0E1733")
Light.SkyHorizon = C("#39436B")
Light.FogColor = C("#2A3252")
Light.FogEnd = 320
Light.Brightness = 0.7

P("Země", V(0, -2, 0), V(170, 4, 170), "#5E6B4A", "Grass")
P("Dvůr", V(0, 0.05, 0), V(70, 0.3, 70), "#77736B", "Slate", { Shape = "Cylinder" })
for _, d in ipairs({ { 0, -84, 170, 2 }, { 0, 84, 170, 2 }, { -84, 0, 2, 170 }, { 84, 0, 2, 170 } }) do
	P("Zeď", V(d[1], 6, d[2]), V(d[3], 12, d[4]), "#5B5550", "Brick")
	P("Římsa", V(d[1], 12.4, d[2]), V(d[3] + 0.8, 0.8, d[4] + 0.8), "#3F3B38", "Slate")
end
Loop("Hudba", "music_night", 0.42)
Loop("Cvrčci", "crickets", 0.12)
New("SpawnLocation", { Name = "Start", Size = V(12, 0.6, 12), Color = C("#3D7BE0"), CFrame = CFrame.new(0, 0.4, 0) })
for i = 0, 5 do
	local a = i * math.pi / 3
	Lamp(math.cos(a) * 32, math.sin(a) * 32)
end
for i = 1, 14 do
	local a = i * 2.4
	local r = 46 + (i * 17) % 28
	local x, z = math.cos(a) * r, math.sin(a) * r
	P("Náhrobek", V(x, 2, z), V(3.4, 4, 1), "#8C8F94", "Slate", { Rotation = V((i % 3 - 1) * 5, i * 40, (i % 2) * 5) })
	P("Hlína", V(x, 0.2, z + 3), V(3, 0.5, 5), "#5A4433", "Sand")
end
for _, t in ipairs({ { -62, -60 }, { 64, -52 }, { 58, 62 }, { -60, 66 }, { 8, -72 } }) do
	local m = New("Model", { Name = "Suchý strom" })
	P("Kmen", V(t[1], 5, t[2]), V(1.8, 10, 1.8), "#4A3A2E", "Wood", { Shape = "Cylinder" }, m)
	for k = 0, 3 do
		P("Větev", V(0, 0, 0), V(0.6, 5, 0.6), "#4A3A2E", "Wood", { CFrame = CFrame.new(t[1], 8 + k, t[2]) * CFrame.Angles(0, k * 1.7, 0) * CFrame.new(0, 1.6, -1.6) * CFrame.Angles(rad(-50), 0, 0) }, m)
	end
end

local mec = New("Tool", { Name = "Meč", ToolTip = "Klikni a sekni", Cooldown = 0.45 }, Starter)
P("Handle", V(0, 0, 0), V(0.35, 1.2, 0.35), "#6B4A2E", "Wood", nil, mec)
P("Záštita", V(0, 0.7, 0), V(0.4, 0.3, 1.6), "#D8A93A", "Metal", nil, mec)
P("Čepel", V(0, 2.7, 0), V(0.18, 3.8, 0.7), "#DDE6EE", "Metal", { Reflectance = 0.3 }, mec)
P("Špička", V(0, 4.8, 0), V(0.18, 0.5, 0.5), "#DDE6EE", "Metal", { Rotation = V(45, 0, 0), Reflectance = 0.3 }, mec)
Scr("Sek", mec, [[
local tool = script.Parent
tool.Activated:Connect(function()
	local ch = tool.Parent
	local root = ch:FindFirstChild("HumanoidRootPart")
	if not root then return end
	workspace:PlaySound("swing", root.Position)
	local z = workspace:FindFirstChild("Zombíci")
	if not z then return end
	for _, m in ipairs(z:GetChildren()) do
		local r, h = m:FindFirstChild("HumanoidRootPart"), m:FindFirstChild("Humanoid")
		if r and h and h.Health > 0 then
			local d = r.Position - root.Position
			local vpred = d.Unit:Dot(root.CFrame.LookVector)
			if d.Magnitude < 8 and (vpred > 0.2 or d.Magnitude < 3.5) then
				m.Naposled.Value = ch.Name
				h:TakeDamage(35)
				r.CFrame = r.CFrame + Vector3.new(d.X, 0, d.Z).Unit * 3
				workspace:PlaySound("hit", r.Position)
			end
		end
	end
end)
]])

-- předloha zombíka
local z = New("Model", { Name = "Zombík" }, Store)
New("Humanoid", { MaxHealth = 70, Health = 70, WalkSpeed = 8 }, z)
New("Part", { Name = "HumanoidRootPart", Size = V(2, 5, 1), Transparency = 1, Anchored = true }, z)
New("StringValue", { Name = "Avatar", Value = '{"head":[0.42,0.62,0.36],"torso":[0.32,0.26,0.24],"arms":[0.42,0.62,0.36],"legs":[0.24,0.22,0.3],"face":5,"shirt":3,"shirt_color":[0.5,0.2,0.18],"items":[]}' }, z)
New("StringValue", { Name = "Naposled" }, z)

Scr("Vlny", SSS, [==[
local Players = game:GetService("Players")
local Debris = game:GetService("Debris")
local rs = game:GetService("RunService")
local predloha = game:GetService("ServerStorage")["Zombík"]
local slozka = Instance.new("Folder")
slozka.Name = "Zombíci"
slozka.Parent = workspace
local napis = Instance.new("Hint")
napis.Parent = workspace

Players.PlayerAdded:Connect(function(p)
	local ls = Instance.new("Folder")
	ls.Name = "leaderstats"
	for _, n in ipairs({ "Zásahy", "Vlna" }) do
		local v = Instance.new("IntValue")
		v.Name = n
		v.Parent = ls
	end
	ls.Parent = p
end)

local function zivi()
	local t = {}
	for _, p in ipairs(Players:GetPlayers()) do
		local c = p.Character
		local h = c and c:FindFirstChild("Humanoid")
		if h and h.Health > 0 and c:FindFirstChild("HumanoidRootPart") then table.insert(t, c) end
	end
	return t
end

local function rozpad(root)
	for i = 1, 6 do
		local d = Instance.new("Part")
		d.Name = "Kus"
		d.Size = Vector3.new(1, 1.4, 1)
		d.Color = i < 4 and Color3.fromHex("#6B9E5C") or Color3.fromHex("#52423D")
		d.CFrame = root.CFrame + Vector3.new(math.random(-1, 1), i * 0.6 - 2, math.random(-1, 1))
		d.Velocity = Vector3.new(math.random(-14, 14), 18, math.random(-14, 14))
		d.Parent = workspace
		Debris:AddItem(d, 3)
	end
end

local function zombik(rychlost, zivoty)
	local m = predloha:Clone()
	local a = math.random() * math.pi * 2
	local root, h = m.HumanoidRootPart, m.Humanoid
	root.CFrame = CFrame.new(math.cos(a) * 72, 2.6, math.sin(a) * 72)
	h.MaxHealth = zivoty
	h.Health = zivoty
	h.WalkSpeed = rychlost
	m.Parent = slozka
	h.Died:Connect(function()
		rozpad(root)
		workspace:PlaySound("pop", root.Position, 0.7)
		local p = Players:FindFirstChild(m.Naposled.Value)
		if p then
			p.leaderstats["Zásahy"].Value = p.leaderstats["Zásahy"].Value + 1
			if p.leaderstats["Zásahy"].Value == 25 then p:AwardBadge("lovec", "Lovec: 25 zombíků", 30) end
		end
		m:Destroy()
	end)
end

-- pohyb všech zombíků
local utok = {}
spawn(function()
	while true do
		local dt = rs.Heartbeat:Wait()
		local cile = zivi()
		local vsichni = slozka:GetChildren()
		for _, m in ipairs(vsichni) do
			local r = m.HumanoidRootPart
			local pos, cil, nej = r.Position, nil, 1e9
			for _, c in ipairs(cile) do
				local d = (c.HumanoidRootPart.Position - pos).Magnitude
				if d < nej then cil, nej = c, d end
			end
			if cil then
				local s = cil.HumanoidRootPart.Position - pos
				s = Vector3.new(s.X, 0, s.Z)
				local dal = s.Magnitude
				s = s.Unit
				-- rozestupy mezi zombíky
				for _, o in ipairs(vsichni) do
					if o ~= m then
						local e = pos - o.HumanoidRootPart.Position
						if e.Magnitude < 3 and e.Magnitude > 0.01 then s = s + Vector3.new(e.X, 0, e.Z).Unit * 0.6 end
					end
				end
				if dal > 2.6 then
					pos = pos + s.Unit * m.Humanoid.WalkSpeed * dt
				end
				r.CFrame = CFrame.new(pos, pos + s)
				if nej < 4 and (utok[m] or 0) < time() then
					utok[m] = time() + 0.9
					cil.Humanoid:TakeDamage(14)
					workspace:PlaySound("hit", pos, 0.8)
				end
			end
		end
	end
end)

-- občas některý zombík zavrčí; čím víc jich je, tím častěji
spawn(function()
	while true do
		local v = slozka:GetChildren()
		if #v > 0 then
			local r = v[math.random(#v)]:FindFirstChild("HumanoidRootPart")
			if r then workspace:PlaySound("growl", r.Position, 0.75 + math.random() * 0.5) end
		end
		wait(1.2 + 5 / (1 + #v) + math.random())
	end
end)

while true do
	while #zivi() == 0 do
		napis.Text = "Čekám na hráče…"
		wait(1)
	end
	local vlna = 0
	while true do
		vlna = vlna + 1
		game:GetService("Lighting").Weather = vlna >= 5 and "Storm" or vlna >= 3 and "Rain" or "Clear"
		for i = 5, 1, -1 do
			napis.Text = "Vlna " .. vlna .. " začíná za " .. i
			wait(1)
		end
		workspace:PlaySound("alarm")
		for _, p in ipairs(Players:GetPlayers()) do p.leaderstats.Vlna.Value = vlna end
		local kolik = 3 + vlna * 2 + #Players:GetPlayers()
		for i = 1, kolik do
			zombik(6.5 + math.min(vlna, 10) * 0.7 + math.random(), 50 + vlna * 10)
			wait(0.5)
		end
		while #slozka:GetChildren() > 0 and #zivi() > 0 do
			napis.Text = "Vlna " .. vlna .. "  ·  zbývá " .. #slozka:GetChildren()
			wait(0.25)
		end
		if #zivi() == 0 then break end
		napis.Text = "Vlna " .. vlna .. " přežita!"
		workspace:PlaySound("win")
		for _, p in ipairs(Players:GetPlayers()) do
			if vlna == 3 then p:AwardBadge("vlna3", "Noční hlídka: přežij 3 vlny", 30) end
			if vlna == 7 then p:AwardBadge("vlna7", "Neúnavný: přežij 7 vln", 80) end
			local c = p.Character
			if c and c:FindFirstChild("Humanoid") then c.Humanoid.Health = 100 end
		end
		wait(3)
	end
	napis.Text = "Všichni padli. Konec na vlně " .. vlna .. "."
	workspace:PlaySound("lose")
	slozka:ClearAllChildren()
	utok = {}
	wait(5)
end
]==])
