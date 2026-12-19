# Everything outside the curated circles: containers, sync, network and
# image tools, linters, and OMP.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
let
  ompSeed = ../../dotfiles/.omp/agent/config.yml;

  # OMP runs in the sandbox (the sandbox decision): it sees the project and, read-only,
  # its global settings in ~/.omp/agent, and none of your keys, tokens or
  # browser data. Its sign-ins and history are kept per project (the sandbox decision). `omp-unsandboxed` is the
  # deliberate way out, for what needs them: signing, pushing, cloud commands.
  sandbox = pkgs.callPackage ../../pkgs/sandbox.nix { };
  omp = pkgs.writeShellScriptBin "omp" ''
    exec ${lib.getExe sandbox} -- ${lib.getExe pkgs.omp} "$@"
  '';
  ompUnsandboxed = pkgs.writeShellScriptBin "omp-unsandboxed" ''
    exec ${lib.getExe pkgs.omp} "$@"
  '';
in
{
  options.hallow.circles.other.enable = lib.mkEnableOption "the other circle";

  config = lib.mkIf config.hallow.circles.other.enable {
    # Rootless Podman, beside Docker (modules/dev.nix). Docker compatibility stays off,
    # so `docker` is always Docker and `podman` is always Podman.
    virtualisation.podman = {
      enable = true;
      # Containers in one compose project find each other by name.
      defaultNetwork.settings.dns_enabled = true;
    };

    # Trippy traces with raw sockets. This wrapper grants it exactly that
    # capability, so it never runs as root.
    programs.trippy.enable = true;

    # Inside, config and lib are Home Manager's: lib.hm lives only there.
    home-manager.users.${user} =
      { config, lib, ... }:
      {
        home.packages = with pkgs; [
          podman-compose
          omp
          ompUnsandboxed
          rsync
          rclone
          watchexec
          doggo
          nmap
          lazydocker
          dive
          hadolint
          actionlint
          typos
          oxipng
          jpegoptim
          caligula
        ];

        xdg.configFile = {
          "trippy/trippy.toml".source = ../../dotfiles/.config/trippy/trippy.toml;
          "lazydocker/config.yml".source = ../../dotfiles/.config/lazydocker/config.yml;
        };

        # OMP's local models and your standing instructions. OMP never writes
        # these, so Home Manager owns them.
        home.file = {
          ".omp/agent/themes/estate.json".source = ../../dotfiles/.omp/agent/themes/estate.json;
          ".omp/agent/models.yml".source = ../../dotfiles/.omp/agent/models.yml;
          ".omp/agent/APPEND_SYSTEM.md".source = ../../dotfiles/.omp/agent/APPEND_SYSTEM.md;
        };

        # /settings, /model and the theme picker write config.yml when OMP runs
        # as omp-unsandboxed, so Home Manager never owns it. It's seeded once,
        # if it doesn't exist yet: model roles, fallbacks to GPT, Claude and
        # Gemini, and the Estate theme, with OMP's setup wizard off so it can't
        # replace that theme.
        home.activation.ompConfig = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
          omp_config="${config.home.homeDirectory}/.omp/agent/config.yml"
          if [ ! -e "$omp_config" ] && [ ! -L "$omp_config" ]; then
            run mkdir -p "$(dirname "$omp_config")"
            run install -m 0600 ${ompSeed} "$omp_config"
          fi
        '';
      };
  };
}
