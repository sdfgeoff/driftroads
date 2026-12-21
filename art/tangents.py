"""Fill missing tangent directions left by collapsed UV corners in Blender's GLB export."""

import json
import struct


def complete_tangents(path):
    from mathutils import Vector

    raw = bytearray(path.read_bytes())
    size = struct.unpack_from("<I", raw, 12)[0]
    doc = json.loads(raw[20 : 20 + size])
    binary = 28 + size

    def layout(index, default_stride):
        acc = doc["accessors"][index]
        view = doc["bufferViews"][acc["bufferView"]]
        offset = binary + view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        assert acc["componentType"] == 5126
        return offset, view.get("byteStride", default_stride), acc["count"]

    repairs = 0
    for mesh in doc["meshes"]:
        for part in mesh["primitives"]:
            attrs = part["attributes"]
            base, stride, count = layout(attrs["TANGENT"], 16)
            normal, nstride, _ = layout(attrs["NORMAL"], 12)
            for i in range(count):
                address = base + i * stride
                xyz = struct.unpack_from("<3f", raw, address)
                if xyz != (0.0, 0.0, 0.0):
                    continue
                # Without a UV derivative any tangent in the surface plane is
                # valid. Keep MikkTSpace's sign and preserve the shading normal.
                n = Vector(struct.unpack_from("<3f", raw, normal + i * nstride))
                t = n.orthogonal().normalized()
                struct.pack_into("<3f", raw, address, *t)
                repairs += 1
    if repairs:
        path.write_bytes(raw)
        print("Recovered collapsed tangent directions", repairs)
