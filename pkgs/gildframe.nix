# Gildframe, the estate's palette tool, built from source. It has no releases
# yet, so the flake takes its source as an input (the palette decision); flake.lock pins
# that input (the flake-lock decision). It isn't installed on any host: CI's
# nix job runs it to check that theme/palette.json hasn't drifted from
# Gildframe's estate.kdl.
{
  lib,
  rustPackages_1_100,
  src,
}:
# Gildframe needs Rust 1.100 (its rust-version); 26.11's default Rust is 1.99.
rustPackages_1_100.rustPlatform.buildRustPackage {
  pname = "gildframe";
  version = "0-unstable";
  inherit src;
  cargoLock.lockFile = "${src}/Cargo.lock";

  meta = {
    description = "Paints one colour palette into themes, mastheads and banners, and checks them";
    homepage = "https://github.com/vixygrey/gildframe";
    license = lib.licenses.mit;
    mainProgram = "gildframe";
  };
}
