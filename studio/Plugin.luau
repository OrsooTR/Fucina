--[[ Plugin Fucina per Roblox Studio. Si collega all'app Fucina su questo PC (solo 127.0.0.1),
	riceve gli effetti, costruisce le istanze, li mostra in anteprima e pubblica gli asset. ]]
local PORT, TOKEN, VERSION = "__PORT__", "__TOKEN__", 1
local HttpService = game:GetService("HttpService")
local AssetService = game:GetService("AssetService")
local EncodingService = game:GetService("EncodingService")
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local ServerStorage = game:GetService("ServerStorage")
local History = game:GetService("ChangeHistoryService")
local RunService = game:GetService("RunService")
local Selection = game:GetService("Selection")
local KSP = game:GetService("KeyframeSequenceProvider")
local HEADLESS = plugin == nil -- eseguito da Claude tramite execute_luau
if not HEADLESS and RunService:IsRunning() then return end

-- "localhost" e non l'indirizzo numerico: da dicembre 2026 Studio rifiuta le richieste agli IP privati, 127.0.0.1 compreso
local BASE = "http://localhost:" .. PORT
local function http(method, path, body) return HttpService:RequestAsync({ Url = BASE .. path, Method = method, Headers = { ["X-Fucina"] = TOKEN, ["Content-Type"] = "application/json" }, Body = body and HttpService:JSONEncode(body) or nil }) end
local function getJson(path) local r = http("GET", path) if not r.Success then error("Fucina risponde " .. r.StatusCode .. ": " .. r.Body) end return HttpService:JSONDecode(r.Body) end
local function blob(hash) local r = http("GET", "/studio/blob/" .. hash) if not r.Success then error("dati mancanti: " .. hash) end return EncodingService:Base64Decode(buffer.fromstring(r.Body)) end

-- asset già pubblicati: hash -> id --------------------------------------------------------
local assets = {}
local keep = {} -- riferimenti forti a EditableImage/EditableMesh usati in anteprima
local function assetError(e) if type(e) == "table" then if e.Code == "NotAllowed" then return "Studio non permette ancora ai plugin locali di creare asset: attiva File > Studio Settings > Advanced > \"Allow Local Plugins To Create Assets\" e riprova." end return tostring(e.Code) .. ": " .. tostring(e.Message) end return tostring(e) end
local function publish(obj, kind, name, creator)
	for try = 1, 4 do
		local o = { Name = string.sub(name, 1, 48), Description = "Creato con Fucina" } if creator and creator.id then o.CreatorId = creator.id o.CreatorType = Enum.AssetCreatorType[creator.type] end
		local ok, r = pcall(function() return AssetService:CreatePlatformContentAsync(obj, kind, o) end)
		if ok then return tonumber(string.match(r.Uri, "rbxassetid://(%d+)")) end
		if type(r) == "table" and r.Code == "RateLimited" and try < 4 then task.wait(r.RetryAfter or 30) elseif type(r) == "table" and r.Code == "UploadFailed" and r.Retryable and try < 4 then task.wait(3) else error(assetError(r), 0) end
	end
end
local function imageObj(hash, size) if keep[hash] then return keep[hash] end local px = blob(hash) local w = size local h = size if buffer.len(px) ~= size * size * 4 then w = 64 h = buffer.len(px) // 256 end local im = AssetService:CreateEditableImage({ Size = Vector2.new(w, h) }) im:WritePixelsBuffer(Vector2.zero, Vector2.new(w, h), px) keep[hash] = im return im end
local function meshObj(hash)
	if keep[hash] then return keep[hash] end local b = blob(hash) local nv, ni = buffer.readu32(b, 0), buffer.readu32(b, 4) local m = AssetService:CreateEditableMesh() local vi, na, ua, ca = table.create(nv), table.create(nv), table.create(nv), table.create(nv) local f = buffer.readf32
	local white = true for i = 0, nv - 1 do local o = 8 + i * 48 if f(b, o + 32) < 0.999 or f(b, o + 36) < 0.999 or f(b, o + 40) < 0.999 then white = false break end end
	for i = 0, nv - 1 do local o = 8 + i * 48 vi[i + 1] = m:AddVertex(Vector3.new(f(b, o), f(b, o + 4), f(b, o + 8))) na[i + 1] = m:AddNormal(Vector3.new(f(b, o + 12), f(b, o + 16), f(b, o + 20))) ua[i + 1] = m:AddUV(Vector2.new(f(b, o + 24), f(b, o + 28))) if not white then ca[i + 1] = m:AddColor(Color3.new(f(b, o + 32), f(b, o + 36), f(b, o + 40)), 1) end if i % 4000 == 3999 then task.wait() end end
	local t0 = 8 + nv * 48 for t = 0, ni // 3 - 1 do local o = t0 + t * 12 local a, c, d = buffer.readu32(b, o) + 1, buffer.readu32(b, o + 4) + 1, buffer.readu32(b, o + 8) + 1 local ok, id = pcall(m.AddTriangle, m, vi[a], vi[c], vi[d]) if ok then m:SetFaceNormals(id, { na[a], na[c], na[d] }) m:SetFaceUVs(id, { ua[a], ua[c], ua[d] }) if not white then m:SetFaceColors(id, { ca[a], ca[c], ca[d] }) end end if t % 3000 == 2999 then task.wait() end end
	keep[hash] = m return m
end
local function imageContent(hash, size) local id = assets[hash] if id then return Content.fromUri("rbxassetid://" .. id) end return Content.fromObject(imageObj(hash, size)) end
local function meshContent(hash) local id = assets[hash] if id then return Content.fromUri("rbxassetid://" .. id) end return Content.fromObject(meshObj(hash)) end

-- costruzione delle istanze ---------------------------------------------------------------------
local function nr(v) return NumberRange.new(math.min(v[1], v[2]), math.max(v[1], v[2])) end
local function v3(v) return Vector3.new(v[1], v[2], v[3]) end
local function c3(v) return Color3.new(v[1], v[2], v[3]) end
local function ns(v) local k = {} for i, p in v.points do k[i] = NumberSequenceKeypoint.new(p[1], p[2], p[3] or 0) end return NumberSequence.new(k) end
local function cs(v) local k = {} for i, p in v.colors do k[i] = ColorSequenceKeypoint.new(p[1], Color3.new(p[2], p[3], p[4])) end return ColorSequence.new(k) end
local function set(i, k, v, warnings) local ok, e = pcall(function() i[k] = v end) if not ok and warnings then warnings[k] = tostring(e) end return ok end
local function carrier(name, size) local p = Instance.new("Part") p.Name = name p.Size = size or Vector3.new(0.05, 0.05, 0.05) p.Transparency = 1 p.Anchored = true p.CanCollide = false p.CanQuery = false p.CanTouch = false p.CastShadow = false return p end
local function first(l, k) local c = l.c[k] if c then if #c[1] == 2 then return c[1][2] end return { c[1][2], c[1][3], c[1][4] } end return l.p[k] end

local B = {}
function B.emitter(l, pk, con, w)
	local s = v3(first(l, "size")) local p = carrier("e", Vector3.new(math.max(s.X, 0.05), math.max(s.Y, 0.05), math.max(s.Z, 0.05))) local e = Instance.new("ParticleEmitter") e.Enabled = false
	for _, k in { "Rate", "Drag", "LightEmission", "LightInfluence", "Brightness", "ZOffset", "VelocityInheritance", "TimeScale", "ShapePartial" } do set(e, k, first(l, k), w) end
	for _, k in { "Lifetime", "Speed", "Rotation", "RotSpeed" } do set(e, k, nr(l.p[k]), w) end for _, k in { "Size", "Transparency", "Squash" } do set(e, k, ns(l.p[k]), w) end for _, k in { "LockedToPart", "WindAffectsDrag" } do set(e, k, l.p[k], w) end
	set(e, "Color", cs(l.p.Color), w) set(e, "SpreadAngle", Vector2.new(l.p.SpreadAngle[1], l.p.SpreadAngle[2]), w) set(e, "Acceleration", v3(first(l, "Acceleration")), w) e.EmissionDirection = Enum.NormalId[l.p.EmissionDirection] e.Orientation = Enum.ParticleOrientation[l.p.Orientation] e.Shape = Enum.ParticleEmitterShape[l.p.Shape] e.ShapeStyle = Enum.ParticleEmitterShapeStyle[l.p.ShapeStyle] e.ShapeInOut = Enum.ParticleEmitterShapeInOut[l.p.ShapeInOut]
	if con[l.p.Texture] then set(e, "TextureContent", con[l.p.Texture], w) local im = pk.images[l.p.Texture] if im.cols * im.rows > 1 then local n = im.cols == im.rows and ({ [2] = "Grid2x2", [4] = "Grid4x4", [8] = "Grid8x8" })[im.cols] e.FlipbookLayout = Enum.ParticleFlipbookLayout[n or "Custom"] if not n then set(e, "FlipbookSizeX", im.cols, w) set(e, "FlipbookSizeY", im.rows, w) end e.FlipbookMode = Enum.ParticleFlipbookMode[l.p.FlipbookMode] set(e, "FlipbookFramerate", nr(l.p.FlipbookFramerate), w) set(e, "FlipbookStartRandom", l.p.FlipbookStartRandom, w) set(e, "FlipbookBlendFrames", l.p.FlipbookBlendFrames, w) end end
	local er = false for _, q in l.p.AlphaErosion.points do er = er or q[2] > 0 end if er then set(e, "AlphaErosion", ns(l.p.AlphaErosion), w) end
	for _, x in { "Detail", "Warp" } do if l.p[x .. "Enabled"] and con[l.p[x .. "Texture"]] then set(e, x .. "Enabled", true, w) set(e, x .. "Content", con[l.p[x .. "Texture"]], w) set(e, x .. "Size", ns(l.p[x .. "Size"]), w) set(e, x .. "ScrollSpeedX", ns(l.p[x .. "ScrollSpeedX"]), w) set(e, x .. "ScrollSpeedY", ns(l.p[x .. "ScrollSpeedY"]), w) set(e, x .. "Rotation", nr(l.p[x .. "Rotation"]), w) set(e, x .. "RotSpeed", nr(l.p[x .. "RotSpeed"]), w) set(e, if x == "Detail" then "DetailWarpStrength" else "BaseWarpStrength", ns(l.p[if x == "Detail" then "DetailWarpStrength" else "BaseWarpStrength"]), w) end end
	e:SetAttribute("EmitCount", l.p.EmitCount) e.Parent = p return p
end
local function meshPart(hash, pk) local info = pk.meshes[hash] local p = AssetService:CreateMeshPartAsync(meshContent(hash), { CollisionFidelity = Enum.CollisionFidelity.Box }) p.Size = v3(info.size) p:SetAttribute("Center", v3(info.center)) p.Anchored = true p.CanCollide = false p.CanQuery = false p.CanTouch = false p.CastShadow = false return p end
function B.mesh(l, pk, con, w)
	local function one(hash)
		local p = meshPart(hash, pk) p.DoubleSided = l.p.DoubleSided local sf, tx = l.p.surface, con[l.p.texture] p.Color = c3(first(l, "Color"))
		if sf == "decal" then p.Transparency = 1 local d = Instance.new("Decal") set(d, "TextureContent", tx, w) d.Parent = p
		elseif sf == "energia" then p.Material = Enum.Material.Neon p.DoubleSided = false if tx then p.Color = Color3.new(0, 0, 0) local d = Instance.new("Decal") set(d, "TextureContent", tx, w) d.Parent = p end
		elseif sf == "neon" then p.Material = Enum.Material.Neon elseif sf == "forcefield" then p.Material = Enum.Material.ForceField if tx then set(p, "TextureContent", tx, w) end elseif sf == "glass" then p.Material = Enum.Material.Glass if tx then set(p, "TextureContent", tx, w) end
		else p.Material = Enum.Material.SmoothPlastic if tx then local im = pk.images[l.p.texture] if next(im.maps) then local m = { ColorMap = tx } for k, h in im.maps do m[({ normal = "NormalMap", roughness = "RoughnessMap", metalness = "MetalnessMap", emissive = "EmissiveMask" })[k]] = imageContent(h, im.size) end local ok, sa = pcall(function() return AssetService:CreateSurfaceAppearanceAsync(m) end) if ok then sa.Parent = p else w.SurfaceAppearance = tostring(sa) set(p, "TextureContent", tx, w) end else set(p, "TextureContent", tx, w) end end end return p
	end
	if #l.meshes == 1 then return one(l.meshes[1]) end local f = Instance.new("Folder") for i, h in l.meshes do local p = one(h) p.Name = tostring(i) p.Parent = f end return f
end
function B.beam(l, _, con, w)
	local p = carrier("b") local a, b = Instance.new("Attachment"), Instance.new("Attachment") a.Name = "A0" b.Name = "A1" a.Parent = p b.Parent = p b.Position = Vector3.new(0, 0, -1) local e = Instance.new("Beam") e.Attachment0 = a e.Attachment1 = b
	for _, k in { "Width0", "Width1", "CurveSize0", "CurveSize1", "Segments", "ZOffset", "LightEmission", "LightInfluence", "Brightness", "TextureLength", "TextureSpeed" } do set(e, k, first(l, k), w) end set(e, "FaceCamera", l.p.FaceCamera, w) e.TextureMode = Enum.TextureMode[l.p.TextureMode] e.Color = cs(l.p.Color) e.Transparency = ns(l.p.Transparency) if con[l.p.Texture] then set(e, "TextureContent", con[l.p.Texture], w) end e.Parent = p return p
end
function B.trail(l, _, con, w)
	local p = carrier("t") local a, b = Instance.new("Attachment"), Instance.new("Attachment") a.Position = v3(l.p.a0) b.Position = v3(l.p.a1) a.Parent = p b.Parent = p local e = Instance.new("Trail") e.Attachment0 = a e.Attachment1 = b e.Enabled = false
	for _, k in { "Lifetime", "MinLength", "LightEmission", "LightInfluence", "Brightness", "TextureLength" } do set(e, k, first(l, k), w) end set(e, "FaceCamera", l.p.FaceCamera, w) e.TextureMode = Enum.TextureMode[l.p.TextureMode] e.Color = cs(l.p.Color) e.Transparency = ns(l.p.Transparency) e.WidthScale = ns(l.p.WidthScale) if con[l.p.Texture] then set(e, "TextureContent", con[l.p.Texture], w) end e.Parent = p return p
end
function B.light(l) local p = carrier("l") local e = Instance.new(l.p.type .. "Light") e.Brightness = first(l, "Brightness") e.Range = first(l, "Range") e.Color = c3(first(l, "Color")) e.Shadows = l.p.Shadows if l.p.type ~= "Point" then e.Angle = first(l, "Angle") e.Face = Enum.NormalId.Front end e.Parent = p return p end
function B.debris(l, pk, con, w) if not l.meshes then return nil end local p = meshPart(l.meshes[1], pk) local en, tx = l.p.material == "Energy", con[l.p.texture] p.Material = if en then Enum.Material.Neon else Enum.Material[l.p.material] p.Color = c3(first(l, "Color")) if en and tx then p.Color = Color3.new(0, 0, 0) local d = Instance.new("Decal") set(d, "TextureContent", tx, w) d.Parent = p end return p end

local function buildClip(c)
	local ks = Instance.new("KeyframeSequence") ks.Name = c.name ks.Loop = c.loop ks.Priority = Enum.AnimationPriority[c.priority] local at = {} local times = {} local function slot(t) local k = math.floor(t * 10000 + 0.5) if not at[k] then at[k] = { t = t, p = {}, m = {} } times[#times + 1] = k end return at[k] end
	for _, tr in c.tracks do for _, k in tr.keys do slot(k[1]).p[tr.part] = CFrame.new(table.unpack(k[2])) end end for _, m in c.markers do table.insert(slot(m[1]).m, m) end slot(0) slot(c.len) table.sort(times)
	for _, k in times do local s = at[k] local kf = Instance.new("Keyframe") kf.Time = s.t local poses = {} local function get(n) if poses[n] then return poses[n] end local p = Instance.new("Pose") p.Name = n p.Weight = 0 p.EasingStyle = Enum.PoseEasingStyle.Linear poses[n] = p local par = c.parents[n] or (if n == "Weapon" then "RightHand" elseif n == "HumanoidRootPart" then nil else "HumanoidRootPart") if par then p.Parent = get(par) else p.Parent = kf end return p end get("HumanoidRootPart") for n, cf in s.p do local p = get(n) p.CFrame = cf p.Weight = 1 end for _, m in s.m do local x = Instance.new("KeyframeMarker") x.Name = m[2] x.Value = m[3] x.Parent = kf end kf.Parent = ks end return ks
end
local function folder(parent, name) local f = parent:FindFirstChild(name) if not f then f = Instance.new("Folder") f.Name = name f.Parent = parent end return f end
local lastBuilt
-- un parametro animato ha comunque un valore iniziale: serve per le proprieta' che in Roblox non cambiano nel tempo
local function normal(layers) for _, l in layers do for k, c in l.c do if l.p[k] == nil then l.p[k] = if #c[1] == 2 then c[1][2] else { c[1][2], c[1][3], c[1][4] } end end end end
local function build(job, say)
	normal(job.package.layers) local pk, w = job.package, {} for h, id in job.assets or {} do assets[h] = id end local ids = {}
	if job.publish then
		local n, i = 0, 0 for _ in pk.images do n += 1 end for _ in pk.meshes do n += 1 end
		for _, im in pk.images do i += 1 if not assets[im.hash] then say(("Pubblico texture %d/%d: %s"):format(i, n, im.name)) assets[im.hash] = publish(imageObj(im.hash, im.size), Enum.AssetType.Image, im.name, job.creator) ids[im.hash] = assets[im.hash] end for k, h in im.maps do if not assets[h] then assets[h] = publish(imageObj(h, im.size), Enum.AssetType.Image, im.name .. " " .. k, job.creator) ids[h] = assets[h] end end end
		for h, m in pk.meshes do i += 1 if not assets[h] then say(("Pubblico mesh %d/%d: %s"):format(i, n, m.name)) assets[h] = publish(meshObj(h), Enum.AssetType.Mesh, m.name, job.creator) ids[h] = assets[h] end end
	end
	say("Costruisco " .. pk.title) local rec = History:TryBeginRecording("Fucina: " .. pk.title) local ok, err = pcall(function()
		local root = folder(ReplicatedStorage, "Fucina") local pl = root:FindFirstChild("Player") if not pl or pl:GetAttribute("Version") ~= job.runtimeHash then if pl then pl:Destroy() end pl = Instance.new("ModuleScript") pl.Name = "Player" pl.Source = getJson("/studio/runtime").source pl:SetAttribute("Version", job.runtimeHash) pl.Parent = root end
		local con = {} for k, im in pk.images do con[k] = imageContent(im.hash, im.size) end local f = Instance.new("Folder") f.Name = pk.name f:SetAttribute("Titolo", pk.title) f:SetAttribute("Durata", pk.dur) f:SetAttribute("Pubblicato", job.publish == true) local tx, tp = Instance.new("Folder"), Instance.new("Folder") tx.Name = "Textures" tp.Name = "Templates" tx.Parent = f tp.Parent = f
		for k, c in con do local d = Instance.new("Decal") d.Name = k set(d, "TextureContent", c, w) d.Parent = tx end for _, l in pk.layers do if B[l.kind] then local i = B[l.kind](l, pk, con, w) if i then i.Name = tostring(l.id) i:SetAttribute("Livello", l.name) i.Parent = tp end end end
		local data = HttpService:JSONEncode({ dur = pk.dur, loop = pk.loop, images = pk.images, layers = pk.layers }) local ms = Instance.new("ModuleScript") ms.Name = "Timeline" ms.Source = "return [==[" .. data .. "]==]" ms:SetAttribute("Hash", job.hash) ms.Parent = f
		if type(pk.clip) == "table" then local ks = buildClip(pk.clip) local old = folder(folder(ServerStorage, "Fucina"), "Clips"):FindFirstChild(ks.Name) if old then old:Destroy() end ks.Parent = ServerStorage.Fucina.Clips local h = job.clipHash if job.publish and not assets[h] then say("Pubblico animazione: " .. pk.clip.name) assets[h] = publish(ks, Enum.AssetType.Animation, pk.clip.name, job.creator) ids[h] = assets[h] end local a = Instance.new("Animation") a.Name = "Animation" a.AnimationId = if assets[h] then "rbxassetid://" .. assets[h] else "" a:SetAttribute("Clip", ks.Name) a:SetAttribute("Rig", pk.clip.rig) a.Parent = f end
		local dst = folder(root, "Effects") local old = dst:FindFirstChild(pk.name) if old then old:Destroy() end f.Parent = dst lastBuilt = f
	end) if rec then History:FinishRecording(rec, if ok then Enum.FinishRecordingOperation.Commit else Enum.FinishRecordingOperation.Cancel) end if not ok then error(err, 0) end local wl = {} for k, m in w do wl[#wl + 1] = k .. ": " .. m end return { ids = ids, path = lastBuilt:GetFullName(), warnings = wl, layers = #lastBuilt.Templates:GetChildren() }
end
local playing
-- personaggio di prova per l'anteprima in modalita' Edit: esegue la clip vera, poi sparisce
local function dummyFor(e, at)
	local an = e:FindFirstChildWhichIsA("Animation") local store = ServerStorage:FindFirstChild("Fucina") local ks = an and store and store:FindFirstChild("Clips") and store.Clips:FindFirstChild(an:GetAttribute("Clip") or "") if not ks then return nil end
	local rig = an:GetAttribute("Rig") or "R15" local ok, m = pcall(function()
		if rig == "R15" or rig == "R6" then return game:GetService("Players"):CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType[rig]) end
		local src = workspace:FindFirstChild(rig, true) return src and src:IsA("Model") and src:Clone() or nil
	end) if not ok or not m then return nil end
	m.Name = "FucinaManichino" m.Archivable = false local hrp = m:FindFirstChild("HumanoidRootPart") or m.PrimaryPart if not hrp then m:Destroy() return nil end hrp.Anchored = true m.Parent = workspace
	local hum = m:FindFirstChildOfClass("Humanoid") local up = hrp.Size.Y / 2 + (if hum and hum.HipHeight > 0 then hum.HipHeight else 2) m:PivotTo(at * CFrame.new(0, up, 0)) local ok2, id = pcall(function() return KSP:RegisterKeyframeSequence(ks) end) return m, ok2 and id or nil
end
local function preview(name, where)
	local root = ReplicatedStorage:FindFirstChild("Fucina") local e = if name then root and root.Effects:FindFirstChild(name) else lastBuilt if not e then error("nessun effetto da mostrare", 0) end if playing then playing:Stop() playing = nil end
	local m = root.Player:Clone() m.Parent = root local F = require(m) m.Parent = nil local at = where if not at then local c = workspace.CurrentCamera local r = workspace:Raycast(c.CFrame.Position, c.CFrame.LookVector * 300) local q = if r then r.Position else c.CFrame.Position + c.CFrame.LookVector * 30 local v = c.CFrame.LookVector at = CFrame.new(q) * CFrame.Angles(0, math.atan2(-v.X, -v.Z), 0) end
	local dm, id = dummyFor(e, at) local h = F.play(e, dm or at, { Edit = true, Once = true, NoCamera = true, AnimationId = id }) if dm then h.Ended:Connect(function() dm:Destroy() end) end playing = h return h
end
local function sendRig() local m = Selection:Get()[1] if not m or not m:IsA("Model") then error("seleziona il Model del personaggio", 0) end local parts, joints, ix = {}, {}, {} for _, p in m:GetDescendants() do if p:IsA("BasePart") then parts[#parts + 1] = { name = p.Name, size = { p.Size.X, p.Size.Y, p.Size.Z }, color = { p.Color.R, p.Color.G, p.Color.B } } ix[p] = #parts end end for _, j in m:GetDescendants() do if j:IsA("Motor6D") and ix[j.Part0] and ix[j.Part1] then joints[#joints + 1] = { name = j.Name, p0 = ix[j.Part0] - 1, p1 = ix[j.Part1] - 1, c0 = { j.C0:GetComponents() }, c1 = { j.C1:GetComponents() } } end end return http("POST", "/studio/rig", { name = m.Name, parts = parts, joints = joints }) end
local function run(job, say) if job.kind == "build" then local r = build(job, say) if job.preview then preview() end return r elseif job.kind == "preview" then preview(job.name) return {} elseif job.kind == "ping" then return { place = game.Name, placeId = game.PlaceId } end error("lavoro sconosciuto: " .. tostring(job.kind), 0) end
if HEADLESS then return { run = run, get = getJson, http = http, preview = preview } end

-- interfaccia ---------------------------------------------------------------------------------------
local bar = plugin:CreateToolbar("Fucina") local btn = bar:CreateButton("Fucina", "Apre o chiude il pannello di Fucina", "rbxasset://textures/particles/fire_main.dds") btn.ClickableWhenViewportHidden = true
local gui = plugin:CreateDockWidgetPluginGuiAsync("Fucina", DockWidgetPluginGuiInfo.new(Enum.InitialDockState.Right, true, false, 280, 260, 220, 180)) gui.Title = "Fucina"
local bg = Instance.new("Frame") bg.Size = UDim2.fromScale(1, 1) bg.BorderSizePixel = 0 bg.BackgroundColor3 = Color3.fromRGB(24, 25, 31) bg.Parent = gui local lay = Instance.new("UIListLayout") lay.Padding = UDim.new(0, 8) lay.SortOrder = Enum.SortOrder.LayoutOrder lay.Parent = bg local pad = Instance.new("UIPadding") pad.PaddingLeft = UDim.new(0, 12) pad.PaddingRight = UDim.new(0, 12) pad.PaddingTop = UDim.new(0, 12) pad.Parent = bg
local posto = 0 local function ordine() posto += 1 return posto end
local function text(s, h, c) local t = Instance.new("TextLabel") t.LayoutOrder = ordine() t.BackgroundTransparency = 1 t.Size = UDim2.new(1, 0, 0, h) t.Font = Enum.Font.GothamMedium t.TextSize = 13 t.TextWrapped = true t.TextXAlignment = Enum.TextXAlignment.Left t.TextYAlignment = Enum.TextYAlignment.Top t.TextColor3 = c or Color3.fromRGB(222, 224, 232) t.Text = s t.Parent = bg return t end
local head = text("Non collegato", 18) local info = text("Apri l'app Fucina sul PC.", 60, Color3.fromRGB(150, 154, 170))
local function button(s, f) local b = Instance.new("TextButton") b.LayoutOrder = ordine() b.Size = UDim2.new(1, 0, 0, 30) b.BackgroundColor3 = Color3.fromRGB(255, 122, 48) b.TextColor3 = Color3.fromRGB(20, 14, 10) b.Font = Enum.Font.GothamBold b.TextSize = 13 b.Text = s b.AutoButtonColor = true b.Parent = bg Instance.new("UICorner", b).CornerRadius = UDim.new(0, 6) b.Activated:Connect(function() task.spawn(function() local ok, e = pcall(f) if not ok then info.Text = tostring(e) end end) end) return b end
button("Rivedi l'ultimo effetto", function() preview() end) button("Invia il rig selezionato a Fucina", function() sendRig() info.Text = "Rig inviato." end)
-- il pulsante della barra apre e chiude solo il pannello: il collegamento resta attivo anche a pannello chiuso
local on, alive = plugin:GetSetting("fucina_pausa") ~= true, true
local pausa pausa = button("", function() on = not on plugin:SetSetting("fucina_pausa", not on) pausa.Text = if on then "Metti in pausa il collegamento" else "Riprendi il collegamento" end)
pausa.Text = if on then "Metti in pausa il collegamento" else "Riprendi il collegamento"
btn.Click:Connect(function() gui.Enabled = not gui.Enabled end) gui:GetPropertyChangedSignal("Enabled"):Connect(function() btn:SetActive(gui.Enabled) end) btn:SetActive(gui.Enabled)
plugin.Unloading:Connect(function() alive = false if playing then playing:Stop() end end)
task.spawn(function() local wait_, prima = 1, nil while alive do if not on then head.Text = "In pausa" info.Text = "Premi il pulsante qui sotto per riprendere." prima = nil task.wait(1) continue end local ok, r = pcall(function() return http("GET", "/studio/poll?place=" .. HttpService:UrlEncode(game.Name) .. "&v=" .. VERSION) end)
	if not ok or not r.Success then head.Text = "Non collegato" if ok then info.Text = "Fucina ha rifiutato la connessione (" .. r.StatusCode .. "). Reinstalla il plugin dall'app." else local e = tostring(r) info.Text = if string.find(e, "ConnectFail") then "Apri l'app Fucina sul PC: mi collego da solo." else "Studio non riesce a parlare con Fucina: " .. e end prima = false task.wait(wait_) wait_ = math.min(wait_ * 1.6, 3) continue end wait_ = 1 head.Text = "Collegato a Fucina" if not prima then prima = true info.Text = "Pronto. In Fucina premi Invia a Studio." end local job = HttpService:JSONDecode(r.Body) if job.kind then local ok2, res = pcall(run, job, function(s) info.Text = s http("POST", "/studio/progress", { job = job.id, text = s }) end) local out = if ok2 then { job = job.id, ok = true, result = res } else { job = job.id, ok = false, error = tostring(res) } info.Text = if ok2 then "Fatto: " .. tostring(job.title or job.kind) else tostring(res) pcall(http, "POST", "/studio/result", out) end end end)
