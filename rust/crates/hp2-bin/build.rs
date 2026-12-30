use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var_os("CARGO_FEATURE_LINK_XBOXRECOMP").is_none() {
        return;
    }

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo = manifest.join("../../..");
    let build_dir = repo.join("build-linux");
    let gen_build_dir = repo.join("build-linux-gen");
    for lib in [
        "src/kernel/libxbox_kernel.a",
        "src/video/libxbox_video.a",
        "src/input/libxbox_input.a",
        "src/apu/libxbox_apu.a",
    ] {
        println!("cargo:rerun-if-changed={}", build_dir.join(lib).display());
    }
    println!(
        "cargo:rerun-if-changed={}",
        gen_build_dir.join("libhp2_gen.a").display()
    );

    for sub in [
        "src/kernel",
        "src/d3d",
        "src/audio",
        "src/apu",
        "src/nv2a",
        "src/usb",
        "src/input",
        "src/video",
        "src/platform",
    ] {
        println!(
            "cargo:rustc-link-search=native={}",
            build_dir.join(sub).display()
        );
    }
    if gen_build_dir.exists() {
        println!("cargo:rustc-link-search=native={}", gen_build_dir.display());
        println!("cargo:rustc-link-lib=static=hp2_gen");
    }

    println!("cargo:rustc-link-lib=static=xbox_video");
    println!("cargo:rustc-link-lib=static=xbox_dsound");
    println!("cargo:rustc-link-lib=static=xbox_usb");
    println!("cargo:rustc-link-lib=static=xbox_input");
    println!("cargo:rustc-link-lib=static=xbox_nv2a");
    println!("cargo:rustc-link-lib=static=xbox_apu");
    println!("cargo:rustc-link-lib=static=xbox_d3d8");
    println!("cargo:rustc-link-lib=static=xbox_kernel");
    println!("cargo:rustc-link-lib=static=platform");

    // System libraries required by xboxrecomp Linux build
    println!("cargo:rustc-link-lib=crypto");
    println!("cargo:rustc-link-lib=SDL2");
    println!("cargo:rustc-link-lib=epoxy");
    println!("cargo:rustc-link-lib=m");
    println!("cargo:rustc-link-lib=pthread");
}
