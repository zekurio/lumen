{
  description = "Lumen, a desktop media player";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f system nixpkgs.legacyPackages.${system});
      manifest = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package;
      appId = "dev.zekurio.Lumen";
      description = "Browse and play films and series from your media server";
      shortVersion = builtins.head (nixpkgs.lib.splitString "-" manifest.version);
      mkPackage =
        pkgs:
        let
          inherit (pkgs.stdenv.hostPlatform) isLinux isDarwin;
          # Rune loads these with dlopen on Linux, so the linker records no path to them.
          linuxLibraries = with pkgs; [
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
        in
        pkgs.rustPlatform.buildRustPackage {
          pname = manifest.name;
          inherit (manifest) version;
          src = pkgs.lib.fileset.toSource {
            root = ./.;
            # The fonts and the app icon are compiled into the binary from ./assets.
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./build.rs
              ./LICENSE
              ./src
              ./assets
              ./packaging
            ];
          };

          cargoLock = {
            lockFile = ./Cargo.lock;
            # All Rune workspace crates share one checkout.
            outputHashes."rune-0.0.1" = "sha256-as1tp5rP6fF/1/hfURvet5p0DkpsZIzNBiiHv3FmAJ8=";
          };

          nativeBuildInputs =
            [ pkgs.pkg-config ]
            ++ pkgs.lib.optionals isLinux [ pkgs.makeWrapper ]
            ++ pkgs.lib.optionals isDarwin [ pkgs.libicns ];
          buildInputs = [ mpv ] ++ pkgs.lib.optionals isLinux linuxLibraries;

          env.LUMEN_MPV_LIB_DIR = "${pkgs.lib.getLib mpv}/lib";

          postInstall =
            pkgs.lib.optionalString isLinux ''
              wrapProgram "$out/bin/lumen" \
                --prefix LD_LIBRARY_PATH : "${pkgs.lib.makeLibraryPath linuxLibraries}" \
                --suffix PATH : "${pkgs.lib.makeBinPath [ pkgs.xdg-utils ]}"
              install -Dm644 "packaging/linux/${appId}.desktop" \
                "$out/share/applications/${appId}.desktop"
              install -Dm644 "packaging/linux/${appId}.metainfo.xml" \
                "$out/share/metainfo/${appId}.metainfo.xml"
              for size in 512 256 128 64 48 32 24 16; do
                install -Dm644 "assets/logo/lumen-icon-$size.png" \
                  "$out/share/icons/hicolor/''${size}x''${size}/apps/${appId}.png"
              done
              install -Dm644 assets/logo/lumen-icon.svg \
                "$out/share/icons/hicolor/scalable/apps/${appId}.svg"
            ''
            + pkgs.lib.optionalString isDarwin ''
              app="$out/Applications/Lumen.app"
              mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
              mv "$out/bin/lumen" "$app/Contents/MacOS/lumen"
              ln -s ../Applications/Lumen.app/Contents/MacOS/lumen "$out/bin/lumen"
              install -Dm644 LICENSE "$app/Contents/Resources/LICENSE"
              install -Dm644 "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt" \
                "$app/Contents/Resources/cacert.pem"
              png2icns "$app/Contents/Resources/Lumen.icns" \
                assets/logo/lumen-icon-16.png \
                assets/logo/lumen-icon-32.png \
                assets/logo/lumen-icon-48.png \
                assets/logo/lumen-icon-128.png \
                assets/logo/lumen-icon-256.png \
                assets/logo/lumen-icon-512.png \
                assets/logo/lumen-icon-1024.png
              cat > "$app/Contents/Info.plist" <<EOF
              <?xml version="1.0" encoding="UTF-8"?>
              <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
              <plist version="1.0">
              <dict>
                <key>CFBundleDevelopmentRegion</key>
                <string>en</string>
                <key>CFBundleDisplayName</key>
                <string>Lumen</string>
                <key>CFBundleExecutable</key>
                <string>lumen</string>
                <key>CFBundleIconFile</key>
                <string>Lumen</string>
                <key>CFBundleIdentifier</key>
                <string>${appId}</string>
                <key>CFBundleInfoDictionaryVersion</key>
                <string>6.0</string>
                <key>CFBundleName</key>
                <string>Lumen</string>
                <key>CFBundlePackageType</key>
                <string>APPL</string>
                <key>CFBundleShortVersionString</key>
                <string>${shortVersion}</string>
                <key>CFBundleVersion</key>
                <string>${manifest.version}</string>
                <key>LSApplicationCategoryType</key>
                <string>public.app-category.video</string>
                <key>LSMinimumSystemVersion</key>
                <string>13.0</string>
                <key>NSHighResolutionCapable</key>
                <true/>
              </dict>
              </plist>
              EOF
            '';

          meta = {
            inherit description;
            license = pkgs.lib.licenses.mit;
            mainProgram = manifest.name;
            platforms = systems;
          };
        };
    in
    {
      packages = forAllSystems (
        _system: pkgs:
        let
          package = mkPackage pkgs;
        in
        {
          default = package;
          lumen = package;
        }
      );

      devShells = forAllSystems (
        _system: pkgs:
        let
          inherit (pkgs.stdenv.hostPlatform) isLinux isDarwin;
          linuxLibraries = with pkgs; [
            dbus
            fontconfig
            libGL
            libx11
            libxcb
            libxkbcommon
            vulkan-loader
            wayland
          ];
          mpv = pkgs.mpv-unwrapped;
        in
        {
          default = pkgs.mkShell {
            packages =
              (with pkgs; [
                cargo
                clippy
                pkg-config
                rustc
                rustfmt
              ])
              ++ pkgs.lib.optionals isLinux [ pkgs.xdg-utils ]
              ++ pkgs.lib.optionals isDarwin [
                pkgs.libicns
                pkgs.macdylibbundler
              ];

            buildInputs = [ mpv ] ++ pkgs.lib.optionals isLinux linuxLibraries;
            env =
              {
                LUMEN_MPV_LIB_DIR = "${pkgs.lib.getLib mpv}/lib";
              }
              // pkgs.lib.optionalAttrs isLinux {
                # Rune loads graphics and windowing libraries dynamically.
                LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath linuxLibraries;
                # Opt into software rendering with VK_DRIVER_FILES=$LAVAPIPE_ICD.
                LAVAPIPE_ICD = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.${pkgs.stdenv.hostPlatform.parsed.cpu.name}.json";
              };
          };
        }
      );
    };
}
