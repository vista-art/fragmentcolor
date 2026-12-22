# Changelog

## 0.12.11: Runtime-sized arrays

A patch release that lets one shader read a storage array of any length. Every public signature stays the same.

### Highlights

- A storage root can be an `array<T>` with no length, or a struct that ends in one. The bytes passed to `shader.set` give it its length, and the shader reads that length with `arrayLength`.
- A compute shader and a render shader that share the array by name share its length too, so only one of them sets it.

### Upgrading from 0.12.10

0.12.11 keeps every public signature. One change in behavior can show:

- Two `set` calls made while another thread draws the shader land in the order they were made. A root's bytes and one of its items could land in either order, so the older value sometimes won.

### Shaders and storage

- `Shader::new` takes a runtime-sized array, which it refused with `TypeMismatch`. Bytes on the root, or on the array inside it such as `"swarm.items"`, hold whole items, and a partial item is an error that names the item's size. Items take keys such as `"swarm.items[3].pos"`, as the items of a fixed array do.
- A new length keeps the fields before the array as a compute pass left them. It puts a new buffer behind the root and builds no pipeline, since the pipeline is the same at every length.
- Between shaders that share the root, the latest bytes give the array its length and its items, whichever pass comes first. A shader that never sets the root takes the length its buffer has, in the first frame too. Every pass of a render sees one length, and a set that another thread makes meanwhile waits for the next render.
- `read_storage` returns a runtime-sized array at the length its buffer has, through any shader that declares the root.
- `render` refuses an array longer than the device binds with `LimitError` before it takes a frame.
- A value set right before `render` always draws in that frame. It could draw one frame late when another thread held the shader at that moment.
- `list_keys` waits for a `set` on another thread, where it returned an empty list.
- When the shaders of one render declare a storage root at two sizes, the passes of each size share one buffer, where every change of size started a new one.

### Website and docs

- The website's playground opens on the Shapes demo, and each demo says what you can do in it.
- The tutorials, guides and API reference read in shorter, plainer sentences.
- The guides on storage buffers and compute-driven simulation use runtime-sized arrays, which keeps the particle count in one place.

## 0.12.10: Free-threaded wheels

A patch release that restores free-threaded Python wheels on every platform, adds them for Python 3.15 and moves the dependencies to their newest releases. Every public signature stays the same.

### Python

- Every 64-bit target ships a free-threaded 3.14 wheel again. 0.12.9 built them on macOS alone, because a step guard also skipped the targets that left its matrix key out.
- Python 3.15 gets free-threaded wheels on every target, 32-bit included. A 32-bit target still has no 3.14t wheel: rust-numpy supports a free-threaded Python there only from 3.15.
- The Python healthcheck also tests the free-threaded 3.15 wheel. `./fc build_py` passes its arguments to `maturin build`, which builds a free-threaded wheel only when `-i` names the interpreter.

### Dependencies

- The crates move to their newest releases within their ranges, among them `serde` 1.0.230, `serde_json` 1.0.157 and `tokio` 1.54.2. `wgpu` and `naga` stay on 31.0.1, the newest.
- Gradle 9.9.4 builds the Android AAR.
- On the website, `@astrojs/starlight` moves to 0.43.3, `@astrojs/vercel` to 12.0.2 and `starlight-blog` to 0.31.1. Astro stays on 7.4 until Starlight supports 7.5, whose Markdown renderer would load a second copy beside Starlight's.
- Every web project builds with Vite 8.4.4, and Playwright 1.66 runs the web healthcheck.
- CI runs on Node 26, the active LTS.

## 0.12.9: Headless compute

A patch release for apps that compute and render without a window. Renders on one `Renderer` take turns, a native render waits once two frames are on the GPU, a lost device returns an error from every call that needs it, and readbacks return as soon as their bytes land. Raw bytes fill any key with a fixed size, `read_storage` reads one field or item, six registry colormaps draw the right colors, and every binary package carries the licenses of the code it holds. From this release on a patch never changes a public signature, and CI fails one that does.

### Highlights

- Two threads that render on one `Renderer` take turns, where they could draw one frame with the other's uniforms.
- A native render waits for the oldest frame once two are on the GPU, so a loop that renders headless no longer queues frames without limit.
- A lost device returns an error with its cause from `render`, the readbacks and the creates, where they returned `Ok` or an error that hid it.
- `shader.set` takes raw bytes on a field, an item or a uniform root, as it did on a storage root, and `renderer.read_storage(&shader, "out.values[1]")` reads one field or item back.
- `viridis`, `plasma`, `magma`, `inferno`, `cividis` and `spectral` draw matplotlib's colors.
- Every registry shader states its license, and every binary package ships the notices of the shaders it ports and of the Rust crates it links.
- Guides for headless Linux, the app lifecycle and Rust on iOS.

### Upgrading from 0.12.8

0.12.9 keeps every public signature. These changes in behavior can show:

- A native `render` blocks while two earlier renders are on the GPU, until the oldest finishes, and returns an error after 10 seconds of that wait. A `render` that a second thread starts on the same `Renderer` blocks until the first one submits. The web has no cap.
- Once the device is lost, `render` and `read_storage` return `DeviceError` with the cause in `detail`, a texture readback returns `TextureError::Readback`, and the creates return `InitializationError::DeviceError`, which `create_texture` and `create_storage_texture` wrap in `RendererError::InitializationError` and the other languages raise as the base `FragmentColorError`. A headless render or create returned `Ok`, a window render returned `SurfaceError::Validation`, and a read returned a generic map error. A new `Renderer` opens a new device.
- The six colormaps above draw different colors, so every picture that uses them changes. `plasma` ends in yellow, where its blue channel reached 3.6 at the end.
- `read_storage` refuses a root whose buffer the last render bound at another size, with `StorageBindingNotFound`, where it returned the bytes of the other shader's buffer. A shader that declares a storage root at a size another shader gave it a different one logs a warning, once for each root and size, since the new buffer drops what earlier passes wrote.
- On macOS and iOS `render` records every pass before it submits any, where it submitted between two compute passes. It still waits for the GPU after a compute pass that binds a storage texture with atomic access.
- The crate's license is `MIT AND Apache-2.0`, since the `turbo` colormap ports Google's Apache-2.0 code and `spectral` blends ColorBrewer's Apache-2.0 colors. A license audit that allows only MIT needs Apache-2.0 too.
- Rust 1.95 is the oldest Rust that builds the crate, as `parking_lot` 0.13 needs, and `rust-version` in `Cargo.toml` says so.
- `Shader::new` refuses an array in `var<immediate>`, as a root or inside a struct root, since naga 31 follows WGSL's rules for immediate data.
- A Swift package depends on `.upToNextMinor(from: "0.12.9")`. A minor release may change signatures, and a patch never does.
- `cargo install fragmentcolor` no longer installs a `uniffi-bindgen` binary. The binary builds with `--features uniffi-cli`, which `./fc build_ios` and `./fc build_android` pass.

### Renderer

- A render holds the `Renderer` from before it plans to its last submit, since renders share its uniform pool, texture pool, light sets and scratch state. On native the same lock keeps at most two renders on the GPU, and the next one waits for the oldest before it plans, since planning already queues mesh writes.
- A device-lost callback keeps the cause and logs it, also to the file `FC_GPU_ERROR_LOG` names. `render` checks it before it plans and after it submits, the readbacks before and after the copy, and every create before it opens anything.
- A readback returns as soon as its copy is mapped, where it slept once more after the bytes arrived, and it sleeps only while the queue is empty. Each readback buffer serves one read at a time, so two reads on two threads no longer map one buffer and fail.
- A render inside another executor, such as futures' `block_on` or a `LocalPool`, no longer panics, since every native target blocks on Material map uploads and error scopes with pollster.
- Each device no longer allocates a storage buffer that nothing wrote to.

### Shaders and storage

- Raw bytes on a field or an item behave as bytes on a root do: they must be exactly the key's size, land where the GPU reads the key, and keep its declared type, so a typed `set` or `get` works after them. A uniform root takes bytes too, and a texture, a sampler or a bool takes none.
- `read_storage` takes any storage key a `set` takes. It copies the 4-byte words that hold the key and returns only its bytes, two for one `f16`. A field the root lacks, or an item past the array's end, returns the `ShaderError` a `set` returns for it.
- `viridis`, `plasma`, `magma`, `inferno` and `cividis` held corrupted polynomial coefficients: `inferno` ended green-cyan and `cividis` went teal at its middle. They are new fits to matplotlib's data, and `spectral` blends ColorBrewer's 11 colors as matplotlib does. A test checks all six against matplotlib's tables, and the website's previews show the new colors.

### Licenses

- Line 1 of every registry shader is an SPDX line. A shader that ports outside code names its source and its holder's copyright and license, and `THIRD_PARTY_NOTICES.md` holds each holder's notice. The crate ships the file.
- `DEPENDENCY_NOTICES.md` lists the license of every Rust crate the binary packages link. The wheels, the sdist, the AAR, the npm package and the xcframework zip carry it beside `LICENSE.md` and `THIRD_PARTY_NOTICES.md`. The AAR carried no license file before.

### Build

- The `uniffi-bindgen` binary needs the `uniffi-cli` feature, so a dependent no longer compiles uniffi's CLI, `clap` or `cargo_metadata`. The unused `phf` and `uniffi` build dependencies and the unused `derive-new` dependency are gone, and `objc2-app-kit` builds only for the Python wheel.
- The crate declares a `cdylib` and an `rlib`. `./fc build_ios` asks for the static library itself, so a dependent no longer links one it never uses.
- `build.rs` runs the docs pipeline in a git checkout only when `FC_DOCS` is set, as this repository's `.cargo/config.toml` sets it. A crate that depends on FragmentColor by git or by path no longer runs the pipeline, or fails on its checks.
- The build no longer stamps its time into the library, and the GPU error report reads the build profile when it compiles.
- wgpu and naga move to 31, uniffi to 0.33, pyo3 and numpy to 0.30, syn to 3, glam to 0.34, csscolorparser to 0.9, parking_lot to 0.13 and pollster to 1. The web glue no longer rewrites the `null` that `popErrorScope` and `requestAdapter` resolve with, since wgpu 31 reads it as empty.

### Docs

- `read_storage`, `read_texture` and both `get_image` pages say that only the web yields while a readback waits. On native the call blocks the thread that awaits it, for at most 10 seconds, and Python holds the GIL meanwhile. `read_storage` shows how each language reads the bytes as numbers.
- The `render` page says which calls open the device, how a program that only computes gets a target, that renders on one `Renderer` take turns, what each call returns once the device is lost, and where macOS and iOS wait for the GPU.
- The `Shader` page says how a `Renderer` shares storage roots by name, so two simulations need roots of different names.
- `set_compute_dispatch` applies its counts to every shader in the pass, and shows how a list longer than one dimension spreads its workgroups over two. The `Texture` page shows how to shrink a texture without skipping texels, and how to read a large target back at a smaller size.
- The guides in `fragmentcolor::guides` add headless rendering on Linux, the app lifecycle and Rust on iOS, each run as a doctest.
- The Swift snippets depend on `.upToNextMinor(from:)`, and the welcome page runs `swift package add-dependency`, where it ran `swift package add`, which SwiftPM doesn't have.

### Packaging and CI

- A patch adds API and never removes or changes a signature in any language. `api_compatibility.yml` runs `cargo-semver-checks` on the Rust API, and `./fc signatures` compares `generated/signatures.txt`, one line per public type and member of the web, Python, Swift and Kotlin bindings, with the last release tag's copy.
- The library and integration tests also run on a macOS runner, whose virtual GPU runs the Metal paths.
- `./fc playground_demos` builds the Rust tab of every playground demo and renders it headless, and CI runs it on lavapipe. A GPU error in any frame fails the demo.
- A job resolves a lock for Rust 1.95 and checks the library with it.
- A pull request writes the dependency notices, so a crate whose license `cargo-about` can't read fails there.
- The commit that bumps the consumers after a release skips CI, whose checks failed with no jobs.
- The Android AAR builds with Gradle 9.9.3, the Android Gradle plugin 9.5.3 and Kotlin 2.5.0 against SDK 37, and depends on JNA 5.19.1 and kotlinx-coroutines 1.11.0. An app may still compile against SDK 28.
- Every workflow runs the newest major of each action. The docs site moves to Astro 7.4, Starlight 0.43 and starlight-blog 0.31, and the JavaScript example and the REPL to Vite 8.
- The free-threaded Python 3.14 wheels skip 32-bit Linux, musllinux and Windows, since rust-numpy 0.30 supports a free-threaded Python on a 32-bit target only from 3.15.

## 0.12.8: Materials

A patch release that gives each shading model a type of its own: `PbrMaterial`, `UnlitMaterial` and `ToonMaterial`, each with a `MaterialMap` for every texture it samples. A `Shader` is the custom material, a storage `set` uploads only the bytes it changes, and one Errors page lists every error class. Signatures change in every language, as in 0.12.7, and the names kept for old ones go.

### Highlights

- `PbrMaterial`, `UnlitMaterial` and `ToonMaterial` replace `Material::pbr()`, and each takes only the settings its shading model reads.
- `ToonMaterial` lights in flat steps, with a hard highlight, a rim along the edges and an optional ramp texture.
- Each map is a `MaterialMap` that sets its texture, UV set and transform in one chain, and takes another map's texture with one upload.
- A `Shader` is the custom material, and sets its own blending and face culling.
- A storage `set` uploads only the bytes it changes. What a compute pass wrote beside them stays.
- Swift and Kotlin throw the error class Python raises, with the same message and fields.
- The playground's glTF fish takes turns between PBR, toon and unlit, and the PBR fish lies in the shadows of its own fins, with light glowing through them.

### Upgrading from 0.12.7

0.12.8 changes code in every language. Cargo's `0.12`, npm's `^0.12.7`, pip's `~=0.12.7` and SwiftPM's `.upToNextMinor(from: "0.12.7")` all pick it up, so pin `0.12.7` exactly until your code follows these changes:

- `Material::pbr()` is `PbrMaterial::new()`: `new PbrMaterial()` in JavaScript, `PbrMaterial()` in Python, Swift and Kotlin. Its number setters keep their names and arguments.
- `Material::custom(shader)` goes. Pass the `Shader` to `Model::new` as it is. The renderer fills the `camera`, `lights` and `model_0` to `model_3` slots it declares, as before. A custom shader culls back faces, as it did. Set blending on it with `shader.alpha_mode(AlphaMode::Blend)`.
- Each texture setter becomes a map: `base_color_texture(input)` is `base_color_map().texture(input)`, and the same goes for `metallic_roughness`, `normal`, `occlusion` and `emissive`. `texture_uv(slot, set)` is `map.uv(set)` and `texture_transform(slot, offset, scale, rotation)` is `map.transform(offset, scale, rotation)`, so `TextureSlot` goes. On Swift and Kotlin, `baseColorSource(input, options)` and the other four are `map.texture(...)`, as in every other language. It takes the `Texture`, bytes, path or `Mipmap` itself, where `baseColorSource` took it wrapped in a `TextureData`.
- `model.material()` returns what the Model draws with. Rust gets the `Material` enum, `Material::Pbr(PbrMaterial)`, `Material::Unlit(UnlitMaterial)`, `Material::Toon(ToonMaterial)` or `Material::Custom(Shader)`, which is `#[non_exhaustive]`. JavaScript, Python, Swift and Kotlin get the material object or the `Shader` itself, which each narrows as it narrows any value: `instanceof`, `isinstance`, `as?` or `is`. Swift types it as `any Material`, a protocol each of those four conforms to, and Kotlin as `Any`.
- Every `Shader` culls back faces. One drawn on its own, without a Model, drew both. A triangle whose vertices run clockwise on screen no longer draws there: a flat shape wound clockwise, or a `Quad` whose `min` lies above or right of its `max`. Call `shader.double_sided(true)` to draw both faces again, or wind the triangle counter-clockwise. Models culled back faces already. `Shader::default()` and the hello triangle examples now wind counter-clockwise, and fullscreen triangles already did.
- `Scene::load` builds an `UnlitMaterial` for a glTF material with `KHR_materials_unlit`, where it built a `PbrMaterial` that lit it.
- `MaterialError::UvSet` is a struct variant, `{ call, set }`, whose message names the map: `PbrMaterial::normal_map().uv takes UV set 0 or 1, got 2`.
- `MaterialError` gains `Bands`, for `bands(0)`, and `NoUv`, for a UV set or transform on the toon ramp. The enum isn't `#[non_exhaustive]`, so a Rust `match` that lists every variant needs new arms.
- Swift's and Kotlin's `MobileTextureInput` is `TextureData`, the Rust name, as in `TextureData.bytes(data)`. The old name goes.
- The names kept for old ones go in every language. JavaScript's `CanvasTarget` and Python's `fragmentcolor.RenderCanvasTarget` are `WindowTarget`. Swift's and Kotlin's `MobileWindowTarget`, `MobileTextureTarget` and `TextureRegionMobile` are `WindowTarget`, `TextureTarget` and `TextureRegion`.
- The forms 0.12.6 deprecated go too. Swift's `Shader.new([...])` is `Shader([...])`, and `Shader.setRegistry(baseUrl: url)` is `Shader.setRegistry(url)`. Swift's `createTexture` and `createStorageTexture` take their parts as separate arguments, as in `createTexture(bytes, size)`, where they also took one tuple. Kotlin's top-level `ShaderFetch(input)` is `Shader.fetch(input)`, and Python's `create_storage_texture` takes `usage=bits`, not `usage_bits=bits`.
- Rust's `App::window_id()` is `App::primary_window_id()`.
- Swift's and Kotlin's `shader.get(key)` returns the plain value, the one JavaScript and Python return: a `Bool`, `UInt32`, `Int32` or `Float`, a list of numbers, a `TextureId`, a `SamplerInfo` or bytes, typed `Any`, as in `try shader.get("resolution") as? [Float]`. It returned the `UniformData` enum, and the `float`, `floats` and `bytes` accessors on that enum go. `TextureMeta` and its reflection enums leave the Swift and Kotlin bindings, as do the shape records `ArrayElement`, `StructShape`, `StructField`, `StorageEntry`, `PushEntry` and `StorageAccess`.
- JavaScript's `shader.get(key)` on a sampler key returns a `SamplerInfo`, where it returned a plain `{ comparison }` object. `comparison` is a read-only getter on the class, which a spread copy or `JSON.stringify` doesn't see. Read `info.comparison`.
- A texture slot reads back as its `TextureId` in every language. JavaScript returned the number inside it, and Python a `TextureMeta`.
- JavaScript's sampler `compare` takes the `CompareFunction` enum, as in `{ compare: CompareFunction.LessEqual }`, the one form the other bindings take. A name such as `'less'` or `'<='` throws a `TypeError`.
- JavaScript's `SamplerOptions` fields are `repeatX` and `repeatY`, in JavaScript's case, as Swift and Kotlin spell them. `options.repeat_x` reads `undefined` now, and a write to it sets a plain property the sampler never reads.
- Swift's `FragmentColorError` and Kotlin's `FragmentColorException` throw the class Python raises, as a case of the same name without its `Error` suffix, where they folded most errors into `Init`, `Render` and `Shader`. The cases are `Other`, for an error Python raises as the base `FragmentColorError`, `InvalidInput`, `UnsupportedMipmapFormat`, `MalformedImage`, `OccludedSurface`, `Device`, `Limit`, `Feature`, `Binding`, `Entry`, `SceneLoad`, `Light`, `Camera` and `Material`. `Occluded` is `OccludedSurface`. A `catch` or `when` on `Init`, `Render` or `Shader` catches `Other`, or the class the error now takes, such as `Material` for `ToonMaterial.bands(0)` and `InvalidInput` for a matrix of the wrong shape.
- Every Swift and Kotlin case carries the error's text as its first field, `message`, before the fields it had, so a Swift pattern such as `case let .Limit(item, limit, value, max)` becomes `case let .Limit(_, item, limit, value, max)`. Kotlin's `message` is that text, where it listed the fields, as `kind=VALIDATION, label=frame, detail=...`. Each error's `name` in Swift and Kotlin is the class Python raises, as a JavaScript error's `name` is, such as `"MaterialError"`.
- Kotlin's `Model(mesh, material)` throws `IllegalArgumentException` for an object that is no material, as JavaScript and Python throw a `TypeError`.
- Python's exceptions take the names `fragmentcolor` exports: `fragmentcolor.FragmentColorError`, `fragmentcolor.InvalidInputError` and the rest. The base class was `fragment_color.PyFragmentColorError`, and the others sat in a `fragment_color` module that doesn't exist. `type(e).__name__` now matches the `name` JavaScript gives the same error.
- JavaScript's and Python's errors take their text and fields from the error they pass on. A texture's error from `createTexture` or a material map reads as the texture's own message, where JavaScript added `Texture error: ` in front, and a device error there carries `kind`, `label` and `detail`, which JavaScript, and Python for a material map, left out.

### Materials

- `PbrMaterial` is glTF's metallic-roughness model, what `Material::pbr()` built, with the number setters `base_color`, `metallic`, `roughness`, `normal_scale`, `occlusion_strength`, `emissive`, `alpha_cutoff`, `uv_transform`, `alpha_mode` and `double_sided`.
- Its five maps, `base_color_map()`, `metallic_roughness_map()`, `normal_map()`, `occlusion_map()` and `emissive_map()`, each return a `MaterialMap`, whose `texture`, `uv` and `transform` set what that map samples and chain: `gold.normal_map().texture(&tiles)?.uv(1)?.transform([0.0, 0.0], [4.0, 4.0], 0.0)?`. A refused call names the map, such as `PbrMaterial::normal_map().transform: rotation must be finite, got NaN`, and changes nothing.
- A map takes another map's texture: `toon.base_color_map().texture(&pbr.base_color_map())?` in Rust, `toon.baseColorMap().texture(pbr.baseColorMap())` in JavaScript, Swift and Kotlin, and `toon.base_color_map().texture(pbr.base_color_map())` in Python. Both maps sample one texture under one `TextureId`, so each Renderer uploads it once, and a `ToonMaterial` or `UnlitMaterial` can draw the textures a glTF file gave its `PbrMaterial`. A map in the other color space, such as a normal map given a base color map, uploads a copy of its own from the same source. The receiving map keeps its own UV set and transform. A map with no texture to give raises `InvalidInputError`, and a map that later takes a new source gets a texture of its own while the other keeps the old one.
- `UnlitMaterial` draws its base color times its one map, `base_color_map()`, and the vertex color, with no lighting, for UI, sprites, baked lighting and debug views. It has `base_color`, `alpha_cutoff`, `alpha_mode` and `double_sided`, which mean what they mean on `PbrMaterial`, and takes the same vertex layout. The glTF loader builds one for each material with `KHR_materials_unlit`.
- `ToonMaterial` is cel shading. Each light's diffuse term steps up in `bands(n)` even steps, three by default, or reads a `ramp_map()` gradient wider than one texel, `highlight` and `highlight_size` add a hard highlight, and `rim` and `rim_width` color the faces seen edge-on. It has `base_color`, `base_color_map()`, `alpha_cutoff`, `alpha_mode` and `double_sided` as the other types do, takes the same vertex layout, and reads the lights `PbrMaterial` reads, through the same clustered light loops, at the same brightness. `bands(0)` returns `MaterialError::Bands`, and the ramp's `uv` and `transform` return `MaterialError::NoUv`, since it reads the light level, not the mesh's UVs.
- A `Shader` is the custom material. `Model::new` takes a `PbrMaterial`, an `UnlitMaterial`, a `ToonMaterial`, a `Shader` or the `Material` enum in Rust, and the material object in every binding.
- `Shader::alpha_mode` and `Shader::double_sided` set a shader's blending and face culling, in every language, whether it draws a Model or draws on its own. A `Shader` is single-sided by default, as the materials are.
- A double-sided `PbrMaterial` or `ToonMaterial` lights a back face as the side the camera sees, with the normal turned toward the camera. `PbrMaterial` shaded a back face with the front's normal, so it drew dark where the camera's side was lit.
- A double-sided `PbrMaterial` or `ToonMaterial` on a `Model` mirrored by a negative scale, such as `model.scale([-1, 1, 1])` or a glTF node with a negative scale, lights its outer faces as the front. `PbrMaterial` drew the sunlit side dark, and `ToonMaterial` filled it with the rim color. Single-sided materials light each face they draw along its own normal, as before.
- A `PbrMaterial` on a mirrored `Model` reads its normal map as the mirror image of the unmirrored one, and its bumps light from the side they face. The bitangent ignored the mirroring, which turned the map's green channel upside down.
- The `Material` page lists the material types and what the renderer fills in a custom shader, and `PbrMaterial`, `UnlitMaterial`, `ToonMaterial` and `MaterialMap` get pages of their own.
- Swift takes an integer literal for every number a material, a light or a camera takes, such as `light.setIntensity(3)`, `ToonMaterial().rimWidth(0)` and `Camera.perspective(1, 2, 1, 100)`, which the `Double` overloads made ambiguous.

### Shaders and uniforms

- A `Shader.set` on a field or an item of a storage root uploads only those bytes at the next render, in every language, so the rest of the root keeps what a compute pass wrote there. It uploaded the whole root from the shader's copy, so a compute pass that kept state in a root, such as counts beside a `step` the app sets each frame, lost that state on every `set`. An upload covers whole 4-byte words, so a `set` of one `f16` also writes the `f16` that shares its word. Raw bytes on the root still replace all of it, and so does a render that creates or recreates the root's buffer. When two Renderers draw one shader, each uploads only the sets it hasn't taken yet and keeps what its own compute passes wrote. Two shaders that declare a root at the same size share one buffer, and the first render of either on a buffer the other created uploads each field and item it ever set. Changes to items apart from each other go up through one staging buffer.
- `shader.get(key)` on a sampler key returns a `SamplerInfo` in every language, with a read-only `comparison` that says whether the slot is a `sampler_comparison`. Rust reads it as `let info: SamplerInfo = shader.get("shadow")?`. Python imports `SamplerInfo` from `fragmentcolor`, and it compares and hashes by value.
- A `Shader` that declares `override DOUBLE_SIDED: bool` gets its `double_sided` setting as the value, as `ENCODE_SRGB` gets the target's encoding.

### Bindings

- Python's `Pass.set_viewport` takes a dict, `{"x": 0, "y": 0, "width": 4, "height": 4}` or `{"min_x": 0, "min_y": 0, "max_x": 4, "max_y": 4}`, each key also in its camelCase form, as JavaScript's `setViewport` takes an object. A key set to `None` counts as missing, as JavaScript reads `null`.
- Python's `Scene.add_pass` and `Scene.remove_pass` take the keyword `pass_`, the name the stub gives it, and `help(Scene.load)` shows its `True` defaults.
- JavaScript's `Mesh.fromVertices`, `Mesh.addVertices` and `Mesh.addInstances` name their parameters `vertices` and `items` in the TypeScript types, as Python names them.

### Errors

- One Errors page at /api/errors lists every error class, when it's raised and its fields, with `kind` among `DeviceError`'s. `DeviceError` and `ErrorKind` leave the API menu, the Errors link ends it, and /api/errors/deviceerror and /api/errors/errorkind redirect to its `DeviceError` section.
- Python's errors pickle by their class, and one raised in a `multiprocessing` worker reaches the parent as the same class with its fields. That includes a `DeviceError`'s `kind`, which pickles as the `ErrorKind` variant it names.
- An argument of the wrong type raises a `TypeError` that names the call and what it takes, with the same text in JavaScript and Python apart from each language's spellings, such as `Pass.add_shader: shader must be a Shader, got int` in Python and `Pass.addShader: shader must be a Shader, got number` in JavaScript. That holds for a class, a list, a string, a boolean, a size, a region, sampler options and a texture id. Python's message named a binding class, such as `PyMapInput`, or gave pyo3's `'int' object is not an instance of 'Shader'`, and JavaScript's gave `expected instance of Shader` or left out the call.
- A viewport dict or object that holds neither a whole `x`, `y`, `width` and `height` nor a whole set of bounds raises `InvalidInputError`, naming the keys it needs. JavaScript threw a `TypeError`, which both bindings keep for a value of the wrong type.
- A size, a region or a byte list that a binding reads with a number it can't take raises `InvalidInputError` with one text in every binding, naming the call and the item or key, such as `Pass.setViewport: item 0 must be a whole number from 0 to 4294967295, got -1`. That covers `ScreenRegion`, `Size`, viewports, texture sizes, write regions and byte lists. Every binding checks a region's far edge before a side of 0, and reads arguments in one order, so one mistake in two arguments raises the same error everywhere: a write region before its bytes, a storage texture's size before its bytes, a texture source before its size, and a mip chain's format and size before its bytes. JavaScript and Python left the call out of a region or size error, several of their write region and texture input errors began with `Invalid texture input:`, and Swift and Kotlin named a bare method such as `createTexture`, with `300 is not a byte` for a byte.
- A size that differs from the one an `ImageData`, a canvas or an ndarray brings names the call and prints both sizes as `4x4`, where it printed Rust's `Size { width: 4, ... }`. A `Texture` given beside options gets one message in JavaScript and Python, `... so it takes none`.
- Python's size dict reads a key set to `None` as missing, as JavaScript reads `null` and Python's viewport and region dicts already did.
- Python's `SamplerOptions` fields refuse a value of the wrong type with a `TypeError` that names the field, such as `SamplerOptions.compare must be a CompareFunction, got str`, and keep the old value, as JavaScript's do.

### Website and examples

- The `toon_outline` example inks the outlines of toon-shaded shapes in a pass of its own, after the scene. A first pass draws each shape's normals and depth into two textures, and a fullscreen pass blends ink over the pixels where the depth jumps, along a silhouette, or the normal turns, along a crease. It opens a window, or saves one frame with `--png`.
- The playground's glTF fish takes turns between `PbrMaterial`, `ToonMaterial` and `UnlitMaterial`, four seconds each, until M or the Style button on a touch screen switches it by hand. For each Model the file loads, the demo adds a toon and an unlit Model over the same `Mesh`, whose maps take the PBR material's base color texture with `map.texture(map)`, and `set_visible` shows only the current style's Models. The pass that draws the fish to the screen paints the toon fish flat, inks its outline and the edges where a fin crosses the body, and names the style in a corner label. Every language's tab does the same and needs 0.12.8.
- The PBR fish takes a third of the roughness its file gives the scales and twice the depth of their normal map, which reads wet. An orthographic `Camera` along each light draws the fish into a map in a pass of its own, with a `Shader` the demo writes. A shade pass draws the fish again from the scene's camera and reads both maps. The key light's map tells it where the fins and body shadow the fish. From the rim light's map it reads how far that light travels through the fish, and where that is a few millimeters, through the thin fins, the light comes out amber. The shade pass also lays drifting ripples of light, from the registry's `noise/worley2`, over the points the key light reaches.
- The walkable world's tabs build their materials with `PbrMaterial` and need 0.12.8, and the Swift tab marks `setIntensity` with `try`.
- Playground demos that take keys can list touch `buttons`, each of which holds its key down while a finger is on it, in the playground and in the `index.js` tab. A released key stays down for one more frame, and a quick tap still reaches `frame()`. A demo with keys can set `stick: false` to leave out the touch stick, as the fish does.
- /api/scene/textureslot redirects to `MaterialMap`, the Targets group lists Target, WindowTarget, then TextureTarget, and the 3D scenes blog post links to material anchors that exist.

## 0.12.7: Device checks and typed errors

A patch release that checks shaders, meshes, textures and passes against the device before the GPU sees them, and returns every failure as a typed error that matches across Rust, JavaScript, Python, Swift and Kotlin. Lights lose their fixed cap, a texture a pass draws into can resize, and each PBR texture slot picks its own UV set.

### Highlights

- `render` checks shaders, meshes, textures and passes against the device before it takes a frame, and returns what the GPU rejects as a `DeviceError` where it drew nothing without a word.
- Every error has a class that matches across Rust, JavaScript, Python, Swift and Kotlin.
- Every binding refuses NaN, infinities and numbers past the 32-bit float range, with an error that names the call and the item.
- Lights have no fixed cap. A compute pass sorts them into a grid of cells over the camera view.
- Shaders use `f16`, subgroups, `primitive_index`, texture atomics and `texture_external` slots where the device has them.
- A texture is freed when the last thing holding it drops, and a texture a pass draws into can resize.
- PBR encodes sRGB on 8-bit targets, a pass that draws models gets a depth buffer, and each texture slot samples its own UV set through its own transform.
- Three tutorials and a walkable world demo join the website.

### Upgrading from 0.12.6

0.12.7 changes code in every language. Cargo's `0.12`, npm's `^0.12.6`, pip's `~=0.12.6` and SwiftPM's `.upToNextMinor(from: "0.12.6")` all pick it up, so pin `0.12.6` exactly until your code follows these groups of changes, which "Breaking and behavior changes" lists one by one:

- Calls that can fail say so. `render`, `resize`, `add_shader`, `set_clear_color`, `Shader::from_mesh`, the `Camera` and `Light` constructors, `Scene::ambient`, the `Model` transform calls and every `Material` setter, among others, return a `Result` in Rust, throw in JavaScript and Kotlin, raise in Python and need `try` in Swift. `render` returns what the GPU rejects instead of success.
- Errors have classes. Python raises a subclass of `FragmentColorError`, such as `InvalidInputError` or `DeviceError`, and a JavaScript error's `name` is that class. The Rust error enums gain variants, so a `match` that lists every variant needs new arms.
- An invalid number is an error that names the call and the item: NaN, an infinity, a float past the `f32` range, a fraction where a whole number belongs, or a negative size. These were clamped, zeroed or dropped.
- Rust imports every type from the crate root, as `fragmentcolor::ShaderError`, and builds one type from another with `From`, `TryFrom` and `str::parse`, such as `ScreenRegion::try_from((x, y, w, h))` and `"#ff8000".parse::<Color>()`.
- A region of two pairs is an origin and a size in every language.
- `TextureFormat` values from `Depth32Float` on are 3 higher, which moves the numbers JavaScript stores, Python's `int()`, Kotlin's `ordinal` and a Rust `as` cast, and a `match` over every format needs arms for the three new ones.
- In Rust and Python, a list of passes runs the passes each one requires, as the other languages do, and a pass listed twice runs once.
- `TextureInputMobile` is `MobileTextureInput` in Swift and Kotlin, and Python's `Shader.from_vertex` takes its argument as `vertex`.
- PBR scenes on 8-bit targets draw brighter, since `Material::pbr` encodes them as sRGB, and a pass that draws models gets a depth buffer.
- A `TextureId` alone doesn't keep its texture. The renderer frees a texture when its last handle, uniform and pass target drop.

### Renderer and meshes

- `Shader.add_mesh` fails when a later vertex or instance lacks an attribute the shader reads, and the error names the attribute and the index: `color: expected vec4<f32>, got no value at vertex 3`. Only the first vertex and instance were checked, and a later one drew with zeros.
- `Material::pbr` writes light the target can show. On the `Rgba8Unorm` and `Bgra8Unorm` targets FragmentColor creates, which hold display values, it encodes as sRGB, so PBR scenes, docs images and goldens drawn there get brighter: they rendered dark and harsh. An sRGB target encodes on write and a float target keeps linear light, so both get linear light, and nothing encodes twice. The renderer sets the shader's `override ENCODE_SRGB: bool` from the target's format, and a custom shader that declares it gets the same value.
- The renderer releases a texture when the last thing holding it drops: every `Texture` handle, the `TextureTarget` that owns it, and each shader uniform or pass target that binds it. It kept every texture until `unregister_texture`, so a demo that made a new texture on each resize leaked the old ones.
- A pass that draws `Model`s and sets no depth target draws with a depth buffer, so overlapping scenes now draw with depth: the nearest surface shows whatever order the models were added in, where a far model added last covered a near one. The buffer matches the pass's color attachment in size and sample count. The renderer reuses it from frame to frame and frees it a few renders after the target changes size. The shaders in that pass that draw no model, such as a fullscreen backdrop or an overlay, ignore depth and draw in order, so a backdrop drawn first stays behind the models. `Pass.set_depth_target` still sets a pass's own depth texture, and passes without models, such as 2D and fullscreen passes, draw without depth.
- PBR materials light a `Model` scaled differently along each axis, or mirrored, the way its surfaces face. The registry's `mesh_transform_normal` uses the inverse transpose of the model matrix, where the plain matrix tilted normals toward the stretched axis.
- `Renderer.render` returns the errors the GPU raises for a frame in Rust, Python, Swift and Kotlin: validation errors, internal errors such as a shader the backend compiler refuses, and running out of memory. It builds each render and compute pipeline, and records and submits each frame, inside error scopes, and returns what they catch as `RendererError::DeviceError`, labeled with the pipeline, the frame, or the bind group or texture view that failed. Its `kind`, of the new `ErrorKind` enum, is `Validation`, `Internal` or `Memory`, from the scope that caught it. When one error causes another, the first one returns. It returned success, drew nothing and logged an uncaptured error on every frame. A pipeline that fails to build stays out of the cache, so the next frame builds it again and reports the same error. A failed frame is still presented and shows a cleared image, or on Apple GPUs what the passes before a compute submit drew, while a shader without its mesh or an instance count past the mesh's instances fails before `render` takes a frame, so a window keeps its last image. JavaScript gets these errors later, as the JavaScript notes below describe.
- A hidden `Model` draws nothing, and neither does a `Model` mesh in a pass the Model isn't in, as when two passes share one `Material`. Either one lost the whole frame to a GPU error, or drew the mesh at another Model's transform. The skip holds per shader and per pass: a shader that draws any of the pass's Models skips a Model's mesh that no visible Model of the pass draws through it. A shader of your own that draws none of the pass's Models, such as an outline, still draws the mesh when it reads no Model columns. A mesh the frame skips isn't checked either, so a hidden Model whose mesh is still taking its vertices doesn't fail the frame for the visible Models that share its material.
- `render` of a shader that reads `@location` vertex inputs and has no mesh returns `ShaderError::InvalidKey` naming the input, in all five languages. That covers a shader rendered on its own and one whose meshes were removed. It built a pipeline wgpu rejected and drew nothing.
- A shader that takes its vertex inputs as `@location` members of a struct argument draws a mesh, in all five languages. Each member reads the mesh attribute of its own name, as an argument does, in `Shader.add_mesh`, `validate_mesh` and `render`. `add_mesh` said a shader whose only inputs were struct members had no vertex inputs and drew fullscreen, and one that also took plain `@location` arguments attached the mesh and failed validation at render.
- A mesh whose index list is empty draws nothing, where `render` panicked with "buffer slice can not be empty".
- `render` returns `MeshError::InvalidInstance` when `set_instance_count` asks for more instances than the mesh holds and the shader reads instance attributes. A shader that reads none, such as one that indexes a storage buffer with `@builtin(instance_index)`, draws any count. A shader that draws none of the pass's Models and reads the Model columns of a `Model`'s mesh gets the error too, whether that Model is visible or not: a Material's shader rendered on its own, or an outline of your own that follows the Model's transform. Its message names the columns the shader reads and says that no Model in the pass draws the mesh with that shader. It lost the frame to a GPU error.
- One shader draws meshes that lay out their data differently, in all five languages. Each vertex layout gets a pipeline of its own, and meshes with equal layouts share one. Every mesh drew with the first mesh's layout, so a mesh with another stride or other attributes drew wrong vertices without an error, and one with a narrower instance stream lost the frame to a GPU error. That covers two `Model`s that share a `Material` and whose meshes carry different attributes.
- `render` checks each shader's vertex inputs and the layout of each mesh against the device before any pipeline builds, in every language, the web included. A vertex input at a location past `max_vertex_attributes`, with or without a mesh, and a vertex or instance stride past `max_vertex_buffer_array_stride`, return `RendererError::LimitError`, which names the input or the stride, the limit, the value it needs and the device's maximum, as the shader checks do. On WebGL2 the device opens with the 255-byte stride limit WebGL takes, which wgpu doesn't report. In 0.12.6 each one lost the frame to a GPU error, and on WebGL2 a stride past 255 bytes dropped attributes without one.
- Mesh data that needs a GPU buffer past the device's `max_buffer_size` makes `render` return `RendererError::LimitError`, which names the vertex, index, instance or Model instance buffer. It lost the frame to a GPU error.
- Indices from `Mesh.set_indices` form whole triangles of vertices the mesh holds. `render` returns the new `MeshError::IndexRange` for an index past the last vertex, and the new `MeshError::IndexCount` for a count that isn't a multiple of 3. The GPU read a vertex of zeros, or dropped the last indices, without an error.
- A vertex or instance added after the mesh attaches holds every attribute the attached shaders read, or `render` returns `MeshError::InvalidVertex` or `MeshError::InvalidInstance`, worded as the attach words it: `cell: expected vec2<i32>, got no value at vertex 3`. That holds for instances added after `clear_instances` too, and a shader that reads instance attributes from a mesh with no instances gets the error. The GPU read zeros in its place, or a vertex attribute at the same location. A shader that lets go of the mesh, through `remove_mesh`, `clear_meshes` or by dropping, stops asking for its attributes, and the shader of the mesh quick view asks for none. A pass that requires a mesh while it is empty draws it once it has vertices, and a quick view whose mesh another thread keeps changing through every check makes `render` return the new `MeshError::Busy`.
- A mesh without `set_indices` draws its vertices in threes, and `render` returns the new `MeshError::VertexCount` for a count that isn't a multiple of 3, where the GPU dropped the last vertices. `add_vertices` and `add_instances` land as one change, so a render on another thread sees the whole batch or none of it. A render while another thread adds to the mesh, or attaches it to a shader, draws the mesh as the render checked it and never draws a partial triangle. `Scene.load` refuses a glTF TRIANGLES primitive whose index or vertex count isn't a multiple of 3, naming the primitive, as glTF requires.
- A vertex that sets a property named `position` fails `Shader.add_mesh` with `ShaderError::InvalidKey`, and `render` returns `MeshError::InvalidVertex` for one added later. The value never reached the GPU, which read the position from `Vertex::new`.
- Instances without properties count, so three of them draw the mesh three times, with `@builtin(instance_index)` from 0 to 2. They drew once unless `set_instance_count` said otherwise.
- A `Model` that `Scene.add`, `Scene.add_to` or `Pass.add` refuses leaves the pass and its mesh as they were, and a refused first `Scene.add` of a Model leaves no default pass. In 0.12.6 its material's shader stayed on the pass with no mesh, so the next `render` returned success and lost the frame to a GPU error, and the mesh kept the Model columns as its instance layout, where `render` of a shader that read the mesh's own instance attributes failed to find them. Objects that several threads add to a `Scene` at once all land on a pass the scene draws, and a camera that `Scene.add_to` brings while another thread renders the scene for the first time is the one the scene draws with.
- The mesh quick view, `render` of a `Mesh`, returns the reason its shader refuses the mesh, such as a vertex property named `position`, on every render. In 0.12.6 it drew the mesh without that property, and a `render` of a `Mesh` on one thread could hang with an `add_vertex` on another. Its shader reads `color` at `@location(1)`, so a mesh whose color comes after many other properties fits a 16-attribute device.
- A mesh draws with every `Renderer` that renders it, each from buffers of its own. In 0.12.6 a mesh that a second `Renderer` drew panicked inside wgpu in Rust, Python, Swift and Kotlin, which stopped the app, since its buffers lived on the first Renderer's device.
- A `Material` map set from bytes, a path, a URL or a `Mipmap` draws with every `Renderer`, each from a copy of its own, in all five languages. The Material keeps the source, and each `Renderer` uploads its copy at `load`, or at its first `render` on native. In 0.12.6 only the Renderer that loaded a map first drew it, and every other Renderer drew the slot's 1x1 default, or one of its own textures under the same id, without an error. A dropped `Renderer` frees its copies, and a dropped Material frees them in every Renderer. A map set again draws its old copy until each `Renderer` loads the new one, and `Shader.get` on the slot returns the map's id from the setter call on. The glTF loader keeps each image as the file holds it, the bytes inside a `.glb` or a data URI, or the path of a file beside a `.gltf`, and slots that read one image, such as an ORM texture, share that source. Each `Renderer` decodes the image when it loads the map, so a `Scene` keeps about its file's size in RAM for as long as its Materials hold the maps. 0.12.6 decoded every image at `Scene.load` and freed the pixels after the first upload.
- `Pass.set_clear_color` hands each channel to the GPU as given, in every language. A float target such as `Rgba16Float` clears to `[4.0, -1.0, 0.25, 1.0]`, and a unorm target clamps on the GPU. Each channel was clamped to 0 to 1 and truncated to 8 bits first, so 0.5 cleared to 127/255.
- `render` checks each render pass against the attachment it draws into before the pass records, in every language. A depth target whose width or height differs from the color attachment's returns the new `RendererError::DepthSizeMismatch`, which names both sizes, as a different sample count returns `DepthSampleCountMismatch`. A shader whose `@location(0)` output the format can't take, such as `vec4<f32>` into an `Rgba32Uint` target, returns `PassError::InvalidColorTarget`, and so does `AlphaMode::Blend` into a format that never blends, such as an integer format, or from a shader that writes fewer than four channels, since blending reads the alpha. In 0.12.6 each one lost the frame: `render` returned success, and the GPU's error reached only the log, or `console.error` on the web. The browser refused a blended output without alpha that native drew. A pass with a target of its own fails before `render` takes a frame, and so does a viewport with a side past the device's largest 2D texture, which returns the new `PassError::ViewportLimit`. 0.12.6 shrank that side to the limit and squeezed the image to another zoom.
- The device opens with float32 blending wherever the GPU offers it, so `AlphaMode::Blend` into an `Rgba32Float` target draws there. A device without it refuses the pass with `RendererError::FeatureError`, which Python raises as `FeatureError` and Swift and Kotlin throw as `Feature`. The device's blending is the last check of a pass, so a pass that fails another check, such as a blend into a format that never blends or from an output without alpha, fails the same way on every device. In 0.12.6 Metal, Vulkan, D3D12 and the browser's WebGPU lost the frame, while a GL adapter with float color buffers already blended it.
- A shader whose fragment entry point writes no color, such as a depth-only pass, draws with no color channel written, as WebGPU requires, so the target keeps its color. The browser refused its pipeline in 0.12.6, and native drew it.
- A pass that binds a texture it draws into, such as a shader that samples its own render target or reads the pass's depth target, returns the new `PassError::TextureConflict` in every language, and so does a compute shader that reads and writes one texture in one dispatch. The message names the binding and says to use the texture in a later pass, which still works. In 0.12.6 the frame was lost and `render` returned success.
- A depth target that `unregister_texture` removed, or that another `Renderer` created, makes `render` return `TextureNotFoundError`, as a color target does. In 0.12.6 an unregistered depth target drew without depth and said nothing. Texture ids were counted per `Renderer` then, so another Renderer's depth texture drew with whichever texture this one held under the same id, or without depth.
- A PBR map set to a texture that `unregister_texture` removed, or that another `Renderer` created, makes `render` return `TextureNotFoundError`, as every other texture uniform does. In 0.12.6 the slot drew its 1x1 default without a word.
- A `Renderer` refuses a target another `Renderer` created with the new `RendererError::ForeignTarget`, before it takes a frame. In 0.12.6 Rust, Python, Swift and Kotlin panicked inside wgpu, which stopped the app, and the web lost the frame with only a `console.error`. A render of compute passes alone draws into no target and still runs. A pass target or texture uniform another `Renderer` created returns `TextureNotFoundError` at the same point, while a `Material` map set from a source belongs to no `Renderer`. These refusals come before `render` uploads a map or opens a device, so a `Scene` they refuse gets no default camera or light. A `Renderer` that has no context yet returns `ForeignTarget` for such a target too, where it returned `NoContext`, and `NoContext` for a target with no owner, before it opens a device.
- Calls that race to create a Renderer's first target or texture, such as a `Promise.all` of two `create*` calls in JavaScript, share one device. In 0.12.6 each opened a device of its own and the Renderer kept the last one, so a target made by another call couldn't be drawn.
- A compute dispatch with more workgroups in a dimension than the device takes, 65535 on most GPUs, returns the new `PassError::DispatchLimit` before anything runs. In 0.12.6 the whole render was lost and `render` returned success.
- `Pass.set_target` and `Pass.set_depth_target` refuse a texture with a mip chain or with layers with `PassError::InvalidColorTarget`, in every language. A pass draws into one level of one layer, so in 0.12.6 such a target lost every frame while `render` returned success. `create_texture` builds a mip chain unless `mipmaps` is false.
- A `ScreenRegion` whose max lies before its min is an error in every language, with the new `ScreenRegionError::Reversed`, as texture regions are. JavaScript's `{ minX, minY, maxX, maxY }` viewport object, a Rust region built field by field, and Swift's and Kotlin's `TextureRegion.from(ScreenRegion)` swapped the bounds back without a word, and `width()` and `height()` measured the distance either way.
- `Pass.require` tells passes apart by identity in every language, so two passes that share a name are two dependencies, and a pass can require another pass of its own name. It compared names, so it refused the second pass with `PassError::DuplicateDependency` or `PassError::SelfDependency`, and its cycle check and dependency order could mistake one pass for another.
- A render runs each pass once, after the passes it requires, in every language. With `b.require(&a)`, the list `[a, b]` ran `a` twice in JavaScript, Swift and Kotlin, and a `Scene` that holds both passes ran `a` twice in every language, so a compute step ran twice and a pass that clears its target cleared it again. A list of passes in Rust and Python ran each listed pass without the passes it requires, so `render([b])` skipped `a`. It runs `a` first now, as `render(b)` does, and `render([b, a])` runs `a`, then `b`.
- Lights are clustered, and a `Material::pbr` shader takes as many as the device allows, in every language. At each render the renderer sorts every light with a `range` into a grid of cells over the pass's camera view, with a compute pass, and each fragment shades only the lights of its own cell plus the lights without a range. A still scene sorts once, and a moved light or camera sorts again. A new color or intensity sorts nothing and uploads only the lights from the first one that changed to the last. Every OpenGL backend, WebGL2 included, takes the lights through a uniform block the size the device allows, from 253 to 1,021 lights, and loops over all of them, and so does a device without compute shaders or storage buffers in fragment shaders. A custom shader gets the same lights by declaring the `lights` and `light_grid` roots that the `Material::custom` page lists.

### Shaders

- `Renderer.render` checks each shader against the device before it takes a frame, in every language, the web included, where the GPU's error came too late to throw from the call. A group past `max_bind_groups`, a binding past `max_bindings_per_bind_group`, more bindings of a kind in one stage than the device takes, a uniform or storage buffer past its binding size limit, and a workgroup past the device's sizes, invocations or workgroup memory (an override's default included) return the new `RendererError::LimitError { item, limit, value, max }`. A compute shader on a device without compute, storage a stage of the device can't bind, a storage format or access it lacks, a shader that measures its light roots with `arrayLength` on a device that takes lights through a uniform block, and anything else the device's own shader validator refuses return the new `RendererError::FeatureError { item, feature }`. A render shader without its `@vertex` or `@fragment` entry point returns the new `RendererError::EntryError { stage }`, where the pipeline looked for `vs_main` and `fs_main`, as with a registry helper such as `sdf2d/circle` rendered on its own. Each one raised a GPU error, cached a broken pipeline and drew nothing on every frame. JavaScript throws an `Error` named after the class Python raises, such as `LimitError`, with the fields as properties, Python raises `LimitError`, `FeatureError` and `EntryError`, each a `FragmentColorError` with the fields as attributes, Swift throws `FragmentColorError.Limit`, `.Feature` and `.Entry`, and Kotlin the `FragmentColorException` subclasses of those names. A shader source is checked once per renderer, so a refused one returns the same error each frame without being checked again, and the checks read the device's features and limits once per renderer.
- A texture uniform is checked against its slot before the frame, by the rules wgpu binds with, so `Shader.set(name, texture)` and the `Material` map setters given a texture fail the same way in every language: a depth texture, a 3D texture or an unfilterable float in a sampled 2D slot, a texture without `STORAGE_BINDING` in a storage slot, a storage texture of another format or with a mip chain, and a multisampled texture in a single-sampled slot. These return the new `RendererError::BindingError { uniform, expected, found }`, whose `uniform` names the texture uniform: Python `BindingError`, Swift `FragmentColorError.Binding` and Kotlin `FragmentColorException.Binding`. A JavaScript `Error` named `BindingError` carries the same fields as properties. A slot never set returns the same error, and a texture `unregister_texture` removed returns `RendererError::TextureNotFoundError`. An unset PBR map slot of a render shader binds its 1x1 default only where its slot takes a 2D float texture, and a compute shader, which binds no default, needs its texture set. A cube, cube array or 2D array slot takes no FragmentColor texture yet, and says so. On the web these drew a broken frame and logged a GPU error, and on native the error didn't name the slot. A compute shader skipped an unset texture without a word.
- Each binding is visible to the stages whose entry points use it. A fragment entry point writes a storage buffer or storage texture, and reads a storage texture, where the binding was visible to compute only. Bindings used by one stage count against that stage's limits only.
- Every storage texture format binds as the format the shader declares. `r32float`, `r32uint`, `r32sint`, `rg32*`, `rgb10a2uint`, `r64uint` and the 16-bit norm formats bound as `Rgba8Unorm`, which every pipeline that used them failed, and `read_write` `r32float`, the format WebGPU guarantees for it, never worked. A `texture_1d` binds as a 1D view, and a multisampled depth texture as one.
- Immediate data works in compute shaders: one root that fits takes native immediates, and more roots take a uniform group, as in render shaders. A compute shader that read a root failed to build its pipeline and bound the root over its group 0, binding 0.
- The group that holds immediate roots as uniforms, on the web and on devices without immediates, takes the lowest index the shader leaves free, where it took the one after the highest, so a shader that uses groups 0 and 3 still fits a 4-group device.
- A compute shader that leaves a lower group empty gets an empty group there, as a render shader does, where its pipeline layout put the next group in its place and failed.
- `@size` and `@align` on uniform, storage and immediate structs keep their layout on the browser's WebGPU. The WGSL wgpu writes for the browser drops them, so a struct that used them read shifted data or failed validation there. FragmentColor hands the browser WGSL with a `@size` on each member of such a struct, which pins every offset and the struct's size. Each struct keeps the name naga's writer gives it, so struct names that end in a digit or an underscore, or that aren't ASCII, work too. The GL backends, WebGL2 and native GL, write such a struct into a std140 block member by member, which loses the layout, so `Renderer.render` refuses it there with `RendererError::FeatureError`, where it read shifted data with no error.
- On the browser's WebGPU, an entry point whose name naga's WGSL writer changes builds its pipeline, as `fn blur2` (written `blur2_`), `fn blur_` (written `blur`) and `fn cs_main` beside a struct `cs_main_` do. The pipeline asked the browser for the name the shader gives, which the WGSL wgpu hands the browser doesn't hold, so it failed with a GPU error on every frame.
- A compute shader whose `@workgroup_size` names an `override` runs as many threads per workgroup as the override's default gives on the browser's WebGPU, as it does natively. naga's WGSL writer, whose text the browser compiles, printed a size of 1 for such a dimension, so `@workgroup_size(side, side)` with `override side: u32 = 8;` ran one thread per workgroup with no error. An override whose default reads another override, such as `override height: u32 = width / 2;`, made that writer panic, which aborted the web build at the first render of the shader. FragmentColor resolves every override to its default with naga's `process_overrides` before a render or compute pipeline reaches wgpu, on every target, and hands wgpu an empty constants list.
- `Shader.new` refuses what no device FragmentColor opens can run, in all five languages: features outside the set it requests (such as ray queries or `f64`), two globals on one `@group` and `@binding`, a `lights` root included, writable storage in a `@vertex` entry point, an immediate root that breaks the uniform layout rules, which the web and devices without immediates bind it by, and a filtering `sampler` that samples a depth texture, which the web refuses. Each one built a shader that failed at every render, or on the web.
- Shaders use subgroups and `@builtin(primitive_index)` where the device has them, in all five languages. The device opens with `SUBGROUP`, `SUBGROUP_VERTEX`, `SUBGROUP_BARRIER` and `PRIMITIVE_INDEX` wherever the adapter offers them, and `Shader.new` takes such a shader on every platform. On a device without the feature, `Renderer.render` refuses it with `FeatureError`, whose `feature` names the wgpu flags the shader needs and the device lacks, such as `SUBGROUP_VERTEX` for a subgroup operation in a vertex shader on Metal. That naming holds for every shader the device's validator refuses for a feature FragmentColor requests. In 0.12.6 no device opened with them, so such a shader failed at every render. Subgroup code goes without `enable subgroups;`, which naga doesn't take yet.
- Compute shaders run texture atomics where the device has them, in all five languages. The device opens with `TEXTURE_ATOMIC` wherever the adapter offers it, and `Shader.new` takes `textureAtomicAdd`, `textureAtomicMin`, `textureAtomicMax`, `textureAtomicAnd`, `textureAtomicOr` and `textureAtomicXor` on an `r32uint` or `r32sint` storage texture with `atomic` access on every platform. They run on Vulkan, DX12, and Metal from macOS 14 and iOS 17. The browser's WebGPU and GL have none, so `Renderer.render` refuses such a shader there with `FeatureError`, whose `feature` reads `TEXTURE_ATOMIC for a R32Uint storage texture`. An `R32Uint` or `R32Sint` storage texture takes the usage Metal needs for atomics wherever the device binds it atomically, with no flag to set. In 0.12.6 no device opened with the feature, and no `TextureFormat` could fill such a slot. An `r64uint` storage texture, which needs `TEXTURE_INT64_ATOMIC`, fails at `Shader.new` with an error that names the feature, where it failed at every render.
- On Apple GPUs, a compute pass that counts into a storage texture with texture atomics finishes before anything after it reads the texture: `Renderer.render` submits the pass and waits for the GPU. Metal could run a later readback, or a pass of the next render, while the atomics still ran, so under load `read_texture` and `get_image` now and then read zeros or a partial count.
- A shader reads a `Texture` through a `texture_external` slot where the device has external textures, in all five languages. The device opens with `EXTERNAL_TEXTURE` wherever the adapter offers it, and `Shader.new` takes `texture_external` with `textureSampleBaseClampToEdge`, `textureLoad` and `textureDimensions` on every platform. `Shader.set(name, texture)` fills the slot, as for any texture uniform, with a single-sampled 2D texture in `Rgba8Unorm`, `Bgra8Unorm` or `Rgba16Float`, and the shader reads its base mip level, a texture with a mip chain included. Any other texture, an sRGB one included, returns `BindingError`, whose `expected` names the three formats. Such a shader renders on Metal and DX12. Vulkan, GL, WebGL2 and the browser's WebGPU lack the feature, so `Renderer.render` refuses it there with `FeatureError`, whose `feature` reads `EXTERNAL_TEXTURE`: a JavaScript `Error` named `FeatureError`, Python `FeatureError`, Swift `FragmentColorError.Feature` and Kotlin `FragmentColorException.Feature`. One external slot counts as four sampled textures, a sampler and a uniform buffer against the limits of each stage that reads it, as wgpu counts it. In 0.12.6 no device opened with the feature, so such a shader failed at every render.
- Uniforms, storage buffers and vertex inputs hold `f16` values where the device has `SHADER_F16`, in all five languages. The device opens with it wherever the adapter offers it: every Metal device, DX12 with Shader Model 6.2, Vulkan devices with `f16` arithmetic and 16-bit storage, and the browser's WebGPU where the browser offers `shader-f16`. `Shader.new` takes `enable f16;` on every platform, in a helper part too. An `f16` uniform, struct field, array element or storage value takes plain numbers, rounds each to the nearest `f16` and packs at the offsets WGSL gives it, and `Shader.get` reads it back as `f32` numbers, so `0.1` reads back as `0.0999755859375`. NaN, infinities and numbers past ±65504 throw an error that names the key, the type and the value, such as `gain: expected f16, got 70000`. A vertex input declared as `vec2<f16>` reads the mesh's 32-bit floats, which the GPU converts. `Shader.add_mesh` refuses a value such an input reads, the position included, when it doesn't stay finite after rounding to `f16`, and its error names `vec2<f16>`. A vertex or instance added later meets the same rule while the shader holds the mesh, and `Renderer.render` returns `MeshError::InvalidVertex` or `MeshError::InvalidInstance` for one that doesn't, so the GPU never gets an infinity. A `Camera` matrix or position, or a `Scene.ambient` color, that a shader's field can't hold, such as one past ±65504 for an `f16` field, leaves the field as it was, and `Renderer.render` returns the field's error in every language, `ShaderError::TypeMismatch` inside `RendererError::ShaderError` in Rust, until a value of the key lands, from the Camera, the Scene or `Shader.set`. A shader that doesn't declare the key, such as one whose `camera` is a plain `mat4x4<f32>`, takes nothing, with no error. A root of 2 or 6 bytes, such as `var<uniform> gain: f16`, uploads, binds and reads back padded to whole 4-byte words, and `Renderer.read_storage` returns exactly its bytes. The WGSL the browser gets keeps `enable f16;` for a shader whose only `f16` is a literal such as `1.5h`. On WebGL2, OpenGL and every other device without the feature, `Renderer.render` refuses an `f16` shader with `FeatureError`, whose `feature` reads `SHADER_F16`, before it takes a frame. 0.12.6 opened no device with `SHADER_F16`, and every render of such a shader failed.
- `Shader.new` of several parts moves the `enable`, `requires` and `diagnostic` directives a later part opens with to the top of the joined source, the only place WGSL takes them, so a helper part can carry the `enable` it needs. naga's report on the joined source points at the line and column of the parts as written, joined in order, a moved directive included. Such a part failed to parse.
- A shader naga refuses reports naga's message with the source lines and places it points at, such as `wgsl:2:21`, or `fragment.glsl:4:3` for the GLSL stage that failed, in every language, and a stage the WGSL writer refuses names its source too, where the message left out where the error was. Rust's `ShaderError` also holds each place as a line, a column and a length, the column and the length counted in characters, as the message counts them.
- `Shader.new` refuses two vertex inputs with one name, such as `position` members of two struct arguments, with an error that names the input and both locations. Both read the one mesh attribute of that name, so the shader drew wrong with no error.
- `Shader.new` of a uniform holding an array of structs builds one key per field, not one per element. A large array built a key for each element, and an 800 MB uniform ran the process out of memory. `list_keys` no longer lists the elements, and `set` and `get` still take them by index, as in `u.items[2].v`.
- `Shader.set` with raw bytes on a storage or immediate root takes exactly the root's size and throws for any other length, in every language. More bytes were cut off and fewer were padded with zeros, with no error.
- `Renderer.load`, and `render` on native, upload every `Material` map that works, whatever happens to the others, in every language. In 0.12.6 the first failed render returned the error and dropped the maps queued after the one that failed, and later renders drew their 1x1 defaults with no error. Each `load` and native `render` now returns the error until the source is fixed or replaced. A map the shader doesn't declare logs a warning at the setter and leaves the Material as it was, where 0.12.6 uploaded it and dropped it without a word. The latest setter call for a map wins, even one made on another thread while `load` uploads an older source. That older upload stands in until the next load uploads the latest, so a stream of sets can't leave a Renderer without a copy.
- A `Shader.set` made on another thread while the renderer applies the queued values stays queued for the next draw. The renderer could drop it and keep drawing the older value.
- On WebGL2 and native GL, an immediate root binds as a uniform padded to a multiple of 16 bytes, where a root such as a `vec3<f32>` failed its pipeline on every frame.
- A uniform upload past 64 KiB reuses its buffer on each render, where every frame created a new buffer that was never freed.
- Rust code can name `UniformData`, and the `ArrayElement`, `StructShape`, `StructField`, `StorageEntry`, `StorageAccess` and `PushEntry` shapes it holds, from the crate root, so a helper can take `impl Into<UniformData>` and forward one value to `Shader::set` on several shaders. They were public types in a private module, which `Shader::set` and `Shader::get` used and no caller could name. They stay plumbing, with no page of their own, as `ShaderInput` is.

### Textures

- `TextureFormat` gains `R32Uint`, `R32Sint` and `R32Float` in Rust, JavaScript, Python, Swift and Kotlin. Each holds one 32-bit value per texel. A storage texture in one of them binds to a `texture_storage_*` slot of its format, such as a `read_write` `r32float` slot, which WebGPU guarantees and which no binding could create a texture for. `R32Uint` and `R32Sint` also bind to an `atomic` slot. Raw `R32Float` bytes upload one level, with no CPU mip chain, and a decoded image into any of the three returns `TextureError::InvalidInput`.
- `Texture.resize(size)` gives a texture a pass draws into a new size, in Rust, JavaScript, Python, Swift and Kotlin. Every clone of the handle follows, and so do the shader uniforms and pass targets that hold it, so a depth texture can follow a window without being created again. A new size starts with blank pixels. A texture without `RENDER_ATTACHMENT` usage returns `TextureError::FixedSize`, and a width or height of zero returns `TextureError::InvalidInput`. Both keep the old size.
- A `Texture` from `TextureTarget.texture()`, and every clone of a `TextureTarget`, follow `TextureTarget.resize`. They kept the old size, and `write` and `get_image` reached the old texture.
- `create_texture` decodes an HDR file into `Rgba16Float`, and a decoded image fills an explicit `Rgba16Float` or `Rgba32Float` format. Each uploaded RGBA8 bytes into a row two or four times as wide and raised a GPU validation error, leaving the texture blank. A value past the half float range saturates at 65504 instead of becoming infinity, and an explicit `Rgba32Float` keeps the full range, at every mip level.
- `Rgba16Float` and `Rgba32Float` get the full mip chain other formats get, from a decoded image, raw bytes, `Mipmap.build` and a whole `Texture.write`, so a KTX2 half float texture with baked levels takes a whole write. A box filter averages each level from the f32 values of the level above, so values below 0 and above 1 survive at every level. In `Rgba16Float` those values are unsaturated, and a level saturates only when it is stored. Raw bytes upload as given at level 0, an infinity or a NaN payload included.
- `Mipmap.build` reads a file's format from its bytes, as `create_texture` does, so a file name without an extension works.
- A readback (`get_image`, `read_texture` or `read_storage`) on Rust, Python, Swift and Kotlin polls the device until its buffer maps, and returns `TextureError::Readback`, or an error naming the storage readback, after 10 seconds without one. It polled once, for up to 5 seconds, and then waited for the map callback with nothing left to poll the device, so a map that landed late blocked the call forever.
- A decoded image in `Bgra8Unorm` stores blue first in `create_texture` and `Mipmap.build`, so its red and blue no longer swap. A JavaScript `ImageData` or canvas does the same in `createTexture`, the Material texture setters, `Texture.write`, `writeRegion`, `Mipmap.build` and the `createStorageTexture` seed. A NumPy array is raw bytes in the named format and keeps its order.
- `Texture.write` rebuilds the mip chain that `create_texture` builds by default, so a texture sampled far away shows the new image instead of the first one.
- `create_texture` reads an image's size from its header and checks it against the device before the pixels decode, so an image too large to upload takes no memory.
- Creating, writing and reading back a texture stays clear of GPU validation errors. The checks run before any wgpu call and return `TextureError::InvalidInput`, the error `resize` returns: a usage bit outside the five `TextureUsage` flags, a usage the format can't take on the device, such as `STORAGE_BINDING` on `Depth32Float`, a depth texture with layers, pixels for a depth texture, and a write or readback of a block-compressed KTX2 texture. A readback that needs a buffer past the device's largest, or a depth readback on GLES or WebGL2, returns `TextureError::Readback`.
- A KTX2 file that lists more mip levels than a chain down to 1x1 holds returns `TextureError::InvalidInput`, which names the size and both counts. The extra levels were dropped without a word.
- A block-compressed KTX2 chain down to 1x1, the chain encoders write, uploads its levels smaller than one block. Each one raised a GPU error and stayed blank, since the copy asked for part of a block.

### Scene

- `Scene.load` refuses a malformed glTF file with `SceneLoadError::Invalid`, which names the accessor or node, in every language. A `byteStride` shorter than one element, and an index, `TEXCOORD` or `COLOR` type the glTF reader doesn't take, panicked inside the reader in every build: Rust panicked, the web build aborted, and Python, Swift and Kotlin raised a panic exception instead of the scene error. A node that is its own ancestor overflowed the stack and aborted the process. A count of 0, and a `POSITION`, `NORMAL` or `TANGENT` type the loader doesn't take, panicked only in debug builds. Release builds read garbage or nothing there, and an empty index list crashed the next render.
- `Scene.load` refuses, with the same error, two things glTF allows but the loader can't take: a mesh attribute or index accessor with more elements than 32-bit indices reach, and a sparse `POSITION` or index accessor without a buffer view that spans more bytes than all of the file's buffers hold. A file of a few hundred bytes could declare billions of zeros that way, and the loader panicked, aborted or ran out of memory filling them. On the web the glTF parser refuses a count past 32 bits itself, as `SceneLoadError::Gltf`. Accessors the loader doesn't read, such as animation tracks, aren't checked, though the parser still refuses any accessor with neither a buffer view nor sparse values, which glTF reads as all zeros.
- `Scene.load` draws glTF triangle strips and fans, expanded into triangle lists. It drew them as lists, which scrambled the geometry.
- `Scene.load` keeps a glTF file's 16-bit PNG textures and its gray PNGs with alpha, converted to 8 bits per channel. It skipped them with a log warning, and the slot kept its 1x1 default.
- `Camera.perspective`, `Camera.orthographic`, `Camera.set_aspect` and `Camera.look_at` refuse parameters that leave no usable view. `perspective` refuses a value that isn't finite, a field of view at or below 0 or at or past π, an aspect of 0, a near or far plane at or below 0, and equal near and far planes. `orthographic` refuses a plane that isn't finite and a frustum with no width, height or depth. `set_aspect` refuses 0, NaN and infinity. `look_at` refuses a vector that isn't finite, a target on the camera's position, a zero up, and an up on the line of view (a sine below 1e-12). Any of them also refuses parameters whose matrix overflows `f32`. Rust returns the new `CameraError`, JavaScript throws an `Error` named `CameraError`, Python raises `CameraError` (a `FragmentColorError` and a `ValueError`), Swift throws `FragmentColorError` and Kotlin throws `FragmentColorException`, and the camera keeps its old state. Most of these filled the matrix with infinities or NaN, an exactly parallel up among them, and every model drawn through the camera vanished without an error. The rest drew a flipped or collapsed image, or one with no usable depth range, such as a near plane of 0. `Scene.load` reports such a glTF camera as `SceneLoadError::Camera`, which names the camera, and one whose `zfar` isn't past its `znear` as `SceneLoadError::Invalid`.
- `Camera.look_at` builds its view in double precision from a normalized up. An up nearly along the view gets the roll its numbers describe, where `f32` rounding picked it, and a tiny up no longer leaves axes that aren't unit length.
- A glTF perspective camera without `zfar` gets the infinite projection glTF asks for. It got a far plane of 1e6, which clipped anything farther, filled the matrix with infinities for a `znear` of 1e6, and gave a reverse-Z projection past it.
- A spot light with equal inner and outer cone angles draws the hard edge its docs promise on every GPU. The PBR shader handed both edges to `smoothstep`, which WGSL leaves undefined when they meet.
- `Material::pbr` lights a pixel whose light lies along its view ray, such as a light at the camera, on every GPU. Rounding could carry the Fresnel term's dot product past 1, and `pow` of the negative base that left is undefined in WGSL. GPUs that return NaN for it, lavapipe among them, drew those pixels black.
- Each of the five PBR texture slots samples its own UV set through its own `KHR_texture_transform`, in Rust, JavaScript, Python, Swift and Kotlin. `Material.texture_uv(slot, set)` picks `UV0` or `UV1` for a slot, and `Material.texture_transform(slot, offset, scale, rotation)` sets its transform. The new `TextureSlot` enum names the slot: `BaseColor`, `MetallicRoughness`, `Normal`, `Occlusion` or `Emissive`. A set other than 0 or 1 returns the new `MaterialError::UvSet` in Rust; JavaScript throws an `Error` named `MaterialError`, Python raises the new `MaterialError` (a `FragmentColorError` and a `ValueError`), Swift throws `FragmentColorError` and Kotlin throws `FragmentColorException`. `uv_transform` still sets one transform on all five slots. Every slot sampled `UV0` through that one transform.
- `Scene.load` reads the `texCoord` and the `KHR_texture_transform` of every texture slot, the extension's own `texCoord` included, so an occlusion map on `TEXCOORD_1` samples `UV1`. The loader read the transform of the base color map alone, applied it to every map, and logged a warning for the metallic-roughness and emissive transforms. A primitive without `TEXCOORD_1` takes its `TEXCOORD_0` values as `UV1`, where it got `[0, 0]`. A `null` `KHR_texture_transform`, which glTF doesn't allow, counts as none on every slot.
- The five `Material` texture setters take the options `create_texture` takes, spelled as each language's `create_texture` spells them, so raw pixels with their size upload from every language. In Python, `base_color_texture`, `metallic_roughness_texture`, `normal_texture`, `occlusion_texture` and `emissive_texture` take `size`, `format`, `mipmaps`, `sampler` and `usage`, and name the source `input`, as `create_texture` does. A `size` that differs from a NumPy array's own raises `InvalidInputError`. Swift and Kotlin take bytes with a `[w, h]` or a `Size`, bytes or a path with a `TextureFormat`, bytes, a path or a `Mipmap` with `TextureOptions`, and an optional `usage` beside each bytes form but the options one. Python took the source alone and Swift and Kotlin a format at most, so raw pixels went through `create_texture` first there.
- Swift and Kotlin `createTexture` and the five setters take bytes in every form the language has: `Data`, `[UInt8]` and `[Int]` in Swift, and `ByteArray` and `List<Int>` in Kotlin, where an `Int` outside 0 to 255 throws. They also take a path with a `TextureFormat`, as Rust, JavaScript and Python do, and a `Mipmap` with `TextureOptions` for its sampler and usage. `[UInt8]` with a `Size`, `[Int]` and `List<Int>` beside anything but a `[w, h]`, a path with a format and a chain with options didn't compile.
- JavaScript and Python refuse options beside a `Texture` in `createTexture` and the five setters with an `InvalidInputError` that names the call. A `Texture` keeps the options it was created with, and they dropped every option without a word. Rust, Swift and Kotlin refuse them too: `create_texture` returns `TextureError::InvalidInput` naming the call, and the setters return it inside `MaterialError::Texture` and keep the slot as it was.
- A format given with a `Mipmap` to `create_texture` or a Material setter is no longer dropped. The chain uploads in that format when it reads the same bytes, as the sRGB form of the format it was built in does, and any other format is a `TextureError::InvalidInput`. A Material slot's sRGB hint applies to a chain only where it reads, so a float chain keeps its format.
- A format given with a KTX2 container, from bytes, a path or a URL, is no longer dropped either, in every language. The container uploads in its own format or that format's sRGB twin, and any other format is a `TextureError::InvalidInput` that names the call, `create_texture` or the `load` that uploads a Material map. A Material slot's sRGB hint applies to a container only where its bytes read in it, so a float container keeps its format.

### JavaScript

- Another FragmentColor class where a size or region goes, such as `createTextureTarget(new Mesh())` or `writeRegion(bytes, new Mesh())`, throws a `TypeError`, as Python raises, where it read as an object without fields and threw `InvalidInputError`. So does a `DataView`, which read as an empty list. A plain object without the fields still throws `InvalidInputError`.
- A texture id of `2 ** 64` throws `InvalidInputError`, as Python raises, where it read as the largest id.
- `setViewport` takes an origin and a size as two pairs, `[[x, y], [w, h]]`, as Rust's `((x, y), (w, h))` and Swift's `[(x, y), (w, h)]` do.
- Error messages describe a wrong value in JavaScript's words, such as `got string` or `got Mesh`, and `Mipmap.level` and `Mesh.setIndices` name the call and the item, as Python's do.
- The TypeScript types of the `Size` and `SamplerOptions` setters say `number` and `boolean` again, and every optional argument that takes `null` says so.
- `createStorageTexture`, `Mipmap.build`, `Material.alphaMode` and `Mipmap.level` throw an `Error` for a format, mode or index that isn't a whole number of the right kind. `undefined`, `NaN` and strings read as `R8Unorm` or `Opaque`, and fractions truncated, so `level(1.5)` returned level 1.
- `createTexture` and the Material texture setters read an options object by its keys. An object with `width` and `height` beside `format` or `usage` read as a bare size and dropped the rest. It now throws and asks for the size under `size`. A bare size that fails to read, such as `[1.5, 2]` or `{ width: 1.5, height: 2 }`, throws too, where it was dropped and the texture uploaded with the default options.
- A numeric `compare` in sampler options must be a whole number from 1 to 8, so `1.5` throws instead of reading as `Never`.
- `Vertex`, `Instance`, `Quad`, `TextureId`, `Size` and `ScreenRegion` carry the `__fc_kind` brand the other classes have. Minifiers rename classes, and the checks that passed these objects into the library fell back to the class name, so a production build failed where a development build worked: `mesh.addVertices` rejected its `Vertex` objects. The checks read only the brand now, and a build fails when a type that crosses into the library has none. A site that keeps class names in its build to work around this can drop that setting once it loads 0.12.7.
- A GPU error from a frame throws as an `Error` named `DeviceError`. WebGPU reports it after `render` has returned, so the frame that caused it can't throw it: the next `render` does, before any work. `load`, `readTexture`, `readStorage`, and `getImage` on a `Texture` or `TextureTarget` wait for earlier frames to report first, so they throw the error even when called right after the frame. A call that waits throws only the error of a frame rendered before it began, and the error of a frame rendered while it waits, even one rendered in the same task right after the call, stays for the next call. The thrown `Error` carries the error's `kind`, an `ErrorKind`, its `label` and the device's own `detail` as properties, and its `message` holds the full text. Only the first error to land throws, once, and every error still logs a `console.error` as it lands, thrown or not. A pipeline that failed stays cached until its error lands and then leaves the cache. In a loop that renders each frame, the next `render` throws the error before any work, and the one after it builds the pipeline again and reports the same error. These errors only went to `console.error`, and `render` kept returning `undefined`.
- Setting `size.width`, `size.height` or `size.depth` checks the number as `new Size` does and throws an `Error` for a negative, NaN or out-of-range one, keeping the old value. The setters wrapped it modulo 2^32, so `size.width = 2 ** 32 + 64` made a 64-pixel-wide target.
- `Pass.setClearColor` declares its argument as `number[] | Float32Array` in the TypeScript types, where it was `any`.
- `Pass.setClearColor([1.2, 0.5, 0.25])` clears to the color every other language gets. One channel above 1 switched all of them to a 0 to 255 scale, so this color cleared near black. A channel that isn't a number, such as `undefined` or `'1'`, throws a `TypeError` where it became 0.
- Every `Error` FragmentColor throws has the `name` of the class Python raises for the same error: `FragmentColorError`, `InvalidInputError`, `UnsupportedMipmapFormatError`, `MalformedImageError`, `OccludedSurfaceError`, `DeviceError`, `LimitError`, `FeatureError`, `BindingError`, `EntryError`, `SceneLoadError`, `LightError`, `CameraError` or `MaterialError`, so a caller can tell them apart without reading the message. An argument of the wrong type throws a `TypeError`, as Python raises one. Every error was a plain `Error`.
- An argument of the wrong type throws a `TypeError` in the release build npm ships, as in a debug build, wherever Python raises one: a class argument, such as `pass.addShader('nope')` or `new Model(mesh, 42)`, a number, string or boolean parameter, such as `setComputeDispatch('8', 1, 1)`, `new Pass(42)`, `Material.pbr().metallic(null)` or `model.setVisible('yes')`, a shader source or uniform value, a texture source, id or region, a size or region that isn't a list of numbers, and a vertex given in a count of parts no form takes. The release build coerced numbers, strings and booleans, so that dispatch ran 8 workgroups, `metallic(null)` stored 0 and the pass was named `'42'`, and a debug build threw an `Error` named `Error`. A number of the right type that the call can't take, such as a negative count or a byte past 255, still throws `InvalidInputError`, and each error names the call. `new Pass`, `Pass.compute`, `Pass.fromShader`, `Model.setVisible`, `Light.setIntensity`, `Material.metallic` and its sibling scalar setters, `Material.doubleSided`, `Scene.findPass`, `Shader.setRegistry`, `new SamplerOptions` and the `SamplerOptions` field setters throw now, where they returned without a check.

### Python

- `ScreenRegion(origin, size)` takes any sequence of two ints, a list or an ndarray as well as a tuple, as JavaScript, Swift and Kotlin take lists, and `Pass.set_viewport` takes an origin and a size as two pairs. A pair of another length raises `InvalidInputError`, where it raised a builtin `ValueError`.
- Draws fire with rendercanvas 2.7, where `canvas.request_draw` never called the draw function and `examples/python/main.py` showed nothing. `Renderer.create_target` registers a rendercanvas context on the canvas, and `render` presents each window frame itself, from a draw function or a timer.
- A hidden or minimized window raises `OccludedSurfaceError`, a subclass of `FragmentColorError`, so a render loop can skip the frame without reading the message. Rust reports it as `SurfaceError::Occluded`.
- A GPU error that `render` returns raises `DeviceError`, a subclass of `FragmentColorError`, whose `kind` attribute holds an `ErrorKind`, `label` names the step that failed and `detail` holds the device's own words. `str(e)` gives the full text.
- `create_texture` with a NumPy array honors `format`. An array whose channels match the format's bytes per pixel uploads as it is, so a gray `(H, W)` array fills `R8Unorm`, and 1 or 3 channels gain an opaque alpha for an 8-bit RGBA or BGRA format. The array was always expanded to RGBA8 first, so `R8Unorm` uploaded the expanded bytes. A side past `u32` is refused before the bytes are collected, where it truncated to a small texture.
- `size()` is a method on `Texture`, `TextureTarget` and `WindowTarget`, as in every other language and like every other Python getter. `TextureTarget.size` and `Texture.size` were properties, and `WindowTarget.size()` the one method among them.
- Counts, indices, sizes and regions take an int and raise `InvalidInputError`, a `FragmentColorError`, for one below 0 or past `2**32 - 1`, however large, as JavaScript throws for one. That covers `Pass.set_compute_dispatch`, `Pass.set_viewport`, `Mesh.set_instance_count`, `Mesh.set_indices`, `Scene.get_pass`, `Scene.add_to`, `Mipmap.level`, the list and dict regions of `Texture.write_region`, `Size(...)` and its fields, every `[w, h]` or `{ "width": ... }` size, and `ScreenRegion(...)`. They raised `OverflowError`, or a `TypeError` about a failed enum for a list. A NumPy integer counts as an int, a float, a `bool` or a string raises `TypeError`, and a list of the wrong length raises `InvalidInputError`.
- `Pass.set_clear_color` raises `InvalidInputError`, a `FragmentColorError`, for a list that isn't 3 or 4 numbers long, with a message that names the call, where it raised a `TypeError` about a failed enum.
- `Pass.set_target` and `Pass.set_depth_target` raise `InvalidInputError`, a `FragmentColorError`, for a texture they refuse, such as one without `RENDER_ATTACHMENT` usage or with a mip chain. `render` raises the same class for a pass error that names a value: a target format the shader can't fill, a blend the target can't take, and a viewport or compute dispatch past the device's limit.
- `Renderer.read_texture` and `Renderer.unregister_texture` take a texture id as an int of any size, and raise `InvalidInputError` for one below 0 or past `2**64 - 1`, where they raised a `TypeError` about a failed enum.
- Number errors name the parameter that failed, and the item for a list, as JavaScript's do: `Mesh.set_indices: item 3 must be a whole number from 0 to 4294967295, got -1`.
- Every color and vector argument reads the same way. The colors are those of `Pass.set_clear_color`, `Light.set_color`, `Light.point`, `Light.directional`, `Light.spot`, `Scene.ambient`, `Material.base_color` and `Material.emissive`. The vectors are the positions and directions of `Light.point`, `Light.directional`, `Light.spot`, `Light.set_position` and `Light.set_direction`, the vectors of `Model.translate` and `Model.scale`, the `Model.rotate` axis, the three vectors of `Camera.look_at`, the corners of `Quad`, the position of `Vertex`, `Vertex.pbr` and the `Mesh` vertex methods, and the uv and color of a `(position, uv, color)` vertex tuple. Each takes any sequence of numbers, NumPy arrays included, and a position also takes one number. A bytes form (`bytes`, `bytearray`, `memoryview` or a uint8 ndarray) or a `bool` item raises `TypeError`, and an item that is NaN, an infinity or past the 32-bit float range, such as `10**400` or `1e39`, raises `InvalidInputError`, as does a list of the wrong length. Each error names the parameter. A bytes form read as numbers, a huge int raised `OverflowError`, a vector or `Quad` corner of the wrong length raised pyo3's builtin `ValueError`, and a vertex position of the wrong length a `TypeError` about a failed enum. A vertex tuple's uv and color read the bytes forms as numbers and passed NaN and infinity on, turning `1e39` into infinity, and one of the wrong length or with an item such as `10**400` raised a `TypeError` about item 0 of the vertex.
- `create_storage_texture`'s `usage` and `usage_bits` raise `InvalidInputError` for an int out of range, where they raised `OverflowError` or a `TypeError` about a failed enum.
- `WindowTarget.resize` on a target its constructor made, which has no surface until `Renderer.create_target` gives it one, raises `FragmentColorError` with `TextureError::NoContext`, where it returned and did nothing.
- A byte list raises `InvalidInputError` for an int outside 0 to 255, naming the call and the item, as in `Texture.write: data: item 7 must be a whole number from 0 to 255, got 300`, and `TypeError` for a float or a `bool`, as JavaScript throws. That covers `create_texture`, the `create_storage_texture` seed, `Texture.write`, `write_region`, `Mipmap.build` and the Material texture setters. They raised a bare `OverflowError`, or a `TypeError` about a failed enum, and `create_storage_texture` takes a uint8 ndarray now, as the other byte parameters do.
- `examples/python/main.py` and `multiobject.py` round the rendercanvas resize size to whole pixels, which `resize` now requires.
- `Material.uv_transform` and `Material.texture_transform` raise `InvalidInputError` for an offset or scale that isn't two numbers long, where pyo3 raised a builtin `ValueError` that `except FragmentColorError` missed. A string raises `TypeError`, and an item that is NaN, an infinity or past the 32-bit float range raises `InvalidInputError`, as in every binding.
- `Model.set_transform` raises `InvalidInputError` for a matrix that isn't 16 numbers or 4 columns of 4, naming the call and the column, where pyo3 raised a `TypeError` about a failed enum. A string or a `bool` raises `TypeError`.
- The type stub takes what the bindings take. A parameter hinted `int` is `SupportsIndex` and one hinted `float` is `SupportsFloat`, so NumPy scalars such as `np.uint32` and `np.float32` fit. A list of ints also takes an integer ndarray, and a color or vector a float or integer ndarray other than the uint8 and bool arrays its reader refuses, so pyright no longer rejects calls that run, such as `Light.point(np.zeros(3), [1, 1, 1])` or `Pass.set_compute_dispatch(np.uint32(64), 1, 1)`, and turns away a uint8 array the call would refuse. A texture source also takes an `os.PathLike`, such as a `pathlib.Path`, which `create_texture` and the Material setters read and the stub left out.
- A size's fields come in any mapping, as the stub's `Mapping` hint says, such as a `collections.UserDict` or a `types.MappingProxyType`, where only a dict worked and a `UserDict` raised `TypeError`.
- The type stub says that `CameraError`, `LightError` and `MaterialError` are also `ValueError`s, and `SceneLoadError` a `RuntimeError`, as they are at run time, so a type checker accepts an `except ValueError` that catches them.

### Swift

- A GPU error that `render` returns throws `FragmentColorError.Device(kind:label:detail:)`, with an `ErrorKind`, the step that failed and the device's own words. Every `FragmentColorError` case now has the error's full text as its `description` and `localizedDescription`, where they printed the enum case.
- `TextureTarget.resize([w, h])` and `WindowTarget.resize([w, h])` throw `FragmentColorError` for an array that isn't 2 or 3 numbers long, where they stopped the app. So does `TextureRegion.from(_:)` for an array that isn't 2, 4 or 6 numbers long, as in Kotlin, so a call to it needs `try`.
- `createTarget` checks that the layer address it receives names a `CAMetalLayer` and throws `FragmentColorError` for any other object. A plain `CALayer` passed to the raw uniffi method aborted the app. A drawable side that is negative, NaN, infinite or past `UInt32.max` throws too, where a negative or NaN side became 1 pixel and an infinite or larger one became `UInt32.max`. A fraction rounds down, and a side below 1 gets 1 pixel.
- `setViewport` and the `ScreenRegion(origin, size)` inits are `throws`. A list of the wrong length throws `FragmentColorError`, where they stopped the app with `precondition`, and so do a side of 0 and a far edge past `UInt32.max`.
- `setClearColor` takes `[Double]` as well as `[Float]`, the forms every other color setter takes.
- A list of integer literals compiles wherever a `[Float]` or `[Double]` list goes, such as `setClearColor([0, 0, 0, 1])`, `Light.point([0, 2, 0], [1, 1, 1])` and `model.translate([0, 1, 0])`, and takes the `[Float]` overload. With both overloads to pick from, the colors and vectors of `Light`, `Scene`, `Material`, `Model`, `Camera` and `Mesh` failed to compile with "ambiguous use".
- The `Camera`, `Light` and `Material` setters that return their receiver, such as `lookAt`, `setAspect` and `setDirection`, are `@discardableResult`, as `Scene` and `Pass` were. A per-frame update no longer needs `_ =` in front.
- A hidden window's frame throws `FragmentColorError.Occluded`, as Python raises `OccludedSurfaceError`, so a render loop can skip the frame without reading the message. It threw `FragmentColorError.Render` with the text.
- `Model.setTransform` with a nested list throws `FragmentColorError` unless it holds 4 columns of 4 numbers, naming the column, as JavaScript and Python do, and a `[[Double]]` matrix refuses NaN, an infinity and a number past the `Float` range.

### Kotlin

- A GPU error that `render` returns throws `FragmentColorException.Device(kind, label, detail)`, with an `ErrorKind`, the step that failed and the device's own words. Every `FragmentColorException` has the error's full text as its `toString()`, and its `message` lists the fields, such as `kind=VALIDATION, label=frame, detail=...`.
- `setClearColor` takes a `FloatArray`, a `DoubleArray` and a `List<Double>` as well as a `List<Float>`, the forms every other color setter takes.
- A hidden window's frame throws `FragmentColorException.Occluded`, as Python raises `OccludedSurfaceError`, so a render loop can skip the frame without reading the message. It threw `FragmentColorException.Render` with the text.
- `Renderer.createTarget(surface)` throws `FragmentColorException.Init`, naming the size, when the window reports a width or height below 0, as `ANativeWindow_getWidth` and `getHeight` do on failure. Its text starts with `Initialization error:`, as the iOS refusal of a bad drawable size does. The negative side wrapped to a huge size and failed later with a size error that named the wrong number.
- `Model.setTransform` with a nested list throws `FragmentColorException` unless it holds 4 columns of 4 numbers, naming the column, as JavaScript and Python do, and a `List<List<Double>>` matrix refuses NaN, an infinity and a number past the `Float` range.

### Docs and generated examples

- The website's Rust tabs show what rustdoc shows: a doctest's `#` lines, such as the `async fn run` around it and the asserts after it, stay out, where they showed as collapsed lines.
- The Swift examples write `try` and `await` only where the overload a call reaches throws or suspends, so they compile with no warning about either. `mesh.addVertices([...])`, `mesh.addInstance(instance)`, a `Texture` or `Data` passed to `baseColorTexture` and `renderer.createTarget(canvas)` got one they don't need.
- The Kotlin examples keep a list written one item per line in that layout, comments included, where the transpiler flattened a list of shader slugs into `SHADER,))`.

### Website and examples

- Three tutorials join "Hello, million triangles!": "Drawing with distance", "Infinite Fractal Zoom" and "A particle system". Each one runs its shaders live beside the text, with diagrams and annotated captures.
- The separate playground page redirects to the home page, which runs the same playground. Its demo picker shows a thumbnail of each demo, and a glTF model demo draws a model with depth and water.
- A walkable world demo joins the playground, with a blog post kept as a draft. The picker shows it once the site loads 0.12.7 from npm, the first release that runs it.

### Packaging and CI

- `wasm-bindgen` is no longer pinned to 0.2.118. The bridge that reads a FragmentColor class from a JavaScript value goes through wasm-bindgen's public `TryFromJsValue`, where it named the internal ABI that 0.2.126 changed, and the `wasm-bindgen`, `js-sys`, `web-sys`, `wasm-bindgen-futures` and `wasm-bindgen-test` family moves in step from 0.2.126. Each class gains a hidden `__fc_share` method that the bridge reads.
- The `naga` dependency declares the `wgsl-out` feature that FragmentColor writes WGSL with, where it relied on wgpu to turn the feature on.
- The `naga` dependency also declares `glsl-out`, which builds naga's `process_overrides`, the call that resolves a shader's `override` values before a pipeline reaches wgpu, on every target.
- `tools/build_ios` and `tools/build_android` pass uniffi no `--config`, and uniffi reads the crate's `uniffi.toml` from the crate root, so it no longer warns that the file looks like an old-style config. The bindings are the same.
- A Lint workflow runs actionlint over the workflows and `cargo fmt --check` on every pull request and every push to `main`, whatever it changes.
- Each healthcheck's `paths` filter lists every file the crate compiles in, the shader library and the fixtures included, so a pull request that changes only website pages, posts or tutorials runs none. The Python wheels build on a pull request only when their inputs change.
- A push to `main` that changes the version in `Cargo.toml` to one without a tag drafts the release.

### Breaking and behavior changes

- `TextureFormat` gains `R32Uint`, `R32Sint` and `R32Float`, so a Rust `match`, a Swift `switch` or a Kotlin `when` that lists every format needs new arms.
- The number of each `TextureFormat` from `Depth32Float` on is 3 higher, since the three new formats sit after `Rgba32Sint`. That shifts JavaScript's enum values, Python's `int()` of a format, Kotlin's `ordinal` and a Rust `as` cast. Swift's enum holds no number. Code that names a format, such as `TextureFormat.Depth32Float`, keeps working, and a number stored from 0.12.6 reads another format.
- A plain 2D texture reports its size with no depth, in every language and on every path that makes one: `Texture.size()` and `TextureTarget.size()` give `depth` as `None`, `undefined`, `nil` or `null`, as `WindowTarget.size()` and a `Size` built from `[w, h]` do. An array keeps its layer count and a 3D texture its depth. A texture reported a depth of 1, so its size compared unequal to `Size(w, h)` in Python, Swift and Kotlin.
- `fragmentcolor::headless_window(size)` is `HeadlessWindow::new(size)`, a constructor, so the public API has no free function.
- `Renderer.render` refuses, before it takes a frame, a shader or texture uniform the device can't take, with the errors the Shaders notes list. A shader that rendered nothing with a GPU error now returns an error.
- A list of passes in Rust and Python runs the passes each listed pass requires, as a render of that pass on its own does, and a pass that a render reaches twice, such as a pass listed twice, runs once, at its first place.
- `RendererError` gains `DeviceError`, `PassError`, `LimitError`, `FeatureError`, `BindingError`, `EntryError`, `DepthSizeMismatch` and `ForeignTarget`, and `PassError` gains `ShaderKind`, `Color`, `Viewport`, `DispatchLimit`, `TextureConflict` and `ViewportLimit`. Neither enum is `#[non_exhaustive]`, so a Rust `match` that lists every variant needs new arms. Python gains the exception classes `DeviceError`, `LimitError`, `FeatureError`, `BindingError`, `EntryError`, `OccludedSurfaceError`, `CameraError` and `MaterialError`, and the `ErrorKind` enum. A Swift `switch` over `FragmentColorError` and a Kotlin `when` over `FragmentColorException` need the new `Limit`, `Feature`, `Binding`, `Entry`, `Device` and `Occluded` cases. A hidden window's frame is `Occluded` there, where it was `Render`.
- A JavaScript error's `name` is the class Python raises for it, such as `InvalidInputError`, where it was `Error`.
- JavaScript's release build refuses a number, string or boolean argument of the wrong type with a `TypeError`, as the debug build did, and so does another FragmentColor class where a size or region goes. `model.setVisible(1)`, `pass.setComputeDispatch('8', 1, 1)`, `new Pass(42)`, `Material.pbr().metallic(null)`, `new SamplerOptions(1)` and `options.repeat_x = 1` ran in 0.12.6, where the glue turned the value into the type the call takes: `1` read as `true`, `'8'` as 8, `null` as 0 and `42` as `'42'`. Pass the boolean, number or string each call declares. `TextureId.id` and `TextureUsage.bits` are read-only, as Python's are, so an assignment throws a `TypeError` in a module. Code that compares `e.name` with `'Error'` needs the class name, and `instanceof Error` still holds.
- A texture uniform with no texture is an error in render and compute passes, except an unset PBR map slot of a render shader whose slot takes a 2D float texture, which binds its 1x1 default.
- `Shader.new` refuses features no device FragmentColor opens supports, two globals on one binding (a `lights` root included), writable storage in a vertex entry point, an immediate root a uniform can't hold, a filtering sampler that samples a depth texture, and two vertex inputs with one name.
- A `Material` map that fails to upload fails every native `render`, and every `load`, until its input is fixed or replaced, where only the first render failed and later ones drew the 1x1 default.
- A `Material` texture setter given an input that holds no data, such as Rust's `TextureData::Empty` or an empty byte list, path or URL in any language, returns `MaterialError::Texture` and changes nothing, where the next `load` or native `render` failed. `create_texture` refuses an empty byte list, path or URL with the same `TextureError::InvalidInput`, where it failed to decode it. `Shader.get` on a map's slot returns the map's id right after the setter, where it returned 0 until the first load. On the web, a slot switched from a `Texture` to a source draws its 1x1 PBR default until `load` runs, where the `Texture` kept drawing. A slot the default doesn't fit, such as an integer texture, and a map in a compute shader fail the render with a `BindingError` that asks for `load`.
- A Material map's id binds only the slot that holds the map. Swift and Kotlin, which can set a raw texture id, get the new `ShaderError::ForeignMap` for any other slot, since the map's copies go when the map does.
- A texture write with id 0, which Swift and Kotlin can make with a raw id, unsets the slot, which then holds no texture and draws its PBR default where it has one. 0.12.6 left the slot as it was.
- The GL backends refuse a uniform, storage or immediate struct whose layout `@size` or `@align` sets.
- `Shader.set` with raw bytes throws unless they fill the whole storage or immediate root.
- `UniformData` gains `Half`, `HalfVec2`, `HalfVec3`, `HalfVec4`, `HalfMat2`, `HalfMat3` and `HalfMat4`, the shapes of `f16` slots, so a Rust `match`, a Swift `switch` or a Kotlin `when` that lists every variant needs new arms. `Shader.get` never returns them, since it reads an `f16` slot as the `f32` variant of its shape.
- `Shader.set` on an `f32` uniform, vector or matrix throws for NaN, an infinity and a number past the `f32` range, such as `1e39`, in every language, with an error that names the key, the type and the value: `scale: expected f32, got NaN`. In 0.12.6 such a value reached the shader as NaN or an infinity, and `1e39` turned into an infinity with no error. A float vertex or instance attribute takes the same rule, a typed `f32` included: `Shader.add_mesh` refuses NaN, an infinity or a number past the `f32` range with `AttributeMismatch`, and `render` refuses such a value added after the attach with `MeshError::InvalidVertex` or `MeshError::InvalidInstance`. Such a value packed as NaN or an infinity.
- The `Material` number setters, `base_color`, `metallic`, `roughness`, `normal_scale`, `occlusion_strength`, `alpha_cutoff`, `emissive`, `uv_transform` and `texture_transform`, refuse NaN and an infinity in every language, and the Material keeps the value it had. In 0.12.6 such a value reached the shader. Rust's setters return `Result<Material, MaterialError>`, so a chain needs `?` after each of them, and the new `MaterialError::NotFinite` names the call and the item: `Material::uv_transform: rotation must be finite, got NaN`. JavaScript, Python, Swift and Kotlin also refuse a number past the `f32` range, such as `1e39`, before the setter runs, with the error a color item gets: an `InvalidInputError` in JavaScript and Python, `FragmentColorError` in Swift and `FragmentColorException` in Kotlin, whose message reads `Material.metallic: value must be a finite number that fits a 32-bit float, got 1e39`. Swift calls to `metallic`, `roughness`, `normalScale`, `occlusionStrength` and `alphaCutoff` need `try`. A transform is checked whole before any slot changes, so a NaN rotation leaves every offset and scale as it was. A value a `Material::custom` shader declares but can't hold, such as a number past ±65504 for an `f16` field, returns the new `MaterialError::Shader`, raised as `MaterialError` in Python and JavaScript, and a uniform the shader doesn't declare, such as a `material.uv` slot past a shorter array, is skipped with a warning, as before. `MaterialError` is no longer `Clone` or `PartialEq`, since `MaterialError::Shader` holds a `ShaderError`.
- The five `Material` texture setters, `base_color_texture`, `metallic_roughness_texture`, `normal_texture`, `occlusion_texture` and `emissive_texture`, return an error for an input they can't use, in every language, and the slot keeps what it held. Rust's setters return `Result<Material, MaterialError>`, so a chain needs `?` after each of them, and every Swift call needs `try`. Options beside a `Texture` and an input that holds no data, an empty byte list, path or URL included, return the new `MaterialError::Texture`, which holds the `TextureError::InvalidInput` that `create_texture` returns for the same input and names the call: `Material::base_color_texture: a Texture keeps the options it was created with, so it takes none`. JavaScript and Python raise it as `InvalidInputError`, as they did for the options, Swift throws `FragmentColorError` and Kotlin throws `FragmentColorException`. A slot that a `Material::custom` shader declares as something other than a texture returns `MaterialError::Shader` with the shader's `TypeMismatch`, raised as `MaterialError` in JavaScript and Python. In 0.12.6 the options were dropped and the `Texture` bound, an input with no data failed the next `load` or native `render`, a `Texture` on such a slot logged a warning, and a source there uploaded at `load` and never bound, without a word. A slot the shader doesn't declare is skipped with a warning, as a number setter skips a field.
- The `Light` constructors `directional`, `point` and `spot`, the `Light` setters `set_color`, `set_intensity`, `set_position`, `set_direction` and `set_cone_angles`, `Scene.ambient`, and the `Model` transform calls `set_transform`, `translate`, `rotate` and `scale` refuse NaN and an infinity in every language, and the light, the scene's ambient color or the transform keeps what it had. In 0.12.6 such a value reached the shader or the transform. Rust's `Light::directional`, `point`, `spot`, `set_color` and `set_intensity` return `Result<Light, LightError>`, `Scene::ambient` returns `Result<&Scene, LightError>`, and `Model::set_transform`, `translate`, `rotate` and `scale` return `Result<(), ModelError>`, so each call needs `?`. The new `LightError::NotFinite` and the new `ModelError::NotFinite` name the call and the item: `Light::set_intensity: value must be finite, got NaN`, `Model::set_transform: column 3: item 0 must be finite, got inf`. JavaScript, Python, Swift and Kotlin also refuse a number past the `f32` range, such as `1e39`, before the call runs, with the error a color item gets: an `InvalidInputError` in JavaScript and Python, `FragmentColorError` in Swift and `FragmentColorException` in Kotlin, whose message reads `Light.setIntensity: value must be a finite number that fits a 32-bit float, got 1e39`. That covers the intensity, both cone angles and the `rotate` angle, which took any number, and every number of a `set_transform` matrix, which every JavaScript and Python form and the flat Swift and Kotlin forms turned into an infinity or passed on as NaN. `Model.rotate` with an axis of length 0 returns the new `ModelError::ZeroAxis` in every language, where it logged a warning and did nothing. `Model.translate`, `rotate` and `scale` return the new `ModelError::Overflow` for finite numbers whose result leaves the `f32` range, such as two moves of `3e38` along one axis, where the transform turned into infinities. A light direction of length 0 in `Light.directional`, `Light.spot` and `set_direction` returns the new `LightError::ZeroDirection`, where the light reached the shader with a NaN direction, and a tiny direction such as `[1e-30, 0, 0]` keeps its aim on the GPU, where a shader's `normalize` turned it into NaN. An axis of any other length turns the Model, however short or long, where an axis shorter than `1e-6` was taken for one of length 0. Python and JavaScript raise `LightError::NotFinite`, `LightError::ZeroDirection` and every `ModelError` as `InvalidInputError`, the class of the binding's own check. Swift calls to `setIntensity` need `try`. `Scene.load` refuses a glTF light that these calls refuse, such as an intensity of `1e39` or a light whose node is scaled to zero and so has no direction, and a mesh node whose transform reads as an infinity, with `SceneLoadError::Invalid`, which names the node and the light. Such a file loaded in 0.12.6, and its light or model reached the shader with NaN or an infinity. The message of a light the loader refuses names its node too: `configuring glTF light 1 on node 2: ...`.
- `Scene.load` refuses a glTF material factor or `KHR_texture_transform` number that reads as an infinity in an `f32`, such as an offset of `1e39`, with `SceneLoadError::Material`, which now holds a `MaterialError`, such as `KHR_texture_transform: offset: item 1 must be finite, got inf`. In 0.12.6 such a number reached the shader as an infinity. `SceneLoadError::Material` held a `ShaderError` that no load returned.
- Rust's `Shader::set` refuses a whole `UniformData::Struct`, `Array`, `Storage`, `PushConstant` or `Sampler` built by hand with `ShaderError::TypeMismatch`, so every value goes through the checks a field gets. Set a struct one field at a time, an array one element at a time and a buffer root from its bytes. Such a value skipped the checks and wrote its fields unrounded, and a `Sampler` could change the slot's binding type.
- `Shader.list_keys` doesn't list array elements.
- A glTF image whose body is corrupt fails at the first `load` into a `Renderer`, or native `render`, with an error that names the image, where 0.12.6 failed `Scene.load`. `Scene.load` still reads each image's header, its format and its size, and refuses one it can't read, naming the image.
- `Renderer.createExternalTexture` leaves JavaScript, Swift and Kotlin, and `create_external_texture` leaves Rust's web build, with the `ExternalTextureHandle` it returned. Every call returned an error that said external texture import was not implemented yet. Video frames that sample without a copy come back as a new call once wgpu's external textures reach every backend.
- Public errors hold no naga, wgpu, image, gltf or ureq type, so an upstream release changes no FragmentColor error. `NetworkError` loses its `From<ureq::Error>`. `ShaderError::WgslError`, `WgslParseError`, `GlslParseErrors` and `ValidationError`, which replaces `GlslValidationError` since WGSL validation returns it too, carry a `Diagnostic`: naga's message with the source lines it points at, and each place naga labels as a `SourceLocation` with a line, a column and a length in characters, and naga's label. `InitializationError::AdapterError`, `DeviceError` and `SurfaceError`, `TextureError::MalformedImageError` and `SceneLoadError::Gltf` hold the upstream reason as text, and `TextureError::UnsupportedFormatForUsage` names its format and missing features as text. None of them converts from the upstream error with `From`.
- `ShaderError` gains `LayoutError(String)` for a type whose layout naga can't compute, or a struct whose explicit layout the WGSL the browser's WebGPU gets can't keep. Its text is naga's message in the first case and names the struct and the member that moves in the second. It also gains `ForeignMap { key, id }` for a Material map's id set on a slot that doesn't hold the map.
- A binding no entry point uses is visible to the compute stage only.
- `get_image` on a target returns an error where it returned an empty array. A `WindowTarget` always does, because a frame on screen can't be read back, and a `TextureTarget` does when its readback fails or times out. JavaScript throws an `Error`, Python and Swift throw `FragmentColorError`, Kotlin throws `FragmentColorException`, and Rust's `Target::get_image` returns `Result<Vec<u8>, TextureError>`.
- The raw uniffi `createTextureTarget` and `createDepthTexture` take a `Size`, so Swift's `createTextureTarget(width:height:)` and Kotlin's `createTextureTarget(32u, 64u)` are gone. The `[w, h]` and `Size` overloads stay and now carry the depth to the checks the other languages run, where they dropped it and a depth of 2 built a flat target.
- The raw uniffi `resize(width:height:)` on `WindowTarget` and `TextureTarget`, `resize(width, height)` in Kotlin, takes a `Size` as `resize(size:)`. The `[w, h]` and `Size` overloads stay.
- Swift's `TextureRegion.from([...])` throws `FragmentColorError` for an array that isn't 2, 4 or 6 numbers long, so a call to it needs `try`.
- Swift's and Kotlin's `TextureInputMobile` is `MobileTextureInput`, with the qualifier first, as every other FragmentColor name puts it. Code that names the enum, such as Kotlin's `TextureInputMobile.Bytes(bytes)`, needs the new name, and Swift's `.bytes(data)` shorthand keeps working. The deprecated `TextureRegionMobile` alias of `TextureRegion` stays.
- Overlapping models draw with depth. A model behind another stays hidden where, added last, it drew on top.
- In a pass that draws models, a shader that draws none, such as a fullscreen backdrop, ignores the depth target the pass sets, where it tested and wrote it and could hide every model.
- Texture ids are unique across renderers, so a second renderer's first texture no longer gets id 1.
- `resize` on a target can fail. Rust's `Target::resize` returns `Result<(), TextureError>`, JavaScript throws an `Error`, Python raises `FragmentColorError`, Swift calls need `try`, and Kotlin calls can throw `FragmentColorException`. A width or height of zero on a `TextureTarget` is an error that keeps its size. A `WindowTarget` accepts a width or height of zero, such as the 0x0 a minimized window reports, without an error: it keeps its last size and draws again once the window has one, where it handed the surface a size of zero. A side past the device limit is an error on either target. `App::resize` and `App::resize_target` return the same `Result`.
- `create_storage_texture` and `create_texture` check a texture's size against the device's limits and return the error `resize` returns, `TextureError::InvalidInput` inside `RendererError::TextureError` in Rust, where a size past them reached a wgpu validation error. That covers an explicit size, a decoded image, a prepared mip chain and a KTX2 file. A 2D texture takes each side up to the 2D limit, a 3D texture each side and its depth up to the 3D limit, and a side or depth of zero is refused. A compressed KTX2 file whose size isn't a whole number of blocks is refused the same way.
- Raw pixels for a 3D texture upload every slice. `create_texture` kept one mip level only for 2D, so the mipmap path wrote the first slice of a 3D texture and left the rest blank.
- `create_target`, `create_texture_target` and `create_depth_texture` check the size against the device limit and return the error `resize` returns, where a size past it reached a wgpu validation error. In Rust that is `TextureError::InvalidInput` inside the new `InitializationError::TextureError` variant. Swift and Kotlin get the `Render` case of `FragmentColorError` from these calls, as from `resize`, where creation errors were `Init`. A texture target or depth texture refuses a width or height of zero and a depth other than 1, and a window with no area yet still gets one pixel on that side.
- Resizing a `TextureTarget` to its current size keeps its pixels.
- A `TextureId` on its own doesn't keep its texture. Once the last handle, shader uniform and pass target holding a texture drop, `read_texture` and `unregister_texture` report its id as not found.
- Python reads sizes with a call: `texture.size.width` from the 0.12.6 notes is now `texture.size().width`, and `target.size` is `target.size()` on a texture target.
- `RendererError::MsaaViewMissing` is gone. No code returned it.
- `ShaderError::PlannedFeature`, `ShaderError::Busy`, `TextureError::ShaderError`, `TextureError::BindGroupLayoutError`, `RendererError::IoError` and `RendererError::NetworkRequestError` are gone, since no code returned them. With them go the `From` conversions into `TextureError` from `ShaderError` and into `RendererError` from `std::io::Error` and `NetworkError`, so a `?` that relied on one no longer compiles.
- `render` returns an error for a frame or pipeline the GPU rejects, where it returned success. Rust returns `RendererError::DeviceError`, Python raises `DeviceError`, Swift throws `FragmentColorError.Device`, and Kotlin throws `FragmentColorException.Device`. JavaScript throws an `Error` named `DeviceError` from the next `render`, `load`, `readTexture`, `readStorage`, or `getImage` on a `Texture` or `TextureTarget`, and still logs it.
- `RendererError::ValidationError { label, message }` is gone. `RendererError::DeviceError { kind, label, detail }` replaces it, and its text reads `Device error (validation) in 'frame': ...`, with the kind. 0.12.6 returned only bind group and view errors that way, all as validation errors, and its text read `GPU validation error while building '<label>': ...`. A `match` on the old variant and code that reads the old prefix need the new ones.
- `TextureError` has a new `DeviceError` variant, with the fields of `RendererError::DeviceError`. On wasm, `get_image` on a texture or texture target returns it for an earlier frame's GPU error, with the kind, label and detail `render` would report.
- `render` of a shader that reads vertex inputs and has no mesh returns `ShaderError::InvalidKey` in every language, where it returned success. JavaScript throws an `Error`.
- An instance count from `set_instance_count` past the instances a mesh holds is an error from `render` in every language when the shader reads instance attributes, where it reached a wgpu validation error.
- `render` returns `RendererError::LimitError` for a mesh the device can't draw, where 0.12.6 returned success and lost the frame: a vertex input past `max_vertex_attributes`, a stride past `max_vertex_buffer_array_stride`, which is 255 bytes on WebGL2, and data past `max_buffer_size`.
- Indices from `set_indices` that point past the last vertex, or whose count isn't a multiple of 3, are an error from `render`, where they drew.
- A vertex or instance added after the attach that lacks an attribute an attached shader reads is an error from `render`, where it drew with zeros. So are instances that lack one after `clear_instances`, and no instances at all for a shader that reads them.
- A mesh without `set_indices` whose vertex count isn't a multiple of 3 is an error from `render` (`MeshError::VertexCount`), where it drew the whole triangles and dropped the rest. Draw whole triangles, or pass the indices. `Scene.load` refuses a glTF TRIANGLES primitive that ends partway through a triangle.
- `Shader::from_mesh` and `Shader::from_vertex` return `Result<Shader, ShaderError>` in Rust. JavaScript throws an `Error`, Python raises `FragmentColorError`, and Swift (`try`) and Kotlin throw. A mesh with no vertices fails, where it returned the default fullscreen shader, and so does a mesh the new shader refuses, where it returned a shader with no mesh.
- Python's `Shader.from_vertex` names its argument `vertex`, as Rust and Swift do, where it named it `v`. A keyword call reads `Shader.from_vertex(vertex=v)`, and `Shader.from_vertex(v=v)` raises `TypeError`.
- A vertex property named `position` fails `add_mesh`, and `render` for a vertex added later.
- Instances without properties draw once each, where a list of them drew once.
- `MeshError` has new `IndexCount`, `IndexRange`, `VertexCount`, `Count` and `Busy` variants. The enum isn't `#[non_exhaustive]`, so a `match` that lists every variant needs new arms.
- `ScreenRegion` loses its `i32` conversions, along with `from_region_i32`, `from_tuples_i32` and `from_arrays_i32`. They moved a negative origin to 0 and shrank the region to match, so `set_viewport((-100, -100, 400, 300))` drew a different rectangle. A tuple such as `(10, 10, 100, 100)` now reads as `u32`, and a negative number fails to compile, as it does in Swift and Kotlin.
- `Pass::set_clear_color` returns `Result<(), PassError>`, and a channel that is NaN or infinite fails with the new `PassError::Color` and leaves the pass unchanged. NaN and negative infinity became 0, and positive infinity became 1. JavaScript throws an `Error` named `InvalidInputError`, Python raises `InvalidInputError`, Swift throws `FragmentColorError`, and Kotlin throws `FragmentColorException`.
- `Color` holds four `f32` channels where it packed four bytes into a public `u32`, so `Color(0xFF0000FF)`, `Color::from(0xFF8000FFu32)` and `u32::from(color)` are gone, and `Color` no longer implements `Hash`. No binding reads packed bytes as a color. Write the channels as floats, such as `[1.0, 0.5, 0.0, 1.0]`.
- `Color` loses its tuple conversions, `From<(f32, f32, f32)>` and `From<(f32, f32, f32, f32)>` in both directions, so `pass.set_clear_color((0.1, 0.2, 0.3))` fails to compile. Pass `[0.1, 0.2, 0.3]`, the list every binding takes.
- `Color` loses its conversions to and from `wgpu::Color`, a wgpu type in the public API.
- `Color::into_vec4_gamma` is gone. Nothing called it, and with the clamp gone it would return NaN for the negative channels a `Color` now keeps.
- Swift's `setClearColor(r:g:b:a:)` and Kotlin's `setClearColor(r, g, b, a)` are gone. A color is a list in every language, as JavaScript and Python already required. Pass `[r, g, b, a]` in Swift and `listOf(r, g, b, a)`, a `FloatArray` or a `DoubleArray` in Kotlin.
- A `ScreenRegion` whose far edge would pass `u32::MAX` is an error in every language, with the new `ScreenRegionError::Overflow` that names the size asked for. It shrank to fit, or got a width of 0. `ScreenRegion::from_pixel` returns `Result`, and `encompass` returns `Result<(), ScreenRegionError>` and keeps the region for a pixel at `u32::MAX`.
- JavaScript's `Pass.setClearColor` takes `[r, g, b]` or `[r, g, b, a]` as an array or a `Float32Array`, the forms every other language takes. A CSS string such as `'#ff8800'`, an `{ r, g, b, a }` object, an `Int32Array` and a `Uint32Array` throw a `TypeError`. Rust parses CSS text with `str::parse`.
- A color, a position, a direction, the `Model.rotate` axis, the vectors of `Model.translate`, `Model.scale` and `Camera.look_at`, a `Quad` corner, the position a `Vertex` is built from, the position, uv and color of a vertex given in parts, and a UV offset or scale refuse an item that is NaN, an infinity, or a finite number past the 32-bit float range, in JavaScript, Python, Swift and Kotlin. The error names the call and the item, such as `Light.point: position: item 0 must be a finite number that fits a 32-bit float, got 1e39`. JavaScript throws an `Error` named `InvalidInputError`, Python raises `InvalidInputError`, Swift throws `FragmentColorError` and Kotlin throws `FragmentColorException`. All four passed NaN and infinity on and turned a finite number past the range into infinity, so a model or light built from it vanished or lit nothing. A clear color's NaN, which `Pass::set_clear_color` also refuses, fails with a message that names the call. Rust's `Light`, `Model` and `Material` calls and `Scene::ambient` refuse NaN and an infinity too, as the entries above say, and its other setters take the numbers they are given.
- JavaScript's color and vector setters, `new Vertex`, `Vertex.pbr`, the `Mesh` vertex methods and `new Quad` take an array or a `Float32Array`, as `Pass.setClearColor` does. So does each part of a `[position, uv, color]` vertex. A position also takes one number. A `Float64Array`, an `Int32Array` or another array-like throws a `TypeError`, where it was read as numbers.
- Swift's and Kotlin's `Mesh.addVertex(position, uv)` and `addVertex(position, uv, color)` take exactly 3, 2 and 4 numbers, as JavaScript, Python and Rust do. Any other count throws, and the error names the call and the part: `Mesh.addVertex: vertex: uv takes 2 numbers, got 3`. They took a position of 1 to 4 numbers and a uv or color of 1 to 4. JavaScript's error for a vertex in parts names the call, the vertex and the part as well, where it named none of them.
- JavaScript's `Model.setTransform` takes its matrix as 16 numbers or four columns of four, each list an array or a `Float32Array`, as Python refuses the bytes forms. Any other typed array throws an `Error` that names the call, and the column when it is one of four, such as `Model.setTransform: column 2 takes an array or a Float32Array of numbers`, where it was read as numbers.
- Python raises `InvalidInputError` for a color, a vector or a `Quad` corner of the wrong length, such as `Light.set_color([1, 1])`, `Model.translate([0, 1])` or `Quad([0, 0, 0], [1, 1])`, where pyo3 raised its builtin `ValueError`, and for a vertex position that isn't 1 to 4 numbers, where it raised a `TypeError` about a failed enum. So does a vertex tuple's uv or color of the wrong length, where it raised a `TypeError` about item 0 of the vertex. `InvalidInputError` is no `ValueError`, so `except ValueError` stops catching it. Catch `FragmentColorError` or `InvalidInputError`.
- Python raises `InvalidInputError` where pyo3 raised a builtin `OverflowError` or `TypeError` for a value of the right type it couldn't use: a count, index, size or region below 0 or past its range, a texture id out of range, a `create_storage_texture` usage out of range, a byte list item outside 0 to 255 in `create_texture`, the `create_storage_texture` seed, `Texture.write`, `write_region`, `Mipmap.build` or a Material texture setter, an origin or size of `ScreenRegion(...)` of the wrong length, where pyo3 raised a builtin `ValueError`, a clear color of the wrong length, and a `Model.set_transform` matrix of the wrong shape. `InvalidInputError` is neither, so `except OverflowError` and `except TypeError` stop catching these. Catch `FragmentColorError` or `InvalidInputError`.
- Python refuses a `bool` where it takes an int, a float or a list of numbers: `set_compute_dispatch(True, 1, 1)`, `set_clear_color([True, 0, 0])` and `Material.pbr().metallic(True)` raise `TypeError`, where `True` read as 1. The float scalars are those of `Material.metallic`, `roughness`, `normal_scale`, `occlusion_strength`, `alpha_cutoff`, the `uv_transform` and `texture_transform` rotation, `Model.rotate`, `Camera.perspective`, `orthographic` and `set_aspect`, and `Light.set_intensity`, `set_range` and `set_cone_angles`, and a NumPy `bool_` counts as a `bool`.
- Python counts, sizes and regions take ints. A float raises `TypeError`, even a whole one such as `2.0`, where 0.12.6 read a size list of floats and rounded each one down. Sizes and regions that can't be read raise `InvalidInputError`, the subclass `resize` raises for a bad size, where they raised the base `FragmentColorError`.
- JavaScript sizes and regions take whole numbers, as counts do. `new Size(1.5, 2)`, a `Size` setter, `new ScreenRegion`, `setViewport`, `createTextureTarget`, `resize` and the texture regions throw an `Error` for a fraction. This replaces the 0.12.6 rule that sizes and regions take finite numbers from 0 up, under which a fraction rounded down.
- A `ScreenRegion` whose max lies before its min is an error where its bounds were swapped: a viewport returns `ScreenRegionError::Reversed`, and a Rust texture write returns it inside the new `TextureError::Region`, as Swift's and Kotlin's `writeRegion` throw it. `ScreenRegion::width()` and `height()` return 0 for such a region instead of the distance, `ScreenRegionError` gains the variant, and Swift's `TextureRegion.from(ScreenRegion)` is `throws`, as Kotlin's throws `FragmentColorException`.
- A `ScreenRegion` or a viewport with a width or height of 0 is an error in every language. A zero side kept the pass's clear and skipped its draws without a word. Rust's `ScreenRegion::new` returns `Result<ScreenRegion, ScreenRegionError>` with the new `ScreenRegionError::Empty`, and the tuple and array conversions are `TryFrom`. `Pass::set_viewport` returns `Result<(), PassError>` through the new `PassError::Viewport`, and it checks a region built field by field as well. JavaScript throws an `Error` named `InvalidInputError`, Python raises `InvalidInputError`, Swift throws `FragmentColorError`, and Kotlin throws `FragmentColorException`, from `setViewport` and from the `ScreenRegion` constructors. A pass with no viewport still draws on the whole target.
- Rust builds a `ScreenRegion` from a tuple, an array or a slice with `TryFrom`, and `from_region`, `from_size` and `from_tuple` are gone: write `ScreenRegion::try_from((x, y, width, height))` or `ScreenRegion::try_from((width, height))`. Python's `ScreenRegion.from_region` and `ScreenRegion.from_tuple`, which no other binding had, are gone too. `ScreenRegion(origin, size)` builds a region in every binding. A `Size` converts from a slice of 2 or 3 numbers with `TryFrom` as well.
- A Rust region of two pairs, `((x, y), (w, h))`, is an origin and a size, as `ScreenRegion::new` and Swift's `setViewport([(x, y), (w, h)])` read it, and a viewport of two pairs reads the same way in JavaScript, Python and Kotlin, `[[x, y], [w, h]]`. It read as two corners in any order, both inside the region, so `set_viewport(((8, 0), (2, 4)))` drew x 2 to 9 where Swift drew from x 8. `ScreenRegion::from_tuples`, the last constructor that swapped bounds, is gone, and `ScreenRegionError::Overflow` holds the size as `u32`.
- The public API names no wgpu or naga type, as rule 14 in AGENTS.md asks, so a wgpu or naga release changes no FragmentColor signature. The `From` conversions between `Size` and `wgpu::Extent3d`, `TextureFormat` and `wgpu::TextureFormat`, `TextureUsage` and `wgpu::TextureUsages`, `CompareFunction` and `wgpu::CompareFunction`, `StorageAccess` and `naga::StorageAccess`, and the `TextureMeta` reflection types (`TextureDim`, `TextureScalarKind`, `TextureStorageFormat`, `TextureStorageAccess`, `TextureClass`) and their naga counterparts are gone. `create_sampler` and `create_default_sampler`, which took a `wgpu::Device`, leave the API, and so does the web `Canvas` type. `Renderer::create_target` takes a window that implements `raw-window-handle`'s `HasWindowHandle` and `HasDisplayHandle`, `Send`, `Sync` and `HasDisplaySize`, where it took `impl Into<wgpu::SurfaceTarget>`; a `winit` window behind an `Arc` still passes as it is.
- `ScreenRegionError::TypeMismatch`, `SizeError::TypeMismatch` and `ColorError::TypeMismatch` are `Invalid`, since they name a value, not a type, and their text loses the `Type mismatch:` prefix. The wasm-only `Error` variants of the three enums are gone; nothing built them.
- `ScreenRegion::clamp_with_intersection` is gone. Nothing called it, and it read each bound as an `i32`, so a region past `i32::MAX` lost its overlap and a far edge near it overflowed.
- `Texture::write_region` takes any region that converts with `TryInto<TextureRegion>`, and `TextureRegion` converts from a `ScreenRegion` with `TryFrom`, which checks the bounds, where it had `From`. Arrays, tuples and a `TextureRegion` still pass as they are, and `TextureError` gains `Region`.
- `ScreenRegion::from_size_f32`, `ScreenRegion::from_inbound_radius` and the conversions between `ScreenRegion` and `wgpu::Extent3d` are gone. Nothing called them, and the float constructors cut a fraction off without an error.
- JavaScript's `ScreenRegion` drops its `min_x`, `min_y`, `max_x` and `max_y` properties, whose setters skipped every check. Read `minX`, `minY`, `maxX` and `maxY`, which stay. A plain `{ min_x, ... }` object still converts.
- `Scene.load` fails on a glTF attribute or index accessor the file declares but whose bytes can't be read. It computed normals, used default UVs and colors, or drew without indices instead.
- `Scene.load` fails on a glTF file that reaches one node twice, through a cycle or a node with two parents. glTF requires nodes to form trees.
- `Camera::perspective`, `Camera::orthographic`, `Camera::set_aspect` and `Camera::look_at` return `Result<Camera, CameraError>` in Rust, and Swift calls to the first three now need `try`. A resize handler that hands `set_aspect` a minimized window's width of 0 gets an error and keeps the old aspect. `SceneLoadError` has a new `Camera { index, source }` variant.
- `Scene.load` fails on a glTF primitive drawn as points or lines, on an attribute whose element count differs from `POSITION`'s, and on an index past the last vertex. It drew points and lines as triangles, filled the missing elements with defaults, and sent the bad index to the GPU.
- `Scene.load` fails on NaN or an infinity in a glTF `POSITION`, `NORMAL`, `TANGENT`, `TEXCOORD_0`, `TEXCOORD_1` or `COLOR_0` accessor, which glTF doesn't allow, with `SceneLoadError::Invalid`, such as `glTF mesh 0 primitive 0 reads NaN at item 2 of accessor 1 (NORMAL)`. Such a normal, tangent, UV or color failed while the model joined the scene, with a message that named the attribute and the vertex but neither the mesh nor the accessor, and such a position loaded and drew nothing without an error.
- `Light.set_range` refuses NaN with `LightError::NegativeRange`, the error a negative number gets. NaN passed the check and lit as an unlimited range.
- `Scene.load` fails on a `KHR_lights_punctual` point or spot light with a negative `range`, returning `SceneLoadError::Invalid` with the `set_range` message and the light's index. It clamped the range to 0, which means unlimited. A directional light has no range, so the loader still ignores one there.
- Texture usage masks take the five `TextureUsage` flags only. `create_texture` and `create_storage_texture` refuse any other bit, and `create_storage_texture` refuses an empty mask, with `TextureError::InvalidInput`. wgpu-only bits reached wgpu as a validation error, and unknown ones were dropped.
- `create_storage_texture` and `create_texture` check the usage and dimension the device allows for the format, so a storage texture in `Depth32Float`, `Rgba8UnormSrgb` or `Bgra8Unorm`, and a `Depth32Float` texture with a depth past 1, return `TextureError::InvalidInput`. A format that needs a missing wgpu feature returns `TextureError::UnsupportedFormatForUsage` for any usage, where only `TEXTURE_BINDING` checked it, and a KTX2 file in a compressed format the device lacks returns the same variant, where it returned `TextureError::CreateTextureError`.
- Raw bytes into a depth texture, from `create_texture`, a `create_storage_texture` seed or `Texture.write`, return `TextureError::InvalidInput`. Draw into a depth texture instead.
- `Texture.write`, `write_region`, `get_image` and `read_texture` on a block-compressed texture from KTX2 return `TextureError::InvalidInput`.
- A decoded image with an integer format override, such as `Rgba32Uint`, returns `TextureError::InvalidInput`. Pass raw bytes with a size for an integer texture. An HDR file infers `Rgba16Float`, where `Rgba32Float` never uploaded.
- Raw bytes must match their region exactly. `create_texture` with a size, the `create_storage_texture` seed and `Mipmap.build` refused only short data, and a longer buffer uploaded its first rows. A storage seed of the wrong length returns `RendererError::TextureError(TextureError::InvalidInput)`, where a short one returned `RendererError::CreateTextureError`, and `create_texture` with raw bytes of the wrong length returns `TextureError::InvalidInput`, where short ones returned `TextureError::CreateTextureError`. `Texture.write` and `write_region` without a stride take tight or 256-byte padded rows, and any other length returns `TextureError::InvalidInput`, which Python raises as `InvalidInputError`. `Mipmap.build` refuses a size with a depth past 1.
- A partial write into a texture with a mip chain returns `TextureError::InvalidInput`, since it would leave the smaller levels stale. Create a texture you update in parts with `mipmaps: false`. That includes raw `Rgba16Float` and `Rgba32Float` data, such as a height field or a lookup table, which now gets a CPU mip chain by default where it had one level.
- A size with a path, a URL, a KTX2 file or a `Mipmap` returns `TextureError::InvalidInput` from `create_texture` and `Mipmap.build`, before any file read or fetch. A path dropped the size, and a URL uploaded its encoded bytes as pixels.
- A region with a width, height or depth of 0 is a `TextureError::InvalidInput` error in `write_region`, for arrays, objects, dicts, a `TextureRegion` and the Swift and Kotlin `TextureRegion` record, where a 0 stretched the region to the edge of the texture. Only a missing region means the whole texture: call `write`, or pass `undefined` in JavaScript and `None` in Python. Rust's `TextureRegion` no longer implements `Default`, whose zeros were that sentinel.
- A JavaScript `writeRegion` object and a Python `write_region` dict need their `width` and `height`, or their `maxX` and `maxY`, each max past its min, and one form at a time. Reversed bounds wrote to the edge of the texture, and misspelled keys wrote the whole texture.
- A JavaScript `ImageData` or canvas takes the size it has and an 8-bit RGBA or BGRA format, and a NumPy array takes its own size. A different `size`, or another format, throws or raises `InvalidInputError`.
- A positive `rotation` in `uv_transform`, `texture_transform` and a glTF `KHR_texture_transform` turns the UVs counter-clockwise in texture space, where `v` points down, as the extension's example and the Khronos sample renderer do. The PBR shader turned them the other way, so every rotated texture turned the wrong way.
- `Scene.load` fails on a texture that reads `TEXCOORD_2` or above with `SceneLoadError::Invalid`, which names the slot, such as `occlusionTexture`. The PBR material samples two UV sets, and the loader drew such a texture with `UV0`.
- The PBR material's `material.uv_offset`, `material.uv_scale` and `material.uv_rotation` uniforms are gone. Code that sets them through the material's shader sets `material.uv[i].offset`, `.scale` and `.rotation` instead, where `i` counts the slots in `TextureSlot` order, and `material.uv[i].uv_set` holds the UV set of slot `i`.
- The PBR shader's `lights` is a read-only storage `Lights` at group 0 binding 1, and `light_grid` takes binding 2. It was a uniform `LightArray` of 32 lights. A custom shader that copied the 0.12.6 `LightArray` keeps drawing with the lights that reach it, up to its own array length; that shape goes in 0.13.
- `shader.set` and `shader.get` on `lights.count` and `lights.lights[i]` return `ShaderError::UniformNotFound` in every language, since the renderer fills the lights at each render. `lights.ambient` still sets the ambient term, so `Scene.ambient` works as before. To draw with ambient light alone, where `lights.count = 0` did that, add a black light.
- `list_uniforms` and `list_keys` leave out the `lights` and `light_grid` roots of a shader that declares them.
- The 32-light cap is gone, and so is the warning that dropped a light added before its shader joined the pass. `PassError::LightCapReached { cap }` names the cap of the device, with a new message, and it also fires when a `Model` whose shader would take too many lights joins a pass, and from `render`, as `RendererError::PassError`, before it takes a frame, for lights added before the renderer opened a device. Only shaders that declare `lights` take lights, so a backdrop shader in the pass no longer counts against the cap.
- `Pass::add_shader` returns `Result<(), PassError>`, as the other `Pass` setters that can fail do. A compute shader on a pass of render shaders, or the reverse, fails with the new `PassError::ShaderKind`, which names both kinds, where the pass logged a warning and dropped the shader. A shader that declares `lights` takes every light the pass holds, which 0.12.6 left to `Model`s alone, and fails with `PassError::LightCapReached` when they would take it past the cap. Either error leaves the pass as it was. JavaScript throws an `Error`, Python raises `FragmentColorError`, Swift calls need `try`, and Kotlin throws `FragmentColorException`. `pass.add(&model)` fails with `PassError::ShaderKind` too when the Material's shader doesn't match the pass.
- In a shader with a vertex or fragment entry point, `lights` and `light_grid` name the light roots. A storage `lights` that isn't the read-only `Lights` struct the `Material::custom` page lists, or a storage `light_grid` next to it that isn't `array<u32>`, fails `Shader::new` with `ShaderError::TypeMismatch`, which spells out the layout. That includes a `Lights` whose `@align` raises its alignment, which grows its size past the bytes the renderer binds though every field keeps its offset, and a uniform `LightArray` like that takes no lights and stays an ordinary uniform. 0.12.6 built a fixed-size storage `lights` of any layout as an ordinary root.
- A uniform `lights` that differs from the 0.12.6 `LightArray` in a member name, type or offset takes no lights. It stays an ordinary uniform that `set` reaches, and `Shader::new` logs one warning. In 0.12.6 such a shader took lights through `set` whenever its member paths matched.
- `render` returns an error for a pass the GPU would refuse, before the pass records: a depth target of another size (`RendererError::DepthSizeMismatch`), a target from another `Renderer` (`RendererError::ForeignTarget`), a texture both drawn into and bound, or read and written by one compute dispatch (`PassError::TextureConflict`), a compute dispatch past the device limit (`PassError::DispatchLimit`), and a shader output or blend the target's format can't take (`PassError::InvalidColorTarget`, or `RendererError::FeatureError` for a blend the device lacks), a blend from an output without alpha included. In 0.12.6 `render` returned success for each, the GPU's error reached only the log, and a target from another `Renderer` panicked.
- A depth target that is no longer registered, or that another `Renderer` created, makes `render` return `TextureNotFoundError`, where the pass drew without depth or with an unrelated texture. So does a PBR map set to such a texture, where it drew the 1x1 default.
- A compute dispatch of 0 in any dimension dispatches nothing, and the pass's storage keeps what it held. A 0 became 1 and ran one workgroup, so pass 1 where that was the intent.
- A viewport side past the device's largest 2D texture makes `render` return the new `PassError::ViewportLimit`, where the side shrank to the limit. Within the limit a viewport keeps its size, past the target too.
- A `Renderer` without a context returns `RendererError::ForeignTarget` for another Renderer's target, where it returned `NoContext`. It refuses before it opens a device or uploads a `Material` map.
- `Pass.set_target` and `Pass.set_depth_target` refuse a texture with more than one mip level or layer. Create a texture you draw into with `mipmaps: false`.
- A KTX2 file with more mip levels than its size holds fails to load.
- A `Light` stops lighting once nothing holds it. A `Pass` and a `Scene` hold the lights added to them, so `scene.add(&light)` keeps lighting after the handle drops, but a shader no longer keeps a light it was given after its passes, scenes and handles are gone.
- A `Material::custom` shader that declared `uv_offset`, `uv_scale` and `uv_rotation` in its `material` struct no longer gets them from `uv_transform`. `uv_transform`, `texture_transform` and `texture_uv` write `material.uv`, an array of five `TextureUv` entries whose declaration the `Material::custom` docs show, and log a warning for a shader that lacks it.
- `Model.transform()` and `Camera.viewProj()` return four columns of four numbers in JavaScript, Swift and Kotlin, as Rust's `[[f32; 4]; 4]` and Python's list of lists do, where they returned the 16 numbers in one flat list. Each JavaScript column is a `Float32Array`. `transform()[3]` holds the translation.
- `Mipmap::size` returns a `Size` with no depth in Rust and Python, as JavaScript, Swift and Kotlin do, where it returned a `(width, height)` tuple.
- `Light.kind()` returns a `LightKind` in JavaScript, Python, Swift and Kotlin, as in Rust, where it returned the kind's name as a string. Swift and Kotlin gain the `LightKind` enum.
- JavaScript's free function `set_log_level('debug')` is `Renderer.setLogLevel(LogLevel.Debug)`, a static method that takes the new `LogLevel` enum, so the public API has no free function. Every language has it: `Renderer::set_log_level` in Rust, `Renderer.set_log_level` in Python and `Renderer.setLogLevel` in Swift and Kotlin. A level that isn't a `LogLevel` throws, where an unknown string read as `info`.
- `Color` parses CSS text through `FromStr`, as in `"#ff8000".parse::<Color>()`, and `Color::from_css` and `Color::from_hex` are gone. A parse error is `ColorError::Css { text, reason }`, where `from_css` returned csscolorparser's `ParseColorError`, so the public API names no csscolorparser type. `ColorError` also gains `NotFinite { channel, value }`, the error inside `PassError::Color` for a clear color channel that is NaN or infinite.
- `Color::from_rgba`, `from_rgb_alpha`, `to_f32_array` and the one-letter `r`, `g`, `b` and `a` are gone. A `Color` converts to and from `[f32; 4]` and `[f32; 3]` with `From`, and `red`, `green`, `blue` and `alpha` read its channels. `ScreenRegion::to_array` is gone as well, since `<[f32; 4]>::from(&region)` gives the same bounds.
- `TextureError` gains `FixedSize`, which `Texture.resize` returns for a texture without `RENDER_ATTACHMENT` usage, one no pass can draw into.
- `SceneSource::gltf` is gone, since it only converted its input. `GltfSource::from("model.glb").cameras(false)` builds the same filtered source, and a path or bytes still pass straight to `Scene::load`.
- `TextureMeta::with_id_only(id)` is `TextureMeta::from(id)`, a `From<TextureId>` that declares the same 2D float texture a shader samples.
- `TextureUsage::raw_bits()` is `u32::from(usage)`. The `bits` field reads the same number.
- Every public Rust type lives at the crate root, and the modules that held them are private. A path through a module, such as `fragmentcolor::shader::ShaderError`, `fragmentcolor::mesh::Vertex` or `fragmentcolor::target::WindowTarget`, no longer resolves: write `fragmentcolor::ShaderError`. `SizeError`, `ColorError`, `ScreenRegionError`, `DisplayError` and `NetworkError`, which only a module path reached, are at the root now. `fragmentcolor::guides` is the one public module left.
- `fetch_text` and `fetch_bytes` leave the API with the `net` module, since the public API has no free functions. So do the `FcKind` trait, `impl_fc_kind!` and the conversion macros `impl_from_ref!`, `impl_tryfrom_owned_via_ref!`, `impl_from_into_with_refs!`, `impl_tryfrom_tryinto_with_refs!`, `impl_tryfrom_js_ref_anchor!` and `impl_js_bridge!`, which only the crate's own bindings used.
- Nine error and log messages join their two parts with a period or a comma, where they used an em dash: `StorageBindingNotFound`, `create_storage_texture` with no size, the three inputs `Mipmap.build` refuses, the KTX2 errors for an unknown format and for a format with no block size, and the two `App` state warnings.

## 0.12.6: Binding and renderer fixes

A patch release that fixes crashes, memory leaks, and wrong output, and closes parity gaps between the bindings. Every documented example now compiles and runs in Rust, JavaScript, Python, Swift, and Kotlin. Changes that can break code come last.

### Renderer and meshes

- `Pass.set_viewport` takes effect. A pass draws only inside its region, the part past the target is cropped, and the clear color still fills the whole target. The renderer ignored the viewport.
- Each pass in one `render` call keeps its own uniforms instead of drawing with the last pass's values.
- Shaders that share a source get one render pipeline per vertex layout, and compute passes reuse theirs. A mesh with another layout drew wrong vertices, and every frame leaked layout memory and compiled and kept new compute pipelines.
- Passes, shaders, and their storage buffers are freed when the last handle drops. A simulation of a million particles leaked about 30 MB per rebuild.
- Storage buffers upload only when created, resized, or changed by `set`. At eight million particles, each frame copied about 256 MB.
- `get_image` and `read_storage` drop their pooled buffer when they time out or fail. Later readbacks no longer fail with `BufferStillMapped`.
- With only compute passes, a `render` acquires no surface frame and keeps running while a window is minimized.
- A shader with two `@vertex` or `@fragment` functions draws with the first of each. Render pipelines took the last.
- When a mesh's instance list shrinks, the mesh draws only the instances it holds, not the old count.
- Vertices or instances that disagree on an attribute's format or length make the mesh fail to attach, where later attributes shifted. A value added after the attach fails the render with `MeshError`.
- `Scene.load` reads glTF files with application attributes such as `_ID`.

### Shaders and uniforms

- `Shader.set` follows one set of rules in every language. Integers must be whole and in range, vectors and matrices take exact counts, and errors read like `resolution: expected vec2<f32>, got 3 number(s)`.
- Integer uniforms work on the web, and `mat2x2` in JavaScript, Swift, and Kotlin. Indexed keys get the type check, Python raises on a list of the wrong length, and `Shader.get` returns current values, where struct roots returned defaults.
- `mat3x3<f32>` values fill 48 bytes with WGSL's column padding. Packed into 36, the last two columns shifted.
- On the web, `Shader.set` binds only a real `Texture` and throws for any other object rather than reading its memory as a texture.
- Storage buffers hold `atomic<u32>` and `atomic<i32>`, and another shader can read them as `array<u32, N>`.
- `Shader.set_registry` works on native builds, with the embedded library as fallback. Full URLs into the default registry use it too, which ends the network errors on Swift and Kotlin.
- The registry's `sdf2d/heart` returns Inigo Quilez's exact signed distance, and outlines and glows trace the shape. `pattern/hexgrid` draws hexagons instead of tall, overlapping cells.

### Textures

- Sampler options take effect at creation and after `set_sampler_options`, where every `sampler` bound the defaults. A `sampler` takes its group's texture options, and PBR's shared sampler follows the base color map. `sampler_comparison` defaults to `LessEqual`.
- `Texture.write` and `write_region` take tightly packed rows: a 2×2 RGBA write needs 16 bytes, not the 264 it asked for. Padded rows still upload, and `bytes_per_row` only has to cover the row.
- `create_texture` honors `TextureOptions.usage`: `TextureUsage::COPY_SRC` makes a texture readable. `read_texture` failed on every texture `create_texture` made.
- Python texture methods read NumPy arrays in row-major order. Fortran-ordered arrays uploaded scrambled pixels, and flipped or sliced views raised `ndarray must be contiguous`.
- Swift `createTexture(pixels, size)` builds a full mip chain and throws for a size of other than 2 or 3 numbers. The old call decoded the pixels as an image.

### Binding fixes

- Swift and Kotlin `pass.setDepthTarget(texture)` hand Rust the `Texture` itself. They passed its handle as a `TextureTarget`, which is undefined behavior.
- Android `renderer.createTarget(surface)` works again after failing with `Failed to create surface` on every call since 0.12.3. The target lives on the calling renderer, and `render` no longer fails with `NoContext`.
- iOS `createTarget` throws `Init` for a null `CAMetalLayer` pointer instead of reading through it.
- `Model(mesh, material)` and `model.material()` share the `Material` in every binding. A rebuilt copy reset its alpha mode and drew `Mask` and `Blend` materials wrong.
- `Pass.require` links each dependency once on Swift and Kotlin, and for a list on the web. The docs example failed on mobile with `DuplicateDependency: color`. Python `render` runs the passes a `Pass` requires.
- On the web, `scene.setPasses` copies its handles, and later calls stop throwing `Attempt to use a moved value`. `render` records a list as one frame instead of letting the last item replace the others, and `load` and `WindowTarget.getImage()` no longer throw.
- Python `Renderer.create_target` keeps one target per renderer, where it shared a canvas's target across devices.
- Swift `writeRegion` takes 2, 4, or 6 numbers and throws for other arrays, which it ignored. `Vertex.set` and `Instance.set` throw for a list of other than 1 to 4 numbers, and `TextureRegion.from` traps with a message on an array it can't read. All three misread such input.

### Parity across languages

- Every binding uses Rust's type names, such as `WindowTarget` and `TextureRegion`. `CanvasTarget`, `RenderCanvasTarget`, `TextureRegionMobile`, `MobileWindowTarget`, and `MobileTextureTarget` remain aliases.
- `Pass.add` and the `Scene` builders return the receiver, and `scene.add(model).add(camera)` chains. `Pass.require` takes a `Scene`. `ScreenRegion(origin, size)`, `[x, y, w, h]` viewports, and `[r, g, b]` clear colors work in every binding.
- `Shader.set` takes each platform's number types, matrices flat or as columns, raw bytes for storage and push-constant roots, and bools as 1 or 0. Kotlin takes a `List<UInt>`, as Swift takes `[UInt32]`. Rust's `set("scale", 2)` fills an `f32`, and `Shader::get` reads matrices and bytes.
- Swift and Kotlin `createTexture` takes bytes alone or with a format, a `[w, h]` size, or options, and the `TextureUsage` flags exist everywhere. Rust accepts path and URL strings, the web reads every option, and JavaScript and Python load KTX2.
- Python has one readable `Size` class, and `texture.size.width` no longer raises `AttributeError`. It also builds `SamplerOptions` and `CompareFunction`, and its value types compare by value.
- A number or list of numbers on a `Vertex` or `Instance` takes the type the shader declares at its location when the mesh attaches, as uniforms do. `vertex.set("id", 7)` fills an `id: u32` input in every language, and a value that doesn't fit fails the attach with an error like `Mesh attribute id: expected u32, got -1 at vertex 2`.
- `Vertex.UV0` and the other constants reach all five languages, along with `(position, uv, color)` vertices. Python `render` takes a `Mesh`, and `Scene.load` reads `.glb` bytes and can skip cameras or lights.
- `Material` texture setters accept any `createTexture` source, Kotlin scene types take `Double`, and the TypeScript typings allow plain arrays.

### Docs and generated examples

- The iOS and Android healthchecks run each documented example as a test named after its `docs/api` page instead of only compiling it.
- Uncaptured GPU errors go to the file that `FC_GPU_ERROR_LOG` names and fail the iOS, Android, and Python healthchecks.
- Generated examples match their Rust source, and the build removes those of deleted pages. Kotlin gets `createTexture(pixels, listOf(w, h))`. Its examples sent raw pixels to the image decoder and failed.
- Method links land on their heading rather than a 404, and each method's anchor is its name, as in `/api/scene/scene#remove_pass`. `Instance` and `Mipmap.level` have pages now, and four missing method pages reach the site.
- The regenerated Python stub gains `Scene`, `Mipmap`, and the other types it lacked.

### Website and examples

- The website opens on a playground, where the shader rebuilds as you edit WGSL and JavaScript. Controls come from its uniforms, and the same program shows in Rust, Python, Swift, and Kotlin. `/demos` redirects there.
- Among its demos are the shader artworks and two compute demos with a million particles each, which need WebGPU.
- The `particles` example grows particle life on a grid. Four species follow or flee each other's density, and the mouse, R, C, and the arrow keys steer it. The three broken particle examples are gone.

### Packaging and CI

- Each release tag pins its own xcframework, where `from: "0.12.5"` got 0.12.4's binary. Move Swift dependencies to 0.12.6.
- SwiftPM compiles a regenerated wrapper. The committed one predated 0.12.0 and lacked `Scene`, `Model`, and the other 0.12 types.
- FragmentColor builds from read-only sources. docs.rs documents it again, after no docs for 0.10.7 through 0.12.5.
- The Python wheel requires `numpy>=1.16`, without which `TextureTarget.get_image` panicked. The npm package drops the test harness's `WasmBindgenTestContext` and `__wbgtest_*` exports.

### Breaking and behavior changes

- JavaScript methods throw `Error` objects, where most threw bare strings. Read `e.message` instead of comparing the caught value to a string.
- On the web, invalid source makes `new Shader(source)` throw and `Shader.fetch` reject. Both returned the red fallback that `Shader.default()` still gives. Paths and slugs need `Shader.fetch`, and a live editor can keep its last good `Shader`.
- Where Rust takes a `u32` or `u64`, such as indices, counts, sizes, and regions, Swift takes only `UInt32` or `UInt64` and Kotlin only `UInt` or `ULong`. An `Int` variable fails to compile; check its sign and convert with `UInt32(n)` or `n.toUInt()`.
- Swift literals compile as written, as in `createTextureTarget([64, 64])`, and Kotlin writes `64u` and `listOf(64u, 64u)`. The removed `Int` overloads trapped on or wrapped negatives. Byte lists keep their `Int` forms and throw outside 0 to 255.
- Python `get_image` returns a `uint8` array shaped `(height, width, ...)`, layers first for array textures. `TextureTarget` returned the transpose: swap `[x, y]` indices. `Texture` returned flat bytes, which `bytes(image)` still gives.
- Renderer and texture failures in Python raise `FragmentColorError` or a subclass. They used to raise a plain `Exception`, and `read_storage` a `RuntimeError`. Catch `FragmentColorError`. `Scene.load` raises `SceneLoadError`, also a `RuntimeError`, and light setters `LightError`, also a `ValueError`.
- For an argument of the wrong type, Python `Shader`, texture, mesh, and `Pass.require` calls raise `TypeError`, where most raised `FragmentColorError`. Handlers there need `TypeError`. `require` rejects a `str`, and `Shader.set` refuses the `TextureMeta` that `Shader.get` returns.
- `Vertex.set` and `Instance.set` in Python raise `FragmentColorError` for a list of other than 1 to 4 numbers. A position passed as an instance raises `TypeError` and no longer adds an empty instance.
- A Python window target's `depth` is `None` (it was 1), and `create_texture` reads `http(s)` strings as URLs.
- JavaScript and Python sizes take 2 or 3 numbers, regions 2, 4, or 6, and bytes 0 to 255, each finite and non-negative. Anything else fails, where JavaScript clamped or zeroed it.
- Indices, counts, and `setComputeDispatch` sizes in JavaScript take whole numbers instead of wrapping -1 to 4294967295. On the web, `Pass.require`, `createTexture`, `Vertex.set`, and `Instance.set` throw for wrong types. They ignored such values or read them as 0.
- A region built from a size covers exactly that size. The extra pixel per side that `ScreenRegion::from([w, h])` added failed `write_region`. Swift `setViewport([x, y, w, h])` reads an origin and size, not two corners.
- `create_target` returns `InitializationError` when the adapter can't present, as on a second WebGL2 canvas, which needs its own `Renderer`. It used to succeed and only log.
- Swift and Kotlin report a GPU that fails to start as `FragmentColorError.Init` from every renderer method, where several said `Render`. Kotlin argument errors throw `FragmentColorException` in place of `IllegalArgumentException`.
- `UniformValue` replaces `UniformData` in the generated `set(key:value:)`; documented `shader.set` calls are unchanged. Swift `addVertex` and `addVertices` don't throw, and their calls drop the `try`, while `Vertex.set` and `Instance.set` throw now and need a `try`.
- `Pass.get_input` and `PassInput` leave the API in every binding, and Swift and Kotlin lose `MobilePassInput`. A pass's settings are write-only: `load_previous`, `set_clear_color`, `set_viewport`, and `set_compute_dispatch`.
- The bindings retire `VertexValue`. Pass your language's numbers to `Vertex.set` and `Instance.set`. Rust's `set` takes `impl Into<VertexData>`, a transport type with no page of its own: an `f32` or `u32` keeps its type and must match the input, and an unsuffixed literal, `f64`, or `i32` takes the shader's type.
- A vertex or instance attribute set from a plain number takes the type the shader declares at its location. The bindings sent every number as an `f32`, and Rust read an unsuffixed integer as an `i32`. JavaScript `Int32Array` and `Uint32Array` values count as plain numbers too. The attach checks every vertex and instance rather than only the first. Once a shader types an attribute, that type holds for the mesh, and a shader that declares another type fails to attach.
- `PassError::NoCompatibleShader` carries the reason the pass's last shader gave, and a pass with no shader returns `PassError::NoShader`.
- Rust `Vertex::set` and `Instance::set` are `#[must_use]`: use their result. Swift warns on an unused result from `Instance.set` and from generated builders such as `noDefaults()`.
- Kotlin `Shader.setRegistry` returns nothing instead of a throwaway `Shader`. Rebuild libraries compiled against 0.12.5.
- Swift deprecates `Shader.new([...])` for `Shader([...])`, `setRegistry(baseUrl:)` for `setRegistry(_:)`, and the tuple forms of `createTexture` and `createStorageTexture`. Kotlin deprecates `ShaderFetch` for `Shader.fetch`, and Python `usage_bits=` for `usage=`.
- Samplers with no texture in their group filter linearly and no longer pick the nearest texel. glTF textures follow their glTF sampler. UVs outside 0 to 1 tile unless the file's sampler clamps.
- `pattern/hexgrid` returns the edge distance and an integer id, `x` in half cells and `y` the row. The cell center it returned split hashed cells into stripes along the axes. Its page derives the center.
- The Python stub drops plumbing such as `passes`, which the bindings lose in 0.13.
- Rust items that were public by accident leave the API: the built-in shader sources, the wgpu device setup helpers, `RenderContext`, the buffer and texture pools, `TextureData::DynamicImage`, and the glam and wgpu conversions of `ScreenRegion` and `UniformData`. Pass `v.to_array()` where code passed a glam vector.

## 0.12.5: WebGL2 fixes

A patch release that makes the WebGL2 fallback work. There are no API changes.

Shaders with uniform bindings whose size is not a multiple of 16 bytes, such as a bare `f32`, a `vec2<f32>`, or most structs, failed to build a pipeline on OpenGL and WebGL2 because wgpu requires 16-byte aligned bindings on those backends. FragmentColor now pads them for you: on a backend that needs it, each shader compiles a padded module in which uniform structs get a padded copy and bare uniforms a wrapper, with every use rewritten. Uniform names, keys, and offsets stay the same, so no shader source has to change.

`TextureTarget::get_image` and `Renderer::read_storage` hung on WebGL2, where the buffer map callback only fires when the device is polled. The web readback path now polls and yields to the event loop until the map resolves.

GPU validation errors now reach the browser console. The error handler printed through stdout, which WebAssembly discards; it logs through the console instead. The web healthcheck gained a second pass that runs with `navigator.gpu` removed so the WebGL2 path stays covered.

The repository root is tidier for first visitors. The build, run, and check scripts live in `tools/` behind a single `./fc` dispatcher (`./fc` lists them, `./fc test` runs one), the `uniffi-bindgen` helper moved into `src/bin`, the npm and PyPI READMEs sit beside their packages under `platforms/`, and three stale files are gone. CI and the documentation call the new paths.

## 0.12.4: Resize and grain fixes

A patch release with two fixes. There are no API changes.

`TextureTarget::resize` now keeps the renderer's texture registry in sync. Resizing an offscreen target used to swap its internal texture while the registered id kept pointing at the old one, so every `Pass` color attachment and shader binding that referenced the target kept drawing into and sampling the stale texture. Passes and bindings now follow the resize automatically, and recreating targets as a workaround is no longer needed.

The `postfx/film_grain` catalog function now produces per-pixel grain when given the normalized fragment coordinate. Its hash used to collapse into smooth diagonal banding for inputs in [0, 1] because the internal multiply never left the first fract period. The function scales its input internally, so call sites that pass `in.uv` render correct grain. The catalog preview and docs page are updated to match.

## 0.12.3: wgpu 30

A maintenance release that moves the graphics stack to `wgpu` 30 and `naga` 30. The public API does not change, so it is a drop-in upgrade on every binding.

Inside, the renderer follows the wgpu 30 surface API. A frame now presents through `Queue::present` rather than `SurfaceTexture::present`. The swapchain configuration gains a `SurfaceColorSpace`, kept at `Auto` so colors match earlier releases. Vertex buffer layouts fill optional slots, and buffer readback returns a `Result` instead of panicking when a map fails.

The language bindings move forward as well: `pyo3` and `numpy` to 0.29, and `uniffi` to 0.32. A `cargo update` refreshes every other dependency to its latest compatible version.

## 0.12.2: Composable Scene

`Scene` now exposes its render passes the way `Pass` and `Renderer` already do. A scene owns one ordered list of passes that you can read, append, remove, reorder, and replace, so a scene loaded from glTF composes on top of another pass in a frame instead of clearing it. `Scene::load(...)` is unchanged and still returns a renderable scene with sensible defaults.

What's new:

- Read and edit the pass graph with `add_pass`, `remove_pass`, `get_pass`, `find_pass`, `list_passes`, and `set_passes`.
- Add a `Model`, `Camera`, or `Light` to a chosen pass by index or name with `add_to`.
- Decide whether the stock Camera and Light inject at first render with `no_defaults`, `no_default_camera`, `no_default_light`, `set_default_camera`, and `set_default_light`.
- Read a pass's label with `Pass::name`.

One behavior change: passes render in list order, so a pass added after the geometry now renders after it. A pass added before it (the common backdrop case) is unaffected.

Every method ships on Rust, Python, JavaScript, Swift, and Kotlin.

## 0.12.1: Publishing fix

A patch release that gets 0.12.0 onto crates.io. The 0.12.0 upload failed because `build.rs` generated the `Scene::load` example fixtures into the source tree, and `cargo publish` rebuilds the crate in a clean directory and rejects a build that writes there. The fixtures (`path/to/model.glb`, `path/to/model.gltf`, and the web healthcheck copy) now ship as committed static assets, and the build no longer writes them. There are no API changes.

## 0.12.0: 3D scenes, glTF loading and PBR materials

A large release that adds a 3D layer on top of the core: a `Scene` container, a glTF 2.0 loader, physically based materials, cameras, and lights. Every new type and method ships on Rust, Python, JavaScript, Swift, and Kotlin.

### Scenes

- `Scene` is the top-level container for a 3D frame. It holds passes and implements `Renderable`, so `renderer.render(&scene, &target)` draws it in one call. `Scene::new()` is synchronous and allocates nothing until the first object arrives.
- `Scene::add` and `Pass::add` take a `Model`, a `Camera`, or a `Light`, or any type that implements the `SceneObject` trait. A model fails to attach when its mesh does not match its material's shader, so both return a `Result`.
- `Scene::add_pass` adds a pass that renders before the scene's own geometry, such as a shadow map or a backdrop. `Scene::models`, `cameras`, and `lights` list what the scene holds.
- A scene with models but no camera or light gets defaults on its first render: a perspective camera at `[0, 0, 5]` looking at the origin, and a directional light. Adding your own camera or light turns its default off.
- `Scene::ambient([r, g, b])` sets the ambient light for every shader in the scene, before or after models arrive.
- `Model` pairs a `Mesh` with a `Material` and a 4×4 transform. `translate` moves it in world space, `rotate` and `scale` work around its own origin, `set_transform` and `transform` write and read the whole matrix, and `set_visible` hides it. Models that share a mesh and a material draw in one instanced call.
- `Camera::perspective` and `Camera::orthographic` build cameras for wgpu's `[0, 1]` depth range. `look_at` aims one, `set_aspect` follows a resize, and `view_proj` and `position` read it back. A camera updates every shader it is attached to whenever it changes.
- `Light::directional`, `Light::point`, and `Light::spot` follow glTF's `KHR_lights_punctual` model. Each has getters and setters for color, intensity, position, direction, range, and cone angles, and changes reach every shader that uses the light. The PBR shader takes up to 32 lights; more log a warning and are dropped.

### glTF 2.0 loading

- `Scene::load(source)` reads a `.gltf` file with external buffers and images, or a `.glb` container, from a path or from bytes, and returns a scene that renders with the defaults above. Python and JavaScript accept a path or bytes; Swift and Kotlin take a path.
- The loader covers mesh primitives with optional normals, UVs, and indices; every metallic-roughness material field and texture slot; node transforms in matrix or TRS form; perspective and orthographic cameras; and punctual lights.
- Files from real authoring tools load correctly too. Primitives without normals get smooth normals computed from their faces. `COLOR_0`, `TEXCOORD_1`, and `TANGENT` are read, with a fixed tangent when a file has none. Each texture keeps its sampler's wrap modes and filters. `KHR_texture_transform` on the base color map becomes the material's UV transform.

### PBR materials

- `Material::pbr()` returns FragmentColor's physically based shader (Cook-Torrance with GGX, Smith, and Schlick terms, and Lambert diffuse) with glTF 2.0 metallic-roughness defaults. `Material::custom(shader)` applies the same setters to your own shader wherever its uniforms match.
- Setters cover `base_color`, `metallic`, `roughness`, `normal_scale`, `occlusion_strength`, `emissive`, and `alpha_cutoff`, the five texture slots (base color, metallic-roughness, normal, occlusion, emissive), and `uv_transform(offset, scale, rotation)`.
- Texture setters accept anything `create_texture` accepts: a `Texture`, bytes, a path, a URL, or an image. Sources that are not textures yet upload on the first render on native, and `Renderer::load(&renderable)` uploads them ahead of time. On the web, `render` cannot wait, so call `await renderer.load(...)` first. Base color and emissive maps default to sRGB, the other maps to linear.
- Unset texture slots fall back to neutral 1×1 textures, so a material renders before any of its textures exist.
- Normal maps use a full tangent-space transform, vertex colors tint the albedo, and the shader carries a second UV set.
- The shader's building blocks, `mesh/transform` and `material/pbr`, are registry snippets that compose into your own shaders, behind the `shaders-mesh` and `shaders-material` features.

### Transparency and culling

- `Material::alpha_mode` takes `AlphaMode::Opaque`, `AlphaMode::Mask` (fragments below `alpha_cutoff` are discarded), or `AlphaMode::Blend` (alpha blending with depth writes off). `Material::double_sided` turns back-face culling off; materials are single-sided by default.
- Blended models in a pass draw back to front from the camera, whatever order they were added in. Opaque and masked models keep the instanced path.
- Behavior change for shaders rendered without a material: blending is off, where every pipeline used premultiplied alpha blending before, and both faces render. To blend again, wrap the shader in `Material::custom(shader).alpha_mode(AlphaMode::Blend)`.

### Meshes and vertices

- Attribute name constants: `Vertex::POSITION`, `NORMAL`, `TANGENT`, `UV0`, `UV1`, `COLOR0`, and `COLOR1`. `vertex.set(Vertex::UV0, ...)` is the same call as `vertex.set("uv0", ...)`.
- `Vertex::pbr(position)` seeds the five PBR attributes (`NORMAL`, `UV0`, `COLOR0`, `UV1`, `TANGENT`) with neutral defaults. Chain `set` to override the ones you have.
- `Mesh::set_indices` uses your own index buffer and skips vertex deduplication. `Mesh::clear_indices` returns to automatic indices.
- Shader inputs match mesh attributes by name first and by location second. Matching by location first sent attributes to the wrong inputs when vertex and instance locations overlapped.

### Textures

- `TextureMipChain` becomes `Mipmap`. `prepare` becomes `build`, `base_size` becomes `size`, and `level_count` becomes `count`; `format` and `levels` keep their names.
- The API docs gain a `texture/` group that holds `Texture` and `Mipmap`. `core/` keeps `Renderer`, `Shader`, and `Pass`.

## 0.11.1: Embedded shader registry by default

A patch release that fixes the Linux PyPI publish: 0.11.0 reached crates.io, npm, the Swift xcframework, and the Android AAR, but its PyPI wheels did not. The fix settles a design question too: a graphics library should not pull a TLS stack into every consumer's dependency tree.

### Defaults

- **The whole public shader library (about 86 KB of WGSL across 233 files) is embedded by default** on every native build. `Shader::new("sdf2d/circle")` resolves from the binary, with no network. Slim it down with `default-features = false` if size matters.
- **Registry URLs resolve from the embedded library.** A URL of the form `<registry-base>/<category>/<name>.wgsl` (default base `https://fragmentcolor.org/shaders/`) counts as a registry URL and resolves locally on native. So `Shader::new("https://fragmentcolor.org/shaders/sdf2d/circle.wgsl")` and `Shader::new("sdf2d/circle")` give the same result, and the longer URL form keeps working in docs and quickstart examples on every platform.
- **The web build (`build_web`) leaves the embedded library out** through `--no-default-features`. Slugs and registry URLs resolve with the browser's `fetch()` against the live registry, which keeps the wasm bundle small.
- **`network` is a new Cargo feature, off by default on every native target.** With it on, `ureq` builds with `native-tls`, so URLs outside the registry (`https://example.com/foo.wgsl`, and so on) and `Renderer::create_texture(url)` fetch over the system's TLS stack (OpenSSL on Linux, Schannel on Windows, Secure Transport on macOS). With it off, those calls return `NetworkError::feature_disabled()`, whose message says to rebuild with `--features network`.
- **The API does not change.** `Shader::fetch` and `Renderer::create_texture` accept the same inputs on every binding. Slugs, registry URLs, file paths, and raw source work everywhere; only URLs outside the registry depend on how the binary was compiled.

### Internal

- `crate::net::NetworkError` replaces direct `ureq::Error` references in `FragmentColorError::NetworkRequest`, `RendererError::NetworkRequestError`, and `ShaderError::RequestError`. With the feature on, `From<ureq::Error>` keeps `?` working at existing call sites.
- `ureq` is an optional dependency behind the `network` feature. Without the feature, `ring`, `rustls`, and `openssl-sys` leave the default dependency tree, and PyPI wheels build on every Linux architecture.

### CI

- `.github/workflows/publish_py.yml` is regenerated with maturin 1.13.1. It picks up newer action versions (`actions/checkout@v6`, `setup-python@v6`, `upload-artifact@v6`, `download-artifact@v7`, `attest-build-provenance@v3`), drops the Node.js 20 deprecation warnings, publishes with `uv publish`, builds wheels on every pull request so cross-compile breakage shows before a release, and adds a Windows ARM64 target.

### Metadata

- The PyPI development status moves from `2 - Pre-Alpha` to `3 - Alpha`. Five language bindings ship, and the API is settling, with changes still expected before 1.0.

### Migration

Most call sites need no changes. Registry URLs (`https://fragmentcolor.org/shaders/<category>/<name>.wgsl`) resolve from the embedded library on native, with no network and no code changes.

For URLs outside the registry on native:

- **If a registry slug or registry URL works for you,** use it. It works offline on every platform.
- **If you need an arbitrary URL on native,** build with `--features network` (`cargo add fragmentcolor --features network`, or rebuild the Python wheel with `maturin build --features network`).
- **The web binding is unchanged.** `Shader.fetch(url)` keeps working through `fetch()` in the browser for any URL.

## 0.11.0: Swift and Kotlin

The first release with Swift and Kotlin bindings, built with [uniffi](https://github.com/mozilla/uniffi-rs). Struct names match the Rust core (`Renderer`, `Shader`, `Pass`, `Size`, `WindowTarget`, `TextureTarget`, `Texture`, `SamplerOptions`, `CompareFunction`), so the API reads the same on every platform. The release also composes shaders from the registry, loads KTX2 textures, moves texture work off the main thread, and upgrades to wgpu 29.

### Swift and Kotlin

- On iOS, `Renderer.createTarget(layer:)` builds a `WindowTarget` from a `CAMetalLayer`, through `Renderer::create_target_ios(metal_layer_ptr: u64)`.
- On Android, `Renderer.createTarget(surface:)` builds one from an `android.view.Surface`, through a JNI entry point, since uniffi cannot pass a `JNIEnv*`.
- `createTextureTarget`, `render`, `Shader(source:)`, and `Texture.setSamplerOptions(...)` work on both, with `SamplerOptions` and `CompareFunction` exported as uniffi types. `render` takes a shader, a pass, a mesh, or a list of passes, and a window or texture target.
- `createExternalTexture(sourcePtr)` takes a `CVPixelBuffer` or `SurfaceTexture` pointer. Like every platform's implementation, it returns "not implemented yet".

### Packaging and CI

- A root `Package.swift` lets Swift Package Manager depend on the repository URL (`from: "0.11.0"`). It downloads `fragmentcolor.xcframework.zip` from the GitHub Release and checks its SHA-256.
- The Kotlin AAR ships as a GitHub Release asset.
- `build_ios` builds the xcframework for `aarch64-apple-ios` and the simulator, and `build_android` builds all four Android ABIs with `cargo-ndk`.
- New workflows: `healthcheck_ios.yml` (Xcode on macos-14 with an iPhone simulator), `healthcheck_android.yml` (an Android emulator on ubuntu-latest with KVM), `publish_swift.yml`, and `publish_android.yml`. `post_publish_update.yml` pins `Package.swift` to the released checksum.
- The build adds `uniffi` 0.29 on non-wasm targets, with a `uniffi-bindgen` binary and a `uniffi.toml`. iOS adds `objc2-foundation` and `objc2-quartz-core`, and Android adds `jni`, `jni_fn`, `ndk-sys`, and `raw-window-handle`.

### Generated examples and docs

- The build transpiles every `docs/api` Rust example to Swift and Kotlin, and the iOS and Android healthchecks compile them: `platforms/swift/healthcheck/GeneratedExamples.swift` and `platforms/kotlin/fragmentcolor/src/androidTest/java/org/fragmentcolor/GeneratedExamples.kt`. They compile the examples without running them.
- The transpilers translate more Rust idioms for every target language: method chains split over several lines, numeric suffixes (`64u32` becomes `64`), unary dereferences, array-repeat literals such as `[0u8; 256]`, bare raw-string assignments, single-quoted strings in Swift and Kotlin, and Kotlin `arrayOf(...)` literals. The generated Swift parses with no errors.
- The `Pass::add_depth_target` page explains that attaching a depth target turns on depth testing and depth writes, and that a pass without one draws in submission order.

### Shader composition

- `Shader::new` accepts a list. Each part is WGSL or GLSL source, a registry slug such as `"sdf2d/circle"`, an `https://` URL, or a local path. Parts resolve, deduplicate by content, and join in order before naga validates them. Calls with one string keep working.
- `Shader::set_registry(base_url)` changes where slugs resolve. The default is `https://fragmentcolor.org/shaders/`.
- GLSL works only as a single part.
- JavaScript: `new Shader(input)` takes a string or a list, and `await Shader.fetch(input)` resolves URLs and slugs. Python: `Shader(input)` takes a string or a list. Swift and Kotlin: `Shader.new(source)` and `Shader.compose(parts)`.
- Behavior change: a single-line string shaped like `category/name` resolves as a registry slug instead of parsing as WGSL.

### Textures

- `Renderer::create_texture(input)` and `Renderer::create_storage_texture(input)` are the only ways in, with an optional options argument in JavaScript and Python. `TextureInput` pairs a `TextureData` source with `TextureOptions` (size, format, sampler, mipmaps, usage). Swift and Kotlin pass a `TextureInputMobile` and a `TextureOptions` record. A storage texture can start from tightly packed bytes, with no row padding.
- On native targets, decoding, mipmap generation, and uploads run on a background worker, so `create_texture` no longer blocks the calling thread. The web build runs them inline.
- `TextureMipChain::prepare(input)` builds a mip chain on the CPU ahead of time, on every binding, and `create_texture` takes the chain.
- Source images get a full mipmap chain, and the default linear sampler filters between mip levels, which stops the shimmer on detailed textures seen from afar. `TextureOptions.mipmaps` (default `true`) skips it.
- `TextureOptions.format` applies to every input, so an RGBA PNG can load as linear `Rgba8Unorm` for a normal map.
- Images decode into the layout of their target format, so 16-bit PNGs keep their precision, and a 16-bit PNG loaded by path no longer has garbled rows. `TextureFormat` gains `R16Unorm`, `Rg16Unorm`, and `Rgba16Float`. JavaScript code that passes format numbers should re-read them, since the numbering shifted.
- `Rgba16Float` is filterable and storage-writable in core WebGPU, which suits simulations that lose precision in 8-bit storage.
- KTX2 containers load through `TextureData::Ktx2Bytes`, `Ktx2Path`, and `Ktx2Url`, parsed in pure Rust. The file's format and mip chain are used as they are: RGBA8 and BGRA8 (UNORM and sRGB), R8, Rg8, R16, Rg16, and Rgba16 UNORM, RGBA16F, BC1 to BC7, ETC2, and ASTC 4×4 and 8×8. The device requests BC, ETC2, and ASTC support where the adapter has it, and an unsupported format fails with a clear error.
- The device also requests `TEXTURE_FORMAT_16BIT_NORM` and `FLOAT32_FILTERABLE` where available. Without them, a 16-bit norm texture fails at creation with `TextureError::UnsupportedFormatForUsage`, where it used to fail on every frame.
- GPU validation errors from bind group and view creation return as `RendererError::ValidationError { label, message }`.

### Compute

- `Renderer::read_texture(id)` and `Texture::get_image()` return a texture's first mip level as tightly packed bytes in its own format, so a storage texture no longer needs a trip through a `TextureTarget` to be inspected.
- Textures that a shader reads only through `textureLoad` bind as non-filterable, so `Rgba32Float` works as a sampled source without `FLOAT32_FILTERABLE`.

### Fixed

- Sampled textures and samplers are visible to compute shaders. Compute pipelines that sampled a regular texture used to fail to build.
- `texture_storage_2d<..., read_write>` binds as read-write. It was bound read-only, so every `textureStore` failed validation.
- `Texture::get_image` no longer deadlocks on native.
- On Apple GPUs, two compute passes in a row run as separate submissions, so the second sees the storage-texture writes of the first. It used to read zeros. No opt-in is needed.

### Breaking changes

- `Frame` is removed. `Renderer::render` takes a `Pass` or any list of passes, and `Pass::require()` builds dependency graphs. Replace `frame.add_pass(&a); frame.add_pass(&b); renderer.render(&frame, &target);` with `renderer.render(&vec![a, b], &target);`, or `renderer.render([a, b], target)` in Python and JavaScript.
- `Renderer::create_external_texture_from_html_video` becomes `Renderer::create_external_texture`, now on every binding with a source type per platform. Every implementation is a stub, so its page stays off the website.
- Method names follow one rule: one verb, or at most three words. `Pass::add_mesh_to_shader` is gone; call `shader.add_mesh(mesh)`. `App::on_event_kind`, `on_window_event_kind`, and `on_device_event_kind` become `on_event`, `on_window_event`, and `on_device_event`, and the variants without a kind are gone.
- `Target` gains an async `get_image()`, which replaces `TextureTarget::get_image_async`. `WindowTarget::get_image` returns an empty vector.
- `create_texture_with`, `create_texture_with_size`, and `create_texture_with_format` fold into `create_texture`, which takes the options inside its input.

### Dependencies

- `wgpu` and `naga` move from 27.0.1 to 29.0.1, with no change to FragmentColor's API. `fragmentcolor::SurfaceError` replaces `wgpu::SurfaceError`, which wgpu removed, with the same variants. WGSL `var<push_constant>` keeps working: FragmentColor rewrites it to `var<immediate>`, the only form naga's WGSL front end accepts now.

### Known issues

- On Apple GPUs, a render pass that samples a texture written by a compute pass in the same command buffer can read zeros. Render the two passes with separate `render` calls.
- Some generated Swift and Kotlin examples fail to type-check: those that create a headless window, call `Shader::default()` or `Shader::from_mesh()` (not exported to Swift and Kotlin), or pass `[width, height]` where the uniffi signature takes two integers.
- Generated examples for deleted docs pages stay on disk under `platforms/`.

## 0.10.11: Texture writes and HTML video textures

### Added

- `Texture::id`, `Texture::write`, and `Texture::write_with`.
- `Renderer::update_texture`, `Renderer::update_texture_with`, and `Renderer::unregister_texture`.
- `TextureWriteOptions` sets the upload origin, size, bytes per row, and rows per image.
- Web: `Renderer::create_external_texture_from_html_video` samples an HTML video through `texture_external`.

### Python and RenderCanvas

- Works with RenderCanvas versions that dropped string-based `get_context("fragmentcolor")` integrations. `Renderer::create_target` reads the screen's present info directly, creates the surface from it, and reuses the cached `RenderCanvasTarget`.

### Docs and generation

- Docs and generated JavaScript and Python examples for the texture-write APIs.
- Override snippets per language where the generic Rust conversion falls short.

## 0.10.10: Web glue guard and ArrayBuffer fixes

### Web

- `build_web` patches the generated wasm-bindgen glue: when the `Uint8Array(ArrayBuffer)` constructor meets a detached buffer, it falls back to `new Uint8Array(wasm.memory.buffer)`, which avoids crashes in long sessions.
- `TextureInput` from JavaScript treats an `ArrayBuffer` with `byte_length() == 0` as detached and empty, and returns no bytes instead of throwing.
- `ImageData` and canvas reads copy through `ImageData.data().0`, which replaces an incorrect `copy_to()` on clamped data.

### Website and tooling

- The hero shader component is simpler, with its per-frame instrumentation removed.
- `run_docs`, `astro.config.mjs`, and the lockfiles for the site and examples are updated.

## 0.10.9: Stable class branding in minified JavaScript

### Fixed

- Each type carries a stable kind brand, so minified JavaScript builds still recognize FragmentColor objects. Types register with `crate::impl_fc_kind!(TypeName, "TypeName")`, and the crate exports `fc_kind` and `FcKind`.

## 0.10.8: Uniforms that never block, typed errors, and a web gallery

### API changes

- `RendererError` gains `MsaaViewMissing` and `DepthSampleCountMismatch`, and `InitializationError` gains `AdapterNotSet`.
- `ShaderError` gains `Busy`. `set()` no longer blocks: it queues updates, and the last one wins. Read methods may return `Busy` briefly under contention.

### Internals

- Uniform updates queue without blocking, and the renderer applies them before binding.
- A `Pass` takes its kind (render or compute) from its first shader.
- The web build grows linear memory by 64 MiB up front to avoid `memory.grow` stalls mid-frame.

### Fixed

- JavaScript: the npm package ships branded prototypes, which fixes "Invalid target type in render" on the website.
- The web gallery and healthcheck initialize WebAssembly with `init({ module_or_path })`.

### Website

- A visual gallery at `/gallery` replaces the old healthcheck pages, and `run_web` opens it by default.
- The homepage gains the hero shader. Astro points at the local package directory so subpath imports resolve.

### Examples

- Rust: the `swirl` shader moves to `examples/rust/examples/shaders/swirl.wgsl`, loads by path, and uses top-level `draw` and `resize`.
- Web: simpler pass dependencies and the `createTextureTarget()` API.

## 0.10.7: Docs pipeline, website, API completeness, and release flow

The largest release so far, shipped as a patch. Most of these features were planned for later releases and landed early to round out the API before the iOS and Android work.

### Geometry and instancing

- Several meshes per pass, each with its own draw call and bind group updates, so meshes in one pass can use different textures.
- Shaders own their meshes. `Shader.add_mesh` checks compatibility on attach against the `@location` inputs that naga reflects from the source, and `Pass.add_mesh_to_shader` attaches through a pass.
- Meshes group by shader, with one pipeline per shader in a pass.
- `Mesh` and `Vertex` build custom shapes, and `Quad` is the first built-in shape.

### Shaders

- Every way to get data to the GPU: vertex and index buffers, storage buffers and their arrays, uniforms and their arrays, textures, storage textures, samplers, and push constants.
- `shader.set("key", texture)` binds a texture in Rust, JavaScript, and Python, with texture and sampler bindings detected from the shader.
- `set("ssbo.*")` writes storage buffer fields at the offsets naga reports, uploaded on the next frame.
- Array elements are addressable by index in storage buffers and uniforms, nested structs and arrays included.
- Push constants run natively for a single root, and fall back to a uniform buffer on the web, over the size limit, or with several roots.
- One fetch helper for native and the web loads `Shader.fetch` and texture URLs.

### Textures and storage

- A public `Texture` handle with a `TextureId`, registered with the renderer.
- `TextureMeta` carries a texture's id plus the dimension, array flag, and class that naga reflects.
- Storage buffers bind as read-only or read-write from their access flags and upload their CPU copy each frame.
- `TextureInput` (bytes, a path, or a clone of a texture) and `TextureOptions` (size, format, sampler), with a `TextureFormat` independent of wgpu.
- `create_texture(input)`, `create_texture_from_file(path)`, and `create_texture_with(input, options)`, plus `create_texture_with_size`, `create_texture_with_format`, `create_2d_texture`, `create_3d_texture`, `create_storage_texture`, and `create_depth_texture`. Web: `createTexture` takes a `Uint8Array`, a URL, or a query selector. Python: `create_texture` takes bytes, a path, or a NumPy array.
- Error types per module replace every `Box<dyn Error>`.

### Rendering

- Surface configuration picks formats and `view_formats`, and window targets recover from failed frame acquisition, with retries centralized in the renderer.
- MSAA with resolve, on window targets and optionally on texture targets. The sample count is negotiated and stored in the render context.
- The pipeline cache keys on shader hash, format, and sample count.
- Pools for transient targets and readback buffers.

### Build system and documentation

- Unit tests for every package before each build, and a git hook that test-builds every platform before a push.
- Scripts that test, compile, and publish JavaScript, Python, and Rust, and a GitHub Actions job that builds every package on every OS.
- Docs live in `docs/api` and reach Rust through `#[lsp_doc]`. The build checks that every object and method has a page with a `## Example` section.
- The website moves into this repository under `docs/website` and is generated from `docs/api`, with JavaScript and Python examples taken from annotated healthcheck scripts.
- After a tag publishes to npm and PyPI, a workflow updates the website and the JavaScript example to the new version.
- Feature parity across languages, checked at build time, with every public item linked to its `docs/api` page.
- API links point at <https://fragmentcolor.org>. Docs examples share one style: an async wrapper with pollster, and no filesystem reads.
- Unused mobile code is gone: `headless()`, `render_bitmap()`, and the platform `FragmentColor` wrappers.

### Platforms

- Scaffolding for iOS and Android, with no generated bindings: `new_ios`, `create_target_ios`, `create_texture_target_ios`, and `render_ios`, the Android equivalents, and the `IosTarget`, `IosTextureTarget`, `AndroidTarget`, and `AndroidTextureTarget` types.

## 0.10.6: JavaScript support

Not published: the build was unstable.

- JavaScript support, published to npm
- Constructors no longer return tuples
- A lazily loaded `Renderer` with a simpler API
- A script that bumps the version
- wgpu and other dependencies updated

## 0.10.5: Python on Windows and Linux

- Python works on Windows and Linux
- Build artifacts are generated and published to PyPI automatically

## 0.10.4: Python import fix

- The PyPI package imports correctly
- `Pass` and `Frame` fixes
- Missing public API methods added

## 0.10.3: Rust 2024 edition

- The crate moves to the Rust 2024 edition
- Small documentation fixes

## 0.10.2: Python support

- A first Python implementation, published to PyPI

## 0.10.1: Cleanup and bug fixes

- A simpler internal shader representation
- A `BufferPool` for uniform buffers
- Runtime errors return instead of panicking
- Uniform getters and setters fixed
- `Renderer::render` takes two arguments: a renderable and a target
- The renderer accepts a `Shader`, a `Pass`, or a `Frame`
- A simpler `Target` interface for the common single-target case
- Helper functions that initialize each platform
- Less boilerplate in the Rust demos

## 0.10.0: The basic API

- `Renderer`, `Shader` with a generic `set()`, `Pass` (render and compute), `Frame`, and `Target`
- Experimental GLSL support

## Before 0.10

Versions up to 0.9.0 were discarded. 0.10.0 is a rewrite from scratch, begun in January 2025.
