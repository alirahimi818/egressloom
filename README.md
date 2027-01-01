# EgressLoom

EgressLoom is a Rust preview for inspecting and masking sensitive values in
structured AI requests. It supports offline JSON inspection and isolated client
self-tests. **It does not intercept system traffic or protect live accounts.**

## Try it locally

With Rust, Cargo and Make installed, run from the project root:

    make self-test
    make inspect INPUT=examples/offline/request.json
    make panel

Open the [local panel](panel/index.html) after generating its report. The panel
shows synthetic examples and exports client settings. It does not activate a proxy.

- [Native package previews](packaging/README.md)
- [Offline inspection and limitations](docs/offline.md)
- [Client settings and diagnostics](docs/client-lifecycle.md)
- [Detector packs](docs/packs.md)
- [Development](CONTRIBUTING.md)

[MIT license](LICENSE)
