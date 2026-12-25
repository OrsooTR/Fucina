"""Un GitHub finto su questo computer: stessi indirizzi e stessi rimandi delle release vere, più i guasti a comando."""
import json
import re
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

REPO = "/OrsooTR/Fucina/releases"


class GitHub:
    def __init__(self, porta=0):
        self.versioni = {}  # "0.1.0" -> cartella con i file della release
        self.ultima = None
        self.richieste = []
        self.guasti = {}
        capo = self

        class Mano(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *a):
                pass

            def vuoto(self, codice, **testa):
                self.send_response(codice)
                for k, v in testa.items():
                    self.send_header(k.replace("_", "-"), v)
                self.send_header("Content-Length", "0")
                self.end_headers()

            def do_GET(self):
                capo.richieste.append((self.path, self.headers.get("Range")))
                g = capo.guasti
                if g.get("muto"):
                    time.sleep(g["muto"])
                if g.get("codice"):
                    return self.vuoto(g["codice"])
                m = re.fullmatch(re.escape(REPO) + r"/latest/download/([\w.-]+)", self.path)
                if m:
                    if not capo.ultima:
                        return self.vuoto(404)
                    return self.vuoto(302, Location=f"{REPO}/download/v{capo.ultima}/{m[1]}")
                m = re.fullmatch(re.escape(REPO) + r"/download/v([\d.]+)/([\w.-]+)", self.path)
                if m:
                    if m[1] not in capo.versioni or not (capo.versioni[m[1]] / m[2]).exists():
                        return self.vuoto(404)
                    return self.vuoto(302, Location=f"/oggetti/{m[1]}/{m[2]}")
                m = re.fullmatch(r"/oggetti/([\d.]+)/([\w.-]+)", self.path)
                if not m:
                    return self.vuoto(404)
                self.manda((capo.versioni[m[1]] / m[2]).read_bytes(), m[2])

            def manda(self, b, nome):
                g = capo.guasti
                manifesto = nome == "fucina.json"
                da = re.fullmatch(r"bytes=(\d+)-", self.headers.get("Range") or "")
                da = int(da[1]) if da and not g.get("niente_ripresa") else 0
                if da >= len(b):
                    return self.vuoto(416, Content_Range=f"bytes */{len(b)}")
                if g.get("rovina") and not manifesto:
                    b = b[:-1] + bytes([b[-1] ^ 1])
                    g["rovina"] -= 1
                self.send_response(206 if da else 200)
                if da:
                    self.send_header("Content-Range", f"bytes {da}-{len(b) - 1}/{len(b)}")
                self.send_header("Content-Length", str(len(b) - da))
                self.end_headers()
                corpo = b[da:]
                if g.get("taglia") and not manifesto:
                    corpo = corpo[: g["taglia"]]
                passo = 1 << 14
                for i in range(0, len(corpo), passo):
                    self.wfile.write(corpo[i : i + passo])
                    if g.get("lento") and not manifesto:
                        time.sleep(g["lento"])
                    if g.get("si_blocca") and not manifesto and i >= g["si_blocca"]:
                        time.sleep(600)
                if g.get("taglia") and not manifesto:
                    self.wfile.flush()
                    self.close_connection = True
                    self.connection.close()

            def do_POST(self):
                """Comandi per le prove: {"ultima": "0.2.0", "guasti": {...}}"""
                c = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                if "ultima" in c:
                    capo.ultima = c["ultima"]
                if "guasti" in c:
                    capo.guasti = c["guasti"]
                self.vuoto(204)

        class Server(ThreadingHTTPServer):
            daemon_threads = True

            def handle_error(self, *a):
                pass

        self.server = Server(("127.0.0.1", porta), Mano)
        self.indirizzo = f"http://127.0.0.1:{self.server.server_port}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def pubblica(self, versione, cartella):
        self.versioni[versione] = Path(cartella)
        self.ultima = versione
