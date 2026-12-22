-- Základ skriptovacího prostředí. Vše, co čeká (yield), musí být napsané v Lue.
local yield, running = coroutine.yield, coroutine.running
local sched_wait, sched_event, spawn_now, log = __sched_wait, __sched_event, __spawn, __log
local instance_methods, signal_methods = __instance_methods, __signal_methods

function wait(t)
	sched_wait(running(), t or 0)
	return yield()
end
function spawn(f, ...)
	return spawn_now(f, ...)
end
function delay(t, f, ...)
	local args = table.pack(...)
	return spawn_now(function()
		wait(t)
		f(table.unpack(args, 1, args.n))
	end)
end
task = { wait = wait, spawn = spawn, delay = delay, defer = spawn }

local function join(...)
	local t = table.pack(...)
	for i = 1, t.n do t[i] = tostring(t[i]) end
	return table.concat(t, " ")
end
function print(...) log(0, join(...)) end
function warn(...) log(1, join(...)) end

function signal_methods.Wait(self)
	sched_event(running(), self)
	return yield()
end
signal_methods.wait = signal_methods.Wait

function instance_methods.WaitForChild(self, name, timeout)
	local waited = 0
	while true do
		local c = self:FindFirstChild(name)
		if c then return c end
		waited += wait(0.05)
		if timeout and waited >= timeout then return nil end
		if not timeout and waited > 10 and waited < 10.1 then
			warn("WaitForChild(\"" .. tostring(name) .. "\") čeká na " .. self:GetFullName() .. " už 10 s")
		end
	end
end
instance_methods.waitForChild = instance_methods.WaitForChild

-- Enum.Material.Neon → "Neon"; vlastnosti berou přímo názvy.
Enum = setmetatable({}, { __index = function()
	return setmetatable({}, { __index = function(_, k) return k end })
end })
