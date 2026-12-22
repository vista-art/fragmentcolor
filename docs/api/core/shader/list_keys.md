# Shader::list_keys() -> [string]

Returns a list of all keys in the [Shader](https://fragmentcolor.org/api/core/shader), including uniform names and struct fields using the dot notation. Array elements aren't listed, and `set` and `get` still take them by index, as in `u.items[2].v`.

When another thread is setting a value on the shader, `list_keys` waits for it to finish.

## Example

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {

use fragmentcolor::Shader;

let shader = Shader::default();
let keys = shader.list_keys();

# assert!(keys.contains(&"resolution".to_string()));
# Ok(())
# }
```
