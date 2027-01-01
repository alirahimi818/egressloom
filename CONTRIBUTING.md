# Contributing

Run `make help` for available targets. Use `make fmt` and `make check` before
submitting changes. The checks require Rust with rustfmt and Clippy, Python 3
and a native build toolchain. Python is not a runtime dependency.

Keep tests separate from runtime modules. Use only synthetic inputs. Include a
regression test for changed behavior and document unsupported cases. Never
commit private data, local experiments, comparison reports or credentials.

See the [pack contract](docs/packs.md), [generated test scenarios](docs/coverage/scenarios.md)
and [Git history coverage](docs/coverage/git-history.md). Use `make panel` to
refresh the local report after changing a pack.
