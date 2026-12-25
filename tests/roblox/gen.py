#!/usr/bin/env python3
"""Prepara i dati per il banco di prova: dump ufficiale delle API -> data.luau, lavori dell'app -> case_*.luau.
Uso: gen.py <API-Dump.json> [preset | tutto | lib:<elemento della libreria> ...]   (con `fucina --headless` avviato)"""
import json, os, re, sys, urllib.request, base64
here = os.path.dirname(os.path.abspath(__file__)); dump = json.load(open(sys.argv[1])); C = {c["Name"]: c for c in dump["Classes"]}
src = open(f"{here}/../../studio/Plugin.luau").read() + open(f"{here}/../../studio/Player.luau").read()
use = set(re.findall(r'"([A-Z][A-Za-z0-9]+)"', src)) & set(C) | {"DataModel", "Workspace", "Camera", "Model", "Humanoid", "Animator", "AnimationTrack", "PointLight", "SpotLight", "SurfaceLight", "Terrain", "PlayerGui", "Player", "Plugin", "PluginToolbar", "PluginToolbarButton", "DockWidgetPluginGui", "SurfaceAppearance", "Part", "MeshPart", "Folder", "ModuleScript", "Sound", "Decal", "Highlight", "HumanoidDescription", "KeyframeSequence", "Keyframe", "Pose", "KeyframeMarker"}
for n in list(use):
    while n in C: use.add(n); n = C[n]["Superclass"]
q = lambda s: json.dumps(s); out = ["return { classes = {"]
def sec(m, k): s = m.get("Security", "None"); s = s if isinstance(s, str) else s.get(k, "None"); return s
for n in sorted(use):
    c = C[n]; P, F, E = [], [], []
    for m in c["Members"]:
        t = m.get("Tags") or []; k = m["MemberType"]
        if k == "Property": P.append(f'[{q(m["Name"])}]={{t={q(m["ValueType"]["Name"])},c={q(m["ValueType"]["Category"])}' + (",ro=true" if "ReadOnly" in t or "NotScriptable" in t else "") + (f',w={q(sec(m, "Write"))}' if sec(m, "Write") != "None" else "") + "}")
        elif k == "Function": F.append(f'[{q(m["Name"])}]={{n={len(m["Parameters"])}' + (f',s={q(sec(m, "Read"))}' if sec(m, "Read") != "None" else "") + "}")
        elif k == "Event": E.append(f'[{q(m["Name"])}]=true')
    out.append(f'[{q(n)}]={{super={q(c["Superclass"])},' + ("nocreate=true," if "NotCreatable" in (c.get("Tags") or []) else "") + f'props={{{",".join(P)}}},fns={{{",".join(F)}}},events={{{",".join(E)}}}}},')
out.append("}, enums = {"); en = set(re.findall(r"Enum\.([A-Za-z]+)", src)) | {m["ValueType"]["Name"] for n in use for m in C[n]["Members"] if m["MemberType"] == "Property" and m["ValueType"]["Category"] == "Enum"}
for e in dump["Enums"]:
    if e["Name"] in en: out.append(f'[{q(e["Name"])}]={{' + ",".join(f'[{q(i["Name"])}]={i["Value"]}' for i in e["Items"]) + "},")
out.append("} }"); open(f"{here}/data.luau", "w").write("\n".join(out)); print(len(use), "classi,", os.path.getsize(f"{here}/data.luau") // 1024, "KB")
home = os.environ.get("FUCINA_HOME") or os.path.expanduser("~/.config/Fucina"); cfg = json.load(open(f"{home}/config.json")); op = urllib.request.build_opener(urllib.request.ProxyHandler({}))
def http(p, b=None): return op.open(urllib.request.Request(f"http://127.0.0.1:{cfg['port']}{p}", None if b is None else json.dumps(b).encode(), {"X-Fucina": cfg["token"], "Content-Type": "application/json"}), timeout=900).read()
def call(t, **a):
    r = json.loads(http("/api/" + t, a)); assert r["ok"], r; return r["result"]
def long(s): n = 1
def lit(s):
    n = 1
    while "]" + "=" * n + "]" in s: n += 1
    return "[" + "=" * n + "[" + ("\n" if s.startswith("\n") else "") + s + "]" + "=" * n + "]"
def everything():
    """Un effetto con tutti i tipi di livello, ogni parametro diverso dal valore iniziale e ogni opzione degli elenchi."""
    call("file", action="new"); ops = [{"op": "new", "type": "graph", "id": "tx", "name": "Tx", "params": {"size": "64"}, "nodes": [{"kind": "t.glow"}]}, {"op": "new", "type": "graph", "id": "pbr", "name": "Pbr", "params": {"size": "128", "maps": "pbr"}, "nodes": [{"kind": "t.noise"}]}] + [{"op": "new", "type": "graph", "id": f"fb{f}", "name": f"Fb {f}", "params": {"size": "256", "flipbook": f, "loop": i % 2 == 0}, "nodes": [{"kind": "t.flame"}]} for i, f in enumerate(["2x2", "4x4", "5x5", "6x6", "8x8"])]
    ops += [{"op": "new", "type": "mesh", "id": "ms", "name": "Ms", "gen": "g.crescent", "mods": [{"kind": "m.color"}]}, {"op": "new", "type": "mesh", "id": "mo", "name": "Mo", "gen": "g.ring", "params": {"radius": {"keys": [[0, 2], [1, 5]]}}}, {"op": "new", "type": "clip", "id": "cl", "name": "Cl", "params": {"length": 1.0}}, {"op": "pose", "clip": "cl", "t": 0.3, "joints": {"RightUpperArm": [90, 0, 0], "Head": [0, 20, 0]}, "hips": [0, -0.4, 0]}, {"op": "ik", "clip": "cl", "effector": "LeftFoot", "t": 0, "p": [-0.6, 0, -0.4]}, {"op": "marker", "clip": "cl", "t": 0.3, "name": "Hit", "value": "x"}]; call("edit", ops=ops)
    gr = ["tx", "fb2x2", "pbr", "fb4x4", "fb5x5", "fb6x6", "fb8x8"]; L = []; sc = call("schema"); kinds = [k for c in sc["layers"].values() for k in c]
    for k in kinds:
        P = call("schema", kinds=[k])[0]["params"]; nv = max([len(p.get("options", [])) if p["type"] == "enum" else 1 for p in P] + [7 if k in ("emitter", "mesh") else 2])
        for v in range(1 if k == "rig" else nv):
            q = {}
            for i, p in enumerate(P):
                n, t = p["name"], p["type"]; lo, hi = p.get("range", [0, 1]); lo, hi = max(lo, -40), min(hi, 40); mid = lo + (hi - lo) * [0.62, 0.31, 0.8, 0.12][(v + i) % 4]
                if t == "enum": q[n] = p["options"][v % len(p["options"])]
                elif t == "rig part": q[n] = p["options"][(v * 3 + i) % len(p["options"])] if v else "world"
                elif t == "asset": q[n] = {"graph": gr[v % len(gr)], "mesh": "mo" if v == 3 else "ms", "clip": "cl"}.get(p["asset"], "")
                elif t == "bool": q[n] = (v + i) % 2 == 0
                elif t == "int": q[n] = max(int(p["range"][0]), min(int(mid), {"copies": 3, "count": 6, "rings": 2, "branches": 3, "strands": 2, "segments": 6, "burst_repeat": 3, "EmitCount": 9, "Segments": 30, "morph_frames": 5 if v == 3 else 1}.get(n, 99)))
                elif t == "float": q[n] = {"keys": [[0, lo + (hi - lo) * 0.1, "expo.out"], [0.4, mid, "auto"], [0.8, lo + (hi - lo) * 0.3]]} if v == 1 and n not in ("Lifetime", "interval", "life", "refresh", "MinLength") else {"interval": 0.1, "life": 0.3, "Lifetime": 0.4}.get(n, mid)
                elif t == "vec2": q[n] = sorted([lo + (hi - lo) * 0.3, mid]) if n not in ("life", "Lifetime") else [0.2, 0.5]
                elif t == "vec3": q[n] = [mid * 0.1, abs(mid) * 0.05 + 1, -mid * 0.1] if v != 1 else {"keys": [[0, [0, 1, 0], "back.out"], [0.6, [1, 2, 3]]]}
                elif t == "color": q[n] = ["#ff8040", "#40ff80", "#8040ff"][v % 3] if v != 1 else {"keys": [[0, "#ffffff"], [0.5, "#2040ff"]]}
                elif t == "curve": q[n] = {"points": [[0, lo, 0], [0.3, mid, (hi - lo) * 0.05], [1, lo + (hi - lo) * 0.5, 0]]}
                elif t == "gradient": q[n] = {"colors": [[j / 24, "#%02x%02x%02x" % (j * 10, 255 - j * 9, 128)] for j in range(25)]}
                elif t == "text": q[n] = {"SoundId": "rbxassetid://1", "name": f"Ev{v}"}.get(n, "x")
            if k == "rig": q = {"clip": "cl", "weapon": "katana"} # posizione, velocita' e ritardo del personaggio li decide il gioco
            L.append({"op": "layer_add", "kind": k, "name": f"{k} {v}", "start": 0.05 * v, "dur": 0.8 if k != "rig" else 1.0, "params": q, **({"sync": "Hit"} if v == 2 else {})})
    e = call("edit", ops=[{"op": "new", "type": "effect", "name": "Tutto", "dur": 1.5}] + L); print("  tutto:", len(L), "livelli", e.get("problems", "")); return e["done"][0]["id"]
for pre in sys.argv[2:] or [p["id"] for p in call("schema")["presets"]] + ["tutto"]:
    if pre == "tutto": eff = everything()
    elif pre == "aperto": eff = call("project")["viewing"]["effect"] # quello che c'è già nell'app
    elif pre.startswith("lib:"): call("file", action="new"); i = pre[4:]; pre = "lib_" + re.sub("[^a-z0-9]+", "_", i.split("/")[-1]); eff = call("library", action="add", id=i)["effect"]
    else: call("file", action="new"); eff = call("edit", ops=[{"op": "preset", "id": pre}])["done"][0]["effect"]
    if pre == "explosion": call("edit", ops=[{"op": "sim_set", "sim": s["id"], "params": {"res": "48"}} for s in call("project")["sims"]])
    call("studio", action="send", effect=eff, wait=0); job = json.loads(http("/studio/poll?place=prova")); pk = job["package"]; files = {}
    hs = [i["hash"] for i in pk["images"].values()] + [h for i in pk["images"].values() for h in i["maps"].values()] + list(pk["meshes"])
    for h in dict.fromkeys(hs): b = http("/studio/blob/" + h).decode(); files["/studio/blob/" + h] = b if h in pk["meshes"] else f"#LEN:{len(base64.b64decode(b))}"
    n = max(2, int(pk["dur"] * 60) + 8); st = call("state", effect=eff, times=[round(i / 60, 6) for i in range(n)], full=True)
    open(f"{here}/case_{pre}.luau", "w").write("return { job = " + lit(json.dumps(job)) + ", state = " + lit(json.dumps(st)) + ", files = {" + ",".join(f"[{q(k)}]={lit(v)}" for k, v in files.items()) + "} }"); print(pre, len(pk["layers"]), "livelli", len(pk["images"]), "texture", len(pk["meshes"]), "mesh", os.path.getsize(f"{here}/case_{pre}.luau") // 1024, "KB")
