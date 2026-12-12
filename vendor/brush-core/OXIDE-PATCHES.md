# Oxide patch record

Upstream: [`brush-core` 0.6.0](https://crates.io/crates/brush-core/0.6.0), from
the Brush repository at commit `c10a42388bced8949a905fb784040ca31eb1ae93`.
The published crate source checksum from the workspace lockfile is
`396ad7b0278bde970da6598d0d2c11eac2516d2b17bae188d1e7ba8ab9a5e886`.
License: MIT; see [`LICENSE`](LICENSE).

Oxide keeps this small source patch because Brush's external-command dispatcher
is private and the public shell API has no command proxy hook. The patch adds
RTK routing at the resolved external-command dispatch point, bypasses RTK for
non-standalone I/O contexts, and records command-free dispatch timing. The
upstream `brush-core` crate dependencies remain pinned by the workspace
`Cargo.lock`.
