//
//  Healthcheck.swift
//  FragmentColor
//
//  Mirrors platforms/python/healthcheck.py. Exercises the uniffi surface
//  against a real Metal device on an iOS simulator, where
//  `./fc healthcheck ios` runs it with the generated example tests.
//
//  DOC: This file is the source of truth for Swift code snippets shown on
//  fragmentcolor.org. Examples between `// DOC: <Object>.<method> (begin)`
//  and `// DOC: (end)` markers get extracted at build time and spliced
//  into the generated MDX pages.
//

import Foundation
import FragmentColor
import XCTest

enum HealthcheckError: Error {
    case assertion(String)
}

func assertEqual<T: Equatable>(_ actual: T, _ expected: T, _ label: String) throws {
    guard actual == expected else {
        throw HealthcheckError.assertion("\(label): expected \(expected), got \(actual)")
    }
}

final class Healthcheck: ExampleCase {
    func testHeadlessRender() async throws {
        // DOC: Renderer.new (begin)
        let renderer = Renderer()
        // DOC: (end)

        // DOC: Renderer.create_texture_target (begin)
        let target = try await renderer.createTextureTarget([32, 64])
        // DOC: (end)

        // DOC: Shader.new (begin)
        let shader = try Shader(source: """
            struct VertexOutput { @builtin(position) coords: vec4<f32> }
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> VertexOutput {
                var p = array(vec2(-1., -1.), vec2(3., -1.), vec2(-1., 3.));
                return VertexOutput(vec4<f32>(p[i], 0.0, 1.0));
            }
            @fragment fn main() -> @location(0) vec4<f32> {
                return vec4<f32>(1.0, 0.0, 1.0, 1.0);
            }
        """)
        // DOC: (end)

        // DOC: Renderer.render (begin)
        try renderer.render(shader, target)
        // DOC: (end)

        // NOTE: `Target::size` lives on the trait and is not yet exported
        // through uniffi. Once we add a `#[uniffi::export]` `size()` on
        // `TextureTarget` / `WindowTarget`, restore the assertions:
        //   try assertEqual(target.size().width, 32, "TextureTarget.width")
        //   try assertEqual(target.size().height, 64, "TextureTarget.height")
        // Tracked in CHANGELOG "Unfinished work" for v0.11.x.
    }

    // A pipeline the GPU refuses throws FragmentColorError.Device, which carries
    // the step's label and the device's own detail beside its kind. An error scope
    // catches it, so the GPU error log stays empty. Its name is the class Python raises, and its message
    // and localizedDescription carry the full text.
    func testRefusedPipelineThrowsDevice() async throws {
        let renderer = Renderer()
        let target = try await renderer.createTextureTarget([8, 8])
        // The fragment stage reads @location(0), which the vertex stage never writes.
        let unfed = try Shader(source: """
            struct VOut { @builtin(position) pos: vec4<f32> };
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return VOut(vec4f(p[i], 0., 1.));
            }
            @fragment fn fs_main(@location(0) tint: vec4<f32>) -> @location(0) vec4<f32> { return tint; }
        """)
        do {
            try renderer.render(unfed, target)
            throw HealthcheckError.assertion("render of a refused pipeline should throw")
        } catch let error as FragmentColorError {
            guard case let .Device(message, kind, label, detail) = error else {
                throw HealthcheckError.assertion("render threw \(error), not Device")
            }
            try assertEqual(error.name, "DeviceError", "Device name")
            try assertEqual(error.message, message, "Device message")
            try assertEqual(kind, .validation, "Device kind")
            try assertEqual(label, "render pipeline", "Device label")
            guard !detail.isEmpty else {
                throw HealthcheckError.assertion("Device detail is empty")
            }
            let text = error.localizedDescription
            guard text == "Device error (validation) in 'render pipeline': \(detail)", text == message else {
                throw HealthcheckError.assertion("localizedDescription is \(text)")
            }
        }
    }

    // A hidden window's frame throws FragmentColorError.OccludedSurface, named after the
    // class Python raises, whose description is its message. A simulator can't hide a
    // texture target, so the case is built here.
    func testOccludedDescribesFrame() throws {
        let text = "Surface error: failed to acquire frame: surface is occluded"
        let occluded = FragmentColorError.OccludedSurface(message: text)
        try assertEqual(occluded.name, "OccludedSurfaceError", "OccludedSurface name")
        try assertEqual(occluded.message, text, "OccludedSurface message")
        try assertEqual(occluded.description, text, "OccludedSurface description")
    }

    // render refuses a shader the device can't run before any GPU work, with a case
    // that names the kind of refusal and carries its fields.
    func testShaderRefusalsThrowTypedCases() async throws {
        let renderer = Renderer()
        let target = try await renderer.createTextureTarget([8, 8])
        let far = try Shader(source: """
            @group(100) @binding(0) var<uniform> tint: vec4<f32>;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main() -> @location(0) vec4<f32> { return tint; }
        """)
        do {
            try renderer.render(far, target)
            throw HealthcheckError.assertion("a group past the device should throw")
        } catch let error as FragmentColorError {
            guard case let .Limit(_, item, limit, value, max) = error else {
                throw HealthcheckError.assertion("render threw \(error), not Limit")
            }
            try assertEqual(limit, "max_bind_groups", "Limit limit")
            try assertEqual(value, 101, "Limit value")
            guard max < 101, item.hasPrefix("'tint'") else {
                throw HealthcheckError.assertion("Limit item \(item), max \(max)")
            }
        }
        let storage = try Shader(source: """
            @group(0) @binding(0) var img: texture_storage_2d<bgra8unorm, write>;
            @compute @workgroup_size(1) fn cs_main() { textureStore(img, vec2<i32>(0), vec4<f32>(1.0)); }
        """)
        do {
            try renderer.render(storage, target)
            throw HealthcheckError.assertion("a storage format the device lacks should throw")
        } catch let error as FragmentColorError {
            guard case let .Feature(_, item, feature) = error else {
                throw HealthcheckError.assertion("render threw \(error), not Feature")
            }
            try assertEqual(item, "'img' at @group(0) @binding(0)", "Feature item")
            try assertEqual(feature, "WriteOnly storage access to Bgra8Unorm", "Feature feature")
        }
        let unset = try Shader(source: """
            @group(0) @binding(0) var source: texture_2d<f32>;
            @group(0) @binding(1) var soft: sampler;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
              return textureSample(source, soft, pos.xy / 8.0);
            }
        """)
        do {
            try renderer.render(unset, target)
            throw HealthcheckError.assertion("an unset texture should throw")
        } catch let error as FragmentColorError {
            guard case let .Binding(_, uniform, expected, found) = error else {
                throw HealthcheckError.assertion("render threw \(error), not Binding")
            }
            try assertEqual(uniform, "source", "Binding uniform")
            try assertEqual(expected, "a texture", "Binding expected")
            try assertEqual(found, "none, since it was never set", "Binding found")
        }
        let lone = try Shader(source: "@fragment fn main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }")
        do {
            try renderer.render(lone, target)
            throw HealthcheckError.assertion("a shader without a vertex stage should throw")
        } catch let error as FragmentColorError {
            guard case let .Entry(_, stage) = error else {
                throw HealthcheckError.assertion("render threw \(error), not Entry")
            }
            try assertEqual(stage, "@vertex", "Entry stage")
        }
    }

    // Metal has EXTERNAL_TEXTURE, so a texture_external slot reads an ordinary texture,
    // and refuses an sRGB one with a case that names the formats the slot takes.
    func testExternalTexturesReadTextures() async throws {
        let renderer = Renderer()
        let target = try await renderer.createTextureTarget([2, 2])
        let shader = try Shader(source: """
            @group(0) @binding(0) var video: texture_external;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
              return textureLoad(video, vec2<u32>(pos.xy));
            }
        """)
        let pixels: [UInt8] = [200, 10, 30, 255, 40, 220, 60, 255, 70, 80, 240, 255, 120, 130, 140, 255]
        let size = Size(width: 2, height: 2, depth: nil)
        let video = try await renderer.createTexture(pixels, TextureOptions(size: size, format: .rgba8Unorm))
        try shader.set("video", video)
        try renderer.render(shader, target)
        try assertEqual(Array(try await target.getImage()), pixels, "textureLoad of an Rgba8Unorm texture")

        let srgb = try await renderer.createTexture(pixels, TextureOptions(size: size, format: .rgba8UnormSrgb))
        try shader.set("video", srgb)
        do {
            try renderer.render(shader, target)
            throw HealthcheckError.assertion("an sRGB texture in an external slot should throw")
        } catch let error as FragmentColorError {
            guard case let .Binding(_, uniform, expected, found) = error else {
                throw HealthcheckError.assertion("render threw \(error), not Binding")
            }
            try assertEqual(uniform, "video", "Binding uniform")
            try assertEqual(expected, "an Rgba8Unorm, Bgra8Unorm or Rgba16Float texture", "Binding expected")
            try assertEqual(found, "Rgba8UnormSrgb", "Binding found")
        }
    }

    // A size with layers reaches the check the other languages run: a texture
    // target has one layer, so a depth of 2 throws.
    func testTextureTargetRefusesLayers() async throws {
        let renderer = Renderer()
        do {
            _ = try await renderer.createTextureTarget([8, 8, 2])
            throw HealthcheckError.assertion("createTextureTarget([8, 8, 2]) should throw")
        } catch is FragmentColorError {}
    }

    // render refuses a pass that samples its own target, and a target another
    // Renderer created, before any GPU work. The foreign target stopped the app inside wgpu.
    func testPassChecksThrow() async throws {
        let renderer = Renderer()
        let target = try await renderer.createTextureTarget([8, 8])
        let feedback = try Shader(source: """
            @group(0) @binding(0) var source: texture_2d<f32>;
            @group(0) @binding(1) var soft: sampler;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
              return textureSample(source, soft, pos.xy / 8.0);
            }
        """)
        try feedback.set("source", target.texture())
        try assertThrows("sampling the render target", "FragmentColorError", "Texture conflict") {
            try renderer.render(feedback, target)
        }

        let solid = try Shader(source: """
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4f(1., 0., 0., 1.); }
        """)
        let foreign = try await Renderer().createTextureTarget([8, 8])
        try assertThrows("a target from another Renderer", "FragmentColorError", "another Renderer") {
            try renderer.render(solid, foreign)
        }
        try renderer.render(solid, target)
    }

    // A render runs each pass once, after the passes it requires, from a list, a Scene
    // or the pass itself, as in every other binding. Each pass counts its runs in storage.
    func testRequiredPassesRunOnce() async throws {
        let renderer = Renderer()
        let target = try await renderer.createTextureTarget([1, 1])
        func counter(_ name: String) throws -> Shader {
            try Shader(source: """
                @group(0) @binding(0) var<storage, read_write> \(name): array<u32, 1>;
                @compute @workgroup_size(1)
                fn cs_main() { \(name)[0] += 1u; }
            """)
        }
        let firstCount = try counter("first_runs")
        let secondCount = try counter("second_runs")
        let first = Pass.fromShader("first", firstCount)
        let second = Pass.fromShader("second", secondCount)
        try second.require(first)
        let scene = Scene()
        scene.addPass(first)
        scene.addPass(second)
        func runs() async throws -> [UInt32] {
            let firstBytes = try await renderer.readStorage(firstCount, "first_runs")
            let secondBytes = try await renderer.readStorage(secondCount, "second_runs")
            let word = { (bytes: Data) in bytes.prefix(4).withUnsafeBytes { $0.loadUnaligned(as: UInt32.self) } }
            return [UInt32(littleEndian: word(firstBytes)), UInt32(littleEndian: word(secondBytes))]
        }

        try renderer.render([first, second], target)
        let afterList = try await runs()
        try assertEqual(afterList, [1, 1], "a list")
        try renderer.render(scene, target)
        let afterScene = try await runs()
        try assertEqual(afterScene, [2, 2], "a scene")
        try renderer.render([second], target)
        let afterSecond = try await runs()
        try assertEqual(afterSecond, [3, 3], "a list without first")
        try renderer.render(second, target)
        let afterPass = try await runs()
        try assertEqual(afterPass, [4, 4], "a pass")
    }

    // One shader draws meshes with other layouts, and a second Renderer draws them too,
    // where it stopped the app inside wgpu. render refuses indices past the vertices,
    // and addMesh a vertex property named position.
    func testMeshChecks() async throws {
        let source = """
            struct VOut { @builtin(position) pos: vec4<f32>, @location(0) color: vec4<f32> };
            @vertex fn vs_main(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>) -> VOut {
              return VOut(vec4f(position, 0., 1.), color);
            }
            @fragment fn fs_main(v: VOut) -> @location(0) vec4<f32> { return v.color; }
        """
        let corners: [[Float]] = [[-1, -1], [3, -1], [-1, 3]]
        let shader = try Shader(source)
        let painted = Mesh()
        for corner in corners {
            painted.addVertex(try Vertex(corner).set("color", [1.0, 0.0, 0.0, 1.0]))
        }
        let tinted = Mesh()
        try tinted.addVertices(corners)
        try tinted.addInstance(["color": [0.0, 0.0, 1.0, 1.0]])
        try shader.addMesh(painted)
        try shader.addMesh(tinted)

        let renderer = Renderer()
        let target = try await renderer.createTextureTarget([8, 8])
        try renderer.render(shader, target)
        let second = Renderer()
        let other = try await second.createTextureTarget([8, 8])
        try second.render(shader, other)

        painted.setIndices([0, 1, 5])
        try assertThrows("an index past the last vertex", "FragmentColorError", "points past the last of 3 vertices") {
            try renderer.render(shader, target)
        }
        painted.setIndices([0, 1, 2])
        try renderer.render(shader, target)

        let named = Mesh()
        for corner in corners {
            named.addVertex(try Vertex(corner).set("position", [5.0, 5.0]).set("color", [1.0, 1.0, 1.0, 1.0]))
        }
        do {
            try Shader(source).addMesh(named)
            throw HealthcheckError.assertion("a position property should throw")
        } catch FragmentColorError.Other(let message) {
            guard message.contains("property named 'position'") else {
                throw HealthcheckError.assertion("a position property: unexpected message \(message)")
            }
        }
        for (label, mesh) in [("an empty mesh", Mesh()), ("a mesh its shader refuses", named)] {
            do {
                _ = try Shader.fromMesh(mesh)
                throw HealthcheckError.assertion("Shader.fromMesh of \(label) should throw")
            } catch is FragmentColorError {}
        }

        // No device takes 65 vertex attributes, so an input at @location(64) is past every limit.
        let far = try Shader("""
            @vertex fn vs_main(@location(0) position: vec2<f32>, @location(64) extra: f32) -> @builtin(position) vec4<f32> { return vec4<f32>(position * extra, 0.0, 1.0); }
            @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }
        """)
        let reaching = Mesh()
        for corner in corners {
            reaching.addVertex(try Vertex(corner).set("extra", 1.0))
        }
        try far.addMesh(reaching)
        do {
            try renderer.render(far, target)
            throw HealthcheckError.assertion("a vertex input past the attribute limit should throw")
        } catch let error as FragmentColorError {
            guard case let .Limit(_, _, limit, value, _) = error else {
                throw HealthcheckError.assertion("render threw \(error), not Limit")
            }
            try assertEqual(limit, "max_vertex_attributes", "Limit limit")
            try assertEqual(value, 65, "Limit value")
        }
    }

    /// Checks that `run` throws the `FragmentColorError` Python raises as `name`, with `words` in its message.
    private func assertThrows(_ label: String, _ name: String, _ words: String, _ run: () throws -> Void) throws {
        do {
            try run()
        } catch let error as FragmentColorError {
            guard error.name == name, error.message.contains(words) else {
                throw HealthcheckError.assertion("\(label) threw \(error.name): \(error)")
            }
            return
        }
        throw HealthcheckError.assertion("\(label) should throw")
    }

    // A region or viewport with a side of 0, or a far edge past UInt32.max,
    // throws instead of shrinking, and a clear color is a list of floats or doubles.
    func testRegionsAndViewportsThrow() throws {
        let pass = Pass("regions")
        do {
            _ = try ScreenRegion((0, 0), (0, 4))
            throw HealthcheckError.assertion("ScreenRegion((0, 0), (0, 4)) should throw")
        } catch is FragmentColorError {}
        do {
            _ = try ScreenRegion((UInt32.max, 0), (5, 5))
            throw HealthcheckError.assertion("ScreenRegion((UInt32.max, 0), (5, 5)) should throw")
        } catch is FragmentColorError {}
        do {
            try pass.setViewport([4, 0] as [UInt32])
            throw HealthcheckError.assertion("setViewport([4, 0]) should throw")
        } catch is FragmentColorError {}
        do {
            try pass.setViewport([1, 2, 3] as [UInt32])
            throw HealthcheckError.assertion("setViewport([1, 2, 3]) should throw")
        } catch is FragmentColorError {}
        // A region whose max lies before its min throws, never swapped back.
        let reversed = ScreenRegion(minX: 8, minY: 0, maxX: 2, maxY: 4)
        do {
            try pass.setViewport(reversed)
            throw HealthcheckError.assertion("setViewport of a reversed region should throw")
        } catch is FragmentColorError {}
        do {
            _ = try TextureRegion.from(reversed)
            throw HealthcheckError.assertion("TextureRegion.from of a reversed region should throw")
        } catch is FragmentColorError {}
        try pass.setViewport([0, 0, 4, 4] as [UInt32])
        // An origin and a size as two pairs, as Rust's ((x, y), (w, h)) reads them.
        try pass.setViewport([(8, 0), (2, 4)])
        try pass.setClearColor([0.1, 0.2, 0.3] as [Double])
        try pass.setClearColor([0.1, 0.2, 0.3, 1.0] as [Float])
    }

    // A list of integer literals compiles wherever a list of floats does.
    func testIntegerLiteralsCompile() throws {
        try Pass("literals").setClearColor([0, 0, 0, 1])
        _ = try Light.point([0, 2, 0], [1, 1, 1]).setColor([1, 0, 0])
        _ = try Scene().ambient([0, 0, 0])
        _ = try PbrMaterial().baseColor([1, 1, 1, 1])
        try Model(Mesh(), PbrMaterial()).translate([0, 1, 0])
        _ = try Camera.perspective(1, 1, 0.1, 100).lookAt([0, 0, 5], [0, 0, 0], [0, 1, 0])
        try Mesh().addVertex([0, 0, 0])
    }

    // A color or vector item that is NaN, an infinity or past the Float range
    // throws, and the message names the call, as in every binding.
    func testFloatVectorsRefuseNonFiniteNumbers() throws {
        let material = PbrMaterial()
        let cases: [(String, () throws -> Void)] = [
            ("Light.point: position", { _ = try Light.point([1e39, 0, 0] as [Double], [1, 1, 1]) }),
            ("Light.point: position", { _ = try Light.point([Float.nan, 0, 0], [1, 1, 1]) }),
            ("Light.setColor", { _ = try Light.point([0, 1, 0], [1, 1, 1]).setColor([Double.infinity, 0, 0]) }),
            ("Pass.setClearColor", { try Pass("p").setClearColor([0, -1e39, 0] as [Double]) }),
            ("Pass.setClearColor", { try Pass("p").setClearColor([Float.nan, 0, 0]) }),
            ("Scene.ambient", { _ = try Scene().ambient([Float.infinity, 0, 0]) }),
            ("Model.translate", { try Model(Mesh(), material).translate([0, Double.nan, 0]) }),
            ("Model.rotate: axis", { try Model(Mesh(), material).rotate([0, Float.infinity, 0], 1) }),
            ("Camera.lookAt: up", { _ = try Camera.perspective(1, 1, 0.1, 100).lookAt([0, 0, 5], [0, 0, 0], [0, 1e39, 0] as [Double]) }),
            ("PbrMaterial.baseColor", { _ = try material.baseColor([1, 1, Float.nan, 1]) }),
            ("PbrMaterial.uvTransform: offset", { _ = try material.uvTransform([1e39, 0] as [Double], [1, 1], 0) }),
            ("MaterialMap.transform: scale", { _ = try material.normalMap().transform([0, 0], [Float.infinity, 1], 0) }),
            ("MaterialMap.transform: scale", { _ = try material.normalMap().transform([0, 0] as [Double], [1e39, 1], 0) }),
            ("PbrMaterial.metallic: value", { _ = try material.metallic(Float.nan) }),
            ("PbrMaterial.alphaCutoff: value", { _ = try material.alphaCutoff(1e39 as Double) }),
            ("PbrMaterial.uvTransform: rotation", { _ = try material.uvTransform([0, 0] as [Double], [1, 1], Double.infinity) }),
            ("MaterialMap.transform: rotation", { _ = try material.normalMap().transform([0, 0], [1, 1], Float.nan) }),
            ("Light.setIntensity: value", { _ = try Light.point([0, 1, 0], [1, 1, 1]).setIntensity(Float.nan) }),
            ("Light.setIntensity: value", { _ = try Light.point([0, 1, 0], [1, 1, 1]).setIntensity(1e39 as Double) }),
            ("Light.setConeAngles: inner_radians", {
                _ = try Light.spot([0, 1, 0], [0, -1, 0], [1, 1, 1]).setConeAngles(Float.infinity, 0.5)
            }),
            ("Light.setConeAngles: outer_radians", {
                _ = try Light.spot([0, 1, 0], [0, -1, 0], [1, 1, 1]).setConeAngles(0.1 as Double, Double.nan)
            }),
            ("Model.rotate: radians", { try Model(Mesh(), material).rotate([0, 1, 0], Float.nan) }),
            ("Model.rotate: radians", { try Model(Mesh(), material).rotate([0, 1, 0] as [Double], 1e39) }),
            ("Model.setTransform: item 0", { try Model(Mesh(), material).setTransform([Float.nan] + [Float](repeating: 0, count: 15)) }),
            ("Model.setTransform: item 0", { try Model(Mesh(), material).setTransform([1e39] + [Double](repeating: 0, count: 15)) }),
            // An axis of length 0 has no direction, which Rust refuses with its own message.
            ("Model::rotate: axis has length 0", { try Model(Mesh(), material).rotate([0, 0, 0] as [Float], 1) }),
            // A light direction of length 0 points nowhere, and finite moves that carry a
            // transform past the f32 range are refused, each with Rust's message.
            ("Light::directional: direction has length 0", { _ = try Light.directional([0, 0, 0] as [Float], [1, 1, 1]) }),
            ("Model::translate would carry the transform past the f32 range", {
                let far = Model(Mesh(), material)
                try far.translate([3e38, 0, 0] as [Float])
                try far.translate([3e38, 0, 0] as [Float])
            }),
            ("Vertex: position", { _ = try Vertex([1e39, 0, 0] as [Double]) }),
            ("Vertex: position", { _ = try Vertex([Float.nan, 0]) }),
            ("Vertex.pbr: position", { _ = try Vertex.pbr([0, Double.infinity, 0]) }),
            ("Mesh.addVertex: vertex", { try Mesh().addVertex([0, Double.nan, 0]) }),
            ("Mesh.addVertex: vertex", { try Mesh().addVertex([Float.infinity, 0]) }),
            ("Mesh.addVertex: vertex: position", { try Mesh().addVertex([0, 0, Float.nan], [0, 0]) }),
            ("Mesh.addVertices: vertex 1", { try Mesh().addVertices([[0, 0], [1e39, 0]] as [[Double]]) }),
            ("Mesh.fromVertices: vertex 0", { _ = try Mesh.fromVertices([[Float.nan, 0]]) }),
            ("Quad: min", { _ = try Quad([1e39, 0] as [Double], [1, 1]) }),
            ("Quad: max", { _ = try Quad([0, 0], [Float.infinity, 1]) }),
        ]
        for (label, call) in cases {
            do {
                try call()
                throw HealthcheckError.assertion("\(label) should throw")
            } catch let error as FragmentColorError {
                guard "\(error)".contains(label) else {
                    throw HealthcheckError.assertion("\(label) threw \(error)")
                }
            }
        }
        // A refused setter or rotate leaves the light and the transform as they were.
        let dimmer = try Light.point([0, 1, 0], [1, 1, 1]).setIntensity(2.5)
        _ = try? dimmer.setIntensity(Double.infinity)
        try assertEqual(dimmer.intensity(), 2.5, "a refused setIntensity keeps the intensity")
        let turned = Model(Mesh(), material)
        try turned.rotate([0, 1, 0], 0.5)
        let before = turned.transform()
        try? turned.rotate([0, 0, 0] as [Float], 0.5)
        try assertEqual(turned.transform(), before, "a refused rotate keeps the transform")
        // A [Double] item prints the way the shared Rust message prints it.
        let shown: [(Double, String)] = [(1e39, "1e39"), (-1e39, "-1e39"), (.nan, "NaN"), (.infinity, "inf")]
        for (value, text) in shown {
            do {
                _ = try Light.point([value, 0, 0], [1, 1, 1] as [Double])
                throw HealthcheckError.assertion("Light.point with \(text) should throw")
            } catch let error as FragmentColorError {
                guard "\(error)".hasSuffix("got \(text)") else {
                    throw HealthcheckError.assertion("\(text) printed as \(error)")
                }
            }
        }
    }

    // A vertex in parts takes 3, 2 and 4 finite numbers, as in every binding,
    // and the message names the call and the part.
    func testVertexPartsTakeExactFloats() throws {
        let cases: [(String, () throws -> Void)] = [
            ("Mesh.addVertex: vertex: position takes 3 numbers, got 2", { try Mesh().addVertex([0, 0] as [Float], [0, 0]) }),
            ("Mesh.addVertex: vertex: position takes 3 numbers, got 4", {
                try Mesh().addVertex([0, 0, 0, 1] as [Double], [0, 0], [1, 1, 1, 1])
            }),
            ("Mesh.addVertex: vertex: uv takes 2 numbers, got 3", { try Mesh().addVertex([0, 0, 0] as [Double], [0, 0, 0]) }),
            ("Mesh.addVertex: vertex: uv takes 2 numbers, got 1", { try Mesh().addVertex([0, 0, 0] as [Float], [0], [1, 1, 1, 1]) }),
            ("Mesh.addVertex: vertex: color takes 4 numbers, got 3", { try Mesh().addVertex([0, 0, 0] as [Float], [0, 0], [1, 1, 1]) }),
            ("Mesh.addVertex: vertex: color takes 4 numbers, got 3", { try Mesh().addVertex([0, 0, 0] as [Double], [0, 0], [1, 1, 1]) }),
            ("Mesh.addVertex: vertex: uv: item 1", { try Mesh().addVertex([0, 0, 0] as [Double], [0, Double.nan]) }),
            ("Mesh.addVertex: vertex: color: item 0", { try Mesh().addVertex([0, 0, 0] as [Float], [0, 0], [Float.infinity, 1, 1, 1]) }),
            ("Mesh.addVertex: vertex: color: item 3", { try Mesh().addVertex([0, 0, 0] as [Double], [0, 0], [1, 1, 1, 1e39]) }),
        ]
        for (message, call) in cases {
            do {
                try call()
                throw HealthcheckError.assertion("\(message): the call should throw")
            } catch let error as FragmentColorError {
                guard "\(error)".contains(message) else {
                    throw HealthcheckError.assertion("expected \(message), got \(error)")
                }
            }
        }
        try Mesh().addVertex([0, 0, 0], [0, 1], [1, 1, 1, 1])
    }

    // MaterialMap.texture takes what createTexture takes, in every bytes form,
    // and raw pixels with their size, format or options reach the upload.
    func testMaterialTexturesTakeCreateTextureForms() async throws {
        let renderer = Renderer()
        // A black surface lit only by its emissive map, over the whole target.
        func glow(_ setTexture: (PbrMaterial) throws -> MaterialMap) async throws -> [UInt8] {
            let mesh = Mesh()
            for corner in [[-1, -1, 0], [3, -1, 0], [-1, 3, 0]] as [[Float]] {
                mesh.addVertex(try Vertex.pbr(corner).set(Vertex.NORMAL, [0, 0, 1]))
            }
            let material = try PbrMaterial().baseColor([0, 0, 0, 1]).emissive([1, 1, 1])
            _ = try setTexture(material)
            let pass = Pass("glow")
            try pass.add(Model(mesh, material))
            let target = try await renderer.createTextureTarget([4, 4])
            try renderer.render(pass, target)
            return Array(try await target.getImage().prefix(4))
        }
        let red: [UInt8] = [255, 0, 0, 255]
        let one = Size(width: 1, height: 1, depth: nil)
        let options = TextureOptions(size: one, format: .r8Unorm)
        let chain = try Mipmap.build(red, .rgba8UnormSrgb, [1, 1])
        let forms: [(String, (PbrMaterial) throws -> MaterialMap)] = [
            ("[UInt8] and [w, h]", { try $0.emissiveMap().texture(red, [1, 1]) }),
            ("[Int] and [w, h]", { try $0.emissiveMap().texture([255, 0, 0, 255] as [Int], [1, 1]) }),
            ("Data and a Size", { try $0.emissiveMap().texture(Data(red), one) }),
            ("[UInt8] and a Size", { try $0.emissiveMap().texture(red, one) }),
            ("[Int] and a Size", { try $0.emissiveMap().texture([255, 0, 0, 255] as [Int], one) }),
            ("[UInt8] with R8Unorm options", { try $0.emissiveMap().texture([255] as [UInt8], options) }),
            ("[Int] with R8Unorm options", { try $0.emissiveMap().texture([255] as [Int], options) }),
            ("a size and usage", { try $0.emissiveMap().texture(Data(red), [1, 1], usage: .COPY_SRC) }),
            ("a Mipmap with options", { try $0.emissiveMap().texture(chain, TextureOptions(format: .rgba, usage: TextureUsage.COPY_SRC.bits)) }),
        ]
        for (label, form) in forms {
            let pixel = try await glow(form)
            guard pixel[0] > 200 && pixel[1] < 40 && pixel[2] < 40 else {
                throw HealthcheckError.assertion("MaterialMap.texture with \(label) drew \(pixel)")
            }
        }
        let maps: [(String, (PbrMaterial) -> MaterialMap)] = [
            ("baseColorMap", { $0.baseColorMap() }),
            ("metallicRoughnessMap", { $0.metallicRoughnessMap() }),
            ("normalMap", { $0.normalMap() }),
            ("occlusionMap", { $0.occlusionMap() }),
            ("emissiveMap", { $0.emissiveMap() }),
        ]
        for (name, map) in maps {
            _ = try map(PbrMaterial()).texture(red, [1, 1])
            do {
                _ = try map(PbrMaterial()).texture(red, [1])
                throw HealthcheckError.assertion("\(name)().texture with a size of 1 number should throw")
            } catch let error as FragmentColorError {
                guard "\(error)".contains("MaterialMap.texture") else {
                    throw HealthcheckError.assertion("\(name)().texture threw \(error)")
                }
            }
        }
        // 32 is outside the five TextureUsage flags, so the upload at render refuses
        // options that reach it, from bytes and from a Mipmap.
        let outside = TextureOptions(size: one, format: .rgba, usage: 32)
        let refused: [(String, (PbrMaterial) throws -> MaterialMap)] = [
            ("baseColorMap", { try $0.baseColorMap().texture(red, outside) }),
            ("metallicRoughnessMap", { try $0.metallicRoughnessMap().texture([255, 0, 0, 255] as [Int], outside) }),
            ("normalMap", { try $0.normalMap().texture(Data(red), outside) }),
            ("occlusionMap", { try $0.occlusionMap().texture(red, outside) }),
            ("emissiveMap", { try $0.emissiveMap().texture(chain, TextureOptions(format: .rgba, usage: 32)) }),
        ]
        for (name, setter) in refused {
            do {
                _ = try await glow(setter)
                throw HealthcheckError.assertion("\(name)().texture with usage 32 should throw at render")
            } catch is FragmentColorError {}
        }
        let byte = try await renderer.createTexture([255] as [Int], options)
        try assertEqual(byte.size(), one, "createTexture([Int], options)")
        _ = try await renderer.createTexture(red, one)
        _ = try await renderer.createTexture(chain, TextureOptions(format: .rgba, usage: TextureUsage.COPY_SRC.bits))
        let material = PbrMaterial()
        try material.normalMap().texture(Data(red), .rgba8Unorm)
        try material.occlusionMap().texture(Data(red), options)
        try material.metallicRoughnessMap().texture("examples/assets/logo.png", .rgba8Unorm)
    }

    // An empty byte list holds no image, and a Texture takes no options, so the map refuses both.
    func testMaterialTexturesRefuseWhatTheyCannotUse() async throws {
        let renderer = Renderer()
        let red: [UInt8] = [255, 0, 0, 255]
        let texture = try await renderer.createTexture(red, Size(width: 1, height: 1, depth: nil))
        try PbrMaterial().normalMap().texture(texture)
        do {
            _ = try PbrMaterial().baseColorMap().texture(Data())
            throw HealthcheckError.assertion("MaterialMap.texture with an empty byte list should throw")
        } catch let FragmentColorError.InvalidInput(message) {
            guard message.hasSuffix("it got an empty byte list") else {
                throw HealthcheckError.assertion("an empty byte list threw \(message)")
            }
        }
        do {
            _ = try PbrMaterial().baseColorMap().source(input: .cloneOf(texture), options: TextureOptions(format: .rgba8Unorm))
            throw HealthcheckError.assertion("MaterialMap.source with options beside a Texture should throw")
        } catch let FragmentColorError.InvalidInput(message) {
            guard message.contains("PbrMaterial::base_color_map().texture") else {
                throw HealthcheckError.assertion("options beside a Texture threw \(message)")
            }
        }
    }

    // A triangle over the whole target, drawn with `model` and lit by `light`,
    // read back at the pixel (1, 1) of a 4x4 target.
    private func drawOver(_ model: Model, _ light: Light) async throws -> [UInt8] {
        let renderer = Renderer()
        let pass = Pass("material")
        try pass.add(model)
        try pass.add(light)
        let target = try await renderer.createTextureTarget([4, 4])
        try renderer.render(pass, target)
        let image = Array(try await target.getImage())
        return Array(image[20..<24])
    }

    private func fullTarget() throws -> Mesh {
        let mesh = Mesh()
        for corner in [[-1, -1, 0], [3, -1, 0], [-1, 3, 0]] as [[Float]] {
            mesh.addVertex(try Vertex.pbr(corner))
        }
        return mesh
    }

    // An UnlitMaterial draws its base color times its map with no lighting. A Model hands
    // the material back itself, and a Model built from what it handed back draws the same.
    func testUnlitMaterialDrawsWithNoLighting() async throws {
        let material = try UnlitMaterial().baseColor([1, 1, 0.5, 1]).doubleSided(true)
        _ = try material.baseColorMap().texture([0, 255, 255, 255] as [UInt8], [1, 1])
        let model = Model(try fullTarget(), material)
        guard model.material() is UnlitMaterial else {
            throw HealthcheckError.assertion("Model.material() returned \(type(of: model.material())), not UnlitMaterial")
        }
        let again = Model(try fullTarget(), model.material())
        // A black light would darken a PbrMaterial, and leaves an unlit one as it is.
        let pixel = try await drawOver(again, try Light.directional([0, 0, -1] as [Float], [0, 0, 0]))
        // Linear 0.5 encodes as sRGB 188 on the 8-bit target.
        guard pixel[0] == 0 && pixel[1] == 255 && abs(Int(pixel[2]) - 188) <= 1 else {
            throw HealthcheckError.assertion("an UnlitMaterial drew \(pixel), not [0, 255, 188]")
        }
    }

    // A ToonMaterial lights in bands from the lights a PbrMaterial reads, a Model
    // hands it back itself, and it refuses 0 bands and a UV set on its ramp.
    func testToonMaterialLightsInBands() async throws {
        let material = try ToonMaterial().bands(3).doubleSided(true)
        let shader = material.shader()
        try shader.set("camera.position", [0, 0, 1] as [Float])
        try shader.set("lights.ambient", [0, 0, 0] as [Float])
        let model = Model(try fullTarget(), material)
        guard let held = model.material() as? ToonMaterial else {
            throw HealthcheckError.assertion("Model.material() returned \(type(of: model.material())), not ToonMaterial")
        }
        // Rays at the cosine 0.6 to the face's normal, with a color that cancels the shader's 1/pi.
        let pi = Float.pi
        let pixel = try await drawOver(model, try Light.directional([-0.8, 0, -0.6] as [Float], [pi, pi, pi]))
        // Three bands light the face at 2/3, which encodes as sRGB 213 on the 8-bit target.
        guard pixel.prefix(3).allSatisfy({ abs(Int($0) - 213) <= 2 }) else {
            throw HealthcheckError.assertion("three bands drew \(pixel), not 213 in each channel")
        }
        // The refusals run on the ToonMaterial the Model handed back.
        let refusals: [(String, () throws -> Void)] = [
            ("ToonMaterial::bands", { _ = try held.bands(0) }),
            ("ToonMaterial::ramp_map().uv", { _ = try held.rampMap().uv(0) }),
        ]
        for (label, call) in refusals {
            do {
                try call()
                throw HealthcheckError.assertion("\(label) should throw")
            } catch let FragmentColorError.Material(message) {
                guard message.contains(label) else {
                    throw HealthcheckError.assertion("\(label) threw '\(message)', which doesn't name the call")
                }
            }
        }
    }

    // A transform reads back as four columns of four, and a nested matrix
    // of any other shape throws and names the column.
    func testMatricesAreColumns() throws {
        let model = Model(Mesh(), PbrMaterial())
        try model.setTransform([[2, 0, 0, 0], [0, 2, 0, 0], [0, 0, 2, 0], [3, 0, 0, 1]] as [[Float]])
        let columns = model.transform()
        try assertEqual(columns.count, 4, "Model.transform columns")
        try assertEqual(columns[3], [3, 0, 0, 1], "Model.transform translation")
        let camera = try Camera.perspective(1, 1, 0.1, 100).lookAt([0, 0, 5], [0, 0, 0], [0, 1, 0])
        try assertEqual(camera.viewProj().map { $0.count }, [4, 4, 4, 4], "Camera.viewProj shape")
        let shapes: [[[Float]]] = [
            [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]],
            [[1, 0, 0, 0], [0, 1, 0], [0, 0, 1, 0], [0, 0, 0, 1]],
        ]
        for shape in shapes {
            do {
                try model.setTransform(shape)
                throw HealthcheckError.assertion("Model.setTransform(\(shape)) should throw")
            } catch let FragmentColorError.InvalidInput(message) {
                guard message.hasPrefix("Model.setTransform") else {
                    throw HealthcheckError.assertion("unexpected message: \(message)")
                }
            }
        }
        do {
            try model.setTransform([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, .nan, 0], [0, 0, 0, 1]] as [[Double]])
            throw HealthcheckError.assertion("Model.setTransform with NaN should throw")
        } catch is FragmentColorError {}
        try assertEqual(model.transform()[3], [3, 0, 0, 1], "a refused matrix leaves the transform")
    }

    // Light.kind returns a LightKind, and Mipmap.size a Size, as in Rust.
    func testKindsAndSizesAreTyped() throws {
        try assertEqual(Light.directional([0, -1, 0], [1, 1, 1]).kind(), .directional, "directional kind")
        try assertEqual(Light.point([0, 1, 0], [1, 1, 1]).kind(), .point, "point kind")
        try assertEqual(Light.spot([0, 1, 0], [0, -1, 0], [1, 1, 1]).kind(), .spot, "spot kind")
        let chain = try Mipmap.build(Data(repeating: 0, count: 4 * 2 * 4), .rgba8Unorm, [4, 2])
        try assertEqual(chain.size(), Size(width: 4, height: 2, depth: nil), "Mipmap.size")
    }

    // A region of 3 numbers throws, as in Kotlin, where it stopped the app.
    func testTextureRegionRefusesBadLengths() throws {
        do {
            _ = try TextureRegion.from([1, 2, 3])
            throw HealthcheckError.assertion("TextureRegion.from([1, 2, 3]) should throw")
        } catch is FragmentColorError {}
        let region = try TextureRegion.from([1, 2, 3, 4])
        try assertEqual(region.sizeWidth, 3, "TextureRegion.from width")
    }

    // Shader.set shapes each Swift value to the uniform's declared WGSL type.
    func testShaderSetValues() throws {
        let shader = try Shader(source: """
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
        """)

        try shader.set("count", 3)
        try assertEqual(shader.get("count") as? UInt32, 3, "u32 from an Int literal")
        try shader.set("cell", [2, -1])
        try assertEqual(shader.get("cell") as? [Int32], [2, -1], "vec2<i32> from [Int]")
        try shader.set("rot", [1.0, 2.0, 3.0, 4.0])
        try assertEqual(shader.get("rot") as? [Float], [1, 2, 3, 4], "mat2x2 from four numbers")
        try shader.set("offset", [Int32(5), Int32(6)])
        try assertEqual(shader.get("offset") as? [Float], [5, 6], "vec2<f32> from [Int32]")

        for (label, value) in [("three numbers", [1.0, 2.0, 3.0]), ("an empty list", [])] {
            do {
                try shader.set("offset", value)
                throw HealthcheckError.assertion("set(\"offset\", \(label)) should throw")
            } catch is FragmentColorError {}
        }
        try assertEqual(shader.get("offset") as? [Float], [5, 6], "vec2 kept after rejected sets")
        do {
            try shader.set("offset", Data(count: 6))
            throw HealthcheckError.assertion("set(\"offset\", 6 bytes) should throw")
        } catch is FragmentColorError {}
        try shader.set("offset", [Float(7), Float(8)].withUnsafeBytes { Data($0) })
        try assertEqual(shader.get("offset") as? [Float], [7, 8], "vec2<f32> from its bytes")

        let blob = Data((0..<32).map { UInt8($0) })
        try shader.set("particles", blob)
        try assertEqual(shader.get("particles") as? Data, blob, "storage root from Data")
    }

    // f16 uniforms take plain numbers rounded to the nearest f16 and read back as floats,
    // and NaN, infinities and numbers past f16 throw. render draws where the device has
    // SHADER_F16, as every Metal device does, and throws a Feature case that names it elsewhere.
    func testHalfUniforms() async throws {
        let renderer = Renderer()
        let target = try await renderer.createTextureTarget([1, 1])
        let shader = try Shader(source: """
            enable f16;
            @group(0) @binding(0) var<uniform> gain: f16;
            @group(0) @binding(1) var<uniform> tint: vec4<f16>;
            @vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
              let p = array<vec2<f32>, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
              return vec4f(p[i], 0., 1.);
            }
            @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(tint * gain); }
        """)

        try shader.set("gain", 0.1)
        try assertEqual(shader.get("gain") as? Float, 0.0999755859375, "f16 from a Double")
        try shader.set("tint", [0.25, 0.5, 0.75, 1.0])
        try assertEqual(shader.get("tint") as? [Float], [0.25, 0.5, 0.75, 1], "vec4<f16> reads back as floats")
        for value in [70000.0, Double.nan, Double.infinity] {
            do {
                try shader.set("gain", value)
                throw HealthcheckError.assertion("set(\"gain\", \(value)) should throw")
            } catch is FragmentColorError {}
        }
        try assertEqual(shader.get("gain") as? Float, 0.0999755859375, "gain kept after rejected sets")

        try shader.set("gain", 1)
        do {
            try renderer.render(shader, target)
        } catch let error as FragmentColorError {
            guard case let .Feature(_, item, feature) = error else {
                throw HealthcheckError.assertion("render threw \(error), not Feature")
            }
            try assertEqual(item, "the shader", "Feature item")
            try assertEqual(feature, "SHADER_F16", "Feature feature")
            return
        }
        let pixel = Array(try await target.getImage().prefix(4))
        let expected: [UInt8] = [64, 128, 191, 255]
        for (got, want) in zip(pixel, expected) where abs(Int(got) - Int(want)) > 1 {
            throw HealthcheckError.assertion("f16 drew \(pixel), not \(expected)")
        }
    }

    // Vertex and Instance numbers take the type the shader declares when the mesh attaches.
    // Attaching reads no GPU, so this runs on any simulator.
    func testVertexNumbersTakeShaderTypes() throws {
        let source = """
            @vertex fn vs_main(
              @location(0) position: vec2<f32>,
              @location(1) id: u32,
              @location(2) cell: vec2<i32>,
            ) -> @builtin(position) vec4<f32> {
              return vec4f(position, f32(id) + f32(cell.x), 1.);
            }
            @fragment fn main() -> @location(0) vec4<f32> { return vec4f(1., 0., 0., 1.); }
        """

        let corners: [[Float]] = [[0, 0], [1, 0], [0, 1]]
        let vertices = Mesh()
        for corner in corners {
            vertices.addVertex(try Vertex(corner).set("id", 7).set("cell", [-1, 2]))
        }
        try Shader(source).addMesh(vertices)

        let instanced = Mesh()
        for corner in corners {
            instanced.addVertex(try Vertex(corner).set("cell", [-1, 2]))
        }
        try instanced.addInstance(["id": [7]])
        try Shader(source).addMesh(instanced)

        let negative = Mesh()
        negative.addVertex(try Vertex([0.0, 0.0]).set("id", 7).set("cell", [0, 0]))
        negative.addVertex(try Vertex([1.0, 0.0]).set("id", -1).set("cell", [0, 0]))
        negative.addVertex(try Vertex([0.0, 1.0]).set("id", 7).set("cell", [0, 0]))
        do {
            try Shader(source).addMesh(negative)
            throw HealthcheckError.assertion("attaching id = -1 to a u32 input should throw")
        } catch FragmentColorError.Other(let message) {
            guard message.contains("expected u32, got -1 at vertex 1") else {
                throw HealthcheckError.assertion("-1 for a u32: unexpected message \(message)")
            }
        }

        for (label, values) in [("five numbers", [1.0, 2.0, 3.0, 4.0, 5.0]), ("an empty list", [])] {
            do {
                _ = try Instance().set("offset", values)
                throw HealthcheckError.assertion("Instance.set with \(label) should throw")
            } catch is FragmentColorError {}
        }
    }
}
