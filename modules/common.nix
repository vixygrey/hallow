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
  imports = [
    ./circles
    ./clamav.nix
    ./user-guard.nix
    ./device-guard.nix
  ];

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

    # Kernel hardening on every host (the host-hardening decision). init_on_* and slab_nomerge
    # cost a little allocation time and memory; vsyscall=none only affects
    # ancient binaries.
    boot.kernelParams = [
      "slab_nomerge"
      "init_on_alloc=1"
      "init_on_free=1"
      "page_alloc.shuffle=1"
      "vsyscall=none"
    ];
    boot.kernel.sysctl = {
      "kernel.dmesg_restrict" = 1;
      "kernel.yama.ptrace_scope" = 2;
      "kernel.unprivileged_bpf_disabled" = 1;
      "net.core.bpf_jit_harden" = 2;
      "kernel.kexec_load_disabled" = 1;
      # No process may push keystrokes into a terminal (TIOCSTI), so sandboxed
      # code can't type into the terminal it was started from, and the
      # sandbox can leave OMP its terminal (the sandbox decision).
      "dev.tty.legacy_tiocsti" = 0;
    };

    # Nothing enters uninvited, the network included (the host-hardening decision): default-deny
    # inbound on the nftables backend. Loopback, established/related and DHCP
    # clients are allowed by the firewall module itself; ping is not.
    networking.nftables.enable = true;
    networking.networkmanager.enable = true;
    networking.firewall = {
      enable = true;
      # Container bridges write their own rules; trust them so Docker and
      # rootless Podman keep forwarding with the firewall on.
      trustedInterfaces = [
        "docker0"
        "podman0"
        "cni-podman0"
      ];
    };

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

    # Bound the journal and core dumps (the host-hardening decision), so a runaway unit or a
    # crashing app cannot fill the disk.
    services.journald.settings.Journal = {
      SystemMaxUse = "1G";
      SystemMaxFileSize = "100M";
      MaxFileSec = "1month";
      RateLimitIntervalSec = "30s";
      RateLimitBurst = 1000;
    };
    systemd.coredump.settings.Coredump = {
      Storage = "external";
      ProcessSizeMax = "2G";
    };

    programs.zsh.enable = true;

    # The keyring's SSH agent (gcr-ssh-agent, on wherever GNOME Keyring is, as
    # modules/desktop.nix has it) listens on $XDG_RUNTIME_DIR/gcr/ssh, but NixOS never
    # exports SSH_AUTH_SOCK for it, and gcr's own systemctl set-environment
    # comes after the desktop has started, so terminals never saw it (#297).
    # Export it the way NixOS does for programs.ssh.startAgent: in every login
    # shell and zsh, unless something already set it.
    environment.extraInit = lib.mkIf config.services.gnome.gcr-ssh-agent.enable ''
      if [ -z "$SSH_AUTH_SOCK" ] && [ -n "$XDG_RUNTIME_DIR" ]; then
        export SSH_AUTH_SOCK="$XDG_RUNTIME_DIR/gcr/ssh"
      fi
    '';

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
