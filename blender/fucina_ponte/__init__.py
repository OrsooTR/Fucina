# Fucina <-> Blender: modelli, materiali, movimento, personaggi e interi effetti passano da un programma all'altro.
# Lo stesso file è l'add-on, il suo installatore (-- --installa) e il convertitore senza finestra (-- --converti file uscita.json).
# SPDX-License-Identifier: GPL-3.0-or-later
bl_info = {"name": "Fucina", "author": "Fucina", "version": (1, 1, 0), "blender": (4, 2, 0), "location": "Vista 3D > barra laterale (N) > Fucina", "description": "Collegamento dal vivo con Fucina, l'app per VFX e animazioni Roblox", "category": "Import-Export"}
VERSIONE = "1.1.0"

import base64, contextlib, hashlib, http.client, json, math, os, queue, struct, sys, tempfile, threading, time, traceback, uuid, zlib
from urllib.parse import quote
import bpy
import numpy as np
from bpy.app.handlers import persistent
from mathutils import Matrix, Quaternion, Vector

MODULO = "fucina_ponte"
# Blender ha Z in alto, Fucina e Roblox Y: (x, y, z) -> (x, z, -y)
ASSI = Matrix(((1, 0, 0, 0), (0, 0, 1, 0), (0, -1, 0, 0), (0, 0, 0, 1)))
ASSI_I = ASSI.inverted()
FORME = {"MESH", "CURVE", "SURFACE", "META", "FONT"}
DEFORMA = {"ARMATURE", "CLOTH", "SOFT_BODY", "FLUID", "NODES", "WAVE", "MESH_SEQUENCE_CACHE", "MESH_CACHE", "HOOK", "LATTICE", "OCEAN", "EXPLODE", "DYNAMIC_PAINT", "SURFACE_DEFORM", "MESH_DEFORM", "CAST", "SIMPLE_DEFORM", "DISPLACE", "WARP", "CURVE", "SHRINKWRAP", "BUILD", "SKIN"}


class Errore(Exception):
    pass


def perche(e):
    """Il motivo di un errore in una riga sola: quando si rompe un comando di Blender il testo contiene tutto il percorso nel codice."""
    t = str(e).strip()
    if "Traceback (most recent call last)" in t:
        r = [x for x in t.splitlines()[1:] if x and not x[0].isspace() and not x.startswith("Location:")]
        t = r[-1].partition(": ")[2] or r[-1] if r else ""
    t = " ".join(t.split())
    return (t[7:] if t.startswith("Error: ") else t) or type(e).__name__


# ---------------------------------------------------------------- rete
def casa():
    d = os.environ.get("FUCINA_HOME")
    if d:
        return d
    b = os.environ.get("APPDATA") if os.name == "nt" else os.path.join(os.path.expanduser("~"), ".config")
    return os.path.join(b or ".", "Fucina")


def chiave():
    try:
        with open(os.path.join(casa(), "config.json"), encoding="utf-8") as f:
            c = json.load(f)
        return int(c.get("port", 7825)), str(c.get("token", ""))
    except Exception:
        raise Errore("Fucina non è ancora stata aperta su questo PC")


def chiedi(via, corpo=None, attesa=60, grezzo=False):
    """Una domanda a Fucina, sul server che gira in questo PC."""
    porta, token = chiave()
    c = http.client.HTTPConnection("127.0.0.1", porta, timeout=attesa)
    try:
        b = None if corpo is None else json.dumps(corpo, separators=(",", ":")).encode()
        c.request("GET" if corpo is None else "POST", via, b, {"X-Fucina": token, "Content-Type": "application/json"})
        r = c.getresponse()
        d = r.read()
    except (OSError, http.client.HTTPException):
        raise Errore("Fucina non è aperta")
    finally:
        c.close()
    if r.status != 200:
        raise Errore(d.decode("utf-8", "replace")[:400] or f"risposta {r.status}")
    return d if grezzo else json.loads(d)


def b64(a, tipo=None):
    return base64.b64encode(np.ascontiguousarray(a, dtype=tipo).tobytes()).decode()


def da64(s, tipo):
    return np.frombuffer(base64.b64decode(s or ""), dtype=tipo)


# ---------------------------------------------------------------- colori e immagini
def srgb(c):
    return [round(max(0.0, x * 12.92 if x <= 0.0031308 else 1.055 * min(x, 1.0) ** (1 / 2.4) - 0.055), 4) for x in list(c)[:3]]


def lineare(c):
    return [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in list(c)[:3]]


def png(w, h, px):
    """PNG a 8 bit da un array (h, w, 4) con la prima riga in alto."""
    r = np.empty((h, w * 4 + 1), np.uint8)
    r[:, 0] = 0
    r[:, 1:] = px.reshape(h, w * 4)
    z = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    return b"\x89PNG\r\n\x1a\n" + z(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + z(b"IDAT", zlib.compress(r.tobytes(), 4)) + z(b"IEND", b"")


def immagine(img, massimo=1024):
    """Contenuto PNG di un'immagine di Blender, ridotto a ciò che Roblox accetta."""
    w, h = img.size
    if w < 1 or h < 1:
        return None
    if max(w, h) <= massimo and not img.is_dirty:
        dentro = [q for q in [getattr(p, "packed_file", None) for p in getattr(img, "packed_files", [])] + [img.packed_file] if q]
        if dentro and bytes(dentro[0].data[:8]) == b"\x89PNG\r\n\x1a\n":
            return bytes(dentro[0].data)
        f = bpy.path.abspath(img.filepath, library=img.library)
        if not dentro and img.source == "FILE" and f.lower().endswith(".png") and os.path.isfile(f):
            with open(f, "rb") as x:
                b = x.read()
            if b[:8] == b"\x89PNG\r\n\x1a\n":
                return b
    copia = None
    try:
        if max(w, h) > massimo:
            k = massimo / max(w, h)
            copia = img.copy()
            copia.scale(max(1, round(w * k)), max(1, round(h * k)))
            img = copia
            w, h = img.size
        n = img.channels
        px = np.empty(w * h * n, np.float32)
        img.pixels.foreach_get(px)
        px = px.reshape(h, w, n)[::-1]
        if img.is_float:
            a = np.clip(px[..., : min(n, 3)], 0, 1)
            px = np.concatenate((np.where(a <= 0.0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - 0.055), px[..., 3:]), -1)
        o = np.ones((h, w, 4), np.float32)
        if n < 3:
            o[..., :3] = px[..., :1]
        else:
            o[..., : min(n, 4)] = px[..., : min(n, 4)]
        return png(w, h, (np.clip(o, 0, 1) * 255 + 0.5).astype(np.uint8))
    finally:
        if copia:
            bpy.data.images.remove(copia)


def _monte(nodo_ingresso, tipi, giri=0):
    """Il primo nodo di un certo tipo risalendo i collegamenti."""
    if giri > 12:
        return None
    for l in nodo_ingresso.links:
        n = l.from_node
        if n.type in tipi:
            return n
        if n.type == "GROUP" and n.node_tree:
            for u in (x for x in n.node_tree.nodes if x.type == "GROUP_OUTPUT"):
                for i in u.inputs:
                    if i.name == l.from_socket.name:
                        r = _monte(i, tipi, giri + 1)
                        if r:
                            return r
        for i in n.inputs:
            if i.is_linked:
                r = _monte(i, tipi, giri + 1)
                if r:
                    return r
    return None


def _costante(ing, giri=0):
    """Il colore o il numero che entra, anche se passa da un nodo RGB o Valore."""
    if ing.is_linked and giri < 8:
        n = ing.links[0].from_node
        if n.type in {"RGB", "VALUE"}:
            return n.outputs[0].default_value
        if n.type == "BLACKBODY":
            t = max(1000.0, n.inputs[0].default_value)
            return (1.0, min(1.0, 0.39 * math.log(t / 100) - 0.63 if t < 6600 else 1.0), min(1.0, max(0.0, 0.54 * math.log(max(t / 100 - 10, 1)) - 1.19)), 1.0)
        for i in n.inputs:
            if i.type in {"RGBA", "VECTOR"} and not i.is_linked and i.enabled:
                return i.default_value
        return None
    return ing.default_value


def _tinta(ing):
    """Il colore che moltiplica un'immagine lungo la strada: un nodo Mix in Multiply, come lo creano GLB e mille materiali."""
    c = [1.0, 1.0, 1.0]
    for _ in range(12):
        if ing is None or not ing.is_linked:
            break
        n = ing.links[0].from_node
        if n.type == "TEX_IMAGE":
            break
        if n.type in {"MIX", "MIX_RGB"}:
            col = [i for i in n.inputs if i.type == "RGBA" and i.enabled]
            fermi, vivi = [i for i in col if not i.is_linked], [i for i in col if i.is_linked]
            if n.blend_type == "MULTIPLY" and fermi and vivi:
                f = 1.0 if n.inputs[0].is_linked else float(n.inputs[0].default_value)
                c = [a * (1 + (b - 1) * f) for a, b in zip(c, fermi[0].default_value)]
            ing = vivi[0] if vivi else None
        else:
            ing = next((i for i in n.inputs if i.is_linked), None)
    return c


def materiale(mat):
    """Come si presenta un materiale: tinta, immagine, luce propria, trasparenza."""
    o = {"color": [1.0, 1.0, 1.0], "alpha": 1.0, "glow": 0.0, "image": None, "cut": False, "glass": False, "one_sided": False, "vertex": False}
    if mat is None:
        return o
    o["one_sided"] = bool(mat.use_backface_culling)
    nt = mat.node_tree
    if not nt or not any(n.type == "OUTPUT_MATERIAL" for n in nt.nodes):
        o["color"] = srgb(mat.diffuse_color)
        o["alpha"] = float(mat.diffuse_color[3])
        return o
    usc = next((n for n in nt.nodes if n.type == "OUTPUT_MATERIAL" and n.is_active_output), None) or next(n for n in nt.nodes if n.type == "OUTPUT_MATERIAL")
    ombre = []
    coda = [(l.from_node, 0) for l in usc.inputs["Surface"].links]
    while coda and len(ombre) < 16:
        n, k = coda.pop(0)
        if n.type in {"MIX_SHADER", "ADD_SHADER"} and k < 10:
            if n.type == "MIX_SHADER":
                f = n.inputs[0]
                lati = [l.from_node.type for i in n.inputs[1:] for l in i.links]
                if "BSDF_TRANSPARENT" in lati:
                    if f.is_linked:
                        o["cut"] = True
                    else:
                        o["alpha"] = min(o["alpha"], f.default_value if lati[0] == "BSDF_TRANSPARENT" else 1.0 - f.default_value)
            coda += [(l.from_node, k + 1) for i in n.inputs for l in i.links if i.type == "SHADER"]
        elif n.type == "GROUP" and n.node_tree and k < 10:
            coda += [(l.from_node, k + 1) for u in n.node_tree.nodes if u.type == "GROUP_OUTPUT" for i in u.inputs for l in i.links if i.type == "SHADER"]
        elif n.type != "BSDF_TRANSPARENT":
            ombre.append(n)
    p = next((n for n in ombre if n.type == "BSDF_PRINCIPLED"), None)
    em = next((n for n in ombre if n.type == "EMISSION"), None)
    base = None
    if p:
        base = p.inputs["Base Color"]
        a = p.inputs["Alpha"]
        if a.is_linked:
            o["cut"] = True
        else:
            o["alpha"] = min(o["alpha"], a.default_value)
        t = p.inputs.get("Transmission Weight")
        o["glass"] = bool(t and not t.is_linked and t.default_value > 0.5)
        ec, es = p.inputs.get("Emission Color"), p.inputs.get("Emission Strength")
        if ec and es:
            v = _costante(es)
            v = 1.0 if v is None else float(v)
            c = _costante(ec)
            if v > 0.01 and (ec.is_linked or max(list(c)[:3]) > 0.01):
                o["glow"] = v
                base = ec
    if em and not p:
        v = _costante(em.inputs["Strength"])
        o["glow"] = max(0.06, 1.0 if v is None else float(v))
        base = em.inputs["Color"]
    if base is None and ombre:
        base = next((i for i in ombre[0].inputs if i.type == "RGBA"), None)
    if base is not None:
        im = _monte(base, {"TEX_IMAGE"})
        if im and im.image:
            o["image"] = im.image
            o["color"] = srgb(_tinta(base))
        c = _costante(base)
        if c is not None and not (im and im.image):
            o["color"] = srgb(c)
        elif c is None and not (im and im.image):
            o["color"] = srgb(mat.diffuse_color)
        o["vertex"] = _monte(base, {"VERTEX_COLOR", "ATTRIBUTE"}) is not None
    if o["cut"] and not o["image"]:
        o["cut"] = False
    return o


# ---------------------------------------------------------------- materiali che diventano texture
# Roblox non conosce i nodi: rumore, rampe, maschere e miscele si cuociono in un'immagine, e se si muovono in un flipbook.
_GUARDA = {"FRESNEL", "LAYER_WEIGHT"}
_POSTO = {"NEW_GEOMETRY", "OBJECT_INFO", "PARTICLE_INFO", "HAIR_INFO", "CURVES_INFO", "POINT_INFO", "ATTRIBUTE", "VERTEX_COLOR", "TANGENT", "AMBIENT_OCCLUSION", "BEVEL", "WIREFRAME", "CAMERA", "VOLUME_INFO", "SCRIPT"}


def _uscita(nt):
    u = [n for n in nt.nodes if n.type == "OUTPUT_MATERIAL"]
    return next((n for n in u if n.is_active_output), u[0] if u else None)


def _fonte(ing):
    """Da quale nodo arriva davvero un ingresso, saltando i nodi di passaggio."""
    for _ in range(40):
        if not ing.is_linked:
            break
        l = ing.links[0]
        if l.from_node.type != "REROUTE":
            return l.from_node, l.from_socket
        ing = l.from_node.inputs[0]
    return None, None


def _in_uso(nt):
    """I nodi che contano: quelli che arrivano alla superficie, anche dentro i gruppi."""
    u = _uscita(nt)
    fatti, coda = {}, [l.from_node for l in u.inputs["Surface"].links] if u else []
    while coda:
        n = coda.pop()
        if n.as_pointer() in fatti:
            continue
        fatti[n.as_pointer()] = n
        coda += [l.from_node for i in n.inputs for l in i.links]
        if n.type == "GROUP" and n.node_tree:
            coda += [x for x in n.node_tree.nodes if x.type == "GROUP_OUTPUT"]
    return list(fatti.values())


def _luccica(p):
    """Un Principled che emette luce."""
    c, f = p.inputs.get("Emission Color"), p.inputs.get("Emission Strength")
    return bool(c and f and (f.is_linked or f.default_value > 0.01) and (c.is_linked or max(list(c.default_value)[:3]) > 0.01))


def _liscio(ing, im):
    """Un colore, un'immagine stesa sulle UV o le due cose moltiplicate: si traduce senza cuocere niente."""
    n, s = _fonte(ing)
    if n is None or n.type in {"RGB", "VALUE", "BLACKBODY", "VERTEX_COLOR", "ATTRIBUTE"}:
        return True
    if n.type == "TEX_IMAGE":
        v, u = _fonte(n.inputs["Vector"])
        if not n.image or n.image.source not in {"FILE", "GENERATED"} or n.projection != "FLAT" or v is not None and not (v.type == "TEX_COORD" and u.name == "UV" or v.type == "UVMAP" and not v.uv_map):
            return False
        im.append(n.image)
        return True
    if n.type in {"MIX", "MIX_RGB"} and n.blend_type == "MULTIPLY" and not n.inputs[0].is_linked:
        c = [i for i in n.inputs if i.type == "RGBA" and i.enabled]
        return sum(i.is_linked for i in c) == 1 and all(_liscio(i, im) for i in c)
    return False


def _velo(ing, im):
    """La trasparenza è un numero, o l'alfa dell'immagine che dà già il colore."""
    n, s = _fonte(ing)
    if n is None or n.type == "VALUE":
        return True
    if n.type == "MATH" and n.operation == "MULTIPLY":
        return all(_velo(i, im) for i in n.inputs[:2])
    return n.type == "TEX_IMAGE" and s.name == "Alpha" and n.image in im


def semplice(mat):
    """Vero se `materiale()` racconta tutto quello che c'è da vedere."""
    nt = mat.node_tree if mat else None
    u = _uscita(nt) if nt else None
    f = _fonte(u.inputs["Surface"])[0] if u else None
    if f is None:
        return True
    im = []

    def foglia(n):
        if n.type == "BSDF_PRINCIPLED":
            base = n.inputs["Base Color"]
            if _luccica(n):
                ec, es = n.inputs["Emission Color"], n.inputs["Emission Strength"]
                if not _liscio(ec, im) or es.is_linked and _fonte(es)[0].type != "VALUE":
                    return False
                if (ec.is_linked and im) and (base.is_linked or max(list(base.default_value)[:3]) > 0.02):
                    b = []
                    if not base.is_linked or not _liscio(base, b) or set(b) != set(im):
                        return False
            elif not _liscio(base, im):
                return False
            return _velo(n.inputs["Alpha"], im)
        if n.type == "EMISSION":
            return _liscio(n.inputs["Color"], im) and (not n.inputs["Strength"].is_linked or _fonte(n.inputs["Strength"])[0].type == "VALUE")
        if n.type.startswith("BSDF_") and n.type != "BSDF_TRANSPARENT":
            c = next((i for i in n.inputs if i.type == "RGBA"), None)
            return c is None or _liscio(c, im)
        return False
    if f.type == "MIX_SHADER":
        a, b = (_fonte(i)[0] for i in f.inputs[1:3])
        if a and b and "BSDF_TRANSPARENT" in {a.type, b.type}:
            v = b if a.type == "BSDF_TRANSPARENT" else a
            return v.type != "BSDF_TRANSPARENT" and foglia(v) and (not f.inputs[0].is_linked or v is b and _velo(f.inputs[0], im))
        return False
    return foglia(f) and len({i.name for i in im}) < 2


def _solo_uv(mat):
    """Il materiale dipende soltanto dalle UV: una sola texture va bene per tutti gli oggetti che lo usano."""
    for n in _in_uso(mat.node_tree):
        if n.type in _POSTO or n.type == "UVMAP" and n.uv_map:
            return False
        if n.type == "TEX_COORD" and any(o.is_linked and o.name != "UV" for o in n.outputs):
            return False
        if n.type.startswith("TEX_") and n.type not in {"TEX_COORD", "TEX_IMAGE"} and "Vector" in n.inputs and not n.inputs["Vector"].is_linked:
            return False
        if n.type == "TEX_IMAGE" and n.projection != "FLAT":
            return False
    return True


def _porta(nt, da, a):
    """Lo stesso valore, o lo stesso collegamento, su un altro ingresso."""
    if da.is_output:
        nt.links.new(da, a)
    elif da.is_linked:
        nt.links.new(da.links[0].from_socket, a)
    elif hasattr(da.default_value, "__len__") == hasattr(a.default_value, "__len__"):
        a.default_value = da.default_value
    else:
        a.default_value = sum(list(da.default_value)[:3]) / 3 if hasattr(da.default_value, "__len__") else (*[da.default_value] * 3, 1.0)


def _conto(nt, op, *v):
    """Un nodo Math tra ingressi, uscite o numeri."""
    m = nt.nodes.new("ShaderNodeMath")
    m.operation = op
    for i, x in enumerate(v):
        if isinstance(x, (int, float)):
            m.inputs[i].default_value = x
        else:
            _porta(nt, x, m.inputs[i])
    return m.outputs[0]


def _piatto(nt, vuoto, copie, note, giri=0):
    """Ogni shader diventa una luce piatta: del suo colore, oppure (`vuoto`) di quanto lascia vedere dietro. Miscele e gruppi restano al loro posto."""
    nodi, L = nt.nodes, nt.links

    def luce(colore, forza):
        e = nodi.new("ShaderNodeEmission")
        if colore is None:
            e.inputs[0].default_value = (1, 1, 1, 1)
        else:
            _porta(nt, colore, e.inputs[0])
        if isinstance(forza, (int, float)):
            e.inputs[1].default_value = forza
        else:
            _porta(nt, forza, e.inputs[1])
        return e.outputs[0]

    def cambia(n, tipo, con):
        for o in n.outputs:
            if tipo is None or o.type == tipo:
                for l in list(o.links):
                    L.new(con, l.to_socket)
    for n in list(nodi):
        if n.type == "GROUP" and n.node_tree and giri < 6:
            n.node_tree = n.node_tree.copy()
            copie.append(n.node_tree)
            _piatto(n.node_tree, vuoto, copie, note, giri + 1)
        elif n.type in _GUARDA and any(o.is_linked for o in n.outputs):
            v = nodi.new("ShaderNodeValue")
            v.outputs[0].default_value = 0.5
            cambia(n, None, v.outputs[0])
            note.add("vista")
        elif n.type == "SHADERTORGB":
            v = nodi.new("ShaderNodeValue")
            v.outputs[0].default_value = 0.85
            cambia(n, None, v.outputs[0])
            note.add("ombre")
        elif n.type == "ADD_SHADER":
            note.add("somma")
        elif n.type in {"MIX_SHADER", "GROUP_INPUT", "REROUTE"} or not any(o.type == "SHADER" and o.is_linked for o in n.outputs):
            continue
        elif n.type == "BSDF_PRINCIPLED":
            al, base = n.inputs["Alpha"], n.inputs["Base Color"]
            pieno = not al.is_linked and al.default_value > 0.999
            if not pieno:
                note.add("vuoto")
            if vuoto:
                cambia(n, "SHADER", luce(None, 0.0 if pieno else _conto(nt, "SUBTRACT", 1.0, al)))
                continue
            if not _luccica(n):
                cambia(n, "SHADER", luce(base, 1.0 if pieno else al))
                continue
            note.add("luce")
            ec, es = n.inputs["Emission Color"], n.inputs["Emission Strength"]
            e = luce(ec, es if pieno else _conto(nt, "MULTIPLY", es, al))
            if (ec.is_linked or es.is_linked) and (base.is_linked or max(list(base.default_value)[:3]) > 0.02):
                # roccia con le crepe accese: le parti spente restano visibili, in penombra
                s = nodi.new("ShaderNodeAddShader")
                L.new(e, s.inputs[0])
                L.new(luce(base, 0.45 if pieno else _conto(nt, "MULTIPLY", al, 0.45)), s.inputs[1])
                e = s.outputs[0]
            cambia(n, "SHADER", e)
        elif n.type == "EMISSION":
            note.add("luce")
            if vuoto:
                cambia(n, "SHADER", luce(None, 0.0))
        elif n.type == "BSDF_TRANSPARENT":
            note.add("vuoto")
            cambia(n, "SHADER", luce(None, 1.0 if vuoto else 0.0))
        else:
            c = next((i for i in n.inputs if i.type == "RGBA"), None)
            cambia(n, "SHADER", luce(c, 0.0 if vuoto else 1.0))


def _uv_buone(me):
    """Le UV stanno tra 0 e 1 e ogni faccia ha il suo posto: ci si può cuocere sopra."""
    if not me.uv_layers.active or not len(me.polygons):
        return False
    u = np.empty(len(me.loops) * 2, np.float32)
    me.uv_layers.active.uv.foreach_get("vector", u)
    u = u.reshape(-1, 2)
    if u.min() < -0.002 or u.max() > 1.002:
        return False
    me.calc_loop_triangles()
    n = len(me.loop_triangles)
    q, w = np.empty(n * 3, np.int32), np.empty(n * 3, np.int32)
    me.loop_triangles.foreach_get("loops", q)
    me.loop_triangles.foreach_get("vertices", w)
    a, v = u[q].reshape(n, 3, 2), _coord(me)[w].reshape(n, 3, 3)
    d1, d2 = a[:, 1] - a[:, 0], a[:, 2] - a[:, 0]
    s = np.abs(d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0]) / 2
    if not 1e-4 < s.sum() < 1.04:
        return False
    # punti a caso: se nello stesso quadretto cadono punti lontani tra loro, le UV sono sovrapposte
    r = np.random.default_rng(7)
    t = r.choice(n, 24000, p=s / s.sum())
    b = r.random((24000, 2))
    b = np.where(b.sum(1, keepdims=True) > 1, 1 - b, b)
    b = np.concatenate((1 - b.sum(1, keepdims=True), b), 1)
    p, x = (a[t] * b[..., None]).sum(1), (v[t] * b[..., None]).sum(1)
    c = np.floor(np.clip(p, 0, 0.9999) * 400).astype(np.int64)
    c = c[:, 0] * 400 + c[:, 1]
    o = np.argsort(c)
    pari = c[o][1:] == c[o][:-1]
    lungo = float(np.linalg.norm(np.ptp(v.reshape(-1, 3), 0))) or 1.0
    via = np.linalg.norm(x[o][1:] - x[o][:-1], axis=1) > lungo * 0.05
    return not pari.any() or float((pari & via).sum()) / float(pari.sum()) < 0.03


class Forno:
    """Cuoce i materiali in una scena a parte, con dentro solo l'oggetto che serve: la scena dell'utente non cambia."""

    def __init__(s, lato=512, quadri=16):
        s.lato, s.quadri, s.fatti, s.guasto, s.sc = lato, quadri, {}, "", None
        s.vecchia, _ = vista()
        s.passi, s.attesi = 0, 0

    def avanza(s):
        """Il cursore di Blender mostra a che punto siamo."""
        w = bpy.context.window_manager
        if not s.passi:
            w.progress_begin(0, 100)
        s.passi += 1
        w.progress_update(min(99, 100 * s.passi / max(s.attesi, s.passi, 1)))

    def accendi(s):
        if s.sc or s.guasto:
            return not s.guasto
        s.sc = bpy.data.scenes.new("Fucina · forno")
        try:
            if "cycles" not in bpy.context.preferences.addons:
                _lettore("cycles")
            s.sc.render.engine = "CYCLES"
            c = s.sc.cycles
            c.samples, c.use_adaptive_sampling, c.use_denoising, c.device = 4, False, False, "CPU"
        except (TypeError, AttributeError):
            s.guasto = "per portare i materiali fatti con i nodi serve Cycles: accendilo in Preferenze › Add-on"
        s.sc.render.fps, s.sc.render.fps_base = s.vecchia.render.fps, s.vecchia.render.fps_base
        return not s.guasto

    def spegni(s):
        if s.sc:
            bpy.data.scenes.remove(s.sc)
            s.sc = None

    def _uv(s, o, qui):
        """UV nuove, senza sovrapposizioni. Quelle di prima restano: i materiali le leggono ancora."""
        me = o.data
        prima = me.uv_layers.active
        u = me.uv_layers.new(name="Fucina")
        if not u:
            return
        nome = u.name
        if prima:
            me.uv_layers[prima.name].active_render = True
        me.uv_layers.active = me.uv_layers[nome]
        try:
            with qui():
                bpy.ops.object.mode_set(mode="EDIT")
                bpy.ops.mesh.reveal()
                bpy.ops.mesh.select_all(action="SELECT")
                bpy.ops.uv.smart_project(angle_limit=1.15, island_margin=0.012)
                bpy.ops.object.mode_set(mode="OBJECT")
        except RuntimeError:
            if o.mode != "OBJECT":
                with qui():
                    bpy.ops.object.mode_set(mode="OBJECT")
        me.uv_layers.active = me.uv_layers[nome]
        if _uv_buone(me):
            return
        # una casella per faccia: meno elegante, ma non sbaglia mai
        n = len(me.polygons)
        tot = np.empty(n, np.int32)
        me.polygons.foreach_get("loop_total", tot)
        k = math.ceil(math.sqrt(n))
        f = np.repeat(np.arange(n), tot)
        i = np.arange(len(f)) - np.repeat(np.cumsum(tot) - tot, tot)
        g = 2 * math.pi * (i + 0.5) / tot[f]
        r = np.where(tot[f] == 4, 0.62, 0.46)
        c = np.stack((f % k + 0.5 + r * np.cos(g), f // k + 0.5 + r * np.sin(g)), 1) / k
        me.uv_layers.active.uv.foreach_set("vector", c.astype(np.float32).ravel())

    def cuoci(s, ob, me, mat, tempi, titolo):
        """Texture di questo oggetto. Restituisce (dati dell'aspetto, mesh con le UV giuste o None se vanno bene le sue)."""
        mi = np.empty(len(me.polygons), np.int32)
        me.polygons.foreach_get("material_index", mi)
        usati = sorted(set(np.clip(mi, 0, len(mat) - 1).tolist()))
        uno = len(usati) == 1 and mat[usati[0]] is not None and _solo_uv(mat[usati[0]])
        buone = _uv_buone(me)
        foglio = uno and me.uv_layers.active is not None
        if foglio and not buone:
            u = np.empty(len(me.loops) * 2, np.float32)
            me.uv_layers.active.uv.foreach_get("vector", u)
            foglio = u.min() > -0.002 and u.max() < 1.002
        k = ("mat", mat[usati[0]].name, tuple(tempi)) if foglio else ("ob", ob.data.name if not ob.modifiers and ob.type == "MESH" else ob.name, tuple(m.name if m else "" for m in mat), tuple(tempi))
        if k in s.fatti:
            return s.fatti[k]
        if not s.accendi():
            raise Errore(s.guasto)
        o, tmp, copie = None, [], []
        try:
            if foglio:
                d = bpy.data.meshes.new("Fucina · foglio")
                d.from_pydata([(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)], [], [(0, 1, 2, 3)])
                d.uv_layers.new(name="UVMap").uv.foreach_set("vector", (0, 0, 1, 0, 1, 1, 0, 1))
            elif ob.type == "MESH" and me == ob.data:
                d = me.copy()
            else:
                d = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()), preserve_all_data_layers=True, depsgraph=bpy.context.evaluated_depsgraph_get())
            o = bpy.data.objects.new("Fucina · forno", d)
            if not foglio:
                o.matrix_world = ob.matrix_world
            s.sc.collection.objects.link(o)
            vl = s.sc.view_layers[0]
            vl.update()
            vl.objects.active = o
            o.select_set(True, view_layer=vl)
            qui = lambda: bpy.context.temp_override(scene=s.sc, view_layer=vl, active_object=o, object=o, selected_objects=[o], selected_editable_objects=[o])
            nuove = not foglio and not buone
            if nuove:
                s._uv(o, qui)
            note = set()
            n = len(tempi)
            g = 1 if n < 2 else {4: 2, 16: 4, 64: 8}[n]
            # attorno a ogni fotogramma Fucina ripete il bordo per 8 pixel (4 negli 8 × 8): qui si cuoce la parte dentro
            L = s.lato if g == 1 else 1024 // g - (8 if g == 8 else 16)
            im = bpy.data.images.new("Fucina · forno", L, L, alpha=True, float_buffer=True)
            tmp.append((bpy.data.images, im))
            giri = []
            for vuoto in (False, True):
                if vuoto and "vuoto" not in note:
                    giri.append(None)
                    continue
                d.materials.clear()
                for i in ([usati[0]] if foglio else range(len(mat))):
                    m = mat[i].copy() if mat[i] and mat[i].node_tree and _uscita(mat[i].node_tree) else bpy.data.materials.new("Fucina · vuoto")
                    tmp.append((bpy.data.materials, m))
                    if bpy.app.version < (5, 0, 0):
                        m.use_nodes = True
                    if not mat[i] or not mat[i].node_tree:
                        p = next((x for x in m.node_tree.nodes if x.type == "BSDF_PRINCIPLED"), None)
                        if p and mat[i]:
                            p.inputs["Base Color"].default_value = mat[i].diffuse_color
                    _piatto(m.node_tree, vuoto, copie, note)
                    u = _uscita(m.node_tree)
                    u.target = "ALL"
                    u.is_active_output = True
                    for x in ("Volume", "Displacement"):
                        for l in list(u.inputs[x].links):
                            m.node_tree.links.remove(l)
                    t = m.node_tree.nodes.new("ShaderNodeTexImage")
                    t.image = im
                    for x in m.node_tree.nodes:
                        x.select = False
                    t.select = True
                    m.node_tree.nodes.active = t
                    d.materials.append(m)
                if not foglio:
                    d.polygons.foreach_set("material_index", np.clip(mi, 0, len(mat) - 1).astype(np.int32))
                fr = []
                for f in tempi:
                    s.sc.frame_set(int(math.floor(f)), subframe=f - math.floor(f))
                    with qui():
                        s.avanza()
                        bpy.ops.object.bake(type="EMIT", margin=max(3, L // 48), margin_type="EXTEND", use_clear=True, target="IMAGE_TEXTURES", save_mode="INTERNAL", use_selected_to_active=False)
                    a = np.empty(L * L * 4, np.float32)
                    im.pixels.foreach_get(a)
                    fr.append(a.reshape(L, L, 4)[::-1].copy())
                giri.append(np.stack(fr))
            r = _componi(giri[0], giri[1], note, g)
            r["durata"] = (tempi[1] - tempi[0]) * n if n > 1 else 0.0
            uno = mat[usati[0]].name if len(usati) == 1 and mat[usati[0]] else ""
            r["titolo"] = uno if foglio else f"{uno} · {titolo}" if uno and uno != titolo else titolo
            r["chi"] = mat[usati[0]] if foglio else ob
            r["chiave"] = "cotto:" + ":".join(map(str, k[:2]))
            r["fissa"] = nuove
            if nuove:
                # questa mesh ha le UV su cui è stata cotta la texture: serve finché l'oggetto non è partito
                bpy.data.objects.remove(o, do_unlink=True)
                o = None
            s.fatti[k] = (r, d if nuove else None)
            return s.fatti[k]
        finally:
            if o:
                d = o.data
                bpy.data.objects.remove(o, do_unlink=True)
                bpy.data.meshes.remove(d)
            for dove, x in tmp:
                dove.remove(x)
            for x in copie:
                bpy.data.node_groups.remove(x)

    def pulisci(s):
        for r, me in s.fatti.values():
            if me:
                bpy.data.meshes.remove(me)
        s.fatti = {}
        if s.passi:
            bpy.context.window_manager.progress_end()
        s.spegni()


def _componi(c, t, note, g):
    """Dai fotogrammi cotti (già moltiplicati per la copertura) a un PNG con il suo alfa e la sua luce."""
    dentro = c[..., 3] > 0.5
    v = 1.0 - np.clip(t[..., 0], 0, 1) if t is not None else np.ones(c.shape[:3], np.float32)
    rgb = np.maximum(c[..., :3], 0)
    if "somma" in note:
        v = np.maximum(v, np.clip(rgb.max(-1), 0, 1))
    pieni = dentro & (v > 0.02)
    rgb = rgb / np.maximum(v, 0.004)[..., None]
    luce = 0.0
    if "luce" in note:
        q = float(np.percentile(rgb.max(-1)[pieni], 99.7)) if pieni.any() else 1.0
        luce = max(1.0, q)
        rgb = rgb / luce
    rgb = np.clip(rgb, 0, 1)
    medio = rgb[pieni].mean(0) if pieni.any() else np.zeros(3)
    rgb[~pieni] = medio
    v = np.where(dentro, v, 1.0 if t is None and "somma" not in note else 0.0)
    rgb = np.where(rgb <= 0.0031308, rgb * 12.92, 1.055 * rgb ** (1 / 2.4) - 0.055)
    o = (np.concatenate((rgb, v[..., None]), -1) * 255 + 0.5).astype(np.uint8)
    n, h, w, _ = o.shape
    ciclo = False
    if g > 1:
        # se dall'ultimo quadro al primo si passa come tra due quadri vicini, il movimento gira all'infinito
        q = o.astype(np.float32)
        salti = [float(np.abs(q[i] - q[i - 1]).mean()) for i in range(n)]
        ciclo = salti[0] <= 1.5 * float(np.median(salti[1:])) + 0.05
    o = o.reshape(g, g, h, w, 4).transpose(0, 2, 1, 3, 4).reshape(g * h, g * w, 4) if g > 1 else o[0]
    return {"png": base64.b64encode(png(o.shape[1], o.shape[0], o)).decode(), "glow": round(luce, 3), "cut": bool((v[dentro] < 0.97).any()), "griglia": g, "ciclo": ciclo, "note": sorted(note)}


def _note_forno(c):
    if "vista" in c["note"]:
        yield f"{c['titolo']}: l'effetto Fresnel dipende da dove guardi, nella texture vale una via di mezzo"
    if "ombre" in c["note"]:
        yield f"{c['titolo']}: le ombre toon dipendono dalla luce, nella texture resta il tono chiaro"


# ---------------------------------------------------------------- leggere i modelli
def _attr(me, nome, dominio, tipo=bool, campo="value"):
    a = me.attributes.get(nome)
    n = {"EDGE": len(me.edges), "FACE": len(me.polygons)}[dominio]
    if not a or a.domain != dominio or len(a.data) != n:
        return None
    v = np.empty(n, tipo)
    a.data.foreach_get(campo, v)
    return v


def rete(me, M=None, tinte=None, indici=None):
    """Facce, vertici, UV, spigoli vivi e colori negli assi di Fucina. `M`: matrice da cuocere nella geometria."""
    nv, nl, nf = len(me.vertices), len(me.loops), len(me.polygons)
    if not nf:
        return None
    v = np.empty(nv * 3, np.float32)
    me.vertices.foreach_get("co", v)
    v = v.reshape(-1, 3)
    gira = False
    if M is not None:
        m = np.array(M, np.float64)
        v = (v @ m[:3, :3].T + m[:3, 3]).astype(np.float32)
        gira = np.linalg.det(m[:3, :3]) < 0
    v = np.stack((v[:, 0], v[:, 2], -v[:, 1]), 1)
    tot, li = np.empty(nf, np.int32), np.empty(nl, np.int32)
    me.polygons.foreach_get("loop_total", tot)
    me.loops.foreach_get("vertex_index", li)
    uv = np.zeros((nl, 2), np.float32)
    if me.uv_layers.active:
        u = np.empty(nl * 2, np.float32)
        me.uv_layers.active.uv.foreach_get("vector", u)
        uv = u.reshape(-1, 2).copy()
    uv[:, 1] = 1.0 - uv[:, 1]
    if gira:
        ini = np.repeat(np.cumsum(tot) - tot, tot)
        o = 2 * ini + np.repeat(tot, tot) - 1 - np.arange(nl)
        li, uv = li[o], uv[o]
    j = {"v": b64(v, "<f4"), "n": b64(tot, "<u4"), "f": b64(li, "<u4"), "uv": b64(uv, "<f4")}
    s = _attr(me, "sharp_edge", "EDGE")
    if s is not None and s.any():
        e = np.empty(len(me.edges) * 2, np.int32)
        me.edges.foreach_get("vertices", e)
        j["sharp"] = b64(e.reshape(-1, 2)[s], "<u4")
    p = _attr(me, "sharp_face", "FACE")
    if p is not None and p.any():
        j["flat"] = b64(np.nonzero(p)[0], "<u4")
    t = None
    if tinte is not None and len(tinte):
        mi = np.empty(nf, np.int32)
        me.polygons.foreach_get("material_index", mi)
        t = np.asarray(tinte, np.float32)[np.clip(mi, 0, len(tinte) - 1)]
    c = me.color_attributes.active_color if indici is None else me.color_attributes.get(indici)
    if c is not None and indici != "":
        n = len(c.data)
        a = np.empty(n * 4, np.float32)
        c.data.foreach_get("color", a)
        a = a.reshape(-1, 4)[:, :3]
        a = np.clip(a, 0, 1)
        a = np.where(a <= 0.0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - 0.055)
        if c.domain == "CORNER" and n == nl:
            ini = np.cumsum(tot) - tot
            f0 = np.repeat(a[ini], tot, 0)
            if np.abs(f0 - a).max(initial=0) < 0.004:
                t = a[ini] if t is None else t * a[ini]
            else:
                q = np.empty(nl, np.int32)
                me.loops.foreach_get("vertex_index", q)
                w = np.zeros((nv, 3))
                k = np.zeros(nv)
                np.add.at(w, q, a)
                np.add.at(k, q, 1)
                a = (w / np.maximum(k, 1)[:, None]).astype(np.float32)
                j["col"] = b64(np.concatenate((a, np.ones((nv, 1), np.float32)), 1), "<f4")
        elif c.domain == "POINT" and n == nv:
            j["col"] = b64(np.concatenate((a, np.ones((nv, 1), np.float32)), 1), "<f4")
    if t is not None:
        k = np.nonzero(np.abs(t - 1.0).max(1) > 0.002)[0]
        if len(k):
            j["tint"] = b64(np.concatenate((k[:, None].astype(np.float32), np.round(t[k], 4)), 1), "<f4")
    return j


def impronta(j):
    h = hashlib.blake2b(digest_size=9)
    for k in sorted(j):
        h.update(k.encode())
        h.update(str(j[k]).encode())
    return h.hexdigest()


class Forma:
    """Mesh di un oggetto così come si vede, modificatori compresi. Va usata con `with`."""

    def __init__(s, ob, dg):
        s.ob, s.dg, s.ev, s.tmp = ob, dg, None, None

    def __enter__(s):
        ob = s.ob
        if ob.type == "MESH":
            liscio = not any(m.show_viewport for m in ob.modifiers) and not ob.data.shape_keys
            if ob.mode == "EDIT":
                # durante la modifica i dati stanno nella mesh di lavoro: se ne legge una copia
                if liscio:
                    import bmesh
                    s.tmp = bpy.data.meshes.new("fucina")
                    bmesh.from_edit_mesh(ob.data).to_mesh(s.tmp)
                    c = ob.data.color_attributes.active_color
                    if c and c.name in s.tmp.color_attributes:
                        s.tmp.color_attributes.active_color = s.tmp.color_attributes[c.name]
                    return s.tmp
                ob.update_from_editmode()
            elif liscio:
                return ob.data
        s.ev = ob.evaluated_get(s.dg)
        try:
            return s.ev.to_mesh(preserve_all_data_layers=True, depsgraph=s.dg)
        except RuntimeError:
            return None

    def __exit__(s, *_):
        if s.ev:
            s.ev.to_mesh_clear()
        if s.tmp:
            bpy.data.meshes.remove(s.tmp)


def slot_di(ob, me=None):
    """I materiali dell'oggetto, compresi quelli che arrivano dai nodi geometrici."""
    v = [s.material for s in ob.material_slots]
    if me is None and any(m.type == "NODES" and m.show_viewport for m in ob.modifiers):
        me = getattr(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()), "data", None)
    if me is not None and hasattr(me, "materials"):
        v += [m.original if m else None for m in list(me.materials)[len(v):]]
    return v or [None]


def materiali_di(ob, me=None):
    return [materiale(m) for m in slot_di(ob, me)]


def aspetto(ob, me):
    """Aspetto complessivo dell'oggetto e tinta di ogni materiale. Un MeshPart ha una texture sola: vince quella che copre più facce."""
    m = materiali_di(ob, me)
    avv = []
    mi = np.empty(len(me.polygons), np.int32)
    me.polygons.foreach_get("material_index", mi)
    area = np.empty(len(me.polygons), np.float32)
    me.polygons.foreach_get("area", area)
    peso = np.bincount(np.clip(mi, 0, len(m) - 1), area + 1e-9, len(m))
    im = {}
    for x, p in zip(m, peso):
        if x["image"] and p > 0:
            im[x["image"].name] = im.get(x["image"].name, 0) + p
    if len(im) > 1:
        avv.append(f"{ob.name} usa {len(im)} immagini e un MeshPart ne regge una: ho tenuto quella più estesa. Per averle tutte separa l'oggetto per materiale")
    capo = m[int(np.argmax(peso))]
    if im:
        n = max(im, key=im.get)
        capo = next(x for x in m if x["image"] and x["image"].name == n)
    o = dict(capo)
    tinte = [x["color"] for x in m]
    usa = capo["vertex"] or not any(slot_di(ob, me)) or any(x["vertex"] for x in m)
    attr = me.color_attributes.active_color
    if not usa and attr is not None and not attr.name.startswith("Fucina"):
        attr = None
    if attr is not None and attr.name.startswith("Fucina"):
        tinte = [[1.0, 1.0, 1.0]]
    o["color"] = [1.0, 1.0, 1.0]
    return o, tinte, attr.name if attr is not None else "", avv


# ---------------------------------------------------------------- leggere la scena
def vista():
    """Scena e livello di vista, anche quando si è fuori da una finestra."""
    w = getattr(bpy.context, "window", None) or next(iter(bpy.context.window_manager.windows), None)
    return (w.scene, w.view_layer) if w else (bpy.context.scene, bpy.context.view_layer)


def contesto():
    """Dai timer Blender non dice in quale finestra siamo, e molti comandi ne hanno bisogno: qui la si indica."""
    v = None
    for w in bpy.context.window_manager.windows:
        for a in w.screen.areas:
            if a.type == "VIEW_3D":
                g = next((g for g in a.regions if g.type == "WINDOW"), None)
                if g:
                    return bpy.context.temp_override(window=w, screen=w.screen, area=a, region=g)
        v = v or w
    return bpy.context.temp_override(window=v, screen=v.screen) if v else contextlib.nullcontext()


def ricorda(testo):
    """Un punto a cui Ctrl+Z può tornare: ciò che arriva da Fucina non passa dai comandi di Blender."""
    try:
        bpy.ops.ed.undo_push(message=testo)
    except RuntimeError:
        pass


def scelti():
    _, vl = vista()
    return [o for o in vl.objects.selected if portabile(o)]


def portabile(o):
    """Ha delle facce, oppure è un vuoto che mostra una raccolta."""
    return o.type in FORME or o.type == "EMPTY" and o.instance_type == "COLLECTION"


def opz():
    return vista()[0].fucina


def misura():
    try:
        return max(1e-4, opz().scala)
    except Exception:
        return 1.0


def nel_mondo(M, k=1.0):
    """Matrice di Blender negli assi di Fucina, in stud."""
    m = ASSI @ M @ ASSI_I
    m.translation *= k
    return m


def pulita(m):
    t, q, s = m.decompose()
    r = Matrix.LocRotScale(t, q, s)
    g = max(abs(x) for riga in m for x in riga) or 1.0
    return min(s) > 1e-6 and m.determinant() > 0 and max(abs(r[i][j] - m[i][j]) for i in range(3) for j in range(3)) < 1e-4 * g


def _animato(idd):
    a = getattr(idd, "animation_data", None)
    return bool(a and (a.action or len(a.nla_tracks) or len(a.drivers)))


def _fine_azione(idd):
    a = getattr(idd, "animation_data", None)
    if not a:
        return 0.0
    v = [a.action.frame_range[1]] if a.action else []
    v += [s.frame_end for t in a.nla_tracks for s in t.strips]
    return max(v, default=0.0)


def _legami(ob):
    """L'oggetto e tutto ciò da cui dipende il suo movimento."""
    v, coda = [], [ob]
    while coda:
        o = coda.pop()
        if o is None or o in v:
            continue
        v.append(o)
        coda.append(o.parent)
        coda += [getattr(c, "target", None) for c in o.constraints]
        coda += [getattr(m, "object", None) for m in o.modifiers]
    return v


def _muove(ob):
    return any(_animato(o) or o.rigid_body or any(True for c in o.constraints) for o in _legami(ob))


def _deforma(ob):
    if ob.type == "META":
        return _muove(ob)
    k = getattr(ob.data, "shape_keys", None)
    return (k and _animato(k)) or _animato(ob.data) or any(m.type in DEFORMA and m.show_viewport for m in ob.modifiers) and any(_animato(o) or _animato(getattr(o, "data", None)) or any(m.type in {"CLOTH", "SOFT_BODY", "FLUID", "NODES", "WAVE", "OCEAN", "MESH_SEQUENCE_CACHE", "MESH_CACHE", "EXPLODE", "BUILD"} for m in o.modifiers) for o in _legami(ob))


def _nodi_animati(ob):
    return [m for m in slot_di(ob) if m and (_animato(m) or _animato(m.node_tree) or m.node_tree and any(n.type == "GROUP" and _animato(n.node_tree) for n in _in_uso(m.node_tree)))]


def _figura_mossa(ob):
    """La superficie cambia nel tempo: nodi animati, oppure un filmato."""
    return bool(_nodi_animati(ob)) or any(n.type == "TEX_IMAGE" and n.image and n.image.source in {"SEQUENCE", "MOVIE"} for m in slot_di(ob) if m and m.node_tree for n in _in_uso(m.node_tree))


def _da_cuocere(ob):
    """Un materiale che `materiale()` non sa raccontare, o più immagini sullo stesso oggetto."""
    v = [m for m in slot_di(ob) if m]
    return any(not semplice(m) for m in v) or len({x["image"].name for x in map(materiale, v) if x["image"]}) > 1


def periodo(obs):
    """Primo e ultimo fotogramma da leggere: la finestra della scena, accorciata a dove il movimento finisce davvero."""
    sc, _ = vista()
    a, b = (sc.frame_preview_start, sc.frame_preview_end) if sc.use_preview_range else (sc.frame_start, sc.frame_end)
    fisica = any(o.rigid_body or any(m.type in {"CLOTH", "SOFT_BODY", "FLUID", "NODES", "WAVE", "OCEAN", "MESH_SEQUENCE_CACHE", "MESH_CACHE"} for m in o.modifiers) for x in obs for o in _legami(x))
    f = max([_fine_azione(i) for x in obs for o in _legami(x) for i in [o, o.data, getattr(o.data, "shape_keys", None)] if i] + [_fine_azione(i) for x in obs for m in _nodi_animati(x) for i in [m, m.node_tree] + [n.node_tree for n in _in_uso(m.node_tree) if n.type == "GROUP" and n.node_tree]] + [m.particle_system.settings.frame_end + m.particle_system.settings.lifetime for x in obs for m in x.modifiers if m.type == "PARTICLE_SYSTEM"], default=0.0)
    if f > a and not fisica and not sc.use_preview_range:
        b = min(b, math.ceil(f))
    return a, max(a, min(b, a + 3599))


def _genera(ob):
    """L'oggetto crea copie di altri: particelle, nodi geometrici, una raccolta, oppure figli sulle sue facce."""
    return ob.instance_type != "NONE" or any(m.show_viewport and (m.type == "NODES" or m.type == "PARTICLE_SYSTEM" and m.particle_system.settings.render_type in {"OBJECT", "COLLECTION"}) for m in ob.modifiers)


class Copie:
    """Le copie che gli oggetti scelti generano, seguite fotogramma per fotogramma. Quelle ferme si fondono in un modello solo, quelle che si muovono diventano pezzi."""

    def __init__(s, obs):
        s.chi, s.padri = {o.name: {} for o in obs}, {o.name: {} for o in obs}
        s.forme, s.finti, s.di = {}, [], {}

    def guarda(s, dg, i):
        if not s.chi:
            return
        import bmesh
        for c in dg.object_instances:
            t = s.chi.get(c.parent.original.name) if c.is_instance and c.parent else None
            o = c.object
            if t is None or o.type not in FORME or len(t) > 6000:
                continue
            me = o.data if o.type == "MESH" else o.to_mesh()
            if me and len(me.polygons):
                n = o.original.name if o.original else o.name
                f = (n, me.name, len(me.vertices), len(me.polygons))
                if f not in s.forme:
                    b = bmesh.new()
                    b.from_mesh(me)
                    s.forme[f] = (b, [m.original if m else None for m in ([x.material for x in o.material_slots] or me.materials)], n)
                t.setdefault((tuple(c.persistent_id), f), {})[i] = c.matrix_world.copy()
                s.padri[c.parent.original.name][i] = c.parent.matrix_world.copy()
            if o.type != "MESH":
                o.to_mesh_clear()

    def _finto(s, nome, me, base, di):
        o = bpy.data.objects.new(nome, me)
        s.finti.append(o)
        s.di[o.name] = di
        return o, {"nome": nome, "base": base, "m": [], "vis": [], "look": [], "forme": []}

    def monta(s, n, k, avv, tetto=150):
        """Oggetti provvisori, fuori dalla scena, con il loro movimento."""
        import bmesh
        fatti = {}

        def rete_di(f):
            if f not in fatti:
                me = bpy.data.meshes.new(f[0])
                s.forme[f][0].to_mesh(me)
                for m in s.forme[f][1]:
                    me.materials.append(m)
                fatti[f] = me
            return fatti[f]
        for nome, t in s.chi.items():
            P = s.padri[nome]
            ferme, mosse = [], []
            for (_, f), v in t.items():
                r = [P[i].inverted_safe() @ m for i, m in v.items()]
                if len(v) == n and all(max(abs(x[a][b] - r[0][a][b]) for a in range(3) for b in range(4)) < 1e-4 for x in r[1:]):
                    ferme.append((f, r[0]))
                else:
                    mosse.append((f, v))
            if ferme:
                b, mats, facce = bmesh.new(), [], 0
                for f, M in ferme:
                    c = s.forme[f][0].copy()
                    c.transform(M)
                    if M.determinant() < 0:
                        bmesh.ops.reverse_faces(c, faces=c.faces)
                    dove = []
                    for m in s.forme[f][1] or [None]:
                        if m not in mats:
                            mats.append(m)
                        dove.append(mats.index(m))
                    for x in c.faces:
                        x.material_index = dove[min(x.material_index, len(dove) - 1)]
                    q = bpy.data.meshes.new("fucina")
                    c.to_mesh(q)
                    c.free()
                    b.from_mesh(q)
                    bpy.data.meshes.remove(q)
                    facce += len(s.forme[f][0].faces)
                    if facce > 60000:
                        avv.append(f"{nome}: troppe copie, ho tenuto le prime {facce} facce")
                        break
                me = bpy.data.meshes.new(f"{nome} · copie")
                b.to_mesh(me)
                b.free()
                for m in mats:
                    me.materials.append(m)
                o, x = s._finto(f"{nome} · copie", me, P[min(P)], nome)
                if n > 1 and any(max(abs(m[a][b] - x["base"][a][b]) for a in range(3) for b in range(4)) > 1e-5 for m in P.values()):
                    x["m"], x["vis"] = [nel_mondo(P[i], k) for i in range(n)], [1] * n
                yield o, x
            if len(mosse) > tetto:
                avv.append(f"{nome}: {len(mosse)} copie in movimento sono troppi pezzi per Roblox, ne porto {tetto}")
                mosse = [mosse[int(i * len(mosse) / tetto)] for i in range(tetto)]
            for j, (f, v) in enumerate(mosse):
                o, x = s._finto(f"{s.forme[f][2]} {j + 1}", rete_di(f), v[min(v)], nome)
                u = v[min(v)]
                for i in range(n):
                    u = v.get(i, u)
                    x["m"].append(nel_mondo(u, k))
                    x["vis"].append(1 if i in v else 0)
                yield o, x

    def butta(s):
        reti = {o.data for o in s.finti}
        for o in s.finti:
            bpy.data.objects.remove(o, do_unlink=True)
        for me in reti:
            bpy.data.meshes.remove(me)
        for b, _, _ in s.forme.values():
            b.free()
        s.finti, s.forme = [], {}


def pacco(obs, dove, anima=True, deforma=True, forme=16, collega=True, avvisa=None, forno=None):
    """Tutto ciò che serve a Fucina per ricostruire questi oggetti. `dove`: effect = al loro posto, library = solo il modello. `forno`: cuoce in texture i materiali che lo richiedono."""
    sc, vl = vista()
    k = misura()
    avv = avvisa if avvisa is not None else []
    fps = sc.render.fps / sc.render.fps_base
    dg = bpy.context.evaluated_depsgraph_get()
    imgs, rotte, out, prima = {}, set(), [], {}
    ora = (sc.frame_current, sc.frame_subframe)
    mossi = [o for o in obs if anima and dove == "effect" and (_muove(o) or _animato(o))]
    crudi = {o.name for o in obs if _da_cuocere(o)} if forno and dove == "effect" else set()
    if len(crudi) > 24:
        forno.lato = min(forno.lato, 256 if len(crudi) <= 80 else 128)
    colori = [o for o in obs if anima and dove == "effect" and o.name not in crudi and _nodi_animati(o)]
    figure = [o for o in obs if anima and o.name in crudi and _figura_mossa(o)]
    molli = [o for o in obs if deforma and o.type in FORME and _deforma(o)]
    copie = Copie([o for o in obs if _genera(o)])
    fonti = [o for o in obs if o.name in copie.chi and anima and dove == "effect"]
    obs = list(obs)
    if forno:
        forno.attesi = 2 * (len(crudi) - len(figure) + len(figure) * forno.quadri)
    f0, f1 = periodo(mossi + colori + molli + figure + fonti) if mossi or colori or molli or figure or fonti else (ora[0], ora[0])
    n = f1 - f0 + 1
    serie = {o.name: {"m": [], "vis": [], "look": [], "forme": []} for o in set(mossi + colori + molli)}
    foto = sorted({round(i * (n - 1) / max(1, min(forme, n) - 1)) for i in range(min(forme, n))}) if n > 1 else []
    try:
        if n > 1:
            fs = set(foto)
            for i in range(n if mossi or colori or molli or fonti else 0):
                sc.frame_set(f0 + i)
                dg = bpy.context.evaluated_depsgraph_get()
                copie.guarda(dg, i)
                for o in mossi + [c for c in colori if c not in mossi]:
                    s = serie[o.name]
                    m = nel_mondo(o.evaluated_get(dg).matrix_world, k)
                    s["m"].append(m)
                    s["vis"].append(0 if o.hide_viewport or o.hide_render else 1)
                    if o in colori:
                        x = materiale(o.material_slots[0].material if o.material_slots else None)
                        s["look"] += x["color"] + [x["alpha"], x["glow"]]
                if i in fs:
                    for o in molli:
                        with Forma(o, dg) as me:
                            serie[o.name]["forme"].append(None if me is None or not len(me.polygons) else (np.array([len(me.vertices), len(me.loops)]), _coord(me), rete(me)))
            sc.frame_set(f0)
            dg = bpy.context.evaluated_depsgraph_get()
        else:
            copie.guarda(dg, 0)
        for o, x in copie.monta(n, k, avv):
            obs.append(o)
            serie[o.name] = x
            if forno and dove == "effect" and _da_cuocere(o):
                crudi.add(o.name)
                if anima and _figura_mossa(o):
                    figure.append(o)

        def tempi(o, s):
            """Fotogrammi da cuocere: uno solo, o quelli del flipbook lungo il tempo in cui l'oggetto si vede."""
            if o not in figure or n < 2 or forno.quadri < 2:
                return [f0 if n > 1 else ora[0]]
            v = [i for i in range(n) if not s.get("vis") or s["vis"][i] and max(sum(abs(s["m"][i][r][c]) for r in range(3)) for c in range(3)) > 1e-5] or [0]
            return [f0 + v[0] + (v[-1] - v[0] + 1) * q / forno.quadri for q in range(forno.quadri)]

        def uno(o):
            s = serie.get(o.name, {})
            j = {"uid": o.name, "name": s.get("nome", o.name)}
            if o.type not in FORME:
                return None
            M = s["base"] if "base" in s else o.evaluated_get(dg).matrix_world.copy()
            w = nel_mondo(M, k)
            mossa = bool(s.get("m")) and any(max(abs(a[r][c] - s["m"][0][r][c]) for r in range(3) for c in range(4)) > 1e-5 for a in s["m"][1:]) or 0 in s.get("vis", []) or bool(s.get("look"))
            cuoci = Matrix.Scale(k, 4)
            if dove != "effect":
                cuoci = cuoci @ M.to_3x3().to_4x4()
                w = Matrix.Identity(4)
            elif not mossa and not pulita(w):
                cuoci = cuoci @ M.to_3x3().to_4x4()
                w = Matrix.Translation(w.translation)
            chi = (o.data.name, o.type, tuple(tuple(round(x, 6) for x in r) for r in cuoci)) if o.type == "MESH" and not o.modifiers and dove == "effect" else None
            with Forma(o, dg) as me:
                if me is None or not len(me.polygons):
                    if not copie.chi.get(o.name):
                        avv.append(f"{o.name}: non ha facce")
                    return None
                m, tinte, attr, a = aspetto(o, me)
                fr = [f for f in s.get("forme", []) if f]
                stesse = not any(np.any(f[0] != fr[0][0]) for f in fr) and all(f[1].shape == fr[0][1].shape for f in fr)
                cotto, sua = None, me
                if o.name in crudi:
                    try:
                        cotto, nuova = forno.cuoci(o, me, slot_di(o, me), tempi(o, s), o.name)
                        if nuova and not stesse:
                            cotto = None
                            raise Errore("cambia forma nel tempo e ha bisogno di UV nel suo riquadro")
                        sua, a = nuova or me, []
                        m = dict(m, color=[1.0, 1.0, 1.0], alpha=1.0, glow=cotto["glow"], cut=cotto["cut"], glass=False, image=None)
                        tinte, attr = None, ""
                    except (Errore, RuntimeError, TypeError, ValueError, KeyError) as e:
                        if not isinstance(e, Errore):
                            traceback.print_exc()
                        avv.append(f"{o.name}: materiale semplificato, {perche(e)}")
                avv.extend(a)
                if chi and chi in prima and o.name not in molli:
                    j["same"] = prima[chi]
                else:
                    j["mesh"] = rete(sua, cuoci, tinte, attr)
                if len(fr) > 1:
                    if stesse:
                        if max(float(np.abs(f[1] - fr[0][1]).max()) for f in fr) > 1e-4:
                            c = np.array(cuoci)[:3, :3]
                            v = np.stack([f[1] @ c.T for f in fr])
                            j["seq"] = {"pos": b64(np.stack((v[..., 0], v[..., 2], -v[..., 1]), -1), "<f4"), "time": (n - 1) / fps}
                            j["mesh"] = dict(j["mesh"], v=b64(np.stack((v[0][:, 0], v[0][:, 2], -v[0][:, 1]), -1), "<f4"))
                    else:
                        j["seq"] = {"frames": [_scala_rete(f[2], cuoci) for f in fr], "time": (n - 1) / fps}
            if m["image"]:
                im = m["image"]
                if im.name not in imgs and im.name not in rotte:
                    try:
                        b = immagine(im)
                    except (RuntimeError, ValueError, OSError):
                        b = None
                    if b:
                        imgs[im.name] = {"name": os.path.splitext(im.name)[0], "png": base64.b64encode(b).decode(), "id": im.get("fucina_id", "") if im.get("fucina_pr", "") == st.pr else ""}
                    else:
                        rotte.add(im.name)
                        avv.append(f"l'immagine {im.name} non è leggibile")
                m["image"] = im.name if im.name in imgs else None
            j["mat"] = {q: m[q] for q in ("color", "alpha", "glow", "image", "cut", "glass", "one_sided")}
            if cotto:
                q, chi = cotto["chiave"], cotto["chi"]
                if q not in imgs:
                    imgs[q] = {"name": cotto["titolo"], "png": cotto["png"], "id": chi.get("fucina_tex", "") if chi.get("fucina_tex_pr", "") == st.pr else ""}
                    if cotto["griglia"] > 1:
                        imgs[q].update(grid=cotto["griglia"], loop=cotto["ciclo"])
                    avv.extend(x for x in _note_forno(cotto) if x not in avv)
                j["mat"]["image"] = q
                if cotto["griglia"] > 1:
                    j["mat"]["flip"] = round(cotto["griglia"] ** 2 / max(1e-3, cotto["durata"] / fps), 3)
                st.cotti[q] = chi
                if cotto["fissa"]:
                    st.fissi.add(o.name)
            t, q, sca = w.decompose()
            j["loc"], j["rot"], j["scale"] = list(t), [q.x, q.y, q.z, q.w], [round(abs(x), 6) for x in sca]
            if mossa:
                d = np.empty((n, 10), np.float32)
                vis = list(s["vis"])
                u = None
                for i, x in enumerate(s["m"]):
                    t, q, sca = x.decompose()
                    if max(abs(c) for c in sca) < 1e-5:
                        vis[i] = 0
                        if u is not None:
                            d[i] = u
                            continue
                    d[i] = [*t, q.x, q.y, q.z, q.w, *[abs(c) for c in sca]]
                    if u is None:
                        d[:i] = d[i]
                    u = d[i]
                j["anim"] = {"m": b64(d, "<f4"), "vis": b64(vis, "<u4")}
                if s["look"]:
                    j["anim"]["look"] = b64(s["look"], "<f4")
            if collega and "base" not in s:
                l = st.legame(o)
                if l:
                    j["id"] = l["id"]
                    if dove == "effect" and l.get("layer"):
                        j["layer"] = l["layer"]
            if chi and "mesh" in j:
                prima[chi] = len(out)
            return j

        for o in obs:
            try:
                j = uno(o)
            except Exception as e:
                if not isinstance(e, Errore):
                    traceback.print_exc()
                avv.append(f"{o.name}: {perche(e)}")
                continue
            if j:
                out.append(j)
    finally:
        if n > 1:
            sc.frame_set(ora[0], subframe=ora[1])
        st.copie = dict(copie.di)
        copie.butta()
    return {"objects": out, "images": imgs, "fps": fps}


def _coord(me):
    v = np.empty(len(me.vertices) * 3, np.float32)
    me.vertices.foreach_get("co", v)
    return v.reshape(-1, 3).copy()


def _scala_rete(j, M):
    j = dict(j)
    v = da64(j["v"], "<f4").reshape(-1, 3)
    m = np.array(ASSI @ M @ ASSI_I)[:3, :3]
    j["v"] = b64(v @ m.T, "<f4")
    return j


# ---------------------------------------------------------------- costruire in Blender
def scrivi_rete(me, j, inv=None, k=1.0):
    """Mette in una mesh di Blender la geometria di Fucina. Se le facce sono le stesse cambia solo ciò che serve, così pesi e chiavi restano."""
    v = da64(j["v"], "<f4").reshape(-1, 3)
    v = np.stack((v[:, 0], -v[:, 2], v[:, 1]), 1) / k
    if inv is not None:
        v = v @ np.array(inv)[:3, :3].T
    v = v.astype(np.float32)
    tot, li = da64(j["n"], "<u4").astype(np.int32), da64(j["f"], "<u4").astype(np.int32)
    uv = da64(j["uv"], "<f4").reshape(-1, 2).copy()
    uv[:, 1] = 1.0 - uv[:, 1]
    nv, nl, nf = len(v), len(li), len(tot)
    uguali = len(me.vertices) == nv and len(me.loops) == nl and len(me.polygons) == nf
    if uguali:
        a, b = np.empty(nl, np.int32), np.empty(nf, np.int32)
        me.loops.foreach_get("vertex_index", a)
        me.polygons.foreach_get("loop_total", b)
        uguali = bool((a == li).all() and (b == tot).all())
    if not uguali:
        me.clear_geometry()
        me.vertices.add(nv)
        me.loops.add(nl)
        me.polygons.add(nf)
        me.loops.foreach_set("vertex_index", li)
        me.polygons.foreach_set("loop_start", (np.cumsum(tot) - tot).astype(np.int32))
    me.vertices.foreach_set("co", v.ravel())
    if not me.uv_layers:
        me.uv_layers.new(name="UVMap")
    me.uv_layers.active.uv.foreach_set("vector", uv.ravel())
    if not uguali:
        me.update(calc_edges=True)
        for c in (me.vertices, me.edges, me.polygons):
            c.foreach_set("select", np.zeros(len(c), bool))
    ne = len(me.edges)
    s = np.zeros(ne, bool)
    if j.get("sharp"):
        c = np.sort(da64(j["sharp"], "<u4").astype(np.int64).reshape(-1, 2), 1)
        e = np.empty(ne * 2, np.int32)
        me.edges.foreach_get("vertices", e)
        e = np.sort(e.reshape(-1, 2).astype(np.int64), 1)
        s = np.isin(e[:, 0] * nv + e[:, 1], c[:, 0] * nv + c[:, 1])
    p = np.zeros(nf, bool)
    if j.get("flat"):
        p[da64(j["flat"], "<u4")] = True
    for nome, dom, d in (("sharp_edge", "EDGE", s), ("sharp_face", "FACE", p)):
        a = me.attributes.get(nome)
        if a is None and d.any():
            a = me.attributes.new(nome, "BOOLEAN", dom)
        if a is not None:
            a.data.foreach_set("value", d)
    return nf, nv


def _nodo(nt, tipo, nome, xy):
    n = nt.nodes.get(nome) or nt.nodes.new(tipo)
    n.name = n.label = nome
    n.location = xy
    return n


def _materiale(nome, colore, luce=0.0, img=None, taglio=False, attr=None):
    m = bpy.data.materials.get(nome) or bpy.data.materials.new(nome)
    if bpy.app.version < (5, 0, 0):
        m.use_nodes = True
    c = (*lineare(colore), 1.0)
    m.diffuse_color = c
    nt = m.node_tree
    p = next((n for n in nt.nodes if n.type == "BSDF_PRINCIPLED"), None)
    if p is None:
        return m
    p.inputs["Base Color"].default_value = c
    p.inputs["Roughness"].default_value = 0.75
    luce = min(float(luce), 30.0)
    p.inputs["Emission Color"].default_value = c
    p.inputs["Emission Strength"].default_value = luce
    if img:
        t = _nodo(nt, "ShaderNodeTexImage", "Fucina", (-420, 200))
        t.image = img
        nt.links.new(t.outputs["Color"], p.inputs["Emission Color" if luce > 0 else "Base Color"])
        if luce > 0:
            nt.links.new(t.outputs["Color"], p.inputs["Base Color"])
        if taglio:
            nt.links.new(t.outputs["Alpha"], p.inputs["Alpha"])
            m.surface_render_method = "BLENDED"
    if attr:
        a = _nodo(nt, "ShaderNodeVertexColor", "Fucina colori", (-420, -120))
        a.layer_name = attr
        nt.links.new(a.outputs["Color"], p.inputs["Emission Color" if luce > 0 else "Base Color"])
    return m


def immagine_da(d, pr=""):
    """Immagine di Blender da un PNG in base64."""
    f = os.path.join(tempfile.gettempdir(), f"fucina-{uuid.uuid4().hex}.png")
    with open(f, "wb") as x:
        x.write(base64.b64decode(d["png"]))
    try:
        i = bpy.data.images.load(f, check_existing=False)
        i.name = d.get("name") or "Texture"
        i.pack()
        i.filepath = ""
    finally:
        try:
            os.remove(f)
        except OSError:
            pass
    return i


def vesti(ob, j, mat=None):
    """Materiali di un oggetto arrivato da Fucina: uno per tinta finché sono poche, poi un attributo colore."""
    me = ob.data
    nf = len(me.polygons)
    base = [1.0, 1.0, 1.0]
    luce, img, taglio = 0.0, None, False
    if mat:
        base, luce, taglio = mat.get("color") or base, mat.get("glow", 0.0), mat.get("cut", False)
        if mat.get("image"):
            img = immagine_da(mat["image"])
    tinte = np.ones((nf, 3), np.float32)
    if j.get("tint"):
        t = da64(j["tint"], "<f4").reshape(-1, 4)
        tinte[t[:, 0].astype(int)] = t[:, 1:]
    diverse, chi = np.unique(np.round(tinte, 3), axis=0, return_inverse=True)
    chi = chi.reshape(-1)
    v = me.color_attributes.get("Fucina")
    if v:
        me.color_attributes.remove(v)
    attr = None
    if len(diverse) > 24 or j.get("col"):
        attr = me.color_attributes.new("Fucina", "FLOAT_COLOR", "CORNER")
        tot = da64(j["n"], "<u4").astype(np.int64)
        c = np.repeat(tinte, tot, 0)
        if j.get("col"):
            c = c * da64(j["col"], "<f4").reshape(-1, 4)[da64(j["f"], "<u4").astype(np.int64)][:, :3]
        c = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
        attr.data.foreach_set("color", np.concatenate((c, np.ones((len(c), 1))), 1).astype(np.float32).ravel())
        me.color_attributes.active_color = attr
        mm = [_materiale(f"Fucina · {ob.name}", base, luce, img, taglio, "Fucina")]
        chi = np.zeros(nf, np.int32)
    else:
        mm = []
        for d in diverse:
            c = [float(a) * b for a, b in zip(d, base)]
            bianca = all(x > 0.998 for x in d)
            nome = f"Fucina · {ob.name}" if bianca else "Fucina · #" + "".join(f"{round(x * 255):02x}" for x in c)
            mm.append(_materiale(nome, c, luce, img, taglio))
    me.materials.clear()
    for m in mm:
        me.materials.append(m)
    me.polygons.foreach_set("material_index", np.clip(chi, 0, len(mm) - 1).astype(np.int32))
    me.update()


def nuovo_oggetto(nome, dati, coll=None):
    sc, _ = vista()
    o = bpy.data.objects.new(nome, dati)
    (coll or (bpy.context.collection if bpy.context.collection else sc.collection)).objects.link(o)
    return o


def solo(ob):
    """Seleziona solo questo oggetto e lo rende attivo."""
    _, vl = vista()
    if vl.objects.active and vl.objects.active.mode != "OBJECT" and vl.objects.active != ob:
        try:
            bpy.ops.object.mode_set(mode="OBJECT")
        except RuntimeError:
            pass
    for o in list(vl.objects.selected):
        o.select_set(False)
    if ob.name in vl.objects:
        ob.select_set(True)
        vl.objects.active = ob


def in_posa(ob):
    """Il personaggio appena arrivato: inquadrato e già in Pose Mode, pronto da animare."""
    solo(ob)
    inquadra()
    try:
        bpy.ops.object.mode_set(mode="POSE")
    except RuntimeError:
        pass


def inquadra():
    for w in bpy.context.window_manager.windows:
        for a in w.screen.areas:
            if a.type == "VIEW_3D":
                r = next((r for r in a.regions if r.type == "WINDOW"), None)
                if r:
                    try:
                        with bpy.context.temp_override(window=w, area=a, region=r):
                            bpy.ops.view3d.view_selected()
                    except RuntimeError:
                        pass
                    return


def prendi_mesh(d, pr, mostra=True):
    """Un modello di Fucina diventa un oggetto collegato; se c'è già, si aggiorna quello."""
    ob = next((o for o, l in st.collegati().items() if l["id"] == d["id"]), None)
    nuovo = ob is None
    if nuovo:
        me = bpy.data.meshes.new(d["name"])
        ob = nuovo_oggetto(d["name"], me)
    elif ob.mode != "OBJECT":
        solo(ob)
        bpy.ops.object.mode_set(mode="OBJECT")
    l = st.legame(ob)
    if nuovo or not l or l["rev"] != d["rev"]:
        applica(ob, d, vestiti=nuovo)
        st.lega(ob, d["id"], pr, d["rev"], l["layer"] if l else None)
    if mostra:
        solo(ob)
        inquadra()
    return ob


def applica(ob, d, vestiti=False):
    """Scrive nell'oggetto la geometria arrivata, tenendo conto di come è girato e scalato qui."""
    l = st.legame(ob)
    M = None
    if not (l and l.get("layer")):
        m = ob.matrix_world.to_3x3()
        if abs(m.determinant()) > 1e-9 and max(abs(m[i][j] - (i == j)) for i in range(3) for j in range(3)) > 1e-6:
            M = m.inverted()
    scrivi_rete(ob.data, d["mesh"], M, misura())
    if vestiti:
        vesti(ob, d["mesh"], d.get("mat"))
    else:
        tingi(ob, d["mesh"])
    ob.data.update()


def tingi(ob, j):
    """Rimette le tinte arrivate da Fucina usando i materiali che l'oggetto ha già: se ne crea uno solo per i colori nuovi."""
    me = ob.data
    nf = len(me.polygons)
    if j.get("col") or me.color_attributes.get("Fucina"):
        vesti(ob, j, _mat_di(ob))
        return
    tinte = np.ones((nf, 3), np.float32)
    if j.get("tint"):
        t = da64(j["tint"], "<f4").reshape(-1, 4)
        tinte[t[:, 0].astype(int)] = t[:, 1:]
    diverse, chi = np.unique(np.round(tinte, 3), axis=0, return_inverse=True)
    chi = chi.reshape(-1)
    slot = [(materiale(s.material)["color"] if s.material and not materiale(s.material)["image"] else [1.0, 1.0, 1.0]) for s in ob.material_slots]
    if len(diverse) > 24 and not slot:
        vesti(ob, j, None)
        return
    dove = np.zeros(len(diverse), np.int32)
    for i, d in enumerate(diverse):
        vicino = min(range(len(slot)), key=lambda k: max(abs(a - b) for a, b in zip(slot[k], d)), default=None)
        if vicino is not None and max(abs(a - b) for a, b in zip(slot[vicino], d)) < 0.02:
            dove[i] = vicino
        elif not slot and all(x > 0.998 for x in d) and len(diverse) == 1:
            return
        else:
            c = [float(x) for x in d]
            me.materials.append(_materiale("Fucina · #" + "".join(f"{round(x * 255):02x}" for x in c), c))
            slot.append(c)
            dove[i] = len(slot) - 1
    me.polygons.foreach_set("material_index", dove[chi])


def _mat_di(ob):
    """Luce e colore di base che l'oggetto ha già, per non perderli quando cambiano le tinte."""
    m = next((s.material for s in ob.material_slots if s.material and s.material.name.startswith("Fucina · ")), None)
    if not m:
        return None
    x = materiale(m)
    return {"color": [1.0, 1.0, 1.0], "glow": x["glow"], "cut": x["cut"]} if not x["image"] else None


# ---------------------------------------------------------------- personaggi
def _curve(ob, nome):
    """Azione nuova sull'oggetto. Restituisce come creare una curva: dalla 4.4 le azioni hanno livelli e slot."""
    ad = ob.animation_data_create()
    a = bpy.data.actions.new(nome)
    ad.action = a
    if hasattr(a, "layers") and hasattr(a, "slots"):
        slot = a.slots.new(id_type="OBJECT", name=ob.name)
        ad.action_slot = slot
        cb = a.layers.new("Base").strips.new(type="KEYFRAME").channelbag(slot, ensure=True)

        def f(via, i, gruppo):
            c = cb.fcurves.new(via, index=i)
            c.group = cb.groups.get(gruppo) or cb.groups.new(gruppo)
            return c
    else:
        def f(via, i, gruppo):
            return a.fcurves.new(via, index=i, action_group=gruppo)
    return a, f


def _q_mat(q):
    """(..., 4) xyzw -> (..., 3, 3)"""
    x, y, z, w = np.moveaxis(q / np.maximum(np.linalg.norm(q, axis=-1, keepdims=True), 1e-12), -1, 0)
    return np.stack((np.stack((1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)), -1), np.stack((2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)), -1), np.stack((2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)), -1)), -2)


def _mat_q(m):
    """(n, 3, 3) -> (n, 4) wxyz, senza salti di segno da un fotogramma all'altro"""
    o = np.array([Matrix(x.tolist()).to_quaternion()[:] for x in m])
    for i in range(1, len(o)):
        if o[i] @ o[i - 1] < 0:
            o[i] = -o[i]
    return o


def _essenziali(n, tol, err):
    tieni = {0, n - 1}
    coda = [(0, n - 1)]
    while coda:
        a, b = coda.pop()
        if b - a < 2:
            continue
        e = err(a, b)
        i = int(np.argmax(e))
        if e[i] > tol:
            m = a + 1 + i
            tieni.add(m)
            coda += [(a, m), (m, b)]
    return sorted(tieni)


def _pose(ob, ossa, rot, pos, fps, nome, tutte, inizio, radice=None):
    """Scrive le pose: `rot` = giro nel mondo rispetto al riposo, `pos` = dove sta la testa dell'osso. Assi di Fucina, (fotogrammi, ossa, ·)."""
    sc, _ = vista()
    n, nb = rot.shape[:2]
    guida = np.linalg.norm(rot, axis=-1).max(0) > 0.5
    R = _q_mat(np.stack((rot[..., 0], -rot[..., 2], rot[..., 1], rot[..., 3]), -1))
    P = np.stack((pos[..., 0], -pos[..., 2], pos[..., 1]), -1) / misura()
    W = np.array(ob.matrix_world, np.float64)
    Wi = np.linalg.inv(W)
    Wr = W[:3, :3] / np.maximum(np.linalg.norm(W[:3, :3], axis=0), 1e-9)
    arm = ob.data.bones
    mondo, base = {}, {}
    ordine = []
    coda = [b for b in arm if b.parent is None]
    while coda:
        b = coda.pop(0)
        ordine.append(b)
        coda += list(b.children)
    di = {x: i for i, x in enumerate(ossa)}
    f, nuova = None, None
    a, nuova = _curve(ob, nome)
    fatt = sc.render.fps / sc.render.fps_base / fps
    conta = 0
    for b in ordine:
        r = np.array(b.matrix_local, np.float64)
        i = di.get(b.name)
        rel = np.linalg.inv(np.array(b.parent.matrix_local, np.float64)) @ r if b.parent else r
        padre = mondo[b.parent.name] if b.parent else np.broadcast_to(np.eye(4), (n, 4, 4))
        libera = padre @ rel
        if i is None or not guida[i]:
            mondo[b.name] = libera
            continue
        m = np.zeros((n, 4, 4))
        m[:, 3, 3] = 1
        # dal mondo allo spazio dell'armatura
        m[:, :3, :3] = Wr.T @ R[:, i] @ Wr @ r[:3, :3]
        m[:, :3, 3] = (np.concatenate((P[:, i], np.ones((n, 1))), 1) @ Wi.T)[:, :3]
        if radice is not None and b.name != radice:
            m[:, :3, 3] = libera[:, :3, 3]
        mondo[b.name] = m
        base[b.name] = np.linalg.inv(libera) @ m
    t = inizio + np.arange(n) * fatt
    for b, m in base.items():
        pb = ob.pose.bones[b]
        pb.rotation_mode = "QUATERNION"
        q, p = _mat_q(m[:, :3, :3]), m[:, :3, 3]
        fermo_p = np.abs(p).max() < 2e-4
        if fermo_p and np.abs(np.abs(q[:, 0]) - 1).max() < 1e-7:
            continue
        if tutte or n < 3:
            k = list(range(n))
        else:
            def err(x, y, q=q, p=p):
                u = (np.arange(x + 1, y) - x)[:, None] / (y - x)
                z = q[x] + (q[y] - q[x]) * u
                z /= np.linalg.norm(z, axis=1, keepdims=True)
                ang = np.degrees(2 * np.arccos(np.clip(np.abs((z * q[x + 1:y]).sum(1)), 0, 1)))
                return np.maximum(ang, np.linalg.norm(p[x] + (p[y] - p[x]) * u - p[x + 1:y], axis=1) * 60)
            k = _essenziali(n, 0.4, err)
            if len(k) == 2 and np.abs(q[0] - q[-1]).max() < 1e-4 and np.abs(p[0] - p[-1]).max() < 1e-4 and len(q) and err(0, n - 1).max() < 0.05:
                k = [0]
        via = f'pose.bones["{bpy.utils.escape_identifier(b)}"].'
        canali = [(nuova(via + "rotation_quaternion", c, b), q[:, c]) for c in range(4)] + ([] if fermo_p else [(nuova(via + "location", c, b), p[:, c]) for c in range(3)])
        messe = 0
        for giro in range(7):
            for fc, d in canali:
                fc.keyframe_points.add(len(k) - messe)
                fc.keyframe_points.foreach_set("co", np.stack((t[k], d[k]), 1).astype(np.float32).ravel())
                fc.keyframe_points.foreach_set("interpolation", np.full(len(k), 1 if tutte else 2, np.int32))
                if not tutte:
                    for h in ("handle_left_type", "handle_right_type"):
                        fc.keyframe_points.foreach_set(h, np.full(len(k), 4, np.int32))
                fc.update()
            messe = len(k)
            if tutte or len(k) < 2 or giro == 6:
                break
            # la curva morbida di Blender non passa esattamente dove serve: una chiave in più dove si allontana
            z = np.array([[fc.evaluate(x) for x in t] for fc, _ in canali]).T
            zq = z[:, :4] / np.maximum(np.linalg.norm(z[:, :4], axis=1, keepdims=True), 1e-9)
            e = np.degrees(2 * np.arccos(np.clip(np.abs((zq * q).sum(1)), 0, 1))) / 0.5
            if not fermo_p:
                e = np.maximum(e, np.linalg.norm(z[:, 4:] - p, axis=1) / 0.012)
            altre = [x + 1 + int(np.argmax(e[x + 1:y])) for x, y in zip(k, k[1:]) if y - x > 1 and e[x + 1:y].max() > 1]
            if not altre:
                break
            k = sorted(k + altre)
        conta += len(k)
    return a, conta


def _scatola(nome, parte, k):
    """Blocco con gli spigoli smussati, già nella posizione di riposo."""
    import bmesh
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    s = parte["size"]
    bmesh.ops.scale(bm, vec=(s[0] / k, s[2] / k, s[1] / k), verts=bm.verts)
    bmesh.ops.bevel(bm, geom=list(bm.edges), offset=min(s) * 0.09 / k, segments=2, profile=0.6, affect="EDGES")
    q = parte["rot"]
    M = Matrix.LocRotScale(Vector((parte["pos"][0], -parte["pos"][2], parte["pos"][1])) / k, Quaternion((q[3], q[0], -q[2], q[1])), None)
    bmesh.ops.transform(bm, matrix=M, verts=bm.verts)
    me = bpy.data.meshes.new(nome)
    bm.to_mesh(me)
    bm.free()
    for p in me.polygons:
        p.use_smooth = True
    me.materials.append(_materiale("Fucina · #" + "".join(f"{round(x * 255):02x}" for x in parte["color"]), parte["color"]))
    return me


def personaggio(j, tutte=False):
    """Armatura con le parti del rig di Roblox e l'animazione della clip."""
    sc, vl = vista()
    k = misura()
    parti = j["parts"]
    nome = f"{j['rig']} · {j['name']}"
    coll = bpy.data.collections.new(nome)
    sc.collection.children.link(coll)
    arm = bpy.data.armatures.new(nome)
    ob = bpy.data.objects.new(nome, arm)
    coll.objects.link(ob)
    solo(ob)
    B = lambda v: Vector((v[0], -v[2], v[1])) / k
    bpy.ops.object.mode_set(mode="EDIT")
    try:
        eb = {}
        figli = {}
        for i, p in enumerate(parti):
            if p["parent"] is not None:
                figli.setdefault(p["parent"], []).append(i)
        for i, p in enumerate(parti):
            b = arm.edit_bones.new(p["name"])
            b.head = B(p["head"])
            f = figli.get(i, [])
            giu = {q["name"]: q for q in (parti[x] for x in f)}
            meta = p["size"][1] * 0.5 / k
            if i == 0:
                b.tail = b.head + Vector((0, max(0.3, p["size"][2]) / k, 0))
            elif len(f) == 1 and (B(parti[f[0]]["head"]) - b.head).length > 0.05 / k:
                b.tail = B(parti[f[0]]["head"])
            elif "Head" in giu and (B(giu["Head"]["head"]) - b.head).length > 0.05 / k:
                b.tail = B(giu["Head"]["head"])
            elif "UpperTorso" in giu and (B(giu["UpperTorso"]["head"]) - b.head).length > 0.05 / k:
                b.tail = B(giu["UpperTorso"]["head"])
            else:
                c = B(p["pos"])
                d = c - b.head
                if p["name"].endswith("Foot"):
                    b.tail = b.head + Vector((0, max(0.2, p["size"][2] * 0.6) / k, -meta))
                else:
                    b.tail = b.head + (d.normalized() * max(d.length * 2, meta * 1.2, 0.2 / k) if d.length > 1e-4 else Vector((0, 0, max(meta * 2, 0.2 / k))))
            b.align_roll(Vector((0, -1, 0)) if abs((b.tail - b.head).normalized().y) < 0.9 else Vector((0, 0, 1)))
            eb[i] = b
        for i, p in enumerate(parti):
            if p["parent"] is not None:
                eb[i].parent = eb[p["parent"]]
    finally:
        bpy.ops.object.mode_set(mode="OBJECT")
    arm.display_type = "STICK"
    ob.show_in_front = True
    for i, p in enumerate(parti):
        if i == 0 and p["name"] == "HumanoidRootPart":
            continue
        o = bpy.data.objects.new(p["name"], _scatola(p["name"], p, k))
        coll.objects.link(o)
        o.parent = ob
        g = o.vertex_groups.new(name=p["name"])
        g.add(range(len(o.data.vertices)), 1.0, "REPLACE")
        o.modifiers.new("Armatura", "ARMATURE").object = ob
        o.hide_select = True
    anima(ob, j, tutte)
    return ob


def anima(ob, j, tutte=False):
    """Mette la clip su un'armatura con le ossa chiamate come dice `j`."""
    sc, _ = vista()
    nomi = [p["name"] for p in j["parts"]] if not j.get("bones") else j["bones"]
    n = j["n"]
    rot, pos = da64(j["rot"], "<f4").reshape(n, -1, 4).astype(np.float64), da64(j["pos"], "<f4").reshape(n, -1, 3).astype(np.float64)
    inizio = sc.frame_preview_start if sc.use_preview_range else sc.frame_start
    rad = nomi[j["root"]] if j.get("bones") and j.get("root") is not None else None
    a, c = _pose(ob, nomi, rot, pos, j["fps"], j["name"], tutte, inizio, rad)
    fps = sc.render.fps / sc.render.fps_base
    for m in j.get("markers", []):
        x = a.pose_markers.new(m["name"])
        x.frame = round(inizio + m["t"] * fps)
    fine = inizio + j["length"] * fps
    sc.use_preview_range = True
    sc.frame_preview_start, sc.frame_preview_end = inizio, max(inizio + 1, math.ceil(fine - 1e-4))
    ob["fucina_clip"], ob["fucina_pr"], ob["fucina_rig"], ob["fucina_ciclo"] = j["id"], j.get("pr", ""), j["rig"], bool(j["loop"])
    ob["fucina_durata"], ob["fucina_inizio"] = float(j["length"]), float(inizio)
    # i marcatori di Blender stanno sui fotogrammi interi: qui resta il momento esatto
    ob["fucina_marker"] = json.dumps([[m["name"], m["t"]] for m in j.get("markers", [])])
    sc.frame_set(inizio)
    return c


def _canali_di(az):
    """Tutte le curve di un'azione, con o senza livelli."""
    if hasattr(az, "layers"):
        v = [c for l in az.layers for t in l.strips for cb in getattr(t, "channelbags", []) for c in cb.fcurves]
        if v or not hasattr(az, "fcurves"):
            return v
    return list(az.fcurves)


def _assegna(ob, az):
    ad = ob.animation_data_create()
    ad.action = az
    if hasattr(ad, "action_slot") and ad.action_slot is None and len(getattr(az, "slots", [])):
        ad.action_slot = az.slots[0]


def _azioni_per(ob):
    """Le azioni fatte per questa armatura: quella attiva per prima, poi le altre che muovono le sue ossa."""
    nomi = {b.name for b in ob.data.bones}
    v = [ob.animation_data.action] if ob.animation_data and ob.animation_data.action else []
    for az in bpy.data.actions:
        if az in v:
            continue
        b = {c.data_path.split('"')[1] for c in _canali_di(az) if c.data_path.startswith('pose.bones["')}
        if b and len(b & nomi) * 2 > len(b):
            v.append(az)
    # un'azione che non tocca nessun osso non è una clip, se ce ne sono altre
    vere = [a for a in v if any(c.data_path.startswith("pose.bones[") for c in _canali_di(a))]
    return vere or v


def ossa_di(ob):
    """Le ossa a riposo, nel mondo e negli assi di Fucina."""
    k = misura()
    W = ob.matrix_world
    f = lambda v: [round(v.x * k, 6), round(v.z * k, 6), round(-v.y * k, 6)]
    b = list(ob.data.bones)
    ix = {x.name: i for i, x in enumerate(b)}
    return [{"name": x.name, "head": f(W @ x.head_local), "tail": f(W @ x.tail_local), "parent": ix[x.parent.name] if x.parent else None} for x in b]


def leggi_clip(ob, nome=None, rig="auto"):
    """L'animazione di un'armatura come la vuole Fucina: giri nel mondo rispetto al riposo, qualunque sia l'orientamento delle ossa."""
    sc, _ = vista()
    k = misura()
    fps = sc.render.fps / sc.render.fps_base
    az = ob.animation_data.action if ob.animation_data else None
    nla = ob.animation_data and len(ob.animation_data.nla_tracks)
    nostra = "fucina_durata" in ob
    a, b = az.frame_range if az else (sc.frame_start, sc.frame_end)
    if sc.use_preview_range:
        a, b = sc.frame_preview_start, sc.frame_preview_end
        if nostra and abs(a - ob["fucina_inizio"]) < 0.5 and abs(b - (a + ob["fucina_durata"] * fps)) < 1.01:
            b = a + ob["fucina_durata"] * fps
            # chiavi oltre la fine che avevamo impostato noi: la clip si è allungata
            if az and az.frame_range[1] > b + 0.6:
                b = az.frame_range[1]
    elif nla and not az:
        a, b = sc.frame_start, sc.frame_end
    if not az and not nla and not any(pb.constraints for pb in ob.pose.bones) and not _animato(ob):
        raise Errore(f"{ob.name} non ha un'animazione")
    bb = list(ob.data.bones)
    volte = max(1, math.ceil(119.9 / fps))
    if (b - a) * volte * len(bb) > 150000:
        volte = max(1, math.ceil(59.9 / fps))
    campioni = fps * volte
    n = max(1, round((b - a) * volte)) + 1
    if n > 60 * campioni + 1:
        n = int(60 * campioni) + 1
    ora = (sc.frame_current, sc.frame_subframe)
    sc.frame_set(int(math.floor(a)), subframe=a - math.floor(a))
    W0 = ob.matrix_world.copy()
    ip = [((W0 @ x.matrix_local).to_quaternion()).inverted() for x in bb]
    ossa = ossa_di(ob)
    rot, pos = np.empty((n, len(bb), 4), np.float32), np.empty((n, len(bb), 3), np.float32)
    try:
        for i in range(n):
            f = a + i / volte
            sc.frame_set(int(math.floor(f + 1e-6)), subframe=min(0.999, max(0.0, f - math.floor(f + 1e-6))))
            ev = ob.evaluated_get(bpy.context.evaluated_depsgraph_get())
            W = ev.matrix_world
            for c, x in enumerate(bb):
                m = W @ ev.pose.bones[x.name].matrix
                q = m.to_quaternion() @ ip[c]
                t = m.translation
                rot[i, c] = (q.x, q.z, -q.y, q.w)
                pos[i, c] = (t.x * k, t.z * k, -t.y * k)
    finally:
        sc.frame_set(ora[0], subframe=ora[1])
    seg = [(m.frame, m.name) for m in (az.pose_markers if az else [])] or [(m.frame, m.name) for m in sc.timeline_markers]
    esatti = json.loads(ob["fucina_marker"]) if nostra and ob.get("fucina_marker") else []

    def quando(f, nm):
        t = next((t for n, t in esatti if n == nm and round(a + t * fps) == f), None)
        return (f - a) / fps if t is None else t
    ciclo = bool(ob["fucina_ciclo"]) if "fucina_ciclo" in ob else bool(az and az.use_cyclic) if az and az.use_frame_range else None
    return {"name": nome or (az.name if az else ob.name), "rig": rig, "bones": ossa, "fps": campioni, "rot": b64(rot, "<f4"), "pos": b64(pos, "<f4"), "markers": [{"t": quando(f, nm), "name": nm} for f, nm in seg if a - 0.01 <= f <= b + 0.01], "loop": ciclo}


# ---------------------------------------------------------------- effetti
def _lettore(modulo):
    """Accende per questa volta un lettore di file che nelle preferenze è spento."""
    import addon_utils
    try:
        if not addon_utils.check(modulo)[1]:
            addon_utils.enable(modulo)
    except Exception:
        pass


def prendi_effetto(ident, nome):
    """L'effetto con i suoi pezzi in movimento, in una raccolta tutta sua. Riprenderlo sostituisce quella vecchia."""
    sc, _ = vista()
    fps = sc.render.fps / sc.render.fps_base
    b = chiedi(f"/blender/effect?id={quote(ident)}&fps={fps:.4f}", attesa=180, grezzo=True)
    f = os.path.join(tempfile.gettempdir(), f"fucina-{uuid.uuid4().hex}.glb")
    with open(f, "wb") as x:
        x.write(b)
    prima = set(bpy.data.objects)
    era = (sc.frame_start, sc.frame_end, sc.frame_current)
    _lettore("io_scene_gltf2")
    try:
        bpy.ops.import_scene.gltf(filepath=f)
    finally:
        try:
            os.remove(f)
        except OSError:
            pass
    nuovi = [o for o in bpy.data.objects if o not in prima]
    if not any(o.type == "MESH" for o in nuovi):
        for o in nuovi:
            bpy.data.objects.remove(o, do_unlink=True)
        raise Errore(f"{nome} non ha pezzi 3D: particelle, nastri e luci restano in Fucina")
    vecchie = [c for c in bpy.data.collections if c.get("fucina_effetto") == ident and c.get("fucina_pr") == st.pr]
    for c in vecchie:
        for o in list(c.objects):
            bpy.data.objects.remove(o, do_unlink=True)
        bpy.data.collections.remove(c)
    c = bpy.data.collections.new(f"Fucina · {nome}")
    c["fucina_effetto"], c["fucina_pr"] = ident, st.pr
    sc.collection.children.link(c)
    for o in nuovi:
        for x in list(o.users_collection):
            x.objects.unlink(o)
        c.objects.link(o)
    for o in nuovi:
        # questi vuoti accendono e spengono i pezzi: nascosti, non riempiono la vista di linee tratteggiate
        if o.type == "EMPTY" and o.parent and o.animation_data:
            try:
                o.hide_set(True)
            except RuntimeError:
                pass
    sc.frame_start, sc.frame_current = era[0], era[2]
    fine = max((o.animation_data.action.frame_range[1] for o in nuovi if o.animation_data and o.animation_data.action), default=era[1])
    sc.frame_end = max(era[1], math.ceil(fine))
    if not vecchie and not bpy.app.background:
        # all'inizio i pezzi sono ancora piccoli o nascosti: la vista si prende da un momento pieno
        sc.frame_set(int(era[0] + (fine - era[0]) * 0.3))
        inquadra()
        sc.frame_set(era[2])
    return len([o for o in nuovi if o.type == "MESH"])


# ---------------------------------------------------------------- stato e collegamento dal vivo
class Stato:
    def __init__(s):
        s.fine = threading.Event()
        s.pronto, s.arrivi, s.partenze = threading.Event(), queue.Queue(), queue.Queue()
        s.richiesta, s.attesa_polso = None, False
        s.su, s.pr, s.app, s.addon, s.testo, s.guasto = False, "", "", "", "", False
        s.elenchi, s.elenchi_rev, s.persi = {}, "", []
        s.leg = {}
        s.sporchi, s.volo, s.rinvio = {}, set(), {}
        s.muto = 0
        s.nomi, s.visti, s.pesanti = {}, 0.0, set()
        s.cotti, s.fissi, s.copie = {}, set(), {}

    # i legami stanno negli oggetti (restano nel file .blend) e, durante il lavoro, qui: così Ctrl+Z non li confonde
    def scansiona(s):
        """Quali oggetti sono collegati. Una copia fatta con Maiusc+D porta con sé il legame dell'originale: glielo si toglie."""
        doppi = {}
        for o in bpy.data.objects:
            u = o.get("fucina_uid")
            if not u or o.library:
                continue
            a = doppi.get(u)
            if a:
                via = o if o.get("fucina_nome") != o.name else a
                s.sciogli(via)
                if via is o:
                    continue
            doppi[u] = o
            if u not in s.leg:
                s.leg[u] = {"id": o.get("fucina_id", ""), "pr": o.get("fucina_pr", ""), "rev": o.get("fucina_rev", ""), "h": o.get("fucina_h", ""), "ht": "", "layer": json.loads(o["fucina_liv"]) if o.get("fucina_liv") else None, "verifica": True}
        s.nomi, s.visti = {o.name: u for u, o in doppi.items()}, time.monotonic()

    def collegati(s):
        if time.monotonic() - s.visti > 1.0:
            s.scansiona()
        v = {}
        for n, u in s.nomi.items():
            o = bpy.data.objects.get(n)
            if o and o.get("fucina_uid") == u and u in s.leg:
                v[o] = s.leg[u]
        return v

    def legame(s, o):
        u = o.get("fucina_uid")
        return s.leg.get(u) if u and s.leg.get(u, {}).get("pr") == s.pr else None

    def lega(s, o, ident, pr, rev, layer):
        u = o.get("fucina_uid") or uuid.uuid4().hex
        o["fucina_uid"], o["fucina_nome"] = u, o.name
        l = s.leg[u] = {"id": ident, "pr": pr, "rev": rev, "h": "", "ht": "", "layer": layer}
        s.segna(o, l)
        l["h"], l["ht"] = s.conto(o, l)
        s.segna(o, l)
        s.sporchi.pop(o.name, None)
        s.nomi[o.name] = u

    def segna(s, o, l):
        for k, v in (("fucina_id", l["id"]), ("fucina_pr", l["pr"]), ("fucina_rev", l["rev"]), ("fucina_h", l["h"]), ("fucina_liv", json.dumps(l["layer"]) if l["layer"] else "")):
            if o.get(k) != v:
                o[k] = v

    def sciogli(s, o):
        if o.get("fucina_nome") == o.name:
            s.leg.pop(o.get("fucina_uid"), None)
        s.nomi.pop(o.name, None)
        for k in [k for k in o.keys() if k.startswith("fucina_")]:
            del o[k]

    def conto(s, o, l):
        """Impronte di geometria e posizione, per sapere se qualcosa è cambiato davvero."""
        j = s.leggi(o, l)
        return (impronta(j["mesh"]) if j else "", impronta({k: j[k] for k in ("loc", "rot", "scale")}) if j else "")

    def leggi(s, o, l):
        k = misura()
        dg = bpy.context.evaluated_depsgraph_get()
        M = o.matrix_world
        w = nel_mondo(M, k)
        c = Matrix.Scale(k, 4)
        if not l["layer"]:
            c = c @ M.to_3x3().to_4x4()
            w = Matrix.Identity(4)
        elif not pulita(w):
            c = c @ M.to_3x3().to_4x4()
            w = Matrix.Translation(w.translation)
        with Forma(o, dg) as me:
            if me is None or not len(me.polygons):
                return None
            if len(me.polygons) > 120000:
                if o.name not in s.pesanti:
                    s.pesanti.add(o.name)
                    dillo(f"{o.name} ha {len(me.polygons)} facce: troppe per il collegamento dal vivo", True)
                return None
            _, tinte, attr, _ = aspetto(o, me)
            r = rete(me, c, tinte, attr)
        t, q, sc = w.decompose()
        return {"mesh": r, "loc": [round(x, 5) for x in t], "rot": [round(x, 6) for x in (q.x, q.y, q.z, q.w)], "scale": [round(abs(x), 5) for x in sc]}


st = Stato()


def _ascolta(s):
    while not s.fine.is_set():
        if not s.pronto.wait(0.5):
            continue
        s.pronto.clear()
        try:
            s.arrivi.put(("polso", chiedi("/blender/pulse", s.richiesta, attesa=20)))
        except Exception as e:
            s.arrivi.put(("giu", str(e)))
            s.fine.wait(1.5)


def _manda(s):
    while not s.fine.is_set():
        try:
            via, corpo, poi = s.partenze.get(timeout=0.5)
        except queue.Empty:
            continue
        try:
            r, e = chiedi(via, corpo, attesa=60), None
        except Exception as x:
            r, e = None, str(x)
        if poi:
            s.arrivi.put(("fatto", (poi, r, e)))


def dillo(t, guasto=False):
    st.testo, st.guasto = t, guasto
    for w in bpy.context.window_manager.windows:
        for a in w.screen.areas:
            if a.type == "VIEW_3D":
                a.tag_redraw()


def esito(j, r, obs):
    """Dopo un invio: ogni oggetto ricorda a cosa corrisponde in Fucina."""
    st.pr = r["pr"]
    per = {o.name: o for o in obs}
    for x in r["objects"]:
        o = per.get(x["uid"])
        if o:
            st.lega(o, x["id"], r["pr"], x["rev"], x["layer"])
            if x["uid"] in st.fissi or any(y["uid"] == x["uid"] and ("seq" in y or "anim" in y) for y in j["objects"]):
                o["fucina_fermo"] = True
            elif "fucina_fermo" in o:
                del o["fucina_fermo"]
    nate = {}
    for x in r["objects"]:
        if x["uid"] in st.copie and x["layer"]:
            nate.setdefault(st.copie[x["uid"]], []).append([*x["layer"], x["id"]])
    for o in obs:
        if o.name in nate:
            o["fucina_copie"], o["fucina_copie_pr"] = json.dumps(nate[o.name]), r["pr"]
        elif "fucina_copie" in o and j.get("into") == "effect":
            del o["fucina_copie"]
    for k, v in r.get("images", {}).items():
        i = bpy.data.images.get(k)
        if k in st.cotti:
            st.cotti[k]["fucina_tex"], st.cotti[k]["fucina_tex_pr"] = v["id"], r["pr"]
        elif i:
            i["fucina_id"], i["fucina_pr"] = v["id"], r["pr"]


def spedisci(obs, dove):
    """Manda questi oggetti a Fucina. Restituisce una frase da mostrare."""
    if not obs:
        raise Errore("scegli almeno un oggetto con delle facce")
    c = opz()
    avv = []
    forno = Forno(int(c.lato), int(c.quadri)) if c.cuoci else None
    st.muto += 1
    st.cotti, st.fissi = {}, set()
    try:
        j = pacco(obs, dove, c.movimento, c.deformazioni, c.forme, True, avv, forno)
    finally:
        if forno:
            forno.pulisci()
        st.muto -= 1
    if not j["objects"]:
        raise Errore("; ".join(avv) or "non c'è niente da mandare")
    j["into"] = dove
    # le copie mandate l'altra volta lasciano il posto a quelle di adesso
    j["via"] = [x for o in obs if o.get("fucina_copie") and o.get("fucina_copie_pr") == st.pr for x in json.loads(o["fucina_copie"])] if dove == "effect" else []
    r = chiedi("/blender/push", j, attesa=180)
    esito(j, r, obs)
    n = len(r["objects"])
    t = f"{'un oggetto' if n == 1 else f'{n} oggetti'} in Fucina"
    return t, avv + r.get("warnings", [])


def spedisci_clip(ob, rig="auto", nuova=False):
    if not ob or ob.type != "ARMATURE":
        raise Errore("scegli un'armatura")
    st.muto += 1
    try:
        k = leggi_clip(ob, None, rig)
    finally:
        st.muto -= 1
    if not nuova and ob.get("fucina_clip") and ob.get("fucina_pr") == st.pr:
        k["clip"] = ob["fucina_clip"]
        if rig == "auto" and ob.get("fucina_rig"):
            k["rig"] = ob["fucina_rig"]
    r = chiedi("/blender/push", {"objects": [], "clips": [k]}, attesa=180)
    st.pr = r["pr"]
    ob["fucina_clip"], ob["fucina_pr"] = r["clips"][0], r["pr"]
    return "animazione in Fucina", r.get("warnings", [])


def prendi_clip(ident, ob=None, tutte=False):
    sc, _ = vista()
    fps = sc.render.fps / sc.render.fps_base
    c = {"clip": ident, "fps": min(120.0, fps * max(1, math.ceil(119.9 / fps)))}
    if ob:
        c["bones"] = ossa_di(ob)
    j = chiedi("/blender/clip", c, attesa=120)
    if ob:
        j["bones"] = [b["name"] for b in c["bones"]]
        anima(ob, j, tutte)
        ob.pop("fucina_rig", None)
        return ob
    return personaggio(j, tutte)


def _lavoro(j):
    """Un comando arrivato da Fucina."""
    k = j["kind"]
    if k == "mesh":
        prendi_mesh(j["data"], j["pr"])
        return f"{j['data']['name']} è in Blender: le modifiche passano dal vivo"
    if k == "effect":
        n = prendi_effetto(j["effect"], j["name"])
        return f"{j['name']}: {n} pezzi in movimento"
    if k == "clip":
        in_posa(prendi_clip(j["clip"]))
        return f"{j['name']} è pronta da animare"
    if k == "take":
        if j["what"] == "clip":
            _, vl = vista()
            a = vl.objects.active
            a = a if a and a.type == "ARMATURE" else next((o for o in vl.objects.selected if o.type == "ARMATURE"), None) or next((o for o in vl.objects if o.type == "ARMATURE"), None)
            t, avv = spedisci_clip(a)
        else:
            t, avv = spedisci(scelti(), "library" if j["what"] == "library" else "effect")
        return "; ".join([t] + avv)
    raise Errore(f"comando '{k}' sconosciuto: aggiorna il collegamento")


def _polso(r):
    st.su = True
    if st.pr != r["pr"]:
        st.pr = r["pr"]
        st.persi = []
    st.app, st.addon = r.get("app", ""), r.get("addon", "")
    if "lists" in r:
        st.elenchi, st.elenchi_rev = r["lists"], r["lists_rev"]
    if r.get("lost") is not None:
        st.persi = r["lost"]
        for o, l in list(st.collegati().items()):
            if l["pr"] == st.pr and l["id"] in st.persi:
                st.sciogli(o)
    if st.testo == "" or st.guasto and st.testo == "Fucina non è aperta":
        dillo("")
    for j in r.get("jobs", []):
        try:
            t, ok = _lavoro(j), True
            if j["kind"] != "take":
                ricorda("Da Fucina")
        except Exception as e:
            t, ok = perche(e), False
            if not isinstance(e, Errore):
                traceback.print_exc()
        dillo(t, not ok)
        st.partenze.put(("/blender/done", {"job": j.get("job"), "ok": ok, "text": t, "quiet": ok and j["kind"] == "take"}, None))
    for d in r.get("meshes", []):
        for o, l in st.collegati().items():
            if l["id"] == d["id"] and l["pr"] == st.pr:
                st.rinvio[o.name] = d


def _rinviati():
    """Modelli cambiati in Fucina: si applicano quando qui nessuno ci sta lavorando sopra."""
    fatti = False
    for nome, d in list(st.rinvio.items()):
        o = bpy.data.objects.get(nome)
        l = st.legame(o) if o else None
        if not l or l["id"] != d["id"] or l["rev"] == d["rev"]:
            del st.rinvio[nome]
            continue
        if nome in st.volo or nome in st.sporchi:
            continue
        if o.mode != "OBJECT" or o.type != "MESH":
            continue
        del st.rinvio[nome]
        if any(m.type != "ARMATURE" for m in o.modifiers) or o.data.shape_keys or o.get("fucina_fermo"):
            l["rev"] = d["rev"]
            dillo(f"{o.name} ha modificatori: Fucina riceve da qui, ma non lo cambia")
            continue
        if o.data.users > 1:
            o.data = o.data.copy()
        st.muto += 1
        try:
            applica(o, d)
        finally:
            st.muto -= 1
        l["rev"] = d["rev"]
        l["h"], l["ht"] = st.conto(o, l)
        st.segna(o, l)
        st.sporchi.pop(nome, None)
        fatti = True
    if fatti:
        ricorda("Aggiornato da Fucina")


def _verifica():
    """Dopo l'apertura di un file: chi è cambiato mentre i due programmi erano scollegati?"""
    for o, l in st.collegati().items():
        if not l.pop("verifica", False) or l["pr"] != st.pr:
            continue
        h, ht = st.conto(o, l)
        l["ht"] = ht
        if h != l["h"] and l["h"]:
            try:
                altra = chiedi("/blender/mesh?id=" + quote(l["id"]), attesa=20)["rev"]
            except Errore:
                altra = l["rev"]
            if altra != l["rev"]:
                st.sciogli(o)
                dillo(f"{o.name} è cambiato sia qui sia in Fucina mentre erano scollegati: li ho separati, così non si perde niente", True)
                continue
            st.sporchi[o.name] = 0.0


def _vivi():
    """Le modifiche fatte in Blender partono appena la mano si ferma un attimo."""
    c = opz()
    t = time.monotonic()
    pronti = [n for n, q in st.sporchi.items() if t - q > 0.22 and n not in st.volo]
    if not pronti or any(w.screen.is_animation_playing for w in bpy.context.window_manager.windows):
        return
    for n in pronti:
        st.sporchi.pop(n, None)
        o = bpy.data.objects.get(n)
        l = st.legame(o) if o else None
        if not l or not c.vivo or o.get("fucina_fermo"):
            continue
        j = st.leggi(o, l)
        if not j:
            continue
        h, ht = impronta(j["mesh"]), impronta({k: j[k] for k in ("loc", "rot", "scale")})
        if h == l["h"] and (ht == l["ht"] or not l["layer"]):
            continue
        x = {"uid": n, "id": l["id"], "name": o.name, "loc": j["loc"], "rot": j["rot"], "scale": j["scale"]}
        if h != l["h"]:
            x["mesh"] = j["mesh"]
        if l["layer"]:
            x["layer"] = l["layer"]
        st.volo.add(n)

        def poi(r, e, n=n, h=h, ht=ht, l=l):
            st.volo.discard(n)
            o = bpy.data.objects.get(n)
            if e or not r["objects"]:
                dillo(e or "; ".join(r["warnings"]), True)
                return
            l["h"], l["ht"] = h, ht
            if r["objects"][0]["rev"]:
                l["rev"] = r["objects"][0]["rev"]
            if o:
                st.segna(o, l)
            st.rinvio.pop(n, None)
        st.partenze.put(("/blender/push", {"live": True, "pr": st.pr, "objects": [x]}, poi))


def batti():
    """Il battito del collegamento, nel filo principale di Blender."""
    if bpy.app.is_job_running("RENDER"):
        return 0.5
    # il contesto serve solo quando c'è qualcosa da fare
    fermo = st.arrivi.empty() and not st.sporchi and not st.rinvio
    with contextlib.nullcontext() if fermo else contesto():
        return _batti()


def _batti():
    try:
        while True:
            try:
                k, d = st.arrivi.get_nowait()
            except queue.Empty:
                break
            if k == "fatto":
                d[0](d[1], d[2])
                continue
            st.attesa_polso = False
            if k == "giu":
                if st.su or st.testo == "":
                    dillo(d, True)
                st.su = False
                continue
            era = st.su
            _polso(d)
            if not era:
                dillo("")
        if st.su:
            _verifica()
            _rinviati()
            _vivi()
        if not st.attesa_polso:
            o = [o.name for o in scelti()][:50]
            _, vl = vista()
            a = vl.objects.active
            st.richiesta = {"v": VERSIONE, "blender": bpy.app.version_string.split(" ")[0], "file": bpy.path.basename(bpy.data.filepath), "path": os.path.abspath(__file__), "pr": st.pr, "links": {l["id"]: l["rev"] for l in st.collegati().values() if l["pr"] == st.pr and l["id"]}, "selected": o, "armature": a.name if a and a.type == "ARMATURE" else "", "lists": st.elenchi_rev, "lost": st.persi, "wait": 2.0}
            st.attesa_polso = True
            st.pronto.set()
    except Exception:
        traceback.print_exc()
        return 1.0
    return 0.1


@persistent
def _cambio(scena, dg):
    if st.muto:
        return
    t = time.monotonic()
    for u in dg.updates:
        i = u.id.original
        if isinstance(i, bpy.types.Object):
            if i.get("fucina_uid") and (u.is_updated_geometry or u.is_updated_transform):
                st.sporchi[i.name] = t
        elif isinstance(i, (bpy.types.Mesh, bpy.types.Material)):
            for n in list(st.nomi):
                o = bpy.data.objects.get(n)
                if o and (o.data == i or any(s.material == i for s in o.material_slots)):
                    st.sporchi[n] = t


@persistent
def _annullato(*_):
    st.visti = 0.0
    for o in bpy.data.objects:
        if o.get("fucina_uid"):
            st.sporchi[o.name] = time.monotonic()


@persistent
def _aperto(*_):
    st.visti = 0.0
    st.nomi.clear()
    st.leg.clear()
    st.sporchi.clear()
    st.volo.clear()
    st.rinvio.clear()


# ---------------------------------------------------------------- comandi e pannello
_elenchi_vivi = {}


def _voci(k):
    def f(self, ctx):
        v = [(i, n, "") for i, n in st.elenchi.get(k, [])] or [("", "(niente)", "")]
        _elenchi_vivi[k] = v
        return v
    return f


def _rig(self, ctx):
    v = [("auto", "Automatico", "Riconosce R15, R6, Mixamo, Rigify e i rig inviati da Studio")] + [(i, n, "") for i, n in st.elenchi.get("rigs", [["R15", "R15"], ["R6", "R6"]])]
    _elenchi_vivi["rig"] = v
    return v


class Opzioni(bpy.types.PropertyGroup):
    vivo: bpy.props.BoolProperty(name="Dal vivo", default=True, description="Le modifiche agli oggetti collegati passano da sole, in entrambe le direzioni")
    movimento: bpy.props.BoolProperty(name="Con il movimento", default=True, description="Porta anche posizione, rotazione, scala, comparsa e colore fotogramma per fotogramma")
    deformazioni: bpy.props.BoolProperty(name="Con le deformazioni", default=True, description="Tessuti, fluidi, shape key, ossa e nodi che cambiano la forma diventano una sequenza di mesh")
    forme: bpy.props.IntProperty(name="Forme", default=16, min=2, max=60, description="Quante forme tenere di una deformazione: in Roblox ognuna è un MeshPart")
    cuoci: bpy.props.BoolProperty(name="Cuoci i materiali", default=True, description="Rumore, rampe, maschere e miscele di nodi diventano una texture. Quelli animati diventano un flipbook")
    lato: bpy.props.EnumProperty(name="Texture", default="512", items=[("256", "256 px", ""), ("512", "512 px", ""), ("1024", "1024 px", "")], description="Lato della texture cotta")
    quadri: bpy.props.EnumProperty(name="Fotogrammi", default="16", items=[("1", "Ferma", "Solo il primo fotogramma"), ("4", "4 fotogrammi", "2 × 2, ognuno da 512 pixel"), ("16", "16 fotogrammi", "4 × 4, ognuno da 256 pixel"), ("64", "64 fotogrammi", "8 × 8, ognuno da 128 pixel")], description="Quanti fotogrammi ha il flipbook di un materiale animato")
    scala: bpy.props.FloatProperty(name="Stud per unità", default=1.0, min=0.001, max=1000.0, description="Quanti stud di Roblox vale un'unità di Blender")
    mesh: bpy.props.EnumProperty(name="Mesh", items=_voci("meshes"))
    effetto: bpy.props.EnumProperty(name="Effetto", items=_voci("effects"))
    clip: bpy.props.EnumProperty(name="Clip", items=_voci("clips"))
    rig: bpy.props.EnumProperty(name="Rig", items=_rig)
    tutte: bpy.props.BoolProperty(name="Una chiave per fotogramma", default=False, description="Identica al fotogramma, ma scomoda da modificare. Spento: solo le chiavi che servono")


class _Base:
    bl_options = {"REGISTER", "UNDO"}

    def execute(self, ctx):
        ob = ctx.active_object
        modo = ob.mode if ob else "OBJECT"
        try:
            if modo != "OBJECT":
                bpy.ops.object.mode_set(mode="OBJECT")
            t, avv = self.fai(ctx)
        except Errore as e:
            dillo(str(e), True)
            self.report({"ERROR"}, str(e))
            return {"CANCELLED"}
        finally:
            # chi stava posando o modellando continua da dov'era
            if modo != "OBJECT" and ctx.view_layer.objects.active == ob and ob.mode == "OBJECT":
                try:
                    bpy.ops.object.mode_set(mode=modo)
                except (RuntimeError, TypeError):
                    pass
        dillo("; ".join([t] + avv))
        for a in avv:
            self.report({"WARNING"}, a)
        self.report({"INFO"}, t)
        return {"FINISHED"}


class FUCINA_OT_manda(_Base, bpy.types.Operator):
    bl_idname, bl_label = "fucina.manda", "Manda a Fucina"
    bl_description = "Manda gli oggetti scelti"
    dove: bpy.props.EnumProperty(items=[("effect", "Nell'effetto", "Diventano livelli dell'effetto aperto, ognuno al suo posto"), ("library", "Nelle mesh", "Solo il modello, da usare dove vuoi")])

    def fai(self, ctx):
        return spedisci(scelti(), self.dove)


class FUCINA_OT_mesh(_Base, bpy.types.Operator):
    bl_idname, bl_label = "fucina.prendi_mesh", "Prendi la mesh"
    bl_description = "Porta qui il modello e lo tiene collegato"

    def fai(self, ctx):
        i = opz().mesh
        if not i:
            raise Errore("in Fucina non ci sono mesh")
        r = chiedi("/blender/mesh?id=" + quote(i))
        prendi_mesh(r, r["pr"])
        return f"{r['name']} collegata", []


class FUCINA_OT_effetto(_Base, bpy.types.Operator):
    bl_idname, bl_label = "fucina.prendi_effetto", "Prendi l'effetto"
    bl_description = "I pezzi 3D dell'effetto con il loro movimento e le texture. Particelle, beam e luci restano in Fucina"

    def fai(self, ctx):
        i = opz().effetto
        n = dict(st.elenchi.get("effects", [])).get(i)
        if not n:
            raise Errore("in Fucina non ci sono effetti")
        return f"{n}: {prendi_effetto(i, n)} pezzi in movimento", []


class FUCINA_OT_clip(_Base, bpy.types.Operator):
    bl_idname, bl_label = "fucina.prendi_clip", "Prendi personaggio e animazione"
    bl_description = "Crea il rig di Roblox con la clip già in movimento"
    qui: bpy.props.BoolProperty(default=False)

    def fai(self, ctx):
        i = opz().clip
        if not i:
            raise Errore("in Fucina non ci sono clip")
        ob = ctx.active_object if self.qui else None
        if self.qui and (not ob or ob.type != "ARMATURE"):
            raise Errore("scegli un'armatura")
        a = prendi_clip(i, ob, opz().tutte)
        if self.qui:
            solo(a)
        else:
            in_posa(a)
        return "animazione pronta", []


class FUCINA_OT_manda_clip(_Base, bpy.types.Operator):
    bl_idname, bl_label = "fucina.manda_clip", "Manda l'animazione"
    bl_description = "L'animazione dell'armatura scelta diventa una clip per il rig di Roblox"
    nuova: bpy.props.BoolProperty(default=False)

    def fai(self, ctx):
        return spedisci_clip(ctx.active_object, opz().rig, self.nuova)


class FUCINA_OT_immagine(_Base, bpy.types.Operator):
    bl_idname, bl_label = "fucina.manda_immagine", "Manda l'immagine a Fucina"
    bl_description = "L'immagine aperta diventa una texture del progetto"

    def fai(self, ctx):
        i = getattr(ctx.space_data, "image", None)
        b = immagine(i) if i else None
        if not b:
            raise Errore("apri un'immagine")
        r = chiedi("/blender/push", {"objects": [], "images": {i.name: {"name": os.path.splitext(i.name)[0], "png": base64.b64encode(b).decode(), "id": i.get("fucina_id", "") if i.get("fucina_pr", "") == st.pr else ""}}})
        if i.name not in r["images"]:
            raise Errore("; ".join(r["warnings"]) or "Fucina non l'ha accettata")
        i["fucina_id"], i["fucina_pr"] = r["images"][i.name]["id"], r["pr"]
        return f"{i.name} è tra le texture di Fucina", []


class FUCINA_OT_scollega(bpy.types.Operator):
    bl_idname, bl_label, bl_options = "fucina.scollega", "Scollega", {"REGISTER", "UNDO"}
    bl_description = "Gli oggetti scelti restano qui e in Fucina, ma non si aggiornano più a vicenda"

    def execute(self, ctx):
        for o in ctx.selected_objects:
            if o.get("fucina_uid"):
                st.sciogli(o)
        return {"FINISHED"}


def _righe(l, testo, icona="NONE", largo=34):
    r = ""
    for p in testo.split():
        if len(r) + len(p) > largo and r:
            l.label(text=r, icon=icona)
            icona, r = "NONE" if icona == "NONE" else "BLANK1", ""
        r = (r + " " + p).strip()
    if r:
        l.label(text=r, icon=icona)


class FUCINA_PT_base(bpy.types.Panel):
    bl_idname, bl_label, bl_space_type, bl_region_type, bl_category = "FUCINA_PT_base", "Fucina", "VIEW_3D", "UI", "Fucina"

    def draw(self, ctx):
        l = self.layout
        if not st.su:
            _righe(l.column(align=True), "Apri Fucina: il collegamento parte da solo", "UNLINKED")
            return
        e = st.elenchi
        c = l.column(align=True)
        c.label(text=e.get("name", "") or "Collegato", icon="LINKED")
        if st.addon and st.addon != VERSIONE:
            _righe(l.column(align=True), "C'è una versione nuova del collegamento: da Fucina premi Installa in Blender e riavvia Blender", "FILE_REFRESH")
        # la riga c'è sempre: così i pulsanti sotto non si spostano quando arriva un messaggio
        _righe(l.column(align=True), st.testo or "Pronto", "ERROR" if st.guasto else "INFO" if st.testo else "CHECKMARK")


class _Figlio:
    bl_space_type, bl_region_type, bl_category, bl_parent_id = "VIEW_3D", "UI", "Fucina", "FUCINA_PT_base"

    @classmethod
    def poll(cls, ctx):
        return st.su


class FUCINA_PT_manda(_Figlio, bpy.types.Panel):
    bl_idname, bl_label = "FUCINA_PT_manda", "Manda"

    def draw(self, ctx):
        l, c = self.layout, ctx.scene.fucina
        n = len([o for o in ctx.selected_objects if portabile(o)])
        k = l.column(align=True)
        k.enabled = n > 0
        k.scale_y = 1.3
        k.operator("fucina.manda", text=f"Nell'effetto {st.elenchi.get('effect_name') or ''}".strip(), icon="EXPORT").dove = "effect"
        k.operator("fucina.manda", text="Tra le mesh", icon="MESH_DATA").dove = "library"
        l.label(text="Niente di scelto" if not n else "Un oggetto scelto" if n == 1 else f"{n} oggetti scelti")
        k = l.column(align=True)
        k.prop(c, "movimento")
        k.prop(c, "deformazioni")
        if c.deformazioni:
            k.prop(c, "forme")
        k.prop(c, "cuoci")
        if c.cuoci:
            r = k.row(align=True)
            r.prop(c, "lato", text="")
            r.prop(c, "quadri", text="")
        l.prop(c, "scala")


class FUCINA_PT_prendi(_Figlio, bpy.types.Panel):
    bl_idname, bl_label = "FUCINA_PT_prendi", "Prendi"

    def draw(self, ctx):
        l, c = self.layout, ctx.scene.fucina
        for p, o, i in (("mesh", "fucina.prendi_mesh", "MESH_DATA"), ("effetto", "fucina.prendi_effetto", "PARTICLES")):
            k = l.column(align=True)
            k.prop(c, p, text="")
            k.operator(o, icon=i)


class FUCINA_PT_personaggio(_Figlio, bpy.types.Panel):
    bl_idname, bl_label = "FUCINA_PT_personaggio", "Personaggio"

    def draw(self, ctx):
        l, c = self.layout, ctx.scene.fucina
        k = l.column(align=True)
        k.prop(c, "clip", text="")
        k.operator("fucina.prendi_clip", icon="ARMATURE_DATA").qui = False
        a = ctx.active_object
        if a and a.type == "ARMATURE":
            k.operator("fucina.prendi_clip", text="Applica la clip a questa armatura", icon="POSE_HLT").qui = True
        k.prop(c, "tutte")
        if a and a.type == "ARMATURE":
            k = l.column(align=True)
            sua = a.get("fucina_clip") and a.get("fucina_pr") == st.pr
            if not sua:
                k.prop(c, "rig")
            k.scale_y = 1.2
            k.operator("fucina.manda_clip", text="Aggiorna la clip in Fucina" if sua else "Manda l'animazione", icon="EXPORT").nuova = False
            if sua:
                k.operator("fucina.manda_clip", text="Manda come clip nuova", icon="ADD").nuova = True


class FUCINA_PT_legami(_Figlio, bpy.types.Panel):
    bl_idname, bl_label = "FUCINA_PT_legami", "Collegati"

    def draw(self, ctx):
        l = self.layout
        l.prop(ctx.scene.fucina, "vivo")
        v = [(o, x) for o, x in st.collegati().items() if x["pr"] == st.pr]
        if not v:
            _righe(l.column(align=True), "Gli oggetti che mandi o prendi restano collegati e si aggiornano a vicenda")
        for o, x in v[:12]:
            l.label(text=o.name, icon="OUTLINER_OB_MESH" if not x["layer"] else "SHADERFX")
        if len(v) > 12:
            l.label(text=f"e altri {len(v) - 12}")
        if any(o.get("fucina_uid") for o in ctx.selected_objects):
            l.operator("fucina.scollega", icon="UNLINKED")


class FUCINA_PT_immagine(bpy.types.Panel):
    bl_idname, bl_label, bl_space_type, bl_region_type, bl_category = "FUCINA_PT_immagine", "Fucina", "IMAGE_EDITOR", "UI", "Fucina"

    def draw(self, ctx):
        if st.su:
            self.layout.operator("fucina.manda_immagine", icon="EXPORT")
        else:
            self.layout.label(text="Apri Fucina", icon="UNLINKED")


CLASSI = (Opzioni, FUCINA_OT_manda, FUCINA_OT_mesh, FUCINA_OT_effetto, FUCINA_OT_clip, FUCINA_OT_manda_clip, FUCINA_OT_immagine, FUCINA_OT_scollega, FUCINA_PT_base, FUCINA_PT_manda, FUCINA_PT_prendi, FUCINA_PT_personaggio, FUCINA_PT_legami, FUCINA_PT_immagine)


def register():
    global st
    for c in CLASSI:
        bpy.utils.register_class(c)
    bpy.types.Scene.fucina = bpy.props.PointerProperty(type=Opzioni)
    st = Stato()
    h = bpy.app.handlers
    h.depsgraph_update_post.append(_cambio)
    h.undo_post.append(_annullato)
    h.redo_post.append(_annullato)
    h.load_post.append(_aperto)
    for f in (_ascolta, _manda):
        threading.Thread(target=f, args=(st,), name="Fucina", daemon=True).start()
    if not bpy.app.background:
        bpy.app.timers.register(batti, first_interval=0.3, persistent=True)


def unregister():
    st.fine.set()
    h = bpy.app.handlers
    for l, f in ((h.depsgraph_update_post, _cambio), (h.undo_post, _annullato), (h.redo_post, _annullato), (h.load_post, _aperto)):
        if f in l:
            l.remove(f)
    if bpy.app.timers.is_registered(batti):
        bpy.app.timers.unregister(batti)
    del bpy.types.Scene.fucina
    for c in reversed(CLASSI):
        bpy.utils.unregister_class(c)


# ---------------------------------------------------------------- installazione e conversione
def installa():
    """Copia questo file tra gli add-on dell'utente e lo attiva."""
    import addon_utils, importlib
    base = bpy.utils.user_resource("SCRIPTS", path="addons", create=True)
    d = os.path.join(base, MODULO)
    os.makedirs(d, exist_ok=True)
    f = os.path.join(d, "__init__.py")
    with open(os.path.abspath(__file__), encoding="utf-8") as x:
        nuovo = x.read()
    vecchio = None
    if os.path.isfile(f):
        with open(f, encoding="utf-8") as x:
            vecchio = x.read()
    if nuovo != vecchio:
        with open(f, "w", encoding="utf-8") as x:
            x.write(nuovo)
    if base not in sys.path:
        sys.path.append(base)
    importlib.invalidate_caches()
    addon_utils.modules_refresh()
    attivo = MODULO in bpy.context.preferences.addons and MODULO in sys.modules
    if attivo and nuovo != vecchio:
        addon_utils.disable(MODULO)
        sys.modules.pop(MODULO, None)
        attivo = False
    if not attivo:
        if addon_utils.enable(MODULO, default_set=True, persistent=True) is None:
            raise Errore("Blender non è riuscito ad attivare il collegamento")
        bpy.ops.wm.save_userpref()
    return d


def _apri(f):
    e = os.path.splitext(f)[1].lower()
    if e == ".blend":
        bpy.ops.wm.open_mainfile(filepath=f, load_ui=False)
        return
    bpy.ops.wm.read_factory_settings(use_empty=True)

    def op(*nomi, **k):
        guasto = None
        for n in nomi:
            m, o = n.split(".")
            x = getattr(getattr(bpy.ops, m), o)
            try:
                x.get_rna_type()
            except Exception:
                continue
            try:
                x(filepath=f, **k)
                return
            except RuntimeError as g:
                # il lettore dopo potrebbe riuscirci: si riparte da una scena pulita
                guasto = guasto or g
                bpy.ops.wm.read_factory_settings(use_empty=True)
        raise guasto or Errore(f"questa versione di Blender non apre i file {e}")
    if e == ".fbx":
        _lettore("io_scene_fbx")
        op("import_scene.fbx", "wm.fbx_import")
    elif e in {".glb", ".gltf"}:
        _lettore("io_scene_gltf2")
        op("import_scene.gltf")
    elif e == ".bvh":
        _lettore("io_anim_bvh")
        op("import_anim.bvh", update_scene_fps=True, update_scene_duration=True)
    else:
        op({".stl": "wm.stl_import", ".ply": "wm.ply_import", ".obj": "wm.obj_import", ".dae": "wm.collada_import", ".abc": "wm.alembic_import", ".x3d": "import_scene.x3d", ".wrl": "import_scene.x3d"}.get(e, "wm.usd_import"))


def converti(f, uscita):
    """Legge un file 3D qualunque e scrive ciò che contiene nel formato di Fucina."""
    _apri(f)
    sc, vl = vista()
    dg = bpy.context.evaluated_depsgraph_get()
    dg.update()
    avv = []
    arm = [o for o in vl.objects if o.type == "ARMATURE" and (o.animation_data and (o.animation_data.action or len(o.animation_data.nla_tracks)))]
    clip = []
    titolo = os.path.splitext(os.path.basename(f))[0]
    for a in arm[:8]:
        sua = a.animation_data.action
        for az in _azioni_per(a)[:24] or [None]:
            if az is not None and az != a.animation_data.action:
                _assegna(a, az)
            try:
                k = leggi_clip(a)
            except Errore as e:
                avv.append(str(e))
                continue
            n = k["name"].split("|")[-1].strip()
            k["name"] = titolo if n.lower() in {"mixamo.com", "layer0", "baselayer", "action", ""} or "mixamo" in n.lower() else n
            clip.append(k)
        if sua:
            _assegna(a, sua)
    legate = {o for o in vl.objects if any(m.type == "ARMATURE" and m.object in arm for m in o.modifiers) or o.parent in arm} if clip else set()
    obs = [o for o in vl.objects if portabile(o) and o.visible_get() and o not in legate and not o.hide_render]
    if len(obs) > 400:
        avv.append(f"{len(obs)} oggetti: ho preso i primi 400")
        obs = obs[:400]
    forno = Forno()
    j = pacco(obs, "effect", True, True, 24, False, avv, forno) if obs else {"objects": [], "images": {}, "fps": 30}
    forno.pulisci()
    j["clips"], j["notes"] = clip, avv
    if not j["objects"] and not clip:
        raise Errore("nel file non c'è niente che Fucina possa usare")
    with open(uscita, "w", encoding="utf-8") as x:
        json.dump(j, x, separators=(",", ":"))


def principale(v):
    """Uso senza finestra. Finito il lavoro si esce di netto: chiudere Blender con calma a volte lo lascia appeso."""
    codice = 0
    try:
        if v[:1] == ["--converti"]:
            bpy.utils.register_class(Opzioni)
            bpy.types.Scene.fucina = bpy.props.PointerProperty(type=Opzioni)
            converti(v[1], v[2])
            print("FUCINA:OK")
        elif v[:1] in (["--installa"], ["--avvia"]):
            installa()
            print("FUCINA:OK")
    except Exception as e:
        if not isinstance(e, Errore):
            traceback.print_exc()
        print("FUCINA:ERRORE", perche(e), file=sys.stderr)
        codice = 3
    sys.stdout.flush()
    sys.stderr.flush()
    if bpy.app.background and v[:1] != ["--avvia"]:
        os._exit(codice)


if __name__ == "__main__" and "--" in sys.argv:
    principale(sys.argv[sys.argv.index("--") + 1:])
