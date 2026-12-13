# Croft isn't in nixpkgs. This pins the upstream static (musl) release by
# sha256, from the release's own SHA256SUMS. Croft releases often; bump the
# version and hash together, from that file.
{
  lib,
  stdenvNoCC,
  fetchurl,
}:
stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "croft";
  version = "0.2.258";

  src = fetchurl {
    url = "https://github.com/vitali87/croft/releases/download/v${finalAttrs.version}/croft-x86_64-unknown-linux-musl.tar.gz";
    hash = "sha256-hTgfU8kzWS1ic5zo2wOccBUjRInhNuXtWnwuGQ5Wqa8=";
  };
  sourceRoot = "croft-x86_64-unknown-linux-musl";

  installPhase = ''
    runHook preInstall
    install -Dm755 croft "$out/bin/croft"
    runHook postInstall
  '';

  meta = {
    description = "VS Code-style IDE for the terminal";
    homepage = "https://croft.software/";
    license = lib.licenses.mit;
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "croft";
  };
})
