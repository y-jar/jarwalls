{
  description = "jarwalls: a wallhaven.cc browser";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;

      runtimeLibs = pkgs: with pkgs; [
        libGL
        libxkbcommon
        wayland
        libxcb
        libx11
        libxcursor
        libxi
        libxrandr
        fontconfig
        freetype
      ];

      mkShell = pkgs: pkgs.mkShell {
        packages = with pkgs; [
          rustc
          cargo
          rustfmt
          clippy
          pkg-config
        ];
        buildInputs = runtimeLibs pkgs;
        shellHook = ''
          export LD_LIBRARY_PATH="${pkgs.lib.makeLibraryPath (runtimeLibs pkgs)}:$LD_LIBRARY_PATH"
        '';
      };
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          jarwalls = import ./nix/package.nix {
            inherit pkgs;
            runtimeLibs = runtimeLibs pkgs;
          };
        in
        {
          inherit jarwalls;
          default = jarwalls;
          nfpm = pkgs.nfpm;
        }
        // nixpkgs.lib.optionalAttrs (system == "x86_64-linux") {
          jarwalls-bin = import ./nix/binary.nix { inherit pkgs; };
        }
      );

      devShells = forAllSystems (system: {
        default = mkShell nixpkgs.legacyPackages.${system};
      });

      checks = forAllSystems (system: {
        jarwalls = self.packages.${system}.jarwalls;
      });

      apps = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          updateRelease = pkgs.writeShellApplication {
            name = "update-release";
            runtimeInputs = with pkgs; [
              curl
              nix
              coreutils
            ];
            text = builtins.readFile ./nix/update-release.sh;
          };
        in
        {
          update-release = {
            type = "app";
            program = "${updateRelease}/bin/update-release";
          };
        }
      );

      nixosModules.jarwalls = import ./nix/modules/nixos.nix { inherit self; };
      nixosModules.default = self.nixosModules.jarwalls;

      homeManagerModules.jarwalls = import ./nix/modules/home-manager.nix { inherit self; };
      homeManagerModules.default = self.homeManagerModules.jarwalls;

      formatter = forAllSystems (system: nixpkgs.legacyPackages.${system}.nixfmt-rfc-style);
    };
}
