import org.fragmentcolor.*
val values = java.nio.ByteBuffer.allocate(16).order(java.nio.ByteOrder.LITTLE_ENDIAN)
    .putFloat(1f).putFloat(2f).putFloat(3f).putFloat(4f).array()

val renderer = Renderer()
val target = renderer.createTextureTarget(listOf(16u, 16u))

val compute = Shader("""
    struct Swarm { gain: f32, values: array<f32> };
    @group(0) @binding(0) var<storage, read_write> swarm: Swarm;
    @compute @workgroup_size(1) fn main() {
        for (var i = 0u; i < arrayLength(&swarm.values); i++) {
            swarm.values[i] *= swarm.gain;
        }
    }
    
""")

// `values` holds the bytes of four floats, so the array takes four items.
compute.set("swarm.values", values)
compute.set("swarm.gain", 10.0f)

val pass = Pass.compute("amplify")
pass.setComputeDispatch(1u, 1u, 1u)
pass.addShader(compute)
renderer.render(pass, target)

val bytes = renderer.readStorage(compute, "swarm")
val second = renderer.readStorage(compute, "swarm.values[1]")