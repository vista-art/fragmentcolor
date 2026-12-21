from fragmentcolor import Pass, Renderer, Shader
import struct
values = struct.pack("<4f", 1, 2, 3, 4)

renderer = Renderer()
target = renderer.create_texture_target([16, 16])

compute = Shader("""
    struct Swarm { gain: f32, values: array<f32> };
    @group(0) @binding(0) var<storage, read_write> swarm: Swarm;
    @compute @workgroup_size(1) fn main() {
        for (var i = 0u; i < arrayLength(&swarm.values); i++) {
            swarm.values[i] *= swarm.gain;
        }
    }
    
""")

# `values` holds the bytes of four floats, so the array takes four items.
compute.set("swarm.values", values)
compute.set("swarm.gain", 10.0)

rpass = Pass.compute("amplify")
rpass.set_compute_dispatch(1, 1, 1)
rpass.add_shader(compute)
renderer.render(rpass, target)

bytes = renderer.read_storage(compute, "swarm")
second = renderer.read_storage(compute, "swarm.values[1]")