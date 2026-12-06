# Verify a Blyx compiler release

The hosted language compiler and standalone Direct compiler have independent version numbers. Follow the tag for the product you downloaded. The hosted [v0.6.0 release](https://github.com/Rahulchaube1/blyxxxx/releases/tag/v0.6.0) contains native archives and standalone toolchain managers for Windows x64, Linux x64/ARM64 and macOS Intel/Apple Silicon. The signed provenance bundle covers those ten files and the checksum manifest. [Direct 0.6.0](https://github.com/Rahulchaube1/blyxxxx/releases/tag/direct-v0.6.0) has Linux x64 and Windows x64 archives.

## Install a dated nightly

Use the toolchain manager to try the newest published preview and return to the stable compiler.

~~~sh
blyxup install stable
blyxup install nightly
blyxup default
blyx --version
blyxup default stable
blyx --version
~~~

To reproduce a run, replace `nightly` with its exact `nightly-YYYY-MM-DD` tag. Set `BLYXUP_HOME` before starting to give an experiment its own install directory. A nightly archive includes `RELEASE.json` with its tag, compiler banner and source commit. The dated compiler uses the same five release runners and signing workflow as stable. GitHub lists it as a prerelease. `blyxup install stable` continues to resolve stable tags.

## Archive checksums

Download an archive and `SHA256SUMS` from the **same tag**. On Linux run the following from the directory containing the files. The command checks downloaded archive bytes against the corresponding published line. At least one listed file must be present.

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

On macOS run `shasum -a 256 <archive>` and compare the full digest and name with `SHA256SUMS`. In PowerShell use `Get-FileHash -Algorithm SHA256 -LiteralPath <archive>`. A checksum detects a changed download. An attestation also identifies the repository and workflow that produced the file.

## Signed build provenance

For a tag that includes `provenance.sigstore.json`, verify the downloaded archive with GitHub CLI. `$archive` below is the local file path. Set `$tag` to the exact tag you expected to install. This constrains the source ref independently of the downloaded metadata.

```sh
gh attestation verify "$archive" --repo Rahulchaube1/blyxxxx \
  --signer-workflow Rahulchaube1/blyxxxx/.github/workflows/release.yml \
  --source-ref "refs/tags/$tag" --bundle provenance.sigstore.json
```

For standalone Direct use the same command with `direct-compiler.yml` as the signing workflow. Run it against `SHA256SUMS` or the Direct bootstrap records to verify those files individually. The workflows attest the actual archive bytes and checksum manifest together, after tests and immediately before publication. The bundle belongs to its particular release. Earlier tags without a bundle retain their original checksum-based verification. [GitHub CLI attestation options](https://cli.github.com/manual/gh_attestation_verify)

## Bootstrap evidence

The Direct compiler builds another copy of itself from `compiler/blyxc/bootstrap/compiler.blyx`. A previous compiler can emit different instruction sequences than the new compiler. The release build checks that consecutive generations produced by the new compiler agree byte for byte. For the numerical compiler bundled with the hosted language, the CI job starts from the bundled compiler and additionally requires the very first rebuild to equal the second.

```sh
mkdir -p target
install -m 755 compiler/blyxc/bootstrap/prebuilt/linux-x86_64.bin target/seed
python3 tools/test-self-host.py target/seed --require-stage1 --proof target/bootstrap.json
```

On Windows copy `windows-x86_64.bin` to `target/seed.exe` and use that path in the Python command. The runner empties the executable search path, compiles three times and runs the resulting programs. Its JSON records the source SHA-256, the byte length and digest for stage zero through stage three, and the individual equality checks. The hosted release additionally uses `tools/verify-bundled-selfhost.py` to rebuild the bundled executable from a checksum-pinned public Direct release. Fixed-point equality establishes repeatability from a specified seed. A diverse bootstrap from an independently implemented compiler is a separate property.

## Release targets

The hosted release workflow builds, tests and runs a numerical example on the matching runner for each configured target. Linux ARM64 and Intel macOS archives first become available when a tag containing those jobs successfully publishes them. A macOS or ARM64 hosted driver can interpret Blyx source. Self-hosted native generation is implemented for Windows and Linux x86-64. [Hosted release workflow](../.github/workflows/release.yml) · [Direct release workflow](../.github/workflows/direct-compiler.yml)

| Hosted target | Archive |
| --- | --- |
| `x86_64-unknown-linux-gnu` | `.tar.gz` |
| `aarch64-unknown-linux-gnu` | `.tar.gz` |
| `x86_64-apple-darwin` | `.tar.gz` |
| `aarch64-apple-darwin` | `.tar.gz` |
| `x86_64-pc-windows-msvc` | `.zip` |
