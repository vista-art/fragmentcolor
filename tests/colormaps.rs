//! Checks the registry colormaps against matplotlib's tables.
//! Each one runs on the CPU from its WGSL source in `docs/website/public/shaders/gradient`.
#![cfg(not(target_arch = "wasm32"))]

use std::fs;
use std::path::Path;

use fragmentcolor::Shader;

const GRADIENTS: &str = "docs/website/public/shaders/gradient";

const FULLSCREEN: &str = r#"
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[i], 0.0, 1.0);
}
"#;

/// A row of a matplotlib table, the color it stores for `t = row / 255`.
type Row = (u32, [f32; 3]);

/// How a colormap computes its color from `t`.
enum Form {
    /// A polynomial in `x = 2t - 1` with coefficients `c0`, `c1`, ..., clamped to [0, 1].
    Polynomial,
    /// A linear blend between evenly spaced colors in 0 to 255.
    Stops,
}

struct Colormap {
    name: &'static str,
    form: Form,
    tolerance: f32,
    rows: &'static [Row],
}

const COLORMAPS: [Colormap; 6] = [
    Colormap {
        name: "viridis",
        form: Form::Polynomial,
        tolerance: 0.003,
        rows: VIRIDIS,
    },
    Colormap {
        name: "plasma",
        form: Form::Polynomial,
        tolerance: 0.003,
        rows: PLASMA,
    },
    Colormap {
        name: "magma",
        form: Form::Polynomial,
        tolerance: 0.0045,
        rows: MAGMA,
    },
    Colormap {
        name: "inferno",
        form: Form::Polynomial,
        tolerance: 0.011,
        rows: INFERNO,
    },
    Colormap {
        name: "cividis",
        form: Form::Polynomial,
        tolerance: 0.008,
        rows: CIVIDIS,
    },
    Colormap {
        name: "spectral",
        form: Form::Stops,
        tolerance: 0.00001,
        rows: SPECTRAL,
    },
];

// Rows 0, 16, ..., 240 and 255 of matplotlib's colormap tables.
// The first five copy `lib/matplotlib/_cm_listed.py`, such as `_viridis_data`.
// Spectral holds the table matplotlib blends from `_Spectral_data` in `lib/matplotlib/_cm.py`.
const VIRIDIS: &[Row] = &[
    (0, [0.267004, 0.004874, 0.329415]),
    (16, [0.282327, 0.094955, 0.417331]),
    (32, [0.278826, 0.175490, 0.483397]),
    (48, [0.258965, 0.251537, 0.524736]),
    (64, [0.229739, 0.322361, 0.545706]),
    (80, [0.199430, 0.387607, 0.554642]),
    (96, [0.172719, 0.448791, 0.557885]),
    (112, [0.149039, 0.508051, 0.557250]),
    (128, [0.127568, 0.566949, 0.550556]),
    (144, [0.120638, 0.625828, 0.533488]),
    (160, [0.157851, 0.683765, 0.501686]),
    (176, [0.246070, 0.738910, 0.452024]),
    (192, [0.369214, 0.788888, 0.382914]),
    (208, [0.515992, 0.831158, 0.294279]),
    (224, [0.678489, 0.863742, 0.189503]),
    (240, [0.845561, 0.887322, 0.099702]),
    (255, [0.993248, 0.906157, 0.143936]),
];

const PLASMA: &[Row] = &[
    (0, [0.050383, 0.029803, 0.527975]),
    (16, [0.193374, 0.018354, 0.590330]),
    (32, [0.299855, 0.009561, 0.631624]),
    (48, [0.399411, 0.000859, 0.656133]),
    (64, [0.494877, 0.011990, 0.657865]),
    (80, [0.584391, 0.068579, 0.632812]),
    (96, [0.665129, 0.138566, 0.585582]),
    (112, [0.736019, 0.209439, 0.527908]),
    (128, [0.798216, 0.280197, 0.469538]),
    (144, [0.853319, 0.351553, 0.413734]),
    (160, [0.901807, 0.425087, 0.359688]),
    (176, [0.942598, 0.502639, 0.305816]),
    (192, [0.973416, 0.585761, 0.251540]),
    (208, [0.991365, 0.675355, 0.198453]),
    (224, [0.993033, 0.771720, 0.154808]),
    (240, [0.974443, 0.874622, 0.144061]),
    (255, [0.940015, 0.975158, 0.131326]),
];

const MAGMA: &[Row] = &[
    (0, [0.001462, 0.000466, 0.013866]),
    (16, [0.039608, 0.031090, 0.133515]),
    (32, [0.113094, 0.065492, 0.276784]),
    (48, [0.211718, 0.061992, 0.418647]),
    (64, [0.316654, 0.071690, 0.485380]),
    (80, [0.414709, 0.110431, 0.504662]),
    (96, [0.512831, 0.148179, 0.507648]),
    (112, [0.613617, 0.181811, 0.498536]),
    (128, [0.716387, 0.214982, 0.475290]),
    (144, [0.816914, 0.255895, 0.436461]),
    (160, [0.904281, 0.319610, 0.388137]),
    (176, [0.960949, 0.418323, 0.359630]),
    (192, [0.986700, 0.535582, 0.382210]),
    (208, [0.996096, 0.653659, 0.446213]),
    (224, [0.996898, 0.769591, 0.534892]),
    (240, [0.992440, 0.884330, 0.640099]),
    (255, [0.987053, 0.991438, 0.749504]),
];

const INFERNO: &[Row] = &[
    (0, [0.001462, 0.000466, 0.013866]),
    (16, [0.042253, 0.028139, 0.141141]),
    (32, [0.129285, 0.047293, 0.290788]),
    (48, [0.238273, 0.036621, 0.396353]),
    (64, [0.341500, 0.062325, 0.429425]),
    (80, [0.441207, 0.099338, 0.431594]),
    (96, [0.540920, 0.134729, 0.415123]),
    (112, [0.640135, 0.171438, 0.381065]),
    (128, [0.735683, 0.215906, 0.330245]),
    (144, [0.822386, 0.275197, 0.266085]),
    (160, [0.894305, 0.353399, 0.193584]),
    (176, [0.946965, 0.449191, 0.115272]),
    (192, [0.978422, 0.557937, 0.034931]),
    (208, [0.987874, 0.675267, 0.065257]),
    (224, [0.974638, 0.797692, 0.206332]),
    (240, [0.947594, 0.917399, 0.410665]),
    (255, [0.988362, 0.998364, 0.644924]),
];

const CIVIDIS: &[Row] = &[
    (0, [0.000000, 0.135112, 0.304751]),
    (16, [0.000000, 0.178802, 0.414764]),
    (32, [0.103401, 0.220406, 0.435790]),
    (48, [0.195057, 0.264372, 0.425924]),
    (64, [0.263738, 0.307831, 0.422789]),
    (80, [0.324250, 0.351289, 0.426250]),
    (96, [0.380830, 0.395164, 0.435653]),
    (112, [0.435168, 0.439763, 0.451134]),
    (128, [0.488697, 0.485318, 0.471008]),
    (144, [0.547840, 0.531895, 0.471704]),
    (160, [0.609105, 0.579816, 0.463638]),
    (176, [0.671991, 0.629316, 0.448018]),
    (192, [0.736488, 0.680629, 0.424028]),
    (208, [0.802667, 0.733978, 0.390153]),
    (224, [0.870717, 0.789572, 0.343333]),
    (240, [0.941147, 0.847530, 0.275815]),
    (255, [0.995737, 0.909344, 0.217772]),
];

const SPECTRAL: &[Row] = &[
    (0, [0.619608, 0.003922, 0.258824]),
    (16, [0.754940, 0.154018, 0.290811]),
    (32, [0.866282, 0.290119, 0.297809]),
    (48, [0.942561, 0.405767, 0.268281]),
    (64, [0.974856, 0.557401, 0.322722]),
    (80, [0.992695, 0.709266, 0.402999]),
    (96, [0.995156, 0.832295, 0.506344]),
    (112, [0.997616, 0.926105, 0.625067]),
    (128, [0.998078, 0.999231, 0.746021]),
    (144, [0.936563, 0.974625, 0.650058]),
    (160, [0.838447, 0.934948, 0.608997]),
    (176, [0.693272, 0.875894, 0.638524]),
    (192, [0.527336, 0.810611, 0.645213]),
    (208, [0.368012, 0.725106, 0.661822]),
    (224, [0.240062, 0.582391, 0.720877]),
    (240, [0.267128, 0.441292, 0.697578]),
    (255, [0.368627, 0.309804, 0.635294]),
];

fn read_source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(GRADIENTS)
        .join(format!("{name}.wgsl"));
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn parse_vector(text: &str) -> [f32; 3] {
    let values: Vec<f32> = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse()
                .unwrap_or_else(|error| panic!("parse {part:?} in vec3<f32>({text}): {error}"))
        })
        .collect();
    values
        .try_into()
        .unwrap_or_else(|values| panic!("vec3<f32>({text}) holds {values:?}"))
}

fn read_coefficients(source: &str) -> Vec<[f32; 3]> {
    let mut coefficients = Vec::new();
    loop {
        let prefix = format!("let c{} = vec3<f32>(", coefficients.len());
        let Some(start) = source.find(&prefix) else {
            break;
        };
        let rest = &source[start + prefix.len()..];
        let end = rest.find(");").expect("a coefficient ends with );");
        coefficients.push(parse_vector(&rest[..end]));
    }
    coefficients
}

fn read_stops(source: &str) -> Vec<[f32; 3]> {
    let start = source.find("var stops = array<").expect("the stops array");
    let end = start
        + source[start..]
            .find(");")
            .expect("the stops array ends with );");
    source[start..end]
        .split("vec3<f32>(")
        .skip(1)
        .map(|entry| parse_vector(&entry[..entry.find(')').expect("a stop ends with )")]))
        .collect()
}

/// Expects each line the CPU model mirrors.
/// A change to the shader's structure then fails here, not against a stale model.
fn expect_lines(name: &str, source: &str, lines: &[String]) {
    for line in lines {
        assert!(
            source.contains(line.as_str()),
            "{name}.wgsl lacks the line `{line}`"
        );
    }
}

fn evaluate_polynomial(coefficients: &[[f32; 3]], t: f32) -> [f32; 3] {
    let x = t.clamp(0.0, 1.0) * 2.0 - 1.0;
    let mut color = [0.0f32; 3];
    for coefficient in coefficients.iter().rev() {
        for channel in 0..3 {
            color[channel] = coefficient[channel] + x * color[channel];
        }
    }
    color.map(|value| value.clamp(0.0, 1.0))
}

fn evaluate_stops(stops: &[[f32; 3]], t: f32) -> [f32; 3] {
    let x = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let index = (x as usize).min(stops.len() - 2);
    let blend = x - index as f32;
    std::array::from_fn(|channel| {
        let low = stops[index][channel];
        let high = stops[index + 1][channel];
        (low + (high - low) * blend) / 255.0
    })
}

/// Builds the CPU model of a colormap from its WGSL source.
fn load_colormap(colormap: &Colormap) -> Box<dyn Fn(f32) -> [f32; 3]> {
    let name = colormap.name;
    let source = read_source(name);
    let signature = format!("fn {name}(t: f32) -> vec3<f32> {{");
    match colormap.form {
        Form::Polynomial => {
            let coefficients = read_coefficients(&source);
            assert!(coefficients.len() > 1, "{name}.wgsl has no coefficients");
            let last = coefficients.len() - 1;
            let mut horner = format!("c{last}");
            for index in (0..last).rev() {
                horner = if index + 1 == last {
                    format!("c{index} + x * {horner}")
                } else {
                    format!("c{index} + x * ({horner})")
                };
            }
            expect_lines(
                name,
                &source,
                &[
                    signature,
                    "let x = clamp(t, 0.0, 1.0) * 2.0 - 1.0;".into(),
                    format!("let color = {horner};"),
                    "return clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));".into(),
                ],
            );
            Box::new(move |t| evaluate_polynomial(&coefficients, t))
        }
        Form::Stops => {
            let stops = read_stops(&source);
            assert!(stops.len() > 1, "{name}.wgsl has fewer than two stops");
            let count = stops.len();
            expect_lines(
                name,
                &source,
                &[
                    signature,
                    format!("var stops = array<vec3<f32>, {count}>("),
                    format!("let x = clamp(t, 0.0, 1.0) * {}.0;", count - 1),
                    format!("let i = min(u32(x), {}u);", count - 2),
                    "return mix(stops[i], stops[i + 1u], x - f32(i)) / 255.0;".into(),
                ],
            );
            Box::new(move |t| evaluate_stops(&stops, t))
        }
    }
}

// Story: each colormap draws matplotlib's colors, within a tolerance that fits its form.
#[test]
fn colormaps_match_matplotlib() {
    let mut failures = Vec::new();
    for colormap in &COLORMAPS {
        let evaluate = load_colormap(colormap);
        let mut worst = 0.0f32;
        for &(row, expected) in colormap.rows {
            let t = row as f32 / 255.0;
            let color = evaluate(t);
            let error = (0..3)
                .map(|channel| (color[channel] - expected[channel]).abs())
                .fold(0.0f32, f32::max);
            worst = worst.max(error);
            if error > colormap.tolerance {
                failures.push(format!(
                    "{}({t:.4}) is {color:?}, matplotlib's row {row} is {expected:?}",
                    colormap.name
                ));
            }
        }
        println!("{}: max error {worst:.5}", colormap.name);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// Story: each colormap composes into a fragment shader by its registry slug.
#[test]
fn colormaps_compose_by_slug() {
    for colormap in &COLORMAPS {
        let name = colormap.name;
        let slug = format!("gradient/{name}");
        let fragment = format!(
            "{FULLSCREEN}
@fragment fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {{
    return vec4<f32>({name}(position.x / 256.0), 1.0);
}}"
        );
        let shader = Shader::new([slug.as_str(), fragment.as_str()]);
        assert!(
            shader.is_ok(),
            "{slug} fails to compose: {:?}",
            shader.err()
        );
    }
}
