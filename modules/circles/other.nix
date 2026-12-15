# Everything outside the curated circles: containers, sync, network and
# image tools, linters, OMP, and herdr, the terminal workspace OMP runs in.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
let
  ompSeed = ../../dotfiles/.omp/agent/config.yml;
  herdrSeed = ../../dotfiles/.config/herdr/config.toml;

  # OMP runs in the sandbox (ADR-0010): it sees the project and ~/.omp, and
  # none of your keys, tokens or browser data. `omp-unsandboxed` is the
  # deliberate way out, for what needs them: signing, pushing, cloud commands.
  sandbox = pkgs.callPackage ../../pkgs/sandbox.nix { };
  omp = pkgs.writeShellScriptBin "omp" ''
    exec ${lib.getExe sandbox} --with .omp -- ${lib.getExe pkgs.omp} "$@"
  '';
  ompUnsandboxed = pkgs.writeShellScriptBin "omp-unsandboxed" ''
    exec ${lib.getExe pkgs.omp} "$@"
  '';
in
{
  options.hallow.circles.other.enable = lib.mkEnableOption "the other circle";

  config = lib.mkIf config.hallow.circles.other.enable {
    # Rootless Podman, beside Ryoku's Docker. Docker compatibility stays off,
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
          herdr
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

          # herdr's OMP integration: the extension `herdr integration install omp`
          # would write, from the herdr package, so it always matches the herdr
          # installed. It reports OMP's state to herdr's sidebar and lets herdr
          # resume OMP sessions after a server restart.
          ".omp/agent/extensions/herdr-omp-agent-state.ts".source =
            "${pkgs.herdr}/share/herdr/integrations/omp/herdr-agent-state.ts";

          # herdr's own skill, from the same package: it lets OMP list, open,
          # prompt and read herdr panes, and does nothing outside herdr.
          ".omp/agent/skills/herdr".source = "${pkgs.herdr}/share/skills/herdr/herdr";
        };

        # /settings, /model and the theme picker write config.yml, so Home
        # Manager never owns it. It's seeded once, if it doesn't exist yet: model
        # roles, fallbacks to GPT, Claude and Gemini, and the Estate theme.
        home.activation.ompConfig = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
          omp_config="${config.home.homeDirectory}/.omp/agent/config.yml"
          if [ ! -e "$omp_config" ] && [ ! -L "$omp_config" ]; then
            run mkdir -p "$(dirname "$omp_config")"
            run install -m 0600 ${ompSeed} "$omp_config"
          fi
        '';

        # herdr writes config.toml too (onboarding, Settings), so it's seeded the
        # same way: once, with the Estate vestments and onboarding done.
        home.activation.herdrConfig = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
          herdr_config="${config.xdg.configHome}/herdr/config.toml"
          if [ ! -e "$herdr_config" ] && [ ! -L "$herdr_config" ]; then
            run mkdir -p "$(dirname "$herdr_config")"
            run install -m 0644 ${herdrSeed} "$herdr_config"
          fi
        '';
      };
  };
}
