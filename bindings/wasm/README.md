# Signal core: WebAssembly bindings

WebAssembly build of [signal-core](https://github.com/chethandvg/signal-core) for browsers and Node. Function names and argument order match the Rust crate. Results are not bit for bit the native build's, because WebAssembly has its own math library, but both reproduce the shared golden vectors in CI: within 1e-12, and exactly for white and TPDF noise and WAV bytes.

```bash
npm install @chethandvg/signal-core
```

In Node the package is ready as soon as it is loaded, with `require` or with `import`:

```js
const lib = require("@chethandvg/signal-core");
console.log(lib.version()); // "0.1.1"
```

The `/web` build is for browsers. It is an ES module that fetches its `.wasm` file from beside itself, so wait for its default export once before calling anything. The bare name below needs a bundler or an import map; a page can also import the file by its path, `pkg/web/signal_core_wasm.js`. A bundler that builds for browsers gets this build for the package's bare name too.

```js
import init, * as lib from "@chethandvg/signal-core/web";

await init();
console.log(lib.version()); // "0.1.1"
```

If your bundler does not copy the `.wasm` file for you, import it by its path, `@chethandvg/signal-core/pkg/web/signal_core_wasm_bg.wasm`, and hand its address to the default export: `await init({ module_or_path: url })`.

Both builds come with TypeScript declarations.

## Building from source

These steps are for a clone of the repository, in `bindings/wasm`; the installed package holds only the two builds.

```bash
npm install
npm run build   # pkg/web for browsers, pkg/node for Node
npm test
```

Building needs Rust with the `wasm32-unknown-unknown` target and the `wasm-bindgen` CLI at the version pinned in `Cargo.toml`.
