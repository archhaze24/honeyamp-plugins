use honeyamp_plugins::{Manifest, Package};
use std::{fs, io::Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = Manifest::parse(include_bytes!("../plugin.json"))?;
    let builds = std::env::args_os().skip(1).map(fs::read).collect::<Result<Vec<_>, _>>()?;
    let package = if builds.is_empty() {
        let executable = std::env::current_exe()?
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("honeyamp-lastfm{}", std::env::consts::EXE_SUFFIX));
        Package::build(&manifest, &fs::read(executable)?)?
    } else {
        Package::build_native_bundle(&manifest, &builds.iter().map(Vec::as_slice).collect::<Vec<_>>())?
    };
    fs::File::create_new("lastfm.hamp")?.write_all(package.bytes())?;
    Ok(())
}
