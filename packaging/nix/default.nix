{ lib, stdenv, fetchurl, autoPatchelfHook }:

let
  targets = {
    x86_64-linux = {
      triple = "x86_64-unknown-linux-gnu";
      hash = "sha256-oWBoUf/z/IPqw9bF0b9pYVG5LCCiV3lbE32XqhEjYpY=";
    };
    aarch64-linux = {
      triple = "aarch64-unknown-linux-gnu";
      hash = "sha256-yBepnEhiRyu8Zh9kVTg2Wnx8ysRbhU2rkFUpV0/Xgl4=";
    };
    x86_64-darwin = {
      triple = "x86_64-apple-darwin";
      hash = "sha256-opTcIrq+Pghx3g1wrQg9u7l93J80Ii/lzlVWWPY54W8=";
    };
    aarch64-darwin = {
      triple = "aarch64-apple-darwin";
      hash = "sha256-w8cIDo7L2JvcOEch/SNT54APVD39MJ41DO2bNfFbcvk=";
    };
  };
  target = targets.${stdenv.hostPlatform.system};
in
stdenv.mkDerivation (finalAttrs: {
  pname = "blyx-bin";
  version = "0.6.0";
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
    mkdir -p "$out/bin" "$out/lib" "$out/include" "$out/share/blyx"
    install -m755 blyx blyxc blyxup "$out/bin/"
    install -m755 libblyxc.* "$out/lib/"
    install -m644 include/blyx.h "$out/include/"
    install -m644 blyx.py "$out/share/blyx/"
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
