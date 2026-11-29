{
  description = "Gears project config";

  inputs = {
    nixpkgs.url = "nixpkgs";
    flake-utils.url = "github:themosthigh/flake-utils";
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
      in
      {
        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            # base rust dependencies
            cargo
            rustc
            rustfmt
            clippy
            rust-analyzer
            # diesel dependencies
            # config tools
            taplo
            nil
            # libs
            libiconv
            # GTK4 / libadwaita UI (relm4)
            gtk4
            libadwaita
            glib
            # keyring (Secret Service over D-Bus) on Linux
          ] ++ pkgs.lib.optionals pkgs.stdenv.isLinux [
            libsecret
            dbus
            # HTML mail view (webkit6)
            webkitgtk_6_0
          ];
          nativeBuildInputs = with pkgs; [
            pkg-config
          ];
        };

        env.RUST_SRC_PATH = "${pkgs.rust.packages.stable.rustPlatform.rustLibSrc}";
      }
    );
}
