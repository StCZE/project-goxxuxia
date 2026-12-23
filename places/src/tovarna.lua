game:Describe{
	title = "Továrna na kostky", creator = "Goxxuxia", genre = "Tycoon", maxPlayers = 4,
	description = "Zaber si pozemek, spusť stroje a z kostek na pásu vybuduj největší továrnu na serveru.",
	camFrom = V(16, 34, 12), camTo = V(-46, 3, -46),
}
Light.ClockTime = 13

P("Tráva", V(0, -2, 0), V(260, 4, 260), "#77B85C", "Grass")
P("Silnice", V(0, 0.02, 0), V(20, 0.24, 240), "#555B65", "Concrete")
P("Silnice", V(0, 0.03, 0), V(240, 0.24, 20), "#555B65", "Concrete")
P("Kruháč", V(0, 0.05, 0), V(44, 0.3, 44), "#636A75", "Concrete", { Shape = "Cylinder" })
P("Ostrůvek", V(0, 0.5, 0), V(14, 1, 14), "#77B85C", "Grass", { Shape = "Cylinder" })
Tree(0, 0, 1, 1)
Loop("Ptáci", "birds", 0.16)
for i = 0, 3 do
	local a = i * math.pi / 2 + math.pi / 4
	New("SpawnLocation", { Name = "Start", Size = V(8, 0.4, 8), Color = C("#3D7BE0"), CFrame = CFrame.new(math.cos(a) * 15, 0.35, math.sin(a) * 15) * CFrame.Angles(0, -a - math.pi / 2, 0) })
	Lamp(math.cos(a + 0.5) * 24, math.sin(a + 0.5) * 24)
end
for i = 0, 15 do
	local a = i * math.pi / 8 + 0.2
	Tree(math.cos(a) * 122, math.sin(a) * 122, 0.9 + (i % 3) * 0.2)
end

local barvy = { "#E0533D", "#3D7BE0", "#2FA36B", "#E8A92C" }
local function Plot(n, x, z, r)
	local barva = barvy[n]
	local m = New("Model", { Name = "Pozemek" .. n })
	local c = CFrame.new(x, 0, z) * CFrame.Angles(0, rad(r), 0)
	-- osa: +Z je vchod od silnice
	local function W(name, p, s, color, mat, e, parent)
		local q = P(name, V(0, 0, 0), s, color, mat, e, parent or m)
		q.CFrame = c * CFrame.new(p)
		return q
	end
	W("Základ", V(0, 0.4, 0), V(64, 0.8, 64), "#C9CDD3", "Concrete")
	local claim = W("Vchod", V(0, 0.9, 27), V(10, 0.4, 7), barva, "Neon")
	Label(claim, "Volný pozemek", 24, V(0, 5, 0), 110)
	-- hlavní pás a výkup
	local pas = W("Pás", V(-6, 1.4, -12), V(40, 1, 6), "#30353E", "Metal")
	pas.Velocity = c * V(-12, 0, 0) - c.Position
	Loop("Stroje", "machine", 0.4, 120, pas).Playing = false
	W("Bok", V(-6, 2, -8.7), V(40, 1.4, 0.6), "#8A9099", "Metal")
	W("Bok", V(-6, 2, -15.3), V(40, 1.4, 0.6), "#8A9099", "Metal")
	local vykup = W("Výkup", V(-27.5, 2.4, -12), V(3, 4, 7), barva, "Neon", { Transparency = 0.25, CanCollide = false })
	W("Skříň", V(-30, 4, -12), V(3, 8, 9), "#5B626D", "Metal")
	Label(vykup, "Výkup", 18, V(0, 5, 0), 60)

	local items = New("Folder", { Name = "Věci" }, m)
	local btns = New("Folder", { Name = "Tlačítka" }, m)
	local function Item(name) return New("Model", { Name = name }, items) end
	local function Btn(item, price, text, p, after)
		local b = W("Tlačítko", p, V(4.4, 0.5, 4.4), "#35B36B", "Neon", { Shape = "Cylinder" }, btns)
		New("StringValue", { Name = "Věc", Value = item }, b)
		New("IntValue", { Name = "Cena", Value = price }, b)
		New("StringValue", { Name = "Po", Value = after or "" }, b)
		Label(b, text .. "\n" .. price .. " $", 18, V(0, 3, 0), 45)
	end
	local function Dropper(name, px, value, color, every)
		local d = Item(name)
		W("Noha", V(px, 5, -18.5), V(3, 9, 3), "#6B727D", "Metal", nil, d)
		W("Rameno", V(px, 10, -15.5), V(4, 2.4, 9), color, "Plastic", nil, d)
		local t = W("Tryska", V(px, 8.4, -12), V(2, 1, 2), "#30353E", "Metal", { Shape = "Cylinder" }, d)
		New("IntValue", { Name = "Hodnota", Value = value }, t)
		New("NumberValue", { Name = "Interval", Value = every }, t)
	end
	Dropper("Stroj 1", 10, 5, "#E8A92C", 1.6)
	Dropper("Stroj 2", 4, 10, "#3D9BE0", 1.6)
	Dropper("Stroj 3", -2, 25, "#8B5CC7", 1.8)
	Dropper("Stroj 4", -8, 60, "#E0533D", 2)
	local u = Item("Vylepšovač")
	W("Rám", V(-15, 5, -8.2), V(1.4, 7, 1.4), "#30353E", "Metal", nil, u)
	W("Rám", V(-15, 5, -15.8), V(1.4, 7, 1.4), "#30353E", "Metal", nil, u)
	W("Rám", V(-15, 8.8, -12), V(1.4, 1.2, 9), "#30353E", "Metal", nil, u)
	W("Paprsek", V(-15, 5, -12), V(0.5, 6.4, 6), "#54E0C7", "Neon", { Transparency = 0.5, CanCollide = false }, u)
	local w1 = Item("Zdi")
	W("Zeď", V(0, 7, -31.5), V(64, 12.4, 1), "#E9E3D5", "Brick", nil, w1)
	W("Zeď", V(-31.5, 7, 0), V(1, 12.4, 62), "#E9E3D5", "Brick", nil, w1)
	W("Zeď", V(31.5, 7, 0), V(1, 12.4, 62), "#E9E3D5", "Brick", nil, w1)
	W("Zeď", V(-20, 7, 31.5), V(24, 12.4, 1), "#E9E3D5", "Brick", nil, w1)
	W("Zeď", V(20, 7, 31.5), V(24, 12.4, 1), "#E9E3D5", "Brick", nil, w1)
	local w2 = Item("Okna a nápis")
	W("Pruh", V(0, 11.6, 32.2), V(60, 2.4, 0.5), barva, "Neon", nil, w2)
	for i = -1, 1, 2 do
		W("Okno", V(i * 20, 6.5, 32.1), V(14, 5, 0.3), "#BFE6F7", "Glass", { Transparency = 0.3 }, w2)
	end
	local w3 = Item("Střecha")
	W("Střecha", V(0, 13.6, 0), V(66, 0.8, 66), "#6B727D", "Metal", nil, w3)
	for i = -1, 1, 2 do
		local l = W("Světlo", V(i * 14, 13, 4), V(10, 0.4, 3), "#FFF6DD", "Neon", nil, w3)
		New("PointLight", { Range = 34, Brightness = 1.4 }, l)
	end
	local w4 = Item("Schody")
	for i = 0, 12 do
		W("Schod", V(27.5, 1.3 + i, 22 - i * 2), V(6, 1, 2), "#A9703C", "Wood", nil, w4)
	end
	local w5 = Item("Terasa")
	W("Tráva", V(0, 14.2, 0), V(40, 0.6, 40), "#77B85C", "Grass", nil, w5)
	W("Bazén", V(-6, 14.9, 0), V(16, 1, 12), "#4DB6E8", "Water", { Transparency = 0.25, CanCollide = false }, w5)
	W("Slunečník", V(10, 19, 6), V(10, 0.6, 10), barva, "Plastic", { Shape = "Cylinder" }, w5)
	W("Tyč", V(10, 16.6, 6), V(0.5, 5, 0.5), "#FFFFFF", "Metal", { Shape = "Cylinder" }, w5)
	local w6 = Item("Socha")
	W("Podstavec", V(0, 1.8, 14), V(8, 2, 8), "#8C8F94", "Slate", nil, w6)
	local g = W("Zlatá kostka", V(0, 7, 14), V(5, 5, 5), "#FFC93C", "Metal", { Reflectance = 0.35 }, w6)
	g.CFrame = c * CFrame.new(0, 7.6, 14) * CFrame.Angles(rad(35), 0, rad(45))
	New("ParticleEmitter", { Style = "Sparkles", Color = C("#FFE28A"), Rate = 20 }, g)

	Btn("Stroj 1", 0, "Stroj 1 (zdarma)", V(10, 1, -3))
	Btn("Stroj 2", 40, "Stroj 2", V(4, 1, -3), "Stroj 1")
	Btn("Vylepšovač", 150, "Vylepšovač ×2", V(-15, 1, -3), "Stroj 2")
	Btn("Zdi", 200, "Zdi", V(-24, 1, 10), "Stroj 2")
	Btn("Stroj 3", 400, "Stroj 3", V(-2, 1, -3), "Vylepšovač")
	Btn("Okna a nápis", 500, "Okna a nápis", V(-24, 1, 17), "Zdi")
	Btn("Střecha", 900, "Střecha", V(-24, 1, 24), "Okna a nápis")
	Btn("Stroj 4", 1500, "Stroj 4", V(-8, 1, -3), "Stroj 3")
	Btn("Schody", 1200, "Schody na střechu", V(20, 1, 24), "Střecha")
	Btn("Terasa", 3000, "Terasa s bazénem", V(20, 1, 16), "Schody")
	Btn("Socha", 6000, "Zlatá kostka", V(0, 1, 7), "Terasa")
end
Plot(1, -46, -46, 0)
Plot(2, 46, -46, 0)
Plot(3, -46, 46, 180)
Plot(4, 46, 46, 180)

Scr("Továrny", SSS, [==[
local Players = game:GetService("Players")
local Debris = game:GetService("Debris")
local majitel = {}   -- hráč → pozemek

Players.PlayerAdded:Connect(function(p)
	local ls = Instance.new("Folder")
	ls.Name = "leaderstats"
	local v = Instance.new("IntValue")
	v.Name = "Peníze"
	v.Parent = ls
	ls.Parent = p
	p:Notify("Najdi volný pozemek a stoupni si na zářivý vchod.")
end)

local function Pozemek(m)
	local vchod, napis = m.Vchod, m.Vchod.BillboardGui
	local veci, tlacitka, vlastnik = {}, {}, nil
	for _, v in ipairs(m["Věci"]:GetChildren()) do
		veci[v.Name] = v
		v.Parent = nil
	end
	for _, b in ipairs(m["Tlačítka"]:GetChildren()) do
		table.insert(tlacitka, { b = b, vec = b["Věc"].Value, cena = b.Cena.Value, po = b.Po.Value, prodano = false })
		b.Parent = nil
	end
	local koupeno = {}
	local function ukaz()
		for _, t in ipairs(tlacitka) do
			local vidim = vlastnik and not t.prodano and (t.po == "" or koupeno[t.po])
			t.b.Parent = vidim and m["Tlačítka"] or nil
		end
	end
	local function stroj(v)
		local t = v:FindFirstChild("Tryska")
		if not t then return end
		local muj = vlastnik
		m["Pás"].Stroje:Play()
		spawn(function()
			while vlastnik == muj and v.Parent do
				local k = Instance.new("Part")
				k.Name = "Kostka"
				k.Size = Vector3.new(1.6, 1.6, 1.6)
				k.Color = v["Rameno"].Color
				k.CFrame = CFrame.new(t.Position - Vector3.new(0, 1.6, 0))
				local h = Instance.new("NumberValue")
				h.Name = "Hodnota"
				h.Value = t.Hodnota.Value
				h.Parent = k
				k.Parent = workspace
				Debris:AddItem(k, 20)
				wait(t.Interval.Value)
			end
		end)
	end
	for _, t in ipairs(tlacitka) do
		t.b.Touched:Connect(function(hit)
			local p = Players:GetPlayerFromCharacter(hit.Parent)
			if not p or p ~= vlastnik or t.prodano then return end
			local penize = p.leaderstats["Peníze"]
			if penize.Value < t.cena then
				p:Notify("Chybí ti ještě " .. (t.cena - penize.Value) .. " $")
				return
			end
			penize.Value = penize.Value - t.cena
			t.prodano = true
			koupeno[t.vec] = true
			local v = veci[t.vec]
			v.Parent = m
			workspace:PlaySound("buy", t.b.Position)
			stroj(v)
			ukaz()
			if t.vec == "Stroj 4" then p:AwardBadge("stroje", "Továrník: všechny čtyři stroje", 40) end
			if t.vec == "Socha" then p:AwardBadge("socha", "Magnát: zlatá kostka", 100) end
		end)
	end
	local paprsek = veci["Vylepšovač"].Paprsek
	paprsek.Touched:Connect(function(hit)
		local h = hit:FindFirstChild("Hodnota")
		if h and not hit:FindFirstChild("Lepší") then
			h.Value = h.Value * 2
			hit.Material = "Neon"
			local z = Instance.new("BoolValue")
			z.Name = "Lepší"
			z.Parent = hit
		end
	end)
	m["Výkup"].Touched:Connect(function(hit)
		local h = hit:FindFirstChild("Hodnota")
		if not h then return end
		if vlastnik and vlastnik.Parent then
			local v = vlastnik.leaderstats["Peníze"]
			v.Value = v.Value + h.Value
		end
		hit:Destroy()
	end)
	vchod.Touched:Connect(function(hit)
		local p = Players:GetPlayerFromCharacter(hit.Parent)
		if not p or vlastnik or majitel[p] then return end
		vlastnik = p
		majitel[p] = m
		napis.Text = "Továrna: " .. p.Name
		workspace:PlaySound("checkpoint", vchod.Position)
		p:Notify("Pozemek je tvůj! První stroj je zdarma.")
		ukaz()
	end)
	Players.PlayerRemoving:Connect(function(p)
		if p ~= vlastnik then return end
		vlastnik, majitel[p] = nil, nil
		napis.Text = "Volný pozemek"
		koupeno = {}
		for _, t in ipairs(tlacitka) do t.prodano = false end
		for _, v in pairs(veci) do v.Parent = nil end
		m["Pás"].Stroje:Stop()
		ukaz()
	end)
end
for i = 1, 4 do Pozemek(workspace["Pozemek" .. i]) end
]==])
