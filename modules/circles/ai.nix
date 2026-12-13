# Local models: llama.cpp on Vulkan, and the Hugging Face CLI to fetch them.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
let
  cfg = config.hallow.circles.ai;
  # The TTM limits count 4 KiB pages: 262144 of them make a GiB.
  pages = cfg.gttGiB * 262144;
in
{
  options.hallow.circles.ai = {
    enable = lib.mkEnableOption "the ai circle";

    gttGiB = lib.mkOption {
      type = lib.types.nullOr lib.types.ints.positive;
      default = null;
      example = 48;
      description = ''
        How much system RAM, in GiB, the GPU may map (its GTT limit). On an
        AMD APU this is how much of a model Vulkan can hold. It is a ceiling,
        not a reservation: the system keeps using the RAM until a model
        claims it. Leave room for the system itself. null keeps the
        kernel's own limit.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    # amdgpu.gttsize is deprecated in favour of ttm.pages_limit, so only the
    # TTM limits are set.
    boot.kernelParams = lib.optionals (cfg.gttGiB != null) [
      "ttm.pages_limit=${toString pages}"
      "ttm.page_pool_size=${toString pages}"
    ];

    home-manager.users.${user}.home.packages = with pkgs; [
      llama-cpp-vulkan
      (python3Packages.toPythonApplication python3Packages.huggingface-hub)
    ];
  };
}
