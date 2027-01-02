# Releasing

1. Set the new version in the root `Cargo.toml` (`[workspace.package]`), run `cargo check` to update `Cargo.lock`, and
   merge that to `main`.
2. Tag it and push the tag:

   ```bash
   git tag v0.2.0
   git push origin v0.2.0
   ```

The [release workflow](../.github/workflows/release.yml) then runs all checks, builds the binary and publishes a GitHub
release with the installer, the archive, their SHA-256 checksums and notes generated from the merged pull requests. It stops if the tag
and the version in `Cargo.toml` differ.
