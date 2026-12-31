# Contributing

Thank you for looking into Eciton. It is an experiment, and the language can still change in any version. So before a
larger change, please open an issue first: it is no fun to write something that does not fit in the end.

## Reporting a bug

Say which version you use (`eciton version`), what you expected, and what happened instead. The smallest program that shows
the bug helps most. For a crash of the compiler, that program is all we need. Please report security problems
[in private](SECURITY.md).

## Building

You need Rust (stable) and, for the tests, Python 3 and Git. It is developed on Linux, on x86-64. Other systems than Linux do not work yet.

```sh
cargo build --release
cargo test --release
target/release/eciton run programs/crashes.etn
```

Always use `--release`, for the tests as well. Without it they are too slow.

## Before a pull request

```sh
ci/run.py                 # everything: warnings, tests, documentation, style, fuzzing, stress. About five minutes
ci/run.py --quick         # without the long ones
ci/run.py --merge         # what a merge needs for the last commit: only the documentation if just texts changed
```

It has to end with `all right`. There is no CI on GitHub yet, so please say in the pull request that you ran it.

- **A change of behavior comes with a test.** Whole programs are in `programs/`, and what they print is in `tests/expected/`.
- **It also comes with documentation**: the page in `docs/`, the `##` comment in `src/library/`, and a line in `CHANGELOG.md`
  under `## Unreleased`. All code in there is compiled and run by `eciton docs --check .`.
- **Do not edit `eciton-spec.md` and `eciton-blueprint.json`.** They are exported from
  [PL Studio](https://github.com/bllyanos/plstudio), where the language is designed. Say in the issue what should change.
- **Few dependencies.** Please ask before adding one. After any change of `Cargo.lock`, run `ci/licenses.py`.
- Everything is in English, with the usual terms and short sentences.

`README.md` says which folder has what, and `context.md` which decisions were made and why.

## License

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), without any additional terms or conditions.
