"""Non-destructive Cycles lighting and camera rig for the editable master.
blender -b art/Fastback.blend -P art/studio.py -- rear front open inside
Use -- quick rear for a lighting check. Outputs are under target/studio.
"""

import bpy
import sys
from pathlib import Path
from mathutils import Vector
from math import sin, cos, pi, atan2, radians

output = Path(__file__).resolve().parents[1] / "target" / "studio"
output.mkdir(parents=True, exist_ok=True)
args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
quick = "quick" in args
s = bpy.context.scene
for ob in list(s.objects):
    if ob.type in ("LIGHT", "CAMERA") or ob.name.startswith("Plane"):
        bpy.data.objects.remove(ob, do_unlink=True)

s.render.engine = "CYCLES"
s.render.resolution_percentage = 100
s.render.image_settings.file_format = "PNG"
s.render.image_settings.color_mode = "RGB"
s.render.image_settings.color_depth = "8"
s.render.film_transparent = False
s.cycles.samples = 10 if quick else 128
s.cycles.use_adaptive_sampling = True
s.cycles.adaptive_threshold = 0.014
s.cycles.use_denoising = True
s.cycles.max_bounces = 9
s.cycles.glossy_bounces = 6
s.cycles.transparent_max_bounces = 12
s.cycles.sample_clamp_indirect = 5.0
s.cycles.device = "CPU"
try:
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"
    prefs.get_devices()
    for dev in prefs.devices:
        dev.use = dev.type == "OPTIX"
    if any(d.use for d in prefs.devices):
        s.cycles.device = "GPU"
except (TypeError, AttributeError, RuntimeError) as err:
    print(err)
s.world = bpy.data.worlds.new("Night studio")
s.world.color = (0.045, 0.052, 0.085)
s.view_settings.view_transform = "AgX"
s.view_settings.look = "AgX - Medium High Contrast"
s.view_settings.exposure = -0.53
s.render.use_persistent_data = True


def point(obj, target):
    obj.rotation_euler = (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()


def softbox(name, pos, target, energy, size, color, roll=0):
    data = bpy.data.lights.new(name, "AREA")
    data.energy = energy
    data.color = color
    data.shape = "RECTANGLE"
    data.size, data.size_y = size
    ob = bpy.data.objects.new(name, data)
    s.collection.objects.link(ob)
    ob.location = pos
    point(ob, target)
    ob.rotation_euler.rotate_axis("Z", roll)
    return ob


# Seamless photographic cove. Grey graphite satin floor with low contrast
# microtexture and a curved sweep to keep the horizon out of rear shots.
path = [(-30, -0.57), (6, -0.57)]
for i in range(1, 41):
    t = i * pi / 80
    path.append((6 + 3 * sin(t), 2.43 - 3 * cos(t)))
path.append((9, 18))
axis = Vector((-0.78, -0.626, 0)).normalized()
side = Vector((axis.y, -axis.x, 0))
verts = [axis * r + side * u + Vector((0, 0, z)) for r, z in path for u in [-34, 34]]
mesh = bpy.data.meshes.new("Sweep")
mesh.from_pydata(verts, [], [(i, i + 1, i + 3, i + 2) for i in range(0, len(verts) - 2, 2)])
for poly in mesh.polygons:
    poly.use_smooth = True
stage = bpy.data.objects.new("Graphite cove", mesh)
s.collection.objects.link(stage)
mat = bpy.data.materials.new("Brushed basalt")
mat.use_nodes = True
nodes = mat.node_tree.nodes
links = mat.node_tree.links
shader = nodes.get("Principled BSDF")
shader.inputs["Base Color"].default_value = (0.041, 0.047, 0.067, 1)
shader.inputs["Roughness"].default_value = 0.26
shader.inputs["Metallic"].default_value = 0.36
tex = nodes.new("ShaderNodeTexCoord")
noise = nodes.new("ShaderNodeTexNoise")
noise.inputs["Scale"].default_value = 175.0
noise.inputs["Detail"].default_value = 2
links.new(tex.outputs["Object"], noise.inputs["Vector"])
bump = nodes.new("ShaderNodeBump")
bump.inputs["Strength"].default_value = 0.09
bump.inputs["Distance"].default_value = 0.0013
links.new(noise.outputs["Fac"], bump.inputs["Height"])
links.new(bump.outputs["Normal"], shader.inputs["Normal"])
mesh.materials.append(mat)
white = (0.89, 0.94, 1.0)
softbox("Ceiling silk", (0.6, 0.2, 5.1), (0, 0, 0), 505, (7.2, 3.9), white, pi / 2)
softbox("Key strip", (3.1, 0.2, 2.65), (0, 0, 0.0), 386, (7.1, 0.32), (0.78, 0.88, 1.0))
softbox("Shoulder rim", (-3.3, -0.25, 2.7), (0, 0, 0), 834, (6.9, 0.24), (0.68, 0.8, 1.0))
softbox("Aft reflector", (0.0, 4.85, 1.03), (0, 0.4, 0.08), 245, (4.0, 0.77), (1.0, 0.8, 0.78))
softbox("Hood strip", (0.8, -4.2, 1.8), (0, -1.0, 0.35), 482, (5.0, 0.35), white)
softbox("Wheelhouse edge", (3.6, -2.4, 0.75), (0, 0, 0.1), 95, (0.21, 2.2), (0.56, 0.64, 1.0))
softbox("Rim kick", (-2.0, 2.45, 0.9), (0, 1.0, 0.0), 121, (0.17, 2.2), (0.96, 0.24, 0.36))
softbox("Cove wash", (-3.0, -3.0, 1.7), (-6.8, -5.5, 1.1), 1085, (4.8, 1.2), (0.55, 0.7, 1.0))
softbox("Levitators", (0, 0, -0.434), (0, 0, -1), 19, (1.62, 3.7), (0.02, 0.77, 1.0))
cabin = softbox("Cabin silk", (-1.35, 0.25, 1.85), (-0.17, -0.37, 0.26), 70, (1.55, 1.55), white)
cam = bpy.data.objects.new("Product camera", bpy.data.cameras.new("Prime lens"))
s.collection.objects.link(cam)
s.camera = cam
cam.data.clip_start = 0.012
cam.data.clip_end = 180
cam.data.sensor_width = 36.0
shots = {
    "bow": ((-4.85, -7.5, 0.93), (0, -0.24, 0.14), 54, 1),
    "lamp": ((3.6, -3.5, 0.49), (0, -1.72, 0.085), 63, 42),
    "radio": ((-0.05, 0.16, 0.46), (0.015, -0.439, 0.255), 35, 1),
    "match": ((-7.7, 11.5, 1.32), (0.23, 0.0, 0.14), 91, 1),
    "rear": ((5.85, 6.2, 1.47), (-0.275, 0.245, 0.11), 49, 1),
    "front": ((-5.35, -6.7, 1.42), (0.1, -0.075, 0.15), 40, 42),
    "open": ((-5.45, 5.48, 3.24), (0, 0, 0.12), 42, 48),
    "inside": ((-1.64, 0.43, 0.67), (-0.06, -0.26, 0.182), 30, 45),
    "pilot": ((-0.43, -0.03, 0.56), (-0.245, -0.63, 0.306), 17, 1),
    "profile": ((10.2, 0.1, 0.88), (0, 0, 0.075), 61, 1),
    "detail": ((1.71, 3.6, 0.37), (0.57, 2.23, 0.1), 46, 1),
}
# Match the game reference lenses using Blender's horizontal sensor fit.
reference = {
    "ref-rear": (1774, 580, 38.87, 1.65, 18.14, 338.3, 969, 284),
    "ref-side": (973, 307, 88.54, 0.30, 24.0, 177.4, 491, 165),
    "ref-front": (801, 307, 154.06, 2.18, 11.76, 177.0, 382, 152),
}
for label, (w, h, az, el, d, scale, cx, cy) in reference.items():
    r = d * cos(radians(el))
    pos = (-r * sin(radians(az)), r * cos(radians(az)), d * sin(radians(el)))
    shots[label] = (pos, (0, 0, 0), 36.0 * d * scale / w, 1)
for label in [a for a in args if a in shots] or ["rear", "open", "inside"]:
    pos, target, lens, frame = shots[label]
    s.frame_set(frame)
    stage.rotation_euler.z = atan2(-pos[1], -pos[0]) + 2.465
    cabin.data.energy = 170 if label in ("pilot", "inside", "radio", "open") else 16
    cam.location = pos
    point(cam, target)
    cam.data.lens = lens
    cam.data.dof.use_dof = True
    cam.data.dof.aperture_fstop = 6.3 if label in ("inside", "detail") else 10.0
    cam.data.dof.focus_distance = (cam.location - Vector(target)).length
    s.render.resolution_x = 928 if quick else 2560
    s.render.resolution_y = 522 if quick else 1440
    cam.data.shift_x = cam.data.shift_y = 0
    raised = []
    if label in reference:
        w, h, _, _, _, _, cx, cy = reference[label]
        cam.data.shift_x = (w / 2 - cx) / w
        cam.data.shift_y = (cy - h / 2) / w
        cam.data.dof.use_dof = False
        s.render.resolution_x, s.render.resolution_y = w, h
        if label == "ref-front":
            for side in ("L", "R"):
                lamp = bpy.data.objects["Lamp." + side]
                raised.append(lamp)
                lamp.delta_rotation_quaternion = (cos(radians(14)), -sin(radians(14)), 0, 0)
    s.render.filepath = str(output / (("proof-" if quick else "") + label + ".png"))
    bpy.ops.render.render(write_still=True)
    for lamp in raised:
        lamp.delta_rotation_quaternion = (1, 0, 0, 0)
