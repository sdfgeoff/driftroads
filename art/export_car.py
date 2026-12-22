"""Export a vehicle master in a disposable background Blender process."""

import bpy
import bmesh
import sys
import math
import runpy
from pathlib import Path
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "target" / "game"
OUT.mkdir(parents=True, exist_ok=True)
S = bpy.context.scene
D = bpy.data
PIVOTS = {"Lamp.L", "Lamp.R", "Door.L", "Door.R", "Steering", "Wing", "Needle.L", "Needle.R"}
# Per-piece budgets. A zero discards detail invisible at the reduced scale.
BUDGETS = {
    "Bodywork": (4300, 1250),
    "Greenhouse": (1400, 380),
    "Rear quarter": (3600, 860),
    "Tail": (780, 210),
    "Nose": (270, 40),
    "Intake vanes": (510, 92),
    "Fixed cant rails": (140, 0),
    "Hinges and strikers": (150, 0),
    "Segmented tail optics": (960, 440),
    "Tail lamp louvers": (120, 0),
    "Twin headlamps": (500, 64),
    "Quarter joint and fasteners": (0, 0),
    "Bonded corner fillets": (80, 0),
    "Backlight": (160, 28),
    "Quarter glass": (140, 30),
    "Windscreen": (260, 52),
    "Belt scraper": (80, 0),
    "Drop glass": (260, 48),
    "Hemmed skin": (1150, 360),
    "Flush release": (80, 0),
    "Body seals and channels": (180, 0),
    "Quarter window reveal": (182, 0),
    "Bonnet outer": (540, 120),
    "Bonnet inner": (0, 0),
    "Lamp aperture": (224, 78),
    "Lamp lid": (106, 28),
    "Nose bridge": (114, 32),
    "Division channel": (52, 0),
    "Rail return": (42, 0),
    "Mirror shell": (196, 48),
    "Mirror pane": (40, 12),
    "Wing foil": (220, 60),
    "Side graphics": (475, 180),
    "Tail light cover": (168, 0),
    "Lift rail": (62, 14),
    "Deck flange": (122, 0),
    "Wing stays": (198, 44),
    "Wing sockets": (0, 0),
    "Foil saddle": (72, 0),
    "End plate": (100, 28),
    "Plate inserts": (0, 0),
    "Folding mirror foot": (124, 26),
    "Radiator matrix": (38, 0),
    "Rolled grille edge": (98, 0),
    "Indicator": (145, 24),
    "Brake intake guides": (54, 0),
    "Tempered tips": (590, 265),
    "Outlet surround": (320, 128),
    "Diffuser bridge": (106, 32),
    "Diffuser floor": (230, 48),
    "Lid retainers": (0, 0),
    "Lamp": (352, 58),
    "Door": (280, 42),
    "Steering": (760, 0),
    "Needle": (16, 0),
    "Cabin": (370, 0),
    "Seats": (78, 0),
    "Dash": (1400, 0),
    "Binnacle": (1150, 0),
    "Console": (3400, 0),
    "Tunnel": (640, 0),
    "Column": (300, 0),
    "Display": (0, 0),
    "Moulded door lining": (240, 0),
    "Door fittings": (85, 0),
    "Latch surround": (0, 0),
    "Door controls": (138, 0),
    "Sill finishers and hinge plates": (95, 0),
    "Backrest": (300, 0),
    "Squab": (132, 0),
    "Head restraint": (95, 0),
    "Gear surround": (75, 0),
    "Gathered gaiter": (140, 0),
    "Shift grip": (130, 0),
    "Spoke web": (120, 0),
    "Finger paddle": (62, 0),
    "Thumb rocker": (76, 0),
}


def legends():
    """Rasterize raised console legends and gauge ticks into one cutout sheet."""
    from PIL import Image, ImageDraw
    from collections import defaultdict

    image = Image.new("RGBA", (2048, 2048), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    verts, faces, uv = [], [], []
    for name in ("Console", "Binnacle"):
        mesh = D.objects[name].data
        groups = defaultdict(list)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        for f in bm.faces:
            mat = mesh.materials[f.material_index]
            if not mat.name.startswith("Dash.") or abs(f.normal.y) < 0.94:
                continue
            x, y, z = f.calc_center_median()
            if name == "Console":
                if abs(f.normal.z / f.normal.y - 0.28) > 0.01:
                    continue
                if z > 0.24 or 0.142 < z < 0.19:
                    # Display and flanking knobs sit at different depths.
                    col = -1 if x < -0.072 else 1 if x > 0.102 else 0
                    key = (z > 0.24, col)
                else:
                    key = (
                        2 if z > 0.2 else 3,
                        (
                            round(x / 0.04)
                            if z < 0.2
                            else (0 if -0.065 < x < 0.098 else (-1 if x < 0 else 1))
                        ),
                    )
            else:
                # Needles and bezels remain real geometry.
                if y > -0.531:
                    continue
                key = (0, x > -0.43)
            groups[key].append(f)
        for key, group in groups.items():
            points = [v.co for face in group for v in face.verts]
            left, right = min(p.x for p in points) - 0.001, max(p.x for p in points) + 0.001
            bottom, top = min(p.z for p in points) - 0.001, max(p.z for p in points) + 0.001
            slope = group[0].normal.z / group[0].normal.y
            offset = max(p.y + p.z * slope for p in points) + 0.0006

            def pixel(x, z):
                if name == "Console":
                    return ((x + 0.176) * 5600, (0.312 - z) * 5600)
                return ((x + 0.665) * 4200, 1230 + (0.445 - z) * 4200)

            for f in group:
                mat = mesh.materials[f.material_index]
                bs = mat.node_tree.nodes["Principled BSDF"].inputs
                rgb = bs["Emission Color"].default_value[:3]
                color = tuple(round(255 * min(1, v) ** 0.45) for v in rgb) + (255,)
                draw.polygon([pixel(v.co.x, v.co.z) for v in f.verts], fill=color)
            start = len(verts)
            for x, z in [(left, bottom), (left, top), (right, top), (right, bottom)]:
                verts.append((x, offset - z * slope, z))
                u, v = pixel(left + right - x, z)
                uv.append((u / 2048, 1 - v / 2048))
            faces.append([start + i for i in range(4)])
        bmesh.ops.delete(bm, geom=[f for g in groups.values() for f in g], context="FACES")
        bm.to_mesh(mesh)
        bm.free()
    path = OUT / "legends.png"
    image.resize((1024, 1024), Image.Resampling.LANCZOS).save(path)
    return verts, faces, uv, path


def attach_legends(data):
    verts, faces, uv, path = data
    mesh = D.meshes.new("Legends")
    mesh.from_pydata(verts, [], faces)
    layer = mesh.uv_layers.new(name="Atlas")
    for loop in mesh.loops:
        layer.data[loop.index].uv = uv[loop.vertex_index]
    mat = D.materials.new("Dash.Print")
    mat.use_nodes = True
    mesh.materials.append(mat)
    ob = D.objects.new("Legends", mesh)
    S.collection.objects.link(ob)
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    D.objects["Body"].select_set(True)
    bpy.context.view_layer.objects.active = D.objects["Body"]
    bpy.ops.object.join()
    return path


def reduce_model(low):
    S.frame_set(1)
    objects = list(D.collections[MODEL].all_objects)
    parts = {}
    for obj in objects:
        if obj.type != "MESH":
            continue
        key = obj.name.removesuffix(".L").removesuffix(".R")
        budget = obj.get("triangles", BUDGETS.get(key, (54, 0)))[int(low)]
        if not budget or not obj.data.polygons:
            continue
        pivot = obj.parent or obj
        name = pivot.name if pivot.name in PIVOTS else "Body"
        parts.setdefault(name, []).append(obj)
        estimate = len(obj.data.loop_triangles)
        for mod in list(obj.modifiers):
            if mod.type == "MIRROR":
                estimate *= 2
            elif mod.type == "SUBSURF" and not low:
                mod.levels = 1
                estimate *= 4
            else:
                obj.modifiers.remove(mod)
        if low and key == "Twin headlamps":
            bm = bmesh.new()
            bm.from_mesh(obj.data)
            bmesh.ops.delete(
                bm,
                geom=[
                    f
                    for f in bm.faces
                    if obj.data.materials[f.material_index].name == "Pressed optical glass"
                ],
                context="FACES",
            )
            bm.to_mesh(obj.data)
            bm.free()
        # Preserve quad strips along paint boundaries and curved intake lips.
        if (
            key
            in {
                "Front fender",
                "Door skin",
                "Haunch",
                "Crescent quarter",
                "Sundowner quarter",
                "Bow fender",
                "Concave pressing",
                "Nose sweep",
                "Door pressing",
            }
            and not low
        ):
            obj.modifiers.clear()
            continue
        if estimate > budget:
            smooth = key in {
                "Rear quarter",
                "Bodywork",
                "Greenhouse",
                "Hemmed skin",
                "Bonnet outer",
                "Drop glass",
                "Windscreen",
                "Quarter glass",
                "Backlight",
            }
            if smooth:
                reference = obj.copy()
                S.collection.objects.link(reference)
            mod = obj.modifiers.new("Game budget", "DECIMATE")
            mod.ratio = budget / estimate
            mod.use_collapse_triangulate = True
            if smooth:
                transfer = obj.modifiers.new("Preserve highlights", "DATA_TRANSFER")
                transfer.object = reference
                transfer.use_loop_data = True
                transfer.data_types_loops = {"CUSTOM_NORMAL"}
                transfer.loop_mapping = "POLYINTERP_NEAREST"
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    result = []
    bpy.ops.object.select_all(action="DESELECT")
    for name, group in parts.items():
        pivot = D.objects.get(name)
        origin = pivot.matrix_world.translation.copy() if pivot else Vector()
        chunks = []
        for source in group:
            mesh = D.meshes.new_from_object(source.evaluated_get(graph))
            if not mesh.polygons:
                continue
            print("Piece", source.name, len(mesh.loop_triangles))
            mesh.transform(Matrix.Translation(-origin) @ source.matrix_world)
            if low and source.name.startswith("Side graphics"):
                # Offset the livery to clear the simplified door curvature.
                mesh.transform(Matrix.Translation((math.copysign(0.010, origin.x), 0, 0)))
            if not mesh.uv_layers:
                mesh.uv_layers.new()
            mesh.uv_layers.active.name = "Source"
            part = D.objects.new("Export", mesh)
            S.collection.objects.link(part)
            part.select_set(True)
            chunks.append(part)
        if not chunks:
            continue
        bpy.context.view_layer.objects.active = chunks[0]
        if len(chunks) > 1:
            bpy.ops.object.join()
        ob = chunks[0]
        ob.location = origin
        if pivot:
            pivot.name = "Author " + name
            ob.rotation_mode = "QUATERNION"
            ob.animation_data_create().action = pivot.animation_data.action
            ob.animation_data.action_slot = pivot.animation_data.action_slot
        ob.name = name
        ob.data.name = name
        ob.data.validate()
        print("Group", name, len(ob.data.loop_triangles), flush=True)
        bpy.ops.object.material_slot_remove_unused()
        ob.select_set(False)
        result.append(ob)
    for ob in list(S.objects):
        if ob not in result:
            D.objects.remove(ob, do_unlink=True)
    S.frame_set(1)
    bpy.context.view_layer.objects.active = result[0]
    for ob in result:
        ob.select_set(True)
    print("Total", sum(len(o.data.loop_triangles) for o in result), flush=True)
    return result


def export(objects, low, images):
    import json, struct

    path = OUT / (MODEL.lower() + ("-lod.glb" if low else ".glb"))
    # Export factors separately so tiny surfaces are stable below one texel.
    settings = {}
    patterned = set()
    for m in {m for o in objects for m in o.data.materials}:
        bs = m.node_tree.nodes["Principled BSDF"].inputs
        color = list(bs["Base Color"].default_value)
        alpha = bs["Alpha"].default_value
        if m.name in ("Pressed optical glass", "Smoked tail cover"):
            m.name = "Glass." + m.name
        if m.name == "Side glass laminate":
            m.name = "Glass.Side"
        if m.name == "Diode lens":
            m.name = "Tail.Diodes"
        if m.name == "Amber moulded lens":
            bs["Emission Color"].default_value = (1, 0.23, 0.014, 1)
        if low and m.name.startswith("Glass"):
            m.name = "Opaque " + m.name
            alpha = 1.0
        if not low and bs["Base Color"].is_linked:
            patterned.add(m.name)
            color = [1.0, 1.0, 1.0, 1.0]
        color[3] = alpha
        settings[m.name] = (
            color,
            bs["Roughness"].default_value,
            bs["Metallic"].default_value,
            list(bs["Emission Color"].default_value)[:3],
            bs["Emission Strength"].default_value,
        )
        m.node_tree.nodes.clear()
        shader = m.node_tree.nodes.new("ShaderNodeBsdfPrincipled")
        output = m.node_tree.nodes.new("ShaderNodeOutputMaterial")
        m.node_tree.links.new(shader.outputs[0], output.inputs[0])
    for ob in objects:
        layers = ob.data.uv_layers
        if "Atlas" in layers:
            layers.remove(layers["Source"])
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        export_format="GLB",
        use_selection=True,
        export_animation_mode="SCENE",
        export_tangents=not low,
        export_image_format="NONE",
        export_force_sampling=True,
        export_yup=True,
        export_frame_range=True,
    )
    raw = path.read_bytes()
    size = struct.unpack_from("<I", raw, 12)[0]
    doc = json.loads(raw[20 : 20 + size])
    buf = bytearray(raw[28 + size :])
    for image in images:
        data = image.read_bytes()
        view = len(doc["bufferViews"])
        doc["bufferViews"].append(dict(buffer=0, byteOffset=len(buf), byteLength=len(data)))
        buf.extend(data)
        buf.extend(bytes(-len(buf) % 4))
        doc.setdefault("textures", []).append(dict(source=len(doc.setdefault("images", []))))
        doc["images"].append(dict(bufferView=view, mimeType="image/png"))
    for material in doc["materials"]:
        color, r, m, emit, strength = settings[material["name"]]
        p = material["pbrMetallicRoughness"] = dict(
            baseColorFactor=color, metallicFactor=m, roughnessFactor=r
        )
        material["doubleSided"] = True
        if color[3] < 1:
            material["alphaMode"] = "BLEND"
        if strength:
            material["emissiveFactor"] = emit
            material["extensions"] = {
                "KHR_materials_emissive_strength": dict(emissiveStrength=strength)
            }
        if material["name"] == "Dash.Print":
            material.update(
                alphaMode="MASK",
                alphaCutoff=0.35,
                emissiveFactor=[1.0, 1.0, 1.0],
                emissiveTexture={"index": 3},
            )
            p.update(
                baseColorTexture={"index": 3},
                baseColorFactor=[0.6, 0.6, 0.6, 1],
                metallicFactor=0.0,
                roughnessFactor=0.8,
            )
        elif images:
            if material["name"] in patterned:
                p["baseColorTexture"] = {"index": 0}
            material["normalTexture"] = {"index": 1}
            p["metallicRoughnessTexture"] = material["occlusionTexture"] = {"index": 2}
    doc.setdefault("extensionsUsed", []).append("KHR_materials_emissive_strength")
    doc["buffers"][0]["byteLength"] = len(buf)
    helpers = runpy.run_path(str(ROOT / "art/headlights.py"))
    helpers["save"](path, doc, struct.pack("<I4s", len(buf), b"BIN\0") + buf)
    if not low:
        runpy.run_path(str(ROOT / "art/tangents.py"))["complete_tangents"](path)
    helpers["add_headlights"](path)
    print("Exported", path)


def bake(objects):
    import numpy as np
    from PIL import Image

    size = 2048
    S.render.engine = "CYCLES"
    S.cycles.samples = 6
    S.world = D.worlds.new("Occlusion")
    S.world.light_settings.distance = 0.19
    S.render.bake.margin_type = "EXTEND"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    if "OPTIX" in [d[0] for d in prefs.get_device_types(bpy.context)]:
        prefs.compute_device_type = "OPTIX"
        prefs.get_devices()
        for dev in prefs.devices:
            dev.use = dev.type == "OPTIX"
        if any(d.use for d in prefs.devices):
            S.cycles.device = "GPU"
    for ob in objects:
        layers = ob.data.uv_layers
        layer = layers.new(name="Atlas", do_init=False)
        layers.active = layer
        layer.active_render = True
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.quads_convert_to_tris(quad_method="BEAUTY", ngon_method="BEAUTY")
    bpy.ops.uv.smart_project(
        angle_limit=math.radians(58), margin_method="ADD", island_margin=0.011, area_weight=0.5
    )
    bpy.ops.object.mode_set(mode="OBJECT")
    print("Unwrapped", flush=True)
    # Keep author UVs for reading the packed procedural materials while
    # writing all maps into one non-overlapping set of charts.
    target = D.images.new("Bake", width=size, height=size, alpha=False, float_buffer=True)
    target.colorspace_settings.name = "Non-Color"
    materials = {m for o in objects for m in o.data.materials}
    for mat in materials:
        nodes = mat.node_tree.nodes
        links = mat.node_tree.links
        source = nodes.new("ShaderNodeUVMap")
        source.uv_map = "Source"
        for node in list(nodes):
            if node.type == "TEX_IMAGE" and not node.inputs[0].is_linked:
                links.new(source.outputs[0], node.inputs[0])
            if node.type == "TEX_COORD":
                for link in list(node.outputs["UV"].links):
                    links.new(source.outputs[0], link.to_socket)
        node = nodes.new("ShaderNodeTexImage")
        node.image = target
        nodes.active = node
    bpy.ops.object.duplicate()
    bpy.ops.object.join()
    for obj in objects:
        obj.hide_render = True

    def render(mode):
        bpy.ops.object.bake(type=mode, margin=5, use_clear=True, uv_layer="Atlas")
        pixels = np.empty((size, size, 4), dtype="f")
        target.pixels.foreach_get(pixels.ravel())
        print("Bake", mode, pixels.mean(), flush=True)
        return pixels[::-1, :, :3].copy()

    def write(name, values):
        path = OUT / (name + ".png")
        Image.fromarray(np.round(np.clip(values, 0, 1) * 255).astype("uint8")).save(
            path, compress_level=4
        )
        return path

    ao = render("AO")[:, :, 0]
    normals = render("NORMAL")
    for m in materials:
        nodes = m.node_tree.nodes
        links = m.node_tree.links
        active = nodes.active
        base = nodes["Principled BSDF"].inputs["Base Color"]
        color = nodes.new("ShaderNodeEmission")
        if base.is_linked:
            links.new(base.links[0].from_socket, color.inputs["Color"])
        else:
            color.inputs["Color"].default_value = (0.025, 0.025, 0.025, 1)
        links.new(color.outputs[0], next(n for n in nodes if n.type == "OUTPUT_MATERIAL").inputs[0])
        nodes.active = active
    albedo = render("EMIT")
    # Roughness variation in the clearcoat is relative to the material factor.
    for m in materials:
        nodes = m.node_tree.nodes
        links = m.node_tree.links
        active = nodes.active
        rough = nodes["Principled BSDF"].inputs["Roughness"]
        shader = next(n for n in nodes if n.type == "OUTPUT_MATERIAL").inputs[0].links[0].from_node
        color = shader.inputs["Color"]
        for link in list(color.links):
            links.remove(link)
        color.default_value = (1, 1, 1, 1)
        if rough.is_linked:
            scale = nodes.new("ShaderNodeMath")
            scale.operation = "DIVIDE"
            links.new(rough.links[0].from_socket, scale.inputs[0])
            scale.inputs[1].default_value = max(rough.default_value, 0.05)
            links.new(scale.outputs[0], color)
        nodes.active = active
    rough = render("EMIT")[:, :, 0]
    D.objects.remove(bpy.context.object, do_unlink=True)
    for obj in objects:
        obj.hide_render = False
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    # Default to neutral factors outside the padded islands.
    blank = rough < 0.001
    normals[blank] = (0.5, 0.5, 1)
    albedo[blank] = 0.025
    rough[blank] = 1
    ao[blank] = 1
    orm = np.stack([0.42 + 0.58 * ao, rough, np.ones_like(rough)], axis=2)
    srgb = np.where(
        albedo <= 0.0031308, 12.92 * albedo, 1.055 * np.maximum(0, albedo) ** (1 / 2.4) - 0.055
    )
    return [write("albedo", srgb), write("normal", normals), write("orm", orm)]


args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
if not bpy.app.background or args not in (["high"], ["low"]):
    raise SystemExit("Run blender -b art/Fastback.blend -Y -P art/export_car.py -- high or low")
MODEL = Path(D.filepath).stem
low = args[0] == "low"
S.frame_end = 113
labels = None if low else legends()
objects = reduce_model(low)
images = []
if not low:
    images = bake(objects)
    images.append(attach_legends(labels))
    for ob in objects:
        ob.select_set(True)
export(objects, low, images)
