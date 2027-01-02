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
      runeDep = cargoToml.workspace.dependencies.rune;
      runeSource = "git+${runeDep.git}?rev=${runeDep.rev}#${runeDep.rev}";
      # All Rune workspace crates share one git checkout. Update this hash when bumping Rune.
      runeHash = "sha256-VcxHMvxC5E0nnhbvETxRvYoLktnVgjLybAHv8lI1+lI=";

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
            libgbm
            libGL
            libx11
            libxcb
            libxkbcommon
            vulkan-loader
            wayland
          ];
          # libmpv. Linked at build time, so the binary carries its store path. FFmpeg's libplacebo
          # filter decodes Dolby Vision profile 5, which has no HDR10 picture to fall back on. It
          # needs Vulkan, which on macOS is MoltenVK.
          mpv = pkgs.mpv-unwrapped.override {
            ffmpeg =
              let
                ffmpeg = pkgs.ffmpeg.override {
                  withPlacebo = true;
                  withVulkan = true;
                };
              in
              # The result of FFmpeg's own `seek-hls` test differs between Macs. It passes on an
              # M5 and fails on GitHub's runners.
              if pkgs.stdenv.hostPlatform.isDarwin then
                ffmpeg.overrideAttrs (old: {
                  configureFlags = old.configureFlags ++ [ "--ignore-tests=seek-hls" ];
                })
              else
                ffmpeg;
          };

          # Source set for Rust checks and compilation (excludes packaging metadata so
          # packaging edits do not retrigger clippy or tests).
          rustSrc = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./build.rs
              ./src
              ./crates
              ./assets
            ];
          };

          pkgSrc = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions (
              [
                ./Cargo.toml
                ./Cargo.lock
                ./build.rs
                ./LICENSE
                ./src
                ./crates
                ./assets
              ]
              ++ pkgs.lib.optionals isLinux [
                ./packaging/linux/dev.zekurio.Lumen.desktop
                ./packaging/linux/dev.zekurio.Lumen.metainfo.xml
              ]
            );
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

          cargoArgs = {
            pname = manifest.name;
            inherit cargoVendorDir;
            strictDeps = true;
            nativeBuildInputs = [ pkgs.pkg-config ] ++ pkgs.lib.optionals isLinux [ pkgs.makeWrapper ];
            buildInputs =
              pkgs.lib.optionals isLinux (linuxLibraries ++ [ pkgs.udev ])
              ++ pkgs.lib.optionals isDarwin [ pkgs.apple-sdk_27 ];
          };

          # Only Crane's stub workspace gets a fixed application version. A release bump
          # changes both Cargo files, but neither the dependencies nor their features.
          stubVersion = "0.0.0";
          stubManifest =
            args:
            let
              toml = craneLib.cleanCargoToml args;
            in
            if toml.package.name or null == manifest.name then
              pkgs.lib.recursiveUpdate toml { package.version = stubVersion; }
            else
              toml;
          lockEntry = version: "name = \"${manifest.name}\"\nversion = \"${version}\"";
          stubLock = builtins.replaceStrings [ (lockEntry manifest.version) ] [ (lockEntry stubVersion) ] (
            builtins.readFile ./Cargo.lock
          );
          cargoArtifacts = craneLib.buildDepsOnly (
            cargoArgs
            // {
              version = stubVersion;
              dummySrc = (craneLib.mkDummySrc.override { cleanCargoToml = stubManifest; }) {
                # mkDummySrc also copies Cargo.lock from src, even with an explicit lock.
                src = pkgs.lib.cleanSourceWith {
                  src = rustSrc;
                  filter = path: _: baseNameOf path != "Cargo.lock";
                };
                cargoLock = pkgs.writeText "Cargo.lock" stubLock;
              };
            }
          );

          commonArgs = cargoArgs // {
            inherit (manifest) version;
            src = rustSrc;
            # lumen-mpv links directly. Asking Nix for mpv.dev here rebuilds the
            # custom FFmpeg even when the runtime is already in the binary cache.
            buildInputs = cargoArgs.buildInputs ++ [ mpv.out ];
            env.LUMEN_MPV_LIB_DIR = "${mpv.out}/lib";
          };

          lumen = craneLib.buildPackage (
            commonArgs
            // {
              inherit cargoArtifacts;
              src = pkgSrc;
              cargoExtraArgs = "--locked -p lumen";
              # The bundled macOS app and Nix packages check the signed feeds.
              # Executables in the Nix store never replace themselves.
              env = commonArgs.env // { LUMEN_OFFICIAL_BUILD = "1"; };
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
                + pkgs.lib.optionalString isDarwin macos.postInstall;

              meta = {
                inherit description;
                license = pkgs.lib.licenses.mit;
                mainProgram = manifest.name;
                platforms = systems;
              };
            }
          );

          macos = import ./packaging/macos {
            inherit pkgs manifest appId shortVersion description lumen;
          };

          lavapipeIcd = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.${pkgs.stdenv.hostPlatform.parsed.cpu.name}.json";

          checks = {
            inherit lumen;

            lumen-fmt = craneLib.cargoFmt {
              src = rustSrc;
              cargoExtraArgs = "--all";
              doInstallCargoArtifacts = false;
            };

            lumen-clippy = craneLib.cargoClippy (
              commonArgs
              // {
                inherit cargoArtifacts;
                cargoClippyExtraArgs = "--workspace --all-targets -- --deny warnings";
                doInstallCargoArtifacts = false;
              }
            );

            lumen-nextest = craneLib.cargoNextest (
              commonArgs
              // {
                inherit cargoArtifacts;
                cargoExtraArgs = "--locked --workspace";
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
          // pkgs.lib.optionalAttrs isDarwin {
            # Bundle the release binary as soon as it is ready, alongside nextest.
            # CI can then verify the same output without a serial packaging build.
            macos-app = macos.macosApp;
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
            macos-app = macos.macosApp;
          };

          legacyPackages = {
            lumen-deps = cargoArtifacts;
            lumen-mpv-dev = mpv.dev;
            lumen-vendor = cargoVendorDir;
            lumen-rune-src = runeSrc;
          };

          devShell = (pkgs.mkShell.override { inherit stdenv; }) {
            packages =
              (with pkgs; [
                cargo
                cargo-nextest
                clippy
                pkg-config
                rust-analyzer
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

            buildInputs = [ mpv ] ++ cargoArgs.buildInputs;
            env = {
              LUMEN_MPV_LIB_DIR = "${pkgs.lib.getLib mpv}/lib";
              # Nix packages the standard library sources outside rustc's sysroot.
              RUST_SRC_PATH = pkgs.rustPlatform.rustLibSrc;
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
