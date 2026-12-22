# Angle split charts, short-range ambient occlusion, weave, leather, brushed alloy, flake clearcoat.
import numpy as np
from PIL import Image, ImageDraw
import scipy.ndimage as ndi

N = 2048 if game else 3072
variant = "game" if game else "master"
scene.render.engine = "CYCLES"
scene.cycles.samples = 8
scene.world = bpy.data.worlds.new("AO")
scene.world.light_settings.distance = 0.23
scene.render.bake.margin = 6
scene.render.bake.margin_type = "EXTEND"
try:
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"
    prefs.get_devices()
    for device in prefs.devices:
        device.use = device.type == "OPTIX"
    if any(d.use for d in prefs.devices):
        scene.cycles.device = "GPU"
except Exception:
    pass
bpy.ops.object.mode_set(mode="EDIT")
bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.uv.smart_project(
    angle_limit=radians(57), margin_method="ADD", island_margin=0.014, area_weight=0.5
)
bpy.ops.object.mode_set(mode="OBJECT")
# Bake only still geometry as occluders at rest, blended windows transmit.
ao = bpy.data.images.new("AO-Bake", width=N, height=N, alpha=False, float_buffer=True)
ao.colorspace_settings.name = "Non-Color"
mats = list(bpy.data.materials)
for m in mats:
    nodes = m.node_tree.nodes
    node = nodes.new("ShaderNodeTexImage")
    node.image = ao
    node.name = "AO BAKER"
    nodes.active = node
cache = out / (variant + "-ao.npy")
if "cached" not in args or not cache.exists():
    bpy.ops.object.duplicate()
    bpy.ops.object.join()
    occluder = bpy.context.object
    for ob in objects:
        ob.hide_render = True
    bpy.ops.object.bake(type="AO", margin=6, use_clear=True)
    for ob in objects:
        ob.hide_render = False
    bpy.data.objects.remove(occluder, do_unlink=True)
    for ob in objects:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    data = np.empty((N, N, 4), dtype="f")
    ao.pixels.foreach_get(data.ravel())
    shade = np.ascontiguousarray(data[::-1, :, 0])
    np.save(cache, shade)
    del data
else:
    shade = np.load(cache)
for m in mats:
    m.node_tree.nodes.remove(m.node_tree.nodes["AO BAKER"])
bpy.data.images.remove(ao)
print("Occlusion cache", shade.mean(), flush=True)
# Derive surface-specific maps in chart space, filtering the bake and padding islands.
ids = Image.new("L", (N, N), 0)
draw = ImageDraw.Draw(ids)
for o in objects:
    meshdata = o.data
    uv = meshdata.uv_layers.active.data
    for f in meshdata.polygons:
        pts = [(uv[j].uv.x * N, (1 - uv[j].uv.y) * N) for j in f.loop_indices]
        draw.polygon(pts, mats.index(meshdata.materials[f.material_index]) + 1)
label = np.asarray(ids)
print("Coverage", np.mean(label > 0), flush=True)
dilate = ndi.distance_transform_edt(label == 0, return_distances=False, return_indices=True)
label = label[tuple(dilate)]
del dilate
rng = np.random.default_rng(107)


def noise():
    return rng.standard_normal((N, N), dtype="f")


def normalized(z):
    return z / (np.std(z) + 1e-5)


grain = noise()
soft = normalized(ndi.gaussian_filter(noise(), 2.2))
brush = normalized(ndi.gaussian_filter(noise(), (0.43, 8.0)))
y, x = np.ogrid[:N, :N]
x = x.astype("f")
y = y.astype("f")
weave = (np.sin((x + y) * 1.53) * np.cos((x - y) * 0.79)).astype("f")
across = (np.abs((x + 2) % 7 - 3.5) < 0.72) & (np.abs((y + 2) % 7 - 3.5) < 0.72)
color = np.ones((N, N), dtype="f")
rough = np.ones((N, N), dtype="f")
metalness = np.ones((N, N), dtype="f")
relief = np.zeros((N, N), dtype="f")
for index, m in enumerate(mats):
    mask = label == index + 1
    if not mask.any():
        continue
    g = grain[mask]
    b = brush[mask]
    q = soft[mask]
    w = weave[mask]
    if m.name.startswith("Paint"):
        color[mask] = 0.978 + 0.008 * g + 0.004 * q + 0.021 * (g > 1.3)
        rough[mask] = 0.95 + 0.024 * g + 0.013 * q
        metalness[mask] = 0.972 + 0.013 * g
        relief[mask] = 0.002 * q + 0.0014 * g
    elif m == carbon:
        color[mask] = 0.77 + 0.28 * w + 0.021 * g
        rough[mask] = 0.79 + 0.17 * w
        relief[mask] = 0.053 * w + 0.003 * g
    elif m in (seat, trim, accent, leather, keymat):
        dots = across[mask] if m == seat else 0
        color[mask] = 0.927 + 0.057 * g + 0.037 * q - 0.36 * dots
        rough[mask] = 0.899 + 0.058 * g
        relief[mask] = 0.067 * g + 0.079 * q - 0.146 * dots
        if m in (leather, keymat):
            relief[mask] *= 0.43
    elif m.name.startswith("Alloy"):
        color[mask] = 0.92 + 0.06 * b
        rough[mask] = 0.81 + 0.108 * b
        relief[mask] = 0.024 * b
    elif m == black:
        relief[mask] = 0.023 * g
        color[mask] = 0.93 + 0.03 * g
        rough[mask] = 0.91 + 0.04 * q


def write(name, array, space):
    path = out / (variant + "-" + name + ".png")
    Image.fromarray((array.clip(0, 1) * 255 + 0.5).astype("uint8")).save(path, compress_level=4)
    image = bpy.data.images.load(str(path))
    image.colorspace_settings.name = space
    image.pack()
    return image


exec((root / "art" / "seams.py").read_text())
base_map = write("Albedo", np.stack([color, color, color], axis=-1), "sRGB")
ao_channel = 0.46 + 0.54 * ndi.gaussian_filter(shade, 0.8)
orm_map = write("ORM", np.stack([ao_channel, rough, metalness], axis=-1), "Non-Color")
dy, dx = np.gradient(relief)
norm = np.stack([-dx, dy, np.ones_like(dx)], axis=-1)
norm /= np.linalg.norm(norm, axis=-1)[..., None]
normal_map = write("Normal", norm * 0.5 + 0.5, "Non-Color")
group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
group.interface.new_socket(name="Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
for m in mats:
    nt = m.node_tree
    nodes = nt.nodes
    link = nt.links.new
    bs = nodes.get("Principled BSDF")
    if not bs or m == glass or bs.inputs["Emission Strength"].default_value > 0:
        continue

    def new(kind, x, y):
        n = nodes.new("ShaderNode" + kind)
        n.location = (x, y)
        return n

    def texture(image, y):
        n = new("TexImage", -1220, y)
        n.image = image
        return n.outputs["Color"]

    albedo = texture(base_map, 280)
    mult = new("Mix", -530, 310)
    mult.data_type = "RGBA"
    mult.blend_type = "MULTIPLY"
    mult.inputs[0].default_value = 1.0
    mult.inputs[7].default_value = bs.inputs["Base Color"].default_value
    link(albedo, mult.inputs[6])
    link(mult.outputs[2], bs.inputs["Base Color"])
    orm = new("SeparateColor", -820, -80)
    link(texture(orm_map, -60), orm.inputs[0])
    occl = new("Group", -530, -310)
    occl.node_tree = group
    link(orm.outputs[0], occl.inputs["Occlusion"])
    for j, key in [(1, "Roughness"), (2, "Metallic")]:
        n = new("Math", -550, 105 - 189 * (j - 1))
        n.operation = "MULTIPLY"
        n.inputs[1].default_value = bs.inputs[key].default_value
        link(orm.outputs[j], n.inputs[0])
        link(n.outputs[0], bs.inputs[key])
    normal_node = new("NormalMap", -530, -490)
    link(texture(normal_map, -425), normal_node.inputs["Color"])
    link(normal_node.outputs[0], bs.inputs["Normal"])
