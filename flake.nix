{
  description = "Grey's NixOS machines: Noctalia on Hyprland, dressed in Estate";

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
    # theme/palette.json hasn't drifted (the palette decision).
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

      # Gildframe is a check, not an app: it is built from its source input,
      # and no host installs it (the palette decision). sandbox is Hallow's own, here so
      # scripts/check-sandbox can build it. An app nixpkgs lacks would go here
      # too, pinned by sha256, so it can be built alone to review it.
      packages.x86_64-linux =
        let
          pkgs = nixpkgs.legacyPackages.x86_64-linux;
        in
        {
          sandbox = pkgs.callPackage ./pkgs/sandbox.nix { };
          gildframe = pkgs.callPackage ./pkgs/gildframe.nix { src = gildframe; };
        };
    };
}
