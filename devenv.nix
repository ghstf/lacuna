{
  pkgs, lib, ...
}:

{
  packages = [ pkgs.just pkgs.trunk pkgs.gzip pkgs.curl ];

  languages = {
    rust = {
      enable = true;
      channel = "stable";
      components = lib.mkOptionDefault [ "rust-src" ];
      targets = [ "wasm32-unknown-unknown" ];
    };
  };
}
