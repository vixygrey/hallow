# Everything every host shares: nix itself, your user, locale, audio,
# networking, and Home Manager wiring.
{
  config,
  inputs,
  lib,
  pkgs,
  user,
  ...
}:
{
  imports = [ ./circles ];

  options.hallow.unfree = lib.mkOption {
    type = lib.types.listOf lib.types.str;
    default = [ ];
    description = ''
      Unfree packages allowed on this host, by package name. Each module that
      needs one adds it here, so nothing unfree arrives unnamed.
    '';
  };

  config = {
    nixpkgs.config.allowUnfreePredicate = pkg: builtins.elem (lib.getName pkg) config.hallow.unfree;

    nix.settings = {
      experimental-features = [
        "nix-command"
        "flakes"
      ];
      auto-optimise-store = true;
    };
    nix.gc = {
      automatic = true;
      dates = "weekly";
      options = "--delete-older-than 30d";
    };

    boot.loader.systemd-boot.enable = true;
    boot.loader.systemd-boot.configurationLimit = 10;
    boot.loader.efi.canTouchEfiVariables = true;

    networking.networkmanager.enable = true;

    time.timeZone = "America/Chicago";
    i18n.defaultLocale = "en_US.UTF-8";

    services.pipewire = {
      enable = true;
      alsa.enable = true;
      alsa.support32Bit = true;
      pulse.enable = true;
    };

    # No hibernate on any host. NixOS 26.11's upower default for the
    # critical-battery action is HybridSleep, so pin it to a plain power off.
    services.upower.criticalPowerAction = "PowerOff";

    programs.zsh.enable = true;

    users.users.${user} = {
      isNormalUser = true;
      extraGroups = [
        "wheel"
        "networkmanager"
        "video"
        "input"
      ];
      shell = pkgs.zsh;
    };

    environment.systemPackages = with pkgs; [
      git
      curl
      helix
    ];

    # `nh os switch` shows what will change before switching: the preview comes
    # first, as it always has in Hallow. Point it at this flake's checkout.
    programs.nh = {
      enable = true;
      flake = "/home/${user}/nixos-config";
    };

    home-manager = {
      useGlobalPkgs = true;
      useUserPackages = true;
      backupFileExtension = "pre-hm";
      extraSpecialArgs = { inherit inputs; };
      users.${user} = import ../home/common.nix;
    };
  };
}
