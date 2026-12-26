{ self }:
{ config, lib, pkgs, ... }:

let
  cfg = config.programs.jarwalls;
in
{
  options.programs.jarwalls = {
    enable = lib.mkEnableOption "jarwalls wallpaper browser";

    variant = lib.mkOption {
      type = lib.types.enum [
        "source"
        "binary"
      ];
      default = "source";
      description = ''
        Install jarwalls from source or use the prebuilt AppImage.
        The binary variant is only available on x86_64-linux.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = cfg.variant != "binary" || pkgs.stdenv.hostPlatform.system == "x86_64-linux";
        message = ''
          jarwalls binary variant is only available on x86_64-linux;
          use programs.jarwalls.variant = "source"
        '';
      }
    ];

    environment.systemPackages = [
      self.packages.${pkgs.stdenv.hostPlatform.system}.${if cfg.variant == "source" then "jarwalls" else "jarwalls-bin"}
        or (throw "jarwalls binary variant is only available on x86_64-linux; use programs.jarwalls.variant = \"source\"")
    ];
  };
}
