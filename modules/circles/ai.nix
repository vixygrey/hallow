# Local models: llama.cpp on Vulkan serves them, and the Hugging Face CLI
# fetches them.
{
  config,
  inputs,
  lib,
  pkgs,
  user,
  ...
}:
let
  cfg = config.hallow.circles.ai;
  # The TTM limits count 4 KiB pages: 262144 of them make a GiB.
  pages = cfg.gttGiB * 262144;

  # 26.11's llama.cpp (v1.0.0) predates Inkling 2 support, so llama.cpp alone
  # comes from unstable. Hydra builds it, so it still arrives from the cache.
  llama-cpp =
    inputs.nixpkgs-unstable.legacyPackages.${pkgs.stdenv.hostPlatform.system}.llama-cpp-vulkan;
  hf = pkgs.python3Packages.toPythonApplication pkgs.python3Packages.huggingface-hub;

  modelsDir = "${config.users.users.${user}.home}/models";

  # Each model's files, pinned to a revision of its Hugging Face repo. To
  # update one, change its revision: the next login fetches it again.
  models = [
    {
      name = "mistral-small-3.2";
      repo = "unsloth/Mistral-Small-3.2-24B-Instruct-2506-GGUF";
      revision = "b750ec2299225e492f1bd27cab88a0a595fa848f";
      files = [
        "Mistral-Small-3.2-24B-Instruct-2506-UD-Q4_K_XL.gguf"
        "mmproj-F16.gguf"
      ];
    }
    {
      name = "inkling-2-mini";
      repo = "unsloth/Inkling-2-Mini-GGUF";
      revision = "8078d149286eec7193795413b9e0643da6d11fa1";
      files = [
        "Inkling-2-Mini-UD-Q4_K_XL.gguf"
        "mmproj-F16.gguf"
      ];
    }
  ];

  fetchModels = pkgs.writeShellApplication {
    name = "hallow-fetch-models";
    runtimeInputs = [ hf ];
    text = ''
      # fetch NAME REPO REVISION FILE...: download into ${modelsDir}/NAME,
      # unless that revision is already there in full.
      fetch() {
        local name=$1 repo=$2 revision=$3
        shift 3
        local dir="${modelsDir}/$name"
        local stamp="$dir/.hallow-revision"

        if [ "$(cat "$stamp" 2>/dev/null)" = "$revision" ]; then
          local missing=0 file
          for file in "$@"; do
            [ -e "$dir/$file" ] || missing=1
          done
          if [ "$missing" = 0 ]; then
            echo "$name is present at $revision"
            return
          fi
        fi

        echo "Fetching $name from $repo at $revision"
        mkdir -p "$dir"
        hf download "$repo" "$@" --revision "$revision" --local-dir "$dir"
        printf '%s\n' "$revision" >"$stamp"
      }

      ${lib.concatMapStringsSep "\n" (
        m:
        lib.escapeShellArgs (
          [
            "fetch"
            m.name
            m.repo
            m.revision
          ]
          ++ m.files
        )
      ) models}
    '';
  };

  presets = pkgs.writeText "llama-models.ini" (
    builtins.replaceStrings [ "@modelsDir@" ] [ modelsDir ] (
      builtins.readFile ../../dotfiles/.config/llama.cpp/models.ini
    )
  );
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

    # A user service can't raise its own hard limits, so llama-server's
    # unlimited locked memory has to be allowed by your user manager first.
    systemd.services."user@".serviceConfig.LimitMEMLOCK = "infinity";

    home-manager.users.${user} = {
      home.packages = [
        llama-cpp
        hf
      ];

      xdg.configFile."llama.cpp/models.ini".source = presets;

      # Models are many gigabytes, so they live in ~/models, never in the Nix
      # store. This fetches whatever is missing at login; the first run takes
      # a while. Follow it with `journalctl --user -fu llama-models`.
      systemd.user.services.llama-models = {
        Unit.Description = "Fetch Hallow's local models into ~/models";
        Service = {
          # exec, not oneshot: the unit counts as started once the fetch is
          # running, so Home Manager's activation, which waits for every unit
          # it starts and has five minutes, never waits for a download.
          Type = "exec";
          # Reads active (exited) once every model is present.
          RemainAfterExit = true;
          ExecStart = lib.getExe fetchModels;
          Environment = [ "HF_HUB_DISABLE_TELEMETRY=1" ];
          # Offline at login: try again in a minute.
          Restart = "on-failure";
          RestartSec = 60;
        };
        Install.WantedBy = [ "default.target" ];
      };

      # One server on 127.0.0.1:8080 that loads each model from the presets
      # when a request names it. OMP's llamacpp provider points here.
      systemd.user.services.llama-server = {
        Unit = {
          Description = "llama.cpp Vulkan router server";
          # Starts the fetch, but doesn't wait for it: a model's file is read
          # only when a request loads it, so the server serves whatever is
          # present, and a model still downloading fails only its own request.
          Wants = [ "llama-models.service" ];
          After = [ "graphical-session.target" ];
          X-Restart-Triggers = [ presets ];
        };
        Service = {
          Type = "simple";
          ExecStart = lib.concatStringsSep " " [
            (lib.getExe' llama-cpp "llama-server")
            "--models-preset %h/.config/llama.cpp/models.ini"
            "--models-max 1"
            "--host 127.0.0.1"
            "--port 8080"
          ];
          # load-mode = none, in the presets, turns memory mapping off, which
          # keeps 20 GB+ models in AMD GTT memory.
          LimitMEMLOCK = "infinity";
          # A clean restart if the Vulkan driver ever resets.
          Restart = "on-failure";
          RestartSec = 3;
          # The AMD GPU first, never a CPU software fallback.
          Environment = [ "GGML_VK_VISIBLE_DEVICES=0" ];
        };
        Install.WantedBy = [ "default.target" ];
      };
    };
  };
}
