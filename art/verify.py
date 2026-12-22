"""Read-only checks for this project's Blender GLB export (Python standard library only)."""

import json
import math
import struct
from pathlib import Path

s = (Path(__file__).resolve().parents[1] / "assets" / "fastback.glb").read_bytes()
magic, version, length, size, kind = struct.unpack_from("<4sIII4s", s)
assert (magic, version, length, kind) == (b"glTF", 2, len(s), b"JSON")
d = json.loads(s[20 : 20 + size])
assert s[24 + size : 28 + size] == b"BIN\0"
data = memoryview(s)[28 + size :]


def view(index):
    v = d["bufferViews"][index]
    off = v.get("byteOffset", 0)
    assert off + v["byteLength"] <= len(data)
    return data[off : off + v["byteLength"]]


def values(index):
    acc = d["accessors"][index]
    component = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}[acc["componentType"]]
    n = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
    unpack = struct.Struct("<" + component * n)
    raw = view(acc["bufferView"])
    stride = d["bufferViews"][acc["bufferView"]].get("byteStride", unpack.size)
    offset = acc.get("byteOffset", 0)
    for i in range(acc["count"]):
        yield unpack.unpack_from(raw, offset + i * stride)


assert len(d["images"]) == 3
for image in d["images"]:
    pixels = view(image["bufferView"])
    assert pixels[:8] == b"\x89PNG\r\n\x1a\n"
    assert struct.unpack_from(">II", pixels, 16) == (2048, 2048)
cockpit_finishes = {"Upholstery.Slate", "Alloy.Satin", "Switch.SoftTouch", "Piano.Display"}
assert cockpit_finishes | {"Dash.VFD", "Dash.Legend"} <= {mat["name"] for mat in d["materials"]}
for mat in d["materials"]:
    if mat["name"].startswith("Paint") or mat["name"] in cockpit_finishes:
        p = mat["pbrMetallicRoughness"]
        assert "baseColorFactor" in p and "baseColorTexture" in p
        assert "normalTexture" in mat
        assert mat["occlusionTexture"]["index"] == p["metallicRoughnessTexture"]["index"]
nodes = {n["name"] for n in d["nodes"]}
moving = {"Door.L", "Door.R", "Lamp.L", "Lamp.R", "Wing", "Steering", "Needle.L", "Needle.R"}
assert nodes == moving | {"Body", "Headlamp.0", "Headlamp.1", "Tail.L", "Tail.R", "Underglow"}
assert len(d["extensions"]["KHR_lights_punctual"]["lights"]) == 5
animated = set()
for animation in d["animations"]:
    for channel in animation["channels"]:
        sampler = animation["samplers"][channel["sampler"]]
        animated.add(d["nodes"][channel["target"]["node"]]["name"])
        assert channel["target"]["path"] == "rotation"
        q = list(values(sampler["output"]))
        assert abs(q[0][3]) > 0.999 and abs(q[-1][3]) > 0.999 and min(abs(v[3]) for v in q) < 0.999
        # Evaluate each projector normal at full deployment using the exported
        # quaternion. A horizontal lens in the rest pose would aim 28° skyward.
        node = d["nodes"][channel["target"]["node"]]
        if node["name"].startswith("Lamp."):
            rx, ry, rz, rw = min(q, key=lambda rot: abs(rot[3]))
            assert abs(ry) + abs(rz) < 1e-5
            hinge = 2 * math.atan2(rx, rw)
            projectors = [
                p for p in d["meshes"][node["mesh"]]["primitives"]
                if d["materials"][p["material"]]["name"] == "Headlight.Projector"
            ]
            assert projectors
            for lens in projectors:
                for nx, ny, nz in values(lens["attributes"]["NORMAL"]):
                    elevation = math.degrees(math.atan2(ny, nz) - hinge)
                    assert abs(nx) < 0.001 and -1.1 < elevation < -0.9, elevation
assert animated == moving
count = 0
for mesh in d["meshes"]:
    for p in mesh["primitives"]:
        assert p.get("mode", 4) == 4
        a = p["attributes"]
        size = d["accessors"][a["POSITION"]]["count"]
        for key in ["POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"]:
            assert d["accessors"][a[key]]["count"] == size
            for v in values(a[key]):
                assert all(map(math.isfinite, v))
                if key in ["NORMAL", "TANGENT"]:
                    assert 0.998 < math.hypot(*v[:3]) < 1.002
        indices = [i for (i,) in values(p["indices"])]
        assert max(indices) < size and len(indices) % 3 == 0
        count += len(indices) // 3
print(
    f"{count:,} triangles, {len(nodes)} nodes, {len(animated)} animated pivots. Geometry and material checks passed."
)
