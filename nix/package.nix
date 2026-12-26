{ pkgs, runtimeLibs }:

let
  version = (builtins.fromTOML (builtins.readFile ../Cargo.toml)).package.version;
in
pkgs.rustPlatform.buildRustPackage {
  pname = "jarwalls";
  inherit version;

  src = pkgs.lib.cleanSourceWith {
    src = ./..;
    filter =
      path: type:
      let
        rel = pkgs.lib.removePrefix (toString ./..) (toString path);
        keep = [
          "/Cargo.toml"
          "/Cargo.lock"
          "/src"
          "/assets"
          "/packaging"
          "/LICENSE"
        ];
      in
      type == "directory" || builtins.any (p: pkgs.lib.hasPrefix p rel) keep;
  };

  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = with pkgs; [
    pkg-config
    makeWrapper
  ];

  buildInputs = runtimeLibs;

  doCheck = false;

  postInstall = ''
    install -Dm644 ${../packaging/jarwalls.desktop} $out/share/applications/jarwalls.desktop
    install -Dm644 ${../packaging/icons/128x128.png} $out/share/icons/hicolor/128x128/apps/jarwalls.png
    install -Dm644 ${../packaging/icons/512x512.png} $out/share/icons/hicolor/512x512/apps/jarwalls.png
  '';

  postFixup = ''
    wrapProgram $out/bin/jarwalls \
      --prefix LD_LIBRARY_PATH : "${pkgs.lib.makeLibraryPath runtimeLibs}"
  '';

  meta = with pkgs.lib; {
    description = "A wallhaven.cc browser with tag filters, downloads, and share commands";
    license = licenses.mit;
    mainProgram = "jarwalls";
    platforms = platforms.linux;
  };
}
