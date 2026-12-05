//! A compute pass's storage texture writes, read by the passes after it in the same render.

use crate::core::renderer::*;
use crate::texture::{TextureData, TextureFormat, TextureInput, TextureOptions, TextureUsage};
use crate::{Pass, Shader, Texture};

/// How many renders each story runs, since one green render proves nothing.
const ROUNDS: usize = 40;

/// The image's side, in texels.
const SIDE: u32 = 8;

/// Fills `image` with `level` in every channel.
const STORE: &str = r#"
@group(0) @binding(0) var image: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(1) var<uniform> level: f32;
@compute @workgroup_size(1)
fn cs_main(@builtin(global_invocation_id) id: vec3<u32>) {
    textureStore(image, id.xy, vec4<f32>(level));
}
"#;

/// Copies the red channel of `source` into `copied`, times `scale`.
const COPY: &str = r#"
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> scale: f32;
@group(0) @binding(2) var<storage, read_write> copied: array<f32, 64>;
@compute @workgroup_size(1)
fn cs_main(@builtin(global_invocation_id) id: vec3<u32>) {
    copied[id.y * 8u + id.x] = textureLoad(source, id.xy, 0).r * scale;
}
"#;

/// Draws the red channel of `source` at each pixel, times `scale`.
const DRAW: &str = r#"
struct VOut { @builtin(position) pos: vec4<f32> };
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> scale: f32;
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.,-1.), vec2<f32>(3.,-1.), vec2<f32>(-1.,3.));
    var out: VOut;
    out.pos = vec4<f32>(p[i], 0., 1.);
    return out;
}
@fragment
fn main(input: VOut) -> @location(0) vec4<f32> {
    let red = textureLoad(source, vec2<u32>(input.pos.xy), 0).r * scale;
    return vec4<f32>(red, 0.0, 0.0, 1.0);
}
"#;

/// The image the store pass writes and the later passes read.
async fn create_image(renderer: &Renderer) -> Texture {
    let options = TextureOptions {
        size: Some([SIDE, SIDE].into()),
        format: TextureFormat::Rgba8Unorm,
        ..Default::default()
    }
    .with_usage(TextureUsage::STORAGE_BINDING | TextureUsage::TEXTURE_BINDING);
    let input = TextureInput {
        data: TextureData::Empty,
        options,
    };
    renderer
        .create_storage_texture(input)
        .await
        .expect("storage image")
}

/// The level the store pass writes in `round`, a new one each round, in whole 8-bit steps.
fn level_in(round: usize) -> f32 {
    ((round % 7 + 1) * 32) as f32 / 255.0
}

/// The store and copy shaders, bound to `image`, with `scale` on the copy.
fn create_pair(image: &Texture, scale: f32) -> (Shader, Shader) {
    let store = Shader::new(STORE).expect("store shader");
    store.set("image", image).expect("bind image");
    let copy = Shader::new(COPY).expect("copy shader");
    copy.set("source", image).expect("bind source");
    copy.set("scale", scale).expect("set scale");
    (store, copy)
}

/// A compute pass of `shaders` over the whole image.
fn create_compute(name: &str, shaders: &[&Shader]) -> Pass {
    let pass = Pass::compute(name);
    for shader in shaders {
        pass.add_shader(shader).expect("add shader");
    }
    pass.set_compute_dispatch(SIDE, SIDE, 1);
    pass
}

/// Renders `passes` for `ROUNDS` rounds, each with a new level, and checks every
/// texel of the copy holds that round's level times `scale`.
async fn check_copies(renderer: &Renderer, store: &Shader, copy: &Shader, passes: &[Pass]) {
    let target = renderer
        .create_texture_target([SIDE, SIDE])
        .await
        .expect("target");
    for round in 0..ROUNDS {
        let level = level_in(round);
        store.set("level", level).expect("set level");
        renderer.render(&passes, &target).expect("render");
        let bytes = renderer
            .read_storage(copy, "copied")
            .await
            .expect("read copied");
        let (words, _) = bytes.as_chunks::<4>();
        for (texel, word) in words.iter().enumerate() {
            let value = f32::from_le_bytes(*word);
            assert!(
                (value - level * 3.0).abs() < 1e-3,
                "round {round}, texel {texel}: {value}, expected {}",
                level * 3.0
            );
        }
    }
}

// Story: a compute pass reads the storage texture the compute pass before it
// wrote in the same render, with each pass's own uniforms.
#[test]
fn compute_reads_the_last_compute_pass_writes() {
    pollster::block_on(async {
        let renderer = Renderer::new();
        let image = create_image(&renderer).await;
        let (store, copy) = create_pair(&image, 3.0);
        let passes = [
            create_compute("store", &[&store]),
            create_compute("copy", &[&copy]),
        ];
        check_copies(&renderer, &store, &copy, &passes).await;
    });
}

// Story: the second shader of a compute pass reads what the first one wrote.
#[test]
fn second_shader_reads_the_first_one_writes() {
    pollster::block_on(async {
        let renderer = Renderer::new();
        let image = create_image(&renderer).await;
        let (store, copy) = create_pair(&image, 3.0);
        let passes = [create_compute("store and copy", &[&store, &copy])];
        check_copies(&renderer, &store, &copy, &passes).await;
    });
}

// Story: a render pass samples the storage texture a compute pass wrote in the same render.
#[test]
fn render_reads_the_compute_pass_writes() {
    pollster::block_on(async {
        let renderer = Renderer::new();
        let image = create_image(&renderer).await;
        let store = Shader::new(STORE).expect("store shader");
        store.set("image", &image).expect("bind image");
        let draw = Shader::new(DRAW).expect("draw shader");
        draw.set("source", &image).expect("bind source");
        draw.set("scale", 0.5).expect("set scale");
        let passes = vec![
            create_compute("store", &[&store]),
            Pass::from_shader("draw", &draw),
        ];
        let target = renderer
            .create_texture_target([SIDE, SIDE])
            .await
            .expect("target");
        for round in 0..ROUNDS {
            let level = level_in(round);
            store.set("level", level).expect("set level");
            renderer.render(&passes, &target).expect("render");
            let image = target.get_image().await.expect("read target");
            let expected = (level * 0.5 * 255.0).round();
            for (pixel, red) in image.iter().step_by(4).enumerate() {
                assert!(
                    (f32::from(*red) - expected).abs() <= 1.0,
                    "round {round}, pixel {pixel}: {red}, expected {expected}"
                );
            }
        }
    });
}
