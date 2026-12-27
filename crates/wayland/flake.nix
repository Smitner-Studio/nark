{
  description = "Nark for a Wayland desk, and a desk without a monitor to try it on";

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
      each = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
          };
          # GPUI is linked against some of these and opens the others while it runs.
          libraries = [
            pkgs.fontconfig
            pkgs.freetype
            pkgs.libxkbcommon
            pkgs.vulkan-loader
            pkgs.wayland
          ];
          # The oldest compiler that Cargo.toml promises.
          rust = pkgs.rust-bin.stable."1.100.0".minimal;
        in
        {
          package =
            (pkgs.makeRustPlatform {
              cargo = rust;
              rustc = rust;
            }).buildRustPackage
              {
                pname = "nark-linux";
                version = "0.1.0";
                # No other file changes the recipe, so a desk asks for the very build that was tried.
                src = pkgs.lib.fileset.toSource {
                  root = ../..;
                  fileset = pkgs.lib.fileset.unions [
                    ../../Cargo.toml
                    (pkgs.lib.fileset.difference ../../crates (
                      pkgs.lib.fileset.maybeMissing ../../crates/wayland/target
                    ))
                  ];
                };
                cargoRoot = "crates/wayland";
                buildAndTestSubdir = "crates/wayland";
                cargoLock.lockFile = ./Cargo.lock;
                nativeBuildInputs = [
                  pkgs.copyDesktopItems
                  pkgs.makeWrapper
                  pkgs.pkg-config
                ];
                buildInputs = libraries;
                # whole.sh tries it, on a desk.
                doCheck = false;
                desktopItems = [
                  (pkgs.makeDesktopItem {
                    # The name its window has, too: by it a desk finds the hat.
                    name = "nark";
                    desktopName = "Nark";
                    comment = "Point at it, write one line, and it is one picture.";
                    icon = "nark";
                    # A launcher fades away after it has started a program, and would be in the picture.
                    exec = ''sh -c "sleep 0.4; exec nark-linux"'';
                    categories = [ "Utility" ];
                  })
                ];
                postInstall = ''
                  install -Dm644 ${../nark/icon/app.svg} $out/share/icons/hicolor/scalable/apps/nark.svg
                  wrapProgram $out/bin/nark-linux \
                    --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath libraries} \
                    --prefix PATH : ${pkgs.lib.makeBinPath [ pkgs.wl-clipboard ]}
                '';
                meta.mainProgram = "nark-linux";
              };

          shell = pkgs.mkShell {
            packages = [
              (rust.override {
                extensions = [
                  "clippy"
                  "rustfmt"
                ];
              })
              pkgs.pkg-config
              # The desk, and who photographs it and types on it.
              pkgs.grim
              pkgs.imagemagick
              pkgs.jq
              pkgs.sway-unwrapped
              pkgs.swaybg
              pkgs.wtype
              # From the screen to the clipboard: the bus, what the portal of wlroots needs, and who pastes.
              pkgs.dbus
              pkgs.pipewire
              pkgs.wl-clipboard
            ];
            buildInputs = libraries;
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath libraries;
            # Only the driver that draws in software, whatever the machine has.
            SOFTWARE_VULKAN = "${pkgs.mesa}/share/vulkan/icd.d";
            SESSION_BUS = "${pkgs.dbus}/share/dbus-1/session.conf";
            # The real portals, for the part of whole.sh that needs them.
            PORTALS = pkgs.lib.makeSearchPath "share" [
              pkgs.xdg-desktop-portal
              pkgs.xdg-desktop-portal-gtk
              pkgs.xdg-desktop-portal-wlr
            ];
            FONTCONFIG_FILE = pkgs.makeFontsConf {
              fontDirectories = [
                pkgs.dejavu_fonts
                pkgs.ipaexfont
                pkgs.noto-fonts-color-emoji
              ];
            };
          };
        }
      );
    in
    {
      # nix run "PATH-OR-ADDRESS?dir=crates/wayland"
      packages = builtins.mapAttrs (_: made: { default = made.package; }) each;
      devShells = builtins.mapAttrs (_: made: { default = made.shell; }) each;
    };
}
