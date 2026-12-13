# Local models: llama.cpp on Vulkan, and the Hugging Face CLI to fetch them.
#
# On an AMD APU with a large unified memory pool, Vulkan can address more of
# system RAM as VRAM if you raise the GTT and TTM limits. Size them to the
# share of RAM you want reservable, and keep enough for the system. On a
# 64 GiB machine, this reserves about 56 GiB:
#
#   boot.kernelParams = [ "amdgpu.gttsize=57344" "ttm.pages_limit=14680064" ];
#
# That is a host decision, so it lives (commented) here, not in any host.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
{
  options.hallow.circles.ai.enable = lib.mkEnableOption "the ai circle";

  config = lib.mkIf config.hallow.circles.ai.enable {
    home-manager.users.${user}.home.packages = with pkgs; [
      llama-cpp-vulkan
      (python3Packages.toPythonApplication python3Packages.huggingface-hub)
    ];
  };
}
