"""Checks for Studio > 3D Models mesh jobs (tools\\mesh_run.py with tools\\mesh_adapter_example.py). Standard library
only: run with any Python 3.8+.   python tests\\mesh_test.py

Covers: the test adapter's box comes out Z-up, scaled to the size asked, centered and on Z = 0, with GLB (as made),
STL, 3MF, preview and thumbnail; OBJ, binary/ASCII STL and binary/ASCII PLY read back the same; a compressed GLB is
refused in plain words; an adapter that fails, saves nothing, runs too long or is cancelled ends with a plain error;
the adapter gets only the expected environment; big meshes get a smaller preview but full downloads.
"""

import json
import os
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / "desktop" / "tools"
sys.path.insert(0, str(TOOLS))
import mesh_run  # noqa: E402

fails = 0


def check(ok, msg):
    global fails
    print(("ok   " if ok else "FAIL ") + msg)
    if not ok:
        fails += 1


def run(tmp: Path, prompt="a box", size=100, limit=60, adapter=None, extra_env=None, cancel_after=None, convert=None):
    status = tmp / "status.json"
    for p in (status, Path(str(status) + ".cancel")):
        if p.exists():
            p.unlink()
    env = {k: v for k, v in os.environ.items()}
    env.update({"NORTHSTAR_MESH_ADAPTER": str(adapter or TOOLS / "mesh_adapter_example.py"), "NORTHSTAR_MESH_PROMPT": prompt,
                "NORTHSTAR_MESH_IMAGE": "", "NORTHSTAR_MESH_SEED": "7"})
    env.update(extra_env or {})
    cmd = [sys.executable, "-I", "-u", str(TOOLS / "mesh_run.py"), "--status", str(status), "--job", str(tmp / "job"),
           "--limit", str(limit), "--size", str(size)]
    if convert:
        cmd += ["--convert", str(convert)]
    p = subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if cancel_after:
        def later():
            time.sleep(cancel_after)
            Path(str(status) + ".cancel").write_text("cancel")
        threading.Thread(target=later, daemon=True).start()
    t0 = time.time()
    log = p.communicate(timeout=120)[0].decode("utf-8", "replace")
    return json.loads(status.read_text(encoding="utf-8")), log, time.time() - t0


with tempfile.TemporaryDirectory() as d:
    tmp = Path(d)

    # the test adapter, end to end
    s, log, _ = run(tmp, size=100)
    r = s.get("result") or {}
    check(s["status"] == "done", f"the test adapter's job finishes ({s.get('error') or s['status']})")
    check(r.get("bbox") == [100.0, 50.0, 25.0], f"Y-up box 2 x 0.5 x 1 becomes 100 x 50 x 25 mm, Z up ({r.get('bbox')})")
    out = tmp / "job" / "out"
    files = r.get("files", {})
    check(set(files) == {"glb", "stl", "3mf", "mesh"} and all((out / f).is_file() for f in files.values()),
          f"files: {sorted(files)}")
    m = json.loads((out / "model.mesh.json").read_text())
    check(abs(m["min"][2]) < 1e-6 and abs(m["min"][0] + 50) < 1e-6 and abs(m["max"][1] - 25) < 1e-6,
          f"centered on X and Y, on Z = 0 (min {m['min']}, max {m['max']})")
    check(r.get("triangles") == 12 and len(m["idx"]) == 36, "preview keeps all 12 triangles of a small mesh")
    stl = (out / "model.stl").read_bytes()
    check(struct.unpack_from("<I", stl, 80)[0] == 12 and len(stl) == 84 + 12 * 50, "binary STL with 12 triangles")
    with zipfile.ZipFile(out / "model.3mf") as z:
        mod = z.read("3D/3dmodel.model").decode()
    check('unit="millimeter"' in mod and mod.count("<triangle ") == 12, "3MF in millimetres with 12 triangles")
    svg = (out / "model.svg").read_text()
    check(svg.startswith("<svg") and "viewBox" in svg and svg.count("<path") == 12, "shaded SVG thumbnail")
    check("progress" in log and s["progress"] == 1.0, "the adapter's progress lines reach the log and the status")

    # readers
    v, t = mesh_run.read_glb((out / "model.glb").read_bytes())
    check(len(v) == 8 and len(t) == 12, "the GLB reader reads the adapter's own file")
    box_v = [(x, y, z) for x in (0, 2) for y in (0, 1) for z in (0, 3)]
    box_t = [(0, 1, 3), (0, 3, 2), (4, 6, 7), (4, 7, 5), (0, 4, 5), (0, 5, 1), (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (1, 7, 3)]
    (tmp / "b.obj").write_text("# box\n" + "".join(f"v {x} {y} {z}\n" for x, y, z in box_v)
                               + "".join(f"f {a + 1}/1/1 {b + 1}/1/1 {c + 1}/1/1\n" for a, b, c in box_t))
    asc = "solid b\n" + "".join("facet normal 0 0 0\nouter loop\n" + "".join(f"vertex {box_v[i][0]} {box_v[i][1]} {box_v[i][2]}\n" for i in tri)
                                + "endloop\nendfacet\n" for tri in box_t) + "endsolid b\n"
    (tmp / "b_ascii.stl").write_text(asc)
    mesh_run.write_stl(tmp / "b_bin.stl", box_v, box_t)
    head = f"ply\nformat ascii 1.0\nelement vertex 8\nproperty float x\nproperty float y\nproperty float z\nelement face 12\nproperty list uchar int vertex_indices\nend_header\n"
    (tmp / "b_ascii.ply").write_text(head + "".join(f"{x} {y} {z}\n" for x, y, z in box_v) + "".join(f"3 {a} {b} {c}\n" for a, b, c in box_t))
    bhead = head.replace("ascii", "binary_little_endian").encode()
    body = b"".join(struct.pack("<3f", *p) for p in box_v) + b"".join(struct.pack("<B3i", 3, *tr) for tr in box_t)
    (tmp / "b_bin.ply").write_bytes(bhead + body)
    for name in ("b.obj", "b_ascii.stl", "b_bin.stl", "b_ascii.ply", "b_bin.ply"):
        s, _, _ = run(tmp, convert=tmp / name, size=30)
        r = s.get("result") or {}
        # these are Z-up files read as Y-up: 2 x 1 x 3 (x, y, z) -> 2 x 3 x 1, longest 3 -> 30 mm
        check(s["status"] == "done" and r.get("bbox") == [20.0, 30.0, 10.0] and r.get("triangles") == 12,
              f"{name} converts at its true proportions ({r.get('bbox')}, {s.get('error', '')})")

    # a compressed GLB
    glb = bytearray((out / "model.glb").read_bytes())
    jlen = struct.unpack_from("<I", glb, 12)[0]
    doc = json.loads(glb[20:20 + jlen])
    doc["extensionsUsed"] = ["KHR_draco_mesh_compression"]
    js = json.dumps(doc).encode()
    js += b" " * (-len(js) % 4)
    rest = bytes(glb[20 + jlen:])
    newglb = struct.pack("<III", 0x46546C67, 2, 20 + len(js) + len(rest)) + struct.pack("<II", len(js), 0x4E4F534A) + js + rest
    (tmp / "draco.glb").write_bytes(newglb)
    s, _, _ = run(tmp, convert=tmp / "draco.glb")
    check(s["status"] == "failed" and "compressed" in s.get("error", ""), f"a compressed GLB is refused plainly ({s.get('error')})")

    # failures
    s, _, _ = run(tmp, prompt="test: fail")
    check(s["status"] == "failed" and "asked to fail" in s.get("error", ""), f"an adapter's own reason reaches the page ({s.get('error')})")
    nothing = tmp / "nothing.py"
    nothing.write_text("print('progress 0.5 thinking')\n")
    s, _, _ = run(tmp, adapter=nothing)
    check(s["status"] == "failed" and "saved no" in s.get("error", ""), f"an adapter that saves nothing ({s.get('error')})")
    s, _, secs = run(tmp, prompt="test: slow", limit=3)
    check(s["status"] == "failed" and "longer than" in s.get("error", "") and secs < 12, f"the time limit stops it ({secs:.1f} s)")
    s, _, secs = run(tmp, prompt="test: slow", cancel_after=1.5)
    check(s["status"] == "cancelled" and secs < 10, f"cancel stops it ({s['status']}, {secs:.1f} s)")
    s, _, _ = run(tmp, adapter=tmp / "missing.py")
    check(s["status"] == "failed" and "adapter" in s.get("error", ""), f"a missing adapter says so ({s.get('error')})")

    # environment
    envdump = tmp / "envdump.py"
    envdump.write_text("import os, json, pathlib\nout = pathlib.Path(os.environ['NORTHSTAR_MESH_OUT'])\n"
                       "(out / 'env.json').write_text(json.dumps(sorted(os.environ)))\n"
                       "print('no mesh on purpose')\n")
    run(tmp, adapter=envdump, extra_env={"SECRET_TOKEN": "x", "HTTPS_PROXY": "http://p"})
    names = json.loads((tmp / "job" / "raw" / "env.json").read_text())
    check("SECRET_TOKEN" not in names and "HTTPS_PROXY" not in names and "NORTHSTAR_MESH_OUT" in names and "NORTHSTAR_MESH_PROMPT" in names,
          "the adapter gets a short environment (no keys or proxies)")

    # big mesh: preview merged, downloads full
    import math
    n = 300
    sv, st = [], []
    for i in range(n + 1):
        for j in range(n + 1):
            th, ph = math.pi * i / n, 2 * math.pi * j / n
            sv.append((math.sin(th) * math.cos(ph), math.cos(th), math.sin(th) * math.sin(ph)))
    for i in range(n):
        for j in range(n):
            a, b = i * (n + 1) + j, i * (n + 1) + j + 1
            c, e = a + n + 1, b + n + 1
            st += [(a, c, b), (b, c, e)]
    mesh_run.write_stl(tmp / "sphere.stl", sv, st)
    old = mesh_run.PREVIEW_MAX
    s, _, _ = run(tmp, convert=tmp / "sphere.stl", size=50)
    r = s.get("result") or {}
    check(s["status"] == "done" and r.get("triangles", 0) > 170000 and r.get("preview_triangles", 0) <= old
          and struct.unpack_from("<I", (tmp / "job" / "out" / "model.stl").read_bytes(), 80)[0] == r.get("triangles"),
          f"a {r.get('triangles')}-triangle mesh: full STL, preview {r.get('preview_triangles')}")
    pv, pt = mesh_run.cluster(sv, st, 20000)
    check(len(pt) <= 20000 and len(pt) > 5000, f"merging keeps the shape's detail near the limit ({len(pt)} triangles for 20000)")

# Windows refuses to replace a file the gateway is reading: a job must wait a moment, not die.
import cad_run  # noqa: E402
for name, make in (("mesh_run", lambda p: mesh_run.Job(p)), ("cad_run", lambda p: cad_run.Job(p, 1))):
    with tempfile.TemporaryDirectory() as d:
        st = Path(d) / "status.json"
        st.write_text("{}", encoding="utf-8")
        held = open(st, "rb")
        threading.Timer(0.4, held.close).start()
        try:
            j = make(st)
            j.write()
            ok = json.loads(st.read_text(encoding="utf-8")).get("status") == "running"
        except PermissionError:
            ok = False
        held.close()
        check(ok, f"{name}: a status file that is being read delays the update, it doesn't end the job")

print("all mesh checks ok" if not fails else f"{fails} mesh checks failed")
sys.exit(1 if fails else 0)
