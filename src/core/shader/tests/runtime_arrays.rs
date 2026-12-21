//! Storage roots that are, or end in, a runtime-sized array:
//! the bytes that give one its length, and the keys that reach its items.

use super::*;

/// `mail` holds 8 bytes, then 16 for each item. `loose` is an array on its own.
const OPEN: &str = r#"
struct Item { pos: vec2<f32>, kind: u32 }
struct Mail { total: u32, items: array<Item> }
@group(0) @binding(0) var<storage, read_write> mail: Mail;
@group(0) @binding(1) var<storage, read> loose: array<vec4<f32>>;
@compute @workgroup_size(1) fn cs_main() {
  mail.total = arrayLength(&mail.items) + arrayLength(&loose);
}
"#;

fn build() -> Shader {
    Shader::new(OPEN).expect("a shader with runtime-sized arrays")
}

fn refusal(result: Result<(), ShaderError>) -> String {
    result.expect_err("a refusal").to_string()
}

fn read_bytes(shader: &Shader, key: &str) -> Vec<u8> {
    match shader.object.get_uniform_data(key).expect("bytes") {
        UniformData::Bytes(bytes) => bytes,
        other => panic!("{key} reads as {other:?}"),
    }
}

// Story: a runtime-sized array starts with one zero item, and its keys are listed
// as a fixed one's are.
#[test]
fn an_unset_array_holds_one_zero_item() {
    let shader = build();
    assert_eq!(read_bytes(&shader, "loose"), [0; 16]);
    assert_eq!(read_bytes(&shader, "mail"), [0; 24]);
    assert_eq!(read_bytes(&shader, "mail.items"), [0; 16]);
    let mut keys = shader.list_keys();
    keys.sort();
    assert_eq!(keys, ["loose", "mail", "mail.items", "mail.total"]);
    let second = shader.set("loose[1]", [1.0; 4]);
    assert!(
        matches!(
            second,
            Err(ShaderError::IndexOutOfBounds {
                index: 1,
                len: 1,
                ..
            })
        ),
        "{second:?}"
    );
}

// Story: bytes on the root give the array its length, longer or shorter,
// and each item it then holds takes its own values.
#[test]
fn root_bytes_give_the_array_its_length() {
    let shader = build();
    for items in [5usize, 2, 9] {
        shader
            .set("loose", vec![1u8; items * 16])
            .expect("whole items");
        assert_eq!(read_bytes(&shader, "loose").len(), items * 16);
        let last = format!("loose[{}]", items - 1);
        shader.set(&last, [1.0, 2.0, 3.0, 4.0]).expect("last item");
        let value: [f32; 4] = shader.get(&last).expect("last item");
        assert_eq!(value, [1.0, 2.0, 3.0, 4.0]);
        let past = shader.set(&format!("loose[{items}]"), [0.0; 4]);
        assert!(
            matches!(past, Err(ShaderError::IndexOutOfBounds { len, .. }) if len == items),
            "{past:?}"
        );
    }
}

// Story: bytes on the array inside a struct replace its items and leave the rest of the struct.
#[test]
fn array_bytes_leave_the_fields_before_it() {
    let shader = build();
    shader.set("mail.total", 7).expect("total");
    shader
        .set("mail.items", vec![3u8; 3 * 16])
        .expect("three items");
    let bytes = read_bytes(&shader, "mail");
    assert_eq!(bytes.len(), 8 + 3 * 16);
    assert_eq!(bytes[..4], 7u32.to_le_bytes());
    assert_eq!(bytes[8..], [3; 3 * 16]);
    shader.set("mail.items[2].kind", 5).expect("a field");
    assert_eq!(shader.get::<u32>("mail.items[2].kind").expect("kind"), 5);
}

// Story: bytes that hold no whole number of items, or none, fail and change nothing.
#[test]
fn partial_items_are_refused() {
    let shader = build();
    shader.set("mail", vec![1u8; 8 + 32]).expect("two items");
    for (key, length, reason) in [
        ("loose", 0, "loose: expected at least 1 item(s), got 0"),
        (
            "loose",
            20,
            "loose: expected 16 bytes for each item, got 20",
        ),
        ("mail", 8, "mail: expected at least 1 item(s), got 0"),
        (
            "mail",
            32,
            "mail: expected 8 bytes, then 16 for each item, got 32",
        ),
        (
            "mail.items",
            24,
            "mail.items: expected 16 bytes for each item, got 24",
        ),
    ] {
        let text = refusal(shader.set(key, vec![9u8; length]));
        assert!(text.ends_with(reason), "{text}");
    }
    assert_eq!(read_bytes(&shader, "mail"), [1; 40]);
    let text = refusal(shader.set("loose", [1.0, 2.0]));
    assert!(text.contains("loose: expected raw bytes"), "{text}");
}

// Story: while a draw holds the storage, the app grows an array and sets an item only the
// longer one has. Both wait, and both land. An item no queued set makes room for is dropped.
#[test]
fn a_queued_length_makes_room_for_a_queued_item() {
    let shader = build();
    {
        let _busy = shader.object.storage.read();
        let early = shader.set("loose[2]", [1.0; 4]);
        assert!(early.is_err(), "nothing queued makes room for item 2");
        shader.set("loose", vec![0u8; 3 * 16]).expect("queues");
        shader.set("loose[2]", [5.0; 4]).expect("queues");
        shader.set("loose[3]", [6.0; 4]).expect("queues");
    }
    shader.object.flush_pending();
    assert_eq!(read_bytes(&shader, "loose").len(), 3 * 16);
    assert_eq!(shader.get::<[f32; 4]>("loose[2]").expect("item"), [5.0; 4]);

    {
        let _busy = shader.object.storage.read();
        shader.set("loose", vec![0u8; 4 * 16]).expect("queues");
    }
    shader
        .set("loose[3]", [7.0; 4])
        .expect("the queue lands before a direct set");
    assert_eq!(shader.get::<[f32; 4]>("loose[3]").expect("item"), [7.0; 4]);
}
