local V, C = Vector3.new, Color3.fromHex
local rad = math.rad
local function New(class, props, parent)
	local i = Instance.new(class)
	if class == "Part" then i.Anchored = true end
	for k, v in pairs(props or {}) do i[k] = v end
	i.Parent = parent or workspace
	return i
end
local function P(name, pos, size, color, mat, extra, parent)
	local p = New("Part", { Name = name, Size = size, Color = C(color), Material = mat or "Plastic" }, parent)
	p.Position = pos
	for k, v in pairs(extra or {}) do p[k] = v end
	return p
end
local function Scr(name, parent, src)
	return New("Script", { Name = name, Source = src }, parent)
end
local function Label(part, text, size, off, dist)
	return New("BillboardGui", { Text = text, TextSize = size or 22, Offset = off or V(0, 3, 0), MaxDistance = dist or 90 }, part)
end
local function Tree(x, z, s, y)
	s = s or 1
	y = y or 0
	local m = New("Model", { Name = "Strom" })
	P("Kmen", V(x, y + 4 * s, z), V(1.6 * s, 8 * s, 1.6 * s), "#7A5230", "Wood", { Shape = "Cylinder" }, m)
	P("Listí", V(x, y + 9 * s, z), V(7 * s, 4 * s, 7 * s), "#4C9A3A", "Grass", nil, m)
	P("Listí", V(x, y + 12 * s, z), V(5 * s, 3.4 * s, 5 * s), "#5BAE45", "Grass", { Rotation = V(0, 30, 0) }, m)
	P("Listí", V(x, y + 14.4 * s, z), V(3 * s, 2.4 * s, 3 * s), "#6CC053", "Grass", { Rotation = V(0, 60, 0) }, m)
	return m
end
local function Lamp(x, z, y)
	y = y or 0
	local m = New("Model", { Name = "Lampa" })
	P("Sloup", V(x, y + 5, z), V(0.6, 10, 0.6), "#3A3F47", "Metal", { Shape = "Cylinder" }, m)
	local b = P("Světlo", V(x, y + 10.6, z), V(1.8, 1.8, 1.8), "#FFE9B0", "Neon", { Shape = "Ball" }, m)
	New("PointLight", { Range = 26, Brightness = 1.4 }, b)
	return m
end
local function Bench(x, z, r)
	local m = New("Model", { Name = "Lavička" })
	local c = CFrame.new(x, 0, z) * CFrame.Angles(0, rad(r or 0), 0)
	P("Sedák", V(0, 0, 0), V(7, 0.5, 2), "#A9703C", "Wood", { CFrame = c * CFrame.new(0, 1.6, 0) }, m)
	P("Opěrka", V(0, 0, 0), V(7, 1.8, 0.4), "#A9703C", "Wood", { CFrame = c * CFrame.new(0, 3, 0.9) }, m)
	P("Noha", V(0, 0, 0), V(0.5, 1.4, 1.8), "#3A3F47", "Metal", { CFrame = c * CFrame.new(-2.8, 0.7, 0) }, m)
	P("Noha", V(0, 0, 0), V(0.5, 1.4, 1.8), "#3A3F47", "Metal", { CFrame = c * CFrame.new(2.8, 0.7, 0) }, m)
end
local SSS = game:GetService("ServerScriptService")
local Store = game:GetService("ServerStorage")
local Light = game:GetService("Lighting")
local Starter = game:GetService("StarterPack")
local function Sign(part, text, face, size, color, dist)
	return New("SurfaceGui", { Text = text, Face = face or "Front", TextSize = size or 0, Color = C(color or "#FFFFFF"), MaxDistance = dist or 160 }, part)
end
-- Zvuk dokola: uvnitř dílu je slyšet jen v jeho okolí, jinde všude stejně.
local function Loop(name, sound, volume, dist, parent)
	return New("Sound", { Name = name, SoundId = sound, Volume = volume, MaxDistance = dist or 280, Looped = true, Playing = true }, parent)
end
