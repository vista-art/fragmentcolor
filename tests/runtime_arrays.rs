#![cfg(not(target_arch = "wasm32"))]

use fragmentcolor::{Mesh, Model, Pass, Renderer, RendererError, Shader, TextureTarget};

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

// Story: a frame runs two compute passes on one shader while another thread keeps giving
// the array another length. Every pass of a frame binds the same buffer, so the
// count the passes keep before the array misses none of them.
#[test]
fn a_length_set_during_a_render_waits_for_the_next_one() {
    use std::sync::atomic::{AtomicBool, Ordering};

    const FRAMES: u32 = 300;
    pollster::block_on(async move {
        let (renderer, target) = open().await;
        let shader = Shader::new(COUNT).expect("count shader");
        let passes = vec![
            Pass::from_shader("first", &shader),
            Pass::from_shader("second", &shader),
        ];
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut length = 1;
                while !done.load(Ordering::SeqCst) {
                    length = length % 32 + 1;
                    let items = vec![0u8; length * 4];
                    shader.set("tally.items", items).expect("whole items");
                }
            });
            for _ in 0..FRAMES {
                renderer.render(&passes, &target).expect("render");
            }
            done.store(true, Ordering::SeqCst);
        });
        assert_eq!(
            read(&renderer, &shader, "tally.runs").await,
            [FRAMES * 2],
            "two runs a frame"
        );
    });
}

// Story: one shader sets an item, then another gives the array new bytes. The bytes came
// last, so the item stays out, whichever pass comes first and however many frames later.
// An item set after the bytes keeps its value.
#[test]
fn an_older_item_never_lands_over_newer_bytes() {
    pollster::block_on(async move {
        for newer_first in [false, true] {
            let (renderer, target) = open().await;
            let older = Shader::new(SUM).expect("older shader");
            let newer = Shader::new(SUM).expect("newer shader");
            let [first, last] = match newer_first {
                true => [&newer, &older],
                false => [&older, &newer],
            };
            let passes = vec![
                Pass::from_shader("first", first),
                Pass::from_shader("last", last),
            ];
            let render = || renderer.render(&passes, &target).expect("render");
            older.set("values", pack_words(&[1; 5])).expect("five");
            newer.set("values", pack_words(&[2; 2])).expect("two");
            render();

            older.set("values[0]", 7).expect("an item");
            newer.set("values", pack_words(&[3; 3])).expect("three");
            render();
            assert_eq!(read(&renderer, &newer, "values").await, [3, 3, 3]);

            older.set("values[4]", 9).expect("past the buffer's end");
            render();
            render();
            newer.set("values", pack_words(&[4; 5])).expect("five");
            render();
            assert_eq!(read(&renderer, &newer, "values").await, [4; 5]);

            newer.set("values", pack_words(&[5; 2])).expect("two");
            older.set("values[1]", 8).expect("a later item");
            render();
            assert_eq!(read(&renderer, &newer, "values").await, [5, 8]);
        }
    });
}

// Story: the shader with the older bytes reads wider items, so it binds more than the newer
// bytes fill. The buffer grows to its least size, not to the length its own bytes had.
#[test]
fn a_wider_reader_grows_the_buffer_no_further_than_it_needs() {
    const WIDE: &str = r#"
@group(0) @binding(0) var<storage, read> values: array<vec4<u32>>;
@group(0) @binding(1) var<storage, read_write> report: array<u32, 2>;
@compute @workgroup_size(1) fn cs_main() { report[0] = arrayLength(&values); report[1] = values[0].x; }
"#;
    pollster::block_on(async move {
        let (renderer, target) = open().await;
        let wide = Shader::new(WIDE).expect("wide shader");
        let narrow = Shader::new(STEP).expect("narrow shader");
        let passes = vec![
            Pass::from_shader("wide", &wide),
            Pass::from_shader("narrow", &narrow),
        ];
        wide.set("values", vec![9u8; 160]).expect("ten wide items");
        narrow.set("values", pack_words(&[6])).expect("one word");
        for run in 0..3 {
            renderer.render(&passes, &target).expect("render");
            assert_eq!(read(&renderer, &wide, "report").await, [1, 6 + run]);
            let words = read(&renderer, &narrow, "values").await;
            assert_eq!(words, [7 + run, 1 + run, 1 + run, 1 + run]);
        }
    });
}

// Story: a compute pass keeps a root, and a hidden Model's shader declares it at another size.
// The hidden Model draws nothing, so the root keeps what the pass wrote.
#[test]
fn a_hidden_model_claims_no_root() {
    const DRAWN: &str = r#"
@group(0) @binding(0) var<storage, read> values: array<u32, 8>;
@vertex fn vs_main(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return vec4<f32>(position, 1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(f32(values[0])); }
"#;
    pollster::block_on(async move {
        let (renderer, target) = open().await;
        let fixed = Shader::new(FIXED).expect("fixed shader");
        let drawn = Shader::new(DRAWN).expect("drawn shader");
        let mesh = Mesh::new();
        mesh.add_vertices([[-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]]);
        let model = Model::new(mesh, drawn);
        model.set_visible(false);
        let paint = Pass::new("paint");
        paint.add(&model).expect("the model attaches");
        let passes = vec![Pass::from_shader("fixed", &fixed), paint];
        for run in 1..=3 {
            renderer.render(&passes, &target).expect("render");
            let values = read(&renderer, &fixed, "values").await;
            assert_eq!(values, [run * 10, 0, 0, 0]);
        }
    });
}

/// A small generator, so each seed gives the same run on every machine.
struct Dice(u64);

impl Dice {
    /// A number below `sides`.
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32 % sides
    }
}

/// What one shader set in `SHARED`, as the rules say it goes up: the words of its own copy,
/// when it last set the two fields and the items as a whole, and the words changed since.
#[derive(Default)]
struct Writer {
    words: Vec<u32>,
    fields: u32,
    items: u32,
    changes: Vec<(usize, u32)>,
}

/// Adds the step to each item and one to the count.
const SHARED: &str = r#"
struct Shared { step: u32, runs: u32, items: array<u32> }
@group(0) @binding(0) var<storage, read_write> shared_root: Shared;
@compute @workgroup_size(1) fn cs_main() {
    shared_root.runs += 1u;
    for (var i = 0u; i < arrayLength(&shared_root.items); i++) {
        shared_root.items[i] += shared_root.step;
    }
}
"#;

// Story: three shaders share a root. They set the whole of it, its items, one field or one item
// in any order, and render in any order. The buffer always holds what a plain model of
// the rules holds: the latest bytes, the fields and items set after them, and what the passes added.
#[test]
fn shared_sets_follow_a_plain_model() {
    pollster::block_on(async move {
        let (renderer, target) = open().await;
        for seed in 0..12 {
            let shaders: Vec<Shader> = (0..3)
                .map(|_| Shader::new(SHARED).expect("shared shader"))
                .collect();
            let mut writers: Vec<Writer> = Vec::new();
            writers.resize_with(3, || Writer {
                words: vec![0; 3],
                ..Writer::default()
            });
            let mut dice = Dice(seed + 1);
            let mut clock = 1;
            let (mut words, mut fields, mut items) = (vec![0u32; 3], 1, 1);
            // The first whole set replaces whatever the seed before left in the buffer.
            shaders[0]
                .set("shared_root", pack_words(&[0; 3]))
                .expect("reset");
            writers[0].fields = 1;
            writers[0].items = 1;
            renderer
                .render(&Pass::from_shader("reset", &shaders[0]), &target)
                .expect("reset render");
            words[1] = 1;

            for step in 0..60 {
                let pick = dice.roll(3) as usize;
                let (shader, writer) = (&shaders[pick], &mut writers[pick]);
                clock += 1;
                match dice.roll(6) {
                    0 => {
                        let length = 3 + dice.roll(6) as usize;
                        writer.words = (0..length).map(|_| dice.roll(100)).collect();
                        writer.changes = vec![(0, clock), (1, clock)];
                        writer.fields = clock;
                        writer.items = clock;
                        shader
                            .set("shared_root", pack_words(&writer.words))
                            .expect("whole root");
                    }
                    1 => {
                        let length = 1 + dice.roll(6) as usize;
                        writer.words.truncate(2);
                        writer.words.extend((0..length).map(|_| dice.roll(100)));
                        writer.changes.retain(|(word, _)| *word < 2);
                        writer.items = clock;
                        shader
                            .set("shared_root.items", pack_words(&writer.words[2..]))
                            .expect("items");
                    }
                    2 => {
                        writer.words[0] = dice.roll(10);
                        writer.changes.push((0, clock));
                        shader
                            .set("shared_root.step", writer.words[0])
                            .expect("a field");
                    }
                    3 => {
                        let word = 2 + dice.roll(writer.words.len() as u32 - 2) as usize;
                        writer.words[word] = dice.roll(100);
                        writer.changes.push((word, clock));
                        shader
                            .set(
                                &format!("shared_root.items[{}]", word - 2),
                                writer.words[word],
                            )
                            .expect("an item");
                    }
                    _ => {
                        let mut order = vec![0, 1, 2];
                        order.swap(0, dice.roll(3) as usize);
                        order.swap(1, 1 + dice.roll(2) as usize);
                        order.truncate(1 + dice.roll(3) as usize);
                        for &index in &order {
                            if writers[index].items > items {
                                items = writers[index].items;
                                words.truncate(2);
                                words.extend(&writers[index].words[2..]);
                            }
                            fields = fields.max(writers[index].fields);
                        }
                        for &index in &order {
                            let writer = &mut writers[index];
                            for (word, time) in writer.changes.drain(..) {
                                let held = if word < 2 { fields } else { items };
                                if time >= held && word < words.len() {
                                    words[word] = writer.words[word];
                                }
                            }
                        }
                        for _ in &order {
                            let add = words[0];
                            words[1] += 1;
                            words[2..].iter_mut().for_each(|item| *item += add);
                        }
                        let passes: Vec<Pass> = order
                            .iter()
                            .map(|&index| Pass::from_shader("shared", &shaders[index]))
                            .collect();
                        renderer.render(&passes, &target).expect("render");
                        assert_eq!(
                            read(&renderer, &shaders[order[0]], "shared_root").await,
                            words,
                            "seed {seed}, step {step}"
                        );
                    }
                }
            }
        }
    });
}
