"""Static scale proxies only. Run with Blender from the repository root."""

from pathlib import Path
import bpy

root = Path(__file__).resolve().parents[1]
out = root / "assets" / "placeholders"
out.mkdir(parents=True, exist_ok=True)


def material(name, color, light=False):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*color, 1)
    shader.inputs["Metallic"].default_value = .48 if name == "Body colour" else .1
    shader.inputs["Roughness"].default_value = .29
    if light:
        shader.inputs["Emission Color"].default_value = (*color, 1)
        shader.inputs["Emission Strength"].default_value = 1.0
    return mat


def loft(name, stations, mat):
    # Longitudinal station, half-width and height in metres, nose along glTF +Z.
    vertices, faces = [], []
    for z, w, bottom, top in stations:
        h = top - bottom
        ring = [(w*.85, bottom), (w, bottom+h*.4), (w*.94, top-h*.15), (w*.76, top)]
        ring += [(-x, y) for x, y in reversed(ring)]
        base = len(vertices)
        vertices.extend((x, -z, y) for x, y in ring)
        if base:
            for i in range(8):
                a, b = base+i, base+(i+1)%8
                faces.append((a-8, b-8, b, a))
    faces.extend([tuple(reversed(range(8))), tuple(range(base, base+8))])
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    mesh.materials.append(mat)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)


def block(name, x, y, z, w, h, d, mat):
    bpy.ops.mesh.primitive_cube_add(size=1, location=(x, -z, y))
    obj = bpy.context.object
    obj.name = name
    obj.dimensions = (w, d, h)
    obj.data.materials.append(mat)


# Reference, colour, deck height, nose height, cabin profile and spoiler height.
cars = [
    ("08-longbow", (.84,.087,.015), .32, .14, (-1.78,-1.29,-.44,.51), .40),
    ("10-crossfire", (1,.58,.005), .36, .01, (-1.91,-.45,.33,1.44), .76),
    ("11-revenant", (.24,.018,.105), .32, .04, (-1.99,-.61,.02,1.19), .36),
    ("12-sundowner", (.04,.23,.51), .26, .08, (-1.61,-.65,.21,1.29), .56),
]
for key, rgb, deck, nose, cabin, spoiler in cars:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    paint = material("Body colour", rgb)
    dark = material("Charcoal", (.012,.021,.036))
    red = material("Tail", (1,.008,.015), True)
    loft("Body", [(-2.4,1.09,-.28,deck), (-1.5,1.22,-.34,deck+.04),
                  (.45,1.09,-.34,.26), (1.61,1.14,-.32,(nose+.27)/2),
                  (2.4,.99,-.23,nose)], paint)
    a,b,c,d = cabin
    loft("Canopy", [(a,.91,.17,deck), (b,.76,.18,.76), (c,.75,.17,.75),
                    (d,.89,.12,.24)], dark)
    block("Tail panel", 0, .035, -2.40, 1.96, .33, .05, dark)
    block("Spoiler", 0, spoiler, -2.27, 1.91, .065, .24, paint)
    for side in (-1, 1):
        block("Support", side*.86, (deck+spoiler)/2-.05, -2.27,
              .12, spoiler-deck+.10, .23, paint)
        if key.startswith("08"):
            for i in range(3):
                block("Lamp", side*(.55+.14*i), .05, -2.43, .062, .20, .03, red)
        elif key.startswith("10"):
            for i in range(3):
                block("Lamp", side*(.52+.16*i), .05, -2.43, .116, .116, .03, red)
        elif key.startswith("11"):
            block("Lamp", side*.59, .05, -2.43, .61, .092, .03, red)
    if key.startswith("12"):
        block("Light bar", 0, .05, -2.43, 1.84, .058, .03, red)
    bpy.context.scene.name = key + " placeholder"
    bpy.ops.export_scene.gltf(filepath=str(out / (key+".glb")), export_format="GLB")
