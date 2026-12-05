// Builds the Rust tab of every playground demo against this checkout and runs it headless.
//
// Usage:
//   ./fc playground_demos [ids...] [--frames <n>] [--size <width>x<height>] [--release] [--timeout <s>]
//
// The playground's Rust tab shows a demo's setup and frame functions with no fn main,
// as generateCode in docs/website/src/playground/codegen.js writes them. This tool
// imports the demos the playground offers, takes that Rust text as the page first
// shows it, and appends a main that calls setup once and frame on every frame. The
// main draws into a TextureTarget, since frame takes any Target, so no window opens.
//
// Each demo becomes one bin of a scratch crate in target/playground, a folder git
// ignores. Its folder holds the program, its WGSL files, and the site files its main.js
// loads, such as a glTF model, next to the program as the other language tabs expect.
// The bin runs from that folder. The crate depends on fragmentcolor by path and builds
// into this checkout's target directory, or the one that CARGO_TARGET_DIR names.
//
// A demo fails when its program doesn't build, when setup or frame returns an error,
// when it crashes or runs past the timeout, or when a GPU error reaches the file that
// FC_GPU_ERROR_LOG names. Reading the last frame back waits for the GPU, so every
// error a demo raises is in that file by the time the bin exits.

import { spawn, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { registerHooks } from "node:module";
import path from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const SITE = path.join(ROOT, "docs/website");
const PUBLIC = path.join(SITE, "public");
const CRATE = path.join(ROOT, "target/playground");
const TARGET_DIR = path.resolve(process.env.CARGO_TARGET_DIR || path.join(ROOT, "target"));

// Frames a demo draws, at 60 frames per second of demo time. A compute demo keeps
// its state in storage buffers from one frame to the next, so it runs ten seconds.
// Evolution's creatures start in half the slots and fill them all by frame 300, then
// births keep pace with deaths. The other demos depend mostly on time and run one second.
const FRAMES = { compute: 600, other: 60 };
const SIZE = [640, 360];
const TIMEOUT = 900;

// Crates a demo's `use` lines name that the scratch crate never depends on.
const BUILTIN = new Set(["std", "core", "alloc", "crate", "self", "super", "fragmentcolor", "pollster"]);

// Colors for a terminal, or where CARGO_TERM_COLOR asks for them as CI does.
const COLOR = Boolean(process.stdout.isTTY) || process.env.CARGO_TERM_COLOR === "always";
const GREEN = COLOR ? "\x1b[1;32m" : "";
const RED = COLOR ? "\x1b[1;31m" : "";
const YELLOW = COLOR ? "\x1b[1;33m" : "";
const RESET = COLOR ? "\x1b[0m" : "";

main().catch((error) => {
  console.error(`playground_demos: ${error.message}`);
  process.exit(1);
});

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) return printHelp();

  const { demos, generateCode } = await loadPlayground(readVersion());
  const chosen = pickDemos(demos, options.ids);
  const programs = chosen.map((demo) => writeProgram(demo, generateCode));
  writeCrate(programs.filter((program) => program.source));

  const runnable = programs.filter((program) => program.source);
  const built = runnable.length ? await build(runnable, options) : { library: [] };
  if (built.library.length) {
    console.error(`\n${RED}fragmentcolor or a dependency failed to build, so no demo ran.${RESET}`);
    for (const message of built.library) console.error(message);
    process.exit(1);
  }

  console.log(`\nrunning ${programs.length} playground demos`);
  for (const program of programs) runProgram(program, options);
  report(programs);
}

function printHelp() {
  const text = [
    "Usage: ./fc playground_demos [ids...] [options]",
    "",
    "Builds the Rust program of each playground demo, every demo by default, and runs it",
    "headless into a TextureTarget. Fails when a build fails, setup or frame returns an",
    "error, a demo crashes or times out, or a GPU error reaches FC_GPU_ERROR_LOG.",
    "",
    `  --frames <n>            frames per demo (default ${FRAMES.compute} for compute demos, ${FRAMES.other} for the rest)`,
    `  --size <width>x<height> the target's size in pixels (default ${SIZE.join("x")})`,
    "  --release               build the demos optimized",
    `  --timeout <s>           seconds a demo may run (default ${TIMEOUT})`,
  ];
  console.log(text.join("\n"));
}

function parseArgs(args) {
  const options = { ids: [], frames: null, size: SIZE, release: false, timeout: TIMEOUT, help: false };
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    if (arg === "help" || arg === "-h" || arg === "--help") options.help = true;
    else if (arg === "--release") options.release = true;
    else if (arg === "--frames") options.frames = readCount(arg, args[++i]);
    else if (arg === "--timeout") options.timeout = readCount(arg, args[++i]);
    else if (arg === "--size") options.size = readSize(args[++i]);
    else if (arg.startsWith("--")) throw new Error(`unknown option ${arg}`);
    else options.ids.push(arg);
  }
  return options;
}

function readCount(option, text) {
  const count = Number(text);
  if (!Number.isInteger(count) || count < 1) throw new Error(`${option} takes a whole number above 0, got ${text}`);
  return count;
}

function readSize(text) {
  const match = /^(\d+)x(\d+)$/.exec(text ?? "");
  if (!match || Number(match[1]) < 1 || Number(match[2]) < 1) throw new Error(`--size takes <width>x<height>, got ${text}`);
  return [Number(match[1]), Number(match[2])];
}

// The crate version in Cargo.toml, the release these programs build against.
function readVersion() {
  const manifest = readFileSync(path.join(ROOT, "Cargo.toml"), "utf8");
  const match = /^\[package\][^[]*?^version\s*=\s*"([^"]+)"/m.exec(manifest);
  if (!match) throw new Error("Cargo.toml has no package version");
  return match[1];
}

// The demos the playground offers and its code writer. runtime.js reads the release
// the site loads from fragmentcolor's package.json, and here that release is this
// checkout's, so the import needs no node_modules.
async function loadPlayground(version) {
  registerHooks({
    resolve(specifier, context, nextResolve) {
      if (specifier !== "fragmentcolor/package.json") return nextResolve(specifier, context);
      const text = JSON.stringify(version);
      const source = `export const version = ${text}; export default { version: ${text} };`;
      return { url: `data:text/javascript,${encodeURIComponent(source)}`, shortCircuit: true };
    },
  });
  const playground = path.join(SITE, "src/playground");
  const { DEMOS } = await import(pathToFileURL(path.join(playground, "demos/index.js")).href);
  const { generateCode } = await import(pathToFileURL(path.join(playground, "codegen.js")).href);
  return { demos: DEMOS, generateCode };
}

function pickDemos(demos, ids) {
  if (!ids.length) return demos;
  return ids.map((id) => {
    const demo = demos.find((candidate) => candidate.id === id);
    if (!demo) throw new Error(`no demo "${id}". The demos are: ${demos.map((known) => known.id).join(", ")}`);
    return demo;
  });
}

// One demo's Rust program with a headless main, the files it reads, and the crates it uses.
// A program the harness can't call keeps its reason in `skip` or `problem` and no source.
function writeProgram(demo, generateCode) {
  const program = { demo, id: demo.id, bin: `playground-${demo.id}`, dir: path.join(CRATE, "demos", demo.id) };
  // The state host.js hands generateCode when a demo opens, before any edit.
  const model = {
    kind: demo.kind,
    library: demo.library,
    files: Object.keys(demo.files ?? {}),
    values: Object.entries(demo.values ?? {}),
    frame: demo.frame ?? {},
    demo,
  };
  const code = generateCode(model);
  const setup = readSignature(code.rust, "setup");
  const frame = readSignature(code.rust, "frame");
  if (!setup && !frame) {
    program.skip = code.rust.trim();
    return program;
  }
  try {
    if (!setup || !frame) throw new Error(`the Rust program has no ${setup ? "frame" : "setup"} function`);
    program.source = `${code.rust.trimEnd()}\n\n${writeMain(setup, frame)}`;
  } catch (error) {
    program.problem = error.message;
    return program;
  }
  program.files = { ...demo.files };
  program.assets = findAssets(code.js);
  program.crates = findCrates(code.rust);
  program.frames = FRAMES[demo.kind] ?? FRAMES.other;
  return program;
}

// The files under docs/website/public that main.js loads by their site path.
function findAssets(js) {
  const assets = new Set();
  for (const [, url] of js.matchAll(/["'`](\/[^"'`\s?#]+\.[A-Za-z0-9]+)["'`]/g)) {
    const file = path.join(PUBLIC, url);
    if (existsSync(file)) assets.add(file);
  }
  return [...assets];
}

// The crates a program names in its `use` lines, beyond std and fragmentcolor.
// A lowercase name the program declares with `mod` is its own module.
function findCrates(rust) {
  const modules = new Set([...rust.matchAll(/^\s*(?:pub\s+)?mod\s+(\w+)/gm)].map((match) => match[1]));
  const crates = new Set();
  for (const [, name] of rust.matchAll(/^\s*(?:pub\s+)?(?:use|extern\s+crate)\s+(?:::)?([a-z_][a-z0-9_]*)\b/gm)) {
    if (!BUILTIN.has(name) && !modules.has(name)) crates.add(name);
  }
  return [...crates];
}

// `fn name(...)` in `source`: whether it is async, its parameters, the type it
// returns, and whether that type is a Result. Null when the program has no such fn.
function readSignature(source, name) {
  const head = new RegExp(String.raw`^(async\s+)?fn\s+${name}\s*\(`, "m").exec(source);
  if (!head) return null;
  const open = head.index + head[0].length;
  const close = findClose(source, open);
  const params = splitTopLevel(source.slice(open, close)).map(readParam);
  const tail = /^\s*->\s*([^{]+?)\s*(?:where\b[^{]*)?\{/.exec(source.slice(close + 1));
  const output = tail ? tail[1].trim() : "()";
  const result = /^Result\s*<([\s\S]*)>$/.exec(output);
  const value = result ? splitTopLevel(result[1])[0] : output;
  return { name, async: Boolean(head[1]), params, value: value.replace(/\s+/g, " "), fallible: Boolean(result) };
}

// The index of the parenthesis that closes the one before `open`.
function findClose(source, open) {
  let depth = 1;
  for (let i = open; i < source.length; i++) {
    if (source[i] === "(") depth++;
    else if (source[i] === ")" && --depth === 0) return i;
  }
  throw new Error("a signature never closes its parameter list");
}

// `text` split at the commas outside any brackets, angle brackets included.
function splitTopLevel(text) {
  const parts = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const char = text[i];
    if (char === "-" && text[i + 1] === ">") i++;
    else if ("([{<".includes(char)) depth++;
    else if (")]}>".includes(char)) depth--;
    else if (char === "," && depth === 0) {
      parts.push(text.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map((part) => part.trim()).filter(Boolean);
}

function readParam(text) {
  let depth = 0;
  for (let i = 0; i < text.length; i++) {
    const char = text[i];
    if ("([{<".includes(char)) depth++;
    else if (")]}>".includes(char)) depth--;
    else if (char === ":" && depth === 0 && text[i + 1] !== ":" && text[i - 1] !== ":") {
      const pattern = text.slice(0, i).trim();
      const type = text.slice(i + 1).trim().replace(/\s+/g, " ");
      return { name: pattern.replace(/^mut\s+/, "").replace(/^_+/, ""), type };
    }
  }
  throw new Error(`can't read the parameter "${text}"`);
}

// What frame gets each tick in the playground, by parameter name: seconds since
// setup, the canvas size, and the pointer, all in pixels. Each entry spells the
// value for the types a program may give that parameter.
const INPUTS = {
  time: { variable: "time", types: { f32: "time", f64: "f64::from(time)" } },
  size: { variable: "size", types: { "[f32; 2]": "size", "[f64; 2]": "size.map(f64::from)", "[u32; 2]": "[width, height]" } },
  pointer: { variable: "pointer", types: { "[f32; 2]": "pointer", "[f64; 2]": "pointer.map(f64::from)" } },
};
INPUTS.resolution = INPUTS.size;
INPUTS.mouse = INPUTS.pointer;

// The expression main passes for one parameter of setup or frame. The state is what
// setup returned, and the renderer and the target are main's own. Time, size, and pointer
// go by name, and any other parameter, such as a gesture or the keys held, takes its default.
function writeArgument({ name, type }, state) {
  const borrow = /^&\s*mut\b/.test(type) ? "&mut " : type.startsWith("&") ? "&" : "";
  const bare = type.replace(/^&\s*(mut\s+)?/, "");
  if (state && bare === state) return `${borrow}state`;
  if (/^(fragmentcolor::)?Renderer$/.test(bare)) return `${borrow}renderer`;
  if (/^((impl|dyn)\s+)?(fragmentcolor::)?\w*Target$/.test(bare)) return `${borrow}target`;
  const input = INPUTS[name];
  if (!input) return `${borrow}Default::default()`;
  const value = input.types[type];
  if (!value) throw new Error(`frame takes ${name} as ${type}, and the harness passes ${Object.keys(input.types).join(", ")}`);
  return value;
}

// A main that runs the program headless: setup once, then frame `frames` times at
// 60 frames per second into a TextureTarget, with the pointer circling the middle.
// It takes the frame count, the width, and the height as its arguments.
function writeMain(setup, frame) {
  const setupArgs = setup.params.map((param) => writeArgument(param, null));
  const frameArgs = frame.params.map((param) => writeArgument(param, setup.value));
  const used = [...setupArgs, ...frameArgs].join(" ");
  const uses = (word) => new RegExp(String.raw`\b${word}\b`).test(frameArgs.join(" "));
  const binding = (word) => (used.includes(`&mut ${word}`) ? `mut ${word}` : word);
  const call = (signature, args, label) => {
    const text = `${signature.name}(${args.join(", ")})${signature.async ? ".await" : ""}`;
    return signature.fallible ? `${text}\n        .map_err(|error| format!("${label}: {error}"))?` : text;
  };

  const lines = [
    "// Added by ./fc playground_demos, which runs this program headless.",
    "// main calls setup once, then frame once per frame into a TextureTarget.",
    "fn main() -> std::process::ExitCode {",
    "    match pollster::block_on(run_headless()) {",
    "        Ok(()) => std::process::ExitCode::SUCCESS,",
    "        Err(error) => {",
    '            eprintln!("{error}");',
    "            std::process::ExitCode::FAILURE",
    "        }",
    "    }",
    "}",
    "",
    "async fn run_headless() -> Result<(), String> {",
    "    let numbers = std::env::args()",
    "        .skip(1)",
    '        .map(|text| text.parse::<u32>().map_err(|error| format!("{text}: {error}")))',
    "        .collect::<Result<Vec<u32>, String>>()?;",
    "    let [frames, width, height] = numbers[..] else {",
    '        return Err("expected the frame count, the width and the height".to_string());',
    "    };",
    `    let ${binding("renderer")} = fragmentcolor::Renderer::new();`,
    `    let ${binding("target")} = renderer`,
    "        .create_texture_target([width, height])",
    "        .await",
    '        .map_err(|error| format!("create_texture_target: {error}"))?;',
  ];
  const needsPointer = uses("pointer");
  if (uses("size") || needsPointer) lines.push("    let size = [width as f32, height as f32];");
  const start = call(setup, setupArgs, "setup");
  lines.push(uses("state") ? `    let ${binding("state")} = ${start};` : `    ${start};`);
  lines.push("    for index in 0..frames {");
  if (uses("time") || needsPointer) lines.push("        let time = index as f32 / 60.0;");
  if (needsPointer) {
    lines.push(
      "        let angle = time * std::f32::consts::TAU / 4.0;",
      "        let radius = size[0].min(size[1]) / 4.0;",
      "        let pointer = [",
      "            size[0] / 2.0 + radius * angle.cos(),",
      "            size[1] / 2.0 + radius * angle.sin(),",
      "        ];",
    );
  }
  const tick = call(frame, frameArgs, "frame {index}").replace(/\n/g, "\n    ");
  lines.push(`        ${tick};`, "    }");
  lines.push(
    "    // Reading the last frame back waits for the GPU, so every GPU error is in the log.",
    "    fragmentcolor::Target::get_image(&target)",
    "        .await",
    '        .map_err(|error| format!("get_image: {error}"))?;',
    "    Ok(())",
    "}",
    "",
  );
  return lines.join("\n");
}

// The scratch crate: one bin per demo, in a folder that holds its program and files.
function writeCrate(programs) {
  rmSync(path.join(CRATE, "demos"), { recursive: true, force: true });
  mkdirSync(CRATE, { recursive: true });
  const crates = new Set(programs.flatMap((program) => program.crates));
  const locked = readLockedNames();
  const dependencies = [...crates].sort().map((name) => {
    const hyphened = name.replace(/_/g, "-");
    return `${locked.has(name) || !locked.has(hyphened) ? name : hyphened} = "*"`;
  });
  const manifest = [
    "# Written by ./fc playground_demos on every run. Each bin is one playground demo.",
    "[package]",
    'name = "playground-demos"',
    'version = "0.0.0"',
    'edition = "2024"',
    "publish = false",
    "",
    "# Its own workspace, outside the repository's.",
    "[workspace]",
    "",
    "[dependencies]",
    `fragmentcolor = { path = ${JSON.stringify(ROOT)} }`,
    'pollster = "*"',
    ...dependencies,
    "",
    ...programs.flatMap((program) => [
      "[[bin]]",
      `name = ${JSON.stringify(program.bin)}`,
      `path = ${JSON.stringify(`demos/${program.id}/main.rs`)}`,
      "",
    ]),
  ];
  writeFileSync(path.join(CRATE, "Cargo.toml"), manifest.join("\n"));
  // The repository's lockfile keeps every crate at the version the library builds with.
  copyFileSync(path.join(ROOT, "Cargo.lock"), path.join(CRATE, "Cargo.lock"));
  for (const program of programs) {
    mkdirSync(program.dir, { recursive: true });
    writeFileSync(path.join(program.dir, "main.rs"), program.source);
    for (const [name, text] of Object.entries(program.files)) writeFileSync(path.join(program.dir, name), text);
    for (const asset of program.assets) copyFileSync(asset, path.join(program.dir, path.basename(asset)));
  }
}

function readLockedNames() {
  const lock = readFileSync(path.join(ROOT, "Cargo.lock"), "utf8");
  return new Set([...lock.matchAll(/^name = "([^"]+)"/gm)].map((match) => match[1]));
}

// Builds every bin in one cargo call that keeps going past a failure. Each program
// gets its executable or the errors that stopped it. Errors in any other crate come
// back in `library`, since they stop every demo.
async function build(programs, options) {
  const args = ["build", "--keep-going", `--message-format=${COLOR ? "json-diagnostic-rendered-ansi" : "json"}`];
  if (options.release) args.push("--release");
  for (const program of programs) args.push("--bin", program.bin);
  console.log(`playground_demos: building ${programs.length} demos in ${path.relative(ROOT, CRATE)}`);

  const byBin = new Map(programs.map((program) => [program.bin, program]));
  for (const program of programs) program.errors = [];
  const library = [];
  const child = spawn("cargo", args, {
    cwd: CRATE,
    env: { ...process.env, CARGO_TARGET_DIR: TARGET_DIR },
    stdio: ["ignore", "pipe", "inherit"],
  });
  for await (const line of createInterface({ input: child.stdout })) {
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      console.log(line);
      continue;
    }
    const program = byBin.get(message.target?.name);
    if (message.reason === "compiler-artifact" && program && message.executable) {
      program.executable = message.executable;
    } else if (message.reason === "compiler-message") {
      const { level, rendered } = message.message;
      if (program) {
        process.stderr.write(rendered);
        if (level === "error") program.errors.push(rendered);
      } else if (level === "error") {
        library.push(rendered);
      }
    }
  }
  const status = await new Promise((resolve) => child.on("close", resolve));
  if (status !== 0 && !library.length && programs.every((program) => program.executable)) {
    library.push(`cargo build exited with status ${status}`);
  }
  return { library };
}

// Runs one demo's bin from its folder, with a GPU error log of its own.
function runProgram(program, options) {
  const label = `test ${program.id} ... `;
  if (program.skip) {
    console.log(`${label}${YELLOW}skipped${RESET} (no Rust program)`);
    return;
  }
  if (program.problem) {
    program.failure = `the harness can't call this program: ${program.problem}`;
    console.log(`${label}${RED}FAILED${RESET} (harness)`);
    return;
  }
  if (!program.executable) {
    const errors = program.errors?.length ? program.errors.join("\n") : "cargo built no executable for it";
    program.failure = `build failed\n\n${errors}`;
    console.log(`${label}${RED}FAILED${RESET} (build)`);
    return;
  }

  const frames = options.frames ?? program.frames;
  const log = path.join(program.dir, "gpu-errors.log");
  rmSync(log, { force: true });
  process.stdout.write(label);
  const started = Date.now();
  const run = spawnSync(program.executable, [frames, ...options.size].map(String), {
    cwd: program.dir,
    env: { ...process.env, FC_GPU_ERROR_LOG: log, FC_RUNNER: "playground_demos", FC_CURRENT_TEST: program.id },
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    timeout: options.timeout * 1000,
  });
  const seconds = ((Date.now() - started) / 1000).toFixed(1);
  const output = `${run.stdout ?? ""}${run.stderr ?? ""}`.trim();
  const gpuErrors = existsSync(log) ? readFileSync(log, "utf8").trim() : "";

  const problems = [];
  if (run.error?.code === "ETIMEDOUT") problems.push(`timed out after ${options.timeout} s`);
  else if (run.error) problems.push(`couldn't start: ${run.error.message}`);
  else if (run.signal) problems.push(`stopped by ${run.signal}`);
  else if (run.status !== 0) problems.push(`exited with status ${run.status}`);
  if (problems.length && output) problems.push(output);
  if (gpuErrors) problems.push(`GPU errors:\n${gpuErrors}`);

  if (problems.length) {
    program.failure = problems.join("\n\n");
    console.log(`${RED}FAILED${RESET} (${frames} frames, ${seconds} s)`);
  } else {
    program.passed = true;
    console.log(`${GREEN}ok${RESET} (${frames} frames, ${seconds} s)`);
  }
}

function report(programs) {
  const failed = programs.filter((program) => program.failure);
  const passed = programs.filter((program) => program.passed).length;
  const skipped = programs.filter((program) => program.skip).length;
  if (failed.length) {
    console.log("\nfailures:");
    for (const program of failed) {
      const source = path.relative(ROOT, path.join(program.dir, "main.rs"));
      console.log(`\n---- ${program.id} (${source}) ----\n${program.failure}`);
    }
    console.log(`\nfailures: ${failed.map((program) => program.id).join(", ")}`);
  }
  const verdict = failed.length ? `${RED}FAILED${RESET}` : `${GREEN}ok${RESET}`;
  console.log(`\ntest result: ${verdict}. ${passed} passed; ${failed.length} failed; ${skipped} skipped`);
  if (failed.length) process.exit(1);
}
