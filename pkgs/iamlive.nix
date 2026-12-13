# iamlive isn't in nixpkgs. This pins the upstream static release by sha256,
# from the release's own checksums file.
{
  lib,
  stdenvNoCC,
  fetchurl,
}:
stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "iamlive";
  version = "1.1.28";

  src = fetchurl {
    url = "https://github.com/iann0036/iamlive/releases/download/v${finalAttrs.version}/iamlive_${finalAttrs.version}_linux_amd64.tar.gz";
    hash = "sha256-rvHUHSfFuaUT8Llrn/XtD8nAds6lsCTVAxHmp2quE/c=";
  };
  sourceRoot = ".";

  installPhase = ''
    runHook preInstall
    install -Dm755 iamlive "$out/bin/iamlive"
    runHook postInstall
  '';

  meta = {
    description = "Generate an IAM policy from AWS calls, using client-side monitoring";
    homepage = "https://github.com/iann0036/iamlive";
    license = lib.licenses.mit;
    platforms = [ "x86_64-linux" ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
    mainProgram = "iamlive";
  };
})
