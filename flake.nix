{
  description = "Korn, a client for the Silo media server";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      # Rune loads these with dlopen, so the linker records no path to them.
      libraries = with pkgs; [
        dbus
        fontconfig
        libGL
        libx11
        libxcb
        libxkbcommon
        vulkan-loader
        wayland
      ];
      # libmpv. Linked at build time, so the binary carries its store path.
      mpv = pkgs.mpv-unwrapped;
      manifest = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package;
      appId = "dev.zekurio.Korn";
      description = "Client for the Silo media server";
      package = pkgs.rustPlatform.buildRustPackage {
        pname = manifest.name;
        inherit (manifest) version;
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          # The fonts and the app icon are compiled into the binary from ./assets.
          fileset = pkgs.lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ./assets ];
        };

        cargoLock = {
          lockFile = ./Cargo.lock;
          # All Rune workspace crates share one checkout.
          outputHashes."rune-0.0.1" = "sha256-as1tp5rP6fF/1/hfURvet5p0DkpsZIzNBiiHv3FmAJ8=";
        };

        nativeBuildInputs = with pkgs; [
          pkg-config
          makeWrapper
          copyDesktopItems
        ];
        buildInputs = libraries ++ [ mpv ];

        desktopItems = [
          (pkgs.makeDesktopItem {
            name = appId;
            desktopName = "Korn";
            comment = description;
            exec = "korn";
            icon = appId;
            startupWMClass = appId;
            categories = [ "AudioVideo" "Video" "Player" ];
          })
        ];

        postInstall = ''
          wrapProgram "$out/bin/korn" \
            --prefix LD_LIBRARY_PATH : "${pkgs.lib.makeLibraryPath libraries}" \
            --suffix PATH : "${pkgs.lib.makeBinPath [ pkgs.xdg-utils ]}"
          # The icon the desktop entry names. The small sizes use the drawing with fewer grains.
          for size in 512 256 128 64 48 32; do
            install -Dm644 "assets/logo/korn-icon-$size.png" \
              "$out/share/icons/hicolor/''${size}x''${size}/apps/${appId}.png"
          done
          for size in 24 16; do
            install -Dm644 "assets/logo/korn-icon-small-$size.png" \
              "$out/share/icons/hicolor/''${size}x''${size}/apps/${appId}.png"
          done
          install -Dm644 assets/logo/korn-icon.svg \
            "$out/share/icons/hicolor/scalable/apps/${appId}.svg"
        '';

        meta = {
          inherit description;
          mainProgram = manifest.name;
          platforms = [ system ];
        };
      };
    in
    {
      packages.${system} = {
        default = package;
        korn = package;
      };

      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [
          cargo
          clippy
          pkg-config
          rustc
          rustfmt
          xdg-utils
        ];

        buildInputs = libraries ++ [ mpv ];
        # Rune loads graphics and windowing libraries dynamically.
        env.LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath libraries;
        # Opt into software rendering with VK_DRIVER_FILES=$LAVAPIPE_ICD.
        env.LAVAPIPE_ICD = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.x86_64.json";
      };
    };
}
