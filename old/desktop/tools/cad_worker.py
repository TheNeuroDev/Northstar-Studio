"""Build one CadQuery script for Studio > 3D Models and export it. Started by cad_run.py, one process per try.

    python -I cad_worker.py <script.py> <out folder> [--params <json file>] [--no-check]
    python -I cad_worker.py --import <file.step> <out folder>      a STEP file from the user: preview and other formats

The script is model-written code, so before it runs it is checked (check_script, unless --no-check) and it runs
with only CadQuery's public classes, math and a few plain builtins: no files, network, shell or Python internals.
cad_run.py adds a time limit and the gateway gives it its own folder.

Script rules (the Chat model is told these in cad_run.py's SYSTEM prompt):
  - params = {"name": number, ...} at the top, every dimension in mm, used as params["name"] below
  - the finished part in a variable named result (a Workplane, Shape or Assembly)

Writes into <out folder>: model.step, model.stl, model.3mf, model.glb (if this CadQuery can), model.svg (the
gallery thumbnail), model.mesh.json (the page's 3D preview), model.py (the script as built, with any changed
params written in) and result.json: {"ok": true, "params", "bbox", "volume", "area", "faces", "triangles"} or
{"ok": false, "error", "kind": "check|build|invalid|export"}.
"""

from __future__ import annotations

import ast
import json
import math
import sys
from pathlib import Path

MESH_TOL, MESH_ANGLE = 0.05, 0.2      # STL and preview tessellation (mm, radians): fine enough to print from
ALLOWED_IMPORTS = {"cadquery", "math"}
# Plain builtins a modelling script needs. Everything else (open, exec, eval, getattr, __import__, ...) is absent.
SAFE_BUILTINS = ["abs", "all", "any", "bool", "dict", "divmod", "enumerate", "filter", "float", "int", "isinstance",
                 "len", "list", "map", "max", "min", "pow", "print", "range", "reversed", "round", "set", "sorted",
                 "str", "sum", "tuple", "zip", "True", "False", "None", "ValueError", "Exception", "ZeroDivisionError"]
BANNED_NAMES = {"open", "exec", "eval", "compile", "globals", "locals", "vars", "getattr", "setattr", "delattr",
                "input", "breakpoint", "help", "exit", "quit", "memoryview", "type", "object", "super", "classmethod",
                "staticmethod", "property", "__builtins__", "__import__", "__loader__", "__spec__"}
# Attributes that reach files, other modules, raw OpenCascade or Python's own frames.
BANNED_ATTRS = {"occ_impl", "OCP", "exporters", "importers", "vis", "show", "show_object", "debug", "wrapped",
                "gi_frame", "gi_code", "cr_frame", "cr_code", "ag_frame", "ag_code", "f_back", "f_globals",
                "f_locals", "f_builtins", "f_code", "tb_frame", "tb_next", "func_globals", "mro"}
BANNED_ATTR_PREFIXES = ("_", "export", "import", "save", "load", "write", "read", "dump", "to_", "toOCC", "co_")
# CadQuery names a script may use as cq.<name>. Public modelling API only: no exporters, importers or OCP.
CQ_PUBLIC = ["Workplane", "Sketch", "Assembly", "Color", "Location", "Matrix", "Plane", "Vector", "Shape", "Vertex",
             "Edge", "Wire", "Face", "Shell", "Solid", "Compound", "BoundBox", "selectors", "Selector",
             "NearestToPointSelector", "ParallelDirSelector", "DirectionSelector", "PerpendicularDirSelector",
             "TypeSelector", "DirectionMinMaxSelector", "RadiusNthSelector", "CenterNthSelector", "BoxSelector",
             "StringSyntaxSelector", "AndSelector", "SumSelector", "SubtractSelector", "InverseSelector", "Constraint"]


class CheckError(Exception):
    pass


def check_script(src: str) -> ast.Module:
    """Parse and check a model-written script. Raises CheckError with a short reason the model can act on."""
    try:
        tree = ast.parse(src)
    except SyntaxError as e:
        raise CheckError(f"Python syntax error on line {e.lineno}: {e.msg}") from None
    for node in ast.walk(tree):
        line = getattr(node, "lineno", "?")
        if isinstance(node, ast.Import):
            for a in node.names:
                if a.name not in ALLOWED_IMPORTS:
                    raise CheckError(f"line {line}: import {a.name} is not allowed (only cadquery and math)")
        elif isinstance(node, ast.ImportFrom):
            if node.level or node.module not in ALLOWED_IMPORTS:
                raise CheckError(f"line {line}: from {node.module} import is not allowed (only cadquery and math)")
            for a in node.names:
                if a.name == "*" or (node.module == "cadquery" and a.name not in CQ_PUBLIC):
                    raise CheckError(f"line {line}: from cadquery import {a.name} is not allowed")
        elif isinstance(node, ast.Name) and (node.id in BANNED_NAMES or node.id.startswith("__")):
            raise CheckError(f"line {line}: {node.id} is not allowed in a model script")
        elif isinstance(node, ast.Attribute):
            if node.attr in BANNED_ATTRS or node.attr.startswith(BANNED_ATTR_PREFIXES):
                raise CheckError(f"line {line}: .{node.attr} is not allowed in a model script")
        elif isinstance(node, (ast.Global, ast.Nonlocal, ast.ClassDef, ast.AsyncFunctionDef, ast.Await,
                               ast.Yield, ast.YieldFrom, ast.With, ast.AsyncWith, ast.AsyncFor)):
            raise CheckError(f"line {line}: {type(node).__name__} statements are not allowed in a model script")
        elif isinstance(node, ast.Constant) and isinstance(node.value, str) and len(node.value) > 2000:
            raise CheckError(f"line {line}: text constant too long")
    if not any(isinstance(n, ast.Assign) and any(isinstance(t, ast.Name) and t.id == "result" for t in n.targets)
               for n in tree.body):
        raise CheckError("the script must assign the finished part to a variable named result")
    return tree


def read_params(tree: ast.Module) -> tuple[dict, ast.Assign | None]:
    """The top-level params = {...} dict (numbers, text or True/False only) and its statement."""
    for n in tree.body:
        if isinstance(n, ast.Assign) and len(n.targets) == 1 and isinstance(n.targets[0], ast.Name) \
                and n.targets[0].id == "params":
            try:
                v = ast.literal_eval(n.value)
            except ValueError:
                return {}, None
            if isinstance(v, dict) and all(isinstance(k, str) for k in v):
                return {k: x for k, x in v.items() if isinstance(x, (int, float, str, bool))}, n
            return {}, None
    return {}, None


def apply_params(src: str, tree: ast.Module, overrides: dict) -> tuple[str, dict]:
    """Rewrite the params dict with the overrides (only keys it already has, same type) and return the new
    source and the final params. Done on the source text, so the saved script reads as the model wrote it."""
    params, node = read_params(tree)
    if node is None or not overrides:
        return src, params
    for k, v in overrides.items():
        if k not in params:
            continue
        old = params[k]
        if isinstance(old, bool):
            params[k] = bool(v)
        elif isinstance(old, (int, float)):
            try:
                f = float(v)
            except (TypeError, ValueError):
                continue
            if math.isfinite(f):
                params[k] = int(f) if isinstance(old, int) and f.is_integer() else f
        elif isinstance(old, str):
            params[k] = str(v)[:200]
    lines = src.splitlines(keepends=True)
    start, end = node.lineno - 1, node.end_lineno
    body = "params = {\n" + "".join(f"    {json.dumps(k)}: {_lit(v)},\n" for k, v in params.items()) + "}\n"
    return "".join(lines[:start]) + body + "".join(lines[end:]), params


def _lit(v):
    return repr(v) if isinstance(v, (bool, str)) else json.dumps(v)


def run_script(src: str):
    """Execute a checked script with only cadquery's public names, math and SAFE_BUILTINS. Returns result."""
    import builtins
    import types

    import cadquery

    cq = types.SimpleNamespace(**{n: getattr(cadquery, n) for n in CQ_PUBLIC if hasattr(cadquery, n)})
    mods = {"cadquery": cq, "math": math}

    def guarded_import(name, globals=None, locals=None, fromlist=(), level=0):  # noqa: A002 - builtin signature
        if level or name not in mods:
            raise ImportError(f"import {name} is not allowed")
        return mods[name]

    safe = {n: getattr(builtins, n) for n in SAFE_BUILTINS}
    safe["__import__"] = guarded_import
    env = {"__builtins__": safe, "__name__": "northstar_model", "cq": cq, "math": math}
    exec(compile(src, "model.py", "exec"), env)  # noqa: S102 - checked above, restricted namespace
    if "result" not in env:
        raise CheckError("the script did not set result")
    return env["result"]


def to_shape(result):
    """One CadQuery Shape from what the script left in result."""
    import cadquery as cq

    if isinstance(result, cq.Assembly):
        result = result.toCompound()
    if isinstance(result, cq.Workplane):
        objs = [o for o in result.vals() if isinstance(o, cq.Shape)]
        if not objs:
            objs = [o for o in result.objects if isinstance(o, cq.Shape)]
        if not objs:
            raise ValueError("result is an empty Workplane: nothing was built (did a step return a sketch only?)")
        result = objs[0] if len(objs) == 1 else cq.Compound.makeCompound(objs)
    if isinstance(result, cq.Sketch):
        raise ValueError("result is a 2D Sketch: extrude it (Workplane().placeSketch(s).extrude(h)) first")
    if not isinstance(result, cq.Shape):
        raise ValueError(f"result is a {type(result).__name__}, not a CadQuery Workplane, Shape or Assembly")
    return result


def solids_check(shape):
    """Raise a plain-words error if the shape is not a usable solid."""
    if not shape.isValid():
        raise ValueError("the shape is not a valid solid (self-intersecting or broken faces); simplify the step that failed")
    solids = shape.Solids()
    vol = sum(x.Volume() for x in solids) if solids else 0.0
    if vol <= 1e-6:
        raise ValueError("the shape has no volume: build a solid (extrude, revolve, box, cylinder), not only faces or wires")
    return vol


def mesh_json(shape) -> dict:
    """Triangles per face (so the page shades each face smooth and keeps CAD edges sharp) and the CAD edges."""
    pos, idx, edges = [], [], []
    for f in shape.Faces():
        verts, tris = f.tessellate(MESH_TOL, MESH_ANGLE)
        base = len(pos) // 3
        for v in verts:
            pos.extend((round(v.x, 3), round(v.y, 3), round(v.z, 3)))
        for t in tris:
            idx.extend((base + t[0], base + t[1], base + t[2]))
    for e in shape.Edges():
        n = 2 if e.geomType() == "LINE" else 32
        pts = [e.positionAt(i / (n - 1)) for i in range(n)]
        edges.append([round(c, 3) for p in pts for c in (p.x, p.y, p.z)])
    # Size from the mesh points (they lie on the true surfaces): OpenCascade's own box adds a small tolerance.
    pts = [pos[i::3] for i in range(3)] if pos else [[0.0], [0.0], [0.0]]
    return {"v": 1, "pos": pos, "idx": idx, "edges": edges,
            "min": [min(a) for a in pts], "max": [max(a) for a in pts]}


def fit_svg(path: Path) -> None:
    """CadQuery sizes its drawing from the 3D box, so the lines fill only part of the picture: give the file a
    viewBox around the lines themselves, so the gallery tile shows the part large and centered."""
    import re

    txt = path.read_text(encoding="utf-8")
    m = re.search(r'transform="scale\(([-\d.e]+),\s*([-\d.e]+)\)\s*translate\(([-\d.e]+),\s*([-\d.e]+)\)"', txt)
    if not m:
        return
    sx, sy, tx, ty = (float(v) for v in m.groups())
    xs, ys = [], []
    for d in re.findall(r' d="([^"]+)"', txt):
        nums = [float(v) for v in re.findall(r"[-\d.]+(?:e[-+]?\d+)?", d)]
        xs += [sx * (x + tx) for x in nums[0::2]]
        ys += [sy * (y + ty) for y in nums[1::2]]
    if not xs:
        return
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    pad = max(x1 - x0, y1 - y0) * 0.06 + 1
    box = f'viewBox="{x0 - pad:.2f} {y0 - pad:.2f} {x1 - x0 + 2 * pad:.2f} {y1 - y0 + 2 * pad:.2f}"'
    txt = re.sub(r'\s(width|height)="[\d.]+"', "", txt, count=2)
    path.write_text(txt.replace("<svg", "<svg " + box, 1), encoding="utf-8")


def export_all(shape, out: Path) -> dict:
    import cadquery as cq

    cq.exporters.export(shape, str(out / "model.step"), "STEP")
    cq.exporters.export(shape, str(out / "model.stl"), "STL", tolerance=MESH_TOL, angularTolerance=MESH_ANGLE)
    files = {"step": "model.step", "stl": "model.stl"}
    try:
        cq.exporters.export(shape, str(out / "model.3mf"), "3MF", tolerance=MESH_TOL, angularTolerance=MESH_ANGLE)
        files["3mf"] = "model.3mf"
    except Exception:  # noqa: BLE001 - an older CadQuery without 3MF: STEP and STL still go out
        pass
    try:
        assy = cq.Assembly().add(shape, name="part", color=cq.Color(0.72, 0.74, 0.78))
        (assy.export if hasattr(assy, "export") else assy.save)(str(out / "model.glb"))
        files["glb"] = "model.glb"
    except Exception:  # noqa: BLE001 - glTF is a convenience copy only
        pass
    try:   # line drawing for the gallery tile, seen from the front-right-top like an isometric view
        cq.exporters.export(shape, str(out / "model.svg"), "SVG", opt={
            "width": 480, "height": 480, "marginLeft": 20, "marginTop": 20, "showAxes": False,
            "projectionDir": (1, -1, 0.8), "strokeWidth": 0.6, "strokeColor": (60, 66, 80),
            "hiddenColor": (170, 176, 190), "showHidden": False})
        fit_svg(out / "model.svg")
        files["svg"] = "model.svg"
    except Exception:  # noqa: BLE001 - no thumbnail: the page shows an icon instead
        pass
    mesh = mesh_json(shape)
    (out / "model.mesh.json").write_text(json.dumps(mesh, separators=(",", ":")), encoding="utf-8")
    files["mesh"] = "model.mesh.json"
    return {"files": files, "triangles": len(mesh["idx"]) // 3,
            "bbox": [round(mesh["max"][i] - mesh["min"][i], 3) for i in range(3)]}


def build(src: str, out: Path, overrides: dict | None = None, check: bool = True) -> dict:
    out.mkdir(parents=True, exist_ok=True)
    try:
        tree = check_script(src) if check else ast.parse(src)
        src, params = apply_params(src, tree, overrides or {})
        if overrides:
            tree = check_script(src) if check else ast.parse(src)
    except CheckError as e:
        return {"ok": False, "kind": "check", "error": str(e)}
    except SyntaxError as e:
        return {"ok": False, "kind": "check", "error": f"Python syntax error on line {e.lineno}: {e.msg}"}
    try:
        result = run_script(src)
    except Exception as e:  # noqa: BLE001 - any script error goes back to the model to fix
        line = ""
        tb = e.__traceback__
        while tb is not None:
            if tb.tb_frame.f_code.co_filename == "model.py":
                line = f" (line {tb.tb_lineno})"
            tb = tb.tb_next
        return {"ok": False, "kind": "build", "error": f"{type(e).__name__}{line}: {e}"[:1500]}
    try:
        shape = to_shape(result)
        vol = solids_check(shape)
    except Exception as e:  # noqa: BLE001
        return {"ok": False, "kind": "invalid", "error": str(e)[:1500]}
    try:
        info = export_all(shape, out)
    except Exception as e:  # noqa: BLE001
        return {"ok": False, "kind": "export", "error": f"export failed: {e}"[:1500]}
    (out / "model.py").write_text(src, encoding="utf-8")
    info["files"]["py"] = "model.py"
    return {"ok": True, "params": params, "volume": round(vol, 3), "area": round(shape.Area(), 3),
            "faces": len(shape.Faces()), **info}


SELFTEST = """import cadquery as cq

params = {"length": 40, "width": 20, "thickness": 4, "hole_diameter": 4.5}

result = (cq.Workplane("XY").box(params["length"], params["width"], params["thickness"])
          .faces(">Z").workplane().hole(params["hole_diameter"]))
"""


def import_step(src: Path, out: Path) -> dict:
    """A STEP file the user opened: the same exports and preview as a built part. The original file is kept as the
    STEP download (no re-export), and a file of surfaces with no solid still opens, for viewing."""
    import shutil

    import cadquery as cq

    out.mkdir(parents=True, exist_ok=True)
    try:
        shape = to_shape(cq.importers.importStep(str(src)))
    except Exception as e:  # noqa: BLE001 - a broken or unsupported file
        return {"ok": False, "kind": "import", "error": f"could not read the STEP file: {e}"[:800]}
    if not shape.Faces():
        return {"ok": False, "kind": "import", "error": "the STEP file has no faces to show (only points or lines)"}
    solids = shape.Solids()
    try:
        info = export_all(shape, out)
    except Exception as e:  # noqa: BLE001
        return {"ok": False, "kind": "export", "error": f"export failed: {e}"[:800]}
    shutil.copyfile(src, out / "model.step")
    return {"ok": True, "params": {}, "volume": round(sum(x.Volume() for x in solids), 3), "area": round(shape.Area(), 3),
            "faces": len(shape.Faces()), "solid": bool(solids), **info}


def main(argv: list[str]) -> int:
    if argv[:1] == ["--import"] and len(argv) == 3:
        out = Path(argv[2])
        r = import_step(Path(argv[1]), out)
        (out / "result.json").write_text(json.dumps(r), encoding="utf-8")
        print(json.dumps({k: v for k, v in r.items() if k != "files"}))
        return 0 if r.get("ok") else 1
    if argv[:1] == ["--selftest"] and len(argv) == 2:   # setup-cad.ps1: does this CadQuery build and export?
        r = build(SELFTEST, Path(argv[1]))
        ok = bool(r.get("ok")) and r.get("bbox") == [40.0, 20.0, 4.0] and {"step", "stl"} <= set(r.get("files", {}))
        print(("ok: " if ok else "FAILED: ") + json.dumps({k: v for k, v in r.items() if k != "params"}))
        return 0 if ok else 1
    args = [a for a in argv if not a.startswith("--")]
    if len(args) < 2:
        print(__doc__)
        return 2
    script, out = Path(args[0]), Path(args[1])
    overrides = {}
    if "--params" in argv:
        p = argv[argv.index("--params") + 1]
        args = [a for a in args if a != p]
        script, out = Path(args[0]), Path(args[1])
        overrides = json.loads(Path(p).read_text(encoding="utf-8"))
    r = build(script.read_text(encoding="utf-8"), out, overrides, check="--no-check" not in argv)
    (out / "result.json").write_text(json.dumps(r), encoding="utf-8")
    print(json.dumps({k: v for k, v in r.items() if k != "files"}))
    return 0 if r.get("ok") else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
