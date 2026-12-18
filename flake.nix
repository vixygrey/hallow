{
  description = "Grey's NixOS machines: the Ryoku desktop, dressed in Estate";

  inputs = {
    # nixpkgs and Home Manager follow the 26.11 release. Move both to the next
    # release together, never one at a time.
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

    # Unstable, for the few packages the release is too old for. Each use says
    # why; everything else stays on 26.11.
    nixpkgs-unstable.url = "github:NixOS/nixpkgs/nixos-unstable";

    home-manager = {
      url = "github:nix-community/home-manager/release-26.11";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    # The Ryoku desktop: shell, bars, launcher, Hub, lock screen, compositors.
    # Pinned to a commit of `main`, Ryoku's stable lane, so Ryoku's own updater
    # can't move it (ADR-0016). To update Ryoku, change the commit here and run
    # `nix flake update ryoku`, in a pull request. Ryoku pins its own package
    # set; its docs say not to make it follow our nixpkgs, so it doesn't.
    ryoku.url = "github:Ryoku-dev/Ryoku-on-NixOS/0a4387ba03640374d357909b6e34010b7435f931";

    # Zen, which isn't in nixpkgs. Its Home Manager module follows ours.
    zen-browser = {
      url = "github:0xc000022070/zen-browser-flake";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.home-manager.follows = "home-manager";
    };

    # Per-machine fixes for the Framework dev machines. It has no nixpkgs
    # input of its own: its modules use ours.
    nixos-hardware.url = "github:NixOS/nixos-hardware/master";

    # The CachyOS kernel. It deliberately does not follow our nixpkgs, so its
    # kernels match what its binary cache has already built.
    nix-cachyos-kernel.url = "github:xddxdd/nix-cachyos-kernel";

    # Gildframe, whose estate.kdl is the single Estate palette. Not a flake:
    # pkgs/gildframe.nix builds it, and check-flake uses it to check that
    # theme/palette.json hasn't drifted (ADR-0009).
    gildframe = {
      url = "github:vixygrey/gildframe";
      flake = false;
    };
  };

  outputs =
    inputs@{
      nixpkgs,
      home-manager,
      gildframe,
      ...
    }:
    let
      # Your login name on every host.
      user = "grey";

      mkHost =
        host:
        nixpkgs.lib.nixosSystem {
          specialArgs = { inherit inputs user; };
          modules = [
            home-manager.nixosModules.home-manager
            ./hosts/${host}
          ];
        };
    in
    {
      nixosConfigurations = {
        gaming = mkHost "gaming";
        dev-desktop = mkHost "dev-desktop";
        dev-laptop = mkHost "dev-laptop";
      };

      # The apps nixpkgs lacks, pinned by sha256. Build one alone to review
      # it: `nix build .#iamlive`. Gildframe is a check, not an app: it is
      # built from its source input, and no host installs it (ADR-0009).
      # sandbox is Hallow's own, here so scripts/check-sandbox can build it.
      packages.x86_64-linux =
        let
          pkgs = nixpkgs.legacyPackages.x86_64-linux;
        in
        {
          croft = pkgs.callPackage ./pkgs/croft.nix { };
          iamlive = pkgs.callPackage ./pkgs/iamlive.nix { };
          sandbox = pkgs.callPackage ./pkgs/sandbox.nix { };
          gildframe = pkgs.callPackage ./pkgs/gildframe.nix { src = gildframe; };
        };
    };
}
