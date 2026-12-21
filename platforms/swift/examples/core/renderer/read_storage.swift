import FragmentColor
import Foundation
let values = [Float(1), 2, 3, 4].withUnsafeBytes { Data($0) }

let renderer = Renderer()
let target = try await renderer.createTextureTarget([16, 16])

let compute = try Shader("""
    struct Swarm { gain: f32, values: array<f32> };
    @group(0) @binding(0) var<storage, read_write> swarm: Swarm;
    @compute @workgroup_size(1) fn main() {
        for (var i = 0u; i < arrayLength(&swarm.values); i++) {
            swarm.values[i] *= swarm.gain;
        }
    }
    
""")

// `values` holds the bytes of four floats, so the array takes four items.
try compute.set("swarm.values", values)
try compute.set("swarm.gain", 10.0)

let pass = Pass.compute("amplify")
pass.setComputeDispatch(1, 1, 1)
try pass.addShader(compute)
try renderer.render(pass, target)

let bytes = try await renderer.readStorage(compute, "swarm")
let second = try await renderer.readStorage(compute, "swarm.values[1]")