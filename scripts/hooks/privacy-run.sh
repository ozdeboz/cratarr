# The privacy check's binary for the hooks (0.20, server/crates/privacy/README.md): `cratarr-privacy` where it is
# installed, else built and run from this repository. Sourced by commit-msg and pre-push, with `top` set to the
# repository's root. A build that fails exits other than 0 or 1, read as no check made.
privacy_run() {
  if command -v cratarr-privacy >/dev/null 2>&1; then
    cratarr-privacy "$@"
  else
    cargo run -q --manifest-path "$top/server/Cargo.toml" -p cratarr-privacy -- "$@"
  fi
}
