--[[ Fucina Player: riproduce in gioco gli effetti creati con Fucina.
	Va usato sul client (LocalScript). Il server valida l'azione e avvisa i client, ognuno costruisce l'effetto.

	local Fucina = require(game.ReplicatedStorage.Fucina.Player)
	local h = Fucina.play("fendente_pesante", character)            -- segue il personaggio
	local h = Fucina.play("esplosione", CFrame.new(0, 0, 0), { Scale = 1.5 })
	h.Event:Connect(function(nome, valore, cframe) end)              -- livelli "Evento" e marker
	h:Stop()
	Fucina.Quality = 0.5  Fucina.CameraShake = 0  Fucina.ReducedFlash = true
]]
local RunService = game:GetService("RunService")
local Lighting = game:GetService("Lighting")
local Players = game:GetService("Players")
local HttpService = game:GetService("HttpService")
local ContentProvider = game:GetService("ContentProvider")

local Fucina = { Quality = 1, CameraShake = 1, ReducedFlash = false, Version = 1 }
local TAU = math.pi * 2
local V3, rad, clamp, floor = Vector3.new, math.rad, math.clamp, math.floor

-- casualità identica a quella dell'editor -------------------------------------------------
local M32 = 4294967296
local function mul(a, b) local ah, al = a // 65536, a % 65536 return ((ah * b % 65536) * 65536 + al * b) % M32 end
local function hashU(x) x = (mul(x, 747796405) + 2891336453) % M32 local w = mul(bit32.bxor(bit32.rshift(x, bit32.rshift(x, 28) + 4), x), 277803737) return bit32.bxor(bit32.rshift(w, 22), w) end
local Rng = {} Rng.__index = Rng
local function rng(a, b) return setmetatable({ s = hashU(bit32.bxor(mul(a % M32, 0x9E3779B9), hashU((b + 0x7F4A7C15) % M32))) }, Rng) end
function Rng:f() self.s = hashU((self.s + 0x6D2B79F5) % M32) return bit32.rshift(self.s, 8) / 16777216 end
function Rng:s1() return self:f() * 2 - 1 end
function Rng:range(a, b) return a + (b - a) * self:f() end
function Rng:dir() local z = self:s1() local a = self:f() * TAU local r = math.sqrt(math.max(0, 1 - z * z)) return V3(r * math.cos(a), z, r * math.sin(a)) end
local function sn(x, s) local i = floor(x) local f = x - i local w = f * f * (3 - 2 * f) return rng(i % M32, s):s1() * (1 - w) + rng((i + 1) % M32, s):s1() * w end

-- lettura dei parametri -----------------------------------------------------------------------
local function curve(c, t, i)
	local n = #c
	if t <= c[1][1] then return c[1][i] end
	if t >= c[n][1] then return c[n][i] end
	local lo, hi = 1, n
	while hi - lo > 1 do local m = (lo + hi) // 2 if c[m][1] <= t then lo = m else hi = m end end
	local a, b = c[lo], c[hi]
	return a[i] + (b[i] - a[i]) * (t - a[1]) / math.max(b[1] - a[1], 1e-6)
end
local function N(l, k, t) local c = l.c[k] if c then return curve(c, t, 2) end local v = l.p[k] return if v == true then 1 elseif v == false then 0 else v or 0 end
local function V(l, k, t) local c = l.c[k] if c then return V3(curve(c, t, 2), curve(c, t, 3), curve(c, t, 4)) end local v = l.p[k] return V3(v[1], v[2], v[3]) end
local function V2(l, k, t) local c = l.c[k] if c then return Vector2.new(curve(c, t, 2), curve(c, t, 3)) end local v = l.p[k] return Vector2.new(v[1], v[2]) end
local function C(l, k, t, m) local v = V(l, k, t) m = m or 1 return Color3.new(v.X * m, v.Y * m, v.Z * m) end
local function ori(v) return CFrame.fromOrientation(rad(v.X), rad(v.Y), rad(v.Z)) end
local function nseq(v, f) local k = {} for i, p in v.points do k[i] = NumberSequenceKeypoint.new(p[1], f(p[2]), 0) end return NumberSequence.new(k) end

-- posizionamento --------------------------------------------------------------------------------
local function ground(char) local hrp = char:FindFirstChild("HumanoidRootPart") or char.PrimaryPart if not hrp then return char:GetPivot() end local hum = char:FindFirstChildOfClass("Humanoid") return hrp.CFrame * CFrame.new(0, -(hrp.Size.Y / 2 + (if hum and hum.HipHeight > 0 then hum.HipHeight else 2)), 0) end
local GRIP = CFrame.new(0, -0.15, 0) * CFrame.Angles(-math.pi / 2, 0, 0)
local function anchor(h, a)
	local ch = h.character
	if a == "world" or not a or not ch or not ch.Parent then return h.origin end
	if a == "root" then return ground(ch) end
	if a == "Weapon" or a == "WeaponTip" then
		local w = h.weapon or ch:FindFirstChild("Weapon")
		if w and w:IsA("BasePart") then return if a == "Weapon" then w.CFrame else w.CFrame * CFrame.new(0, w.Size.Y / 2, 0) end
		local hand = ch:FindFirstChild("RightHand") or ch:FindFirstChild("Right Arm")
		return if hand then hand.CFrame * GRIP * CFrame.new(0, if a == "WeaponTip" then h.tip else 0, 0) else h.origin
	end
	local p = ch:FindFirstChild(a)
	return if p then p.CFrame else h.origin
end
local function world(h, l, t)
	local lt = t - l.t0
	local base, sc
	if l.parent and h.byId[l.parent] then base, sc = world(h, h.byId[l.parent], t) else base, sc = anchor(h, l.p.attach), h.scale end
	local pos, rot = V(l, "pos", lt), ori(V(l, "rot", lt))
	if l.kind == "null" then
		local r, a = N(l, "orbit_radius", lt), (N(l, "orbit_phase", lt) + N(l, "orbit_speed", lt) * lt) * TAU
		local w, hz = N(l, "wobble", lt), N(l, "wobble_hz", lt)
		local o = V3(math.sin(a) * r, N(l, "orbit_rise", lt) * lt, -math.cos(a) * r)
		if w > 0 then o += V3(sn(lt * hz, 11), sn(lt * hz, 23), sn(lt * hz, 37)) * w end
		pos += rot * o
		rot *= ori(V(l, "spin", lt) * lt)
		if r > 0 then rot *= CFrame.Angles(0, -a, 0) end
		return base * CFrame.new(pos * sc) * rot, sc * N(l, "grow", lt)
	end
	return base * CFrame.new(pos * sc) * rot, sc
end
local rp = RaycastParams.new() rp.FilterType = Enum.RaycastFilterType.Exclude
local function floorAt(h, p) rp.FilterDescendantsInstances = { h.folder, h.character } local r = workspace:Raycast(p + V3(0, 6, 0), V3(0, -40, 0), rp) return r end
local function tplOf(h, l) return h.tpl:FindFirstChild(tostring(l.id)) end
local function part(h, tpl) local p = tpl:Clone() p.Parent = h.folder return p end
local function block(h) local p = Instance.new("Part") p.Anchored = true p.CanCollide = false p.CanQuery = false p.CanTouch = false p.TopSurface = Enum.SurfaceType.Smooth p.BottomSurface = Enum.SurfaceType.Smooth p.Parent = h.folder return p end
local SKIP = { pos = true, rot = true, Rate = true, EmitCount = true, size = true, fade = true }

local K = {}
K.null = {} 
K.emitter = {
	start = function(h, l, s)
		s.part = part(h, tplOf(h, l)) s.e = s.part:FindFirstChildOfClass("ParticleEmitter") s.nb = 0 s.acc = 0 s.e.Enabled = false
		if h.scale ~= 1 then local k, e = h.scale, s.e e.Size = nseq({ points = (function() local o = {} for i, q in e.Size.Keypoints do o[i] = { q.Time, q.Value * k } end return o end)() }, function(x) return x end) e.Speed = NumberRange.new(e.Speed.Min * k, e.Speed.Max * k) e.Acceleration *= k s.part.Size *= k end
	end,
	step = function(h, l, s, lt, t, dt)
		s.part.CFrame = (world(h, l, t))
		local n = N(l, "EmitCount", 0)
		if n > 0 then local rep, iv = N(l, "burst_repeat", 0), math.max(N(l, "burst_interval", 0), 0.001) while s.nb < rep and lt >= s.nb * iv do s.e:Emit(math.max(1, floor(n * Fucina.Quality + 0.5))) s.nb += 1 end end
		local r = if lt <= l.dur then N(l, "Rate", lt) * Fucina.Quality else 0
		if h.edit then s.acc += r * dt local k = floor(s.acc) if k > 0 then s.acc -= k s.e:Emit(k) end else s.e.Rate = r s.e.Enabled = r > 0 end
		for k in l.c do if not SKIP[k] then pcall(function() s.e[k] = N(l, k, lt) end) end end
	end,
	stop = function(_, _, s) s.e.Enabled = false end,
}
local FERME = setmetatable({}, { __mode = "k" })
local function ferma(l, i, a)
	if V2(l, "uv_scroll", 0)[a] ~= 0 then return false end
	for k, v in { uv_offset = 0, uv_scale = 1 } do
		local c = l.c[k]
		if c then for _, q in c do if q[i] ~= v then return false end end elseif V2(l, k, 0)[a] ~= v then return false end
	end
	return true
end
-- posizione della texture sulla mesh: scorrimento, ripetizioni e riquadro del flipbook (senza il bordo, dove il filtro prenderebbe il fotogramma accanto)
local function stendi(l, q, lt, im)
	local uo, us = V2(l, "uv_offset", lt) + V2(l, "uv_scroll", 0) * lt, V2(l, "uv_scale", lt)
	if N(l, "flipbook", 0) > 0 and im then
		local nf, fps, b = im.cols * im.rows, N(l, "flip_fps", 0), math.max(im.border or 0, 1) / math.max(im.size or 1024, 1)
		local x = if fps > 0 then lt * fps else lt / l.dur * nf
		x = floor(if im.loop and fps > 0 then x % nf else math.min(x, nf - 1))
		us = Vector2.new(1 / im.cols - 2 * b, 1 / im.rows - 2 * b) uo = Vector2.new(x % im.cols / im.cols + b, x // im.cols / im.rows + b)
	elseif im then
		-- dove la texture sta ferma e intera resta un soffio dentro il bordo: altrimenti il filtro prende il lato opposto e si vede una riga
		local f = FERME[l]
		if not f then f = { ferma(l, 2, "X"), ferma(l, 3, "Y") } FERME[l] = f end
		local b = math.min(3 / math.max(im.size or 512, 1), 0.006)
		local d = Vector2.new(if f[1] then b else 0, if f[2] then b else 0)
		uo += d us -= d * 2
	end
	if q.uo ~= uo or q.us ~= us then q.uo, q.us = uo, us q.tex.UVOffset = uo q.tex.UVScale = us end
end
K.mesh = {
	start = function(h, l, s)
		s.n = math.max(1, N(l, "copies", 0)) s.parts = {}
		local tpl = tplOf(h, l) s.frames = tpl:IsA("Folder") and #tpl:GetChildren() or 1
		for k = 0, s.n - 1 do
			local set = {}
			if tpl:IsA("Folder") then for i = 1, s.frames do set[i] = part(h, tpl[tostring(i)]) end else set[1] = part(h, tpl) end
			for i, p in set do set[i] = { p = p, base = p.Size, off = p:GetAttribute("Center") or Vector3.zero, tex = p:FindFirstChildWhichIsA("Decal") } p.CFrame = CFrame.new(0, -9999, 0) end
			local r = rng((l.id * 17 + 3) % M32, k) local cr = if s.n == 1 then 0 else N(l, "copy_random", 0)
			s.parts[k] = { set = set, jr = V3(r:s1(), r:s1(), r:s1()) * cr }
		end
	end,
	step = function(h, l, s, _, t)
		local surf = l.p.surface local im = h.images[l.p.texture or ""]
		for k = 0, s.n - 1 do
			local c = s.parts[k] local lt = t - l.t0 - N(l, "copy_delay", 0) * k local on = lt >= 0 and lt <= l.dur
			local fr = 1 if s.frames > 1 then local m, ph = N(l, "morph", lt), l.phases if ph then while fr < s.frames and m >= (ph[fr] + ph[fr + 1]) * 0.5 do fr += 1 end else fr = clamp(floor(m * (s.frames - 1) + 0.5) + 1, 1, s.frames) end end
			for i, q in c.set do
				if not on or i ~= fr then if not q.hid then q.hid = true q.p.CFrame = CFrame.new(0, -9999, 0) end continue end
				q.hid = false
				local w, sc = world(h, l, t - N(l, "copy_delay", 0) * k)
				local S = V(l, "scale", lt) * (N(l, "grow", lt) * N(l, "copy_scale", 0) ^ k * (1 + c.jr.X * 0.35) * sc)
				w *= CFrame.new(V(l, "copy_pos", 0) * (k * sc)) * ori(V(l, "copy_rot", 0) * k + c.jr * V3(18, 40, 18)) * ori(V(l, "spin", 0) * lt)
				q.p.Size = V3(math.max(math.abs(S.X) * q.base.X, 0.001), math.max(math.abs(S.Y) * q.base.Y, 0.001), math.max(math.abs(S.Z) * q.base.Z, 0.001))
				q.p.CFrame = w * CFrame.new(q.off * S)
				local tr = N(l, "Transparency", lt) local br = N(l, "Brightness", lt)
				if surf == "energia" then
					q.p.Transparency = tr if q.tex then q.tex.Transparency = tr q.tex.Color3 = C(l, "Color", lt, br) stendi(l, q, lt, im) else q.p.Color = C(l, "Color", lt, math.min(br, 1)) end
				elseif q.tex and surf == "decal" then
					q.tex.Transparency = tr q.tex.Color3 = C(l, "Color", lt, br)
					stendi(l, q, lt, im)
				else
					q.p.Transparency = if surf == "glass" then 1 - (1 - tr) * 0.55 elseif surf == "forcefield" then tr else tr
					q.p.Color = C(l, "Color", lt, math.min(br, 1)) if q.tex then q.tex.Transparency = tr end
				end
			end
		end
	end,
	stop = function(_, l, s, lt) if lt > l.dur + N(l, "copy_delay", 0) * (s.n - 1) then for _, c in s.parts do for _, q in c.set do q.p:Destroy() end end s.dead = true end end,
}
K.beam = {
	start = function(h, l, s) s.n = math.max(1, N(l, "copies", 0)) s.b = {} for k = 1, s.n do local p = part(h, tplOf(h, l)) p.CFrame = CFrame.identity s.b[k] = { p = p, a = p.A0, b = p.A1, beam = p:FindFirstChildOfClass("Beam") } end s.tr = l.p.Transparency end,
	step = function(h, l, s, lt, t)
		local w, sc = world(h, l, t) local cr = V(l, "copy_rot", lt)
		for k, q in s.b do
			local m = w * ori(cr * (k - 1)) local b = q.beam
			q.a.CFrame = m * CFrame.new(V(l, "p0", lt) * sc) * ori(V(l, "dir0", lt)) q.b.CFrame = m * CFrame.new(V(l, "p1", lt) * sc) * ori(V(l, "dir1", lt))
			b.Width0 = N(l, "Width0", lt) * sc b.Width1 = N(l, "Width1", lt) * sc b.CurveSize0 = N(l, "CurveSize0", lt) * sc b.CurveSize1 = N(l, "CurveSize1", lt) * sc b.Brightness = N(l, "Brightness", lt) b.Enabled = lt <= l.dur
			if l.c.fade then local f = N(l, "fade", lt) b.Transparency = nseq(s.tr, function(x) return 1 - (1 - x) * (1 - f) end) end
		end
	end,
	stop = function(_, _, s) for _, q in s.b do q.p:Destroy() end s.dead = true end,
}
K.trail = {
	start = function(h, l, s) s.p = part(h, tplOf(h, l)) s.t = s.p:FindFirstChildOfClass("Trail") s.t.Enabled = false s.p.CFrame = (world(h, l, l.t0)) s.t:Clear() end,
	step = function(h, l, s, lt, t) s.p.CFrame = (world(h, l, t)) if s.warm then s.t.Enabled = lt <= l.dur end s.warm = true end,
	stop = function(_, _, s) s.t.Enabled = false end,
}
K.light = {
	start = function(h, l, s) s.p = part(h, tplOf(h, l)) s.l = s.p:FindFirstChildWhichIsA("Light") end,
	step = function(h, l, s, lt, t) local w, sc = world(h, l, t) s.p.CFrame = w s.l.Range = math.min(60, N(l, "Range", lt) * sc) s.l.Color = C(l, "Color", lt) local fl = N(l, "flicker", lt) s.l.Brightness = N(l, "Brightness", lt) * (1 - fl * (0.5 + 0.5 * sn(lt * N(l, "flicker_hz", 0), l.id))) end,
	stop = function(_, _, s) s.p:Destroy() s.dead = true end,
}
local function bounce(p, v, g, e, fl, t)
	local ang, sp = 0, 1
	for _ = 1, 7 do
		local tc = if g > 0.01 then (v.Y + math.sqrt(math.max(0, v.Y * v.Y + 2 * g * math.max(0, p.Y - fl)))) / g else 1e9
		if t <= tc then return p + v * t - V3(0, 0.5 * g * t * t, 0), ang + sp * t end
		p = V3(p.X + v.X * tc, fl, p.Z + v.Z * tc) local vy = math.abs(g * tc - v.Y) * e v = V3(v.X * 0.62, vy, v.Z * 0.62) ang += sp * tc sp *= 0.55 t -= tc
		if vy < 2.5 then local k = (1 - math.exp(-t * 6)) / 6 return p + V3(v.X, 0, v.Z) * k, ang + sp * k end
	end
	return p, ang
end
-- pezzi che non rimbalzano: la stessa formula di eval.rs
local function arc(d) local c = clamp(d.Y, -1, 1) if c > 0.99999 then return CFrame.identity end if c < -0.99999 then return CFrame.fromAxisAngle(Vector3.xAxis, math.pi) end return CFrame.fromAxisAngle(V3(d.Z, 0, -d.X).Unit, math.acos(c)) end
local function flyTo(mo, o, q, d, v, g, dr, rad, life, w0, w1, t)
	local fr = if dr > 0.01 then (1 - math.exp(-dr * t)) / dr else t local an = (1 - math.exp(-1.5 * t)) / 1.5
	if mo == "rise" then local a = w0 * TAU + t * 3 * (0.5 + w1) local r = rad * (0.25 + 0.5 * w0) return V3(o.X + (q.X - o.X) * 0.6 + math.cos(a) * r, q.Y + v * fr + v * 0.12 * t, o.Z + (q.Z - o.Z) * 0.6 + math.sin(a) * r), an, Vector3.yAxis
	elseif mo == "orbit" then local r = rad * (0.75 + 0.35 * w0) local a = w1 * TAU + t * v / math.max(rad, 0.1) local y = (w0 - 0.5) * rad * 0.6 + math.sin(t * 2 + w1 * TAU) * rad * 0.06 return V3(o.X + math.cos(a) * r, o.Y + y, o.Z + math.sin(a) * r), t, V3(-math.sin(a), 0, math.cos(a))
	elseif mo == "implode" then local u = clamp(t / life, 0, 1) local e = d * ((1 - u * u) * v * life * 0.5) local a = u * u * 2.2 * (w0 + 0.4) e = V3(e.X * math.cos(a) - e.Z * math.sin(a), e.Y, e.X * math.sin(a) + e.Z * math.cos(a)) return o + e, an, if e.Magnitude > 1e-4 then -e.Unit else Vector3.yAxis end
	local z = d * (v * math.exp(-dr * t)) - V3(0, g * t, 0) return q + d * (v * fr) - V3(0, 0.5 * g * t * t, 0), an, if z.Magnitude > 1e-4 then z.Unit else d
end
K.debris = {
	start = function(h, l, s)
		local w, sc = world(h, l, l.t0) local sd = N(l, "seed", 0) + l.id * 31 local tpl = tplOf(h, l) s.o = {} s.w = w.Position s.sc = sc
		local fr = floorAt(h, w.Position) local gy = if fr then fr.Position.Y else w.Position.Y local en = l.p.material == "Energy" local mat = if en then Enum.Material.Neon else Enum.Material[l.p.material] or Enum.Material.Slate
		for i = 0, math.max(1, floor(N(l, "count", 0) * Fucina.Quality)) - 1 do
			local r = rng(sd, i) local life = r:range(l.p.life[1], l.p.life[2]) local a = r:f() * TAU local th = rad(math.sqrt(r:f()) * N(l, "spread", 0))
			local d = w:VectorToWorldSpace(V3(math.sin(th) * math.cos(a), math.cos(th), math.sin(th) * math.sin(a))) local z = r:range(l.p.size[1], l.p.size[2]) * sc
			local q = w.Position + w:VectorToWorldSpace(V3(math.cos(a), 0, math.sin(a))) * N(l, "radius", 0) * math.sqrt(r:f()) * sc local v = r:range(l.p.Speed[1], l.p.Speed[2]) * sc
			local ax = r:dir() local pr = V3(1, 0.6 + 0.5 * r:f(), 0.7 + 0.5 * r:f()) local sh = 0.8 + 0.4 * r:f() local ph = r:f() * 6 local w0 = r:f() local w1 = r:f()
			local p = if tpl then part(h, tpl) else block(h) p.Material = mat local c = V(l, "Color", 0) * sh local dc = p:FindFirstChildWhichIsA("Decal") if en then pr = Vector3.one end
			if not dc then p.Color = if fr and not en and mat ~= Enum.Material.Neon and l.p.Color[1] < 0 then fr.Instance.Color else Color3.new(c.X, c.Y, c.Z) end
			s.o[i] = { p = p, q = q, d = d, v = v, life = life, ax = ax, sz = (if tpl then p.Size else Vector3.one) * pr * z, z = z, off = (if tpl then p:GetAttribute("Center") else nil) or Vector3.zero, ph = ph, fl = gy + z * 0.35, w0 = w0, w1 = w1, dc = dc, sh = sh }
		end
	end,
	step = function(h, l, s, lt)
		local g, e, sp, live = N(l, "gravity", 0) * h.scale, N(l, "bounce", 0), rad(N(l, "spin", 0)), false local mo, dr, ra, al = l.p.motion or "bounce", N(l, "Drag", 0), N(l, "radius", 0) * s.sc, l.p.align
		for _, o in s.o do
			if lt > o.life then if o.p then o.p:Destroy() o.p = nil end continue end live = true local pos, an, dir, k local u = lt / o.life
			if mo == "bounce" then pos, an = bounce(o.q, o.d * o.v, g, e, o.fl, lt) dir = o.d k = (1 - clamp((u - 0.8) / 0.2, 0, 1)) * math.min(lt * 30, 1)
			else pos, an, dir = flyTo(mo, s.w, o.q, o.d, o.v, g, dr, ra, o.life, o.w0, o.w1, lt) k = if mo == "implode" or mo == "orbit" then math.min(u * 5, 1) * (1 - clamp((u - 0.85) / 0.15, 0, 1)) else (1 - u ^ 1.7) * math.min(lt * 40, 1) end
			k = math.max(k, 0.01) o.p.Size = V3(math.max(o.sz.X * k, 0.001), math.max(o.sz.Y * k, 0.001), math.max(o.sz.Z * k, 0.001)) o.p.CFrame = CFrame.new(pos) * (if al then arc(dir) * CFrame.Angles(0, o.ph, 0) else CFrame.fromAxisAngle(o.ax, an * sp + o.ph)) * CFrame.new(o.off * (o.z * k)) if o.dc then o.dc.Color3 = C(l, "Color", lt, N(l, "Brightness", lt) * o.sh) end
		end
		s.dead = not live
	end,
	stop = function() end,
}
local function backOut(x) local c = 1.70158 x -= 1 return 1 + (c + 1) * x * x * x + c * x * x end
K.crater = {
	start = function(h, l, s)
		local w, sc = world(h, l, l.t0) s.o = {} local n, rg, rn, arc = N(l, "count", 0), N(l, "rings", 0), N(l, "random", 0), N(l, "arc", 0) local sd = N(l, "seed", 0) + l.id * 7 local bl = V(l, "block", 0)
		for r = 0, rg - 1 do for i = 0, n - 1 do
			local q = rng(sd + r * 101, i) local u = (i + (if r % 2 == 1 then 0.5 else 0)) / n
			local an = rad((u - 0.5) * arc + (if arc >= 359.9 then 180 else 0) + q:s1() * rn * 8) local rad_ = N(l, "radius", 0) * (1 + r * 0.32) * (1 + q:s1() * rn * 0.08)
			local z = bl * (V3(1, 1, 1) + V3(q:s1(), q:s1(), q:s1()) * rn * 0.5) * (1 - r * 0.18) * sc
			local tilt = rad(N(l, "tilt", 0) * (1 + q:s1() * rn * 0.5)) local rz, ry = q:s1() * rn * 0.35, q:s1() * rn * 0.5
			local base = w * CFrame.new(math.sin(an) * rad_ * sc, 0, -math.cos(an) * rad_ * sc) * CFrame.Angles(0, -an, 0) local hit = floorAt(h, base.Position) if hit then base = CFrame.new(V3(base.X, hit.Position.Y, base.Z)) * base.Rotation end
			local p = block(h) p.Size = z if hit and l.p.match_ground then p.Color = hit.Instance.Color p.Material = hit.Material if hit.Instance:IsA("Terrain") then p.Color = workspace.Terrain:GetMaterialColor(hit.Material) end else p.Color = C(l, "Color", 0) p.Material = Enum.Material.Slate end
			p.CFrame = base * CFrame.new(0, -z.Y, 0) s.o[#s.o + 1] = { p = p, b = base, z = z, tilt = tilt, e = CFrame.Angles(0, 0, rz) * CFrame.Angles(0, ry, 0), d = N(l, "stagger", 0) * u + r * 0.03 }
		end end
	end,
	step = function(_, l, s, lt)
		local ri, sk = N(l, "rise", 0), N(l, "sink", 0) local dn = clamp((lt - (l.dur - sk)) / sk, 0, 1)
		for _, o in s.o do local x = clamp((lt - o.d) / ri, 0, 1) local y = (if x > 0 then backOut(x) else 0) * (1 - dn * dn) o.p.CFrame = o.b * CFrame.new(0, (y - 0.62) * o.z.Y * 0.9, 0) * CFrame.Angles(o.tilt * y, 0, 0) * o.e end
	end,
	stop = function(_, _, s) for _, o in s.o do o.p:Destroy() end s.dead = true end,
}
local function unit(v) return if v.Magnitude > 1e-3 then v.Unit else Vector3.yAxis end
local function boltPath(a, b, n, jit, det)
	local d = b - a local u = unit(d) local x = u:Cross(if math.abs(u.Y) > 0.9 then Vector3.xAxis else Vector3.yAxis).Unit local y = u:Cross(x) local s = math.random() * 1000 local o = table.create(n + 1)
	for i = 0, n do local k = i / n local pin = math.max(0, math.sin(k * math.pi)) ^ 0.6 local ox, oy = math.noise(k * 3 + s, 1.5) * 2 * (1 - det) + (math.random() * 2 - 1) * det, math.noise(k * 3 + s, 9.5) * 2 * (1 - det) + (math.random() * 2 - 1) * det o[i + 1] = a + d * k + (x * ox + y * oy) * jit * pin end
	return o
end
K.lightning = {
	start = function(h, l, s)
		s.p = block(h) s.p.Transparency = 1 s.p.Size = V3(0.05, 0.05, 0.05) s.p.CFrame = CFrame.identity s.paths = {} s.ep = -1 local n, br, ns = N(l, "segments", 0), N(l, "branches", 0), math.max(1, N(l, "strands", 0))
		local function mk(cnt, w) local at = {} for i = 1, cnt + 1 do at[i] = Instance.new("Attachment") at[i].Parent = s.p end local bs = {} for i = 1, cnt do for q = 1, 2 do local b = Instance.new("Beam") b.Attachment0 = at[i] b.Attachment1 = at[i + 1] b.FaceCamera = true b.Segments = 1 b.LightEmission = 1 b.LightInfluence = 0 b.TextureSpeed = 0 b.ZOffset = if q == 1 then 0 else 0.3 if q == 1 and h.line then pcall(function() b.TextureContent = h.line end) end b.Parent = s.p bs[#bs + 1] = { b = b, glow = q == 1, u = (i - 1) / cnt, u2 = i / cnt } end end return { at = at, bs = bs, n = cnt, w = w } end
		for i = 1, ns do s.paths[i] = mk(n, if i == 1 then 1 else 0.45) end s.br = {} for i = 1, br do s.br[i] = mk(6, 0.5) end
	end,
	step = function(h, l, s, lt, t)
		local w, sc = world(h, l, t) local a, b = w * (V(l, "p0", lt) * sc), w * (V(l, "p1", lt) * sc) local rf = N(l, "refresh", 0) local ep = if rf > 0 then floor(lt * rf) else 0 local g = clamp(N(l, "grow", lt), 0, 1)
		if ep ~= s.ep then s.ep = ep
			for i, q in s.paths do local pt = boltPath(a, b, q.n, N(l, "jitter", lt) * sc * (if i == 1 then 1 else 1.5), N(l, "detail", 0)) for k, v in pt do q.at[k].Position = v end q.pt = pt end
			local m = s.paths[1] local len = (b - a).Magnitude * N(l, "branch_len", 0) for _, q in s.br do local o = m.pt[1 + floor(math.random() * m.n * 0.8) + 1] local d = unit(unit(b - a) * 0.7 + Random.new():NextUnitVector() * 0.75) for k, v in boltPath(o, o + d * len * (0.4 + math.random() * 0.6), q.n, N(l, "jitter", lt) * 0.45 * sc, N(l, "detail", 0)) do q.at[k].Position = v end end
		end
		local al = 1 - N(l, "Transparency", lt) local wd, gw, br, cc, gc = N(l, "width", lt) * sc, N(l, "glow_width", lt) * sc, N(l, "Brightness", lt), ColorSequence.new(C(l, "core", lt)), ColorSequence.new(C(l, "Color", lt))
		local function paint(q, bra) for _, e in q.bs do local tp = if bra then 1 - e.u else 1 - 0.45 * e.u local tp2 = if bra then 1 - e.u2 else 1 - 0.45 * e.u2 local k = (if e.glow then gw else wd) * q.w e.b.Width0 = k * tp e.b.Width1 = k * tp2 e.b.Color = if e.glow then gc else cc e.b.Brightness = br * (if e.glow then 1 else 1.5) e.b.Transparency = NumberSequence.new(1 - al * (if e.glow then 0.55 else 1)) e.b.Enabled = e.u < g end end
		for _, q in s.paths do paint(q, false) end for _, q in s.br do paint(q, true) end
	end,
	stop = function(_, _, s) s.p:Destroy() s.dead = true end,
}
K.rig = {
	start = function(h, l, s)
		local an = h.effect:FindFirstChildWhichIsA("Animation", true) local hum = h.character and (h.character:FindFirstChildOfClass("Humanoid") or h.character:FindFirstChildOfClass("AnimationController")) if h.noAnim or not hum or not an then return end if h.animId then an = an:Clone() an.AnimationId = h.animId end if an.AnimationId == "" then return end
		local a = hum:FindFirstChildOfClass("Animator") or Instance.new("Animator", hum) local tr = a:LoadAnimation(an) tr:Play(0.05, 1, N(l, "speed", 0)) local o = N(l, "time_offset", 0) if o > 0 then tr.TimePosition = o end h.track = tr s.t = tr s.a = a
	end,
	step = function(h, _, s, _, _, dt) if h.edit and s.a then s.a:StepAnimations(dt) end end, -- fuori dal gioco le animazioni non avanzano da sole
}
K.afterimage = {
	start = function(h, _, s) s.n = 0 s.g = {} s.body = {} if h.character then for _, p in h.character:GetDescendants() do if p:IsA("BasePart") and p.Transparency < 1 and p.Name ~= "HumanoidRootPart" then s.body[#s.body + 1] = p end end end end,
	step = function(h, l, s, lt)
		local iv, lf = math.max(0.01, N(l, "interval", 0)), math.max(0.01, N(l, "life", 0))
		while lt <= l.dur and lt >= s.n * iv do local g = { t = s.n * iv, p = {} } for i, b in s.body do local c = b:Clone() for _, x in c:GetDescendants() do if not x:IsA("DataModelMesh") then x:Destroy() end end if c:IsA("MeshPart") then c.TextureID = "" end c.Anchored = true c.CanCollide = false c.CanQuery = false c.CanTouch = false c.CastShadow = false c.Massless = true c.Material = Enum.Material.Neon c.Parent = h.folder g.p[i] = { c, b.Size } end s.g[#s.g + 1] = g s.n += 1 end
		local a, b = C(l, "Color", 0), C(l, "ColorEnd", 0) for i = #s.g, 1, -1 do local g = s.g[i] local u = (lt - g.t) / lf if u >= 1 then for _, q in g.p do q[1]:Destroy() end table.remove(s.g, i) else local tr = 1 - (1 - N(l, "Transparency", 0)) * (1 - u) * (1 - u * 0.5) local co = a:Lerp(b, u) for _, q in g.p do q[1].Transparency = tr q[1].Color = co q[1].Size = q[2] * (1 + N(l, "expand", 0) * u) end end end
		s.dead = lt > l.dur and #s.g == 0
	end, free = true,
}
K.highlight = {
	start = function(h, l, s) if not h.character then return end s.h = Instance.new("Highlight") s.h.Adornee = h.character s.h.DepthMode = Enum.HighlightDepthMode[l.p.DepthMode] s.h.Parent = h.folder end,
	step = function(_, l, s, lt) if s.h then s.h.FillColor = C(l, "FillColor", lt) s.h.OutlineColor = C(l, "OutlineColor", lt) s.h.FillTransparency = N(l, "FillTransparency", lt) s.h.OutlineTransparency = N(l, "OutlineTransparency", lt) end end,
	stop = function(_, _, s) if s.h then s.h:Destroy() end s.dead = true end,
}
-- camera: un solo punto applica tutte le scosse e le toglie al fotogramma dopo ----------------
local cam = { active = {}, on = false }
local function camStep()
	local c = workspace.CurrentCamera if not c then return end
	if cam.last and c.CFrame == cam.last then c.CFrame = cam.base end if cam.fov then if math.abs(c.FieldOfView - cam.fovSet) < 0.01 then c.FieldOfView = cam.fov end cam.fov = nil end cam.last = nil
	local o, r, f, p, any = Vector3.zero, Vector3.zero, 0, 0, false for _, v in cam.active do any = true o += v.o r += v.r f += v.f p += v.p end
	if not any then cam.on = false RunService:UnbindFromRenderStep("FucinaCamera") return end
	local k = Fucina.CameraShake cam.base = c.CFrame c.CFrame = c.CFrame * CFrame.new(o.X * k, o.Y * k, -(o.Z * k + p)) * CFrame.Angles(rad(r.X * k), rad(r.Y * k), rad(r.Z * k)) cam.last = c.CFrame if math.abs(f) > 0.01 then cam.fov = c.FieldOfView c.FieldOfView = clamp(c.FieldOfView + f, 5, 120) cam.fovSet = c.FieldOfView end
end
K.camera = {
	start = function(h, _, s) if h.edit or h.noCamera then return end cam.active[s] = { o = Vector3.zero, r = Vector3.zero, f = 0, p = 0 } if not cam.on then cam.on = true RunService:BindToRenderStep("FucinaCamera", Enum.RenderPriority.Camera.Value + 5, camStep) end end,
	step = function(h, l, s, lt) local v = cam.active[s] if not v then return end local far = 1 local c = workspace.CurrentCamera if c then far = clamp(1 - ((c.CFrame.Position - h.origin.Position).Magnitude - 60) / 120, 0, 1) end local d, fq, sd = math.exp(-N(l, "decay", lt) * lt) * far, N(l, "frequency", 0) * lt, N(l, "seed", 0) * 5 local a, r = N(l, "shake", lt) * d, N(l, "shake_rot", lt) * d v.o = V3(sn(fq, sd), sn(fq, sd + 1), sn(fq, sd + 2)) * a + V(l, "offset", lt) v.r = V3(sn(fq, sd + 3), sn(fq, sd + 4), sn(fq, sd + 5) * 1.3) * r v.f = N(l, "fov", lt) * far v.p = N(l, "push", lt) * far end,
	stop = function(_, _, s) cam.active[s] = nil s.dead = true end,
}
K.screen = {
	start = function(h, l, s)
		if h.noScreen then return end s.cc = Instance.new("ColorCorrectionEffect") s.cc.Name = "Fucina" s.cc.Archivable = false s.cc.Parent = Lighting if l.c.Blur or l.p.Blur > 0 then s.bl = Instance.new("BlurEffect") s.bl.Size = 0 s.bl.Archivable = false s.bl.Parent = Lighting end if l.c.BloomAdd or l.p.BloomAdd > 0 then s.bm = Instance.new("BloomEffect") s.bm.Intensity = 0 s.bm.Archivable = false s.bm.Parent = Lighting end
		local pg = Players.LocalPlayer and Players.LocalPlayer:FindFirstChildOfClass("PlayerGui") if not pg then return end local ov = l.p.overlay ~= "" and h.content[l.p.overlay] local need = ov or l.c.flash or l.p.flash > 0 or l.c.vignette or l.p.vignette > 0 if not need then return end
		local g = Instance.new("ScreenGui") g.IgnoreGuiInset = true g.DisplayOrder = 900 g.ResetOnSpawn = false g.Parent = pg s.gui = g if ov then local i = Instance.new("ImageLabel") i.BackgroundTransparency = 1 i.Size = UDim2.fromScale(1, 1) pcall(function() i.ImageContent = ov end) local m = h.images[l.p.overlay] if m.cols > 1 then i.ImageRectSize = Vector2.new(m.size / m.cols, m.size / m.rows) end i.Parent = g s.ov = i s.im = m end
		local f = Instance.new("Frame") f.Size = UDim2.fromScale(1, 1) f.BorderSizePixel = 0 f.BackgroundTransparency = 1 f.Parent = g s.fl = f
		if l.c.vignette or l.p.vignette > 0 then s.vg = {} for i, q in { { 0, 0 }, { 180, 0 }, { 90, 0 }, { 270, 0 } } do local v = Instance.new("Frame") v.Size = UDim2.fromScale(1, 1) v.BorderSizePixel = 0 v.BackgroundColor3 = Color3.new() v.Parent = g local gr = Instance.new("UIGradient") gr.Rotation = q[1] gr.Transparency = NumberSequence.new({ NumberSequenceKeypoint.new(0, 0), NumberSequenceKeypoint.new(0.35, 1), NumberSequenceKeypoint.new(1, 1) }) gr.Parent = v s.vg[i] = v end end
	end,
	step = function(_, l, s, lt)
		if not s.cc then return end local im = l.p.impact local mix = if Fucina.ReducedFlash then 0 else N(l, "impact_mix", lt) local ct, st, br = N(l, "Contrast", lt), N(l, "Saturation", lt), N(l, "Brightness", lt)
		if im == "white_on_black" then ct += 7 * mix st -= mix br -= 0.12 * mix elseif im == "black_on_white" then ct -= 8 * mix st -= mix elseif im == "invert" then ct -= 2 * mix end s.cc.Contrast = ct s.cc.Saturation = st s.cc.Brightness = br s.cc.TintColor = C(l, "TintColor", lt)
		if s.bl then s.bl.Size = N(l, "Blur", lt) end if s.bm then s.bm.Intensity = N(l, "BloomAdd", lt) end if s.fl then s.fl.BackgroundColor3 = C(l, "flash_color", lt) s.fl.BackgroundTransparency = 1 - N(l, "flash", lt) * (if Fucina.ReducedFlash then 0.25 else 1) end if s.vg then for _, v in s.vg do v.BackgroundTransparency = 1 - N(l, "vignette", lt) end end
		if s.ov then s.ov.ImageColor3 = C(l, "overlay_color", lt) s.ov.ImageTransparency = 1 - N(l, "overlay_alpha", lt) local m = s.im if m.cols > 1 then local f = floor(lt * 24) % (m.cols * m.rows) s.ov.ImageRectOffset = Vector2.new(f % m.cols, f // m.cols) * (m.size / m.cols) end end
	end,
	stop = function(_, _, s) for _, k in { "cc", "bl", "bm", "gui" } do if s[k] then s[k]:Destroy() end end s.dead = true end,
}
K.sound = { start = function(h, l, s) if l.p.SoundId == "" then return end s.p = block(h) s.p.Transparency = 1 s.p.Size = V3(0.05, 0.05, 0.05) s.p.CFrame = (world(h, l, l.t0)) local q = Instance.new("Sound") q.SoundId = l.p.SoundId q.Volume = N(l, "Volume", 0) q.PlaybackSpeed = l.p.PlaybackSpeed[1] + math.random() * (l.p.PlaybackSpeed[2] - l.p.PlaybackSpeed[1]) q.TimePosition = N(l, "TimePosition", 0) q.RollOffMaxDistance = N(l, "RollOffMaxDistance", 0) q.Parent = s.p q:Play() end, step = function() end }
K.event = { start = function(h, l) h.bind:Fire(l.p.name, l.p.value, h.origin) end, step = function() end }

-- API -----------------------------------------------------------------------------------------------
local cache = {}
local function load(e)
	if typeof(e) == "string" then local f = script.Parent:FindFirstChild("Effects") e = f and f:FindFirstChild(e) or error("Fucina: effetto '" .. tostring(e) .. "' non trovato in ReplicatedStorage.Fucina.Effects", 3) end
	local d = e:FindFirstChild("Timeline") local src = d:GetAttribute("Hash") or 0 local c = cache[e] if not c or c.hash ~= src then c = { hash = src, data = HttpService:JSONDecode(require(d:Clone())), e = e } cache[e] = c end return c.data, e
end
function Fucina.preload(name) local _, e = load(name) task.spawn(function() pcall(function() ContentProvider:PreloadAsync({ e }) end) end) end
function Fucina.play(name, where, o)
	o = o or {} local d, e = load(name) local h = { t = 0, scale = o.Scale or 1, speed = o.Speed or 1, layers = d.layers, images = d.images, byId = {}, state = {}, effect = e, tpl = e.Templates, content = {}, edit = o.Edit, noCamera = o.NoCamera, noScreen = o.NoScreen, noAnim = o.NoAnimation, animId = o.AnimationId, weapon = o.Weapon, alive = true }
	if typeof(where) == "Instance" then if where:IsA("Model") then h.character = where h.origin = ground(where) else h.origin = where.CFrame end else h.origin = where or CFrame.identity end h.character = o.Character or h.character
	for k in d.images do local v = e.Textures:FindFirstChild(k) if v then h.content[k] = v.TextureContent end end local ln = e.Textures:FindFirstChild("#line") h.line = ln and ln.TextureContent
	local f = Instance.new("Folder") f.Name = "FucinaFX" f.Archivable = false f.Parent = o.Parent or workspace h.folder = f h.bind = Instance.new("BindableEvent") h.Event = h.bind.Event h.done = Instance.new("BindableEvent") h.Ended = h.done.Event h.tip = 4 for _, l in d.layers do h.byId[l.id] = l h.state[l.id] = {} if l.kind == "rig" then h.tip = l.tip or 4 end end
	local function step(dt) if not h.alive then return end h.t += dt * h.speed local t = h.t
		for _, l in h.layers do local s, k = h.state[l.id], K[l.kind] if s.dead or not k or not k.start or t < l.t0 then continue end if not s.on then s.on = true k.start(h, l, s) end local lt = t - l.t0 if k.free or lt <= l.dur or not s.off then k.step(h, l, s, math.min(lt, if k.free or l.kind == "mesh" then lt else l.dur), t, dt * h.speed) elseif l.kind == "emitter" or l.kind == "trail" or l.kind == "mesh" then k.step(h, l, s, lt, t, dt * h.speed) end if lt > l.dur and k.stop and not s.dead then s.off = true k.stop(h, l, s, lt) end end
		if t > d.dur + 0.1 then if d.loop and not o.Once then h.t = 0 for _, l in h.layers do local s, k = h.state[l.id], K[l.kind] if s.on and k.stop and not s.dead then k.stop(h, l, s, 1e9) end h.state[l.id] = {} end f:ClearAllChildren() else h:Stop() end end
	end
	function h:Stop() if not h.alive then return end h.alive = false if h.con then h.con:Disconnect() end for _, l in h.layers do local s, k = h.state[l.id], K[l.kind] if s.on and k.stop and not s.dead then pcall(k.stop, h, l, s, 1e9) end end f:Destroy() h.done:Fire() end
	h.step = step if not o.Manual then h.con = (if RunService:IsRunning() and RunService:IsClient() then RunService.PreRender else RunService.Heartbeat):Connect(step) step(0) end return h
end
return Fucina
