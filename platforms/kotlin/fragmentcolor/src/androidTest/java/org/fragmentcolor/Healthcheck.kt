package org.fragmentcolor

import androidx.test.ext.junit.runners.AndroidJUnit4
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlinx.coroutines.runBlocking
import kotlin.math.abs
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs
import kotlin.test.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

// Mirrors platforms/python/healthcheck.py against the Android binding.
// Run via `./fc healthcheck android` on a connected emulator with a working
// Vulkan / GLES driver (API 28+).
//
// DOC: This file is the source of truth for Kotlin code snippets shown
// on fragmentcolor.org. Examples between `// DOC: <Object>.<method> (begin)`
// and `// DOC: (end)` markers get extracted at build time and spliced
// into the generated MDX pages.
@RunWith(AndroidJUnit4::class)
class Healthcheck : ExampleCase() {
    @Test
    fun headlessRenderSmoke() = runBlocking {
        runHeadlessRenderSmoke()
    }

    // A pipeline the GPU refuses throws FragmentColorException.Device, which carries
    // the step's label and the device's own detail beside its kind. An error scope
    // catches it, so the GPU error log stays empty. Its name is the class Python raises, and its message
    // and toString() carry the full text.
    @Test
    fun refusedPipelineThrowsDevice() = runBlocking {
        val renderer = Renderer()
        val target = renderer.createTextureTarget(listOf(8u, 8u))
        // The fragment stage reads @location(0), which the vertex stage never writes.
        val unfed = Shader(
            """
            struct VOut { @builtin(position) pos: vec4<f32> };
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return VOut(vec4f(p[i], 0., 1.));
            }
            @fragment fn fs_main(@location(0) tint: vec4<f32>) -> @location(0) vec4<f32> { return tint; }
            """.trimIndent()
        )
        val error = assertFailsWith<FragmentColorException.Device> { renderer.render(unfed, target) }
        assertEquals(ErrorKind.VALIDATION, error.kind)
        assertEquals("render pipeline", error.label)
        assertTrue(error.detail.isNotEmpty(), "Device detail is empty")
        assertEquals("DeviceError", error.name)
        assertEquals("Device error (validation) in 'render pipeline': ${error.detail}", error.message)
        assertEquals(error.message, error.toString())
    }

    // A hidden window's frame throws FragmentColorException.OccludedSurface, named after
    // the class Python raises, whose message and toString() are its text. An emulator
    // can't hide a texture target, so the case is built here.
    @Test
    fun occludedDescribesFrame() {
        val text = "Surface error: failed to acquire frame: surface is occluded"
        val occluded = FragmentColorException.OccludedSurface(text)
        assertEquals("OccludedSurfaceError", occluded.name)
        assertEquals(text, occluded.message)
        assertEquals(text, occluded.toString())
    }

    // A size with layers reaches the check the other languages run: a texture
    // target has one layer, so a depth of 2 throws.
    @Test
    fun textureTargetRefusesLayers() = runBlocking {
        val renderer = Renderer()
        assertFailsWith<FragmentColorException> { renderer.createTextureTarget(listOf(8u, 8u, 2u)) }
        Unit
    }

    // render refuses a pass that samples its own target, and a target another
    // Renderer created, before any GPU work. The foreign target stopped the app inside wgpu.
    @Test
    fun passChecksThrow() = runBlocking {
        val renderer = Renderer()
        val target = renderer.createTextureTarget(listOf(8u, 8u))
        val feedback = Shader(
            """
            @group(0) @binding(0) var source: texture_2d<f32>;
            @group(0) @binding(1) var soft: sampler;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
              return textureSample(source, soft, pos.xy / 8.0);
            }
            """.trimIndent()
        )
        feedback.set("source", target.texture())
        val conflict = assertFailsWith<FragmentColorException.Other> { renderer.render(feedback, target) }
        assertTrue(conflict.message.contains("Texture conflict"), conflict.message)

        val solid = Shader(
            """
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4f(1., 0., 0., 1.); }
            """.trimIndent()
        )
        val foreign = Renderer().createTextureTarget(listOf(8u, 8u))
        val owner = assertFailsWith<FragmentColorException.Other> { renderer.render(solid, foreign) }
        assertTrue(owner.message.contains("another Renderer"), owner.message)
        renderer.render(solid, target)
    }

    // A render runs each pass once, after the passes it requires, from a list, a Scene
    // or the pass itself, as in every other binding. Each pass counts its runs in storage.
    @Test
    fun requiredPassesRunOnce() = runBlocking {
        val renderer = Renderer()
        val target = renderer.createTextureTarget(listOf(1u, 1u))
        fun counter(name: String) = Shader(
            """
            @group(0) @binding(0) var<storage, read_write> $name: array<u32, 1>;
            @compute @workgroup_size(1)
            fn cs_main() { $name[0] += 1u; }
            """.trimIndent()
        )
        val firstCount = counter("first_runs")
        val secondCount = counter("second_runs")
        val first = Pass.fromShader("first", firstCount)
        val second = Pass.fromShader("second", secondCount)
        second.require(first)
        val scene = Scene()
        scene.addPass(first)
        scene.addPass(second)
        suspend fun runs(): List<Int> {
            val word = { bytes: ByteArray ->
                java.nio.ByteBuffer.wrap(bytes, 0, 4).order(java.nio.ByteOrder.LITTLE_ENDIAN).int
            }
            val firstBytes = renderer.readStorage(firstCount, "first_runs")
            val secondBytes = renderer.readStorage(secondCount, "second_runs")
            return listOf(word(firstBytes), word(secondBytes))
        }

        renderer.render(listOf(first, second), target)
        assertEquals(listOf(1, 1), runs(), "a list")
        renderer.render(scene, target)
        assertEquals(listOf(2, 2), runs(), "a scene")
        renderer.render(listOf(second), target)
        assertEquals(listOf(3, 3), runs(), "a list without first")
        renderer.render(second, target)
        assertEquals(listOf(4, 4), runs(), "a pass")
    }

    // One shader draws meshes with other layouts, and a second Renderer draws them too,
    // where it stopped the app inside wgpu. render refuses indices past the vertices,
    // and addMesh a vertex property named position.
    @Test
    fun meshChecks() = runBlocking {
        val source = """
            struct VOut { @builtin(position) pos: vec4<f32>, @location(0) color: vec4<f32> };
            @vertex fn vs_main(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>) -> VOut {
              return VOut(vec4f(position, 0., 1.), color);
            }
            @fragment fn fs_main(v: VOut) -> @location(0) vec4<f32> { return v.color; }
            """.trimIndent()
        val corners = listOf(listOf(-1f, -1f), listOf(3f, -1f), listOf(-1f, 3f))
        val shader = Shader(source)
        val painted = Mesh()
        for (corner in corners) {
            painted.addVertex(Vertex(corner).set("color", listOf(1.0, 0.0, 0.0, 1.0)))
        }
        val tinted = Mesh()
        tinted.addVertices(corners)
        tinted.addInstance(mapOf("color" to listOf(0.0, 0.0, 1.0, 1.0)))
        shader.addMesh(painted)
        shader.addMesh(tinted)

        val renderer = Renderer()
        val target = renderer.createTextureTarget(listOf(8u, 8u))
        renderer.render(shader, target)
        val second = Renderer()
        second.render(shader, second.createTextureTarget(listOf(8u, 8u)))

        painted.setIndices(listOf(0u, 1u, 5u))
        val past = assertFailsWith<FragmentColorException.Other> { renderer.render(shader, target) }
        assertTrue(past.message.contains("points past the last of 3 vertices"), past.message)
        painted.setIndices(listOf(0u, 1u, 2u))
        renderer.render(shader, target)

        val named = Mesh()
        for (corner in corners) {
            named.addVertex(Vertex(corner).set("position", listOf(5.0, 5.0)).set("color", listOf(1.0, 1.0, 1.0, 1.0)))
        }
        val error = assertFailsWith<FragmentColorException> { Shader(source).addMesh(named) }
        assertTrue(error.message.orEmpty().contains("property named 'position'"), error.message)
        assertFailsWith<FragmentColorException> { Shader.fromMesh(Mesh()) }
        assertFailsWith<FragmentColorException> { Shader.fromMesh(named) }

        // No device takes 65 vertex attributes, so an input at @location(64) is past every limit.
        val far = Shader(
            """
            @vertex fn vs_main(@location(0) position: vec2<f32>, @location(64) extra: f32) -> @builtin(position) vec4<f32> { return vec4<f32>(position * extra, 0.0, 1.0); }
            @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }
            """.trimIndent()
        )
        val reaching = Mesh()
        for (corner in corners) {
            reaching.addVertex(Vertex(corner).set("extra", 1.0))
        }
        far.addMesh(reaching)
        val limit = assertFailsWith<FragmentColorException.Limit> { renderer.render(far, target) }
        assertEquals("max_vertex_attributes", limit.limit)
        assertEquals(65uL, limit.value)
    }

    // render refuses a shader the device can't run before any GPU work, with a case
    // that names the kind of refusal and carries its fields.
    @Test
    fun shaderRefusalsThrowTypedCases() = runBlocking {
        val renderer = Renderer()
        val target = renderer.createTextureTarget(listOf(8u, 8u))
        val far = Shader(
            """
            @group(100) @binding(0) var<uniform> tint: vec4<f32>;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main() -> @location(0) vec4<f32> { return tint; }
            """.trimIndent()
        )
        val limit = assertFailsWith<FragmentColorException.Limit> { renderer.render(far, target) }
        assertEquals("max_bind_groups", limit.limit)
        assertEquals(101uL, limit.value)
        assertTrue(limit.max < 101uL && limit.item.startsWith("'tint'"), limit.toString())
        val storage = Shader(
            """
            @group(0) @binding(0) var img: texture_storage_2d<bgra8unorm, write>;
            @compute @workgroup_size(1) fn cs_main() { textureStore(img, vec2<i32>(0), vec4<f32>(1.0)); }
            """.trimIndent()
        )
        val feature = assertFailsWith<FragmentColorException.Feature> { renderer.render(storage, target) }
        assertEquals("'img' at @group(0) @binding(0)", feature.item)
        assertEquals("WriteOnly storage access to Bgra8Unorm", feature.feature)
        val unset = Shader(
            """
            @group(0) @binding(0) var source: texture_2d<f32>;
            @group(0) @binding(1) var soft: sampler;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
              return textureSample(source, soft, pos.xy / 8.0);
            }
            """.trimIndent()
        )
        val binding = assertFailsWith<FragmentColorException.Binding> { renderer.render(unset, target) }
        assertEquals("source", binding.uniform)
        assertEquals("a texture", binding.expected)
        assertEquals("none, since it was never set", binding.found)
        val lone = Shader("@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }")
        val entry = assertFailsWith<FragmentColorException.Entry> { renderer.render(lone, target) }
        assertEquals("@vertex", entry.stage)
    }

    // Android's Vulkan and GLES have no EXTERNAL_TEXTURE, so render refuses a texture_external
    // slot before any GPU work, with a case that names the slot and the feature.
    @Test
    fun externalTexturesNeedTheFeature() = runBlocking {
        val renderer = Renderer()
        val target = renderer.createTextureTarget(listOf(2u, 2u))
        val shader = Shader(
            """
            @group(0) @binding(0) var video: texture_external;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
              return textureLoad(video, vec2<u32>(pos.xy));
            }
            """.trimIndent()
        )
        shader.set("video", renderer.createTexture(ByteArray(2 * 2 * 4), listOf(2u, 2u)))
        val feature = assertFailsWith<FragmentColorException.Feature> { renderer.render(shader, target) }
        assertEquals("'video' at @group(0) @binding(0)", feature.item)
        assertEquals("EXTERNAL_TEXTURE", feature.feature)
    }

    // A region or viewport with a side of 0, or a far edge past UInt.MAX_VALUE,
    // throws instead of shrinking, and a clear color is a list of floats or doubles.
    @Test
    fun regionsAndViewportsThrow() {
        val pass = Pass("regions")
        assertFailsWith<FragmentColorException> { ScreenRegion(listOf(0u, 0u), listOf(0u, 4u)) }
        assertFailsWith<FragmentColorException> { ScreenRegion(listOf(UInt.MAX_VALUE, 0u), listOf(5u, 5u)) }
        assertFailsWith<FragmentColorException> { pass.setViewport(listOf(4u, 0u)) }
        assertFailsWith<FragmentColorException> { pass.setViewport(listOf(1u, 2u, 3u)) }
        // A region whose max lies before its min throws, never swapped back.
        val reversed = ScreenRegion(minX = 8u, minY = 0u, maxX = 2u, maxY = 4u)
        assertFailsWith<FragmentColorException> { pass.setViewport(reversed) }
        assertFailsWith<FragmentColorException> { TextureRegion.from(reversed) }
        pass.setViewport(listOf(0u, 0u, 4u, 4u))
        // An origin and a size as two pairs, as Rust's ((x, y), (w, h)) reads them.
        pass.setViewport(listOf(listOf(8u, 0u), listOf(2u, 4u)))
        assertFailsWith<FragmentColorException> { pass.setViewport(listOf(listOf(0u, 0u), listOf(0u, 4u))) }
        assertFailsWith<FragmentColorException> { pass.setViewport(listOf(listOf(0u, 0u))) }
        pass.setClearColor(floatArrayOf(0.1f, 0.2f, 0.3f))
        pass.setClearColor(doubleArrayOf(0.1, 0.2, 0.3, 1.0))
        pass.setClearColor(listOf(0.1, 0.2, 0.3))
    }

    // A color or vector item that is NaN, an infinity or past the Float range
    // throws, and the message names the call, as in every binding.
    @Test
    fun floatVectorsRefuseNonFiniteNumbers() {
        val material = PbrMaterial()
        val cases: List<Pair<String, () -> Unit>> = listOf(
            "Light.point: position" to { Light.point(doubleArrayOf(1e39, 0.0, 0.0), doubleArrayOf(1.0, 1.0, 1.0)) },
            "Light.point: position" to { Light.point(listOf(Float.NaN, 0f, 0f), listOf(1f, 1f, 1f)) },
            "Light.setColor" to { Light.point(listOf(0f, 1f, 0f), listOf(1f, 1f, 1f)).setColor(listOf(Double.POSITIVE_INFINITY, 0.0, 0.0)) },
            "Pass.setClearColor" to { Pass("p").setClearColor(doubleArrayOf(0.0, -1e39, 0.0)) },
            "Pass.setClearColor" to { Pass("p").setClearColor(floatArrayOf(Float.NaN, 0f, 0f)) },
            "Scene.ambient" to { Scene().ambient(listOf(Float.POSITIVE_INFINITY, 0f, 0f)) },
            "Model.translate" to { Model(Mesh(), material).translate(doubleArrayOf(0.0, Double.NaN, 0.0)) },
            "Model.rotate: axis" to { Model(Mesh(), material).rotate(floatArrayOf(0f, Float.POSITIVE_INFINITY, 0f), 1f) },
            "Camera.lookAt: up" to {
                Camera.perspective(1f, 1f, 0.1f, 100f).lookAt(listOf(0.0, 0.0, 5.0), listOf(0.0, 0.0, 0.0), listOf(0.0, 1e39, 0.0))
            },
            "PbrMaterial.baseColor" to { material.baseColor(listOf(1f, 1f, Float.NaN, 1f)) },
            "PbrMaterial.uvTransform: offset" to { material.uvTransform(doubleArrayOf(1e39, 0.0), doubleArrayOf(1.0, 1.0), 0.0) },
            "MaterialMap.transform: scale" to {
                material.normalMap().transform(listOf(0f, 0f), listOf(Float.POSITIVE_INFINITY, 1f), 0f)
            },
            "MaterialMap.transform: scale" to {
                material.normalMap().transform(doubleArrayOf(0.0, 0.0), doubleArrayOf(1e39, 1.0), 0.0)
            },
            "PbrMaterial.metallic: value" to { material.metallic(Float.NaN) },
            "PbrMaterial.alphaCutoff: value" to { material.alphaCutoff(1e39) },
            "PbrMaterial.uvTransform: rotation" to {
                material.uvTransform(doubleArrayOf(0.0, 0.0), doubleArrayOf(1.0, 1.0), Double.POSITIVE_INFINITY)
            },
            "MaterialMap.transform: rotation" to {
                material.normalMap().transform(listOf(0f, 0f), listOf(1f, 1f), Float.NaN)
            },
            "Light.setIntensity: value" to { Light.point(listOf(0f, 1f, 0f), listOf(1f, 1f, 1f)).setIntensity(Float.NaN) },
            "Light.setIntensity: value" to { Light.point(listOf(0f, 1f, 0f), listOf(1f, 1f, 1f)).setIntensity(1e39) },
            "Light.setConeAngles: inner_radians" to {
                Light.spot(listOf(0f, 1f, 0f), listOf(0f, -1f, 0f), listOf(1f, 1f, 1f)).setConeAngles(Float.POSITIVE_INFINITY, 0.5f)
            },
            "Light.setConeAngles: outer_radians" to {
                Light.spot(listOf(0f, 1f, 0f), listOf(0f, -1f, 0f), listOf(1f, 1f, 1f)).setConeAngles(0.1, Double.NaN)
            },
            "Model.rotate: radians" to { Model(Mesh(), material).rotate(floatArrayOf(0f, 1f, 0f), Float.NaN) },
            "Model.rotate: radians" to { Model(Mesh(), material).rotate(listOf(0.0, 1.0, 0.0), 1e39) },
            "Model.setTransform: item 0" to { Model(Mesh(), material).setTransform(List(16) { if (it == 0) Float.NaN else 0f }) },
            "Model.setTransform: item 0" to { Model(Mesh(), material).setTransform(DoubleArray(16) { if (it == 0) 1e39 else 0.0 }) },
            // An axis of length 0 has no direction, which Rust refuses with its own message.
            "Model::rotate: axis has length 0" to { Model(Mesh(), material).rotate(floatArrayOf(0f, 0f, 0f), 1f) },
            // A light direction of length 0 points nowhere, and finite moves that carry a
            // transform past the f32 range are refused, each with Rust's message.
            "Light::directional: direction has length 0" to { Light.directional(listOf(0f, 0f, 0f), listOf(1f, 1f, 1f)) },
            "Model::translate would carry the transform past the f32 range" to {
                val far = Model(Mesh(), material)
                far.translate(floatArrayOf(3e38f, 0f, 0f))
                far.translate(floatArrayOf(3e38f, 0f, 0f))
            },
            "Vertex: position" to { Vertex(doubleArrayOf(1e39, 0.0, 0.0)) },
            "Vertex: position" to { Vertex(listOf(Float.NaN, 0f)) },
            "Vertex.pbr: position" to { Vertex.pbr(listOf(0.0, Double.POSITIVE_INFINITY, 0.0)) },
            "Mesh.addVertex: vertex" to { Mesh().addVertex(listOf(0.0, Double.NaN, 0.0)) },
            "Mesh.addVertex: vertex" to { Mesh().addVertex(floatArrayOf(Float.POSITIVE_INFINITY, 0f)) },
            "Mesh.addVertex: vertex: position" to { Mesh().addVertex(listOf(0f, 0f, Float.NaN), listOf(0f, 0f)) },
            "Mesh.addVertices: vertex 1" to { Mesh().addVertices(listOf(listOf(0.0, 0.0), listOf(1e39, 0.0))) },
            "Mesh.fromVertices: vertex 0" to { Mesh.fromVertices(listOf(listOf(Float.NaN, 0f))) },
            "Quad: min" to { Quad(listOf(1e39, 0.0), listOf(1.0, 1.0)) },
            "Quad: max" to { Quad(listOf(0f, 0f), listOf(Float.POSITIVE_INFINITY, 1f)) },
        )
        for ((label, call) in cases) {
            val error = assertFailsWith<FragmentColorException> { call() }
            assertTrue(error.message.orEmpty().contains(label), "$label threw ${error.message}")
        }
        // A refused setter or rotate leaves the light and the transform as they were.
        val dimmer = Light.point(listOf(0f, 1f, 0f), listOf(1f, 1f, 1f)).setIntensity(2.5f)
        assertFailsWith<FragmentColorException> { dimmer.setIntensity(Double.POSITIVE_INFINITY) }
        assertEquals(2.5f, dimmer.intensity(), "a refused setIntensity keeps the intensity")
        val turned = Model(Mesh(), material)
        turned.rotate(floatArrayOf(0f, 1f, 0f), 0.5f)
        val before = turned.transform()
        assertFailsWith<FragmentColorException> { turned.rotate(floatArrayOf(0f, 0f, 0f), 0.5f) }
        assertEquals(before, turned.transform(), "a refused rotate keeps the transform")
        // A Double item prints the way the shared Rust message prints it.
        val shown = listOf(1e39 to "1e39", -1e39 to "-1e39", Double.NaN to "NaN", Double.POSITIVE_INFINITY to "inf")
        for ((value, text) in shown) {
            val error = assertFailsWith<FragmentColorException> {
                Light.point(doubleArrayOf(value, 0.0, 0.0), doubleArrayOf(1.0, 1.0, 1.0))
            }
            assertTrue(error.toString().endsWith("got $text"), "$text printed as $error")
        }
    }

    // A vertex in parts takes 3, 2 and 4 finite numbers, as in every binding,
    // and the message names the call and the part.
    @Test
    fun vertexPartsTakeExactFloats() {
        val cases: List<Pair<String, () -> Unit>> = listOf(
            "Mesh.addVertex: vertex: position takes 3 numbers, got 2" to { Mesh().addVertex(listOf(0f, 0f), listOf(0f, 0f)) },
            "Mesh.addVertex: vertex: position takes 3 numbers, got 4" to {
                Mesh().addVertex(listOf(0.0, 0.0, 0.0, 1.0), listOf(0.0, 0.0), listOf(1.0, 1.0, 1.0, 1.0))
            },
            "Mesh.addVertex: vertex: uv takes 2 numbers, got 3" to { Mesh().addVertex(listOf(0.0, 0.0, 0.0), listOf(0.0, 0.0, 0.0)) },
            "Mesh.addVertex: vertex: uv takes 2 numbers, got 1" to {
                Mesh().addVertex(listOf(0f, 0f, 0f), listOf(0f), listOf(1f, 1f, 1f, 1f))
            },
            "Mesh.addVertex: vertex: color takes 4 numbers, got 3" to {
                Mesh().addVertex(listOf(0f, 0f, 0f), listOf(0f, 0f), listOf(1f, 1f, 1f))
            },
            "Mesh.addVertex: vertex: color takes 4 numbers, got 3" to {
                Mesh().addVertex(listOf(0.0, 0.0, 0.0), listOf(0.0, 0.0), listOf(1.0, 1.0, 1.0))
            },
            "Mesh.addVertex: vertex: uv: item 1" to { Mesh().addVertex(listOf(0.0, 0.0, 0.0), listOf(0.0, Double.NaN)) },
            "Mesh.addVertex: vertex: color: item 0" to {
                Mesh().addVertex(listOf(0f, 0f, 0f), listOf(0f, 0f), listOf(Float.POSITIVE_INFINITY, 1f, 1f, 1f))
            },
            "Mesh.addVertex: vertex: color: item 3" to {
                Mesh().addVertex(listOf(0.0, 0.0, 0.0), listOf(0.0, 0.0), listOf(1.0, 1.0, 1.0, 1e39))
            },
        )
        for ((message, call) in cases) {
            val error = assertFailsWith<FragmentColorException> { call() }
            assertTrue(error.message.orEmpty().contains(message), "expected $message, got ${error.message}")
        }
        Mesh().addVertex(listOf(0f, 0f, 0f), listOf(0f, 1f), listOf(1f, 1f, 1f, 1f))
    }

    // MaterialMap.texture takes what createTexture takes, in every bytes form,
    // and raw pixels with their size, format or options reach the upload.
    @Test
    fun materialTexturesTakeCreateTextureForms() = runBlocking {
        val renderer = Renderer()
        // A black surface lit only by its emissive map, over the whole target.
        suspend fun glow(setTexture: (PbrMaterial) -> MaterialMap): List<Int> {
            val mesh = Mesh()
            for (corner in listOf(listOf(-1f, -1f, 0f), listOf(3f, -1f, 0f), listOf(-1f, 3f, 0f))) {
                mesh.addVertex(Vertex.pbr(corner).set(Vertex.NORMAL, listOf(0f, 0f, 1f)))
            }
            val material = PbrMaterial().baseColor(listOf(0f, 0f, 0f, 1f)).emissive(listOf(1f, 1f, 1f))
            setTexture(material)
            val pass = Pass("glow")
            pass.add(Model(mesh, material))
            val target = renderer.createTextureTarget(listOf(4u, 4u))
            renderer.render(pass, target)
            return target.getImage().take(4).map { it.toInt() and 0xff }
        }
        val red = byteArrayOf(0xff.toByte(), 0, 0, 0xff.toByte())
        val redInts = listOf(255, 0, 0, 255)
        val one = Size(width = 1u, height = 1u, depth = null)
        val options = TextureOptions(size = one, format = TextureFormat.R8_UNORM)
        val chain = Mipmap.build(red, TextureFormat.RGBA8_UNORM_SRGB, listOf(1u, 1u))
        val copyable = TextureOptions(format = TextureFormat.RGBA, usage = TextureUsage.COPY_SRC.bits)
        val forms: List<Pair<String, (PbrMaterial) -> MaterialMap>> = listOf(
            "ByteArray and [w, h]" to { it.emissiveMap().texture(red, listOf(1u, 1u)) },
            "List<Int> and [w, h]" to { it.emissiveMap().texture(redInts, listOf(1u, 1u)) },
            "ByteArray and a Size" to { it.emissiveMap().texture(red, one) },
            "List<Int> and a Size" to { it.emissiveMap().texture(redInts, one) },
            "ByteArray with R8Unorm options" to { it.emissiveMap().texture(byteArrayOf(0xff.toByte()), options) },
            "List<Int> with R8Unorm options" to { it.emissiveMap().texture(listOf(255), options) },
            "a size and usage" to { it.emissiveMap().texture(red, listOf(1u, 1u), TextureUsage.COPY_SRC) },
            "a Mipmap with options" to { it.emissiveMap().texture(chain, copyable) },
        )
        for ((label, form) in forms) {
            val pixel = glow(form)
            assertTrue(pixel[0] > 200 && pixel[1] < 40 && pixel[2] < 40, "MaterialMap.texture with $label drew $pixel")
        }
        val maps: List<Pair<String, (PbrMaterial) -> MaterialMap>> = listOf(
            "baseColorMap" to { it.baseColorMap() },
            "metallicRoughnessMap" to { it.metallicRoughnessMap() },
            "normalMap" to { it.normalMap() },
            "occlusionMap" to { it.occlusionMap() },
            "emissiveMap" to { it.emissiveMap() },
        )
        for ((name, map) in maps) {
            map(PbrMaterial()).texture(red, listOf(1u, 1u))
            val error = assertFailsWith<FragmentColorException> { map(PbrMaterial()).texture(red, listOf(1u)) }
            assertTrue(error.message.orEmpty().contains("MaterialMap.texture"), "$name().texture threw ${error.message}")
        }
        val byteError = assertFailsWith<FragmentColorException> { PbrMaterial().normalMap().texture(listOf(256, 0, 0, 255), one) }
        assertTrue(byteError.message.orEmpty().contains("MaterialMap.texture"), "a byte of 256 threw ${byteError.message}")
        // 32 is outside the five TextureUsage flags, so the upload at render refuses
        // options that reach it, from bytes and from a Mipmap.
        val outside = TextureOptions(size = one, format = TextureFormat.RGBA, usage = 32u)
        val refused: List<Pair<String, (PbrMaterial) -> MaterialMap>> = listOf(
            "baseColorMap" to { it.baseColorMap().texture(red, outside) },
            "metallicRoughnessMap" to { it.metallicRoughnessMap().texture(redInts, outside) },
            "normalMap" to { it.normalMap().texture(red, outside) },
            "occlusionMap" to { it.occlusionMap().texture(redInts, outside) },
            "emissiveMap" to { it.emissiveMap().texture(chain, TextureOptions(format = TextureFormat.RGBA, usage = 32u)) },
        )
        for ((name, setter) in refused) {
            assertFailsWith<FragmentColorException>("$name().texture with usage 32") { glow(setter) }
        }
        assertEquals(one, renderer.createTexture(listOf(255), options).size())
        renderer.createTexture(red, one)
        renderer.createTexture(chain, copyable)
        val material = PbrMaterial()
        material.normalMap().texture(red, TextureFormat.RGBA8_UNORM)
        material.occlusionMap().texture(red, options)
        material.metallicRoughnessMap().texture("examples/assets/logo.png", TextureFormat.RGBA8_UNORM)
        Unit
    }

    // An empty byte list holds no image, and a Texture takes no options, so the map refuses both.
    @Test
    fun materialTexturesRefuseWhatTheyCannotUse() = runBlocking {
        val renderer = Renderer()
        val red = byteArrayOf(0xff.toByte(), 0, 0, 0xff.toByte())
        val texture = renderer.createTexture(red, Size(width = 1u, height = 1u, depth = null))
        PbrMaterial().normalMap().texture(texture)
        val empty = assertFailsWith<FragmentColorException.InvalidInput> {
            PbrMaterial().baseColorMap().texture(ByteArray(0))
        }
        assertTrue(empty.message.endsWith("it got an empty byte list"), "an empty byte list threw ${empty.message}")
        val options = TextureOptions(format = TextureFormat.RGBA8_UNORM)
        val beside = assertFailsWith<FragmentColorException.InvalidInput> {
            PbrMaterial().baseColorMap().source(TextureData.CloneOf(texture), options)
        }
        assertTrue(
            beside.message.contains("PbrMaterial::base_color_map().texture"),
            "options beside a Texture threw ${beside.message}",
        )
        Unit
    }

    // A triangle over the whole target, drawn with `model` and lit by `light`,
    // read back at the pixel (1, 1) of a 4x4 target.
    private suspend fun drawOver(model: Model, light: Light): List<Int> {
        val renderer = Renderer()
        val pass = Pass("material")
        pass.add(model)
        pass.add(light)
        val target = renderer.createTextureTarget(listOf(4u, 4u))
        renderer.render(pass, target)
        return target.getImage().drop(20).take(4).map { it.toInt() and 0xff }
    }

    private fun fullTarget(): Mesh {
        val mesh = Mesh()
        for (corner in listOf(listOf(-1f, -1f, 0f), listOf(3f, -1f, 0f), listOf(-1f, 3f, 0f))) {
            mesh.addVertex(Vertex.pbr(corner))
        }
        return mesh
    }

    // An UnlitMaterial draws its base color times its map with no lighting. A Model hands
    // the material back itself, and a Model built from what it handed back draws the same.
    @Test
    fun unlitMaterialDrawsWithNoLighting() = runBlocking {
        val material = UnlitMaterial().baseColor(listOf(1f, 1f, 0.5f, 1f)).doubleSided(true)
        material.baseColorMap().texture(byteArrayOf(0, 0xff.toByte(), 0xff.toByte(), 0xff.toByte()), listOf(1u, 1u))
        val model = Model(fullTarget(), material)
        assertIs<UnlitMaterial>(model.material())
        val again = Model(fullTarget(), model.material())
        // A Mesh is no material: a wrong type throws IllegalArgumentException, as it throws a TypeError in JS and Python.
        val refused = assertFailsWith<IllegalArgumentException> { Model(Mesh(), Mesh()) }
        assertTrue(refused.message.orEmpty().contains("Model: expected a PbrMaterial"), "a Mesh for a material threw '$refused'")
        // A black light would darken a PbrMaterial, and leaves an unlit one as it is.
        val (red, green, blue) = drawOver(again, Light.directional(listOf(0f, 0f, -1f), listOf(0f, 0f, 0f)))
        // Linear 0.5 encodes as sRGB 188 on the 8-bit target.
        assertTrue(red == 0 && green == 255 && abs(blue - 188) <= 1, "an UnlitMaterial drew [$red, $green, $blue]")
    }

    // A ToonMaterial lights in bands from the lights a PbrMaterial reads, a Model hands it
    // back itself, and it refuses 0 bands and a UV set on its ramp.
    @Test
    fun toonMaterialLightsInBands() = runBlocking {
        val material = ToonMaterial().bands(3u).doubleSided(true)
        val shader = material.shader()
        shader.set("camera.position", listOf(0f, 0f, 1f))
        shader.set("lights.ambient", listOf(0f, 0f, 0f))
        val model = Model(fullTarget(), material)
        val held = assertIs<ToonMaterial>(model.material())
        // Rays at the cosine 0.6 to the face's normal, with a color that cancels the shader's 1/pi.
        val pi = Math.PI.toFloat()
        val pixel = drawOver(model, Light.directional(listOf(-0.8f, 0f, -0.6f), listOf(pi, pi, pi)))
        // Three bands light the face at 2/3, which encodes as sRGB 213 on the 8-bit target.
        assertTrue(pixel.take(3).all { abs(it - 213) <= 2 }, "three bands drew $pixel")
        // The refusals run on the ToonMaterial the Model handed back.
        val refusals: List<Pair<String, () -> Unit>> = listOf(
            "ToonMaterial::bands" to { held.bands(0u) },
            "ToonMaterial::ramp_map().uv" to { held.rampMap().uv(0u) },
        )
        for ((label, call) in refusals) {
            val error = assertFailsWith<FragmentColorException.Material>(label) { call() }
            assertEquals("MaterialError", error.name, label)
            assertTrue(error.message.contains(label), "$label threw '$error', which doesn't name the call")
        }
    }

    // Shader.set shapes each Kotlin value to the uniform's declared WGSL type.
    // Setting and reading uniforms touches no GPU, so this runs on any emulator.
    // A transform reads back as four columns of four, and a nested matrix
    // of any other shape throws and names the column.
    @Test
    fun matricesAreColumns() {
        val model = Model(Mesh(), PbrMaterial())
        model.setTransform(listOf(listOf(2f, 0f, 0f, 0f), listOf(0f, 2f, 0f, 0f), listOf(0f, 0f, 2f, 0f), listOf(3f, 0f, 0f, 1f)))
        val columns = model.transform()
        assertEquals(4, columns.size)
        assertEquals(listOf(3f, 0f, 0f, 1f), columns[3])
        val camera = Camera.perspective(1f, 1f, 0.1f, 100f).lookAt(listOf(0f, 0f, 5f), listOf(0f, 0f, 0f), listOf(0f, 1f, 0f))
        assertEquals(listOf(4, 4, 4, 4), camera.viewProj().map { it.size })
        val shapes = listOf(
            listOf(listOf(1f, 0f, 0f, 0f), listOf(0f, 1f, 0f, 0f), listOf(0f, 0f, 1f, 0f)),
            listOf(listOf(1f, 0f, 0f, 0f), listOf(0f, 1f, 0f), listOf(0f, 0f, 1f, 0f), listOf(0f, 0f, 0f, 1f)),
        )
        for (shape in shapes) {
            val error = assertFailsWith<FragmentColorException.InvalidInput> { model.setTransform(shape) }
            assertTrue(error.message.startsWith("Model.setTransform"), error.message)
        }
        assertFailsWith<FragmentColorException> {
            model.setTransform(listOf(listOf(1.0, 0.0, 0.0, 0.0), listOf(0.0, 1.0, 0.0, 0.0), listOf(0.0, 0.0, Double.NaN, 0.0), listOf(0.0, 0.0, 0.0, 1.0)))
        }
        assertEquals(listOf(3f, 0f, 0f, 1f), model.transform()[3])
    }

    // Light.kind returns a LightKind, and Mipmap.size a Size, as in Rust.
    @Test
    fun kindsAndSizesAreTyped() {
        assertEquals(LightKind.DIRECTIONAL, Light.directional(listOf(0f, -1f, 0f), listOf(1f, 1f, 1f)).kind())
        assertEquals(LightKind.POINT, Light.point(listOf(0f, 1f, 0f), listOf(1f, 1f, 1f)).kind())
        assertEquals(LightKind.SPOT, Light.spot(listOf(0f, 1f, 0f), listOf(0f, -1f, 0f), listOf(1f, 1f, 1f)).kind())
        val chain = Mipmap.build(ByteArray(4 * 2 * 4), TextureFormat.RGBA8_UNORM, listOf(4u, 2u))
        assertEquals(Size(width = 4u, height = 2u, depth = null), chain.size())
    }

    @Test
    fun shaderSetShapesValues() {
        val shader = Shader(
            """
            struct Particles { items: array<vec4<f32>, 2> };
            @group(0) @binding(0) var<uniform> count: u32;
            @group(0) @binding(1) var<uniform> cell: vec2<i32>;
            @group(0) @binding(2) var<uniform> rot: mat2x2<f32>;
            @group(0) @binding(3) var<uniform> offset: vec2<f32>;
            @group(0) @binding(4) var<storage, read> particles: Particles;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn main() -> @location(0) vec4<f32> {
              let x = f32(count) + f32(cell.x) + rot[0].x + offset.x + particles.items[0].x;
              return vec4f(x, 0., 0., 1.);
            }
            """.trimIndent()
        )

        shader.set("count", 3)
        assertEquals(3u, shader.get("count"))
        shader.set("cell", intArrayOf(2, -1))
        assertEquals(listOf(2, -1), shader.get("cell"))
        shader.set("rot", floatArrayOf(1f, 2f, 3f, 4f))
        assertEquals(listOf(1f, 2f, 3f, 4f), shader.get("rot"))
        shader.set("offset", intArrayOf(5, 6))
        assertEquals(listOf(5f, 6f), shader.get("offset"))

        assertFailsWith<FragmentColorException> { shader.set("offset", floatArrayOf(1f, 2f, 3f)) }
        assertEquals(listOf(5f, 6f), shader.get("offset"))
        assertFailsWith<FragmentColorException> { shader.set("count", -1) }
        assertFailsWith<FragmentColorException> { shader.set("offset", ByteArray(6)) }
        val offset = ByteBuffer.allocate(8).order(ByteOrder.LITTLE_ENDIAN).putFloat(7f).putFloat(8f)
        shader.set("offset", offset.array())
        assertEquals(listOf(7f, 8f), shader.get("offset"))

        val blob = ByteArray(32) { it.toByte() }
        shader.set("particles", blob)
        assertContentEquals(blob, shader.get("particles") as ByteArray)
    }

    // f16 uniforms take plain numbers rounded to the nearest f16 and read back as floats,
    // and NaN, infinities and numbers past f16 throw. render draws where the device has
    // SHADER_F16 and throws a Feature case that names it where it doesn't.
    @Test
    fun halfUniformsRoundAndRefuse() = runBlocking {
        val renderer = Renderer()
        val target = renderer.createTextureTarget(listOf(1u, 1u))
        val shader = Shader(
            """
            enable f16;
            @group(0) @binding(0) var<uniform> gain: f16;
            @group(0) @binding(1) var<uniform> tint: vec4<f16>;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(tint * gain); }
            """.trimIndent()
        )

        shader.set("gain", 0.1)
        assertEquals(0.099975586f, shader.get("gain"))
        shader.set("tint", listOf(0.25f, 0.5f, 0.75f, 1f))
        assertEquals(listOf(0.25f, 0.5f, 0.75f, 1f), shader.get("tint"))
        for (value in listOf(70000.0, Double.NaN, Double.POSITIVE_INFINITY)) {
            assertFailsWith<FragmentColorException> { shader.set("gain", value) }
        }
        assertEquals(0.099975586f, shader.get("gain"))

        shader.set("gain", 1.0)
        try {
            renderer.render(shader, target)
        } catch (feature: FragmentColorException.Feature) {
            assertEquals("the shader", feature.item)
            assertEquals("SHADER_F16", feature.feature)
            return@runBlocking
        }
        val pixel = target.getImage().take(4).map { it.toInt() and 0xff }
        val expected = listOf(64, 128, 191, 255)
        assertTrue(pixel.zip(expected).all { (got, want) -> abs(got - want) <= 1 }, "f16 drew $pixel")
    }

    // Vertex and Instance numbers take the type the shader declares when the mesh attaches.
    // Attaching reads no GPU, so this runs on any emulator.
    @Test
    fun vertexNumbersTakeShaderTypes() {
        val source = """
            @vertex fn vs_main(
              @location(0) position: vec2<f32>,
              @location(1) id: u32,
              @location(2) cell: vec2<i32>,
            ) -> @builtin(position) vec4<f32> {
              return vec4f(position, f32(id) + f32(cell.x), 1.);
            }
            @fragment fn main() -> @location(0) vec4<f32> { return vec4f(1., 0., 0., 1.); }
            """.trimIndent()

        val corners = listOf(floatArrayOf(0f, 0f), floatArrayOf(1f, 0f), floatArrayOf(0f, 1f))
        val vertices = Mesh()
        for (corner in corners) {
            vertices.addVertex(Vertex(corner).set("id", 7).set("cell", intArrayOf(-1, 2)))
        }
        Shader(source).addMesh(vertices)

        val instanced = Mesh()
        for (corner in corners) {
            instanced.addVertex(Vertex(corner).set("cell", intArrayOf(-1, 2)))
        }
        instanced.addInstance(mapOf("id" to listOf(7)))
        Shader(source).addMesh(instanced)

        val negative = Mesh()
        negative.addVertex(Vertex(floatArrayOf(0f, 0f)).set("id", 7).set("cell", intArrayOf(0, 0)))
        negative.addVertex(Vertex(floatArrayOf(1f, 0f)).set("id", -1).set("cell", intArrayOf(0, 0)))
        negative.addVertex(Vertex(floatArrayOf(0f, 1f)).set("id", 7).set("cell", intArrayOf(0, 0)))
        val error = assertFailsWith<FragmentColorException> { Shader(source).addMesh(negative) }
        assertTrue(error.message.orEmpty().contains("expected u32, got -1 at vertex 1"), error.message)

        assertFailsWith<FragmentColorException> { Instance().set("offset", listOf(1.0, 2.0, 3.0, 4.0, 5.0)) }
        assertFailsWith<FragmentColorException> { Instance().set("offset", listOf<Double>()) }
    }

    private suspend fun runHeadlessRenderSmoke() {
        // DOC: Renderer.new (begin)
        val renderer = Renderer()
        // DOC: (end)

        // DOC: Renderer.create_texture_target (begin)
        val target = renderer.createTextureTarget(listOf(32u, 64u))
        // DOC: (end)

        // DOC: Shader.new (begin)
        val shader = Shader(
            """
            struct VertexOutput { @builtin(position) coords: vec4<f32> }
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> VertexOutput {
                var p = array(vec2(-1., -1.), vec2(3., -1.), vec2(-1., 3.));
                return VertexOutput(vec4<f32>(p[i], 0.0, 1.0));
            }
            @fragment fn main() -> @location(0) vec4<f32> {
                return vec4<f32>(1.0, 0.0, 1.0, 1.0);
            }
            """.trimIndent()
        )
        // DOC: (end)

        // DOC: Renderer.render (begin)
        renderer.render(shader, target)
        // DOC: (end)

        // NOTE: `Target::size` lives on the trait and is not yet exported
        // through uniffi. Once we add a `#[uniffi::export]` `size()` on
        // `TextureTarget` / `WindowTarget`, restore the assertions:
        //   assertEquals(32u, target.size().width)
        //   assertEquals(64u, target.size().height)
        // Tracked in CHANGELOG "Unfinished work" for v0.11.x.
    }
}
