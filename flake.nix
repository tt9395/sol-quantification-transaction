{
  description = "Flake for event operations workspace";
  
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, rust-overlay, utils }:
    utils.lib.eachDefaultSystem (system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs {
          inherit system overlays;
        };

        # Use stable rust by default
        rustVersion = pkgs.rust-bin.nightly.latest.default;

        isDarwin = pkgs.stdenv.isDarwin;
        buildInputs = with pkgs; [
          # Rust toolchain with rustup
          rustup

          # Development tools
          rust-analyzer
          pkg-config
          
          # Build tools
          cmake
          protobuf
          clang
          llvmPackages.libcxxClang

          # Libraries often needed for Rust development
          openssl
          curl
          libiconv # Needed for Apple Silicon

          ansible

          flyway
          python312
          python312Packages.pip
          python312Packages.psycopg2
          python312Packages.pandas
        ];
      in
      {
        devShell = with pkgs; mkShell {
          inherit buildInputs;
          shellHook = ''
            # Initialize rustup if not already done
            if ! command -v rustup &> /dev/null; then
              rustup-init -y --no-modify-path

              rustup install nightly
              rustup default nightly
            fi

            export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"

            # Create venv if it doesn't exist
            if [ ! -d .venv ]; then
              python -m venv .venv
            fi
            # Activate venv
            source .venv/bin/activate
            
            # You can also automatically install requirements if you have a requirements.txt
            #pip install -r requirements.txt
          '';

          # Set RUST_SRC_PATH for rust-analyzer
          RUST_SRC_PATH = "${rustVersion}/lib/rustlib/src/rust/library";
          RUSTUP_TOOLCHAIN = "nightly";
          
          # For openssl-sys
          OPENSSL_DIR = "${pkgs.openssl.dev}";
          OPENSSL_INCLUDE_DIR = "${pkgs.openssl.dev}/include";
          OPENSSL_LIB_DIR = "${pkgs.openssl.out}/lib";
          
          # C++ compiler configuration for protobuf
          CXX = "${pkgs.clang}/bin/clang++";
          CC = "${pkgs.clang}/bin/clang";
          PROTOC = "${pkgs.protobuf}/bin/protoc";
          LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
        };
      }
    );
}
