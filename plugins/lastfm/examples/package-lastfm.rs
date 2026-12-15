use honeyamp_plugins::{Manifest, Package};
use std::{fs, io::Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = Manifest::parse(include_bytes!("../plugin.json"))?;
    let executable = std::env::current_exe()?.parent().unwrap().parent().unwrap().join("honeyamp-lastfm");
    let package = Package::build(&manifest, &fs::read(executable)?)?;
    fs::File::create_new("lastfm.hamp")?.write_all(package.bytes())?;
    Ok(())
}
