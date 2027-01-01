"""Run one Studio > 3D Models mesh job: your own text-to-3D (or picture-to-3D) model makes a mesh, this file turns it
into the gallery's files. Standard library only, so it runs on any model's Python (3.8 or newer).

No AI model comes with Northstar. You set up a mesh model yourself (for example Hunyuan3D or TRELLIS, in its own
folder and Python environment) and list it in <Northstar>\\config\\mesh-models.json with a small adapter script that
follows the contract below. tools\\mesh_adapter_example.py is a template (and a test that makes a cube, no AI).

Started by the gateway (gw\\cad.ps1) with the mesh model's own Python:

    python -I -u mesh_run.py --status <status.json> --job <job folder> [--limit 1800] [--size 100] [--up y]

Input travels in environment variables, never on the command line:
    NORTHSTAR_MESH_ADAPTER  the adapter script (run with this same Python, in NORTHSTAR_MESH_CWD)
    NORTHSTAR_MESH_CWD      the model's folder (default: the adapter's folder)
    NORTHSTAR_MESH_PROMPT   what to make (may be empty when a picture is given)
    NORTHSTAR_MESH_IMAGE    path of a picture to make it from (optional)
    NORTHSTAR_MESH_SEED     a whole number (optional)

The adapter contract (what your adapter script must do):
    - read NORTHSTAR_MESH_PROMPT, NORTHSTAR_MESH_IMAGE and NORTHSTAR_MESH_SEED;
    - write ONE mesh file into the folder NORTHSTAR_MESH_OUT: .glb, .obj, .stl or .ply;
    - optionally print progress lines to stdout: "progress 0.4 Making the shape" (0 to 1, then a short message);
    - exit 0 when done; on failure print a plain reason as its last line and exit non-zero.

Progress goes to the status file the gateway polls (the same shape as cad_run.py's):
    {"status": "running|done|failed|cancelled", "stage": "run|convert|done", "message": "...", "progress": 0.4,
     "error": "...", "result": {"dir": ".../out", "files": {...}, "bbox": [x, y, z], "triangles": n, "source": "glb"}}
Cancel: create <status file>.cancel; the model is ended within a second.

The mesh is scaled so its longest side is --size millimetres (text-to-3D models make shapes with no real size),
turned so Z is up (--up y: the file is Y-up, as glTF always is and most models write), centered on X and Y and set
on Z = 0, ready for a slicer. Files: the model's own file as it came (colors and textures kept), STL and 3MF in mm,
the page's preview (model.mesh.json) and a shaded thumbnail (model.svg).
"""

from __future__ import annotations

import argparse
import json
import math
import os
import re
import shutil
import struct
import subprocess
import sys
import threading
import time
import zipfile
from pathlib import Path

MESH_EXT = (".glb", ".obj", ".stl", ".ply")
PREVIEW_MAX = 300_000   # triangles in the page's preview; more are merged (the downloads keep every triangle)
THUMB_MAX = 6_000       # triangles drawn in the thumbnail
KEEP_ENV = {"SYSTEMROOT", "SYSTEMDRIVE", "WINDIR", "PATH", "TEMP", "TMP", "HOME", "USERPROFILE", "LOCALAPPDATA",
            "APPDATA", "PROGRAMDATA", "NUMBER_OF_PROCESSORS", "PROCESSOR_ARCHITECTURE", "OS", "LANG",
            "CUDA_PATH", "CUDA_HOME", "CUDA_VISIBLE_DEVICES", "HF_HOME", "HF_HUB_CACHE", "HF_HUB_OFFLINE",
            "TRANSFORMERS_CACHE", "TORCH_HOME", "PYTORCH_CUDA_ALLOC_CONF", "XDG_CACHE_HOME"}


class MeshError(Exception):
    """A plain-words problem with the mesh file."""


# ---------------------------------------------------------------- reading mesh files
# Each reader returns (vertices [(x, y, z)], triangles [(i, j, k)]).

def read_stl(data: bytes):
    if len(data) >= 84:
        n = struct.unpack_from("<I", data, 80)[0]
        if 84 + n * 50 == len(data):
            verts, tris = [], []
            for t in range(n):
                vals = struct.unpack_from("<9f", data, 84 + t * 50 + 12)
                b = len(verts)
                verts += [vals[0:3], vals[3:6], vals[6:9]]
                tris.append((b, b + 1, b + 2))
            return verts, tris
    txt = data.decode("utf-8", "replace")
    pts = [tuple(float(v) for v in m) for m in re.findall(r"vertex\s+(\S+)\s+(\S+)\s+(\S+)", txt)]
    if not pts or len(pts) % 3:
        raise MeshError("the STL file has no triangles")
    return pts, [(i, i + 1, i + 2) for i in range(0, len(pts), 3)]


def read_obj(data: bytes):
    verts, tris = [], []
    for line in data.decode("utf-8", "replace").splitlines():
        p = line.split()
        if not p:
            continue
        if p[0] == "v" and len(p) >= 4:
            verts.append((float(p[1]), float(p[2]), float(p[3])))
        elif p[0] == "f" and len(p) >= 4:
            idx = []
            for w in p[1:]:
                i = int(w.split("/")[0])
                idx.append(i - 1 if i > 0 else len(verts) + i)
            for k in range(1, len(idx) - 1):
                tris.append((idx[0], idx[k], idx[k + 1]))
    return verts, tris


def read_ply(data: bytes):
    end = data.find(b"end_header")
    if not data.startswith(b"ply") or end < 0:
        raise MeshError("the PLY file has no header")
    head = data[:end].decode("ascii", "replace").splitlines()
    body = data[data.index(b"\n", end) + 1:]
    fmt = next((l.split()[1] for l in head if l.startswith("format")), "ascii")
    elems, cur = [], None
    for l in head:
        p = l.split()
        if p and p[0] == "element":
            cur = {"name": p[1], "n": int(p[2]), "props": []}
            elems.append(cur)
        elif p and p[0] == "property" and cur is not None:
            cur["props"].append(p[1:])
    size = {"char": "b", "uchar": "B", "int8": "b", "uint8": "B", "short": "h", "ushort": "H", "int16": "h",
            "uint16": "H", "int": "i", "uint": "I", "int32": "i", "uint32": "I", "float": "f", "float32": "f",
            "double": "d", "float64": "d"}
    verts, tris = [], []
    if fmt == "ascii":
        rows = iter(body.decode("ascii", "replace").split("\n"))
        for e in elems:
            for _ in range(e["n"]):
                vals = next(rows).split()
                if e["name"] == "vertex":
                    names = [p[-1] for p in e["props"]]
                    verts.append(tuple(float(vals[names.index(a)]) for a in "xyz"))
                elif e["name"] == "face":
                    idx = [int(v) for v in vals[1:1 + int(vals[0])]]
                    tris += [(idx[0], idx[k], idx[k + 1]) for k in range(1, len(idx) - 1)]
        return verts, tris
    end_ch = "<" if "little" in fmt else ">"
    off = 0
    for e in elems:
        for _ in range(e["n"]):
            row = {}
            for p in e["props"]:
                if p[0] == "list":
                    cnt = struct.unpack_from(end_ch + size[p[1]], body, off)[0]
                    off += struct.calcsize(size[p[1]])
                    vals = struct.unpack_from(end_ch + size[p[2]] * cnt, body, off)
                    off += struct.calcsize(size[p[2]]) * cnt
                    row[p[-1]] = vals
                else:
                    row[p[-1]] = struct.unpack_from(end_ch + size[p[0]], body, off)[0]
                    off += struct.calcsize(size[p[0]])
            if e["name"] == "vertex":
                verts.append((row["x"], row["y"], row["z"]))
            elif e["name"] == "face":
                idx = row.get("vertex_indices") or row.get("vertex_index") or ()
                tris += [(idx[0], idx[k], idx[k + 1]) for k in range(1, len(idx) - 1)]
    return verts, tris


def _mat_mul(a, b):
    return [sum(a[k * 4 + r] * b[c * 4 + k] for k in range(4)) for c in range(4) for r in range(4)]


def _node_matrix(n):
    if "matrix" in n:
        return list(n["matrix"])
    t = n.get("translation", [0, 0, 0])
    x, y, z, w = n.get("rotation", [0, 0, 0, 1])
    s = n.get("scale", [1, 1, 1])
    r = [1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w),
         2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w),
         2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y)]
    return [r[0] * s[0], r[1] * s[0], r[2] * s[0], 0, r[3] * s[1], r[4] * s[1], r[5] * s[1], 0,
            r[6] * s[2], r[7] * s[2], r[8] * s[2], 0, t[0], t[1], t[2], 1]


def read_glb(data: bytes):
    if len(data) < 20 or data[:4] != b"glTF":
        raise MeshError("the GLB file is not a binary glTF file")
    jlen, jtype = struct.unpack_from("<II", data, 12)
    if jtype != 0x4E4F534A:
        raise MeshError("the GLB file has no JSON part")
    gl = json.loads(data[20:20 + jlen].decode("utf-8"))
    off = 20 + jlen
    binchunk = b""
    if off + 8 <= len(data):
        blen = struct.unpack_from("<I", data, off)[0]
        binchunk = data[off + 8:off + 8 + blen]
    if any(e in (gl.get("extensionsUsed") or []) for e in ("KHR_draco_mesh_compression", "EXT_meshopt_compression")):
        raise MeshError("the GLB file is compressed (Draco or meshopt). Have the adapter save it uncompressed, "
                        "or as OBJ, STL or PLY")
    comp = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 4)}
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}

    def accessor(i):
        a = gl["accessors"][i]
        bv = gl["bufferViews"][a["bufferView"]]
        code, sz = comp[a["componentType"]]
        w = width[a["type"]]
        stride = bv.get("byteStride") or sz * w
        base = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        return [struct.unpack_from("<" + code * w, binchunk, base + k * stride) for k in range(a["count"])]

    verts, tris = [], []

    def walk(ni, parent):
        n = gl["nodes"][ni]
        m = _mat_mul(parent, _node_matrix(n))
        if "mesh" in n:
            for prim in gl["meshes"][n["mesh"]]["primitives"]:
                if prim.get("mode", 4) != 4 or "POSITION" not in prim.get("attributes", {}):
                    continue
                pos = accessor(prim["attributes"]["POSITION"])
                b = len(verts)
                for x, y, z in pos:
                    verts.append((m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13],
                                  m[2] * x + m[6] * y + m[10] * z + m[14]))
                idx = [v[0] for v in accessor(prim["indices"])] if "indices" in prim else list(range(len(pos)))
                tris.extend((b + idx[k], b + idx[k + 1], b + idx[k + 2]) for k in range(0, len(idx) - 2, 3))
        for c in n.get("children", []):
            walk(c, m)

    ident = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
    scenes = gl.get("scenes") or [{"nodes": list(range(len(gl.get("nodes", []))))}]
    for ni in scenes[gl.get("scene", 0)].get("nodes", []):
        walk(ni, ident)
    return verts, tris


READERS = {".stl": read_stl, ".obj": read_obj, ".ply": read_ply, ".glb": read_glb}


def read_mesh(path: Path):
    verts, tris = READERS[path.suffix.lower()](path.read_bytes())
    n = len(verts)
    tris = [t for t in tris if all(0 <= i < n for i in t) and t[0] != t[1] and t[1] != t[2] and t[0] != t[2]]
    if not verts or not tris:
        raise MeshError(f"the {path.suffix[1:].upper()} file the model made has no triangles")
    return verts, tris


# ---------------------------------------------------------------- placing it
def place(verts, size_mm: float, up: str):
    """Z up, longest side size_mm, centered on X and Y, sitting on Z = 0. Returns new vertices and the size."""
    if up == "y":
        verts = [(x, -z, y) for x, y, z in verts]   # Y-up to Z-up: what faced +Y now faces +Z
    lo = [min(v[a] for v in verts) for a in range(3)]
    hi = [max(v[a] for v in verts) for a in range(3)]
    span = max(hi[a] - lo[a] for a in range(3))
    if span <= 0 or not math.isfinite(span):
        raise MeshError("the mesh has no size (all its points are in one place)")
    s = size_mm / span if size_mm > 0 else 1.0
    cx, cy = (lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2
    out = [((x - cx) * s, (y - cy) * s, (z - lo[2]) * s) for x, y, z in verts]
    return out, [round((hi[a] - lo[a]) * s, 3) for a in range(3)]


def cluster(verts, tris, limit: int):
    """Merge nearby points on a grid until there are at most `limit` triangles (a coarser copy for previews)."""
    if len(tris) <= limit:
        return verts, tris
    lo = [min(v[a] for v in verts) for a in range(3)]
    span = max(max(v[a] for v in verts) - lo[a] for a in range(3)) or 1.0
    cells = int(math.sqrt(limit / 2)) + 8
    while True:
        q = span / cells
        keymap, nv, acc = {}, [], []
        remap = []
        for x, y, z in verts:
            k = (int((x - lo[0]) / q), int((y - lo[1]) / q), int((z - lo[2]) / q))
            i = keymap.get(k)
            if i is None:
                i = keymap[k] = len(acc)
                acc.append([0.0, 0.0, 0.0, 0])
            a = acc[i]
            a[0] += x; a[1] += y; a[2] += z; a[3] += 1
            remap.append(i)
        seen, nt = set(), []
        for t in tris:
            a, b, c = remap[t[0]], remap[t[1]], remap[t[2]]
            if a == b or b == c or a == c:
                continue
            key = tuple(sorted((a, b, c)))
            if key in seen:
                continue
            seen.add(key)
            nt.append((a, b, c))
        if len(nt) <= limit or cells <= 8:
            nv = [(a[0] / a[3], a[1] / a[3], a[2] / a[3]) for a in acc]
            return nv, nt
        cells = int(cells * 0.8)


# ---------------------------------------------------------------- writing
def normal(a, b, c):
    ux, uy, uz = b[0] - a[0], b[1] - a[1], b[2] - a[2]
    vx, vy, vz = c[0] - a[0], c[1] - a[1], c[2] - a[2]
    n = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)
    l = math.sqrt(n[0] ** 2 + n[1] ** 2 + n[2] ** 2) or 1.0
    return (n[0] / l, n[1] / l, n[2] / l)


def write_stl(path: Path, verts, tris):
    with path.open("wb") as f:
        f.write(b"Northstar mesh".ljust(80, b" "))
        f.write(struct.pack("<I", len(tris)))
        for t in tris:
            a, b, c = verts[t[0]], verts[t[1]], verts[t[2]]
            f.write(struct.pack("<12fH", *normal(a, b, c), *a, *b, *c, 0))


def write_3mf(path: Path, verts, tris):
    v = "".join(f'<vertex x="{x:.4f}" y="{y:.4f}" z="{z:.4f}"/>' for x, y, z in verts)
    t = "".join(f'<triangle v1="{a}" v2="{b}" v3="{c}"/>' for a, b, c in tris)
    model = ('<?xml version="1.0" encoding="UTF-8"?>\n<model unit="millimeter" xml:lang="en-US" '
             'xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" type="model">'
             f'<mesh><vertices>{v}</vertices><triangles>{t}</triangles></mesh></object></resources>'
             '<build><item objectid="1"/></build></model>')
    types = ('<?xml version="1.0" encoding="UTF-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/'
             'content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.'
             'relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-'
             '3dmodel+xml"/></Types>')
    rels = ('<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/'
            '2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/'
            '3dmanufacturing/2013/01/3dmodel"/></Relationships>')
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", types)
        z.writestr("_rels/.rels", rels)
        z.writestr("3D/3dmodel.model", model)


def mesh_json(verts, tris) -> dict:
    pos = [round(c, 3) for v in verts for c in v]
    pts = [pos[i::3] for i in range(3)]
    return {"v": 1, "pos": pos, "idx": [i for t in tris for i in t], "edges": [],
            "min": [min(a) for a in pts], "max": [max(a) for a in pts]}


def write_svg(path: Path, verts, tris):
    """A shaded view from the front-right and above, drawn back to front, on a transparent background."""
    yaw, pitch = math.radians(-35), math.radians(28)
    cy, sy, cp, sp = math.cos(yaw), math.sin(yaw), math.cos(pitch), math.sin(pitch)

    def view(p):   # x right, y up on screen, d toward the eye
        x1 = p[0] * cy - p[1] * sy
        y1 = p[0] * sy + p[1] * cy
        return (x1, p[2] * cp + y1 * sp, -y1 * cp + p[2] * sp)

    pv = [view(p) for p in verts]
    light = (0.35, 0.55, 0.76)
    faces = []
    for t in tris:
        a, b, c = pv[t[0]], pv[t[1]], pv[t[2]]
        n = normal(a, b, c)
        if n[2] <= 0:   # facing away: hidden on a closed mesh; flip for open shells
            n = (-n[0], -n[1], -n[2])
        lum = 0.32 + 0.6 * max(0.0, n[0] * light[0] + n[1] * light[1] + n[2] * light[2])
        faces.append(((a[2] + b[2] + c[2]) / 3, (a, b, c), lum))
    faces.sort(key=lambda f: f[0])
    xs = [p[0] for p in pv]
    ys = [p[1] for p in pv]
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    pad = max(x1 - x0, y1 - y0) * 0.06 + 0.01
    parts = []
    for _, (a, b, c), lum in faces:
        g = int(70 + 150 * lum)
        col = f"rgb({g - 6},{g},{min(255, g + 14)})"
        parts.append(f'<path d="M{a[0]:.2f} {-a[1]:.2f}L{b[0]:.2f} {-b[1]:.2f}L{c[0]:.2f} {-c[1]:.2f}Z" '
                     f'fill="{col}" stroke="{col}" stroke-width="{(x1 - x0) * 0.002:.3f}"/>')
    box = f"{x0 - pad:.2f} {-y1 - pad:.2f} {x1 - x0 + 2 * pad:.2f} {y1 - y0 + 2 * pad:.2f}"
    path.write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" stroke-linejoin="round">'
                    + "".join(parts) + "</svg>", encoding="utf-8")


def convert(src: Path, out: Path, size_mm: float, up: str) -> dict:
    """Read the model's mesh file and write the gallery's files into out. Returns the result for the status file."""
    verts, tris = read_mesh(src)
    verts, bbox = place(verts, size_mm, up)
    ext = src.suffix.lower()[1:]
    files = {}
    keep = out / ("model." + ext)
    if src.resolve() != keep.resolve():
        keep.write_bytes(src.read_bytes())
    files[ext] = keep.name
    if ext != "stl":
        write_stl(out / "model.stl", verts, tris)
        files["stl"] = "model.stl"
    else:   # the model's own STL is in its own size and axes: write the placed one in its place
        write_stl(keep, verts, tris)
    write_3mf(out / "model.3mf", verts, tris)
    files["3mf"] = "model.3mf"
    pv, pt = cluster(verts, tris, PREVIEW_MAX)
    (out / "model.mesh.json").write_text(json.dumps(mesh_json(pv, pt), separators=(",", ":")), encoding="utf-8")
    files["mesh"] = "model.mesh.json"
    tv, tt = cluster(pv, pt, THUMB_MAX)
    write_svg(out / "model.svg", tv, tt)
    return {"dir": str(out), "files": files, "bbox": bbox, "triangles": len(tris), "points": len(verts),
            "preview_triangles": len(pt), "source": ext}


# ---------------------------------------------------------------- running the adapter
class Job:
    def __init__(self, status: Path):
        self.status_path = status
        self.cancel_path = Path(str(status) + ".cancel")
        self.state = {"status": "running", "stage": "run", "message": "Starting the mesh model", "progress": 0.02}
        self.write()

    def write(self):
        tmp = self.status_path.with_suffix(".tmp")
        tmp.write_text(json.dumps(self.state), encoding="utf-8")
        # Windows refuses the swap while the gateway has the file open for a read: retry for up to 2 s.
        for attempt in range(40):
            try:
                os.replace(tmp, self.status_path)
                return
            except PermissionError:
                if attempt == 39:
                    raise
                time.sleep(0.05)

    def set(self, **kw):
        self.state.update(kw)
        self.write()

    def cancelled(self) -> bool:
        return self.cancel_path.exists()


def run_adapter(job: Job, adapter: Path, cwd: Path, out: Path, limit: float, log_tail: list) -> None:
    env = {k: v for k, v in os.environ.items() if k.upper() in KEEP_ENV}
    for k in ("NORTHSTAR_MESH_PROMPT", "NORTHSTAR_MESH_IMAGE", "NORTHSTAR_MESH_SEED"):
        env[k] = os.environ.get(k, "")
    env["NORTHSTAR_MESH_OUT"] = str(out)
    env["PYTHONIOENCODING"] = "utf-8"
    env["PYTHONUNBUFFERED"] = "1"
    flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    proc = subprocess.Popen([sys.executable, "-u", str(adapter)], cwd=str(cwd), env=env, stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, creationflags=flags)

    def reader():
        for raw in proc.stdout:
            line = raw.decode("utf-8", "replace").rstrip()
            if not line:
                continue
            print(line, flush=True)   # into the gateway's log
            m = re.match(r"^progress\s+([0-9.]+)\s*(.*)$", line)
            if m:
                try:
                    p = max(0.0, min(1.0, float(m.group(1))))
                    job.set(progress=0.03 + 0.85 * p, message=(m.group(2).strip() or job.state["message"])[:120])
                except ValueError:
                    pass
            else:
                log_tail.append(line)
                del log_tail[:-6]

    th = threading.Thread(target=reader, daemon=True)
    th.start()
    t0 = time.monotonic()
    while proc.poll() is None:
        if job.cancelled():
            kill(proc)
            raise KeyboardInterrupt
        if time.monotonic() - t0 > limit:
            kill(proc)
            raise TimeoutError
        time.sleep(0.25)
    th.join(2)
    if proc.returncode != 0:
        raise RuntimeError(log_tail[-1] if log_tail else f"the mesh model stopped (exit code {proc.returncode})")


def kill(proc):
    if os.name == "nt":   # the model may have started its own processes
        subprocess.run(["taskkill", "/PID", str(proc.pid), "/T", "/F"], capture_output=True)
    else:
        proc.kill()
    try:
        proc.wait(5)
    except subprocess.TimeoutExpired:
        pass


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--status", required=True)
    ap.add_argument("--job", required=True)
    ap.add_argument("--limit", type=float, default=1800)
    ap.add_argument("--size", type=float, default=100)
    ap.add_argument("--up", choices=("y", "z"), default="y")
    ap.add_argument("--convert", help="only convert this mesh file into --job (a test, no adapter)")
    a = ap.parse_args(argv)
    job = Job(Path(a.status))
    jobdir = Path(a.job)
    out = jobdir / "out"
    out.mkdir(parents=True, exist_ok=True)
    tail: list = []
    try:
        if a.convert:
            src = Path(a.convert)
        else:
            adapter = Path(os.environ.get("NORTHSTAR_MESH_ADAPTER", ""))
            if not adapter.is_file():
                raise RuntimeError("the mesh model's adapter script was not found (see config\\mesh-models.json)")
            cwd = Path(os.environ.get("NORTHSTAR_MESH_CWD") or adapter.parent)
            raw = jobdir / "raw"
            shutil.rmtree(raw, ignore_errors=True)   # only what this run saves counts
            raw.mkdir()
            run_adapter(job, adapter, cwd, raw, a.limit, tail)
            made = sorted((p for p in raw.rglob("*") if p.is_file() and p.suffix.lower() in MESH_EXT),
                          key=lambda p: (MESH_EXT.index(p.suffix.lower()), -p.stat().st_size))
            if not made:
                raise RuntimeError("the mesh model finished but saved no .glb, .obj, .stl or .ply file")
            src = made[0]
        if job.cancelled():
            raise KeyboardInterrupt
        job.set(stage="convert", message="Making the downloads and preview", progress=0.9)
        result = convert(src, out, a.size, a.up)
        job.set(status="done", stage="done", message="3D model ready", progress=1.0, result=result)
        return 0
    except KeyboardInterrupt:
        job.set(status="cancelled", error="Cancelled.", message="Cancelled")
    except TimeoutError:
        job.set(status="failed", error=f"The mesh model took longer than {int(a.limit // 60)} min, so it was stopped. "
                                       "Raise the time limit in 3D Models > Settings if it needs longer.")
    except MeshError as e:
        job.set(status="failed", error=f"The mesh could not be read: {e}.")
    except Exception as e:   # noqa: BLE001 - any failure is reported to the page in plain words
        msg = str(e) or type(e).__name__
        job.set(status="failed", error=f"The mesh model failed: {msg[:400]}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
