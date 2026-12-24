"""Template adapter for a mesh model in Studio > 3D Models (and a test that needs no AI).

Copy this file into your mesh model's folder (for example <Northstar>\\mesh\\<model>\\northstar_mesh.py), change
make_mesh() to call your model, and list it in <Northstar>\\config\\mesh-models.json (see
config\\mesh-models.example.json). Northstar runs it with the Python you list there, in the folder you list there.

The contract (tools\\mesh_run.py checks it):
    in:   NORTHSTAR_MESH_PROMPT  what to make (may be empty when a picture is given)
          NORTHSTAR_MESH_IMAGE   path of a picture to make it from, or empty
          NORTHSTAR_MESH_SEED    a whole number, or empty
          NORTHSTAR_MESH_OUT     the folder to save into
    out:  ONE .glb, .obj, .stl or .ply file in NORTHSTAR_MESH_OUT (Y-up as glTF is, unless the config says "up": "z")
    progress (optional): print("progress 0.4 Making the shape", flush=True)
    failure: print a plain reason as the last line and exit non-zero.

Unchanged, this file is the test adapter: it saves a 2 x 1 x 0.5 box as a GLB and prints progress, so you can check
the whole path (GPU swap, progress, preview, downloads) before you set up a real model. It is not an AI model.
"""

import json
import os
import struct
import sys
import time
from pathlib import Path


def say(p, msg):
    print(f"progress {p:.2f} {msg}", flush=True)


def save_glb(path: Path, verts, tris):
    """A minimal binary glTF: one mesh, positions and indices. Y is up in glTF."""
    pos = b"".join(struct.pack("<3f", *v) for v in verts)
    idx = b"".join(struct.pack("<3I", *t) for t in tris)
    lo = [min(v[a] for v in verts) for a in range(3)]
    hi = [max(v[a] for v in verts) for a in range(3)]
    doc = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
           "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
           "accessors": [{"bufferView": 0, "componentType": 5126, "count": len(verts), "type": "VEC3", "min": lo, "max": hi},
                         {"bufferView": 1, "componentType": 5125, "count": len(tris) * 3, "type": "SCALAR"}],
           "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": len(pos)},
                           {"buffer": 0, "byteOffset": len(pos), "byteLength": len(idx)}],
           "buffers": [{"byteLength": len(pos) + len(idx)}]}
    js = json.dumps(doc).encode()
    js += b" " * (-len(js) % 4)
    binc = pos + idx
    binc += b"\0" * (-len(binc) % 4)
    total = 12 + 8 + len(js) + 8 + len(binc)
    path.write_bytes(struct.pack("<III", 0x46546C67, 2, total) + struct.pack("<II", len(js), 0x4E4F534A) + js
                     + struct.pack("<II", len(binc), 0x004E4942) + binc)


def make_mesh(prompt: str, image: str, seed: int, out: Path) -> None:
    # ---- Replace this part with your model. For example, for a Hunyuan3D-style pipeline (check the model's own
    # README for the exact names; they change between versions):
    #     from hy3dshape.pipelines import Hunyuan3DDiTFlowMatchingPipeline
    #     pipe = Hunyuan3DDiTFlowMatchingPipeline.from_pretrained('tencent/Hunyuan3D-2.1')
    #     mesh = pipe(image=image)[0]          # a trimesh; picture-to-3D models need NORTHSTAR_MESH_IMAGE
    #     mesh.export(out / 'model.glb')
    # A text-only request to a picture-to-3D model needs a picture first (a text-to-image step in the adapter, or
    # pick a gallery image in 3D Models). Say so plainly if neither is there:
    #     if not image: print('This model needs a picture: pick one in 3D Models.'); sys.exit(2)
    say(0.1, "Test adapter: no AI, making a box")
    time.sleep(0.3)
    say(0.6, "Saving the box")
    w, h, d = 1.0, 0.25, 0.5   # half sizes: 2 wide (X), 0.5 tall (Y, up in glTF), 1 deep (Z)
    v = [(x, y, z) for x in (-w, w) for y in (-h, h) for z in (-d, d)]
    tris = [(0, 1, 3), (0, 3, 2), (4, 6, 7), (4, 7, 5), (0, 4, 5), (0, 5, 1),
            (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (1, 7, 3)]
    save_glb(out / "model.glb", v, tris)
    say(1.0, "Done")


def main() -> int:
    out = Path(os.environ.get("NORTHSTAR_MESH_OUT") or ".")
    prompt = os.environ.get("NORTHSTAR_MESH_PROMPT", "")
    image = os.environ.get("NORTHSTAR_MESH_IMAGE", "")
    seed = int(os.environ.get("NORTHSTAR_MESH_SEED") or 0)
    if "--fail" in sys.argv or prompt.strip().lower() == "test: fail":   # for tests: a failure with a plain reason
        print("The test adapter was asked to fail.")
        return 3
    if prompt.strip().lower() == "test: slow":   # for tests: runs until it is stopped
        for i in range(600):
            say(i / 600, "Test adapter: waiting")
            time.sleep(0.5)
    make_mesh(prompt, image, seed, out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
