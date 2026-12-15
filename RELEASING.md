# Releasing Breadcrumb

The release workflow builds PyPI wheels for Apple silicon and Intel macOS, Linux x86-64 and ARM64 with glibc, and Windows x86-64. PyPI also gets a source distribution for platforms without a matching wheel. Building that distribution requires Rust 1.89 or later and a C compiler.

## Configure publishing once

- **PyPI.** Add a [pending Trusted Publisher](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/) for project `breadcrumb-py`, owner `poorvajasathasivam`, repository `crumb`, workflow filename `release.yml`, and environment `pypi`. Create the matching GitHub Actions environment.
- **crates.io.** Create a crates.io publishing token and store it as `CARGO_REGISTRY_TOKEN` in the repository's GitHub Actions environment named `crates-io`. For the first release, the token needs permission to publish a new crate. See the [Cargo publishing guide](https://doc.rust-lang.org/cargo/reference/publishing.html).
- **Homebrew.** The repository doubles as a Homebrew tap. Both the tap and its version tag must be accessible to the people installing it.

## Build and release

1. Keep the version in `Cargo.toml`, the root package entry in `Cargo.lock`, and the tag in `Formula/breadcrumb.rb` in sync. The Python package reads its version from Cargo.
2. Push the release commit to GitHub. Run **Release packages** from the Actions tab with both publishing options off to check the distributions.
3. Create and push the matching tag, such as `v0.1.0`. Homebrew installs from that tag once it is available.
4. Run **Release packages** again against that tag. Enable **Publish to PyPI** and **Publish to crates.io** for the registries you want to release to.
5. Verify each published install in a clean environment using the commands in the [quick start](README.md#quick-start).
