#![cfg(not(target_arch = "wasm32"))]

use fragmentcolor::{Pass, Renderer, RendererError, Shader, TextureTarget};

/// Records the length it sees and adds one to each item.
const COUNT: &str = r#"
struct Tally {
    length: u32,
    runs: u32,
    items: array<u32>,
}

@group(0) @binding(0) var<storage, read_write> tally: Tally;

@compute @workgroup_size(1)
fn cs_main() {
    tally.length = arrayLength(&tally.items);
    tally.runs += 1u;
    for (var i = 0u; i < arrayLength(&tally.items); i++) {
        tally.items[i] += 1u;
    }
}
"#;

/// Adds one to each item of an array root.
const STEP: &str = r#"
@group(0) @binding(0) var<storage, read_write> values: array<u32>;

@compute @workgroup_size(1)
fn cs_main() {
    for (var i = 0u; i < arrayLength(&values); i++) {
        values[i] += 1u;
    }
}
"#;

/// Reads the array `STEP` writes, and records how long it is and what it adds up to.
const SUM: &str = r#"
struct Report { length: u32, sum: u32 }

@group(0) @binding(0) var<storage, read> values: array<u32>;
@group(0) @binding(1) var<storage, read_write> report: Report;

@compute @workgroup_size(1)
fn cs_main() {
    report.length = arrayLength(&values);
    report.sum = 0u;
    for (var i = 0u; i < arrayLength(&values); i++) {
        report.sum += values[i];
    }
}
"#;

/// The root of `STEP`, at a length its types fix.
const FIXED: &str = r#"
@group(0) @binding(0) var<storage, read_write> values: array<u32, 4>;

@compute @workgroup_size(1)
fn cs_main() {
    values[0] += 10u;
}
"#;

fn pack_words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn split_words(bytes: &[u8]) -> Vec<u32> {
    let (words, _) = bytes.as_chunks::<4>();
    words.iter().map(|word| u32::from_le_bytes(*word)).collect()
}

async fn open() -> (Renderer, TextureTarget) {
    let renderer = Renderer::new();
    let target = renderer
        .create_texture_target([8, 8])
        .await
        .expect("create_texture_target failed");
    (renderer, target)
}

async fn read(renderer: &Renderer, shader: &Shader, key: &str) -> Vec<u32> {
    let bytes = renderer.read_storage(shader, key).await;
    split_words(&bytes.expect("read_storage failed"))
}

// Story: one compute shader serves every length. The bytes set decide how many items it
// sees, from one render to the next, longer or shorter.
#[test]
fn one_shader_serves_every_length() {
    pollster::block_on(async move {
        let (renderer, target) = open().await;
        let shader = Shader::new(STEP).expect("step shader");
        let pass = Pass::from_shader("step", &shader);
        renderer.render(&pass, &target).expect("unset render");
        assert_eq!(read(&renderer, &shader, "values").await, [1], "one item");

        for length in [3u32, 7, 2, 100] {
            let items: Vec<u32> = (0..length).collect();
            shader
                .set("values", pack_words(&items))
                .expect("whole items");
            renderer.render(&pass, &target).expect("render");
            let stepped: Vec<u32> = (1..=length).collect();
            assert_eq!(read(&renderer, &shader, "values").await, stepped);
        }
        renderer.render(&pass, &target).expect("second render");
        let last = read(&renderer, &shader, "values[99]").await;
        assert_eq!(last, [101], "the array keeps what the pass wrote");
    });
}

// Story: the app gives the array inside a struct another length between frames.
// The fields before it keep what the pass wrote, and the items are the new ones.
#[test]
fn a_new_length_keeps_the_fields_before_the_array() {
    pollster::block_on(async move {
        let (renderer, target) = open().await;
        let shader = Shader::new(COUNT).expect("count shader");
        let pass = Pass::from_shader("count", &shader);
        for (run, items) in [vec![5, 5], vec![9, 9, 9, 9], vec![1]].iter().enumerate() {
            shader
                .set("tally.items", pack_words(items))
                .expect("whole items");
            renderer.render(&pass, &target).expect("render");
            let mut expected = vec![items.len() as u32, run as u32 + 1];
            expected.extend(items.iter().map(|item| item + 1));
            assert_eq!(read(&renderer, &shader, "tally").await, expected);
        }
    });
}

// Story: a simulation sets the array, and a second shader that declares the same root
// reads it at that length without ever setting it, in the first frame too, whichever
// pass comes first. A longer array reaches it at the next render.
#[test]
fn shaders_share_the_length_by_root_name() {
    pollster::block_on(async move {
        for reader_first in [false, true] {
            let (renderer, target) = open().await;
            let step = Shader::new(STEP).expect("step shader");
            let sum = Shader::new(SUM).expect("sum shader");
            let writes = Pass::from_shader("step", &step);
            let reads = Pass::from_shader("sum", &sum);
            let passes = match reader_first {
                true => vec![reads, writes],
                false => vec![writes, reads],
            };
            for items in [vec![10u32; 3], vec![20; 6], vec![30; 2]] {
                step.set("values", pack_words(&items)).expect("items");
                renderer.render(&passes, &target).expect("render");
                let length = items.len() as u32;
                let each = items[0] + u32::from(!reader_first);
                assert_eq!(
                    read(&renderer, &sum, "report").await,
                    [length, length * each],
                    "reader first: {reader_first}"
                );
                let through_reader = read(&renderer, &sum, "values").await;
                assert_eq!(through_reader, vec![items[0] + 1; items.len()]);
                let last = format!("values[{}]", length - 1);
                assert_eq!(read(&renderer, &sum, &last).await, [items[0] + 1]);
                let past = format!("values[{length}]");
                let past = renderer.read_storage(&sum, &past).await;
                assert!(
                    matches!(past, Err(RendererError::ShaderError(_))),
                    "an item past the buffer's end"
                );
            }
        }
    });
}

// Story: two shaders both set the array. The latest bytes give it its length and
// its items, whichever shader set them and whichever one renders last.
#[test]
fn the_latest_bytes_win() {
    pollster::block_on(async move {
        for older_last in [false, true] {
            let (renderer, target) = open().await;
            let older = Shader::new(STEP).expect("older shader");
            let newer = Shader::new(STEP).expect("newer shader");
            older.set("values", pack_words(&[100; 5])).expect("older");
            newer.set("values", pack_words(&[1, 2])).expect("newer");
            let [first, last] = match older_last {
                true => [&newer, &older],
                false => [&older, &newer],
            };
            let passes = vec![
                Pass::from_shader("first", first),
                Pass::from_shader("last", last),
            ];
            renderer.render(&passes, &target).expect("render");
            assert_eq!(read(&renderer, &older, "values").await, [3, 4]);

            older.set("values", pack_words(&[7; 3])).expect("again");
            renderer.render(&passes, &target).expect("second render");
            assert_eq!(read(&renderer, &newer, "values").await, [9, 9, 9]);
        }
    });
}

// Story: two Renderers draw one shader. Each takes a new length at its own next
// render, and a set of one item goes up alone, so the others keep what the pass wrote.
#[test]
fn each_renderer_takes_the_length() {
    pollster::block_on(async move {
        let (left, left_target) = open().await;
        let (right, right_target) = open().await;
        let shader = Shader::new(STEP).expect("step shader");
        let pass = Pass::from_shader("step", &shader);
        shader.set("values", pack_words(&[1, 1])).expect("two");
        left.render(&pass, &left_target).expect("left");
        shader.set("values", pack_words(&[5; 4])).expect("four");
        shader.set("values[1]", 50).expect("an item");
        left.render(&pass, &left_target).expect("left again");
        right.render(&pass, &right_target).expect("right");
        assert_eq!(read(&left, &shader, "values").await, [6, 51, 6, 6]);
        assert_eq!(read(&right, &shader, "values").await, [6, 51, 6, 6]);

        shader.set("values[3]", 0).expect("one item");
        left.render(&pass, &left_target).expect("left third");
        assert_eq!(read(&left, &shader, "values").await, [7, 52, 7, 1]);
        right.render(&pass, &right_target).expect("right second");
        assert_eq!(read(&right, &shader, "values").await, [7, 52, 7, 1]);
    });
}

// Story: a shader that fixes the root's length shares it with one that leaves it open,
// which takes that length until bytes give it another. Then the two no longer fit.
#[test]
fn an_open_array_takes_a_fixed_length() {
    pollster::block_on(async move {
        let (renderer, target) = open().await;
        let fixed = Shader::new(FIXED).expect("fixed shader");
        let step = Shader::new(STEP).expect("step shader");
        let fixes = Pass::from_shader("fixed", &fixed);
        let steps = Pass::from_shader("step", &step);
        let passes = vec![steps.clone(), fixes];
        renderer.render(&passes, &target).expect("render");
        assert_eq!(read(&renderer, &step, "values").await, [11, 1, 1, 1]);

        step.set("values", pack_words(&[2; 6])).expect("six items");
        renderer.render(&steps, &target).expect("longer");
        assert_eq!(read(&renderer, &step, "values").await, [3; 6]);
        let narrow = renderer.read_storage(&fixed, "values").await;
        assert!(
            matches!(narrow, Err(RendererError::StorageBindingNotFound(_))),
            "{narrow:?}"
        );
    });
}

// Story: WebGPU binds no less than a struct with one item, rounded up to the struct's
// alignment. One 12-byte item after a vec4 fills 28 of those 32 bytes and still counts as
// one, and a vec4 before f32 items takes four of them at least.
#[test]
fn a_struct_binds_its_least_size() {
    const TRIPLES: &str = r#"
struct Triple { x: f32, y: f32, z: f32 }
struct Path { origin: vec4<f32>, points: array<Triple> }
@group(0) @binding(0) var<storage, read_write> path: Path;
@compute @workgroup_size(1) fn cs_main() { path.origin.x = f32(arrayLength(&path.points)); }
"#;
    const SAMPLES: &str = r#"
struct Wave { origin: vec4<f32>, samples: array<f32> }
@group(0) @binding(0) var<storage, read_write> wave: Wave;
@compute @workgroup_size(1) fn cs_main() { wave.origin.x = f32(arrayLength(&wave.samples)); }
"#;
    pollster::block_on(async move {
        let (renderer, target) = open().await;
        let triples = Shader::new(TRIPLES).expect("triples shader");
        let samples = Shader::new(SAMPLES).expect("samples shader");
        for (shader, root, array, item, counts) in [
            (&triples, "path", "path.points", 12, [1usize, 2, 5]),
            (&samples, "wave", "wave.samples", 4, [4, 5, 8]),
        ] {
            let pass = Pass::from_shader(root, shader);
            for count in counts {
                shader
                    .set(array, vec![0u8; count * item])
                    .expect("whole items");
                renderer.render(&pass, &target).expect("render");
                let bytes = renderer.read_storage(shader, root).await.expect("read");
                assert_eq!(bytes.len(), 16 + count * item, "{root} of {count}");
                assert_eq!(bytes[..4], (count as f32).to_le_bytes(), "{root}");
            }
        }
        let few = samples.set("wave.samples", vec![0u8; 12]).unwrap_err();
        assert!(few.to_string().contains("at least 4 item(s)"), "{few}");
    });
}
