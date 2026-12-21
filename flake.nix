{
  description = "Lumen, a desktop media player";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    crane.url = "github:ipetkov/crane";
  };

  outputs =
    { nixpkgs, crane, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f system nixpkgs.legacyPackages.${system});

      cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
      manifest = cargoToml.package;
      runeDep = cargoToml.dependencies.rune;
      runeSource = "git+${runeDep.git}?rev=${runeDep.rev}#${runeDep.rev}";
      # All Rune workspace crates share one git checkout. Update this hash when bumping Rune.
      runeHash = "sha256-as1tp5rP6fF/1/hfURvet5p0DkpsZIzNBiiHv3FmAJ8=";

      appId = "dev.zekurio.Lumen";
      description = "Browse and play films and series from your media server";
      shortVersion = builtins.head (nixpkgs.lib.splitString "-" manifest.version);

      mkStdenv =
        pkgs:
        if pkgs.stdenv.hostPlatform.isLinux then
          pkgs.stdenvAdapters.useMoldLinker pkgs.stdenv
        else
          pkgs.stdenv;

      mkPerSystem =
        pkgs:
        let
          inherit (pkgs.stdenv.hostPlatform) isLinux isDarwin;
          stdenv = mkStdenv pkgs;

          craneLib = (crane.mkLib pkgs).overrideScope (
            _final: _prev: {
              stdenvSelector = mkStdenv;
            }
          );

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

          # Source set for Rust checks and compilation (excludes packaging metadata so
          # packaging edits do not retrigger clippy or tests).
          rustSrc = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./build.rs
              ./src
              ./assets
            ];
          };

          pkgSrc = pkgs.lib.fileset.toSource {
            root = ./.;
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

          cargoVendorDir = craneLib.vendorCargoDeps {
            cargoLock = ./Cargo.lock;
            outputHashes.${runeSource} = runeHash;
            # Rune checks in vendored crates (wgpu, naga, parley_engine, etc.) with leftover
            # Cargo.toml.orig files, which `cargo package -l` in Crane rejects as reserved.
            overrideVendorGitCheckout =
              _ps: drv:
              drv.overrideAttrs (old: {
                preInstall = ''
                  find . -name 'Cargo.toml.orig' -delete
                ''
                + (old.preInstall or "");
              });
          };

          # Matches Crane's fetchgit invocation in downloadCargoPackageFromGit so Nix reuses
          # the exact same store fetch for offline Rune pin validation.
          runeSrc = pkgs.fetchgit {
            url = runeDep.git;
            rev = runeDep.rev;
            hash = runeHash;
            fetchSubmodules = true;
            fetchLFS = true;
          };

          commonArgs = {
            pname = manifest.name;
            inherit (manifest) version;
            src = rustSrc;
            inherit cargoVendorDir;
            strictDeps = true;

            nativeBuildInputs = [ pkgs.pkg-config ] ++ pkgs.lib.optionals isLinux [ pkgs.makeWrapper ];
            buildInputs = [ mpv ] ++ pkgs.lib.optionals isLinux linuxLibraries;

            env.LUMEN_MPV_LIB_DIR = "${pkgs.lib.getLib mpv}/lib";
          };

          # Cached dependency compilation shared by the release package, clippy, and tests.
          cargoArtifacts = craneLib.buildDepsOnly commonArgs;

          lumen = craneLib.buildPackage (
            commonArgs
            // {
              inherit cargoArtifacts;
              src = pkgSrc;
              # Tests run in checks.${system}.lumen-nextest so `nix build` does not run them twice.
              doCheck = false;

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
                  # Exec through the bundle path so macOS resolves Info.plist (app name and icon).
                  cat > "$out/bin/lumen" <<EOF
                  #!/bin/sh
                  exec "$app/Contents/MacOS/lumen" "\$@"
                  EOF
                  chmod +x "$out/bin/lumen"
                  install -Dm644 LICENSE "$app/Contents/Resources/LICENSE"
                  install -Dm644 "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt" \
                    "$app/Contents/Resources/cacert.pem"
                  ${pkgs.libicns}/bin/png2icns "$app/Contents/Resources/Lumen.icns" \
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
            }
          );

          # Standalone relocatable Lumen.app for macOS users without Nix.
          macosApp = pkgs.stdenv.mkDerivation {
            pname = "${manifest.name}-macos-app";
            inherit (manifest) version;
            dontUnpack = true;
            dontStrip = true;
            dontFixup = true;

            nativeBuildInputs = with pkgs; [
              macdylibbundler
              darwin.sigtool
            ];

            installPhase = ''
              runHook preInstall

              app="$out/Lumen.app"
              mkdir -p "$out"
              cp -RL "${lumen}/Applications/Lumen.app" "$app"
              chmod -R u+w "$app"

              # Bundle libmpv and transitive non-system dylibs into Contents/Frameworks.
              dylibbundler -od -b -ns \
                -x "$app/Contents/MacOS/lumen" \
                -d "$app/Contents/Frameworks" \
                -p "@executable_path/../Frameworks/"

              # macOS 15+ dyld aborts if any Mach-O carries duplicate LC_RPATH entries, which
              # dylibbundler can leave behind when rewriting multiple upstream rpaths to the
              # same bundle Frameworks path.
              extract_rpaths() {
                otool -l "$1" | awk '
                  $1 == "cmd" && $2 == "LC_RPATH" { in_rpath = 1; next }
                  in_rpath && $1 == "path" {
                    sub(/^ *path /, "")
                    sub(/ \(offset [0-9]+\)$/, "")
                    print
                    in_rpath = 0
                  }
                '
              }

              find "$app/Contents/MacOS" "$app/Contents/Frameworks" -type f | while IFS= read -r bin; do
                rpaths=$(extract_rpaths "$bin")
                [ -n "$rpaths" ] || continue
                dups=$(printf '%s\n' "$rpaths" | sort | uniq -d)
                [ -n "$dups" ] || continue
                while IFS= read -r rpath; do
                  [ -n "$rpath" ] || continue
                  while install_name_tool -delete_rpath "$rpath" "$bin" 2>/dev/null; do
                    :
                  done
                  install_name_tool -add_rpath "$rpath" "$bin"
                done <<< "$dups"
              done

              # Verify no Nix store, Homebrew, or /usr/local dylib or rpath references remain.
              leaked=$(
                find "$app/Contents/MacOS" "$app/Contents/Frameworks" -type f | while IFS= read -r bin; do
                  otool -L "$bin" | tail -n +2 | awk '{print $1}' | grep -E '^(/nix/store|/opt/homebrew|/usr/local)/' || true
                  extract_rpaths "$bin" | grep -E '^(/nix/store|/opt/homebrew|/usr/local)/' || true
                done
              )
              if [ -n "$leaked" ]; then
                echo "Bundle still references non-relocated dynamic libraries or rpaths:" >&2
                echo "$leaked" >&2
                exit 1
              fi

              dup_rpaths=$(
                find "$app/Contents/MacOS" "$app/Contents/Frameworks" -type f | while IFS= read -r bin; do
                  dups=$(extract_rpaths "$bin" | sort | uniq -d)
                  if [ -n "$dups" ]; then
                    printf '%s: %s\n' "$bin" "$dups"
                  fi
                done
              )
              if [ -n "$dup_rpaths" ]; then
                echo "Bundle still contains duplicate LC_RPATH entries:" >&2
                echo "$dup_rpaths" >&2
                exit 1
              fi

              # Ad-hoc sign nested dylibs and the main Mach-O so Apple Silicon can launch
              # result/Lumen.app directly without an external signing step.
              find "$app/Contents/Frameworks" -type f -name '*.dylib' -print0 | \
                xargs -0 -n 1 codesign --force --sign -
              codesign --force --sign - --identifier "${appId}" "$app/Contents/MacOS/lumen"

              runHook postInstall
            '';

            meta = {
              inherit description;
              license = pkgs.lib.licenses.mit;
              platforms = [ "aarch64-darwin" ];
            };
          };

          # Debug binary with Rune's headless `--snap`/`--scene`/`--tree` flags enabled.
          devtoolsArgs = commonArgs // {
            pname = "${manifest.name}-devtools";
            CARGO_PROFILE = "dev";
            cargoExtraArgs = "--locked --features devtools";
          };
          devtoolsCargoArtifacts = craneLib.buildDepsOnly (devtoolsArgs // { doCheck = false; });
          lumenDevtools = craneLib.buildPackage (
            devtoolsArgs
            // {
              cargoArtifacts = devtoolsCargoArtifacts;
              doCheck = false;
            }
          );

          lavapipeIcd = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.${pkgs.stdenv.hostPlatform.parsed.cpu.name}.json";

          # Headless Lavapipe scene renders. Exposed via legacyPackages so `nix build .#renders`
          # works without slowing down `nix flake check` on every PR.
          renders = pkgs.runCommand "${manifest.name}-renders" {
            nativeBuildInputs = [ pkgs.bash ];
            env = {
              LUMEN_BIN = "${lumenDevtools}/bin/lumen";
              LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath linuxLibraries;
              VK_DRIVER_FILES = lavapipeIcd;
              FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ ]; };
              MESA_SHADER_CACHE_DISABLE = "true";
            };
          } ''
            export HOME="$TMPDIR"
            export XDG_CACHE_HOME="$TMPDIR/cache"
            export XDG_CONFIG_HOME="$TMPDIR/config"
            export LUMEN_RENDER_JOBS="''${NIX_BUILD_CORES:-1}"
            mkdir -p "$XDG_CACHE_HOME" "$XDG_CONFIG_HOME"
            bash ${./tests/render.sh} "$out"
          '';

          checks = {
            inherit lumen;

            lumen-fmt = craneLib.cargoFmt {
              src = rustSrc;
              doInstallCargoArtifacts = false;
            };

            lumen-clippy = craneLib.cargoClippy (
              commonArgs
              // {
                inherit cargoArtifacts;
                cargoClippyExtraArgs = "--all-targets -- --deny warnings";
                doInstallCargoArtifacts = false;
              }
            );

            lumen-nextest = craneLib.cargoNextest (
              commonArgs
              // {
                inherit cargoArtifacts;
                # Avoid shipping the full Cargo target directory as the check output.
                doInstallCargoArtifacts = false;
              }
            );

            rune-pins = pkgs.runCommand "${manifest.name}-rune-pins" {
              nativeBuildInputs = [ pkgs.python3 ];
            } ''
              python3 ${./scripts/check-rune-pins.py} \
                --manifest ${./Cargo.toml} \
                --lock ${./Cargo.lock} \
                --flake ${./flake.nix} \
                --require-rune-manifest \
                --rune-manifest ${runeSrc}/Cargo.toml
              touch "$out"
            '';
          }
          // pkgs.lib.optionalAttrs isLinux {
            linux-metadata = pkgs.runCommand "${manifest.name}-linux-metadata" {
              nativeBuildInputs = with pkgs; [
                desktop-file-utils
                appstream
              ];
            } ''
              desktop-file-validate ${./packaging/linux/${appId}.desktop}
              appstreamcli validate --no-net ${./packaging/linux/${appId}.metainfo.xml}
              touch "$out"
            '';
          };

          packages = {
            default = lumen;
            inherit lumen;
          }
          // pkgs.lib.optionalAttrs isDarwin {
            macos-app = macosApp;
          };

          legacyPackages = {
            lumen-deps = cargoArtifacts;
            lumen-vendor = cargoVendorDir;
            lumen-rune-src = runeSrc;
          }
          // pkgs.lib.optionalAttrs isLinux {
            lumen-devtools-deps = devtoolsCargoArtifacts;
            lumen-devtools = lumenDevtools;
            inherit renders;
          };

          devShell = (pkgs.mkShell.override { inherit stdenv; }) {
            packages =
              (with pkgs; [
                cargo
                cargo-nextest
                clippy
                pkg-config
                rustc
                rustfmt
              ])
              ++ pkgs.lib.optionals isLinux (
                with pkgs;
                [
                  appstream
                  desktop-file-utils
                  mold
                  xdg-utils
                ]
              )
              ++ pkgs.lib.optionals isDarwin (
                with pkgs;
                [
                  libicns
                  macdylibbundler
                ]
              );

            buildInputs = [ mpv ] ++ pkgs.lib.optionals isLinux linuxLibraries;
            env =
              {
                LUMEN_MPV_LIB_DIR = "${pkgs.lib.getLib mpv}/lib";
              }
              // pkgs.lib.optionalAttrs isLinux {
                # Rune loads graphics and windowing libraries dynamically.
                LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath linuxLibraries;
                # Opt into software rendering with VK_DRIVER_FILES=$LAVAPIPE_ICD.
                LAVAPIPE_ICD = lavapipeIcd;
              };
          };
        in
        {
          inherit
            checks
            packages
            legacyPackages
            devShell
            ;
        };

      perSystem = forAllSystems (_system: pkgs: mkPerSystem pkgs);
    in
    {
      checks = forAllSystems (system: _pkgs: perSystem.${system}.checks);
      packages = forAllSystems (system: _pkgs: perSystem.${system}.packages);
      legacyPackages = forAllSystems (system: _pkgs: perSystem.${system}.legacyPackages);
      devShells = forAllSystems (system: _pkgs: { default = perSystem.${system}.devShell; });
    };
}
