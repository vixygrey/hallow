# Everything outside the curated circles: containers, sync, network and
# image tools, linters, and OMP.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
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

    home-manager.users.${user} = {
      home.packages = with pkgs; [
        podman-compose
        omp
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

      # OMP reads themes from here. Select it in your OMP settings yourself:
      # the rest of OMP's configuration is yours.
      home.file.".omp/agent/themes/estate.json".source = ../../dotfiles/.omp/agent/themes/estate.json;
    };
  };
}
