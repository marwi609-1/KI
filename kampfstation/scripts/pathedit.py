"""Kamerapfad-Editor für die durchgehende Einstellung (CP2 Punkt 8).

Lokale Web-Oberfläche, nur an 127.0.0.1 gebunden (keine veröffentlichten Ports).
Zugriff vom eigenen Rechner/Telefon über einen SSH-Tunnel:

    ssh -L 8765:127.0.0.1:8765 nexus
    dann im Browser: http://127.0.0.1:8765

Start auf nexus:
    uv run python scripts/pathedit.py [--shot scene/shot.txt] [--port 8765] [--backend gpu|cpu]

Arbeitsweise:
- bearbeitet wird eine Arbeitskopie (work/pathedit/edit_shot.txt); erst „Speichern“
  überschreibt scene/shot.txt (vorher Sicherung in work/pathedit/backup/)
- Vorschau: ein dauerhaft laufender `ksr viewer` (iGPU, sonst CPU) rendert jedes Bild
- nach jeder Änderung läuft `pathcheck`: Geschwindigkeit, Ruck an Keys, Stocken,
  Schwenk px/Frame (1080p), Rollen, Abstand zur Hülle, automatische Anhebung,
  Schiffsabstand; Problemstellen erscheinen rot in den Kurven und als Liste
"""

import argparse
import csv
import datetime
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import threading
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

ROOT = Path(__file__).resolve().parent.parent
KEY_RE = re.compile(r"^\s*key\s")


# ------------------------------------------------------------------ shot text
def parse_shot(text):
    keys, info = [], {"duration": 165.0, "fps": 24.0, "events": {}}
    for i, line in enumerate(text.split("\n")):
        body = line.split("#")[0].split()
        if not body:
            continue
        if body[0] == "key" and len(body) >= 11:
            keys.append({"id": i, "t": float(body[1]), "v": [float(x) for x in body[2:11]]})
        elif body[0] == "duration":
            info["duration"] = float(body[1])
        elif body[0] == "fps":
            info["fps"] = float(body[1])
        elif body[0] == "event":
            info["events"][body[1]] = float(body[2])
    keys.sort(key=lambda k: k["t"])
    return keys, info


def fmt(x):
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def key_line(k):
    v = [fmt(x) for x in k["v"]]
    return f"key {fmt(k['t']):>5}   {v[0]} {v[1]} {v[2]}   {v[3]} {v[4]} {v[5]}   {v[6]} {v[7]} {v[8]}"


def apply_keys(text, new_keys):
    """Ersetzt Key-Zeilen an Ort und Stelle; neue Keys hinter den zeitlich vorigen,
    gelöschte entfallen. Kommentare und alle anderen Zeilen bleiben erhalten."""
    lines = text.split("\n")
    old_keys, _ = parse_shot(text)
    old_ids = {k["id"] for k in old_keys}
    keep = {k["id"]: k for k in new_keys if k.get("id") in old_ids}
    old_by_id = {k["id"]: k for k in old_keys}
    out_lines = {}
    for i in old_ids:
        if i not in keep:
            out_lines[i] = None
            continue
        o, k = old_by_id[i], keep[i]
        same = abs(o["t"] - k["t"]) < 1e-9 and all(abs(a - b) < 1e-9 for a, b in zip(o["v"], k["v"]))
        out_lines[i] = lines[i] if same else key_line(k)   # unchanged lines keep their layout
    inserts = {}
    new_sorted = sorted(new_keys, key=lambda k: k["t"])
    for idx, k in enumerate(new_sorted):
        if k.get("id") in old_ids:
            continue
        # anchor: the latest earlier key that stays, otherwise before the first key line
        anchor = None
        for prev in reversed(new_sorted[:idx]):
            if prev.get("id") in keep:
                anchor = prev["id"]
                break
        inserts.setdefault(anchor, []).append(key_line(k))
    result = []
    first_key_line = min(old_ids) if old_ids else len(lines)
    for i, line in enumerate(lines):
        if i == first_key_line and None in inserts:
            result.extend(inserts[None])
        if i in out_lines:
            if out_lines[i] is not None:
                result.append(out_lines[i])
            # new keys anchored here follow it, in time order
            result.extend(inserts.get(i, []))
        else:
            result.append(line)
    if not old_ids and None in inserts:
        result.extend(inserts[None])
    return "\n".join(result)


# ------------------------------------------------------------------ png
def png_bytes(w, h, rgb):
    raw = b"".join(b"\x00" + rgb[y * w * 3 : (y + 1) * w * 3] for y in range(h))
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 1)) + chunk(b"IEND", b""))


# ------------------------------------------------------------------ viewer process
class Viewer:
    def __init__(self, ksr, shot, backend):
        self.lock = threading.Lock()
        self.ksr, self.shot, self.backend = ksr, shot, backend
        self.start()

    def start(self):
        cmd = f"nice -n 10 {self.ksr} viewer --backend {self.backend} --threads 8 --shot {self.shot}"
        if self.backend == "gpu":
            cmd = ["sg", "render", "-c", cmd]
        else:
            cmd = ["bash", "-c", cmd]
        self.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=sys.stderr, cwd=ROOT)

    def _line(self):
        line = self.p.stdout.readline()
        if not line:
            raise RuntimeError("ksr viewer beendet")
        return line.decode().strip()

    def cmd(self, s):
        with self.lock:
            self.p.stdin.write((s + "\n").encode())
            self.p.stdin.flush()
            return self._line()

    def frame(self, t, w, h):
        with self.lock:
            self.p.stdin.write(f"frame {t:.4f} {w} {h}\n".encode())
            self.p.stdin.flush()
            head = self._line()
            if not head.startswith("img"):
                raise RuntimeError(head)
            _, ww, hh = head.split()
            ww, hh = int(ww), int(hh)
            data = self.p.stdout.read(ww * hh * 3)
        return png_bytes(ww, hh, data)


# ------------------------------------------------------------------ app state
class App:
    def __init__(self, args):
        self.shot_path = (ROOT / args.shot).resolve()
        self.work = ROOT / "work" / "pathedit"
        (self.work / "backup").mkdir(parents=True, exist_ok=True)
        self.edit = self.work / "edit_shot.txt"
        if not (args.resume and self.edit.exists()):
            shutil.copyfile(self.shot_path, self.edit)
        self.check_csv = self.work / "check.csv"
        self.viewer = Viewer(args.ksr, self.edit, args.backend)
        print("viewer:", self.viewer.cmd(f"load {self.edit}"), flush=True)
        self.run_check()

    def text(self):
        return self.edit.read_text(encoding="utf-8")

    def set_text(self, text):
        tmp = self.edit.with_suffix(".tmp")
        tmp.write_text(text, encoding="utf-8")
        # validate by loading it in the viewer before replacing the working copy
        r = self.viewer.cmd(f"load {tmp}")
        if not r.startswith("ok"):
            self.viewer.cmd(f"load {self.edit}")
            raise ValueError(r)
        os.replace(tmp, self.edit)
        self.viewer.cmd(f"load {self.edit}")
        self.run_check()

    def run_check(self):
        r = self.viewer.cmd(f"check {self.check_csv}")
        if not r.startswith("ok"):
            raise RuntimeError(r)

    def state(self):
        text = self.text()
        keys, info = parse_shot(text)
        return {"text": text, "keys": keys, "info": info, "dirty": text != self.shot_path.read_text(encoding="utf-8"),
                "shot": str(self.shot_path.relative_to(ROOT))}

    def check(self):
        rows = list(csv.DictReader(open(self.check_csv)))
        cols = ["t", "lat", "lon", "alt", "speed", "panpx", "rolldeg", "clear", "lift", "shipgap", "jerk"]
        series = {c: [round(float(r[c]), 5) for r in rows[::2]] for c in cols}
        flags = []
        fp = Path(str(self.check_csv) + ".flags")
        if fp.exists():
            for line in fp.read_text(encoding="utf-8").splitlines():
                a, b, w, kind = line.split("\t", 3)
                flags.append({"t0": float(a), "t1": float(b), "worst": float(w), "kind": kind})
        return {"series": series, "flags": flags}

    def save(self):
        stamp = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
        bak = self.work / "backup" / f"shot_{stamp}.txt"
        shutil.copyfile(self.shot_path, bak)
        shutil.copyfile(self.edit, self.shot_path)
        return str(bak.relative_to(ROOT))

    def revert(self):
        shutil.copyfile(self.shot_path, self.edit)
        self.viewer.cmd(f"load {self.edit}")
        self.run_check()


# ------------------------------------------------------------------ http
class Handler(BaseHTTPRequestHandler):
    app = None

    def log_message(self, fmt_, *a):
        pass

    def send(self, code, body, ctype="application/json"):
        if isinstance(body, (dict, list)):
            body = json.dumps(body).encode()
        elif isinstance(body, str):
            body = body.encode()
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        u = urlparse(self.path)
        q = {k: v[0] for k, v in parse_qs(u.query).items()}
        try:
            if u.path == "/":
                self.send(200, PAGE, "text/html; charset=utf-8")
            elif u.path == "/api/state":
                self.send(200, self.app.state())
            elif u.path == "/api/check":
                self.send(200, self.app.check())
            elif u.path == "/api/frame":
                png = self.app.viewer.frame(float(q.get("t", 0)), int(q.get("w", 640)), int(q.get("h", 360)))
                self.send(200, png, "image/png")
            elif u.path == "/api/interp":
                r = self.app.viewer.cmd(f"interp {float(q.get('t', 0)):.4f}").split()
                self.send(200, {"t": float(r[1]), "v": [float(x) for x in r[2:11]]})
            else:
                self.send(404, {"error": "not found"})
        except Exception as e:  # noqa: BLE001 – report to the page
            self.send(500, {"error": str(e)})

    def do_POST(self):
        u = urlparse(self.path)
        n = int(self.headers.get("Content-Length", 0))
        body = json.loads(self.rfile.read(n) or b"{}")
        try:
            if u.path == "/api/keys":
                self.app.set_text(apply_keys(self.app.text(), body["keys"]))
                self.send(200, self.app.state())
            elif u.path == "/api/text":
                self.app.set_text(body["text"])
                self.send(200, self.app.state())
            elif u.path == "/api/save":
                self.send(200, {"backup": self.app.save(), **self.app.state()})
            elif u.path == "/api/revert":
                self.app.revert()
                self.send(200, self.app.state())
            else:
                self.send(404, {"error": "not found"})
        except Exception as e:  # noqa: BLE001
            self.send(400, {"error": str(e)})


PAGE = r"""<!DOCTYPE html>
<html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Kamerapfad-Editor</title>
<style>
:root{--bg:#14161a;--panel:#1c1f25;--line:#2c313a;--text:#d8dce3;--dim:#8a93a3;--acc:#6aa7ff;--bad:#e2554f;--warn:#e0a640;--ok:#5cb87a}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:13px/1.4 system-ui,sans-serif}
header{display:flex;gap:12px;align-items:center;padding:8px 12px;border-bottom:1px solid var(--line);flex-wrap:wrap}
header h1{font-size:15px;margin:0 8px 0 0}header .st{color:var(--dim)}
button,select,input{background:#252a32;color:var(--text);border:1px solid var(--line);border-radius:4px;padding:4px 8px;font:inherit}
button:hover{border-color:var(--acc)}button.primary{background:#2b4a77;border-color:#3d669f}button.danger{border-color:#7a3431}
main{display:grid;grid-template-columns:minmax(0,1fr) 590px;gap:10px;padding:10px}
@media(max-width:1100px){main{grid-template-columns:1fr}}
.panel{background:var(--panel);border:1px solid var(--line);border-radius:6px;padding:8px}
#view{width:100%;aspect-ratio:16/9;background:#000;display:block;border-radius:4px;object-fit:contain}
.ctl{display:flex;gap:6px;align-items:center;flex-wrap:wrap;margin-top:6px}
#slider{flex:1;min-width:200px}#tnum{width:80px}
svg text{fill:var(--dim);font-size:10px}
table{border-collapse:collapse;width:100%}td,th{padding:1px 2px;text-align:right}th{color:var(--dim);font-weight:500}
td input{width:46px;padding:1px 3px;text-align:right;font-size:12px}td:nth-child(2) input{width:52px}tr.near td{background:#24324a}tr.mod input{border-color:var(--warn)}
.flag{cursor:pointer;padding:2px 4px;border-left:3px solid var(--bad);margin:2px 0}.flag:hover{background:#2a2f38}
.flag.warn{border-color:var(--warn)}
#msg{color:var(--warn)}textarea{width:100%;height:340px;background:#101216;color:var(--text);border:1px solid var(--line);font:12px/1.35 monospace}
.tabs button.on{border-color:var(--acc);color:#fff}.small{color:var(--dim);font-size:12px}
</style></head><body>
<header><h1>Kamerapfad-Editor</h1><span class="st" id="file"></span><span class="st" id="dirty"></span>
<span style="flex:1"></span><span id="msg"></span>
<button onclick="revert()" class="danger">Verwerfen</button><button onclick="save()" class="primary">Speichern in shot.txt</button></header>
<main>
<section>
 <div class="panel">
  <img id="view" alt="Vorschau">
  <div class="ctl">
   <button onclick="step(-24)">−1 s</button><button onclick="step(-1)">−1 F</button>
   <button id="play" onclick="togglePlay()">▶</button>
   <button onclick="step(1)">+1 F</button><button onclick="step(24)">+1 s</button>
   <input id="slider" type="range" min="0" max="165" step="0.041666" value="0" oninput="setT(+this.value,true)">
   <input id="tnum" type="number" step="0.04" onchange="setT(+this.value)"> s
   <select id="res" onchange="render()"><option>320x180</option><option>480x270</option><option selected>640x360</option><option>960x540</option></select>
   <span class="small" id="fps"></span>
  </div>
  <div class="small" id="readout"></div>
 </div>
 <div class="panel" style="margin-top:10px"><svg id="charts" width="100%" height="400"></svg></div>
</section>
<section>
 <div class="panel">
  <div class="tabs ctl" style="margin:0 0 6px"><button id="tb-keys" class="on" onclick="tab('keys')">Keys</button><button id="tb-flags" onclick="tab('flags')">Prüfung</button><button id="tb-map" onclick="tab('map')">Karte</button><button id="tb-text" onclick="tab('text')">Text</button></div>
  <div id="pane-keys">
   <div class="ctl" style="margin:0 0 6px"><button onclick="addKey()">Key hier einfügen</button><button class="primary" onclick="applyKeys()">Übernehmen</button><span class="small">lat/lon in °, alt = Radius−79 km</span></div>
   <div style="max-height:620px;overflow:auto"><table id="keys"></table></div>
  </div>
  <div id="pane-flags" hidden><div id="flags"></div><p class="small">Klick springt zur Stelle. „Pfad schneidet Geometrie“: die Kamera wird dort automatisch radial angehoben – das Bild entspricht dann nicht den Keys.</p></div>
  <div id="pane-map" hidden><svg id="map" width="100%" height="420"></svg><p class="small">Draufsicht lat/lon; Punkte = Keys, Farbe = Geschwindigkeit.</p></div>
  <div id="pane-text" hidden><textarea id="text" spellcheck="false"></textarea><div class="ctl"><button class="primary" onclick="applyText()">Text übernehmen</button><span class="small">Arbeitskopie – Schiffe, Events, Wackeln, alles</span></div></div>
 </div>
</section>
</main>
<script>
const COLS=["t","lat","lon","alt","tlat","tlon","talt","fov","roll","upY"];
let S=null, C=null, T=0, playing=false, busy=false, pending=false, lastUrl=null;
const $=id=>document.getElementById(id);
async function api(path, body){
  const r = await fetch(path, body===undefined?{}:{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(body)});
  const j = await r.json(); if(!r.ok) throw new Error(j.error||r.status); return j;
}
function msg(s){ $("msg").textContent=s||""; }
async function load(){ S=await api("/api/state"); C=await api("/api/check"); fill(); render(); }
function fill(){
  $("file").textContent = "Arbeitskopie von "+S.shot; $("dirty").textContent = S.dirty?"• ungespeicherte Änderungen":"";
  $("slider").max = S.info.duration; $("text").value = S.text;
  let h="<tr><th></th>"+COLS.map(c=>"<th>"+c+"</th>").join("")+"</tr>";
  S.keys.forEach((k,i)=>{ h+=`<tr data-i="${i}"><td><button title="löschen" onclick="delKey(${i})">×</button></td>`+
     [k.t,...k.v].map((x,j)=>`<td><input data-j="${j}" value="${x}" onchange="mod(this)" onfocus="${j==0?`setT(${k.t})`:""}"></td>`).join("")+"</tr>"; });
  $("keys").innerHTML=h; markNear(); flags(); charts(); map();
}
function mod(inp){ inp.closest("tr").classList.add("mod"); }
function readKeys(){
  return [...$("keys").querySelectorAll("tr[data-i]")].map(tr=>{
    const i=+tr.dataset.i, vals=[...tr.querySelectorAll("input")].map(x=>+x.value);
    return {id:S.keys[i]?S.keys[i].id:null, t:vals[0], v:vals.slice(1)}; });
}
async function applyKeys(){ try{ msg("rechne …"); S=await api("/api/keys",{keys:readKeys()}); C=await api("/api/check"); fill(); render(); msg(""); }catch(e){ msg("Fehler: "+e.message); } }
async function applyText(){ try{ S=await api("/api/text",{text:$("text").value}); C=await api("/api/check"); fill(); render(); msg(""); }catch(e){ msg("Fehler: "+e.message); } }
async function addKey(){ const r=await api("/api/interp?t="+T.toFixed(3)); const ks=readKeys(); ks.push({id:null,t:+T.toFixed(3),v:r.v.map(x=>+x.toFixed(4))});
  S.keys = ks.sort((a,b)=>a.t-b.t).map(k=>({...k})); fill(); [...$("keys").querySelectorAll("tr")].forEach(tr=>{ if(tr.dataset.i!==undefined && S.keys[+tr.dataset.i].id===null) tr.classList.add("mod"); }); msg("neuer Key – „Übernehmen“ zum Rechnen"); }
function delKey(i){ const ks=readKeys(); ks.splice(i,1); S.keys=ks; fill(); msg("Key entfernt – „Übernehmen“ zum Rechnen"); }
async function save(){ if(!confirm("Arbeitskopie nach "+S.shot+" schreiben? (Sicherung wird angelegt)")) return; const r=await api("/api/save",{}); S=r; fill(); msg("gespeichert, Sicherung: "+r.backup); }
async function revert(){ if(!confirm("Alle ungespeicherten Änderungen verwerfen?")) return; S=await api("/api/revert",{}); C=await api("/api/check"); fill(); render(); }
function tab(n){ for(const p of ["keys","flags","map","text"]){ $("pane-"+p).hidden=p!==n; $("tb-"+p).classList.toggle("on",p===n);} }
function setT(t,fromSlider){ T=Math.max(0,Math.min(S.info.duration,t)); if(!fromSlider) $("slider").value=T; $("tnum").value=T.toFixed(2); markNear(); cursor(); render(); }
function step(f){ setT(T+f/S.info.fps); }
function markNear(){ if(!S) return; let best=-1,bd=1e9; S.keys.forEach((k,i)=>{const d=Math.abs(k.t-T); if(d<bd){bd=d;best=i;}});
  $("keys").querySelectorAll("tr[data-i]").forEach(tr=>tr.classList.toggle("near",+tr.dataset.i===best)); readout(); }
function idxAt(t){ const s=C.series.t; let lo=0,hi=s.length-1; while(hi-lo>1){const m=(lo+hi)>>1; if(s[m]<t) lo=m; else hi=m;} return lo; }
function readout(){ if(!C) return; const i=idxAt(T), s=C.series;
  $("readout").textContent = `t ${T.toFixed(2)} s · über Oberfläche ${(s.alt[i]*1000).toFixed(0)} m${s.alt[i]<0?" (im Graben)":""} · ${s.speed[i].toFixed(3)} km/s · Schwenk ${s.panpx[i].toFixed(1)} px/F · Hülle ${s.clear[i]>50?"–":(s.clear[i]*1000).toFixed(0)+" m"} · Anhebung ${s.lift[i].toFixed(0)} m · Schiff ${s.shipgap[i]>50?"–":(s.shipgap[i]*1000).toFixed(0)+" m"}`; }
async function render(){
  if(busy){ pending=true; return; } busy=true;
  const [w,h]=$("res").value.split("x"); const t0=performance.now();
  try{ const r=await fetch(`/api/frame?t=${T.toFixed(4)}&w=${w}&h=${h}`); if(r.ok){ const b=await r.blob(); const url=URL.createObjectURL(b); $("view").src=url; if(lastUrl) URL.revokeObjectURL(lastUrl); lastUrl=url; } }
  finally{ busy=false; const dt=(performance.now()-t0)/1000; $("fps").textContent=(1/dt).toFixed(1)+" B/s";
    if(playing){ setT(T+Math.max(dt,1/S.info.fps)); if(T>=S.info.duration) togglePlay(); }
    else if(pending){ pending=false; render(); } }
}
function togglePlay(){ playing=!playing; $("play").textContent=playing?"❚❚":"▶"; if(playing) render(); }
function flags(){ $("flags").innerHTML = C.flags.length? C.flags.map(f=>`<div class="flag ${/Ruck|Delle/.test(f.kind)?"warn":""}" onclick="setT(${f.t0})">${f.t0.toFixed(2)}–${f.t1.toFixed(2)} s · ${f.kind} <span class="small">(${f.worst.toFixed(1)})</span></div>`).join("") : "<p>Keine Auffälligkeiten.</p>";
  $("tb-flags").textContent = "Prüfung ("+C.flags.length+")"; }
// ---- charts: stacked strips over time, flags shaded, keys dashed, cursor
const STRIPS=[["speed","Geschw. km/s",true,null],["panpx","Schwenk px/F (1080p)",false,40],["clear","Hülle m",true,0.02,1000],["lift","Anhebung m",false,1],["shipgap","Schiff m",true,0.005,1000],["alt","Höhe ü. Oberfl. km",true,null]];
function charts(){
  const svg=$("charts"), W=svg.clientWidth||800, H=400, L=110, R=8, sh=H/STRIPS.length; const D=S.info.duration, s=C.series;
  const X=t=>L+(W-L-R)*t/D; let g="";
  C.flags.forEach(f=>{ g+=`<rect x="${X(f.t0)-1}" y="0" width="${Math.max(2,X(f.t1)-X(f.t0)+2)}" height="${H}" fill="${/Ruck|Delle/.test(f.kind)?"#e0a64033":"#e2554f40"}"/>`; });
  S.keys.forEach(k=>{ g+=`<line x1="${X(k.t)}" x2="${X(k.t)}" y1="0" y2="${H}" stroke="#4a5262" stroke-dasharray="3,3"/>`; });
  STRIPS.forEach(([c,label,log,thr,mul],j)=>{
    const y0=j*sh+4, y1=(j+1)*sh-4; let v=s[c].map(x=>x*(mul||1)); if(c==="clear"||c==="shipgap") v=v.map(x=>Math.min(x,5000));
    const tf=x=>log?Math.log10(Math.max(x,log===true?1e-3:x)):x; const vv=v.map(tf); let mn=Math.min(...vv), mx=Math.max(...vv); if(mx-mn<1e-6) mx=mn+1;
    const Y=x=>y1-(y1-y0)*(tf(x)-mn)/(mx-mn);
    let d=""; v.forEach((x,i)=>{ d+=(i?"L":"M")+X(s.t[i]).toFixed(1)+","+Y(x).toFixed(1); });
    g+=`<text x="4" y="${y0+10}">${label}</text><text x="4" y="${y1}">${fmtN(log?10**mn:mn)}…${fmtN(log?10**mx:mx)}</text>`;
    if(thr!==null){ const ty=Y(thr*(mul||1)); if(ty>=y0&&ty<=y1) g+=`<line x1="${L}" x2="${W-R}" y1="${ty}" y2="${ty}" stroke="#e2554f" stroke-width="0.6"/>`; }
    g+=`<path d="${d}" fill="none" stroke="#6aa7ff" stroke-width="1"/><line x1="${L}" x2="${W-R}" y1="${y1+3}" y2="${y1+3}" stroke="#2c313a"/>`;
  });
  g+=`<line id="cur" x1="${X(T)}" x2="${X(T)}" y1="0" y2="${H}" stroke="#fff" stroke-width="1"/>`;
  for(let t=0;t<=D;t+=15) g+=`<text x="${X(t)+2}" y="${H-2}">${t}</text>`;
  svg.innerHTML=g; svg.onclick=e=>{ const r=svg.getBoundingClientRect(); setT((e.clientX-r.left-L)/(W-L-R)*D); };
}
function cursor(){ const c=$("cur"); if(!c) return; const svg=$("charts"), W=svg.clientWidth||800, X=110+(W-118)*T/S.info.duration; c.setAttribute("x1",X); c.setAttribute("x2",X); mapDot(); }
function fmtN(x){ return Math.abs(x)>=100?x.toFixed(0):Math.abs(x)>=1?x.toFixed(1):x.toPrecision(2); }
function map(){
  const svg=$("map"), W=svg.clientWidth||400, H=420, s=C.series, p=14;
  const lo=Math.min(...s.lon), hi=Math.max(...s.lon), la=Math.min(...s.lat), lb=Math.max(...s.lat);
  const sc=Math.min((W-2*p)/(hi-lo||1),(H-2*p)/(lb-la||1)); const X=v=>p+(v-lo)*sc, Y=v=>H-p-(v-la)*sc;
  const vmax=Math.max(...s.speed.map(x=>Math.log10(x+1e-3))), vmin=Math.min(...s.speed.map(x=>Math.log10(x+1e-3)));
  let g=""; for(let i=1;i<s.t.length;i++){ const f=(Math.log10(s.speed[i]+1e-3)-vmin)/(vmax-vmin||1); g+=`<line x1="${X(s.lon[i-1])}" y1="${Y(s.lat[i-1])}" x2="${X(s.lon[i])}" y2="${Y(s.lat[i])}" stroke="hsl(${220-200*f},70%,60%)" stroke-width="2"/>`; }
  S.keys.forEach(k=>{ g+=`<circle cx="${X(k.v[1])}" cy="${Y(k.v[0])}" r="4" fill="none" stroke="#fff"><title>${k.t} s</title></circle>`; });
  g+=`<circle id="mdot" r="5" fill="#fff"/><text x="4" y="12">lon ${lo.toFixed(1)}…${hi.toFixed(1)}°, lat ${la.toFixed(1)}…${lb.toFixed(1)}°</text>`;
  svg.innerHTML=g; svg._X=X; svg._Y=Y; mapDot();
}
function mapDot(){ const svg=$("map"), d=$("mdot"); if(!d||!svg._X) return; const i=idxAt(T); d.setAttribute("cx",svg._X(C.series.lon[i])); d.setAttribute("cy",svg._Y(C.series.lat[i])); }
document.addEventListener("keydown",e=>{ if(e.target.tagName==="INPUT"||e.target.tagName==="TEXTAREA") return;
  if(e.key===" "){ togglePlay(); e.preventDefault(); } else if(e.key==="ArrowLeft") step(e.shiftKey?-24:-1); else if(e.key==="ArrowRight") step(e.shiftKey?24:1); });
window.addEventListener("resize",()=>{ if(C){ charts(); map(); } });
load().then(()=>setT(0));
</script></body></html>
"""


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--shot", default="scene/shot.txt")
    ap.add_argument("--port", type=int, default=8765)
    ap.add_argument("--ksr", default="./build/ksr")
    ap.add_argument("--backend", default="gpu", choices=["gpu", "cpu"])
    ap.add_argument("--resume", action="store_true", help="vorhandene Arbeitskopie weiterverwenden")
    args = ap.parse_args()
    Handler.app = App(args)
    srv = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    print(f"Kamerapfad-Editor: http://127.0.0.1:{args.port}  (nur lokal; Tunnel: ssh -L {args.port}:127.0.0.1:{args.port} nexus)", flush=True)
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        try:
            Handler.app.viewer.cmd("quit")
        except Exception:  # noqa: BLE001
            pass


if __name__ == "__main__":
    main()
