# Set up `rsattle`

Three parts: the prover, the gate `cargo rsattle`, and a few lines in the crate. Only x86-64 Linux has been tried.

`rsattle` is not on crates.io. The commands below take it from https://github.com/ngmisl/rsattle. If there is a local copy, use that instead: `--path COPY/cargo-rsattle` in step 2, and `rsattle = { path = "COPY" }` in step 3.

## 1. The prover

`rsattle` uses Verus. This release needs Rust 1.100.1 from rustup next to your usual toolchain. It proves with that version, while you go on building with yours (1.88 or newer).

```sh
rustup toolchain install 1.100.1 --profile minimal
curl -LO https://github.com/verus-lang/verus/releases/download/release/0.2026.12.20.7c69201/verus-0.2026.12.20.7c69201-x86-linux.zip
unzip verus-0.2026.12.20.7c69201-x86-linux.zip
export PATH="$PWD/verus-x86-linux:$PATH"
```

There are also downloads that end in `arm64-linux`, `arm64-macos`, `x86-macos` and `x86-win`.

## 2. The gate

```sh
cargo install --locked --git https://github.com/ngmisl/rsattle cargo-rsattle
```

In CI, add `--rev` with a commit, so that the gate changes only when you want it to.

## 3. The crate

Best is a small library crate of its own for the proven core. In its `Cargo.toml`:

```toml
[features]
prove = ["dep:vstd", "rsattle/prove"]

[dependencies]
rsattle = { git = "https://github.com/ngmisl/rsattle" }
vstd = { version = "=0.0.0-2026-12-20-0236", optional = true }

[package.metadata.verus]
verify = true

[lints.rust]
unexpected_cfgs = { level = "warn", check-cfg = ['cfg(verus_only)'] }
```

`vstd` is the prover's library. An ordinary build never compiles it.

## 4. Every day

```sh
cargo rsattle accept    # writes CONTRACTS.md, for the owner to review. Works without the prover
cargo rsattle           # the gate: exit code 0 only if everything is proven and no promise changed
cargo rsattle -p NAME   # only one crate of a workspace
```

The first run takes about half a minute, because it builds the prover's library. After that, a small crate takes 1 to 3 seconds.

Run `cargo rsattle` in CI next to `cargo test`, and make the owner of the code the required reviewer of `CONTRACTS.md`, for example with a line in `CODEOWNERS`. Without that, whoever can change the code can also accept a weaker promise.

## A newer prover

Verus has a new release every week. There is no need to follow: the versions are pinned, and the proofs stay valid. To move, install the new release, take the `vstd` version from the first entry of `cargo verus toolchain list`, and change that one line in the crate. Then run `cargo rsattle`. Proofs can break in a new release, promises cannot change.

## If it does not run

| Message | What to do |
|---|---|
| `no crate here is set up for proofs` | Step 3 is missing, or you are in the wrong folder. |
| `the prover is not on your PATH` | Step 1: add the Verus folder to `PATH`. |
| `toolchain '1.100.1-…' is not installed` | `rustup toolchain install 1.100.1` |
| `Components are incompatible` | The `vstd` line does not belong to the installed Verus. |
