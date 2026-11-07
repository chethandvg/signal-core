# Signal core: WebAssembly bindings

WebAssembly build of [signal-core](https://github.com/chethandvg/signal-core) for browsers and Node. Function names and argument order match the Rust crate. Results are not bit for bit the native build's, because WebAssembly has its own math library, but both reproduce the shared golden vectors in CI: within 1e-12, and exactly for white and TPDF noise and WAV bytes.

```bash
npm install
npm run build   # pkg/web for browsers, pkg/node for Node
npm test
```

Building needs Rust with the `wasm32-unknown-unknown` target and the `wasm-bindgen` CLI at the version pinned in `Cargo.toml`.
