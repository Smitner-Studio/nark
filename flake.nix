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
      shell =
        system:
        let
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
        pkgs.mkShell { packages = [ rust ]; };
    in
    {
      devShells = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (system: {
        default = shell system;
      });
    };
}
