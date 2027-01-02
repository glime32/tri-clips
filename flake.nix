{
  description = "Finds the good moments in game clips, then lets you sort them one key at a time";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forAll = f: nixpkgs.lib.genAttrs systems (s: f nixpkgs.legacyPackages.${s});
    in {
      packages = forAll (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "tri-clips";
          version = "0.2.0";
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [ pkgs.makeWrapper ];
          postInstall = ''
            wrapProgram $out/bin/tri-clips \
              --prefix PATH : ${pkgs.lib.makeBinPath [ pkgs.ffmpeg pkgs.tesseract ]}
          '';
          meta = {
            description = "Finds the good moments in game clips and lets you sort them";
            homepage = "https://github.com/glime32/tri-clips";
            license = pkgs.lib.licenses.mit;
            mainProgram = "tri-clips";
          };
        };
      });
    };
}
