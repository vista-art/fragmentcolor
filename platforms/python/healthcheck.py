import inspect
import os
import pickle
import platform
import importlib
from pathlib import Path
import numpy as np
import fragmentcolor
from fragmentcolor import (
    BindingError,
    Camera,
    CameraError,
    CompareFunction,
    DeviceError,
    EntryError,
    ErrorKind,
    FeatureError,
    FragmentColorError,
    Instance,
    InvalidInputError,
    Light,
    LightError,
    LightKind,
    LimitError,
    LogLevel,
    MalformedImageError,
    MaterialError,
    MaterialMap,
    Mesh,
    OccludedSurfaceError,
    Mipmap,
    Model,
    Pass,
    PbrMaterial,
    Renderer,
    SamplerInfo,
    SamplerOptions,
    Scene,
    SceneLoadError,
    ScreenRegion,
    Shader,
    Size,
    TextureFormat,
    TextureUsage,
    Quad,
    ToonMaterial,
    UnlitMaterial,
    UnsupportedMipmapFormatError,
    Vertex,
    WindowTarget,
)
from platforms.python.examples.main import run_all, take_gpu_errors

# Debug diagnostics for CI
if os.environ.get("FC_HEALTHCHECK_VERBOSE") == "1":
    fc = importlib.import_module("fragmentcolor")
    try:
        print(f"fragmentcolor module path: {fc.__file__}")
    except Exception:
        pass
    print(f"platform: {platform.platform()}")


SET_VALUES_SHADER = """
struct Light { color: vec4<f32>, power: f32 };
struct Particles { items: array<vec4<f32>, 2> };
@group(0) @binding(0) var<uniform> count: u32;
@group(0) @binding(1) var<uniform> cell: vec2<i32>;
@group(0) @binding(2) var<uniform> rot: mat2x2<f32>;
@group(0) @binding(3) var<uniform> light: Light;
@group(0) @binding(4) var<uniform> offset: vec2<f32>;
@group(0) @binding(5) var<storage, read> particles: Particles;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn main() -> @location(0) vec4<f32> {
  let x = f32(count) + f32(cell.x) + rot[0].x + light.power + offset.x + particles.items[0].x;
  return vec4f(x, 0., 0., 1.);
}
"""


def check_shader_set_values():
    """Shader.set shapes plain Python values to each uniform's declared WGSL type."""
    shader = Shader(SET_VALUES_SHADER)

    def rejects(label, key, value):
        try:
            shader.set(key, value)
        except Exception as e:
            print(f"shader.set rejected {label}: {e}")
            return
        raise AssertionError(f"shader.set({key!r}, {label}) should raise")

    shader.set("count", 3)
    assert shader.get("count") == 3
    shader.set("cell", [2, -1])
    assert list(shader.get("cell")) == [2, -1]
    shader.set("rot", [1.0, 2.0, 3.0, 4.0])
    assert list(shader.get("rot")) == [1.0, 2.0, 3.0, 4.0]
    shader.set("offset", np.array([5, 6], dtype=np.int32))
    assert list(shader.get("offset")) == [5.0, 6.0]

    rejects("three numbers for a vec2", "offset", [1.0, 2.0, 3.0])
    assert list(shader.get("offset")) == [5.0, 6.0]
    rejects("3.5 for a u32", "count", 3.5)
    rejects("-1 for a u32", "count", -1)
    rejects("6 bytes for a vec2", "offset", bytes(6))
    shader.set("offset", np.array([7, 8], dtype=np.float32).tobytes())
    assert list(shader.get("offset")) == [7.0, 8.0]

    blob = bytes(range(32))
    shader.set("particles", blob)
    assert shader.get("particles") == blob
    shader.set("particles", bytearray(32))
    assert shader.get("particles") == bytes(32)
    shader.set("particles", memoryview(blob))
    assert shader.get("particles") == blob

    shader.set("light.power", 0.5)
    light = shader.get("light")
    assert isinstance(light, bytes) and len(light) == 32
    assert np.frombuffer(light[16:20], dtype=np.float32)[0] == 0.5
    print("Shader.set shaped every value to its declared type")


def check_sampler_options(texture):
    """SamplerOptions builds from keywords, keeps the Rust defaults, and reads back."""
    defaults = SamplerOptions()
    assert (defaults.repeat_x, defaults.repeat_y, defaults.smooth) == (False, False, True)
    assert defaults.compare is None

    opts = SamplerOptions(repeat_x=True, compare=CompareFunction.LessEqual)
    assert opts.repeat_x and not opts.repeat_y and opts.smooth
    assert opts.compare == CompareFunction.LessEqual
    opts.smooth = False
    opts.compare = None
    assert not opts.smooth and opts.compare is None
    # A value of the wrong type raises and keeps the old one, as JavaScript's setters do.
    for field, value in (("repeat_x", 1), ("smooth", "yes"), ("compare", "less")):
        try:
            setattr(opts, field, value)
        except TypeError:
            pass
        else:
            raise AssertionError(f"SamplerOptions.{field} = {value!r} should raise TypeError")
    assert opts.repeat_x and not opts.smooth and opts.compare is None
    texture.set_sampler_options(opts)
    print("SamplerOptions and CompareFunction build from Python")


def check_size(renderer, texture):
    """Size reads its fields, and every Size parameter takes a Size back."""
    assert (texture.size().width, texture.size().height) == (2, 2)
    target = renderer.create_texture_target([16, 8])
    size = target.size()
    assert isinstance(size, Size)
    assert (size.width, size.height, size.depth) == (16, 8, None)
    size.width = 32
    target.resize(size)
    assert (target.size().width, target.size().height) == (32, 8)
    # A size's fields come in any mapping, as the stub's Mapping hint says.
    import collections
    import types
    for fields in ({"width": 8, "height": 4}, collections.UserDict(width=8, height=4),
                   types.MappingProxyType({"width": 8, "height": 4, "depth": 1})):
        target.resize(fields)
        assert (target.size().width, target.size().height) == (8, 4), f"{type(fields).__name__} size"
    print("Size reads its fields and passes back in")


LOAD_TEXELS_SHADER = """
@group(0) @binding(0) var tex: texture_2d<f32>;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  return textureLoad(tex, vec2<i32>(pos.xy), 0);
}
"""


def check_ndarray_layouts(renderer):
    """Texture bytes read an ndarray in row-major order, whatever its memory layout."""
    image = np.arange(2 * 3 * 4, dtype=np.uint8).reshape(2, 3, 4) * 10
    layouts = {
        "Fortran-ordered": np.asfortranarray(image),
        "flipped": image[::-1].copy()[::-1],
        "sliced": np.repeat(image, 2, axis=1)[:, ::2],
    }
    for label, array in layouts.items():
        assert not array.flags["C_CONTIGUOUS"], label
        level = Mipmap.build(array, TextureFormat.Rgba, size=[3, 2]).level(0)
        assert level == image.tobytes(), f"Mipmap.build read a {label} array out of order"

    def rendered(array):
        shader = Shader(LOAD_TEXELS_SHADER)
        shader.set("tex", renderer.create_texture(array, format=TextureFormat.Rgba))
        target = renderer.create_texture_target([3, 2])
        renderer.render(shader, target)
        return target.get_image()

    expected = rendered(image)
    for label, array in layouts.items():
        assert np.array_equal(rendered(array), expected), f"create_texture read a {label} array out of order"
    print("ndarray texture bytes read in row-major order for every layout")


EDGES_SHADER = """
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  return vec4f(select(0., 1., pos.x < 1.), select(0., 1., pos.y < 1.), 0., 1.);
}
"""


def check_image_layout(renderer):
    """get_image returns (height, width, 4) rows top to bottom, the layout create_texture reads."""
    target = renderer.create_texture_target([3, 2])
    renderer.render(Shader(EDGES_SHADER), target)
    image = target.get_image()
    assert image.shape == (2, 3, 4), f"get_image shape {image.shape}, expected (height, width, 4)"
    assert image.flags["C_CONTIGUOUS"]
    assert (image[:, 0, 0] == 255).all() and (image[:, 1:, 0] == 0).all(), "red is not the left column"
    assert (image[0, :, 1] == 255).all() and (image[1:, :, 1] == 0).all(), "green is not the top row"
    texels = target.texture().get_image()
    assert texels.shape == (2, 3, 4), f"Texture.get_image shape {texels.shape}, expected (height, width, 4)"
    assert np.array_equal(texels, image), "Texture.get_image differs from TextureTarget.get_image"

    texture = renderer.create_texture(image, format=TextureFormat.Rgba)
    assert (texture.size().width, texture.size().height) == (3, 2)
    shader = Shader(LOAD_TEXELS_SHADER)
    shader.set("tex", texture)
    copy = renderer.create_texture_target([3, 2])
    renderer.render(shader, copy)
    assert np.array_equal(copy.get_image(), image), "create_texture(get_image()) changed the image"
    print("get_image returns (height, width, 4) and round-trips through create_texture")


def check_tight_writes(renderer):
    """Texture writes take tightly packed rows at any width."""
    # 2 pixels * 4 bytes = 8 bytes per row, far from the 256 a buffer copy needs
    texture = renderer.create_texture([255] * 16, size=[2, 2])
    texture.write(bytes(16))
    texture.write(np.zeros((2, 2, 4), dtype=np.uint8))

    storage = renderer.create_storage_texture([3, 2], TextureFormat.Rgba)
    pixels = bytes(range(3 * 2 * 4))
    storage.write(pixels)
    assert bytes(storage.get_image()) == pixels, "write read rows at the wrong stride"

    # Pixels (1, 1) and (2, 1) of the 3x2 texture
    patch = bytes(range(100, 108))
    storage.write_region(patch, [1, 1, 2, 1])
    image = bytes(storage.get_image())
    assert image[16:24] == patch, "write_region read rows at the wrong stride"
    assert image[:16] == pixels[:16], "write_region wrote outside its region"
    print("Texture.write and write_region take tightly packed rows")


def check_error_types(renderer):
    """Renderer and texture errors raise FragmentColorError, as shader errors do."""
    def raises(label, call):
        try:
            call()
        except FragmentColorError as e:
            print(f"{label} raised FragmentColorError: {e}")
            return
        raise AssertionError(f"{label} should raise FragmentColorError")

    texture = renderer.create_texture([255] * 16, size=[2, 2])
    raises("Texture.write with 4 of 16 bytes", lambda: texture.write(bytes(4)))
    renderer.unregister_texture(texture.id())
    raises("a second unregister_texture", lambda: renderer.unregister_texture(texture.id()))
    # A hidden window can't be made headless, so only the class is checked.
    assert issubclass(OccludedSurfaceError, FragmentColorError)
    # A WindowTarget made by its constructor has no surface until Renderer.create_target makes one.
    unready = WindowTarget(object(), None)
    raises("WindowTarget.resize with no surface", lambda: unready.resize([4, 4]))
    # A texture target hands rendercanvas a frame in its own format, Rgba8Unorm.
    frame_format = renderer.create_texture_target([4, 4]).get_current_frame().format()
    assert frame_format == "Rgba8Unorm", frame_format

    # A pipeline the GPU refuses raises DeviceError, with its kind and the step's label.
    # The fragment stage reads @location(0), which the vertex stage never writes.
    unfed = Shader("""
struct VOut { @builtin(position) pos: vec4<f32> };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
  let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
  return VOut(vec4f(p[i], 0., 1.));
}
@fragment fn fs_main(@location(0) tint: vec4<f32>) -> @location(0) vec4<f32> { return tint; }
""")
    target = renderer.create_texture_target([8, 8])
    try:
        renderer.render(unfed, target)
    except DeviceError as e:
        assert isinstance(e, FragmentColorError)
        assert e.kind == ErrorKind.Validation, f"kind {e.kind}"
        assert e.label == "render pipeline", f"label {e.label}"
        assert str(e).startswith("Device error (validation) in 'render pipeline'"), str(e)
        assert e.detail and str(e).endswith(f": {e.detail}"), f"detail {e.detail}"
        # A worker process sends its error back pickled, its kind included.
        copy = pickle.loads(pickle.dumps(e))
        assert type(copy) is DeviceError and str(copy) == str(e), repr(copy)
        assert (copy.kind, copy.label, copy.detail) == (e.kind, e.label, e.detail)
        print(f"render of a refused pipeline raised DeviceError: {e}")
    else:
        raise AssertionError("render of a refused pipeline should raise DeviceError")


SOLID_SHADER = """
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4f(1., 0., 0., 1.); }
"""

def check_require_graph(renderer):
    """Rendering a Pass runs the passes it requires, as in every other binding."""
    side = renderer.create_texture_target([4, 4])
    color = Pass("color")
    color.add_shader(Shader(SOLID_SHADER))
    color.set_target(side)
    compose = Pass("compose")
    compose.add_shader(Shader(SOLID_SHADER))
    compose.require(color)

    renderer.render(compose, renderer.create_texture_target([4, 4]))
    pixel = side.get_image()[0, 0]
    assert list(pixel) == [255, 0, 0, 255], f"the required pass did not run, got {pixel}"

    fan_in = Pass("fan_in")
    fan_in.require([color, compose])
    for bad in ("color", [color, 3]):
        try:
            fan_in.require(bad)
        except TypeError:
            continue
        raise AssertionError(f"require({bad!r}) should raise TypeError")
    print("Pass.require runs the required passes")


def counter(name):
    """A compute shader that adds 1 to the storage root `name` each time it runs."""
    return Shader(f"""
@group(0) @binding(0) var<storage, read_write> {name}: array<u32, 1>;
@compute @workgroup_size(1)
fn cs_main() {{ {name}[0] += 1u; }}
""")


def check_pass_runs(renderer):
    """A render runs each pass once, after the passes it requires, from a list,
    a Scene or the pass itself, as in every other binding."""
    target = renderer.create_texture_target([1, 1])
    first_count = counter("first_runs")
    second_count = counter("second_runs")
    first = Pass.from_shader("first", first_count)
    second = Pass.from_shader("second", second_count)
    second.require(first)
    scene = Scene()
    scene.add_pass(first)
    scene.add_pass(second)

    def runs():
        first_runs = int.from_bytes(renderer.read_storage(first_count, "first_runs")[:4], "little")
        second_runs = int.from_bytes(renderer.read_storage(second_count, "second_runs")[:4], "little")
        return [first_runs, second_runs]

    renderer.render([first, second], target)
    assert runs() == [1, 1], f"a list ran the passes {runs()} times"
    renderer.render(scene, target)
    assert runs() == [2, 2], f"a scene ran the passes {runs()} times"
    renderer.render([second], target)
    assert runs() == [3, 3], f"a list without first ran the passes {runs()} times"
    renderer.render(second, target)
    assert runs() == [4, 4], f"a pass ran the passes {runs()} times"
    print("a render runs each pass once, after the passes it requires")


SAMPLE_SHADER = """
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var soft: sampler;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  return textureSample(source, soft, pos.xy / 8.0);
}
"""

def check_shader_refusals(renderer):
    """render refuses a shader the device can't run before any GPU work, with an exception
    class that names the kind of refusal and carries its fields as attributes."""
    target = renderer.create_texture_target([8, 8])
    far = Shader("""
@group(100) @binding(0) var<uniform> tint: vec4<f32>;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return tint; }
""")
    try:
        renderer.render(far, target)
    except LimitError as e:
        assert isinstance(e, FragmentColorError)
        assert e.limit == "max_bind_groups", f"limit {e.limit}"
        assert e.value == 101 and e.max < 101, f"value {e.value}, max {e.max}"
        assert e.item.startswith("'tint'"), f"item {e.item}"
        # A worker process sends its error back pickled, fields and all.
        copy = pickle.loads(pickle.dumps(e))
        assert type(copy) is LimitError and str(copy) == str(e), repr(copy)
        assert (copy.item, copy.limit, copy.value, copy.max) == (e.item, e.limit, e.value, e.max)
        print(f"a group past the device raised LimitError: {e}")
    else:
        raise AssertionError("a group past the device should raise LimitError")

    storage = Shader("""
@group(0) @binding(0) var img: texture_storage_2d<bgra8unorm, write>;
@compute @workgroup_size(1) fn cs_main() { textureStore(img, vec2<i32>(0), vec4<f32>(1.0)); }
""")
    try:
        renderer.render(storage, target)
    except FeatureError as e:
        assert isinstance(e, FragmentColorError)
        assert e.item == "'img' at @group(0) @binding(0)", f"item {e.item}"
        assert e.feature == "WriteOnly storage access to Bgra8Unorm", f"feature {e.feature}"
        print(f"a storage format the device lacks raised FeatureError: {e}")
    else:
        raise AssertionError("a storage format the device lacks should raise FeatureError")

    unset = Shader(SAMPLE_SHADER)
    try:
        renderer.render(unset, target)
    except BindingError as e:
        assert e.uniform == "source", f"uniform {e.uniform}"
        assert e.expected == "a texture", f"expected {e.expected}"
        assert e.found == "none, since it was never set", f"found {e.found}"
        print(f"an unset texture raised BindingError: {e}")
    else:
        raise AssertionError("an unset texture should raise BindingError")

    lone = Shader("@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }")
    try:
        renderer.render(lone, target)
    except EntryError as e:
        assert e.stage == "@vertex", f"stage {e.stage}"
        print(f"a shader without a vertex stage raised EntryError: {e}")
    else:
        raise AssertionError("a shader without a vertex stage should raise EntryError")
    assert issubclass(FeatureError, FragmentColorError)
    renderer.render(Shader(SOLID_SHADER), target)


def check_texture_atomics(renderer):
    """A compute shader counts into an R32Uint storage texture with texture atomics where the
    device has TEXTURE_ATOMIC, and render raises FeatureError, naming it, where it doesn't."""
    counts = renderer.create_storage_texture([4, 4], TextureFormat.R32Uint)
    shader = Shader("""
@group(0) @binding(0) var counts: texture_storage_2d<r32uint, atomic>;
@compute @workgroup_size(8, 8)
fn cs_main(@builtin(global_invocation_id) id: vec3<u32>) {
  textureAtomicAdd(counts, id.xy / 16u, 1u);
}
""")
    shader.set("counts", counts)
    counting = Pass.from_shader("count", shader)
    counting.set_compute_dispatch(8, 8, 1)
    target = renderer.create_texture_target([4, 4])
    try:
        renderer.render(counting, target)
    except FeatureError as e:
        assert e.item == "'counts' at @group(0) @binding(0)", f"item {e.item}"
        assert e.feature == "TEXTURE_ATOMIC for a R32Uint storage texture", f"feature {e.feature}"
        print(f"texture atomics raised FeatureError: {e}")
        return
    image = counts.get_image()
    assert image.shape == (4, 4, 4), f"shape {image.shape}"
    values = image.view(np.uint32)
    assert (values == 256).all(), f"counts {values.ravel().tolist()}"
    print("texture atomics counted 256 into each texel")


def check_external_textures(renderer):
    """A shader reads a Texture through texture_external where the device has EXTERNAL_TEXTURE,
    as Metal does, and render raises FeatureError, naming it, where it doesn't, as on Vulkan.
    The slot refuses an sRGB texture with BindingError, which names the formats it takes."""
    pixels = bytes([200, 10, 30, 255, 40, 220, 60, 255, 70, 80, 240, 255, 120, 130, 140, 255])
    shader = Shader("""
@group(0) @binding(0) var video: texture_external;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  return textureLoad(video, vec2<u32>(pos.xy));
}
""")
    shader.set("video", renderer.create_texture(pixels, size=[2, 2], format=TextureFormat.Rgba8Unorm))
    target = renderer.create_texture_target([2, 2])
    try:
        renderer.render(shader, target)
    except FeatureError as e:
        assert e.item == "'video' at @group(0) @binding(0)", f"item {e.item}"
        assert e.feature == "EXTERNAL_TEXTURE", f"feature {e.feature}"
        print(f"an external texture raised FeatureError: {e}")
        return
    image = target.get_image()
    assert image.tobytes() == pixels, f"textureLoad read {image.ravel().tolist()}"

    srgb = renderer.create_texture(pixels, size=[2, 2], format=TextureFormat.Rgba8UnormSrgb)
    shader.set("video", srgb)
    try:
        renderer.render(shader, target)
    except BindingError as e:
        assert e.uniform == "video", f"uniform {e.uniform}"
        assert e.expected == "an Rgba8Unorm, Bgra8Unorm or Rgba16Float texture", f"expected {e.expected}"
        assert e.found == "Rgba8UnormSrgb", f"found {e.found}"
    else:
        raise AssertionError("an sRGB texture in an external slot should raise BindingError")
    print("texture_external read each texel, and an sRGB texture raised BindingError")


def check_half_values(renderer):
    """f16 uniforms take plain numbers, NumPy halves included, round them to the nearest f16
    and read back as floats, and NaN, infinities and numbers past f16 raise FragmentColorError.
    render draws where the device has SHADER_F16 and raises FeatureError, naming it, where it doesn't."""
    shader = Shader("""enable f16;
struct Light { color: vec3<f16>, power: f16 };
@group(0) @binding(0) var<uniform> gain: f16;
@group(0) @binding(1) var<uniform> tint: vec4<f16>;
@group(0) @binding(2) var<uniform> light: Light;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn fs_main() -> @location(0) vec4<f32> {
  return vec4<f32>(tint * gain) + vec4<f32>(vec3<f32>(light.color) * f32(light.power), 0.0);
}
""")
    shader.set("gain", 0.1)
    assert shader.get("gain") == 0.0999755859375, f"gain read back {shader.get('gain')}"
    shader.set("light.color", [1, 2, 3])
    assert list(shader.get("light.color")) == [1.0, 2.0, 3.0]
    shader.set("tint", np.array([0.25, 0.5, 0.75, 1.0], dtype=np.float16))
    assert list(shader.get("tint")) == [0.25, 0.5, 0.75, 1.0]
    for bad, shown in ((70000, "70000"), (float("nan"), "NaN"), (float("inf"), "inf")):
        try:
            shader.set("gain", bad)
        except FragmentColorError as e:
            assert str(e).endswith(f"gain: expected f16, got {shown}"), str(e)
        else:
            raise AssertionError(f"shader.set('gain', {bad}) should raise")
    assert shader.get("gain") == 0.0999755859375

    shader.set("gain", 1)
    shader.set("light.power", 0)
    target = renderer.create_texture_target([1, 1])
    try:
        renderer.render(shader, target)
    except FeatureError as e:
        assert e.item == "the shader", f"item {e.item}"
        assert e.feature == "SHADER_F16", f"feature {e.feature}"
        print(f"an f16 shader raised FeatureError: {e}")
        return
    pixel = target.get_image().ravel().tolist()
    expected = [64, 128, 191, 255]
    assert all(abs(got - want) <= 1 for got, want in zip(pixel, expected)), f"f16 drew {pixel}"
    print("f16 uniforms rounded, refused NaN and 70000, and drew the tint")


def check_pass_targets(renderer):
    """A target with a mip chain raises InvalidInputError, and render refuses a pass
    that samples its own target, or a target from another Renderer, before any GPU work."""
    chain = renderer.create_texture(bytes(64), size=[4, 4], usage=TextureUsage.RENDER_ATTACHMENT)
    raises_invalid("Pass.set_target with a mip chain", lambda: Pass("chain").set_target(chain))

    def refuses(label, words, call):
        try:
            call()
        except DeviceError as e:
            raise AssertionError(f"{label} reached the GPU: {e}")
        except FragmentColorError as e:
            assert words in str(e), str(e)
            print(f"{label} raised FragmentColorError: {e}")
            return
        raise AssertionError(f"{label} should raise FragmentColorError")

    target = renderer.create_texture_target([8, 8])
    feedback = Shader(SAMPLE_SHADER)
    feedback.set("source", target.texture())
    refuses("sampling the render target", "Texture conflict", lambda: renderer.render(feedback, target))

    foreign = Renderer().create_texture_target([8, 8])
    refuses("a target from another Renderer", "another Renderer",
            lambda: renderer.render(Shader(SOLID_SHADER), foreign))
    refuses("a Renderer with no context", "another Renderer",
            lambda: Renderer().render(Shader(SOLID_SHADER), target))

    # A refused Scene render runs no setup, so it adds no default camera or light.
    cover = Mesh()
    cover.add_vertices([Vertex.pbr(corner) for corner in ([-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0])])
    scene = Scene()
    scene.add(Model(cover, PbrMaterial()))
    refuses("a Scene render into another Renderer's target", "another Renderer",
            lambda: Renderer().render(scene, target))
    assert not scene.cameras() and not scene.lights(), "the refused render added defaults"

    # A pass error keeps its class whichever call raises it: render raises
    # InvalidInputError for a target format the shader can't fill, as set_target does.
    usage = TextureUsage.RENDER_ATTACHMENT | TextureUsage.TEXTURE_BINDING
    integer = renderer.create_storage_texture([8, 8], TextureFormat.Rgba32Uint, usage=usage)
    floats = Pass("floats into integers")
    floats.add_shader(Shader(SOLID_SHADER))
    floats.set_target(integer)
    raises_invalid("render of vec4<f32> into Rgba32Uint", lambda: renderer.render(floats, target))

    wide = Pass("wide viewport")
    wide.add_shader(Shader(SOLID_SHADER))
    wide.set_viewport([0, 0, 1 << 24, 8])
    raises_invalid("render of a viewport past the device limit", lambda: renderer.render(wide, target))
    renderer.render(Shader(SOLID_SHADER), target)


def check_value_types():
    """Value types compare by value, and their fields read back."""
    chain = Mipmap.build(bytes(4 * 4 * 4), TextureFormat.Rgba8UnormSrgb, [4, 4])
    assert chain.format() == TextureFormat.Rgba8UnormSrgb
    assert len(chain.levels()) == chain.count() == 3
    assert chain.levels()[0] == chain.level(0)
    assert Size(4, 2) == Size(4, 2) and Size(4, 2) != Size(2, 4)
    region = ScreenRegion((1, 2), (32, 16))
    assert region == ScreenRegion([1, 2], [32, 16]) and region != ScreenRegion((1, 2), (16, 32))
    assert (region.min_x, region.max_y, region.width(), region.height()) == (1, 18, 32, 16)
    assert SamplerOptions(smooth=False) == SamplerOptions(smooth=False)
    assert not hasattr(fragmentcolor, "RenderCanvasTarget")
    print("Value types compare by value")


def check_number_errors(renderer):
    """Counts, indices, sizes and regions take ints and raise InvalidInputError for one they can't hold."""
    def raises(kind, label, call):
        try:
            call()
        except kind as e:
            print(f"{label} raised {kind.__name__}: {e}")
            return
        raise AssertionError(f"{label} should raise {kind.__name__}")

    rpass, mesh, scene = Pass("numbers"), Mesh(), Scene()
    scene.add_pass(rpass)
    chain = Mipmap.build(bytes(4 * 4 * 4), TextureFormat.Rgba8Unorm, [4, 4])
    texture = renderer.create_texture(bytes(4 * 4 * 4), size=[4, 4])
    target = renderer.create_texture_target([4, 4])
    model = Model(Mesh(), PbrMaterial())
    material = PbrMaterial()
    occlusion = material.occlusion_map()
    calls = {
        "Pass.set_compute_dispatch": lambda n: rpass.set_compute_dispatch(n, 1, 1),
        "Pass.set_viewport": lambda n: rpass.set_viewport([0, 0, n, 4]),
        "Mesh.set_instance_count": lambda n: mesh.set_instance_count(n),
        "Mesh.set_indices": lambda n: mesh.set_indices([0, n]),
        "Scene.get_pass": lambda n: scene.get_pass(n),
        "Scene.add_to": lambda n: scene.add_to(n, model),
        "Mipmap.level": lambda n: chain.level(n),
        "Texture.write_region": lambda n: texture.write_region(bytes(4), [n, 0, 1, 1]),
        "Texture.write_region dict": lambda n: texture.write_region(bytes(4), {"min_x": n, "max_x": 1, "max_y": 1}),
        "Size": lambda n: Size(n, 2),
        "Size.depth": lambda n: setattr(Size(4, 2), "depth", n),
        "TextureTarget.resize": lambda n: target.resize([n, 4]),
        "create_texture_target": lambda n: renderer.create_texture_target({"width": n, "height": 4}),
        "ScreenRegion": lambda n: ScreenRegion((0, 0), (n, 4)),
        "ScreenRegion origin": lambda n: ScreenRegion((n, 0), (4, 4)),
        "MaterialMap.uv": lambda n: occlusion.uv(n),
        "ToonMaterial.bands": lambda n: ToonMaterial().bands(n),
    }
    # An int of any size outside 0 to 2**32 - 1 is a value error, never OverflowError.
    for name, call in calls.items():
        for bad in (-1, 2**32, 2**128, 10**400):
            raises(InvalidInputError, f"{name}({bad})", lambda: call(bad))
        # A float or a bool is the wrong type, even a whole one.
        raises(TypeError, f"{name}(1.5)", lambda: call(1.5))
        raises(TypeError, f"{name}(2.0)", lambda: call(2.0))
        raises(TypeError, f"{name}(True)", lambda: call(True))
    assert issubclass(InvalidInputError, FragmentColorError)

    # A texture id reads as a u64, so past that range it is a value error too.
    for bad in (-1, 2**64, 10**400):
        raises(InvalidInputError, f"Renderer.read_texture({bad})", lambda: renderer.read_texture(bad))
        raises(InvalidInputError, f"Renderer.unregister_texture({bad})", lambda: renderer.unregister_texture(bad))
    raises(TypeError, "Renderer.read_texture(1.5)", lambda: renderer.read_texture(1.5))
    raises(TypeError, "Renderer.read_texture(True)", lambda: renderer.read_texture(True))
    # A byte list takes ints from 0 to 255. Another int is a value error that names the
    # call and the item, never OverflowError, and a float or a bool is the wrong type.
    pixels = renderer.create_texture([0] * 8, size=[1, 2])
    byte_calls = {
        "Renderer.create_texture": lambda data: renderer.create_texture(data, size=[1, 2]),
        "Renderer.create_storage_texture": lambda data: renderer.create_storage_texture([1, 2], TextureFormat.Rgba, data),
        "Texture.write": lambda data: pixels.write(data),
        "Mipmap.build": lambda data: Mipmap.build(data, TextureFormat.Rgba, [1, 2]),
        "MaterialMap.texture": lambda data: PbrMaterial().base_color_map().texture(data, size=[1, 2]),
    }
    for name, call in byte_calls.items():
        for bad in (300, -1, 2**64):
            try:
                call([0] * 7 + [bad])
            except InvalidInputError as e:
                assert str(e).startswith(name) and "item 7" in str(e), e
            else:
                raise AssertionError(f"{name} with a byte of {bad} should raise InvalidInputError")
        raises(TypeError, f"{name} with a byte of 2.5", lambda: call([0] * 7 + [2.5]))
        raises(TypeError, f"{name} with a bool", lambda: call([True] + [0] * 7))
    pixels.write((255,) * 8)
    readable = renderer.create_texture(bytes(64), size=[4, 4], usage=TextureUsage.COPY_SRC)
    assert len(renderer.read_texture(readable.id().id)) == len(renderer.read_texture(readable.id())) == 64
    raises(InvalidInputError, "Pass.set_viewport([0, 0, 4])", lambda: rpass.set_viewport([0, 0, 4]))

    # A UV set past 1 fits a u32, but no texture can sample it.
    assert issubclass(MaterialError, FragmentColorError) and issubclass(MaterialError, ValueError)
    raises(MaterialError, "MaterialMap.uv(2)", lambda: occlusion.uv(2))
    assert isinstance(occlusion.uv(np.uint32(1)), MaterialMap)

    # An offset or scale takes two numbers. Another count is a value error, and a string the wrong type.
    transforms = {
        "MaterialMap.transform offset": lambda v: material.normal_map().transform(v, [1.0, 1.0], 0.0),
        "MaterialMap.transform scale": lambda v: material.normal_map().transform([0.0, 0.0], v, 0.0),
        "PbrMaterial.uv_transform offset": lambda v: material.uv_transform(v, [1.0, 1.0], 0.0),
        "PbrMaterial.uv_transform scale": lambda v: material.uv_transform([0.0, 0.0], v, 0.0),
    }
    for name, apply in transforms.items():
        raises(InvalidInputError, f"{name} with 3 numbers", lambda: apply([0.0, 0.0, 0.0]))
        raises(TypeError, f"{name} with a string", lambda: apply("ab"))
        for bad in (float("nan"), float("inf"), 1e39):
            raises(InvalidInputError, f"{name} with {bad}", lambda: apply([bad, 1.0]))
        assert isinstance(apply(np.array([0.5, 2.0])), (PbrMaterial, MaterialMap))

    size = Size(4, 2)
    for field in ("width", "height", "depth"):
        raises(InvalidInputError, f"Size.{field} = -1", lambda: setattr(size, field, -1))
    assert (size.width, size.height, size.depth) == (4, 2, None), "a refused write changed the Size"
    size.depth = 3
    size.depth = None
    assert size.depth is None

    # NumPy integers count as ints.
    rpass.set_viewport([0, 0, np.uint32(4), 4])
    rpass.set_compute_dispatch(np.int64(64), 1, 1)
    mesh.set_indices(np.array([0, 1, 2], dtype=np.uint32))
    assert Size(np.uint32(4), 2).width == 4
    print("Counts, indices, sizes and regions take ints and refuse ones they can't hold")


def check_empty_regions():
    """A region with a side of 0, or a far edge past 2**32 - 1, raises InvalidInputError."""
    rpass = Pass("empty")
    for label, call in (
        ("ScreenRegion((0, 0), (0, 4))", lambda: ScreenRegion((0, 0), (0, 4))),
        ("ScreenRegion((1, 1), (4, 0))", lambda: ScreenRegion((1, 1), (4, 0))),
        ("ScreenRegion((0, 0), (0, 0))", lambda: ScreenRegion((0, 0), (0, 0))),
        ("Pass.set_viewport([0, 0, 0, 4])", lambda: rpass.set_viewport([0, 0, 0, 4])),
        ("Pass.set_viewport([4, 0])", lambda: rpass.set_viewport([4, 0])),
        ("ScreenRegion((2**32 - 1, 0), (5, 5))", lambda: ScreenRegion((2**32 - 1, 0), (5, 5))),
        ("ScreenRegion((0, 2**32 - 3), (4, 4))", lambda: ScreenRegion((0, 2**32 - 3), (4, 4))),
        ("Pass.set_viewport([2**32 - 1, 0, 2, 2])", lambda: rpass.set_viewport([2**32 - 1, 0, 2, 2])),
    ):
        try:
            call()
        except InvalidInputError as e:
            print(f"{label} raised InvalidInputError: {e}")
        else:
            raise AssertionError(f"{label} should raise InvalidInputError")
    rpass.set_viewport([0, 0, 1, 1])
    assert ScreenRegion((2**32 - 6, 0), (5, 5)).max_x == 2**32 - 1
    # A ScreenRegion is frozen and every constructor takes an origin and a size,
    # so Python can't build one whose max lies before its min.
    try:
        ScreenRegion((8, 0), (4, 4)).max_x = 2
    except AttributeError:
        pass
    else:
        raise AssertionError("a ScreenRegion's max_x should be read-only")
    print("Regions refuse a side of 0 and a far edge past 2**32 - 1")


def check_scalars_and_pairs():
    """A bool is no float, and an origin or a size is any sequence of two ints, as in JavaScript."""
    light = Light.point([0, 1, 0], [1, 1, 1])
    model = Model(Mesh(), PbrMaterial())
    camera = Camera.perspective(1.0, 1.0, 0.1, 10.0)
    scalars = {
        "PbrMaterial.metallic": lambda v: PbrMaterial().metallic(v),
        "PbrMaterial.roughness": lambda v: PbrMaterial().roughness(v),
        "PbrMaterial.normal_scale": lambda v: PbrMaterial().normal_scale(v),
        "PbrMaterial.occlusion_strength": lambda v: PbrMaterial().occlusion_strength(v),
        "PbrMaterial.alpha_cutoff": lambda v: PbrMaterial().alpha_cutoff(v),
        "UnlitMaterial.alpha_cutoff": lambda v: UnlitMaterial().alpha_cutoff(v),
        "ToonMaterial.alpha_cutoff": lambda v: ToonMaterial().alpha_cutoff(v),
        "ToonMaterial.highlight_size": lambda v: ToonMaterial().highlight_size(v),
        "ToonMaterial.rim_width": lambda v: ToonMaterial().rim_width(v),
        "PbrMaterial.uv_transform": lambda v: PbrMaterial().uv_transform([0, 0], [1, 1], v),
        "MaterialMap.transform": lambda v: PbrMaterial().normal_map().transform([0, 0], [1, 1], v),
        "Model.rotate": lambda v: model.rotate([0, 1, 0], v),
        "Camera.perspective": lambda v: Camera.perspective(v, 1.0, 0.1, 10.0),
        "Camera.orthographic": lambda v: Camera.orthographic(v, 1.0, -1.0, 1.0, 0.1, 10.0),
        "Camera.set_aspect": lambda v: camera.set_aspect(v),
        "Light.set_intensity": lambda v: light.set_intensity(v),
        "Light.set_range": lambda v: light.set_range(v),
        "Light.set_cone_angles": lambda v: Light.spot([0, 1, 0], [0, -1, 0], [1, 1, 1]).set_cone_angles(v, 1.0),
    }
    for name, call in scalars.items():
        for flag in (True, np.bool_(True)):
            raises_type(f"{name}({flag!r})", lambda: call(flag))
        raises_type(f"{name}('1')", lambda: call("1"))
        call(np.float32(0.5))
    try:
        PbrMaterial().metallic(True)
    except TypeError as e:
        assert str(e) == "PbrMaterial.metallic: value must be a number, got bool", e
    # A material factor, a UV rotation, a light's intensity or cone angle and a rotation
    # angle refuse NaN, an infinity and a number past the f32 range, as a color item does,
    # and the object keeps its value.
    material = PbrMaterial().metallic(0.25)
    finite = ("Model.rotate", "Light.set_intensity", "Light.set_cone_angles")
    for name, call in scalars.items():
        if name.startswith(("PbrMaterial.", "UnlitMaterial.", "ToonMaterial.", "MaterialMap.")) or name in finite:
            for bad in (float("nan"), float("inf"), 1e39):
                raises_invalid(f"{name}({bad})", lambda: call(bad))
    light.set_intensity(2.5)
    try:
        light.set_intensity(1e39)
    except InvalidInputError as e:
        assert str(e) == "Light.set_intensity: value must be a finite number that fits a 32-bit float, got 1e39", e
    else:
        raise AssertionError("Light.set_intensity(1e39) should raise InvalidInputError")
    assert light.intensity() == 2.5
    # An axis of length 0 has no direction to turn around: Rust refuses it, and Python
    # raises its message as an InvalidInputError, with the transform as it was.
    turned = model.transform()
    try:
        model.rotate([0, 0, 0], 0.5)
    except InvalidInputError as e:
        assert str(e) == "Model::rotate: axis has length 0, so it has no direction to turn around", e
    else:
        raise AssertionError("Model.rotate with a zero axis should raise InvalidInputError")
    assert model.transform() == turned
    # A light direction of length 0 points nowhere, and finite moves that carry a transform
    # past the f32 range are refused, each with Rust's message, as an InvalidInputError.
    try:
        Light.directional([0, 0, 0], [1, 1, 1])
    except InvalidInputError as e:
        assert str(e) == "Light::directional: direction has length 0, so the light points nowhere", e
    else:
        raise AssertionError("Light.directional with a zero direction should raise InvalidInputError")
    far = Model(Mesh(), PbrMaterial())
    far.translate([3e38, 0, 0])
    placed = far.transform()
    try:
        far.translate([3e38, 0, 0])
    except InvalidInputError as e:
        assert str(e) == "Model::translate would carry the transform past the f32 range", e
    else:
        raise AssertionError("a translate past the f32 range should raise InvalidInputError")
    assert far.transform() == placed
    try:
        material.metallic(1e39)
    except InvalidInputError as e:
        assert str(e) == "PbrMaterial.metallic: value must be a finite number that fits a 32-bit float, got 1e39", e
    else:
        raise AssertionError("PbrMaterial.metallic(1e39) should raise InvalidInputError")
    assert material.shader().get("material.metallic") == 0.25

    assert ScreenRegion([1, 2], [32, 16]) == ScreenRegion((1, 2), (32, 16))
    assert ScreenRegion(np.array([1, 2]), (32, 16)) == ScreenRegion((1, 2), (32, 16))
    for label, call in (
        ("ScreenRegion((0, 0, 0), (4, 4))", lambda: ScreenRegion((0, 0, 0), (4, 4))),
        ("ScreenRegion((0, 0), [4])", lambda: ScreenRegion((0, 0), [4])),
        ("ScreenRegion((0, 0), (1, 2, 3))", lambda: ScreenRegion((0, 0), (1, 2, 3))),
        ("Pass.set_viewport(((0, 0, 0), (4, 4)))", lambda: Pass("p").set_viewport(((0, 0, 0), (4, 4)))),
    ):
        raises_invalid(label, call)
    raises_type("ScreenRegion('ab', (4, 4))", lambda: ScreenRegion("ab", (4, 4)))
    # A viewport takes an origin and a size as two pairs, as Rust's ((x, y), (w, h)) does.
    Pass("pairs").set_viewport(((8, 0), (2, 4)))
    Pass("pairs").set_viewport([[8, 0], [2, 4]])
    raises_invalid("Pass.set_viewport(((0, 0), (0, 4)))", lambda: Pass("p").set_viewport(((0, 0), (0, 4))))
    print("Floats refuse a bool, and origins and sizes take any sequence of two ints")


def check_viewport_dicts():
    """A viewport takes a dict of its box or its bounds, in either spelling, as JavaScript takes an object."""
    for fields in (
        {"x": 0, "y": 0, "width": 4, "height": 4},
        {"min_x": 0, "min_y": 0, "max_x": 4, "max_y": 4},
        {"minX": 2, "minY": 2, "maxX": 6, "maxY": 6},
        {"x": np.uint32(1), "y": 1, "width": 2, "height": 2},
        # A key set to None counts as missing, as null does in JavaScript.
        {"minX": None, "min_x": 0, "min_y": 0, "max_x": 4, "max_y": 4},
        {"x": 0, "y": 0, "width": 4, "height": 4, "min_x": None},
    ):
        Pass("dict").set_viewport(fields)
    raises_invalid("Pass.set_viewport with a width of 0",
                   lambda: Pass("p").set_viewport({"x": 0, "y": 0, "width": 0, "height": 4}))
    raises_invalid("Pass.set_viewport with reversed bounds",
                   lambda: Pass("p").set_viewport({"min_x": 8, "min_y": 0, "max_x": 2, "max_y": 4}))
    # A dict is a form the call takes, so one that holds neither form whole is a value error.
    keys = "Pass.set_viewport: a region dict needs x, y, width and height, or min_x, min_y, max_x and max_y"
    for fields in ({"x": 0, "y": 0, "width": 4}, {}, {"min_x": 0, "min_y": 0, "max_x": 4}):
        try:
            Pass("p").set_viewport(fields)
        except InvalidInputError as e:
            assert str(e) == keys, f"expected {keys!r}, got {str(e)!r}"
            continue
        raise AssertionError(f"Pass.set_viewport({fields}) should raise InvalidInputError")
    print("A viewport takes a dict of its box or its bounds")


def check_keyword_names():
    """A parameter named after a Python keyword takes its keyword with the trailing underscore the stub names."""
    scene, layer = Scene(), Pass("layer")
    scene.add_pass(pass_=layer)
    assert scene.remove_pass(pass_=layer)
    print("Keyword parameters take the stub's names")


def check_defaults():
    """A keyword's default shows in help() and inspect.signature as the value it is."""
    signature = inspect.signature(Scene.load)
    for name in ("cameras", "lights"):
        assert signature.parameters[name].default is True, f"Scene.load shows {signature}"
    print("Scene.load shows its defaults")


def check_labels(renderer):
    """Number errors name the parameter, and the item for a list, as JavaScript's do."""
    def message(call):
        try:
            call()
        except FragmentColorError as e:
            return str(e)
        raise AssertionError("the call should raise FragmentColorError")

    assert "Mesh.set_indices: item 1" in message(lambda: Mesh().set_indices([0, -1, 2]))
    assert "Pass.set_compute_dispatch: y" in message(lambda: Pass("p").set_compute_dispatch(1, -1, 1))
    assert "Size: height" in message(lambda: Size(4, -1))
    assert "Pass.set_viewport: item 2" in message(lambda: Pass("p").set_viewport([0, 0, -4, 4]))
    assert "Pass.set_clear_color: item 1" in message(lambda: Pass("p").set_clear_color([0, 10**400, 0]))
    assert "Pass.set_clear_color takes 3 or 4 numbers, got 5" in message(lambda: Pass("p").set_clear_color([0.5] * 5))
    assert "Light.point: position takes 3 numbers, got 2" in message(lambda: Light.point([0, 1], [1, 1, 1]))
    assert "Renderer.read_texture: texture_id" in message(lambda: renderer.read_texture(-1))
    texture = renderer.create_texture(bytes(64), size=[4, 4])
    for count in (3, 5):
        raises_invalid(f"Texture.write_region with {count} numbers", lambda: texture.write_region(bytes(4), [0] * count))
    print("Number errors name their parameter")


def check_type_messages(renderer):
    """A value of the wrong type raises a TypeError that names the call and what it takes, as JavaScript's does."""
    texture = renderer.create_texture(bytes(16), size=[2, 2])
    target = renderer.create_texture_target([4, 4])
    light = Light.point([0.0, 1.0, 0.0], [1.0, 1.0, 1.0])
    sources = (
        "bytes (bytes, a bytearray, a memoryview or a list or tuple of ints), "
        "a uint8 ndarray, a path, a URL, a Texture or a Mipmap"
    )
    attribute = "is a number or a list of 1 to 4 numbers"
    instance = "expected an Instance, a Vertex, or a dict of named attributes"
    sampler = "sampler options must be a SamplerOptions or a dict of repeat_x, repeat_y, smooth and compare"
    cases = {
        f"Renderer.create_texture takes {sources}, got int": lambda: renderer.create_texture(42),
        f"MaterialMap.texture takes a MaterialMap, {sources}, got int":
            lambda: PbrMaterial().base_color_map().texture(42),
        "Renderer.create_texture_target: a size is [w, h], [w, h, d], a Size or a dict of width, height "
        "and an optional depth, got str": lambda: renderer.create_texture_target("big"),
        "Texture.resize: size: width must be an int, got str": lambda: texture.resize({"width": "a", "height": 2}),
        f"Texture.set_sampler_options: {sampler}, got int": lambda: texture.set_sampler_options(1),
        f"Texture.set_sampler_options: {sampler}, got list": lambda: texture.set_sampler_options([True]),
        f"Texture.set_sampler_options: {sampler}, got Mesh": lambda: texture.set_sampler_options(Mesh()),
        f"Renderer.create_texture: {sampler}, got str":
            lambda: renderer.create_texture(bytes(16), size=[2, 2], sampler="x"),
        "Texture.set_sampler_options: repeat_x must be a bool, got str":
            lambda: texture.set_sampler_options({"repeat_x": "yes"}),
        "SamplerOptions: compare must be a CompareFunction, got str": lambda: SamplerOptions(compare="less"),
        "Texture.write_region: a region is [w, h], [x, y, w, h], [x, y, z, w, h, d], a ScreenRegion "
        "or a dict with keys such as x, y, width and height, got str":
            lambda: texture.write_region(bytes(16), "all"),
        "Pass.set_viewport: a region is [w, h], [x, y, w, h], [[x, y], [w, h]], a dict of x, y, width and height "
        "or a ScreenRegion, got str": lambda: Pass("p").set_viewport("all"),
        "Pass.set_viewport: width must be an int, got str":
            lambda: Pass("p").set_viewport({"x": 0, "y": 0, "width": "4", "height": 4}),
        # A parameter that takes one class names the call and the parameter.
        "Pass.add_shader: shader must be a Shader, got int": lambda: Pass("p").add_shader(42),
        "Pass.from_shader: shader must be a Shader, got int": lambda: Pass.from_shader("p", 42),
        "Model: mesh must be a Mesh, got int": lambda: Model(42, PbrMaterial()),
        "Scene.add_pass: pass must be a Pass, got int": lambda: Scene().add_pass(42),
        "Scene.set_default_camera: camera must be a Camera, got Light": lambda: Scene().set_default_camera(light),
        "PbrMaterial.alpha_mode: mode must be an AlphaMode, got str": lambda: PbrMaterial().alpha_mode("blend"),
        "Renderer.create_storage_texture: format must be a TextureFormat, got NoneType":
            lambda: renderer.create_storage_texture([4, 4], None),
        "Renderer.create_texture: format must be a TextureFormat, got str":
            lambda: renderer.create_texture(bytes(16), size=[2, 2], format="rgba8"),
        "Renderer.render: target must be a WindowTarget or a TextureTarget, got int":
            lambda: renderer.render(Pass("p"), 42),
        "Renderer.render: expected a Shader, Pass, Mesh, Scene, or a list of them, got int":
            lambda: renderer.render(42, target),
        "Renderer.render: item 1: expected a Shader, Pass, Mesh, or Scene, got str":
            lambda: renderer.render([Pass("p"), "x"], target),
        # A list parameter given a value that is no list names the call and the parameter.
        "Mesh.add_instances: items must be a list of instances, got int": lambda: Mesh().add_instances(1),
        "Mesh.from_vertices: vertices must be a list of vertices, got int": lambda: Mesh.from_vertices(1),
        "Mesh.set_indices: indices must be a list of ints, got str": lambda: Mesh().set_indices("012"),
        "Scene.set_passes: passes must be a list of passes, got int": lambda: Scene().set_passes(1),
        "Scene.set_passes: item 1 must be a Pass, got int": lambda: Scene().set_passes([Pass("a"), 1]),
        "Shader.remove_meshes: list must be a list of meshes, got str": lambda: Shader.default().remove_meshes("x"),
        "Shader.remove_meshes: item 0 must be a Mesh, got int": lambda: Shader.default().remove_meshes([1]),
        "Renderer.read_texture: texture_id must be a TextureId or an int, got str": lambda: renderer.read_texture("x"),
        # A bool parameter names the call and the parameter.
        "Renderer.create_texture: mipmaps must be a bool, got str":
            lambda: renderer.create_texture(bytes(16), size=[2, 2], mipmaps="x"),
        "PbrMaterial.double_sided: value must be a bool, got str": lambda: PbrMaterial().double_sided("x"),
        "Model.set_visible: visible must be a bool, got str": lambda: Model(Mesh(), PbrMaterial()).set_visible("yes"),
        "SamplerOptions: repeat_x must be a bool, got str": lambda: SamplerOptions(repeat_x="yes"),
        "Renderer.unregister_texture: texture_id must be a TextureId or an int, got NoneType":
            lambda: renderer.unregister_texture(None),
        "Scene.load: cameras must be a bool, got str": lambda: Scene.load(b"", cameras="x"),
        # A str parameter names the call and the parameter.
        "Pass: name must be a str, got int": lambda: Pass(42),
        "Pass.compute: name must be a str, got int": lambda: Pass.compute(42),
        "Pass.from_shader: name must be a str, got int": lambda: Pass.from_shader(42, Shader.default()),
        "Scene.find_pass: name must be a str, got int": lambda: Scene().find_pass(42),
        "Renderer.read_storage: binding must be a str, got int":
            lambda: renderer.read_storage(Shader.default(), 42),
        "Shader.set_registry: base_url must be a str, got int": lambda: Shader.set_registry(42),
        "Shader.set: key must be a str, got int": lambda: Shader.default().set(42, 1.0),
        "Shader.get: key must be a str, got int": lambda: Shader.default().get(42),
        "Vertex.set: key must be a str, got int": lambda: Vertex([0, 0]).set(42, 1.0),
        "Instance.set: key must be a str, got int": lambda: Instance().set(42, 1.0),
        "Model: expected a PbrMaterial, an UnlitMaterial, a ToonMaterial or a Shader, got int":
            lambda: Model(Mesh(), 42),
        "Model.set_transform takes a list or an ndarray of numbers, got str":
            lambda: Model(Mesh(), PbrMaterial()).set_transform("x"),
        "Pass.set_clear_color takes a list or an ndarray of numbers, got str":
            lambda: Pass("p").set_clear_color("x"),
        f"Vertex.set: value {attribute}, got str": lambda: Vertex([0, 0]).set("w", "x"),
        "Vertex.set: value: item 1 must be a number, got str": lambda: Vertex([0, 0]).set("w", [1, "x"]),
        f"Instance.set: value {attribute}, got NoneType": lambda: Instance().set("w", None),
        f"Mesh.add_instance: {instance}, got float": lambda: Mesh().add_instance(3.0),
        f"Mesh.add_instance: offset {attribute}, got str": lambda: Mesh().add_instance({"offset": "x"}),
        f"Mesh.add_instances: instance 1: {instance}, got float": lambda: Mesh().add_instances([Instance(), 3.0]),
        "Shader: input must be a string or a list of strings, got int": lambda: Shader(42),
        "Shader: input list contains a non-string element": lambda: Shader(["a", 1]),
        "Shader.fetch: input must be a string or a list of strings, got int": lambda: Shader.fetch(42),
        "Scene.add_to: target must be an index or a name, got list":
            lambda: Scene().add_to([], Light.point([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])),
        "Shader.set: offset: expected a number, a list, an ndarray, bytes, or a Texture, got str":
            lambda: Shader(SET_VALUES_SHADER).set("offset", "x"),
        "Shader.set: offset: expected a list of numbers, or a list of number lists":
            lambda: Shader(SET_VALUES_SHADER).set("offset", ["x", "y"]),
        # The source raises before a wrong flag, as JavaScript reads the source first.
        "Scene.load: expected a path, or the bytes of a .glb file as bytes or a bytearray, got int":
            lambda: Scene.load(42, cameras="x"),
        "SamplerOptions.compare must be a CompareFunction, got str":
            lambda: setattr(SamplerOptions(), "compare", "less"),
        "SamplerOptions.repeat_x must be a bool, got int": lambda: setattr(SamplerOptions(), "repeat_x", 1),
        "ScreenRegion: origin takes two numbers, got int": lambda: ScreenRegion(5, (4, 4)),
    }
    for expected, call in cases.items():
        try:
            call()
        except TypeError as e:
            assert str(e) == expected, f"expected {expected!r}, got {str(e)!r}"
            continue
        raise AssertionError(f"{expected!r} should raise TypeError")
    # A str is never the wrong type. It reads as JavaScript reads the same string, with U+FFFD for each
    # lone surrogate and a pair of surrogates as the character it encodes.
    assert Pass("\ud800").name() == "\ufffd", "Pass read a lone surrogate unlike JavaScript"
    assert Pass("\ud83d\ude00").name() == "\U0001f600", "Pass read a surrogate pair unlike JavaScript"
    print("Type errors name the call and what it takes")


def check_value_messages(renderer):
    """A size or region that holds the wrong numbers raises InvalidInputError that names the call, as JavaScript's does."""
    rpass = Pass("values")
    texture = renderer.create_texture(bytes(16), size=[2, 2])
    # A key set to None counts as missing, as JavaScript reads null.
    assert renderer.create_texture_target({"width": 4, "height": 4, "depth": None}).size() == Size(4, 4)
    whole = "must be a whole number from 0 to 4294967295, got -1"
    cases = {
        "ScreenRegion: a region needs a width and a height of at least 1, got 0 by 4":
            lambda: ScreenRegion((0, 0), (0, 4)),
        "ScreenRegion: a region at 4294967295, 0 sized 5 by 5 reaches past 4294967295":
            lambda: ScreenRegion((2**32 - 1, 0), (5, 5)),
        # The far edge is checked before a side of 0, in every binding.
        "ScreenRegion: a region at 4294967295, 0 sized 5 by 0 reaches past 4294967295":
            lambda: ScreenRegion((2**32 - 1, 0), (5, 0)),
        "ScreenRegion: origin takes two numbers, got 3": lambda: ScreenRegion((0, 0, 0), (4, 4)),
        f"ScreenRegion: origin: item 0 {whole}": lambda: ScreenRegion((-1, 0), (4, 4)),
        "Pass.set_viewport: a region needs a width and a height of at least 1, got 0 by 4":
            lambda: rpass.set_viewport([0, 0, 0, 4]),
        "Pass.set_viewport: a region takes [w, h] or [x, y, w, h], got 3 numbers": lambda: rpass.set_viewport([1, 2, 3]),
        f"Pass.set_viewport: item 0 {whole}": lambda: rpass.set_viewport([-1, 4]),
        "Pass.set_viewport: size takes two numbers, got 3": lambda: rpass.set_viewport([[0, 0], [4, 4, 4]]),
        f"Pass.set_viewport: x {whole}": lambda: rpass.set_viewport({"x": -1, "y": 0, "width": 4, "height": 4}),
        "Pass.set_viewport: a region needs each max past its min, got x from 8 to 2 and y from 0 to 4":
            lambda: rpass.set_viewport({"min_x": 8, "min_y": 0, "max_x": 2, "max_y": 4}),
        "Renderer.create_texture_target: a size takes 2 or 3 numbers, got 4":
            lambda: renderer.create_texture_target([4, 4, 4, 4]),
        f"Renderer.create_texture_target: size: item 0 {whole}": lambda: renderer.create_texture_target([-1, 4]),
        "Renderer.create_texture_target: a size dict needs a width and a height":
            lambda: renderer.create_texture_target({"width": 4}),
        f"Size: width {whole}": lambda: Size(-1, 2),
        f"Size.depth {whole}": lambda: setattr(Size(4, 2), "depth", -1),
        # The region reads before the bytes, in every binding.
        "Texture.write_region: a region takes 2, 4 or 6 numbers, got 3":
            lambda: texture.write_region([300], [1, 2, 3]),
        f"Texture.write_region: item 0 {whole}": lambda: texture.write_region(bytes(4), [-1, 0, 1, 1]),
        "Texture.write_region: a region needs its width and height, or min and max bounds":
            lambda: texture.write_region(bytes(4), {"x": 0, "y": 0, "width": 1}),
        "Texture.write_region: max x (1) must be greater than min x (2)":
            lambda: texture.write_region(bytes(4), {"min_x": 2, "max_x": 1, "max_y": 1}),
        # A source reads before its size, and a chain's size before its bytes, in every binding.
        "Renderer.create_texture: item 7 must be a whole number from 0 to 255, got 300":
            lambda: renderer.create_texture([0] * 7 + [300], size=[1, 2, 3, 4]),
        "Mipmap.build: a size takes 2 or 3 numbers, got 4":
            lambda: Mipmap.build([300], TextureFormat.Rgba8Unorm, [1, 2, 3, 4]),
        "Texture.write_region: data: item 0 must be a whole number from 0 to 255, got 300":
            lambda: texture.write_region([300], None),
    }
    for expected, call in cases.items():
        try:
            call()
        except InvalidInputError as e:
            assert str(e) == expected, f"expected {expected!r}, got {str(e)!r}"
            continue
        raise AssertionError(f"{expected!r} should raise InvalidInputError")
    print("Value errors name the call and the item or key")


def raises_invalid(label, call):
    try:
        call()
    except InvalidInputError as e:
        print(f"{label} raised InvalidInputError: {e}")
        return
    raise AssertionError(f"{label} should raise InvalidInputError")


def raises_type(label, call):
    try:
        call()
    except TypeError as e:
        print(f"{label} raised TypeError: {e}")
        return
    raise AssertionError(f"{label} should raise TypeError")


def check_colors(renderer):
    """Every color setter takes a number sequence, refuses bytes and bools, and refuses a channel past float range."""
    rpass, light, scene, material = Pass("colors"), Light.point([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]), Scene(), PbrMaterial()
    setters = {
        "Pass.set_clear_color": (rpass.set_clear_color, 4),
        "Light.set_color": (light.set_color, 3),
        "Scene.ambient": (scene.ambient, 3),
        "PbrMaterial.base_color": (material.base_color, 4),
        "PbrMaterial.emissive": (material.emissive, 3),
        "UnlitMaterial.base_color": (UnlitMaterial().base_color, 4),
        "ToonMaterial.base_color": (ToonMaterial().base_color, 4),
        "ToonMaterial.highlight": (ToonMaterial().highlight, 3),
        "ToonMaterial.rim": (ToonMaterial().rim, 3),
        "Light.point": (lambda color: Light.point([0.0, 0.0, 0.0], color), 3),
        "Light.directional": (lambda color: Light.directional([0.0, -1.0, 0.0], color), 3),
        "Light.spot": (lambda color: Light.spot([0.0, 1.0, 0.0], [0.0, -1.0, 0.0], color), 3),
    }
    for name, (setter, count) in setters.items():
        setter([0.5] * count)
        setter(tuple([0.5] * count))
        setter(np.full(count, 0.5, dtype=np.float32))
        for bytes_form in (bytes(count), bytearray(count), memoryview(bytes(count)), np.zeros(count, dtype=np.uint8)):
            raises_type(f"{name}({type(bytes_form).__name__})", lambda: setter(bytes_form))
        raises_type(f"{name} with a string channel", lambda: setter(["1"] + [0] * (count - 1)))
        raises_type(f"{name} with a bool channel", lambda: setter([True] + [0] * (count - 1)))
        raises_type(f"{name} with a NumPy bool channel", lambda: setter(np.ones(count, dtype=np.bool_)))
        raises_invalid(f"{name} with 10**400", lambda: setter([10**400] + [0] * (count - 1)))
        for bad in (1e39, float("nan"), float("inf"), float("-inf")):
            raises_invalid(f"{name} with {bad}", lambda: setter([bad] + [0] * (count - 1)))
        raises_invalid(f"{name} with too many channels", lambda: setter([0.5] * 5))
    # Storage texture usage reads as an int too.
    raises_invalid("create_storage_texture(usage=-1)",
                   lambda: renderer.create_storage_texture([4, 4], TextureFormat.Rgba8Unorm, usage=-1))
    raises_invalid("create_storage_texture(usage=10**400)",
                   lambda: renderer.create_storage_texture([4, 4], TextureFormat.Rgba8Unorm, usage=10**400))
    print("Color setters take number sequences and refuse bytes and out-of-range channels")


def check_vectors():
    """Every position, direction, axis and scale takes three numbers the way a color takes its channels."""
    light, model, camera = Light.point([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]), Model(Mesh(), PbrMaterial()), Camera.perspective(1.0, 1.0, 0.1, 100.0)
    vectors = {
        "Light.point: position": lambda v: Light.point(v, [1.0, 1.0, 1.0]),
        "Light.directional: direction": lambda v: Light.directional(v, [1.0, 1.0, 1.0]),
        "Light.spot: position": lambda v: Light.spot(v, [0.0, -1.0, 0.0], [1.0, 1.0, 1.0]),
        "Light.spot: direction": lambda v: Light.spot([0.0, 1.0, 0.0], v, [1.0, 1.0, 1.0]),
        "Light.set_position": lambda v: light.set_position(v),
        "Light.set_direction": lambda v: Light.spot([0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [1.0, 1.0, 1.0]).set_direction(v),
        "Model.translate": lambda v: model.translate(v),
        "Model.scale": lambda v: model.scale(v),
        "Model.rotate: axis": lambda v: model.rotate(v, 0.5),
        "Camera.look_at: position": lambda v: camera.look_at(v, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        "Camera.look_at: target": lambda v: camera.look_at([0.0, 0.0, 5.0], v, [0.0, 1.0, 0.0]),
        "Camera.look_at: up": lambda v: camera.look_at([0.0, 0.0, 5.0], [0.0, 0.0, 0.0], v),
    }
    for name, apply in vectors.items():
        apply([1, 2, 3])
        apply((1.0, 2.0, 3.0))
        apply(np.array([1.0, 2.0, 3.0], dtype=np.float32))
        for bytes_form in (bytes(3), bytearray(3), memoryview(bytes(3)), np.zeros(3, dtype=np.uint8)):
            raises_type(f"{name}({type(bytes_form).__name__})", lambda: apply(bytes_form))
        raises_type(f"{name} with a bool", lambda: apply([True, 1, 0]))
        raises_type(f"{name} with a string", lambda: apply(["0", 1, 0]))
        raises_invalid(f"{name} with 2 numbers", lambda: apply([0.0, 1.0]))
        raises_invalid(f"{name} with 10**400", lambda: apply([10**400, 1, 0]))
        for bad in (1e39, float("nan"), float("inf"), float("-inf")):
            raises_invalid(f"{name} with {bad}", lambda: apply([bad, 1, 0]))
    assert light.set_position(np.array([1.0, 2.0, 3.0])).position() == [1.0, 2.0, 3.0]

    # A matrix is 16 numbers or 4 columns of 4, as a list, a tuple or an ndarray.
    identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
    model.set_transform([2.0] + [0.0] * 15)
    assert model.transform()[0][0] == 2.0
    model.set_transform(identity)
    model.set_transform(np.eye(4, dtype=np.float32))
    model.set_transform(tuple(np.arange(16.0)))
    assert model.transform()[1][0] == 4.0, "a flat matrix fills column after column"
    for label, matrix in (("15 numbers", [0.0] * 15), ("3 columns", identity[:3]),
                          ("a column of 3", identity[:3] + [[0.0, 0.0, 1.0]]), ("10**400", [10**400] + [0.0] * 15),
                          ("NaN", [float("nan")] + [0.0] * 15), ("1e39", identity[:3] + [[1e39, 0.0, 0.0, 1.0]]),
                          ("an infinity", np.full((4, 4), np.inf, dtype=np.float32))):
        raises_invalid(f"Model.set_transform with {label}", lambda: model.set_transform(matrix))
    try:
        model.set_transform(identity[:3] + [[1e39, 0.0, 0.0, 1.0]])
    except InvalidInputError as e:
        expected = "Model.set_transform: column 3: item 0 must be a finite number that fits a 32-bit float, got 1e39"
        assert str(e) == expected, e
    assert model.transform()[1][0] == 4.0, "a refused matrix keeps the transform"
    for label, matrix in (("a string", ["1"] + [0.0] * 15), ("a bool", [True] + [0.0] * 15), ("bytes", bytes(16))):
        raises_type(f"Model.set_transform with {label}", lambda: model.set_transform(matrix))

    # A Quad corner takes two numbers and a vertex position 1 to 4, under the same rule.
    points = {
        "Quad: min": lambda v: Quad(v, [1.0, 1.0]),
        "Quad: max": lambda v: Quad([0.0, 0.0], v),
        "Vertex: position": lambda v: Vertex(v),
        "Vertex.pbr: position": lambda v: Vertex.pbr(v),
        "Mesh.add_vertex: vertex": lambda v: Mesh().add_vertex(v),
        "Mesh.add_vertices: vertex 0": lambda v: Mesh().add_vertices([v]),
        "Mesh.from_vertices: vertex 0": lambda v: Mesh.from_vertices([v]),
    }
    for name, apply in points.items():
        apply([0.5, 1])
        apply((0.5, 1.0))
        apply(np.array([0.5, 1.0], dtype=np.float32))
        for bytes_form in (bytes(2), bytearray(2), memoryview(bytes(2)), np.zeros(2, dtype=np.uint8)):
            raises_type(f"{name}({type(bytes_form).__name__})", lambda: apply(bytes_form))
        raises_type(f"{name} with a bool", lambda: apply([True, 1]))
        raises_type(f"{name} with a 0-d bool array", lambda: apply([np.array(True), 1.0]))
        raises_type(f"{name} with a string", lambda: apply(["0", 1]))
        for bad in (10**400, 1e39, float("nan"), float("inf"), float("-inf")):
            try:
                apply([bad, 1.0])
            except InvalidInputError as e:
                assert str(e).startswith(name), f"{name} with {bad} raised {e}"
            else:
                raise AssertionError(f"{name} with {bad} should raise InvalidInputError")
    raises_invalid("Quad with 3 numbers", lambda: Quad([0.0, 0.0, 0.0], [1.0, 1.0]))
    raises_invalid("Vertex with 5 numbers", lambda: Vertex([0.0] * 5))
    raises_invalid("Vertex(nan)", lambda: Vertex(float("nan")))
    raises_type("Vertex(True)", lambda: Vertex(True))
    raises_type("Vertex(np.array(True))", lambda: Vertex(np.array(True)))
    raises_type("Vertex(np.bool_(True))", lambda: Vertex(np.bool_(True)))
    Vertex(0.5)
    Mesh().add_vertex(([0.0, 0.0, 0.0], [0.0, 1.0]))
    raises_invalid("Mesh.add_vertex((position with NaN, uv))",
                   lambda: Mesh().add_vertex(([float("nan"), 0.0, 0.0], [0.0, 1.0])))

    # The uv and color of a vertex tuple take 2 and 4 numbers under the same rule.
    position, uv, color = [0.0, 0.0, 0.0], [0.0, 1.0], [1.0, 1.0, 1.0, 1.0]
    parts = {
        "Mesh.add_vertex: vertex: uv": (2, lambda v: Mesh().add_vertex((position, v))),
        "Mesh.add_vertices: vertex 0: uv": (2, lambda v: Mesh().add_vertices([(position, v, color)])),
        "Mesh.from_vertices: vertex 0: color": (4, lambda v: Mesh.from_vertices([(position, uv, v)])),
    }
    for name, (count, apply) in parts.items():
        apply([0.5] * count)
        apply((0.5,) * count)
        apply(np.full(count, 0.5, dtype=np.float32))
        for bytes_form in (bytes(count), bytearray(count), memoryview(bytes(count)), np.zeros(count, dtype=np.uint8)):
            raises_type(f"{name}({type(bytes_form).__name__})", lambda: apply(bytes_form))
        raises_type(f"{name} with a bool", lambda: apply([True] + [1.0] * (count - 1)))
        for bad in (10**400, 1e39, float("nan"), float("inf"), float("-inf")):
            try:
                apply([1.0] * (count - 1) + [bad])
            except InvalidInputError as e:
                assert str(e).startswith(f"{name}: item {count - 1}"), f"{name} with {bad} raised {e}"
            else:
                raise AssertionError(f"{name} with {bad} should raise InvalidInputError")
        try:
            apply([0.5] * (count + 1))
        except InvalidInputError as e:
            assert str(e) == f"{name} takes {count} numbers, got {count + 1}", f"{name} raised {e}"
        else:
            raise AssertionError(f"{name} with {count + 1} numbers should raise InvalidInputError")
    print("Vectors take three numbers and refuse bytes, bools and out-of-range items")


RESOLUTION_SHADER = """
@group(0) @binding(0) var<uniform> resolution: vec2<f32>;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn main() -> @location(0) vec4<f32> { return vec4f(resolution / 1000.0, 0., 1.); }
"""


def check_example_resize(renderer):
    """The examples' rendercanvas resize handler hands resize whole pixels from float event sizes."""
    import ast
    for path in ("examples/python/main.py", "examples/python/multiobject.py"):
        tree = ast.parse(Path(path).read_text())
        handler = next(node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == "handler")
        handler.decorator_list = []
        shader = Shader(RESOLUTION_SHADER)
        target = renderer.create_texture_target([8, 8])
        namespace = {"circle": shader, "circles": [shader], "target": target}
        exec(compile(ast.Module([handler], []), path, "exec"), namespace)
        namespace["handler"]({"event_type": "resize", "width": 400.0, "height": 300.0, "pixel_ratio": 1.5})
        size = target.size()
        assert (size.width, size.height) == (600, 450), f"{path} resized to {size.width}x{size.height}"
    print("The examples resize their target from float event sizes")


def check_clear_color():
    """A clear color keeps its numbers, raises InvalidInputError for NaN, and TypeError for a string."""
    rpass = Pass("clear")
    for label, color in (("NaN", [float("nan"), 0, 0]), ("infinity", [0, 0, float("inf"), 1]), ("two channels", [0, 0])):
        try:
            rpass.set_clear_color(color)
        except InvalidInputError as e:
            assert str(e).startswith("Pass.set_clear_color"), f"set_clear_color with {label} raised {e}"
        else:
            raise AssertionError(f"set_clear_color with {label} should raise InvalidInputError")
    try:
        rpass.set_clear_color(["1", 0, 0])
    except TypeError:
        pass
    else:
        raise AssertionError("set_clear_color with a string should raise TypeError")
    rpass.set_clear_color([4.0, -1.0, 0.25])
    print("Clear colors keep their numbers and refuse NaN")


def check_texture_inputs(renderer):
    """create_texture takes usage, bytearray, memoryview, tuples and Textures."""
    pixels = bytes(range(16))
    texture = renderer.create_texture(pixels, size=[2, 2], usage=TextureUsage.COPY_SRC)
    assert bytes(renderer.read_texture(texture.id())) == pixels
    assert texture.id() == texture.id() and isinstance(texture.id().id, int)
    for source in (bytearray(pixels), memoryview(pixels), tuple(pixels)):
        renderer.create_texture(source, size=[2, 2])
    assert renderer.create_texture(texture).id() == texture.id()
    try:
        Mipmap.build(bytes(32), TextureFormat.Rgba8UnormSrgb)
    except MalformedImageError as e:
        assert isinstance(e, FragmentColorError)
    else:
        raise AssertionError("undecodable bytes should raise MalformedImageError")
    print("create_texture takes every byte form, a Texture, and usage")


def check_material_textures(renderer):
    """MaterialMap.texture takes create_texture's keywords, and each keyword reaches the upload."""
    corners = ([-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0])
    flat = ([0.0, 0.0], [0.0, 0.0], [0.0, 0.0])

    def glow(set_texture, uvs=flat):
        # A black surface lit only by its emissive map, over the whole target.
        mesh = Mesh()
        mesh.add_vertices([
            Vertex.pbr(corner).set(Vertex.NORMAL, [0.0, 0.0, 1.0]).set(Vertex.UV0, uv)
            for corner, uv in zip(corners, uvs)
        ])
        material = PbrMaterial().base_color([0.0, 0.0, 0.0, 1.0]).emissive([1.0, 1.0, 1.0])
        set_texture(material)
        rpass = Pass("glow")
        rpass.add(Model(mesh, material))
        target = renderer.create_texture_target([4, 4])
        renderer.render(rpass, target)
        return [int(channel) for channel in target.get_image()[0, 0]]

    def is_red(pixel):
        return pixel[0] > 200 and pixel[1] < 40 and pixel[2] < 40

    red = [255, 0, 0, 255]
    forms = {
        "size=[1, 1]": lambda m: m.emissive_map().texture(red, size=[1, 1]),
        "input= and size=": lambda m: m.emissive_map().texture(input=red, size=[1, 1]),
        "a positional size": lambda m: m.emissive_map().texture(bytes(red), [1, 1]),
        "a Size": lambda m: m.emissive_map().texture(bytearray(red), size=Size(1, 1)),
        "format=R8Unorm": lambda m: m.emissive_map().texture(bytes([255]), size=[1, 1], format=TextureFormat.R8Unorm),
        "an ndarray": lambda m: m.emissive_map().texture(np.array([[red]], dtype=np.uint8)),
    }
    for label, form in forms.items():
        pixel = glow(form)
        assert is_red(pixel), f"MaterialMap.texture with {label} drew {pixel}"

    # Each keyword changes what draws, so a keyword the setter drops fails here.
    gray = [128, 128, 128, 255]
    linear = glow(lambda m: m.emissive_map().texture(gray, size=[1, 1], format=TextureFormat.Rgba8Unorm))
    srgb = glow(lambda m: m.emissive_map().texture(gray, size=[1, 1]))
    assert linear[0] > srgb[0] + 30, f"format=Rgba8Unorm drew {linear}, the sRGB default {srgb}"
    pair = red + [0, 255, 0, 255]

    def shift(m, offset):
        return m.emissive_map().transform([offset, 0.0], [1.0, 1.0], 0.0)

    repeat = SamplerOptions(repeat_x=True)
    wrapped = glow(lambda m: shift(m, 1.25).texture(pair, size=[2, 1], sampler=repeat))
    clamped = glow(lambda m: shift(m, 1.25).texture(pair, size=[2, 1]))
    assert is_red(wrapped), f"sampler=repeat_x drew {wrapped} past the edge"
    assert clamped[1] > 200 and clamped[0] < 40, f"the clamped default drew {clamped} past the edge"
    # 16 texels to a pixel: a mip chain samples its 1x1 level, a mix of red and green.
    wide = ([0.0, 0.0], [64.0, 0.0], [0.0, 64.0])
    chained = glow(lambda m: shift(m, 0.25).texture(pair, size=[2, 1], sampler=repeat), wide)
    single = glow(lambda m: shift(m, 0.25).texture(pair, size=[2, 1], sampler=repeat, mipmaps=False), wide)
    assert is_red(single), f"mipmaps=False drew {single}"
    assert chained[1] > 60, f"the default mip chain drew {chained}"

    maps = ("base_color_map", "metallic_roughness_map", "normal_map", "occlusion_map", "emissive_map")
    albedo = renderer.create_texture(red, size=[1, 1])
    for name in maps:
        setter = getattr(PbrMaterial(), name)().texture
        label = f"PbrMaterial.{name}().texture"
        setter(red, size=[1, 1], format=TextureFormat.Rgba8Unorm, mipmaps=False, usage=TextureUsage.COPY_SRC)
        setter(albedo)
        # 32 is outside the five TextureUsage flags, so the upload at render refuses it.
        raises_invalid(f"{label} with usage 32",
                       lambda: glow(lambda m: getattr(m, name)().texture(red, size=[1, 1], usage=32)))
        raises_invalid(f"{label} with an ndarray of another size",
                       lambda: setter(np.zeros((2, 2, 4), dtype=np.uint8), size=[1, 1]))
        raises_invalid(f"{label} with a size beside a Texture", lambda: setter(albedo, size=[1, 1]))
        raises_invalid(f"{label} with a sampler beside a Texture",
                       lambda: setter(albedo, sampler=SamplerOptions(repeat_x=True)))
        try:
            setter(albedo, usage=TextureUsage.COPY_SRC)
        except InvalidInputError as e:
            assert "MaterialMap.texture" in str(e), f"usage beside a Texture raised {e}"
        else:
            raise AssertionError(f"{label} with usage beside a Texture should raise InvalidInputError")
        raises_type(f"{label} with a float size", lambda: setter(red, size=[1.0, 1.0]))
        raises_type(f"{label} with a string format", lambda: setter(red, format="rgba"))
    raises_invalid("create_texture with a format beside a Texture",
                   lambda: renderer.create_texture(albedo, format=TextureFormat.Rgba8Unorm))
    assert renderer.create_texture(albedo).size() == albedo.size()

    # An empty byte list holds no image, so the map refuses it at the call.
    try:
        PbrMaterial().base_color_map().texture(b"")
    except InvalidInputError as e:
        assert str(e).endswith("a texture source needs data, and it got an empty byte list"), e
    else:
        raise AssertionError("MaterialMap.texture(b'') should raise InvalidInputError")
    print("MaterialMap.texture takes create_texture's keywords, and each keyword reaches the upload")


def check_material_maps():
    """One PbrMaterial map draws in two Renderers, and the second draws after the first is gone."""
    import gc

    red = np.array([[[255, 0, 0, 255]]], dtype=np.uint8)
    # A black surface lit only by its red emissive map, over the whole target.
    material = PbrMaterial().base_color([0.0, 0.0, 0.0, 1.0]).emissive([1.0, 1.0, 1.0])
    material.emissive_map().texture(red)
    mesh = Mesh()
    mesh.add_vertices([
        Vertex.pbr(corner).set(Vertex.NORMAL, [0.0, 0.0, 1.0]).set(Vertex.UV0, [0.0, 0.0])
        for corner in ([-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0])
    ])
    rpass = Pass("mapped")
    rpass.add(Model(mesh, material))

    def is_red(pixel):
        return pixel[0] > 200 and pixel[1] < 40 and pixel[2] < 40

    first = Renderer()
    first_target = first.create_texture_target([4, 4])
    second = Renderer()
    second_target = second.create_texture_target([4, 4])
    for label, renderer, target in (("first", first, first_target), ("second", second, second_target)):
        renderer.render(rpass, target)
        pixel = target.get_image()[0, 0].tolist()
        assert is_red(pixel), f"the {label} Renderer drew {pixel}"

    del first, first_target
    gc.collect()
    second.render(rpass, second_target)
    pixel = second_target.get_image()[0, 0].tolist()
    assert is_red(pixel), f"the second Renderer drew {pixel} after the first was gone"
    print("One PbrMaterial map draws in two Renderers, each from a copy of its own")


def check_unlit_material(renderer):
    """An UnlitMaterial draws its base color times its map with no lighting, and a Model hands it back."""
    material = UnlitMaterial().base_color([1.0, 1.0, 0.5, 1.0]).double_sided(True)
    material.base_color_map().texture(np.array([[[0, 255, 255, 255]]], dtype=np.uint8))
    mesh = Mesh()
    mesh.add_vertices([Vertex.pbr(corner) for corner in ([-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0])])
    model = Model(mesh, material)
    assert isinstance(model.material(), UnlitMaterial), type(model.material())
    rpass = Pass("unlit")
    rpass.add(model)
    # A black light would darken a PbrMaterial, and leaves an unlit one as it is.
    rpass.add(Light.directional([0.0, 0.0, -1.0], [0.0, 0.0, 0.0]))
    target = renderer.create_texture_target([4, 4])
    renderer.render(rpass, target)
    red, green, blue, _ = target.get_image()[1, 1].tolist()
    # Linear 0.5 encodes as sRGB 188 on the 8-bit target.
    assert red == 0 and green == 255 and abs(blue - 188) <= 1, (red, green, blue)
    print("An UnlitMaterial draws its base color times its map, with no lighting")


def check_toon_material(renderer):
    """A ToonMaterial lights in bands from the lights a PbrMaterial reads, and a Model hands it back."""
    material = ToonMaterial().bands(3).double_sided(True)
    shader = material.shader()
    shader.set("camera.position", [0.0, 0.0, 1.0])
    shader.set("lights.ambient", [0.0, 0.0, 0.0])
    mesh = Mesh()
    mesh.add_vertices([Vertex.pbr(corner) for corner in ([-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0])])
    model = Model(mesh, material)
    assert isinstance(model.material(), ToonMaterial), type(model.material())
    rpass = Pass("toon")
    rpass.add(model)
    # Rays at the cosine 0.6 to the face's normal, with a color that cancels the shader's 1/pi.
    rpass.add(Light.directional([-0.8, 0.0, -0.6], [np.pi, np.pi, np.pi]))
    target = renderer.create_texture_target([4, 4])
    renderer.render(rpass, target)
    pixel = target.get_image()[1, 1].tolist()
    # Three bands light the face at 2/3, which encodes as sRGB 213 on the 8-bit target.
    assert all(abs(channel - 213) <= 2 for channel in pixel[:3]), pixel

    def raises_material(label, call):
        """Checks that `call` raises a MaterialError whose message names `label`."""
        try:
            call()
        except MaterialError as e:
            assert label in str(e), f"{label} raised '{e}', which doesn't name the call"
            print(f"{label} raised MaterialError: {e}")
            return
        raise AssertionError(f"{label} should raise MaterialError")

    raises_material("ToonMaterial::bands", lambda: material.bands(0))
    raises_material("ToonMaterial::ramp_map().uv", lambda: material.ramp_map().uv(0))
    print("A ToonMaterial lights in bands, and refuses 0 bands and a UV set on its ramp")


def check_invalid_textures(renderer):
    """Texture inputs fill the format they are given, or raise InvalidInputError."""
    gray = np.arange(16, dtype=np.uint8).reshape(4, 4)
    texture = renderer.create_texture(
        gray, format=TextureFormat.R8Unorm, mipmaps=False, usage=TextureUsage.COPY_SRC
    )
    assert bytes(renderer.read_texture(texture.id())) == gray.tobytes(), "R8Unorm read the gray bytes"

    def invalid(label, call):
        try:
            call()
        except InvalidInputError as e:
            print(f"{label} raised InvalidInputError: {e}")
            return
        raise AssertionError(f"{label} should raise InvalidInputError")

    invalid("a gray ndarray as Rgba32Float", lambda: renderer.create_texture(gray, format=TextureFormat.Rgba32Float))
    invalid("an ndarray with another size", lambda: renderer.create_texture(gray, size=[2, 8]))
    invalid("an ndarray with 5 channels", lambda: renderer.create_texture(np.zeros((2, 2, 5), np.uint8)))
    invalid("a 4D ndarray", lambda: renderer.create_texture(np.zeros((2, 2, 2, 4), np.uint8)))
    print("create_texture fits an ndarray to its format and size")

    storage = renderer.create_storage_texture([16, 16], TextureFormat.Rgba)
    patch = bytes(4 * 4 * 4)
    storage.write_region(patch, {"min_x": 4, "max_x": 8, "min_y": 0, "max_y": 4})
    invalid("reversed bounds", lambda: storage.write_region(patch, {"min_x": 8, "max_x": 4, "max_y": 4}))
    invalid("misspelled keys", lambda: storage.write_region(patch, {"x": 0, "w": 4, "h": 4}))
    invalid("both region forms", lambda: storage.write_region(patch, {"x": 0, "width": 4, "height": 4, "max_x": 4}))
    # 4 rows of 16 texels, the bytes a 16x4 region holds, so only the zero width is wrong.
    invalid("a zero width region", lambda: storage.write_region(bytes(16 * 4 * 4), [0, 0, 0, 4]))
    storage.write_region(bytes(16 * 16 * 4), None)
    print("write_region reads a dict region or raises InvalidInputError")

    invalid("a path with a size", lambda: renderer.create_texture("examples/assets/logo.png", size=[64, 64]))
    invalid("usage 32", lambda: renderer.create_texture(bytes(16), size=[2, 2], usage=32))
    invalid("storage usage 0", lambda: renderer.create_storage_texture([4, 4], TextureFormat.Rgba, usage=0))
    invalid("storage on Depth32Float", lambda: renderer.create_storage_texture([4, 4], TextureFormat.Depth32Float))
    invalid("raw bytes into Depth32Float", lambda: renderer.create_texture(bytes(64), size=[4, 4], format=TextureFormat.Depth32Float))
    invalid("extra raw bytes", lambda: renderer.create_texture(bytes(20), size=[2, 2]))
    print("create_texture and create_storage_texture refuse what wgpu would")


def check_scene_errors():
    """A failed Scene.load raises a FragmentColorError that is also a RuntimeError."""
    for kind in (FragmentColorError, RuntimeError, SceneLoadError):
        try:
            Scene.load("no/such/file.glb", cameras=False, lights=False)
        except kind:
            continue
        raise AssertionError(f"a missing scene file should raise {kind.__name__}")
    for bad in (42, None):
        try:
            Shader(bad)
        except TypeError:
            continue
        raise AssertionError(f"Shader({bad!r}) should raise TypeError")
    print("Scene.load and Shader raise the documented errors")


def check_error_names():
    """Each exception class and `ErrorKind` print as Python imports them, such as
    `fragmentcolor.InvalidInputError`, and pickle back by that name."""
    classes = (
        FragmentColorError,
        InvalidInputError,
        UnsupportedMipmapFormatError,
        MalformedImageError,
        OccludedSurfaceError,
        DeviceError,
        LimitError,
        FeatureError,
        BindingError,
        EntryError,
        SceneLoadError,
        LightError,
        CameraError,
        MaterialError,
    )
    for error in classes:
        name = error.__name__
        assert error.__module__ == "fragmentcolor", f"{name} is in {error.__module__}"
        assert getattr(fragmentcolor, name) is error, f"fragmentcolor.{name} is another class"
        copy = pickle.loads(pickle.dumps(error("a message")))
        assert type(copy) is error and str(copy) == "a message", repr(copy)
    assert FragmentColorError.__qualname__ == "FragmentColorError"
    assert ErrorKind.__module__ == "fragmentcolor", f"ErrorKind is in {ErrorKind.__module__}"
    for kind in (ErrorKind.Validation, ErrorKind.Internal, ErrorKind.Memory):
        assert pickle.loads(pickle.dumps(kind)) == kind, repr(kind)
    try:
        Size(-1, 2)
    except InvalidInputError as e:
        copy = pickle.loads(pickle.dumps(e))
        assert type(copy) is InvalidInputError and str(copy) == str(e), repr(copy)
    else:
        raise AssertionError("Size(-1, 2) should raise InvalidInputError")
    print("Every exception class and ErrorKind is named as fragmentcolor exports it, and pickles")


def check_stub():
    """The stub leaves out the binding plumbing that dispatch no longer calls,
    and gives each exception the builtin base it has at run time."""
    stub = (Path(__file__).parent / "fragmentcolor" / "fragmentcolor.pyi").read_text()
    for plumbing in ("def passes(", "def renderable_type("):
        assert plumbing not in stub, f"the stub still lists {plumbing}"
    for error, builtin in (
        (CameraError, ValueError),
        (LightError, ValueError),
        (MaterialError, ValueError),
        (SceneLoadError, RuntimeError),
    ):
        assert issubclass(error, builtin), f"{error.__name__} is no {builtin.__name__}"
        line = f"class {error.__name__}(FragmentColorError, {builtin.__name__}):"
        assert line in stub, f"the stub lacks {line!r}"
    print("The stub has no passes or renderable_type, and names each builtin base")


def check_typed_returns():
    """Light.kind returns a LightKind, Mipmap.size a Size, Shader.get a SamplerInfo for a
    sampler, and matrices four columns of four."""
    sampler = Shader(SAMPLE_SHADER).get("soft")
    assert isinstance(sampler, SamplerInfo) and sampler.comparison is False, repr(sampler)
    assert sampler == Shader(SAMPLE_SHADER).get("soft")
    assert Light.directional([0, -1, 0], [1, 1, 1]).kind() == LightKind.Directional
    assert Light.point([0, 1, 0], [1, 1, 1]).kind() == LightKind.Point
    assert Light.spot([0, 1, 0], [0, -1, 0], [1, 1, 1]).kind() == LightKind.Spot
    chain = Mipmap.build(bytes(4 * 2 * 4), TextureFormat.Rgba8Unorm, [4, 2])
    assert isinstance(chain.size(), Size), type(chain.size())
    assert (chain.size().width, chain.size().height, chain.size().depth) == (4, 2, None)
    camera = Camera.perspective(1.0, 1.0, 0.1, 100.0).look_at([0, 0, 5], [0, 0, 0], [0, 1, 0])
    assert [len(column) for column in camera.view_proj()] == [4, 4, 4, 4]
    Renderer.set_log_level(LogLevel.Debug)
    Renderer.set_log_level(LogLevel.Info)
    try:
        Renderer.set_log_level("debug")
    except TypeError:
        pass
    else:
        raise AssertionError("Renderer.set_log_level('debug') should raise TypeError")
    print("Light.kind, Mipmap.size, Shader.get and Renderer.set_log_level take and return typed values")


# Green when `id` arrives as the u32 16777217 and `cell` as the vec2<i32> (-1, 2), red otherwise.
# The vertex stage compares the values, so every pixel is exactly green or red.
INTEGER_ATTRIBUTES_SHADER = """
struct VOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) @interpolate(flat) ok: u32,
};
@vertex fn vs_main(
  @location(0) position: vec2<f32>,
  @location(1) id: u32,
  @location(2) cell: vec2<i32>,
) -> VOut {
  var out: VOut;
  out.pos = vec4f(position, 0., 1.);
  out.ok = select(0u, 1u, id == 16777217u && all(cell == vec2<i32>(-1, 2)));
  return out;
}
@fragment fn fs_main(v: VOut) -> @location(0) vec4<f32> {
  if (v.ok == 1u) { return vec4f(0., 1., 0., 1.); }
  return vec4f(1., 0., 0., 1.);
}
"""

FULLSCREEN = [[-1.0, -1.0], [3.0, -1.0], [-1.0, 3.0]]


def check_vertex_values(renderer):
    """Plain numbers on a Vertex or Instance take the type the shader declares."""
    def assert_green(label, shader):
        target = renderer.create_texture_target([8, 8])
        renderer.render(Pass.from_shader(label, shader), target)
        pixel = list(target.get_image()[0, 0])
        assert pixel == [0, 255, 0, 255], f"{label}: pixel {pixel}, want green"

    # 2^24 + 1 only survives as an integer, so a float transport would draw red.
    vertices = Mesh()
    for corner in FULLSCREEN:
        vertices.add_vertex(Vertex(corner).set("id", 16777217).set("cell", np.array([-1, 2], dtype=np.int32)))
    vertex_shader = Shader(INTEGER_ATTRIBUTES_SHADER)
    vertex_shader.add_mesh(vertices)
    assert_green("vertex numbers", vertex_shader)

    instanced = Mesh()
    for corner in FULLSCREEN:
        instanced.add_vertex(Vertex(corner).set("cell", (-1, 2)))
    instanced.add_instance({"id": 16777217})
    instance_shader = Shader(INTEGER_ATTRIBUTES_SHADER)
    instance_shader.add_mesh(instanced)
    assert_green("instance numbers", instance_shader)

    # Shader.from_vertex takes its vertex by keyword too, under the stub's name.
    assert isinstance(Shader.from_vertex(vertex=Vertex([0.0, 0.0])), Shader)

    def rejects(label, mesh, needle):
        try:
            Shader(INTEGER_ATTRIBUTES_SHADER).add_mesh(mesh)
        except FragmentColorError as e:
            assert needle in str(e), f"{label}: {e!r} does not name {needle!r}"
            print(f"{label} rejected: {e}")
            return
        raise AssertionError(f"{label} should raise FragmentColorError")

    negative = Mesh()
    negative.add_vertex(Vertex([0.0, 0.0]).set("id", 7).set("cell", [0, 0]))
    negative.add_vertex(Vertex([1.0, 0.0]).set("id", -1).set("cell", [0, 0]))
    negative.add_vertex(Vertex([0.0, 1.0]).set("id", 7).set("cell", [0, 0]))
    rejects("-1 for a u32", negative, "expected u32, got -1 at vertex 1")
    fraction = Mesh()
    fraction.add_vertex(Vertex([0.0, 0.0]).set("id", 7).set("cell", [2.5, 0]))
    fraction.add_vertex(Vertex([1.0, 0.0]).set("id", 7).set("cell", [0, 0]))
    fraction.add_vertex(Vertex([0.0, 1.0]).set("id", 7).set("cell", [0, 0]))
    rejects("2.5 for an i32", fraction, "expected vec2<i32>, got 2.5")

    for label, values in (("five numbers", [1, 2, 3, 4, 5]), ("no numbers", [])):
        try:
            Instance().set("offset", values)
        except FragmentColorError as e:
            print(f"Instance.set with {label} raised: {e}")
            continue
        raise AssertionError(f"Instance.set with {label} should raise FragmentColorError")
    print("Vertex and Instance numbers take the shader types")


INSTANCED_SHADER = """
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) tint: vec4<f32> };
@vertex fn vs_main(
  @location(0) position: vec2<f32>,
  @location(1) offset: vec2<f32>,
  @location(2) tint: vec4<f32>,
) -> VOut {
  var out: VOut;
  out.pos = vec4f(position + offset, 0., 1.);
  out.tint = tint;
  return out;
}
@fragment fn fs_main(v: VOut) -> @location(0) vec4<f32> { return v.tint; }
"""


def check_mesh_inputs():
    """The Mesh, Vertex, and Instance methods take the forms their stub lists."""
    mesh = Mesh.from_vertices([[0.0, 0.0], (1.0, 0.0), Vertex([1.0, 1.0])])
    mesh.add_vertices([((0.0, 1.0, 0.0), (0.0, 1.0)), ((1.0, 1.0, 0.0), (1.0, 1.0), (1.0, 1.0, 1.0, 1.0))])
    mesh.add_vertex(Vertex(Vertex([0.5, 0.5])))
    mesh.set_indices(np.array([0, 1, 2], dtype=np.uint32))

    def rejects(label, call):
        try:
            call()
        except TypeError as e:
            print(f"rejected {label}: {str(e).splitlines()[0]}")
            return
        raise AssertionError(f"{label} should raise TypeError")

    raises_invalid("a five-number position", lambda: Vertex([1, 2, 3, 4, 5]))
    rejects("a string attribute", lambda: Vertex([0, 0]).set("w", "x"))
    rejects("a number as an instance", lambda: Mesh().add_instance(3.0))
    rejects("a string instance attribute", lambda: Mesh().add_instance({"offset": "x"}))

    # A dict instance sets its attributes in insertion order, so locations follow it.
    instanced = Mesh()
    instanced.add_vertices(FULLSCREEN)
    instanced.add_instances([
        {"offset": [0.1, 0.2], "tint": [1.0, 0.0, 0.0, 1.0]},
        Instance().set("offset", [0.3, 0.4]).set("tint", [0.0, 1.0, 0.0, 1.0]),
    ])
    Shader(INSTANCED_SHADER).add_mesh(instanced)
    print("Mesh, Vertex, and Instance take their typed inputs")


COLOR_SHADER = """
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) color: vec4<f32> };
@group(0) @binding(0) var<uniform> gain: f32;
@vertex fn vs_main(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>) -> VOut {
  return VOut(vec4<f32>(position, 0.0, 1.0), color * gain);
}
@fragment fn fs_main(v: VOut) -> @location(0) vec4<f32> { return v.color; }
"""


def check_mesh_draws(renderer):
    """One shader draws meshes with other layouts, a second Renderer draws them too,
    and render and add_mesh refuse the mesh data they can't draw."""
    def column(left, right):
        return [[left, -1.0], [right, -1.0], [right, 1.0], [left, -1.0], [right, 1.0], [left, 1.0]]

    def refuses(label, words, call):
        try:
            call()
        except FragmentColorError as e:
            assert words in str(e), f"{label}: {e!r} does not name {words!r}"
            print(f"{label} raised FragmentColorError: {e}")
            return
        raise AssertionError(f"{label} should raise FragmentColorError")

    shader = Shader(COLOR_SHADER)
    shader.set("gain", 1.0)
    painted = Mesh()
    for corner in column(-1.0, 0.0):
        painted.add_vertex(Vertex(corner).set("color", [1.0, 0.0, 0.0, 1.0]))
    tinted = Mesh()
    tinted.add_vertices(column(0.0, 1.0))
    tinted.add_instance({"color": [0.0, 0.0, 1.0, 1.0]})
    shader.add_mesh(painted)
    shader.add_mesh(tinted)

    for label, painter in (("one Renderer", renderer), ("a second Renderer", Renderer())):
        target = painter.create_texture_target([8, 2])
        painter.render(shader, target)
        image = target.get_image()
        assert list(image[0, 1]) == [255, 0, 0, 255], f"{label}: vertex color column {list(image[0, 1])}"
        assert list(image[0, 6]) == [0, 0, 255, 255], f"{label}: instance color column {list(image[0, 6])}"

    target = renderer.create_texture_target([8, 2])
    painted.set_indices([0, 1, 7])
    refuses("an index past the last vertex", "points past the last of 6 vertices",
            lambda: renderer.render(shader, target))
    painted.set_indices([0, 1, 2, 0])
    refuses("a partial triangle", "multiple of 3 indices", lambda: renderer.render(shader, target))
    painted.clear_indices()
    tinted.add_instance(Instance())
    refuses("an instance without the color the shader reads", "got no value at instance 1",
            lambda: renderer.render(shader, target))
    tinted.clear_instances()
    tinted.add_instance({"color": [0.0, 0.0, 1.0, 1.0]})
    named = Mesh()
    for corner in FULLSCREEN:
        named.add_vertex(Vertex(corner).set("position", [5.0, 5.0]).set("color", [1.0, 1.0, 1.0, 1.0]))
    refuses("a position property", "property named 'position'", lambda: Shader(COLOR_SHADER).add_mesh(named))
    refuses("Shader.from_mesh of an empty mesh", "Mesh has no vertices", lambda: Shader.from_mesh(Mesh()))
    refuses("Shader.from_mesh of a mesh its shader refuses", "property named 'position'",
            lambda: Shader.from_mesh(named))

    # No device takes 65 vertex attributes, so an input at @location(64) is past every limit.
    far = Shader("""
@vertex fn vs_main(@location(0) position: vec2<f32>, @location(64) extra: f32) -> @builtin(position) vec4<f32> { return vec4<f32>(position * extra, 0.0, 1.0); }
@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }
""")
    reaching = Mesh()
    for corner in FULLSCREEN:
        reaching.add_vertex(Vertex(corner).set("extra", 1.0))
    far.add_mesh(reaching)
    try:
        renderer.render(far, target)
    except LimitError as e:
        assert e.limit == "max_vertex_attributes" and e.value == 65, f"limit {e.limit}, value {e.value}"
        assert e.item == "shader input 'extra' @location(64)", f"item {e.item}"
        print(f"a vertex input past the attribute limit raised LimitError: {e}")
    else:
        raise AssertionError("a vertex input past the attribute limit should raise LimitError")
    renderer.render(shader, target)
    print("One shader draws meshes with other layouts, and refuses mesh data it can't draw")


def run():
    """Simple smoke tests before running full examples"""

    # Tag this process for GPU error context
    os.environ["FC_RUNNER"] = "python"
    os.environ["FC_CURRENT_TEST"] = "platforms.python.healthcheck"
    take_gpu_errors()

    renderer = Renderer()
    target = renderer.create_texture_target((32, 64))
    shader = Shader("""
struct VertexOutput {
    @builtin(position) coords: vec4<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) in_vertex_index: u32) -> VertexOutput {
    const vertices = array(
        vec2( -1., -1.),
        vec2(  3., -1.),
        vec2( -1.,  3.)
    );
    return VertexOutput(vec4<f32>(vertices[in_vertex_index], 0.0, 1.0));
}

struct Circle {
    position: vec2<f32>,
    radius: f32,
    border: f32,
    color: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> circle: Circle;

@group(0) @binding(1) var<uniform> resolution: vec2<f32>;

    @fragment
fn main(pixel: VertexOutput) -> @location(0) vec4<f32> {
    let normalized_coords = pixel.coords.xy / resolution;
    var uv = -1.0 + 2.0 * normalized_coords;
    if (resolution.x > resolution.y) {
        uv.x *= resolution.x / resolution.y;
    } else {
        uv.y *= resolution.y / resolution.x;
    }
    let circle_pos = circle.position / resolution;
    let dist = distance(uv, circle_pos);
    let r = circle.radius / min(resolution.x, resolution.y);
    let aa = 2. / min(resolution.x, resolution.y);
    let border = circle.border / min(resolution.x, resolution.y);

    if (dist > r + (border + aa)) { discard; }

    let circle_sdf = 1.0 - smoothstep(border - aa, border + aa, abs(dist - r));
    let a = circle.color.a * circle_sdf;
    return vec4<f32>(circle.color.rgb * a, a);
}
""")

    shader.set("resolution", [32.0, 64.0])
    shader.set("circle.radius", 10.0)
    shader.set("circle.color", [1.0, 0.0, 0.0, 0.8])
    shader.set("circle.border", 2.0)
    shader.set("circle.position", [0.0, 0.0])

    # Multiple render calls succeed
    renderer.render(shader, target)
    renderer.render(shader, target)
    renderer.render(shader, target)

    # Images are ndarrays of uint8 with correct shape
    image = target.get_image()
    print(f"Image shape: {image.shape}, dtype: {image.dtype}")
    assert image.ndim == 3
    assert image.shape[0] == 64  # height
    assert image.shape[1] == 32  # width
    assert image.shape[2] == 4
    assert image.dtype == np.dtype(np.uint8)

    # Update uniform and render again
    shader.set("circle.radius", 20.0)
    renderer.render(shader, target)

    # Render with a Pass, then render a sequence of passes (any iterable of Pass is renderable).
    rpass = Pass("single pass")
    rpass.add_shader(shader)
    renderer.render(rpass, target)

    shader.set("circle.radius", 30.0)
    renderer.render(rpass, target)

    rpass2 = Pass("second pass")
    rpass2.add_shader(shader)
    renderer.render([rpass, rpass2], target)

    # Additional API coverage for docs
    radius = shader.get("circle.radius")
    uniforms = shader.list_uniforms()
    keys = shader.list_keys()

    print(f"Shader.get('circle.radius'): {radius}")
    print(f"Shader.list_uniforms: {uniforms}")
    print(f"Shader.list_keys: {keys}")

    # Test texture creation and shader.set parity
    tex_shader = Shader("""
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> resolution: vec2<f32>;

struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, };
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    let p = array(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
    let uv = array(vec2f(0.,1.), vec2f(2.,1.), vec2f(0.,-1.));
    var out: VOut;
    out.pos = vec4f(p[i], 0., 1.);
    out.uv = uv[i];
    return out;
}
@fragment
fn main(v: VOut) -> @location(0) vec4<f32> {
    return textureSample(tex, samp, v.uv);
}
""")

    # Test numpy ndarray path
    tex_arr = np.array([
        [[255, 0, 0, 255], [0, 255, 0, 255]],
        [[0, 0, 255, 255], [255, 255, 255, 255]],
    ], dtype=np.uint8)
    tex = renderer.create_texture(tex_arr)
    print(f"Created texture from numpy array: shape={tex_arr.shape}")

    tex_shader.set("tex", tex)
    tex_shader.set("resolution", [32.0, 32.0])
    print("Set texture on shader successfully")

    tex_target = renderer.create_texture_target((32, 32))
    renderer.render(tex_shader, tex_target)
    tex_img = tex_target.get_image()
    print(f"Rendered textured shader: shape={tex_img.shape}")

    # SamplerOptions via dict (conversion path)
    tex.set_sampler_options(
        {"repeat_x": True, "repeat_y": False, "smooth": True, "compare": None})
    check_sampler_options(tex)
    check_size(renderer, tex)
    check_ndarray_layouts(renderer)
    check_image_layout(renderer)
    check_tight_writes(renderer)
    check_error_types(renderer)
    check_vertex_values(renderer)
    check_mesh_inputs()
    check_mesh_draws(renderer)
    check_require_graph(renderer)
    check_pass_runs(renderer)
    check_pass_targets(renderer)
    check_shader_refusals(renderer)
    check_texture_atomics(renderer)
    check_external_textures(renderer)
    check_half_values(renderer)
    check_value_types()
    check_number_errors(renderer)
    check_empty_regions()
    check_scalars_and_pairs()
    check_viewport_dicts()
    check_keyword_names()
    check_defaults()
    check_labels(renderer)
    check_type_messages(renderer)
    check_value_messages(renderer)
    check_colors(renderer)
    check_vectors()
    check_example_resize(renderer)
    check_clear_color()
    check_texture_inputs(renderer)
    check_material_textures(renderer)
    check_material_maps()
    check_unlit_material(renderer)
    check_toon_material(renderer)
    check_invalid_textures(renderer)
    check_scene_errors()
    check_error_names()
    check_stub()
    check_typed_returns()

    # Push constants smoke: solid color via var<immediate>
    pc_shader = Shader("""
struct PC { color: vec4<f32> };
var<immediate> pc: PC;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return pc.color; }
""")
    pc_shader.set("pc.color", [0.0, 0.0, 1.0, 1.0])
    pc_target = renderer.create_texture_target((8, 8))
    renderer.render(pc_shader, pc_target)
    pc_img = pc_target.get_image()
    print(f"Push constant render: first pixel={pc_img[0, 0, :]}")
    assert pc_img.shape[0] >= 1 and pc_img.shape[1] >= 1 and pc_img.shape[2] == 4
    assert int(pc_img[0, 0, 0]) == 0 and int(pc_img[0, 0, 1]) == 0 and int(
        pc_img[0, 0, 2]) == 255 and int(pc_img[0, 0, 3]) == 255

    print("Headless Python render completed successfully")

    check_shader_set_values()

    errors = take_gpu_errors()
    assert not errors, f"GPU error: {errors}"


if __name__ == "__main__":
    run()

    # Auto-generated: run all extracted & translated examples from docs/api
    run_all()
