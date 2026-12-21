import { Pass, Renderer, Shader } from "fragmentcolor";
const values = new Uint8Array(new Float32Array([1, 2, 3, 4]).buffer);

const renderer = new Renderer();
const target = await renderer.createTextureTarget([16, 16]);

const compute = new Shader(`

    struct Swarm { gain: f32, values: array<f32> };
    @group(0) @binding(0) var<storage, read_write> swarm: Swarm;
    @compute @workgroup_size(1) fn main() {
        for (var i = 0u; i < arrayLength(&swarm.values); i++) {
            swarm.values[i] *= swarm.gain;
        }
    }
    
`);

// `values` holds the bytes of four floats, so the array takes four items.
compute.set("swarm.values", values);
compute.set("swarm.gain", 10.0);

const pass = Pass.compute("amplify");
pass.setComputeDispatch(1, 1, 1);
pass.addShader(compute);
renderer.render(pass, target);

const bytes = await renderer.readStorage(compute, "swarm");
const second = await renderer.readStorage(compute, "swarm.values[1]");