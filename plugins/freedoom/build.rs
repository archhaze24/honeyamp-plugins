use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(prboom)");
    println!("cargo:rerun-if-env-changed=PRBOOM_DIR");
    println!("cargo:rerun-if-changed=bridge.c");
    let Some(path) = env::var_os("PRBOOM_DIR") else { return };
    let dir = PathBuf::from(path).canonicalize().expect("Invalid PRBOOM_DIR");
    let include = dir.join("libretro/libretro-common/include");
    println!("cargo:rerun-if-changed={}", include.join("libretro.h").display());
    println!("cargo:rerun-if-changed={}", dir.join("libprboom.a").display());
    let dirent = dir.join("libretro/libretro-common/file/retro_dirent.c");
    println!("cargo:rerun-if-changed={}", dirent.display());
    cc::Build::new().include(include).file("bridge.c").file(dirent).compile("bridge");
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static=prboom");
    // The static archive leaves libretro's CFBundle calls for the final link.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
    }
    println!("cargo:rustc-cfg=prboom");
}
