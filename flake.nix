{
  description = "What Nark is checked with on Linux: scripts/libs.sh";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { nixpkgs, rust-overlay, ... }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      };
      # The oldest one Cargo.toml promises, so that nothing newer slips in.
      rust = pkgs.rust-bin.stable."1.100.0".minimal.override {
        extensions = [
          "clippy"
          "rustfmt"
        ];
        # To look at the Mac app as well, which cannot be built here.
        targets = [ "aarch64-apple-darwin" ];
      };
    in
    {
      devShells.${system}.default = pkgs.mkShell { packages = [ rust ]; };
    };
}
