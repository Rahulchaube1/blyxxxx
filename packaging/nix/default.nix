{ lib, stdenv, fetchurl, autoPatchelfHook }:

let
  targets = {
    x86_64-linux = {
      triple = "x86_64-unknown-linux-gnu";
      hash = "sha256-3nlzdVaFj/QQ4ITAMjXYbVKCd0KlOL7lAnDOQ88jQ2A=";
    };
    aarch64-darwin = {
      triple = "aarch64-apple-darwin";
      hash = "sha256-gmmYSCNrRVw88mBZGX2VmvTZwoJ+EKCtqpNst8Ny2D0=";
    };
  };
  target = targets.${stdenv.hostPlatform.system};
in
stdenv.mkDerivation (finalAttrs: {
  pname = "blyx-bin";
  version = "0.5.0";
  src = fetchurl {
    url = "https://github.com/Rahulchaube1/blyxxxx/releases/download/v${finalAttrs.version}/blyx-v${finalAttrs.version}-${target.triple}.tar.gz";
    inherit (target) hash;
  };
  sourceRoot = ".";
  dontConfigure = true;
  dontBuild = true;
  dontStrip = true;
  nativeBuildInputs = lib.optionals stdenv.hostPlatform.isLinux [ autoPatchelfHook ];
  buildInputs = lib.optionals stdenv.hostPlatform.isLinux [ stdenv.cc.cc.lib ];
  installPhase = ''
    runHook preInstall
    install -Dm755 blyxc "$out/bin/blyxc"
    if [ -f blyxc-selfhost ]; then
      install -Dm755 blyxc-selfhost "$out/bin/blyxc-selfhost"
      install -Dm644 share/blyx/compiler.blyx "$out/share/blyx/compiler.blyx"
    fi
    runHook postInstall
  '';
  doInstallCheck = stdenv.buildPlatform.canExecute stdenv.hostPlatform;
  installCheckPhase = ''
    runHook preInstallCheck
    test "$("$out/bin/blyxc" --version)" = "blyxc ${finalAttrs.version}"
    echo 'fn main() { println!(6 * 7); }' > check.blyx
    test "$("$out/bin/blyxc" run check.blyx)" = 42
    runHook postInstallCheck
  '';
  meta = {
    description = "Blyx numerical programming language compiler";
    homepage = "https://www.blyx-lang.space";
    license = with lib.licenses; [ mit asl20 ];
    platforms = builtins.attrNames targets;
    mainProgram = "blyxc";
  };
})
