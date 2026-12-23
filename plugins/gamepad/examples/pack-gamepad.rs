use honeyamp_plugins::{Manifest, Package};
use std::fs::{File, read};
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [binary, destination] = args.as_slice() else {
        return Err("Usage: pack-gamepad EXECUTABLE OUTPUT.hamp".into());
    };
    let manifest = Manifest::parse(include_bytes!("../plugin.json"))?;
    #[cfg(feature = "virtual-controller")]
    let manifest = {
        let mut test = manifest;
        test.name = "Gamepad (virtual test)".into();
        test.version = concat!(env!("CARGO_PKG_VERSION"), "-test.1").parse()?;
        test
    };
    let package = Package::build(&manifest, &read(binary)?)?;
    File::create_new(destination)?.write_all(package.bytes())?;
    Ok(())
}
