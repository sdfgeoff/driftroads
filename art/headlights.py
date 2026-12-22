"""Attach KHR_lights_punctual spots to the exported lens or hinge in glTF space."""

import json
import math
import struct

EXT = "KHR_lights_punctual"


def add_headlights(path):
    raw = path.read_bytes()
    length = struct.unpack_from("<I", raw, 12)[0]
    doc = json.loads(raw[20:20+length])
    if EXT in doc.get("extensionsUsed", []):
        raise ValueError("Run on the fresh Blender export")
    nodes = doc["nodes"]
    parents = {child: i for i, n in enumerate(nodes) for child in n.get("children", [])}
    lights = []
    doc.setdefault("extensionsUsed", []).append(EXT)
    doc.setdefault("extensions", {})[EXT] = {"lights": lights}
    for i, node in enumerate(nodes.copy()):
        if "mesh" not in node:
            continue
        for primitive in doc["meshes"][node["mesh"]]["primitives"]:
            material = doc["materials"][primitive["material"]]["name"]
            if not material.startswith("Headlight"):
                continue
            # All five exports bake rotations into the lens vertices.
            parent = parents.get(i)
            hinged = node["name"] in ("Lamp.L", "Lamp.R") or (
                parent is not None and nodes[parent]["name"] in ("Lamp.L", "Lamp.R")
            )
            assert "rotation" not in node and "matrix" not in node
            bounds = doc["accessors"][primitive["attributes"]["POSITION"]]
            center = [(a+b)/2 for a,b in zip(bounds["min"], bounds["max"])]
            center[2] = bounds["max"][2] + 0.015
            # glTF emits along local -Z. Compensate for the -28 degree hinge.
            angle = math.radians(180 + (29 if hinged else 1)) / 2
            name = "Headlamp." + str(len(lights))
            node.setdefault("children", []).append(len(nodes))
            nodes.append({"name": name, "translation": center,
                          "rotation": [math.sin(angle), 0, 0, math.cos(angle)],
                          "extensions": {EXT: {"light": len(lights)}}})
            lights.append({"name": name, "type": "spot", "color": [0.78,0.9,1.0],
                           "intensity": 2400 if hinged else 1200, "range": 60,
                           "spot": {"innerConeAngle": math.radians(8),
                                    "outerConeAngle": math.radians(19)}})
    assert len(lights) in (2,4)
    add_rear_and_glow(doc, raw[28+length:])
    save(path, doc, raw[20+length:])


def add_rear_and_glow(doc, binary):
    lights = doc["extensions"][EXT]["lights"]
    for light in lights:
        light["extras"] = {"role": "headlamp", "shadowResolution": 256}
    nodes = doc["nodes"]
    roots = doc["scenes"][doc.get("scene", 0)]["nodes"]

    def attach(name, role, position, pitch, color, intensity, reach, inner, outer, resolution):
        roots.append(len(nodes))
        nodes.append({"name": name, "translation": position,
                      "rotation": [math.sin(pitch/2), 0, 0, math.cos(pitch/2)],
                      "extensions": {EXT: {"light": len(lights)}}})
        lights.append({"name": name, "type": "spot", "color": color,
                       "intensity": intensity, "range": reach,
                       "spot": {"innerConeAngle": inner, "outerConeAngle": outer},
                       "extras": {"role": role, "shadowResolution": resolution}})

    # The exporters bake rear lens vertices into car space.
    halves = [[], []]
    for i, node in enumerate(nodes):
        if "mesh" not in node:
            continue
        for prim in doc["meshes"][node["mesh"]]["primitives"]:
            if not doc["materials"][prim["material"]]["name"].startswith("Tail"):
                continue
            assert i in roots and not any(k in node for k in ("matrix","rotation","translation","scale"))
            acc = doc["accessors"][prim["attributes"]["POSITION"]]
            view = doc["bufferViews"][acc["bufferView"]]
            assert acc["componentType"] == 5126 and acc["type"] == "VEC3"
            start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
            for j in range(acc["count"]):
                v = struct.unpack_from("<3f", binary, start+j*view.get("byteStride", 12))
                halves[v[0] > 0].append(v)
    for side, points in zip(("L", "R"), halves):
        center = [sum(axis)/len(points) for axis in zip(*points)]
        center[2] -= .06
        attach("Tail."+side, "tail", center, -math.atan(.35), [1,.004,.008], 12, 8, .48, 1.14, 0)
    attach("Underglow", "underglow", [0,-.28,-.7], -math.pi/2, [1,1,1], 5, 2.0,
           math.radians(65), math.radians(84), 0)


def save(path, doc, tail):
    header = json.dumps(doc, separators=(",", ":")).encode()
    header += b" " * (-len(header) % 4)
    path.write_bytes(struct.pack("<4sIII4s", b"glTF", 2, 20+len(header)+len(tail),
                                 len(header), b"JSON") + header + tail)
