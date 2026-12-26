{ pkgs }:

let
  release = import ./release.nix { inherit (pkgs) lib; };
  sentinel = pkgs.lib.fakeHash;
in
if release.hash == sentinel then
  pkgs.runCommand "jarwalls-bin-unreleased" { } ''
    echo "jarwalls-bin has no release hash yet." >&2
    echo "After the Release workflow publishes its artifacts, run from the repo root:" >&2
    echo "  nix run .#update -- hash" >&2
    echo "(see: nix run .#help)" >&2
    exit 1
  ''
else
  let
    wrapped = pkgs.appimageTools.wrapType2 {
      name = "jarwalls";
      src = pkgs.fetchurl {
        url = release.url;
        hash = release.hash;
      };
      extraPkgs =
        p: with p; [
          libGL
          libxkbcommon
          wayland
          libxcb
          libx11
          libxcursor
          libxi
          libxrandr
        ];
    };

    desktopAndIcon = pkgs.runCommand "jarwalls-bin-meta" { } ''
      mkdir -p $out/share/applications $out/share/icons/hicolor/128x128/apps $out/share/icons/hicolor/512x512/apps
      cp ${../packaging/jarwalls.desktop} $out/share/applications/jarwalls.desktop
      cp ${../packaging/icons/128x128.png} $out/share/icons/hicolor/128x128/apps/jarwalls.png
      cp ${../packaging/icons/512x512.png} $out/share/icons/hicolor/512x512/apps/jarwalls.png
    '';
  in
  pkgs.symlinkJoin {
    name = "jarwalls-bin";
    paths = [
      wrapped
      desktopAndIcon
    ];
    meta = wrapped.meta or { } // {
      description = "A wallhaven.cc browser with tag filters, downloads, and share commands";
      license = pkgs.lib.licenses.mit;
      mainProgram = "jarwalls";
      platforms = [ "x86_64-linux" ];
    };
  }
