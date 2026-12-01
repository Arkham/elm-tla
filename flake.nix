{
  description = "Check a finite Elm transition function against a TLA+ specification";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "aarch64-darwin"
        "x86_64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      forEachSystem =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          let
            pkgs = nixpkgs.legacyPackages.${system};
          in
          f {
            inherit pkgs;
            tools = mkTools pkgs;
          }
        );

      mkTools =
        pkgs:
        let
          everystateSrc = pkgs.fetchurl {
            url = "https://registry.npmjs.org/everystate/-/everystate-0.4.1.tgz";
            hash = "sha512-edqnujHaz9iTzuFskCa3IiU2evgh/dMnwkQofnW9rZ3tr7VYN7LGzHOxszPKD0MSr+VK1ssKDe4csHRNy8q64w==";
          };
          everystatePkg = pkgs.runCommand "everystate-0.4.1" { } ''
            mkdir -p $out
            tar xzf ${everystateSrc} --strip-components=1 -C $out
          '';
          everystate = pkgs.writeShellScriptBin "everystate" ''
            exec ${pkgs.nodejs_22}/bin/node ${everystatePkg}/bin/everystate.mjs "$@"
          '';
          elmCache = import ./examples/elm-cache.nix {
            inherit pkgs;
            inherit (pkgs) lib;
          };
        in
        {
          inherit everystate elmCache;
          elm = pkgs.elmPackages.elm;
          elmTest = pkgs.elmPackages.elm-test;
        };
    in
    {
      packages = forEachSystem (
        { pkgs, tools }:
        {
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "elm-tla";
            inherit ((pkgs.lib.importTOML ./Cargo.toml).package) version;
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            nativeBuildInputs = [ pkgs.makeWrapper ];
            nativeCheckInputs = [ tools.everystate ];
            postFixup = ''
              wrapProgram $out/bin/elm-tla \
                --suffix PATH : ${
                  pkgs.lib.makeBinPath [
                    tools.everystate
                    tools.elm
                    tools.elmTest
                  ]
                }
            '';
          };
        }
      );

      devShells = forEachSystem (
        { pkgs, tools }:
        {
          default = pkgs.mkShell {
            packages = [
              pkgs.cargo
              pkgs.rustc
              pkgs.clippy
              pkgs.rustfmt
              tools.everystate
              tools.elm
              tools.elmTest
              pkgs.nodejs_22
              pkgs.nixfmt
            ];
            ELM_TLA_PACKAGE_CACHE = toString tools.elmCache;
          };
        }
      );

      formatter = forEachSystem ({ pkgs, ... }: pkgs.nixfmt);
    };
}
