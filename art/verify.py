"""Read-only checks for this project's Blender GLB export (Python standard library only)."""

import json
import math
import struct
from pathlib import Path


def verify(path):
    name = path.stem
    s = path.read_bytes()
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

    assert len(d["images"]) == 4
    for image, width in zip(d["images"], [2048, 2048, 2048, 1024]):
        pixels = view(image["bufferView"])
        assert pixels[:8] == b"\x89PNG\r\n\x1a\n"
        assert struct.unpack_from(">II", pixels, 16) == (width, width)
    cockpit_finishes = {"Upholstery.Slate", "Alloy.Satin", "Switch.SoftTouch", "Piano.Display"}
    assert cockpit_finishes | {"Dash.VFD", "Dash.Print"} <= {mat["name"] for mat in d["materials"]}
    for mat in d["materials"]:
        if mat["name"] == "Dash.Print":
            assert mat["alphaMode"] == "MASK" and mat["emissiveTexture"]["index"] == 3
        if mat["name"].startswith(("Paint", "Body ")) or mat["name"] in cockpit_finishes:
            p = mat["pbrMetallicRoughness"]
            assert "baseColorFactor" in p
            assert "normalTexture" in mat
            assert mat["occlusionTexture"]["index"] == p["metallicRoughnessTexture"]["index"]
    nodes = {n["name"] for n in d["nodes"]}
    moving = {"Door.L", "Door.R", "Steering", "Needle.L", "Needle.R"}
    if name == "fastback":
        moving.add("Wing")
    popup = name in {"fastback", "crossfire", "sundowner"}
    if popup:
        moving.update(("Lamp.L", "Lamp.R"))
    lamps = {f"Headlamp.{i}" for i in range(2 if popup else 4)}
    assert nodes == moving | lamps | {"Body", "Tail.L", "Tail.R", "Underglow"}
    assert len(d["extensions"]["KHR_lights_punctual"]["lights"]) == len(lamps) + 3
    animated = set()
    for animation in d["animations"]:
        for channel in animation["channels"]:
            sampler = animation["samplers"][channel["sampler"]]
            animated.add(d["nodes"][channel["target"]["node"]]["name"])
            assert channel["target"]["path"] == "rotation"
            q = list(values(sampler["output"]))
            assert (
                abs(q[0][3]) > 0.999 and abs(q[-1][3]) > 0.999 and min(abs(v[3]) for v in q) < 0.999
            )
            # Test the actual beam axis. Individual normals on a convex lens vary.
            node = d["nodes"][channel["target"]["node"]]
            if node["name"].startswith("Lamp."):
                rx, ry, rz, rw = min(q, key=lambda rot: abs(rot[3]))
                assert abs(ry) + abs(rz) < 1e-5
                hinge = 2 * math.atan2(rx, rw)
                projectors = [
                    p
                    for p in d["meshes"][node["mesh"]]["primitives"]
                    if d["materials"][p["material"]]["name"] == "Headlight.Projector"
                ]
                assert projectors
                (spot,) = [
                    d["nodes"][i]
                    for i in node["children"]
                    if d["nodes"][i]["name"].startswith("Headlamp.")
                ]
                x, y, z, w = spot["rotation"]
                assert abs(y) + abs(z) < 1e-6
                elevation = 180 - math.degrees(2 * math.atan2(x, w) + hinge)
                assert -1.1 < elevation < -0.9, elevation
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
        f"{name}  {count:,} triangles, {len(nodes)} nodes, {len(animated)} animated pivots. Geometry and material checks passed."
    )


for model in ("fastback", "longbow", "crossfire", "revenant", "sundowner"):
    verify(Path(__file__).resolve().parents[1] / "assets" / f"{model}.glb")
