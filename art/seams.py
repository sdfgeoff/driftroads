"""Project upholstery seams onto unwrapped faces, including moving assemblies."""

from mathutils.bvhtree import BVHTree
from mathutils.geometry import barycentric_transform


def seam_mask():
    # Sample in metres, then map each point separately. A seam crossing a UV
    # boundary must never draw a long line through unrelated atlas islands.
    mask = Image.new("L", (N, N), 0)
    pen = ImageDraw.Draw(mask)
    for ob in objects:
        paths = [path for owner, path in seams if owner == ob.name]
        if not paths:
            continue
        data = ob.data
        triangles = [
            tri
            for tri in data.loop_triangles
            if data.materials[tri.material_index] in (trim, leather, seat, accent)
        ]
        if not triangles:
            continue
        coords = [v.co for v in data.vertices]
        tree = BVHTree.FromPolygons(coords, [tri.vertices[:] for tri in triangles], all_triangles=True)
        uvs = data.uv_layers.active.data
        for path in paths:
            distance = 0.0
            for a, b in zip(path, path[1:]):
                length = (b - a).length
                steps = max(1, round(length / 0.001))
                for j in range(steps):
                    if (distance + length * j / steps) % 0.019 > 0.011:
                        continue
                    pos = V(to_bl(mix(a, b, j / steps))) - ob.location
                    point, _, i, _ = tree.find_nearest(pos, 0.012)
                    if i is None:
                        continue
                    tri = triangles[i]
                    u, v, _ = barycentric_transform(
                        point,
                        *(coords[k] for k in tri.vertices),
                        *(uvs[k].uv.to_3d() for k in tri.loops),
                    )
                    pen.point((u * N, (1 - v) * N), 255)
                distance += length
    result = np.asarray(mask).astype("f") / 255.0
    print("Seam texels", np.count_nonzero(result), flush=True)
    assert result.any()
    return result


stitches = ndi.gaussian_filter(seam_mask(), 0.42)
stitches *= np.isin(label, [mats.index(m) + 1 for m in (trim, leather, seat, accent)])
color *= 1.0 - 0.68 * stitches
rough *= 1.0 - 0.39 * stitches
relief += 0.65 * stitches
