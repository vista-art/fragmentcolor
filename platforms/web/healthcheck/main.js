import init, {
  Renderer, Shader, Pass, Mesh, Vertex, Instance, Scene, Model, PbrMaterial, UnlitMaterial, ToonMaterial, MaterialMap, Camera, Light, Mipmap,
  TextureFormat, TextureUsage, ErrorKind, LightKind, LogLevel,
} from "fragmentcolor";
import * as fc from "fragmentcolor";

// import { installInstrumentation } from './instrument.mjs';
// Install JS-level instrumentation before running any examples or docs coverage.
// installInstrumentation({ Renderer, Shader, Pass, TextureTarget, WindowTarget });

const wasmUrl = new URL("./pkg/fragmentcolor_bg.wasm", import.meta.url);
await init({ module_or_path: wasmUrl.href });

// Raise log level to see Naga internals in JS console
try {
  const params = new URLSearchParams(globalThis.location?.search || "");
  const verbose = params.get('verbose') || params.get('v') || '';
  if (verbose === '1' || verbose.toLowerCase() === 'true') {
    Renderer.setLogLevel(LogLevel.Debug);
    console.log('[hc] verbose=1: log level set to debug');
  }
} catch {}

// Helper to scope module name for instrumentation and proceed on error
async function withModule(moduleName, fn) {
  globalThis.__HC = globalThis.__HC || { currentModule: null };
  const prev = globalThis.__HC.currentModule;
  globalThis.__HC.currentModule = moduleName;
  try {
    await fn();
  } catch (e) {
    // Propagate the failure so the healthcheck fails, named after its module,
    // since an error the library threw doesn't say which check it broke.
    throw new Error(`${moduleName} failed: ${e?.message ?? e}`, { cause: e });
  } finally {
    globalThis.__HC.currentModule = prev || null;
  }
}

// Inputs smoke: validate various JS inputs to texture creation before other tests
await withModule('platforms.web.healthcheck.texture.inputs.smoke', async () => {
  const r = new Renderer();

  // 1) Plain Array (1x1 RGBA)
  const texA = await r.createTexture([255,255,255,255], { size: [1,1] });
  console.log('created from plain array 1x1');

  // 2) Uint8ClampedArray from ImageData
  const id = new ImageData(new Uint8ClampedArray([255,0,0,255]), 1, 1);
  const texB = await r.createTexture(id.data, { size: [1,1] });
  console.log('created from ImageData.data 1x1');

  // 3) HTMLCanvasElement
  const c = document.createElement('canvas'); c.width = 1; c.height = 1;
  const ctx = c.getContext('2d');
  if (ctx) { ctx.fillStyle = 'white'; ctx.fillRect(0,0,1,1); }
  const texC = await r.createTexture(c, { size: [1,1] });
  console.log('created from HTMLCanvasElement via data URL');

  // also via createTexture (encoded data URL)
  const texC2 = await r.createTexture(c.toDataURL());
  console.log('created from HTMLCanvasElement (createTexture)');

  // 4) OffscreenCanvas (if available)
  if (typeof OffscreenCanvas !== 'undefined') {
    const oc = new OffscreenCanvas(1,1);
    const oc2d = oc.getContext('2d');
    if (oc2d) { oc2d.fillStyle = 'white'; oc2d.fillRect(0,0,1,1); }
    const texD = await r.createTexture(oc, { size: [1,1] }); // raw bytes path
    console.log('created from OffscreenCanvas (raw bytes)');

    const blob = await oc.convertToBlob();
    const buf = await blob.arrayBuffer();
    const texD2 = await r.createTexture(new Uint8Array(buf)); // encoded bytes path
    console.log('created from OffscreenCanvas (encoded PNG bytes)');
  }

  // 5) Data URL treated as image URL
  const dataUrl = c.toDataURL();
  const texE = await r.createTexture(dataUrl);
  console.log('created from data URL');
});

// Run a smoke render but do not abort the page if it fails; continue to run generated examples
await withModule('platforms.web.healthcheck.shader|pass|frame|render.smoke', async () => {
  const renderer = new Renderer();
  const canvas = document.createElement('canvas');
  canvas.width = 64; canvas.height = 64;
  const target = await renderer.createTarget(canvas);
  const textureTarget = await renderer.createTextureTarget([64, 64]);

  const shader = new Shader(`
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
@group(0) @binding(1) var<uniform> resolution: vec2<f32>;
@fragment
fn main(_v: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 1.0, 1.0, 1.0);
}
`);

  shader.set("resolution", [64.0, 64.0]);

  console.log("shader before call:", shader);
  console.log("target before call:", target);

  console.log("shader, target");
  renderer.render(shader, target);
  console.log("shader after call:", shader);
  console.log("target after call:", target);

  console.log("shader, target 2");
  renderer.render(shader, target);
  console.log("shader after call 2:", shader);
  console.log("target after call 2:", target);

  console.log("shader, target 3");
  renderer.render(shader, target);
  console.log("shader after call 3:", shader);
  console.log("target after call 3:", target);

  console.log("shader, textureTarget");
  renderer.render(shader, textureTarget);

  const rpass = new Pass("single pass");
  rpass.addShader(shader);
  renderer.render(rpass, target);
  renderer.render(rpass, textureTarget);

  const rpass2 = new Pass("second pass");
  rpass2.addShader(shader);
  renderer.render([rpass, rpass2], target);
  renderer.render([rpass, rpass2], textureTarget);

  const res = shader.get("resolution");
  console.log(res);

  let image = await textureTarget.getImage();
  console.log(image);

  console.log(shader.listUniforms());
  console.log(shader.listKeys());
});

// Test texture creation and shader.set parity
await withModule('platforms.web.healthcheck.texture.smoke', async () => {
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([64, 64]);
    
    // Create 2x2 red-green-blue-white texture from raw RGBA bytes
    const pixels = new Uint8Array([
      255,0,0,255,    0,255,0,255,
      0,0,255,255,    255,255,255,255,
    ]);
    const tex = await renderer.createTexture(pixels, { size: [2, 2] });
    console.log('Created texture from raw RGBA bytes with explicit size');
    
    // Test setting texture on shader
    const shader = new Shader(`
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> resolution: vec2<f32>;

struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.,-1.), vec2<f32>(3.,-1.), vec2<f32>(-1.,3.));
    var uv = array<vec2<f32>, 3>(vec2<f32>(0.,1.), vec2<f32>(2.,1.), vec2<f32>(0.,-1.));
    var out: VOut;
    out.pos = vec4<f32>(p[i], 0., 1.);
    out.uv = uv[i];
    return out;
}
@fragment
fn main(v: VOut) -> @location(0) vec4<f32> {
    return textureSample(tex, samp, v.uv);
}
`);
    
    shader.set("tex", tex);
    shader.set("resolution", [64.0, 64.0]);
    console.log('Set texture on shader successfully');

    // A sampler reads back as a SamplerInfo, as in Python, Swift and Kotlin.
    const sampler = shader.get("samp");
    if (!(sampler instanceof fc.SamplerInfo) || sampler.comparison !== false) {
      throw new Error(`shader.get("samp") should be a SamplerInfo, got ${JSON.stringify(sampler)}`);
    }

    renderer.render(shader, target);
    const img = await target.getImage();
    console.log('Rendered textured shader:', img);

    // Other exported classes, and plain objects that copy their pointer, are
    // rejected instead of being read as a Texture. The bound texture survives.
    const pass = new Pass('not a texture');
    const notTextures = [
      ['a Shader', shader],
      ['a Pass', pass],
      ['a Mesh', new Mesh()],
      ['a plain object with a pointer', { __wbg_ptr: pass.__wbg_ptr }],
    ];
    for (const [label, value] of notTextures) {
      let threw = false;
      try {
        shader.set("tex", value);
      } catch (e) {
        threw = true;
        console.log(`shader.set rejected ${label}:`, e?.message ?? String(e));
      }
      if (!threw) {
        throw new Error(`shader.set("tex", ${label}) should throw`);
      }
    }
    renderer.render(shader, target);
    console.log('Texture binding intact after rejected sets');
});

// Mesh smoke: positions-only triangle
await withModule('platforms.web.healthcheck.mesh.smoke', async () => {
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([32, 32]);
    const shader = new Shader(`
struct VOut { @builtin(position) pos: vec4<f32> };
@vertex
fn vs_main(@location(0) pos: vec3<f32>) -> VOut {
  var out: VOut;
  out.pos = vec4<f32>(pos, 1.0);
  return out;
}
@fragment
fn main(_v: VOut) -> @location(0) vec4<f32> { return vec4<f32>(1.,0.,0.,1.); }
`);
    const pass = new Pass('mesh-basic');
    pass.addShader(shader);
    const mesh = new Mesh();
    mesh.addVertex(new Vertex([-0.5, -0.5, 0.0]));
    mesh.addVertex(new Vertex([ 0.5, -0.5, 0.0]));
    mesh.addVertex(new Vertex([ 0.0,  0.5, 0.0]));
    pass.addMesh(mesh);
    renderer.render(pass, target);
    const img = await target.getImage();
    console.log('mesh.basic image bytes:', img?.length || 0);
});

// Mesh smoke: two instances with offsets
// Instance attributes share the location namespace with vertex attributes.
// Vertex position occupies @location(0), so instance attribute "offset" must be at @location(1).
// Use Vertex.set to allocate location 1 for "offset", then createInstance to copy that layout.
await withModule('platforms.web.healthcheck.mesh.instances.smoke', async () => {
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([32, 32]);
    const shader = new Shader(`
struct VOut { @builtin(position) pos: vec4<f32> };
@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) offset: vec2<f32>) -> VOut {
  var out: VOut;
  let p = vec3<f32>(pos.xy + offset, pos.z);
  out.pos = vec4<f32>(p, 1.0);
  return out;
}
@fragment
fn main(_v: VOut) -> @location(0) vec4<f32> { return vec4<f32>(0.,1.,0.,1.); }
`);
    const mesh = new Mesh();
    mesh.addVertices([
      new Vertex([-0.5, -0.5, 0.0]),
      new Vertex([ 0.5, -0.5, 0.0]),
      new Vertex([ 0.0,  0.5, 0.0]),
    ]);
    // Use a template vertex with the "offset" property at location 1 (position = location 0).
    // createInstance() preserves the prop_locations so instance "offset" stays at location 1.
    const template = new Vertex([0.0, 0.0, 0.0]).set("offset", [0.0, 0.0]);
    mesh.addInstances([
      template.createInstance().set("offset", [0.0, 0.0]),
      template.createInstance().set("offset", [0.25, 0.0]),
    ]);
    shader.addMesh(mesh);
    const pass = new Pass('mesh-inst');
    pass.addShader(shader);
    renderer.render(pass, target);
    const img = await target.getImage();
    console.log('mesh.instances image bytes:', img?.length || 0);
});

// A plain number on a Vertex or Instance takes the type the shader declares at its location.
// The vertex stage compares the values, so every pixel is exactly green or red.
await withModule('platforms.web.healthcheck.vertex.types', async () => {
    const renderer = new Renderer();
    const typed = `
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
`;
    const corners = [[-1.0, -1.0], [3.0, -1.0], [-1.0, 3.0]];
    const green = async (label, shader) => {
      const target = await renderer.createTextureTarget([8, 8]);
      renderer.render(Pass.fromShader(label, shader), target);
      const image = await target.getImage();
      const pixel = Array.from(image.slice(0, 4));
      if (pixel.join() !== '0,255,0,255') throw new Error(`${label}: pixel ${pixel}, want green`);
    };

    // 2^24 + 1 only survives as an integer, so a float transport would draw red.
    const vertices = new Mesh();
    for (const corner of corners) {
      vertices.addVertex(new Vertex(corner).set('id', 16777217).set('cell', new Int32Array([-1, 2])));
    }
    const vertexShader = new Shader(typed);
    vertexShader.addMesh(vertices);
    await green('vertex numbers', vertexShader);

    const instanced = new Mesh();
    for (const corner of corners) instanced.addVertex(new Vertex(corner).set('cell', [-1, 2]));
    instanced.addInstance({ id: 16777217 });
    const instanceShader = new Shader(typed);
    instanceShader.addMesh(instanced);
    await green('instance numbers', instanceShader);

    // A value that doesn't fit the declared type fails the attach and names it.
    const rejects = (label, mesh, needle) => {
      try {
        new Shader(typed).addMesh(mesh);
      } catch (e) {
        if (!(e instanceof Error) || !e.message.includes(needle)) {
          throw new Error(`${label}: expected an Error naming "${needle}", got ${e?.message ?? e}`);
        }
        console.log(`${label} rejected:`, e.message);
        return;
      }
      throw new Error(`${label} should fail to attach`);
    };
    const negative = new Mesh();
    negative.addVertex(new Vertex([0.0, 0.0]).set('id', 7).set('cell', [0, 0]));
    negative.addVertex(new Vertex([1.0, 0.0]).set('id', -1).set('cell', [0, 0]));
    negative.addVertex(new Vertex([0.0, 1.0]).set('id', 7).set('cell', [0, 0]));
    rejects('-1 for a u32', negative, 'expected u32, got -1 at vertex 1');
    const fraction = new Mesh();
    fraction.addVertex(new Vertex([0.0, 0.0]).set('id', 7).set('cell', [2.5, 0]));
    fraction.addVertex(new Vertex([1.0, 0.0]).set('id', 7).set('cell', [0, 0]));
    fraction.addVertex(new Vertex([0.0, 1.0]).set('id', 7).set('cell', [0, 0]));
    rejects('2.5 for an i32', fraction, 'expected vec2<i32>, got 2.5');
    console.log('Vertex and Instance numbers take the shader types');
});

// Signal success for Playwright harness if we reached this point
// Push constants smoke: solid color via var<immediate>
await withModule('platforms.web.healthcheck.push_constant.smoke', async () => {
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([8, 8]);
    const shader = new Shader(`
struct PC { color: vec4<f32> };
var<immediate> pc: PC;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
  return vec4f(p[i], 0., 1.);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return pc.color; }
`);
    shader.set("pc.color", [1.0, 0.0, 0.0, 1.0]);
    renderer.render(shader, target);
    const img = await target.getImage();
    if (!(img && img.length >= 4)) throw new Error('push-constant image empty');
    const px = [img[0], img[1], img[2], img[3]];
    const expect = [255, 0, 0, 255];
    if (px[0] !== expect[0] || px[1] !== expect[1] || px[2] !== expect[2] || px[3] !== expect[3]) {
      throw new Error(`unexpected pixel ${px} != ${expect}`);
    }
});

// Shader.set shapes plain JS values to each uniform's declared WGSL type.
await withModule('platforms.web.healthcheck.shader.set.values', async () => {
    const shader = new Shader(`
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
`);
    const same = (label, got, want) => {
      const a = Array.from(got), b = Array.from(want);
      if (a.length !== b.length || a.some((v, i) => v !== b[i])) {
        throw new Error(`${label}: got [${a}], want [${b}]`);
      }
    };
    const rejects = (label, key, value) => {
      try {
        shader.set(key, value);
      } catch (e) {
        console.log(`shader.set rejected ${label}:`, e?.message ?? String(e));
        return;
      }
      throw new Error(`shader.set("${key}", ${label}) should throw`);
    };

    shader.set("count", 3);
    if (shader.get("count") !== 3) throw new Error(`u32 from a number: got ${shader.get("count")}`);
    shader.set("cell", [2, -1]);
    same("vec2<i32> from an array", shader.get("cell"), [2, -1]);
    shader.set("rot", [1, 2, 3, 4]);
    same("mat2x2 from four numbers", shader.get("rot"), [1, 2, 3, 4]);
    shader.set("offset", new Int32Array([5, 6]));
    same("vec2<f32> from an Int32Array", shader.get("offset"), [5, 6]);

    rejects("three numbers for a vec2", "offset", [1, 2, 3]);
    same("vec2 kept after a rejected set", shader.get("offset"), [5, 6]);
    rejects("3.5 for a u32", "count", 3.5);
    rejects("-1 for a u32", "count", -1);
    rejects("6 bytes for a vec2", "offset", new Uint8Array(6));
    shader.set("offset", new Uint8Array(new Float32Array([7, 8]).buffer));
    same("vec2<f32> from its bytes", shader.get("offset"), [7, 8]);

    const blob = Uint8Array.from({ length: 32 }, (_, i) => i);
    shader.set("particles", blob);
    same("storage root from a Uint8Array", shader.get("particles"), blob);

    shader.set("light.power", 0.5);
    const light = shader.get("light");
    if (!(light instanceof Uint8Array) || light.length !== 32) {
      throw new Error(`struct root should read as 32 bytes, got ${light}`);
    }
    same("struct root reads current bytes", new Float32Array(light.buffer, 16, 1), [0.5]);
});

// f16 uniforms take plain numbers and typed arrays, round them to the nearest f16 and read
// back as numbers and Float32Arrays. NaN, infinities and numbers past f16 throw. Nothing
// here renders, so it runs on WebGL2 too.
await withModule('platforms.web.healthcheck.shader.set.halves', async () => {
    const shader = new Shader(`enable f16;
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
}`);
    const same = (label, got, want) => {
      const a = Array.from(got), b = Array.from(want);
      if (a.length !== b.length || a.some((v, i) => v !== b[i])) {
        throw new Error(`${label}: got [${a}], want [${b}]`);
      }
    };

    shader.set('gain', 0.1);
    if (shader.get('gain') !== 0.0999755859375) throw new Error(`f16 from 0.1: got ${shader.get('gain')}`);
    shader.set('light.color', [1, 2, 3]);
    same('vec3<f16> struct field', shader.get('light.color'), [1, 2, 3]);
    shader.set('tint', new Float32Array([0.25, 0.5, 0.75, 1]));
    const tint = shader.get('tint');
    if (!(tint instanceof Float32Array)) throw new Error(`vec4<f16> should read as a Float32Array, got ${tint}`);
    same('vec4<f16> from a Float32Array', tint, [0.25, 0.5, 0.75, 1]);
    if (typeof Float16Array !== 'undefined') {
      shader.set('tint', new Float16Array([1, 0.5, 0.25, 0]));
      same('vec4<f16> from a Float16Array', shader.get('tint'), [1, 0.5, 0.25, 0]);
    }
    for (const [value, shown] of [[70000, '70000'], [NaN, 'NaN'], [Infinity, 'inf']]) {
      try {
        shader.set('gain', value);
      } catch (e) {
        if (e.name !== 'FragmentColorError' || !e.message.endsWith(`gain: expected f16, got ${shown}`)) {
          throw new Error(`shader.set('gain', ${value}) threw ${e.name}: ${e.message}`);
        }
        continue;
      }
      throw new Error(`shader.set('gain', ${value}) should throw`);
    }
    if (shader.get('gain') !== 0.0999755859375) throw new Error(`gain changed to ${shader.get('gain')}`);
});

// The JS shapes 0.12.6 brings in line with Rust, Python, Swift and Kotlin.
await withModule('platforms.web.healthcheck.parity', async () => {
    const renderer = new Renderer();
    const fail = (message) => { throw new Error(message); };
    const caught = (label, error) => {
      if (!(error instanceof Error)) fail(`${label} threw a ${typeof error}, not an Error`);
      console.log(`${label} threw:`, error.message);
    };
    const throws = (label, run) => {
      try { run(); } catch (e) { return caught(label, e); }
      fail(`${label} should throw`);
    };
    const rejects = async (label, run) => {
      try { await run(); } catch (e) { return caught(label, e); }
      fail(`${label} should reject`);
    };
    const same = (label, got, want) => {
      const a = Array.from(got), b = Array.from(want);
      if (a.length !== b.length || a.some((v, i) => v !== b[i])) fail(`${label}: got [${a}], want [${b}]`);
    };

    // Failures are Error objects, and a bad shader throws instead of falling back.
    throws('new Shader with invalid WGSL', () => new Shader('not wgsl'));
    await rejects('Shader.fetch with a number', () => Shader.fetch(42));
    throws('Shader.set on a missing key', () => Shader.default().set('missing', 1.0));

    // Scene.setPasses leaves the caller's passes usable.
    const first = new Pass('first');
    const second = new Pass('second');
    const scene = new Scene();
    scene.setPasses([first, second]);
    if (first.name() !== 'first' || second.name() !== 'second') fail('setPasses consumed its passes');
    if (scene.listPasses().length !== 2) fail('setPasses did not keep two passes');
    throws('Scene.setPasses with a number item', () => scene.setPasses([first, 1]));

    // Builder methods return the receiver.
    const mesh = new Mesh();
    mesh.addVertices([Vertex.pbr([0.0, 0.5, 0.0]), Vertex.pbr([-0.5, -0.5, 0.0]), Vertex.pbr([0.5, -0.5, 0.0])]);
    const model = new Model(mesh, new PbrMaterial());
    const camera = Camera.perspective(1.047, 1.0, 0.1, 100.0);
    const built = new Scene().add(model).add(camera).ambient([0.1, 0.1, 0.1]).noDefaultLight();
    if (built.models().length !== 1) fail('chained Scene.add lost the model');
    if (!(new Pass('chain').add(model) instanceof Pass)) fail('Pass.add should return the pass');

    // Indices, counts and dispatch sizes are whole numbers.
    throws('Scene.addTo(-1)', () => built.addTo(-1, model));
    throws('Scene.getPass(1.5)', () => built.getPass(1.5));
    throws('Mesh.setInstanceCount(-1)', () => mesh.setInstanceCount(-1));
    throws('Mesh.setIndices([0.5])', () => mesh.setIndices([0.5]));
    throws('Pass.setComputeDispatch(-1, 1, 1)', () => first.setComputeDispatch(-1, 1, 1));
    const occlusion = () => new PbrMaterial().occlusionMap();
    throws('MaterialMap.uv(1.5)', () => occlusion().uv(1.5));
    throws('MaterialMap.uv(-1)', () => occlusion().uv(-1));
    // A UV set past 1 is a whole number, but no texture can sample it.
    throws('MaterialMap.uv(2)', () => occlusion().uv(2));
    if (!(occlusion().uv(1) instanceof MaterialMap)) fail('MaterialMap.uv should return the map');

    // Size fields take only the numbers the constructor takes, and ScreenRegion has no setters.
    const extent = new fc.Size(64, 64);
    throws('Size.width = 2 ** 32 + 64', () => { extent.width = 2 ** 32 + 64; });
    throws('Size.height = -1', () => { extent.height = -1; });
    throws('Size.depth = NaN', () => { extent.depth = NaN; });
    if (extent.width !== 64 || extent.height !== 64 || extent.depth !== undefined) fail('a refused write changed the Size');
    extent.width = 32;
    extent.depth = 2;
    if (extent.width !== 32 || extent.depth !== 2) fail('Size fields did not take valid numbers');
    extent.depth = undefined;
    if (extent.depth !== undefined) fail('Size.depth = undefined did not clear the depth');

    // A size or region takes whole numbers, as counts do, and a fraction throws.
    throws('new Size(1.5, 2)', () => new fc.Size(1.5, 2));
    throws('Size.width = 1.5', () => { extent.width = 1.5; });
    throws('new ScreenRegion([0, 0], [1.5, 2])', () => new fc.ScreenRegion([0, 0], [1.5, 2]));
    throws('Pass.setViewport([0, 0, 1.5, 2])', () => first.setViewport([0, 0, 1.5, 2]));
    await rejects('createTextureTarget([1.5, 2])', () => renderer.createTextureTarget([1.5, 2]));
    // An ImageData brings its own size, so only a size that fails to read can reject.
    const pixels = new ImageData(new Uint8ClampedArray(8), 2, 1);
    await rejects('createTexture(ImageData, [1.5, 2])', () => renderer.createTexture(pixels, [1.5, 2]));
    await rejects('createTexture(ImageData, { width: 1.5, height: 2 })',
      () => renderer.createTexture(pixels, { width: 1.5, height: 2 }));

    // A color or vector item that is NaN, an infinity or past the 32-bit float range
    // throws, and the message names the call, as in every binding.
    // Checks that `run` throws an error whose message names `label`, and, given `name`,
    // whose class is `name`.
    const named = (label, run, name) => {
      try { run(); } catch (e) {
        caught(label, e);
        if (!e.message.includes(label)) fail(`${label} threw "${e.message}", which doesn't name the call`);
        if (name && e.name !== name) fail(`${label} threw a ${e.name}, not a ${name}`);
        return;
      }
      fail(`${label} should throw`);
    };
    named('Light.point: position', () => Light.point([1e39, 0, 0], [1, 1, 1]));
    named('Light.setColor', () => Light.point([0, 1, 0], [1, 1, 1]).setColor([NaN, 0, 0]));
    named('Pass.setClearColor', () => first.setClearColor([0, Infinity, 0]));
    named('Scene.ambient', () => new Scene().ambient(new Float32Array([0, -Infinity, 0])));
    named('Model.translate', () => model.translate([0, 1e39, 0]));
    named('Model.rotate: axis', () => model.rotate([0, NaN, 0], 1));
    named('Camera.lookAt: up', () => camera.lookAt([0, 0, 5], [0, 0, 0], [0, 1e39, 0]));
    named('PbrMaterial.baseColor', () => new PbrMaterial().baseColor([1, 1, NaN, 1]));
    named('PbrMaterial.uvTransform: offset', () => new PbrMaterial().uvTransform([1e39, 0], [1, 1], 0));
    named('MaterialMap.transform: scale', () => occlusion().transform([0, 0], [Infinity, 1], 0));
    // A material factor or a UV rotation follows the same rule.
    named('PbrMaterial.metallic: value', () => new PbrMaterial().metallic(NaN));
    named('PbrMaterial.alphaCutoff: value', () => new PbrMaterial().alphaCutoff(1e39));
    named('UnlitMaterial.baseColor', () => new UnlitMaterial().baseColor([1, NaN, 1, 1]));
    named('UnlitMaterial.alphaCutoff: value', () => new UnlitMaterial().alphaCutoff(Infinity));
    named('ToonMaterial.highlight', () => new ToonMaterial().highlight([1, NaN, 1]));
    named('ToonMaterial.rimWidth: value', () => new ToonMaterial().rimWidth(-Infinity));
    named('ToonMaterial.bands: count', () => new ToonMaterial().bands(1.5));
    named('PbrMaterial.uvTransform: rotation', () => new PbrMaterial().uvTransform([0, 0], [1, 1], Infinity));
    named('MaterialMap.transform: rotation', () => occlusion().transform([0, 0], [1, 1], -Infinity));
    // So does a light's intensity or cone angle, and a rotation angle,
    // and a refused call leaves the light and the transform as they were.
    const dimmer = Light.point([0, 1, 0], [1, 1, 1]).setIntensity(2.5);
    named('Light.setIntensity: value', () => dimmer.setIntensity(NaN));
    named('Light.setIntensity: value', () => dimmer.setIntensity(1e39));
    if (dimmer.intensity() !== 2.5) fail(`a refused setIntensity changed the intensity to ${dimmer.intensity()}`);
    const cone = Light.spot([0, 1, 0], [0, -1, 0], [1, 1, 1]);
    named('Light.setConeAngles: inner_radians', () => cone.setConeAngles(Infinity, 0.5));
    named('Light.setConeAngles: outer_radians', () => cone.setConeAngles(0.1, NaN));
    const turned = Array.from(model.transform(), (column) => Array.from(column));
    named('Model.rotate: radians', () => model.rotate([0, 1, 0], 1e39));
    // An axis of length 0 has no direction, which Rust refuses with its own message.
    named('Model::rotate: axis has length 0', () => model.rotate([0, 0, 0], 1));
    // A light direction of length 0 points nowhere, and finite moves that carry a
    // transform past the f32 range are refused, each with Rust's message.
    named('Light::directional: direction has length 0', () => Light.directional([0, 0, 0], [1, 1, 1]));
    const far = new Model(new Mesh(), new PbrMaterial());
    far.translate([3e38, 0, 0]);
    named('Model::translate would carry the transform past the f32 range', () => far.translate([3e38, 0, 0]));
    same('a refused rotate', model.transform().map((column) => Array.from(column)).flat(), turned.flat());
    // A float vector is an array or a Float32Array, as a color is.
    named('Light.point: color', () => Light.point([0, 1, 0], new Float64Array([1, 1, 1])));
    // A vertex position and a Quad corner follow the same rule.
    named('Vertex: position', () => new Vertex([1e39, 0, 0]));
    named('Vertex: position', () => new Vertex(NaN));
    named('Vertex: position', () => new Vertex(new Float64Array([0, 0, 0])));
    named('Vertex.pbr: position', () => Vertex.pbr([0, Infinity, 0]));
    named('Quad: min', () => new fc.Quad([NaN, 0], [1, 1]));
    named('Quad: max', () => new fc.Quad([0, 0], new Float64Array([1, 1])));
    named('Mesh.addVertex: vertex', () => new Mesh().addVertex([0, 1e39, 0]));
    named('Mesh.addVertex: vertex', () => new Mesh().addVertex([[0, NaN, 0], [0, 0]]));
    named('Mesh.addVertices: vertex 1', () => new Mesh().addVertices([[0, 0, 0], [-Infinity, 0, 0]]));
    // A position given in parts is a float vector too, so it takes an array or a Float32Array.
    named('Mesh.addVertex: vertex: position', () => new Mesh().addVertex([new Float64Array([0, 0, 0]), [0, 0]]));
    named('Mesh.addVertices: vertex 0: position', () => new Mesh().addVertices([[new Int32Array([0, 0, 0]), [0, 0]]]));
    named('Mesh.fromVertices: vertex 0: position',
      () => Mesh.fromVertices([[new Uint8Array([0, 0, 0]), [0, 0], [1, 1, 1, 1]]]));
    // Parts take 3, 2 and 4 numbers under the float vector rule,
    // and each error names the call, the vertex and the part.
    named('Mesh.addVertex: vertex: position', () => new Mesh().addVertex([[0, 0], [0, 0]]));
    named('Mesh.addVertex: vertex: uv', () => new Mesh().addVertex([[0, 0, 0], [0, 0, 0]]));
    named('Mesh.addVertices: vertex 0: color', () => new Mesh().addVertices([[[0, 0, 0], [0, 0], [1, 1, 1]]]));
    named('Mesh.fromVertices: vertex 0: uv', () => Mesh.fromVertices([[[0, 0, 0], {}]]));
    named('Mesh.addVertex: vertex', () => new Mesh().addVertex([[0, 0, 0], [0, 0], [1, 1, 1, 1], [0]]));
    named('Mesh.addVertex: vertex: uv: item 0', () => new Mesh().addVertex([[0, 0, 0], [1e39, 0]]));
    named('Mesh.addVertex: vertex: uv: item 1', () => new Mesh().addVertex([[0, 0, 0], [0, NaN], [1, 1, 1, 1]]));
    named('Mesh.addVertices: vertex 1: color: item 3',
      () => new Mesh().addVertices([[0, 0, 0], [[0, 0, 0], [0, 0], [1, 1, 1, Infinity]]]));
    named('Mesh.fromVertices: vertex 0: uv', () => Mesh.fromVertices([[[0, 0, 0], new Float64Array([0, 0])]]));
    named('Mesh.addVertex: vertex: color', () => new Mesh().addVertex([[0, 0, 0], [0, 0], new Uint8Array(4)]));
    new Mesh().addVertex([new Float32Array([0, 0, 0]), [0, 1]]);
    new Mesh().addVertex([[0, 0, 0], new Float32Array([0, 1]), new Float32Array([1, 1, 1, 1])]);
    // A matrix takes the float vector forms too, flat or as four columns.
    const identity = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]];
    named('Model.setTransform', () => model.setTransform(new Float64Array(16)));
    named('Model.setTransform: column 2', () => model.setTransform([identity[0], identity[1], new Int32Array(4), identity[3]]));
    named('Model.setTransform', () => model.setTransform(new Array(15).fill(0)));
    named('Model.setTransform', () => model.setTransform(identity.slice(0, 3)));
    named('Model.setTransform: column 1', () => model.setTransform([identity[0], [0, 1, 0], identity[2], identity[3]]));
    // Each number of a matrix is a float vector item, so NaN, an infinity or 1e39 throws.
    named('Model.setTransform: column 3: item 0', () => model.setTransform([identity[0], identity[1], identity[2], [1e39, 0, 0, 1]]));
    named('Model.setTransform: item 0', () => model.setTransform(new Array(16).fill(NaN)));
    named('Model.setTransform: item 15', () => model.setTransform(new Float32Array(16).fill(1).fill(Infinity, 15)));
    model.setTransform(new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]));
    model.setTransform(identity.map((column) => new Float32Array(column)));
    model.setTransform(identity);
    if (!(new fc.Quad(new Float32Array([0, 0]), [1, 1]) instanceof fc.Quad)) fail('Quad took no Float32Array');
    if (!(new Vertex(0.5) instanceof Vertex)) fail('Vertex took no single number');
    if (!(Light.point([0, 1, 0], new Float32Array([1, 1, 1])) instanceof Light)) fail('Light.point took no Float32Array');

    // A region or viewport with a width or height of 0 throws an InvalidInputError, as Python
    // raises, and an argument of the wrong type throws a TypeError, as Python raises one.
    // The release build the npm package ships checks no argument types in its glue, so each
    // reader checks its own, and a promise rejects with the same names a call throws.
    throws('new ScreenRegion([0, 0], [0, 4])', () => new fc.ScreenRegion([0, 0], [0, 4]));
    const writable = await renderer.createTexture(new Uint8Array(16), [2, 2]);
    const sized = await renderer.createTextureTarget([4, 4]);
    for (const [label, run, name] of [
      ['new ScreenRegion([0, 0], [0, 4])', () => new fc.ScreenRegion([0, 0], [0, 4]), 'InvalidInputError'],
      ['new ScreenRegion([0, 0], [1.5, 2])', () => new fc.ScreenRegion([0, 0], [1.5, 2]), 'InvalidInputError'],
      ['Pass.setViewport([-1, 4])', () => first.setViewport([-1, 4]), 'InvalidInputError'],
      ['Pass.setViewport([1, 2, 3, 4, 5])', () => first.setViewport([1, 2, 3, 4, 5]), 'InvalidInputError'],
      ['Pass.setComputeDispatch(-1, 1, 1)', () => first.setComputeDispatch(-1, 1, 1), 'InvalidInputError'],
      ['createTexture([1, 300], [1, 2])', () => renderer.createTexture([1, 300], [1, 2]), 'InvalidInputError'],
      ["Pass.add('nope')", () => first.add('nope'), 'TypeError'],
      ["Pass.addShader('nope')", () => first.addShader('nope'), 'TypeError'],
      ['Scene.addPass(1)', () => new fc.Scene().addPass(1), 'TypeError'],
      ['new Model(mesh, {})', () => new Model(mesh, {}), 'TypeError'],
      ['new Model(mesh, 42)', () => new Model(mesh, 42), 'TypeError'],
      ['new Shader(42)', () => new Shader(42), 'TypeError'],
      ['Shader.fetch(42)', () => Shader.fetch(42), 'TypeError'],
      ["Shader.set('k', 'red')", () => Shader.default().set('k', 'red'), 'TypeError'],
      ["Shader.set('k', null)", () => Shader.default().set('k', null), 'TypeError'],
      ["Shader.set('k', mesh)", () => Shader.default().set('k', mesh), 'TypeError'],
      ['Shader.set(42, 1)', () => Shader.default().set(42, 1), 'TypeError'],
      ["Pass.setViewport('full')", () => first.setViewport('full'), 'TypeError'],
      ["Pass.setViewport(['a', 0, 4, 4])", () => first.setViewport(['a', 0, 4, 4]), 'TypeError'],
      ["Pass.setComputeDispatch('a', 1, 1)", () => first.setComputeDispatch('a', 1, 1), 'TypeError'],
      ['new Pass(42)', () => new Pass(42), 'TypeError'],
      ["new Size('a', 2)", () => new fc.Size('a', 2), 'TypeError'],
      ["TextureTarget.resize('big')", () => sized.resize('big'), 'TypeError'],
      ["createTextureTarget(['a', 4])", () => renderer.createTextureTarget(['a', 4]), 'TypeError'],
      ['createTexture(42)', () => renderer.createTexture(42), 'TypeError'],
      ["createTexture(['a'], [1, 1])", () => renderer.createTexture(['a'], [1, 1]), 'TypeError'],
      ["Texture.write('abc')", () => writable.write('abc'), 'TypeError'],
      ["Texture.writeRegion(bytes, 'nope')", () => writable.writeRegion(new Uint8Array(4), 'nope'), 'TypeError'],
      ["Texture.writeRegion(bytes, ['a', 1])", () => writable.writeRegion(new Uint8Array(4), ['a', 1]), 'TypeError'],
      ["Texture.resize({ width: 'a', height: 2 })", () => writable.resize({ width: 'a', height: 2 }), 'TypeError'],
      ["readTexture('x')", () => renderer.readTexture('x'), 'TypeError'],
      ["unregisterTexture('a')", () => renderer.unregisterTexture('a'), 'TypeError'],
      ['PbrMaterial.metallic(null)', () => new PbrMaterial().metallic(null), 'TypeError'],
      ["Model.setVisible('yes')", () => model.setVisible('yes'), 'TypeError'],
      ["Camera.setAspect('wide')", () => camera.setAspect('wide'), 'TypeError'],
      ["Light.setIntensity('x')", () => Light.point([0, 1, 0], [1, 1, 1]).setIntensity('x'), 'TypeError'],
      ['Light.setIntensity(NaN)', () => Light.point([0, 1, 0], [1, 1, 1]).setIntensity(NaN), 'InvalidInputError'],
      ['Model.rotate([0, 0, 0], 1)', () => model.rotate([0, 0, 0], 1), 'InvalidInputError'],
      ["SamplerOptions.repeatX = 'yes'", () => { new fc.SamplerOptions().repeatX = 'yes'; }, 'TypeError'],
      ["new SamplerOptions('yes')", () => new fc.SamplerOptions('yes'), 'TypeError'],
      ['Mesh.addVertex with 4 parts', () => new Mesh().addVertex([[0, 0, 0], [0, 0], [1, 1, 1, 1], [0]]), 'TypeError'],
      // Another class where a size or region goes is the wrong type, and an object without
      // the fields is a value error, as Python raises for a dict.
      ['createTextureTarget(mesh)', () => renderer.createTextureTarget(new Mesh()), 'TypeError'],
      ["TextureTarget.resize(new Pass('p'))", () => sized.resize(new Pass('p')), 'TypeError'],
      ['Texture.writeRegion(bytes, mesh)', () => writable.writeRegion(new Uint8Array(4), new Mesh()), 'TypeError'],
      ['Pass.setViewport(mesh)', () => first.setViewport(new Mesh()), 'TypeError'],
      ['createTextureTarget({})', () => renderer.createTextureTarget({}), 'InvalidInputError'],
      // A DataView holds bytes, not numbers.
      ['createTextureTarget(DataView)', () => renderer.createTextureTarget(new DataView(new ArrayBuffer(8))), 'TypeError'],
      ['Pass.setViewport(DataView)', () => first.setViewport(new DataView(new ArrayBuffer(8))), 'TypeError'],
      ['Mesh.setIndices(DataView)', () => new Mesh().setIndices(new DataView(new ArrayBuffer(8))), 'TypeError'],
      // A texture id past 2**64 - 1 is a value error, never the largest id.
      ['readTexture(2 ** 64)', () => renderer.readTexture(2 ** 64), 'InvalidInputError'],
      ['unregisterTexture(2 ** 64)', () => renderer.unregisterTexture(2 ** 64), 'InvalidInputError'],
      // An object that free() released is no value a call can take, though its type is right.
      ['Pass.addShader(freed)', () => { const shader = Shader.default(); shader.free(); new Pass('p').addShader(shader); }, 'InvalidInputError'],
      ["TextureId.id = 7n", () => { 'use strict'; writable.id().id = 7n; }, 'TypeError'],
    ]) {
      try { await run(); } catch (e) {
        if (e.name !== name) fail(`${label} threw ${e.name}, not ${name}`);
        if (name === 'TypeError' && !(e instanceof TypeError)) fail(`${label} threw no TypeError`);
        if (e.message.includes('JsValue(')) fail(`${label} printed a Rust value: ${e.message}`);
        continue;
      }
      fail(`${label} should throw`);
    }
    // Each error names the call, and the item for a list, in JavaScript's own words.
    for (const [label, run, words] of [
      ["Mipmap.level('a')", () => Mipmap.build(new Uint8Array(16), TextureFormat.Rgba8Unorm, [2, 2]).level('a'), 'Mipmap.level: index must be a number, got string'],
      ["Mesh.setIndices([0, 1, 'x'])", () => new Mesh().setIndices([0, 1, 'x']), 'Mesh.setIndices: item 2 must be a number, got string'],
      ['new Pass(42)', () => new Pass(42), 'Pass: name must be a string, got number'],
      ["Shader.set('k', mesh)", () => Shader.default().set('k', new Mesh()), 'expected a Texture, got Mesh'],
    ]) {
      try { await run(); } catch (e) {
        if (!e.message.includes(words)) fail(`${label} threw "${e.message}", not "${words}"`);
        continue;
      }
      fail(`${label} should throw`);
    }
    // An argument of the wrong type throws a TypeError that names the call, and the parameter or
    // the item, with the text Python raises in check_type_messages, in JavaScript's own spellings.
    const typeTarget = await renderer.createTextureTarget([4, 4]);
    const typeLight = Light.point([0, 1, 0], [1, 1, 1]);
    const instance = 'expected an Instance, a Vertex, or an object of named attributes';
    const sampler = 'sampler options must be a SamplerOptions or { repeatX?, repeatY?, smooth?, compare? }';
    for (const [run, message] of [
      [() => renderer.createTextureTarget('big'),
        'Renderer.createTextureTarget: a size is [w, h], [w, h, d], a Size or { width, height, depth? }, got string'],
      [() => writable.resize({ width: 'a', height: 2 }), 'Texture.resize: size: width must be a number, got string'],
      [() => writable.setSamplerOptions(1), `Texture.setSamplerOptions: ${sampler}, got number`],
      [() => writable.setSamplerOptions([true]), `Texture.setSamplerOptions: ${sampler}, got array`],
      [() => writable.setSamplerOptions(new Mesh()), `Texture.setSamplerOptions: ${sampler}, got Mesh`],
      [() => renderer.createTexture(new Uint8Array(16), { size: [2, 2], sampler: 'x' }),
        `Renderer.createTexture: ${sampler}, got string`],
      [() => writable.setSamplerOptions({ repeatX: 'yes' }), 'Texture.setSamplerOptions: repeatX must be a boolean, got string'],
      [() => new fc.SamplerOptions(undefined, undefined, undefined, true),
        'SamplerOptions: compare must be a CompareFunction, got boolean'],
      [() => first.setViewport('all'),
        'Pass.setViewport: a region is [w, h], [x, y, w, h], [[x, y], [w, h]], { x, y, width, height } or a ScreenRegion, got string'],
      [() => first.setViewport({ x: 0, y: 0, width: '4', height: 4 }), 'Pass.setViewport: width must be a number, got string'],
      [() => new Pass('p').addShader(42), 'Pass.addShader: shader must be a Shader, got number'],
      [() => new Shader(42), 'Shader: input must be a string or an array of strings, got number'],
      [() => new Shader(['a', 1]), 'Shader: input array contains a non-string element'],
      [() => Scene.load(42),
        'Scene.load: expected a path, or the bytes of a .glb file as an ArrayBuffer or a typed array, got number'],
      [() => new Scene().addTo([], typeLight), 'Scene.addTo: target must be an index or a name, got array'],
      [() => Pass.fromShader('p', 42), 'Pass.fromShader: shader must be a Shader, got number'],
      [() => new Model(42, new PbrMaterial()), 'Model: mesh must be a Mesh, got number'],
      [() => new Scene().addPass(42), 'Scene.addPass: pass must be a Pass, got number'],
      [() => new Scene().setDefaultCamera(typeLight), 'Scene.setDefaultCamera: camera must be a Camera, got Light'],
      [() => new PbrMaterial().alphaMode('blend'), 'PbrMaterial.alphaMode: mode must be an AlphaMode, got string'],
      [() => renderer.createStorageTexture([4, 4], null),
        'Renderer.createStorageTexture: format must be a TextureFormat, got null'],
      [() => renderer.createTexture(new Uint8Array(16), { size: [2, 2], format: 'rgba8' }),
        'Renderer.createTexture: format must be a TextureFormat, got string'],
      [() => renderer.render(new Pass('p'), 42),
        'Renderer.render: target must be a WindowTarget or a TextureTarget, got number'],
      [() => renderer.render(42, typeTarget),
        'Renderer.render: expected a Shader, Pass, Mesh, Scene, or an array of them, got number'],
      [() => renderer.render([new Pass('p'), 'x'], typeTarget),
        'Renderer.render: item 1: expected a Shader, Pass, Mesh, or Scene, got string'],
      [() => new Mesh().addInstances(1), 'Mesh.addInstances: items must be an array of instances, got number'],
      [() => Mesh.fromVertices(1), 'Mesh.fromVertices: vertices must be an array of vertices, got number'],
      [() => new Mesh().setIndices('012'), 'Mesh.setIndices: indices must be an array of numbers, got string'],
      [() => new Scene().setPasses(1), 'Scene.setPasses: passes must be an array of passes, got number'],
      [() => new Scene().setPasses([new Pass('a'), 1]), 'Scene.setPasses: item 1 must be a Pass, got number'],
      [() => Shader.default().removeMeshes('x'), 'Shader.removeMeshes: list must be an array of meshes, got string'],
      [() => Shader.default().removeMeshes([1]), 'Shader.removeMeshes: item 0 must be a Mesh, got number'],
      [() => new Mesh().addInstance(3), `Mesh.addInstance: ${instance}, got number`],
      [() => new Mesh().addInstances([new Instance(), 3]), `Mesh.addInstances: instance 1: ${instance}, got number`],
      [() => renderer.readTexture('x'), 'Renderer.readTexture: texture_id must be a TextureId or a whole number, got string'],
      [() => renderer.createTexture(new Uint8Array(16), { size: [2, 2], mipmaps: 'x' }),
        'Renderer.createTexture: mipmaps must be a boolean, got string'],
      [() => new PbrMaterial().doubleSided('x'), 'PbrMaterial.doubleSided: value must be a boolean, got string'],
      [() => new Model(new Mesh(), new PbrMaterial()).setVisible('yes'), 'Model.setVisible: visible must be a boolean, got string'],
      [() => new fc.SamplerOptions('yes'), 'SamplerOptions: repeat_x must be a boolean, got string'],
      [() => renderer.unregisterTexture(null),
        'Renderer.unregisterTexture: texture_id must be a TextureId or a whole number, got null'],
      [() => Scene.load(new Uint8Array(0), { cameras: 'x' }), 'Scene.load: cameras must be a boolean, got string'],
      // Python takes cameras and lights as keywords, so only JavaScript has an options object.
      [() => Scene.load(new Uint8Array(0), 5), 'Scene.load: options must be an object of cameras and lights, got number'],
      [() => Scene.load(new Uint8Array(0), [false, false]),
        'Scene.load: options must be an object of cameras and lights, got array'],
      [() => Scene.load(new Uint8Array(0), new Mesh()), 'Scene.load: options must be an object of cameras and lights, got Mesh'],
      // A string parameter names the call and the parameter.
      [() => new Pass(42), 'Pass: name must be a string, got number'],
      [() => Pass.compute(42), 'Pass.compute: name must be a string, got number'],
      [() => Pass.fromShader(42, Shader.default()), 'Pass.fromShader: name must be a string, got number'],
      [() => new Scene().findPass(42), 'Scene.findPass: name must be a string, got number'],
      [() => renderer.readStorage(Shader.default(), 42), 'Renderer.readStorage: binding must be a string, got number'],
      [() => Shader.setRegistry(42), 'Shader.setRegistry: base_url must be a string, got number'],
      [() => Shader.default().set(42, 1), 'Shader.set: key must be a string, got number'],
      [() => Shader.default().get(42), 'Shader.get: key must be a string, got number'],
      [() => new Vertex([0, 0]).set(42, 1), 'Vertex.set: key must be a string, got number'],
      [() => new Instance().set(42, 1), 'Instance.set: key must be a string, got number'],
      // A compare function is the enum, which JavaScript holds as a number, and never its name.
      [() => new fc.SamplerOptions(undefined, undefined, undefined, 'less'),
        'SamplerOptions: compare must be a CompareFunction, got string'],
      [() => { new fc.SamplerOptions().compare = 'less'; }, 'SamplerOptions.compare must be a CompareFunction, got string'],
      [() => { new fc.SamplerOptions().repeatX = 1; }, 'SamplerOptions.repeatX must be a boolean, got number'],
      [() => new fc.ScreenRegion(5, [4, 4]), 'ScreenRegion: origin takes two numbers, got number'],
    ]) {
      try { await run(); } catch (e) {
        if (!(e instanceof TypeError)) fail(`"${message}" came as ${e.name}`);
        if (e.message !== message) fail(`threw "${e.message}", not "${message}"`);
        continue;
      }
      fail(`"${message}" should throw`);
    }
    // A size or region that holds the wrong numbers throws an InvalidInputError that names the call,
    // and the item or the key, with the text Python raises in check_value_messages.
    const whole = 'must be a whole number from 0 to 4294967295, got -1';
    for (const [run, message] of [
      [() => new fc.ScreenRegion([0, 0], [0, 4]), 'ScreenRegion: a region needs a width and a height of at least 1, got 0 by 4'],
      [() => new fc.ScreenRegion([2 ** 32 - 1, 0], [5, 5]),
        'ScreenRegion: a region at 4294967295, 0 sized 5 by 5 reaches past 4294967295'],
      // The far edge is checked before a side of 0, in every binding.
      [() => new fc.ScreenRegion([2 ** 32 - 1, 0], [5, 0]),
        'ScreenRegion: a region at 4294967295, 0 sized 5 by 0 reaches past 4294967295'],
      [() => new fc.ScreenRegion([0, 0, 0], [4, 4]), 'ScreenRegion: origin takes two numbers, got 3'],
      [() => new fc.ScreenRegion([-1, 0], [4, 4]), `ScreenRegion: origin: item 0 ${whole}`],
      [() => first.setViewport([0, 0, 0, 4]), 'Pass.setViewport: a region needs a width and a height of at least 1, got 0 by 4'],
      [() => first.setViewport([1, 2, 3]), 'Pass.setViewport: a region takes [w, h] or [x, y, w, h], got 3 numbers'],
      [() => first.setViewport([-1, 4]), `Pass.setViewport: item 0 ${whole}`],
      [() => first.setViewport([[0, 0], [4, 4, 4]]), 'Pass.setViewport: size takes two numbers, got 3'],
      [() => first.setViewport({ x: -1, y: 0, width: 4, height: 4 }), `Pass.setViewport: x ${whole}`],
      [() => first.setViewport({ minX: 8, minY: 0, maxX: 2, maxY: 4 }),
        'Pass.setViewport: a region needs each max past its min, got x from 8 to 2 and y from 0 to 4'],
      [() => renderer.createTextureTarget([4, 4, 4, 4]), 'Renderer.createTextureTarget: a size takes 2 or 3 numbers, got 4'],
      [() => renderer.createTextureTarget([-1, 4]), `Renderer.createTextureTarget: size: item 0 ${whole}`],
      [() => renderer.createTextureTarget({ width: 4 }), 'Renderer.createTextureTarget: a size object needs a width and a height'],
      [() => new fc.Size(-1, 2), `Size: width ${whole}`],
      [() => { new fc.Size(4, 2).depth = -1; }, `Size.depth ${whole}`],
      // The region reads before the bytes, in every binding.
      [() => writable.writeRegion([300], [1, 2, 3]), 'Texture.writeRegion: a region takes 2, 4 or 6 numbers, got 3'],
      [() => writable.writeRegion(new Uint8Array(4), [-1, 0, 1, 1]), `Texture.writeRegion: item 0 ${whole}`],
      [() => writable.writeRegion(new Uint8Array(4), { x: 0, y: 0, width: 1 }),
        'Texture.writeRegion: a region needs its width and height, or min and max bounds'],
      [() => writable.writeRegion(new Uint8Array(4), { minX: 2, maxX: 1, maxY: 1 }),
        'Texture.writeRegion: max x (1) must be greater than min x (2)'],
      // A source reads before its size, and a chain's size before its bytes, in every binding.
      [() => renderer.createTexture([0, 0, 0, 0, 0, 0, 0, 300], [1, 2, 3, 4]),
        'Renderer.createTexture: item 7 must be a whole number from 0 to 255, got 300'],
      [() => Mipmap.build([300], TextureFormat.Rgba8Unorm, [1, 2, 3, 4]), 'Mipmap.build: a size takes 2 or 3 numbers, got 4'],
      [() => writable.writeRegion([300]), 'Texture.writeRegion: data: item 0 must be a whole number from 0 to 255, got 300'],
      // JavaScript holds the enum as a number, so only a number past it can fail this way.
      [() => new fc.SamplerOptions(undefined, undefined, undefined, 9), 'SamplerOptions: compare: 9 is not a CompareFunction'],
    ]) {
      try { await run(); } catch (e) {
        if (e.name !== 'InvalidInputError') fail(`"${message}" came as ${e.name}`);
        if (e.message !== message) fail(`threw "${e.message}", not "${message}"`);
        continue;
      }
      fail(`"${message}" should throw`);
    }
    // SamplerOptions reads and writes its fields in camelCase, as JavaScript spells every property.
    const sampling = new fc.SamplerOptions(true, false, false, fc.CompareFunction.LessEqual);
    sampling.repeatY = true;
    if (!sampling.repeatX || !sampling.repeatY || sampling.smooth || sampling.compare !== fc.CompareFunction.LessEqual) {
      fail('SamplerOptions fields did not read back');
    }
    // A string reads with U+FFFD for each lone surrogate, as Python reads a str.
    if (new Pass('\ud800').name() !== '\ufffd') fail('Pass kept a lone surrogate in its name');
    if (new Pass('\ud83d\ude00').name() !== '\u{1f600}') fail('Pass split a surrogate pair in its name');
    // A viewport takes an object of its box or its bounds, as Python takes a dict.
    for (const fields of [
      { x: 0, y: 0, width: 4, height: 4 },
      { minX: 2, minY: 2, maxX: 6, maxY: 6 },
      { min_x: 0, min_y: 0, max_x: 4, max_y: 4 },
      // A key set to null counts as missing, as None does in Python.
      { minX: null, min_x: 0, min_y: 0, max_x: 4, max_y: 4 },
      { x: 0, y: 0, width: 4, height: 4, min_x: null },
    ]) {
      new Pass('object').setViewport(fields);
    }
    // An object is a form the call takes, so one that holds neither form whole is a value error.
    const keys = 'Pass.setViewport: a region object needs x, y, width and height, or minX, minY, maxX and maxY';
    for (const fields of [{ x: 0, y: 0, width: 4 }, {}, { minX: 0, minY: 0, maxX: 4 }]) {
      try { first.setViewport(fields); } catch (e) {
        if (e.name !== 'InvalidInputError') fail(`setViewport(${JSON.stringify(fields)}) threw ${e.name}`);
        if (e.message !== keys) fail(`threw "${e.message}", not "${keys}"`);
        continue;
      }
      fail(`setViewport(${JSON.stringify(fields)}) should throw`);
    }
    // A viewport takes an origin and a size as two pairs, as Rust's ((x, y), (w, h)) does.
    first.setViewport([[8, 0], [2, 4]]);
    throws('Pass.setViewport([[0, 0], [0, 4]])', () => first.setViewport([[0, 0], [0, 4]]));
    throws('Pass.setViewport([0, 0, 0, 4])', () => first.setViewport([0, 0, 0, 4]));
    throws('Pass.setViewport([4, 0])', () => first.setViewport([4, 0]));
    throws('Pass.setViewport({ minX: 2, minY: 2, maxX: 2, maxY: 6 })',
      () => first.setViewport({ minX: 2, minY: 2, maxX: 2, maxY: 6 }));
    // A region whose max lies before its min throws, never swapped back.
    throws('Pass.setViewport({ minX: 8, minY: 0, maxX: 2, maxY: 4 })',
      () => first.setViewport({ minX: 8, minY: 0, maxX: 2, maxY: 4 }));
    const region = new fc.ScreenRegion([0, 0], [64, 64]);
    region.max_x = -1;
    if (region.maxX !== 64) fail(`ScreenRegion.max_x wrote ${region.maxX} past the checks`);

    // Pass.require takes a Scene, and throws on anything it can't render.
    const compose = new Pass('compose');
    compose.require(built);
    throws('Pass.require with a string', () => compose.require('nope'));
    throws('Pass.require with a string item', () => compose.require([first, 'nope']));

    // An array renders as one frame, and load takes an array.
    const target = await renderer.createTextureTarget([8, 8]);
    await renderer.load([Shader.default(), built]);
    renderer.render([Shader.default(), Shader.default()], target);
    throws('render with a string item', () => renderer.render([Shader.default(), 'x'], target));

    // A clear color takes numbers as given, as in every other language, and refuses anything else.
    throws('Pass.setClearColor([undefined, 0, 0])', () => first.setClearColor([undefined, 0, 0]));
    throws("Pass.setClearColor(['1', 0, 0])", () => first.setClearColor(['1', 0, 0]));
    throws('Pass.setClearColor([NaN, 0, 0])', () => first.setClearColor([NaN, 0, 0]));
    throws("Pass.setClearColor({ r: 1, g: 0, b: 0 })", () => first.setClearColor({ r: 1, g: 0, b: 0 }));
    throws("Pass.setClearColor('#ff8800')", () => first.setClearColor('#ff8800'));
    throws('Pass.setClearColor([0, 0])', () => first.setClearColor([0, 0]));
    const clear = Pass.fromShader('clear', Shader.default());
    clear.setViewport([0, 0, 1, 1]);
    clear.setClearColor([1.2, 0.5, 0.25]);
    renderer.render(clear, target);
    const corner = Array.from((await target.getImage()).slice(252, 255));
    if (Math.max(...corner) !== 255 || Math.min(...corner) < 50) fail(`[1.2, 0.5, 0.25] cleared to ${corner}`);

    // The window target is WindowTarget, under no other name.
    const canvas = document.createElement('canvas');
    canvas.width = 8; canvas.height = 8;
    const windowTarget = await renderer.createTarget(canvas);
    if (!(windowTarget instanceof fc.WindowTarget)) fail('createTarget should return a WindowTarget');
    if ('CanvasTarget' in fc) fail('the package should export no CanvasTarget');
    // A frame on screen can't be read back, so getImage rejects with an Error.
    await rejects('WindowTarget.getImage', () => windowTarget.getImage());

    // createTexture takes an ImageData's size, and reads sampler and usage.
    const image = new ImageData(new Uint8ClampedArray([255, 0, 0, 255, 0, 255, 0, 255]), 2, 1);
    const fromImage = await renderer.createTexture(image);
    const size = fromImage.size();
    if (size.width !== 2 || size.height !== 1) fail(`ImageData texture is ${size.width}x${size.height}`);
    await renderer.createTexture(new Uint8Array([255, 255, 255, 255]), {
      size: [1, 1], sampler: { repeatX: true, smooth: false },
    });
    await rejects('createTexture with mipmaps: "yes"', () =>
      renderer.createTexture(new Uint8Array(4), { size: [1, 1], mipmaps: 'yes' }));
    const readable = await renderer.createTexture(new Uint8Array([1, 2, 3, 255]), {
      size: [1, 1], format: TextureFormat.Rgba8Unorm, mipmaps: false, usage: TextureUsage.COPY_SRC,
    });
    same('readTexture after usage: COPY_SRC', (await renderer.readTexture(readable.id())).slice(0, 4), [1, 2, 3, 255]);

    // An ImageData keeps its size and RGBA pixels, and Bgra8Unorm stores them blue first.
    await rejects('createTexture(ImageData) with another size', () =>
      renderer.createTexture(image, { size: [1, 1] }));
    await rejects('createTexture(ImageData) as R8Unorm', () =>
      renderer.createTexture(image, { format: TextureFormat.R8Unorm }));
    const red = new ImageData(new Uint8ClampedArray([255, 0, 0, 255]), 1, 1);
    const bgra = await renderer.createTexture(red, {
      format: TextureFormat.Bgra8Unorm, mipmaps: false, usage: TextureUsage.COPY_SRC,
    });
    same('ImageData into Bgra8Unorm', await renderer.readTexture(bgra.id()), [0, 0, 255, 255]);
    // Every path that takes an ImageData reads it as RGBA, as createTexture does.
    bgra.write(red);
    same('Texture.write(ImageData) into Bgra8Unorm', await renderer.readTexture(bgra.id()), [0, 0, 255, 255]);
    bgra.writeRegion(red, [0, 0, 1, 1]);
    same('writeRegion(ImageData) into Bgra8Unorm', await renderer.readTexture(bgra.id()), [0, 0, 255, 255]);
    await rejects('createTexture(ImageData) with a fractional size', () => renderer.createTexture(image, [1.5, 2]));
    same('Mipmap.build(ImageData) as Bgra8Unorm', Mipmap.build(red, TextureFormat.Bgra8Unorm).level(0), [0, 0, 255, 255]);
    const seeded = await renderer.createStorageTexture([1, 1], TextureFormat.Bgra8Unorm, red,
      TextureUsage.TEXTURE_BINDING | TextureUsage.COPY_DST | TextureUsage.COPY_SRC);
    same('createStorageTexture seeded with an ImageData', await renderer.readTexture(seeded.id()), [0, 0, 255, 255]);
    // A region object needs its extent, and its bounds in order.
    const canvasTexture = await renderer.createStorageTexture([16, 16], TextureFormat.Rgba);
    const patch = new Uint8Array(4 * 4 * 4);
    canvasTexture.writeRegion(patch, { minX: 4, maxX: 8, minY: 0, maxY: 4 });
    canvasTexture.writeRegion(patch, new fc.ScreenRegion([4, 0], [4, 4]));
    throws('writeRegion with reversed bounds', () =>
      canvasTexture.writeRegion(patch, { minX: 8, maxX: 4, minY: 0, maxY: 4 }));
    throws('writeRegion with misspelled keys', () => canvasTexture.writeRegion(patch, { x: 0, y: 0, w: 4, h: 4 }));
    // 4 rows of 16 texels, the bytes a 16x4 region holds, so only the zero width is wrong.
    throws('writeRegion with a zero width', () => canvasTexture.writeRegion(new Uint8Array(16 * 4 * 4), [0, 0, 0, 4]));
    // The same 64 bytes as the 4x4 region, in another shape.
    const wide = new ImageData(new Uint8ClampedArray(8 * 2 * 4), 8, 2);
    throws('writeRegion with an ImageData of another shape', () => canvasTexture.writeRegion(wide, [0, 0, 4, 4]));
    throws('writeRegion with a function for x', () =>
      canvasTexture.writeRegion(patch, { x: () => 4, y: 0, width: 4, height: 4 }));
    throws('writeRegion with a function stride', () =>
      canvasTexture.writeRegion(patch, { x: 0, y: 0, width: 4, height: 4, bytesPerRow: () => 16 }));
    canvasTexture.writeRegion(new Uint8Array(16 * 16 * 4), undefined);
    throws('writeRegion with minZ 2**32 - 1', () =>
      canvasTexture.writeRegion(patch, { minX: 0, maxX: 4, minY: 0, maxY: 4, minZ: 4294967295 }));
    throws('setSamplerOptions with compare 1.5', () => canvasTexture.setSamplerOptions({ compare: 1.5 }));
    // An options object keeps its size under `size`, so a width beside format is an error.
    await rejects('createTexture options with width and format', () =>
      renderer.createTexture(new Uint8Array(4), { width: 1, height: 1, format: TextureFormat.Rgba8Unorm }));

    // MaterialMap.texture takes what createTexture takes, and each option reaches the upload.
    new PbrMaterial().baseColorMap().texture(fromImage);
    const flat = [[0, 0], [0, 0], [0, 0]];
    const glow = async (setTexture, uvs = flat) => {
      // A black surface lit only by its emissive map, over the whole target.
      const surface = new Mesh();
      surface.addVertices([[-1, -1, 0], [3, -1, 0], [-1, 3, 0]]
        .map((corner, i) => Vertex.pbr(corner).set(Vertex.NORMAL, [0, 0, 1]).set(Vertex.UV0, uvs[i])));
      const material = new PbrMaterial().baseColor([0, 0, 0, 1]).emissive([1, 1, 1]);
      const glowing = new Pass('glow');
      setTexture(material);
      glowing.add(new Model(surface, material));
      const frame = await renderer.createTextureTarget([4, 4]);
      await renderer.load(glowing);
      renderer.render(glowing, frame);
      return Array.from((await frame.getImage()).slice(0, 4));
    };
    const isRed = ([r, g, b]) => r > 200 && g < 40 && b < 40;
    const redPixel = [255, 0, 0, 255];
    const forms = {
      'a bare size': (m) => m.emissiveMap().texture(new Uint8Array(redPixel), [1, 1]),
      '{ size }': (m) => m.emissiveMap().texture(redPixel, { size: [1, 1] }),
      '{ size, format: R8Unorm }': (m) =>
        m.emissiveMap().texture(new Uint8Array([255]), { size: [1, 1], format: TextureFormat.R8Unorm }),
      'an ImageData': (m) => m.emissiveMap().texture(new ImageData(new Uint8ClampedArray(redPixel), 1, 1)),
    };
    for (const [label, form] of Object.entries(forms)) {
      const pixel = await glow(form);
      if (!isRed(pixel)) fail(`MaterialMap.texture with ${label} drew [${pixel}]`);
    }
    // Each option changes what draws, so an option the setter drops fails here.
    const gray = new Uint8Array([128, 128, 128, 255]);
    const linear = await glow((m) => m.emissiveMap().texture(gray, { size: [1, 1], format: TextureFormat.Rgba8Unorm }));
    const srgb = await glow((m) => m.emissiveMap().texture(gray, [1, 1]));
    if (linear[0] < srgb[0] + 30) fail(`format: Rgba8Unorm drew [${linear}], the sRGB default [${srgb}]`);
    const pair = new Uint8Array([...redPixel, 0, 255, 0, 255]);
    const shift = (m, offset) => m.emissiveMap().transform([offset, 0], [1, 1], 0);
    const wrapped = await glow((m) => shift(m, 1.25).texture(pair, { size: [2, 1], sampler: { repeatX: true } }));
    const clamped = await glow((m) => shift(m, 1.25).texture(pair, [2, 1]));
    if (!isRed(wrapped)) fail(`sampler: { repeatX: true } drew [${wrapped}] past the edge`);
    if (clamped[1] < 200 || clamped[0] > 40) fail(`the clamped default drew [${clamped}] past the edge`);
    // 16 texels to a pixel: a mip chain samples its 1x1 level, a mix of red and green.
    const dense = [[0, 0], [64, 0], [0, 64]];
    const repeat = { repeatX: true };
    const chained = await glow((m) => shift(m, 0.25).texture(pair, { size: [2, 1], sampler: repeat }), dense);
    const single = await glow((m) =>
      shift(m, 0.25).texture(pair, { size: [2, 1], sampler: repeat, mipmaps: false }), dense);
    if (!isRed(single)) fail(`mipmaps: false drew [${single}]`);
    if (chained[1] < 60) fail(`the default mip chain drew [${chained}]`);
    const refusesBesideTexture = (name, run) => {
      try { run(); } catch (e) {
        if (e.name !== 'InvalidInputError' || !e.message.includes(name)) fail(`${name} beside a Texture threw ${e.name}: ${e.message}`);
        return;
      }
      fail(`${name} with options beside a Texture should throw`);
    };
    const besideTexture = await renderer.createTexture(fromImage, { format: TextureFormat.Rgba8Unorm })
      .then(() => null, (e) => e);
    if (besideTexture?.name !== 'InvalidInputError' || !besideTexture.message.includes('Renderer.createTexture')) {
      fail(`createTexture with a format beside a Texture gave ${besideTexture}`);
    }
    for (const name of ['baseColorMap', 'metallicRoughnessMap', 'normalMap', 'occlusionMap', 'emissiveMap']) {
      const map = new PbrMaterial()[name]();
      map.texture(new Uint8Array(redPixel), { size: [1, 1], format: TextureFormat.Rgba8Unorm, mipmaps: false });
      map.texture(fromImage);
      // 32 is outside the five TextureUsage flags, so the upload at load refuses it.
      await rejects(`PbrMaterial.${name}().texture with usage 32`,
        () => glow((m) => m[name]().texture(redPixel, { size: [1, 1], usage: 32 })));
      refusesBesideTexture('MaterialMap.texture', () => map.texture(fromImage, { sampler: { repeatX: true } }));
      throws(`PbrMaterial.${name}().texture with a fractional size`, () => map.texture(new Uint8Array(redPixel), [1.5, 1]));
      throws(`PbrMaterial.${name}().texture with mipmaps: "yes"`,
        () => map.texture(new Uint8Array(redPixel), { size: [1, 1], mipmaps: 'yes' }));
    }
    // An empty byte list holds no image, so the map refuses it at the call.
    try {
      new PbrMaterial().baseColorMap().texture(new Uint8Array(0));
      fail('MaterialMap.texture with an empty byte list should throw');
    } catch (e) {
      if (e.name !== 'InvalidInputError' || !e.message.endsWith('it got an empty byte list')) {
        fail(`MaterialMap.texture with an empty byte list threw ${e.name}: ${e.message}`);
      }
    }

    // Scene.load takes an ArrayBuffer or a view, and can skip the file's cameras and lights.
    const glb = await (await fetch('/healthcheck/public/model.glb')).arrayBuffer();
    const loaded = Scene.load(glb);
    const bare = Scene.load(new DataView(glb), { cameras: false, lights: false });
    if (bare.cameras().length !== 0 || bare.lights().length !== 0) fail('Scene.load kept filtered nodes');
    if (bare.models().length !== loaded.models().length) fail('Scene.load options dropped models');
    throws('Scene.load with cameras: "no"', () => Scene.load(glb, { cameras: 'no' }));

    // Matrices as columns, and bytes from an ArrayBuffer.
    const columns = [[2, 0, 0, 0], [0, 2, 0, 0], [0, 0, 2, 0], [3, 0, 0, 1]];
    model.setTransform(columns);
    const transform = model.transform();
    if (transform.length !== 4 || transform.some((column) => column.length !== 4)) fail('Model.transform is not 4 columns of 4');
    same('Model.transform after columns', transform.flatMap((column) => Array.from(column)), columns.flat());
    const viewProj = Camera.perspective(1, 1, 0.1, 100).lookAt([0, 0, 5], [0, 0, 0], [0, 1, 0]).viewProj();
    if (viewProj.length !== 4 || viewProj.some((column) => column.length !== 4)) fail('Camera.viewProj is not 4 columns of 4');

    // Light.kind returns a LightKind, and the log level takes a LogLevel.
    if (Light.directional([0, -1, 0], [1, 1, 1]).kind() !== LightKind.Directional) fail('Light.kind of a directional light');
    if (Light.point([0, 1, 0], [1, 1, 1]).kind() !== LightKind.Point) fail('Light.kind of a point light');
    if (Light.spot([0, 1, 0], [0, -1, 0], [1, 1, 1]).kind() !== LightKind.Spot) fail('Light.kind of a spot light');
    Renderer.setLogLevel(LogLevel.Warn);
    Renderer.setLogLevel(LogLevel.Info);
    throws("Renderer.setLogLevel('debug')", () => Renderer.setLogLevel('debug'));
    throws('Renderer.setLogLevel(9)', () => Renderer.setLogLevel(9));
    if (typeof fc.set_log_level !== 'undefined') fail('set_log_level is still a free function');
    const shader = new Shader(`
struct Data { items: array<vec4<f32>, 2> };
@group(0) @binding(0) var<storage, read> data: Data;
@group(0) @binding(1) var<uniform> m: mat2x2<f32>;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  return vec4f(0., 0., 0., 1.);
}
@fragment fn main() -> @location(0) vec4<f32> { return data.items[0] + vec4f(m[0], 0., 0.); }
`);
    shader.set('m', [[1, 2], [3, 4]]);
    same('mat2x2 from columns', shader.get('m'), [1, 2, 3, 4]);
    const blob = Uint8Array.from({ length: 32 }, (_, i) => i);
    shader.set('data', blob.buffer);
    same('storage root from an ArrayBuffer', shader.get('data'), blob);

    // Vertex constants, attribute values, and vertices given in parts.
    if (Vertex.UV0 !== 'uv0' || Vertex.NORMAL !== 'normal') fail('Vertex constants are missing');
    throws('Vertex.set with a string item', () => new Vertex([0.0, 0.0]).set('uv', [1, 'x']));
    throws('Vertex.set with five numbers', () => new Vertex([0.0, 0.0]).set('uv', [1, 2, 3, 4, 5]));
    throws('Instance.set with an empty list', () => new Instance().set('offset', []));
    new Mesh().addVertex([[0.0, 0.0, 0.0], [0.0, 1.0]]);
    new Mesh().addVertices([[[1.0, 0.0, 0.0], [1.0, 1.0], [1.0, 1.0, 1.0, 1.0]]]);

    // Mipmap.levels returns every level.
    const chain = Mipmap.build(new Uint8Array(4 * 4 * 4), TextureFormat.Rgba8Unorm, [4, 4]);
    const levels = chain.levels();
    if (levels.length !== chain.count() || !(levels[0] instanceof Uint8Array)) fail('Mipmap.levels is wrong');
    const chainSize = chain.size();
    if (chainSize.width !== 4 || chainSize.height !== 4 || chainSize.depth !== undefined) fail('Mipmap.size is not a 2D Size');

    // Enum and index arguments are checked, where undefined, NaN, strings and fractions read as a code.
    throws('Mipmap.level(1.5)', () => chain.level(1.5));
    throws('Mipmap.level(NaN)', () => chain.level(NaN));
    throws('Mipmap.build without a format', () => Mipmap.build(new Uint8Array(4 * 4 * 4), undefined, [4, 4]));
    throws('PbrMaterial.alphaMode(undefined)', () => new PbrMaterial().alphaMode(undefined));
    throws('PbrMaterial.alphaMode(0.5)', () => new PbrMaterial().alphaMode(0.5));
    throws('UnlitMaterial.alphaMode(3)', () => new UnlitMaterial().alphaMode(3));
    named('ToonMaterial::bands', () => new ToonMaterial().bands(0), 'MaterialError');
    named('ToonMaterial::ramp_map().uv', () => new ToonMaterial().rampMap().uv(0), 'MaterialError');
    throws('Shader.alphaMode(3)', () => Shader.default().alphaMode(3));
    throws('MaterialMap.uv(undefined)', () => new PbrMaterial().normalMap().uv(undefined));
    await rejects('createStorageTexture with a format string', () =>
      renderer.createStorageTexture([4, 4], 'rgba8unorm'));
    await rejects('createStorageTexture with usage 32', () =>
      renderer.createStorageTexture([4, 4], TextureFormat.Rgba, null, 32));
});

// The checks render runs before any GPU work throw from the render call that broke
// the rule, where WebGPU would report the error after render returned. A readback
// right after finds no late error, and a late one would fail the run through console.error.
await withModule('platforms.web.healthcheck.pass_checks', async () => {
    const fail = (message) => { throw new Error(message); };
    const refuses = (label, words, run) => {
      try { run(); } catch (e) {
        if (!(e instanceof Error)) fail(`${label} threw a ${typeof e}, not an Error`);
        if (!e.message.includes(words)) fail(`${label} threw: ${e.message}`);
        return console.log(`${label} threw:`, e.message);
      }
      fail(`${label} should throw`);
    };
    const solid = () => new Shader(`
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return vec4<f32>(p[i], 0.0, 1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(1.0, 0.0, 0.0, 1.0); }
`);
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([8, 8]);

    const feedback = new Shader(`
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var soft: sampler;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return vec4<f32>(p[i], 0.0, 1.0);
}
@fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
  return textureSample(source, soft, pos.xy / 8.0);
}
`);
    feedback.set('source', target.texture());
    refuses('sampling the render target', 'Texture conflict', () => renderer.render(feedback, target));

    const depth = await renderer.createDepthTexture([4, 4]);
    const deep = new Pass('depth');
    deep.addShader(solid());
    deep.setDepthTarget(depth);
    refuses('a depth target of another size', 'Depth size mismatch', () => renderer.render(deep, target));

    const foreign = await new Renderer().createTextureTarget([8, 8]);
    refuses('a target from another Renderer', 'another Renderer', () => renderer.render(solid(), foreign));

    // WebGL2 runs no compute shaders, so only WebGPU checks the dispatch.
    const adapter = navigator.gpu ? await navigator.gpu.requestAdapter() : null;
    if (adapter) {
      const compute = Pass.compute('big');
      compute.addShader(new Shader('@compute @workgroup_size(1)\nfn cs_main() {}\n'));
      compute.setComputeDispatch(4294967295, 1, 1);
      refuses('a dispatch past the device limit', 'dispatches', () => renderer.render(compute, target));
    }

    refuses('a Renderer with no context', 'another Renderer', () => new Renderer().render(solid(), target));

    // Blending reads the source alpha, which the browser requires the output to have:
    // a one-channel output blended into R8Unorm throws from render itself.
    const usage = TextureUsage.RENDER_ATTACHMENT | TextureUsage.TEXTURE_BINDING;
    const red = await renderer.createStorageTexture([8, 8], TextureFormat.R8Unorm, null, usage);
    const single = new Shader(`
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return vec4<f32>(p[i], 0.0, 1.0);
}
@fragment fn fs_main() -> @location(0) f32 { return 0.5; }
`);
    single.alphaMode(fc.AlphaMode.Blend);
    const blend = Pass.fromShader('blend', single);
    blend.setTarget(red);
    refuses('a one-channel output blended', 'reads an alpha channel', () => renderer.render(blend, target));

    // A shader that writes no color draws with an empty write mask, which the browser
    // requires, so it renders without a late error and keeps the clear color.
    const silent = new Shader(`
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return vec4<f32>(p[i], 0.0, 1.0);
}
@fragment fn fs_main() {}
`);
    const quiet = Pass.fromShader('no color', silent);
    quiet.setClearColor([1.0, 0.0, 0.0, 1.0]);
    renderer.render(quiet, target);
    const kept = await target.getImage();
    if (kept[0] !== 255 || kept[1] !== 0) fail(`a shader without color drew over the clear: ${kept.slice(0, 4)}`);

    renderer.render(solid(), target);
    await target.getImage();
});

// One shader draws meshes with other vertex and instance layouts, each with a pipeline of
// its own that shares the shader's bind groups, so the browser takes them with no late error,
// and a second Renderer draws the same meshes. The mesh checks throw from the call that breaks them.
await withModule('platforms.web.healthcheck.mesh_checks', async () => {
    const fail = (message) => { throw new Error(message); };
    const refuses = (label, words, run) => {
      try { run(); } catch (e) {
        if (!(e instanceof Error)) fail(`${label} threw a ${typeof e}, not an Error`);
        if (!e.message.includes(words)) fail(`${label} threw: ${e.message}`);
        return console.log(`${label} threw:`, e.message);
      }
      fail(`${label} should throw`);
    };
    const source = `
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) color: vec4<f32> };
@group(0) @binding(0) var<uniform> gain: f32;
@vertex fn vs_main(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>) -> VOut {
  return VOut(vec4<f32>(position, 0.0, 1.0), color * gain);
}
@fragment fn fs_main(v: VOut) -> @location(0) vec4<f32> { return v.color; }
`;
    const column = (left, right) => [[left, -1], [right, -1], [right, 1], [left, -1], [right, 1], [left, 1]];
    const shader = new Shader(source);
    shader.set('gain', 1.0);
    const painted = new Mesh();
    painted.addVertices(column(-1, 0).map((corner) => new Vertex(corner).set('color', [1, 0, 0, 1])));
    const tinted = new Mesh();
    tinted.addVertices(column(0, 1).map((corner) => new Vertex(corner)));
    tinted.addInstance(new Instance().set('color', [0, 0, 1, 1]));
    shader.addMesh(painted);
    shader.addMesh(tinted);

    const draw = async (renderer) => {
      const target = await renderer.createTextureTarget([8, 2]);
      renderer.render(shader, target);
      const image = await target.getImage();
      return (x) => Array.from(image.slice(x * 4, x * 4 + 4)).join(',');
    };
    const renderer = new Renderer();
    for (const [label, pixel] of [['one Renderer', await draw(renderer)], ['a second Renderer', await draw(new Renderer())]]) {
      if (pixel(1) !== '255,0,0,255') fail(`${label}: the vertex color column drew ${pixel(1)}`);
      if (pixel(6) !== '0,0,255,255') fail(`${label}: the instance color column drew ${pixel(6)}`);
    }

    const target = await renderer.createTextureTarget([8, 2]);
    painted.setIndices([0, 1, 7]);
    refuses('an index past the last vertex', 'points past the last of 6 vertices', () => renderer.render(shader, target));
    painted.setIndices([0, 1, 2, 0]);
    refuses('a partial triangle', 'multiple of 3 indices', () => renderer.render(shader, target));
    painted.clearIndices();
    tinted.addInstance(new Instance());
    refuses('an instance without the color the shader reads', 'got no value at instance 1', () => renderer.render(shader, target));
    tinted.clearInstances();
    tinted.addInstance(new Instance().set('color', [0, 0, 1, 1]));
    const named = new Mesh();
    named.addVertices([[-1, -1], [1, -1], [-1, 1]].map((corner) => new Vertex(corner).set('position', [5, 5]).set('color', [1, 1, 1, 1])));
    refuses('a position property', "property named 'position'", () => new Shader(source).addMesh(named));
    refuses('Shader.fromMesh of an empty mesh', 'Mesh has no vertices', () => Shader.fromMesh(new Mesh()));
    refuses('Shader.fromMesh of a mesh its shader refuses', "property named 'position'", () => Shader.fromMesh(named));

    // No device takes 65 vertex attributes, so an input at @location(64) is past every limit.
    const far = new Shader(`
@vertex fn vs_main(@location(0) position: vec2<f32>, @location(64) extra: f32) -> @builtin(position) vec4<f32> { return vec4<f32>(position * extra, 0.0, 1.0); }
@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }
`);
    const reaching = new Mesh();
    reaching.addVertices([[-1, -1], [3, -1], [-1, 3]].map((corner) => new Vertex(corner).set('extra', 1)));
    far.addMesh(reaching);
    let past = null;
    try { renderer.render(far, target); } catch (e) { past = e; }
    if (!(past instanceof Error) || past.limit !== 'max_vertex_attributes' || past.value !== 65) {
      fail(`a vertex input past the attribute limit threw ${past?.message ?? 'nothing'}`);
    }

    renderer.render(shader, target);
    await target.getImage();
});

// One PbrMaterial map draws with every Renderer that awaits load, each from a copy of its own.
// A set made before a load runs wins. Before load, a map draws its PBR default. A freed
// Renderer leaves the others drawing. The crate tests cover an integer map, which only a
// shader of FragmentColor's own can bind as a map.
await withModule('platforms.web.healthcheck.material_maps', async () => {
    const fail = (message) => { throw new Error(message); };
    // A black surface lit only by its emissive map, over the whole target.
    const material = new PbrMaterial().baseColor([0, 0, 0, 1]).emissive([1, 1, 1]);
    const surface = new Mesh();
    surface.addVertices([[-1, -1, 0], [3, -1, 0], [-1, 3, 0]]
      .map((corner) => Vertex.pbr(corner).set(Vertex.NORMAL, [0, 0, 1]).set(Vertex.UV0, [0, 0])));
    const pass = new Pass('mapped');
    pass.add(new Model(surface, material));
    const open = async () => {
      const renderer = new Renderer();
      return [renderer, await renderer.createTextureTarget([4, 4])];
    };
    const reads = async (label, target, expected) => {
      const pixel = Array.from((await target.getImage()).slice(0, 4));
      if (pixel.some((channel, i) => Math.abs(channel - expected[i]) > 2)) {
        fail(`${label} drew [${pixel}], not [${expected}]`);
      }
    };
    const red = [255, 0, 0, 255];
    const blue = [0, 0, 255, 255];

    material.emissiveMap().texture(new Uint8Array(red), [1, 1]);
    const [first, firstTarget] = await open();
    const [second, secondTarget] = await open();
    await first.load(pass);
    await second.load(pass);
    first.render(pass, firstTarget);
    second.render(pass, secondTarget);
    await reads('the first Renderer', firstTarget, red);
    await reads('the second Renderer', secondTarget, red);

    // `load` starts on a later microtask, so this set lands before the load collects its maps.
    // The crate tests cover a set that lands during an upload.
    const loading = first.load(pass);
    material.emissiveMap().texture(new Uint8Array(blue), [1, 1]);
    await loading;
    await second.load(pass);
    first.render(pass, firstTarget);
    second.render(pass, secondTarget);
    await reads('the first Renderer after a set before its load ran', firstTarget, blue);
    await reads('the second Renderer after the set', secondTarget, blue);

    // The emissive default is white, so the surface glows white until the map loads.
    const [third, thirdTarget] = await open();
    third.render(pass, thirdTarget);
    await reads('a Renderer that has not loaded the map', thirdTarget, [255, 255, 255, 255]);
    await third.load(pass);
    third.render(pass, thirdTarget);
    await reads('that Renderer after load', thirdTarget, blue);

    first.free();
    firstTarget.free();
    second.render(pass, secondTarget);
    await reads('the second Renderer after the first was freed', secondTarget, blue);
});

// An UnlitMaterial draws its base color times its map with no lighting, and a Model
// hands the same object back.
await withModule('platforms.web.healthcheck.unlit_material', async () => {
    const fail = (message) => { throw new Error(message); };
    const material = new UnlitMaterial().baseColor([1, 1, 0.5, 1]).doubleSided(true);
    material.baseColorMap().texture(new Uint8Array([0, 255, 255, 255]), [1, 1]);
    const surface = new Mesh();
    surface.addVertices([[-1, -1, 0], [3, -1, 0], [-1, 3, 0]].map((corner) => Vertex.pbr(corner)));
    const model = new Model(surface, material);
    if (!(model.material() instanceof UnlitMaterial)) fail('Model.material lost the UnlitMaterial');
    const pass = new Pass('unlit');
    pass.add(model);
    // A black light would darken a PbrMaterial, and leaves an unlit one as it is.
    pass.add(Light.directional([0, 0, -1], [0, 0, 0]));
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([4, 4]);
    await renderer.load(pass);
    renderer.render(pass, target);
    const pixel = Array.from((await target.getImage()).slice(0, 3));
    // Linear 0.5 encodes as sRGB 188 on the 8-bit target.
    const expected = [0, 255, 188];
    if (pixel.some((channel, i) => Math.abs(channel - expected[i]) > 2)) {
      fail(`an UnlitMaterial drew [${pixel}], not [${expected}]`);
    }
});

// A ToonMaterial lights in bands from the lights a PbrMaterial reads, and a Model
// hands the same object back.
await withModule('platforms.web.healthcheck.toon_material', async () => {
    const fail = (message) => { throw new Error(message); };
    const material = new ToonMaterial().bands(3).doubleSided(true);
    material.shader().set('camera.position', [0, 0, 1]);
    material.shader().set('lights.ambient', [0, 0, 0]);
    const surface = new Mesh();
    surface.addVertices([[-1, -1, 0], [3, -1, 0], [-1, 3, 0]].map((corner) => Vertex.pbr(corner)));
    const model = new Model(surface, material);
    if (!(model.material() instanceof ToonMaterial)) fail('Model.material lost the ToonMaterial');
    const pass = new Pass('toon');
    pass.add(model);
    // Rays at the cosine 0.6 to the face's normal, with a color that cancels the shader's 1/pi.
    pass.add(Light.directional([-0.8, 0, -0.6], [Math.PI, Math.PI, Math.PI]));
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([4, 4]);
    await renderer.load(pass);
    renderer.render(pass, target);
    const pixel = Array.from((await target.getImage()).slice(0, 3));
    // Three bands light the face at 2/3, which encodes as sRGB 213 on the 8-bit target.
    if (pixel.some((channel) => Math.abs(channel - 213) > 2)) {
      fail(`a ToonMaterial drew [${pixel}], not 213 in each channel`);
    }
});

// A shader the device can't run, or a texture its slot can't take, throws from render
// itself, before any GPU work, so no late error or console.error follows.
await withModule('platforms.web.healthcheck.device_checks', async () => {
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([8, 8]);
    const fail = (message) => { throw new Error(message); };
    // Checks that `run` throws an Error whose message holds `text`, and returns it.
    const refuses = (label, text, run) => {
      try { run(); } catch (e) {
        if (!(e instanceof Error)) fail(`${label} threw a ${typeof e}, not an Error`);
        if (!text.test(e.message)) fail(`${label} threw: ${e.message}`);
        console.log(`${label} threw:`, e.message);
        return e;
      }
      fail(`${label} should throw`);
    };
    const vertex = `
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return vec4<f32>(p[i], 0.0, 1.0);
}`;

    const sampled = new Shader(`${vertex}
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var linear: sampler;
@fragment fn fs_main() -> @location(0) vec4<f32> { return textureSample(image, linear, vec2<f32>(0.5)); }`);
    const unset = refuses('render with an unset texture', /'image' takes a texture, not none/, () => renderer.render(sampled, target));
    // A typed refusal carries its fields as properties, and its name is the class Python raises.
    if (unset.uniform !== 'image' || unset.expected !== 'a texture' || unset.found !== 'none, since it was never set' || unset.name !== 'BindingError') {
      fail(`an unset texture threw uniform ${unset.uniform}, expected ${unset.expected}, found ${unset.found}, name ${unset.name}`);
    }
    const depth = await renderer.createDepthTexture([8, 8]);
    sampled.set('image', depth);
    refuses('render with a depth texture in a texture_2d<f32> slot', /'image' takes a texture that samples as Float \{ filterable: true \}, not Depth32Float/,
      () => renderer.render(sampled, target));
    const plain = await renderer.createTexture(new Uint8Array(4 * 4 * 4), { size: [4, 4] });
    sampled.set('image', plain);
    renderer.unregisterTexture(plain.id());
    refuses('render with a texture unregisterTexture removed', /not found/, () => renderer.render(sampled, target));

    const marks = new Shader(`${vertex}
@group(0) @binding(0) var marks: texture_storage_2d<rgba8unorm, write>;
@fragment fn fs_main() -> @location(0) vec4<f32> {
  textureStore(marks, vec2<u32>(0u), vec4<f32>(1.0));
  return vec4<f32>(1.0);
}`);
    const sampledOnly = await renderer.createTexture(new Uint8Array(4 * 4 * 4), { size: [4, 4] });
    marks.set('marks', sampledOnly);
    // WebGL2 writes no storage from the fragment stage, and the shader check refuses that before any texture check.
    refuses('render with a sampled texture in a storage slot',
      /takes a texture with STORAGE_BINDING usage|'marks' at @group\(0\) @binding\(0\) needs FRAGMENT_WRITABLE_STORAGE/,
      () => renderer.render(marks, target));

    const far = new Shader(`${vertex}
@group(100) @binding(0) var<uniform> tint: vec4<f32>;
@fragment fn fs_main() -> @location(0) vec4<f32> { return tint; }`);
    refuses('render with a group past the device', /needs max_bind_groups of at least 101/,
      () => renderer.render(far, target));
    try { renderer.render(far, target); } catch (e) {
      if (e.name !== 'LimitError' || e.limit !== 'max_bind_groups' || e.value !== 101 || !(e.max < 101) || !e.item.startsWith("'tint'")) {
        fail(`a group past the device threw item ${e.item}, limit ${e.limit}, value ${e.value}, max ${e.max}`);
      }
    }
    const lone = new Shader(`@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }`);
    const entry = refuses('render without a vertex entry point', /no @vertex entry point/, () => renderer.render(lone, target));
    if (entry.stage !== '@vertex' || entry.name !== 'EntryError') fail(`a shader without a vertex stage threw stage ${entry.stage}, name ${entry.name}`);
    const storage = new Shader(`@group(0) @binding(0) var img: texture_storage_2d<bgra8unorm, write>;
@compute @workgroup_size(1) fn cs_main() { textureStore(img, vec2<i32>(0), vec4<f32>(1.0)); }`);
    // Storage slots are checked before the compute stage, so WebGL2 refuses the format too.
    const feature = refuses('render with a storage format the device lacks',
      /'img' at @group\(0\) @binding\(0\) needs WriteOnly storage access to Bgra8Unorm/,
      () => renderer.render(storage, target));
    if (feature.message !== `${feature.item} needs ${feature.feature}, which the device lacks` || feature.name !== 'FeatureError') {
      fail(`a storage format the device lacks threw item ${feature.item}, feature ${feature.feature}, name ${feature.name}`);
    }
    // The browser's WebGPU and WebGL2 have no texture atomics. The storage check refuses
    // an atomic slot before any bind group layout, which wgpu's browser backend can't build.
    const atomic = new Shader(`@group(0) @binding(0) var counts: texture_storage_2d<r32uint, atomic>;
@compute @workgroup_size(1) fn cs_main() { textureAtomicAdd(counts, vec2<i32>(0), 1u); }`);
    const atomics = refuses('render with texture atomics',
      /'counts' at @group\(0\) @binding\(0\) needs TEXTURE_ATOMIC for a R32Uint storage texture/,
      () => renderer.render(atomic, target));
    if (atomics.name !== 'FeatureError' || atomics.feature !== 'TEXTURE_ATOMIC for a R32Uint storage texture') {
      fail(`texture atomics threw item ${atomics.item}, feature ${atomics.feature}, name ${atomics.name}`);
    }
    // Neither has external textures either. The shader check refuses the slot before
    // any bind group layout holds it, so the texture never reaches wgpu's browser backend.
    const external = new Shader(`${vertex}
@group(0) @binding(0) var video: texture_external;
@fragment fn fs_main() -> @location(0) vec4<f32> { return textureLoad(video, vec2<u32>(0u)); }`);
    external.set('video', await renderer.createTexture(new Uint8Array(2 * 2 * 4), { size: [2, 2] }));
    const video = refuses('render with an external texture',
      /'video' at @group\(0\) @binding\(0\) needs EXTERNAL_TEXTURE, which the device lacks/,
      () => renderer.render(external, target));
    if (video.name !== 'FeatureError' || video.item !== "'video' at @group(0) @binding(0)" || video.feature !== 'EXTERNAL_TEXTURE') {
      fail(`an external texture threw item ${video.item}, feature ${video.feature}, name ${video.name}`);
    }
    // f16 draws where the browser offers shader-f16 and WebGL2 never does. Either way the
    // shader passes Shader.new, and render draws or refuses it before any GPU work. The
    // second shader holds only an inferred f16 literal, whose WGSL must keep `enable f16;`.
    const halves = [
      new Shader(`enable f16;${vertex}
@group(0) @binding(0) var<uniform> tint: vec4<f16>;
@group(0) @binding(1) var<uniform> gain: f16;
@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(tint * gain); }`),
      new Shader(`enable f16;${vertex}
@fragment fn fs_main() -> @location(0) vec4<f32> { let x = 0.25h; return vec4<f32>(f32(x), f32(x * 2.0h), 0.75, 1.0); }`),
    ];
    halves[0].set('tint', [0.25, 0.5, 0.75, 1]);
    halves[0].set('gain', 1);
    for (const half of halves) {
      try {
        renderer.render(half, target);
      } catch (e) {
        if (e.name !== 'FeatureError' || e.item !== 'the shader' || e.feature !== 'SHADER_F16') {
          fail(`an f16 shader threw item ${e.item}, feature ${e.feature}, name ${e.name}: ${e.message}`);
        }
        console.log('render with f16 threw:', e.message);
        continue;
      }
      const pixel = Array.from((await target.getImage()).slice(0, 4));
      if (pixel.some((v, i) => Math.abs(v - [64, 128, 191, 255][i]) > 1)) fail(`f16 drew ${pixel}`);
      console.log('render with f16 drew', pixel);
    }
    const wide = new Shader(`@compute @workgroup_size(4096) fn cs_main() {}`);
    refuses('dispatch of a workgroup past the device', /max_compute_workgroup_size_x|needs COMPUTE_SHADERS/,
      () => renderer.render(wide, target));
    const integer = new Shader(`${vertex}
@fragment fn fs_main() -> @location(0) vec4<u32> { return vec4<u32>(1u); }`);
    refuses('render of integer output into a float target', /writes vec4<u32> at @location\(0\)/,
      () => renderer.render(integer, target));

    // Each refusal ran no GPU work, so the next frame draws and reads back with no late error.
    renderer.render(Shader.default(), target);
    const image = await target.getImage();
    if (!(image instanceof Uint8Array) || image.length !== 8 * 8 * 4) fail(`getImage returned ${image}`);
});

// A render runs each pass once, after the passes it requires, from an array, a Scene
// or the pass itself, as in every other binding. Each pass counts its runs in a storage buffer.
await withModule('platforms.web.healthcheck.pass_runs', async () => {
    if (!navigator.gpu || !(await navigator.gpu.requestAdapter())) {
      return console.log('pass runs: no WebGPU adapter, and WebGL2 runs no compute pass');
    }
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([1, 1]);
    const counter = (name) => new Shader(`
@group(0) @binding(0) var<storage, read_write> ${name}: array<u32, 1>;
@compute @workgroup_size(1)
fn cs_main() { ${name}[0] += 1u; }`);
    const firstCount = counter('first_runs');
    const secondCount = counter('second_runs');
    const first = Pass.fromShader('first', firstCount);
    const second = Pass.fromShader('second', secondCount);
    second.require(first);
    const scene = new Scene();
    scene.addPass(first);
    scene.addPass(second);
    const runs = async () => {
      const firstBytes = await renderer.readStorage(firstCount, 'first_runs');
      const secondBytes = await renderer.readStorage(secondCount, 'second_runs');
      const word = (bytes) => new Uint32Array(bytes.buffer, bytes.byteOffset, 1)[0];
      return [word(firstBytes), word(secondBytes)];
    };
    const expect = async (label, want) => {
      const got = await runs();
      if (got[0] !== want || got[1] !== want) throw new Error(`${label} ran the passes [${got}] times, want ${want}`);
    };

    renderer.render([first, second], target);
    await expect('an array', 1);
    renderer.render(scene, target);
    await expect('a scene', 2);
    renderer.render([second], target);
    await expect('an array without first', 3);
    renderer.render(second, target);
    await expect('a pass', 4);
});

// The WGSL wgpu writes for the browser drops @size and @align, so FragmentColor hands it
// WGSL that keeps them: each member reads and writes the bytes its explicit layout gives it.
await withModule('platforms.web.healthcheck.explicit_layouts', async () => {
    if (!navigator.gpu || !(await navigator.gpu.requestAdapter())) {
      return console.log('explicit layouts: no WebGPU adapter, and WebGL2 refuses them, as webgl2.js checks');
    }
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([8, 8]);
    const shader = new Shader(`
struct Params { scale: f32, @align(16) offset: vec2<f32>, @size(20) tag: f32, last: f32 };
@group(0) @binding(0) var<uniform> params: Params;
struct Out { a: f32, @align(16) b: vec2<f32>, c: f32 };
@group(0) @binding(1) var<storage, read_write> explicit_layout_out: Out;
@compute @workgroup_size(1) fn cs_main() {
  explicit_layout_out.a = params.scale;
  explicit_layout_out.b = params.offset;
  explicit_layout_out.c = params.last;
}`);
    shader.set('params.scale', 2);
    shader.set('params.offset', [3, 4]);
    shader.set('params.last', 5);

    renderer.render(shader, target);
    const bytes = await renderer.readStorage(shader, 'explicit_layout_out');

    const floats = new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4);
    // `a` at byte 0, `b` at byte 16 after its @align(16), and `c` right after `b`, at byte 24.
    const read = [floats[0], floats[4], floats[5], floats[6]];
    const want = [2, 3, 4, 5];
    if (read.some((value, index) => value !== want[index])) {
      throw new Error(`explicit layouts read [${read}], want [${want}]`);
    }
});

// WebGPU reports a GPU error after render returns. Each one logs a console.error as it
// lands, and the next render throws it, once. A readback or load waits for it and throws it.
await withModule('platforms.web.healthcheck.late_errors', async () => {
    const renderer = new Renderer();
    const target = await renderer.createTextureTarget([8, 8]);
    const fail = (message) => { throw new Error(message); };
    const pause = () => new Promise((resolve) => setTimeout(resolve, 10));
    // Checks that `run` throws the frame's error as an Error named DeviceError, with the text
    // render throws and the error's kind and label as properties.
    const throwsLate = async (label, run) => {
      try { await run(); } catch (e) {
        if (!(e instanceof Error)) fail(`${label} threw a ${typeof e}, not an Error`);
        if (e.name !== 'DeviceError') fail(`${label} threw ${e.name}, not DeviceError`);
        if (!e.message.startsWith('Device error (validation)')) fail(`${label} threw: ${e.message}`);
        if (e.kind !== ErrorKind.Validation) fail(`${label} threw kind ${e.kind}`);
        if (typeof e.label !== 'string' || !e.message.includes(`'${e.label}'`)) {
          fail(`${label} threw label ${e.label} for: ${e.message}`);
        }
        if (typeof e.detail !== 'string' || !e.detail || !e.message.endsWith(`: ${e.detail}`)) {
          fail(`${label} threw detail ${e.detail} for: ${e.message}`);
        }
        return console.log(`${label} threw:`, e.message);
      }
      fail(`${label} never reported the failed frame`);
    };
    // Runs `run`, which must not throw, and names the step when it does.
    const succeeds = async (label, run) => {
      try { return await run(); } catch (e) { fail(`${label} threw: ${e?.message ?? e}`); }
    };
    // Calls `run` until the error lands and it throws, then checks what it threw.
    const surfaces = async (label, run) => {
      for (let attempt = 0; attempt < 200; attempt++) {
        await pause();
        try { await run(); } catch (e) {
          return throwsLate(label, () => { throw e; });
        }
      }
      fail(`${label} never reported the failed frame`);
    };

    // A late error fails the run anywhere else, through its console.error.
    // This module expects them, so it collects them instead.
    const logged = [];
    const consoleError = console.error;
    console.error = (...args) => {
      const text = args.map(String).join(' ');
      if (text.includes('Device error (')) logged.push(text);
      else consoleError.apply(console, args);
    };
    // Waits until a new error has logged, and then until no more arrive.
    const settleLog = async (label, count) => {
      for (let attempt = 0; attempt < 200 && logged.length === count; attempt++) await pause();
      if (logged.length === count) fail(`${label} logged nothing`);
      let seen = -1;
      while (seen !== logged.length) { seen = logged.length; for (let i = 0; i < 10; i++) await pause(); }
    };
    const pipelineErrors = () => logged.filter((text) => text.includes("'render pipeline'")).length;

    try {
      // The fragment stage reads @location(0), which the vertex stage never writes,
      // so the shader parses and only its pipeline fails.
      const unfed = new Shader(`
struct VOut { @builtin(position) pos: vec4<f32> };
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
  let p = array<vec2<f32>, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return VOut(vec4<f32>(p[i], 0.0, 1.0));
}
@fragment fn fs_main(@location(0) tint: vec4<f32>) -> @location(0) vec4<f32> { return tint; }
`);
      const valid = Shader.default();
      const storage = new Shader(`
struct Data { values: array<f32, 4> };
@group(0) @binding(0) var<storage, read_write> data: Data;
@compute @workgroup_size(1) fn cs_main() { data.values[0] = 7.0; }
`);

      renderer.render(unfed, target);
      await surfaces('render after a failed frame', () => renderer.render(valid, target));
      await succeeds('render after the error was thrown', () => renderer.render(valid, target));

      // A readback or load in the same task as the failed frame waits for its error.
      renderer.render(unfed, target);
      await throwsLate('getImage right after a failed frame', () => target.getImage());
      await succeeds('getImage after the error was thrown', () => target.getImage());

      renderer.render(unfed, target);
      await throwsLate('readTexture right after a failed frame', () => renderer.readTexture(target.texture().id()));
      await succeeds('readTexture after the error was thrown', () => renderer.readTexture(target.texture().id()));

      // A call that waits throws only the error of a frame rendered before it began.
      // A frame rendered right after the call, in the same task, keeps its error for the next call.
      const keepsLaterErrors = async (label, call) => {
        await succeeds(`render before ${label}`, () => renderer.render(valid, target));
        const waiting = call();
        renderer.render(unfed, target);
        const result = await succeeds(`${label} during a failed frame`, () => waiting);
        await throwsLate(`getImage after a frame that failed during ${label}`, () => target.getImage());
        return result;
      };
      const bytes = await keepsLaterErrors('readTexture', () => renderer.readTexture(target.texture().id()));
      if (!(bytes instanceof Uint8Array) || bytes.length !== 8 * 8 * 4) {
        fail(`readTexture during a failed frame returned ${bytes}`);
      }
      const image = await keepsLaterErrors('getImage', () => target.getImage());
      if (!(image instanceof Uint8Array) || image.length !== 8 * 8 * 4) {
        fail(`getImage during a failed frame returned ${image}`);
      }
      await keepsLaterErrors('load', () => renderer.load(valid));

      await succeeds('render of a storage shader', () => renderer.render(storage, target));
      await succeeds('readStorage', () => renderer.readStorage(storage, 'data'));
      await keepsLaterErrors('readStorage', () => renderer.readStorage(storage, 'data'));
      renderer.render(unfed, target);
      await throwsLate('readStorage right after a failed frame', () => renderer.readStorage(storage, 'data'));
      await succeeds('readStorage after the error was thrown', () => renderer.readStorage(storage, 'data'));

      renderer.render(unfed, target);
      await throwsLate('load right after a failed frame', () => renderer.load(valid));
      await succeeds('load after the error was thrown', () => renderer.load(valid));

      // A pipeline whose error landed left the cache, so the next
      // failed frame builds it again and logs its cause again.
      const reported = pipelineErrors();
      renderer.render(unfed, target);
      await surfaces('getImage after the pipeline failed again', () => target.getImage());
      if (pipelineErrors() !== reported + 1) fail('a failed pipeline stayed in the cache');

      // A frame no later call follows still reports its error, through the console.
      const lone = new Renderer();
      const loneTarget = await lone.createTextureTarget([8, 8]);
      const count = logged.length;
      lone.render(unfed, loneTarget);
      await settleLog('a failed frame that no call follows', count);
    } finally {
      console.error = consoleError;
    }
});

// A wasm frame opens error scopes only for the frame and for each pipeline it builds.
// Its texture views and bind groups, placeholders included, run under the frame's scopes.
await withModule('platforms.web.healthcheck.error_scopes', async () => {
    const device = globalThis.GPUDevice;
    if (!device) return console.log('error_scopes: no WebGPU, skipped');
    const push = device.prototype.pushErrorScope;
    let pushed = 0;
    device.prototype.pushErrorScope = function (filter) {
      pushed++;
      return push.call(this, filter);
    };
    try {
      const renderer = new Renderer();
      const target = await renderer.createTextureTarget([8, 8]);
      // Group 0 holds nothing, so the pipeline binds an empty placeholder group there.
      const shader = new Shader(`
@group(1) @binding(0) var image: texture_2d<f32>;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let p = array<vec2<f32>, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return vec4<f32>(p[i], 0.0, 1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return textureLoad(image, vec2<i32>(0, 0), 0); }
`);
      const texture = await renderer.createTexture(new Uint8Array([255, 0, 0, 255]), { size: [1, 1] });
      shader.set('image', texture);

      renderer.render(shader, target);
      await target.getImage();
      if (pushed === 0) return console.log('error_scopes: the device opens no WebGPU scopes, skipped');
      pushed = 0;
      renderer.render(shader, target);
      const frame = pushed;
      await target.getImage();

      if (frame !== 3) throw new Error(`a frame with a cached pipeline opened ${frame} error scopes, not 3`);
    } finally {
      device.prototype.pushErrorScope = push;
    }
});

// WebGPU bins lights into clusters with a compute pass, so a PBR shader takes
// more lights than any uniform block holds: the largest block takes 1,021, so
// 1,100 lights fit only on the clustered path. They render with no GPU error,
// captured or not. The runner requires a WebGPU adapter on CI.
await withModule('platforms.web.healthcheck.lights.clustered', async () => {
    const adapter = navigator.gpu ? await navigator.gpu.requestAdapter() : null;
    if (!adapter) {
      console.log('clustered lights: no WebGPU adapter, so the WebGL2 pass covers lights');
      return;
    }
    const gpuErrors = [];
    const original = console.error;
    console.error = (...parts) => {
      const text = parts.map(String).join(' ');
      if (text.includes('GPU error')) gpuErrors.push(text);
      original.apply(console, parts);
    };
    try {
      const renderer = new Renderer();
      const target = await renderer.createTextureTarget([64, 64]);
      const floor = new Mesh();
      const corners = [[-6, -6], [-6, 6], [6, 6], [-6, -6], [6, 6], [6, -6]];
      for (const [x, z] of corners) {
        floor.addVertex(Vertex.pbr([x, 0.0, z]).set('normal', [0.0, 1.0, 0.0]));
      }
      const pass = new Pass('1100 lights');
      pass.add(new Model(floor, new PbrMaterial()));
      pass.add(Camera.perspective(1.0, 1.0, 0.1, 100.0)
        .lookAt([0.0, 6.0, 8.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
      for (let index = 0; index < 1100; index++) {
        const x = (index % 44) * 0.26 - 5.6;
        const z = Math.floor(index / 44) * 0.46 - 5.5;
        const hue = index / 1100 * Math.PI * 2;
        const color = [0.5 + 0.5 * Math.cos(hue), 0.5 + 0.5 * Math.cos(hue + 2.1), 0.5 + 0.5 * Math.cos(hue + 4.2)];
        const light = Light.point([x, 0.3, z], color).setIntensity(0.15);
        light.setRange(1.0);
        pass.add(light);
      }
      renderer.render(pass, target);
      const image = await target.getImage();
      // A scope that catches an error resolves after render returns, so the
      // next render or readback throws it.
      await new Promise((resolve) => setTimeout(resolve, 50));
      renderer.render(pass, target);
      await target.getImage();
      let lit = 0;
      for (let pixel = 0; pixel < image.length; pixel += 4) {
        if (image[pixel] > 100 || image[pixel + 1] > 100 || image[pixel + 2] > 100) lit++;
      }
      if (lit < 64) throw new Error(`1100 lights lit only ${lit} pixels`);
      console.log(`clustered lights: 1100 lights lit ${lit} pixels`);
    } finally {
      console.error = original;
    }
    if (gpuErrors.length) {
      throw new Error(`1100 lights raised ${gpuErrors.length} uncaptured GPU error(s): ${gpuErrors[0]}`);
    }
});

// Auto-generated: run all extracted examples (after init)
await withModule('platforms.web.healthcheck.generated_examples', async () => {
  const mod = await import('./generated_examples.mjs');
  // The runner waits for each example's GPU errors to land before the next one starts.
  const { passed, failed } = await mod.runExamples();
  if (failed === 0) {
    console.log(`\n✅ test result: ok. ${passed} passed; ${failed} failed`);
  } else {
    throw new Error(`${failed} JS examples failed`);
  }
});
