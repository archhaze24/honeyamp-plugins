#![cfg(prboom)]

use std::{env, fs, io::Write, path::Path};

use honeyamp_plugins::{Host, Manifest, Package, Registry};
use serde_json::{Value, json};

struct TestHost;
impl Host for TestHost {
    fn call(&mut self, method: &str, _: Value) -> Result<Value, String> {
        panic!("Unexpected host call {method}");
    }
}

#[test]
#[ignore = "requires FREEDOOM_WAD"]
fn installed_job() {
    let wad = env::var("FREEDOOM_WAD").unwrap();
    let manifest = Manifest::parse(include_bytes!("../plugin.json")).unwrap();
    let exe = fs::read(env!("CARGO_BIN_EXE_honeyamp-freedoom")).unwrap();
    let package = Package::build(&manifest, &exe).unwrap();
    let mut registry = Registry::open(Path::new(":memory:")).unwrap();
    let id = &manifest.id;
    registry.install(&package, "local").unwrap();
    assert!(registry.resident(id, package.digest(), "play").is_err());
    assert!(registry.resident(id, package.digest(), "check").is_err());
    registry.approve(id, package.digest()).unwrap();
    registry.set_setting(id, "wad", Some(json!(wad))).unwrap();
    let mut job = registry.resident(id, package.digest(), "check").unwrap();
    let mut step = || job.step(json!({"focused":true}), &mut TestHost).unwrap();
    assert_eq!(step()["next_ms"], 16);
    for done in 1..140 {
        assert_eq!(step()["progress"]["done"], done);
    }
    let result = step();
    println!("{result}");
    assert!(result["message"].as_str().unwrap().contains("140 frames at 320x200"));
    assert!(job.take_frame().is_none());
    drop(job);

    let capture = |key: &str| {
        let mut job = registry.resident(id, package.digest(), "play").unwrap();
        let reply = json!({"panel":{"width":320,"height":200},"next_ms":16});
        assert_eq!(job.step(json!({}), &mut TestHost).unwrap(), reply);
        assert!(job.take_frame().is_none());
        let mut frames = vec![];
        let mut audible = false;
        for i in 0..28 {
            // Resume advances exactly one frame regardless of machine speed.
            let paused = json!({"panel":{"focused":false,"keys":["m"]}});
            assert_eq!(job.step(paused, &mut TestHost).unwrap(), reply);
            assert!(job.take_frame().is_none());
            let keys = if (10..13).contains(&i) { vec![key] } else { vec![] };
            let input = json!({"panel":{"focused":true,"keys":keys}});
            assert_eq!(job.step(input, &mut TestHost).unwrap(), reply);
            let frame = job.take_frame().unwrap();
            let (pixels, pcm) = frame.split_at(320 * 200 * 2);
            assert_eq!(pcm.len(), 735 * 4);
            audible |= pcm.iter().any(|&b| b != 0);
            if matches!(i, 9 | 27) {
                frames.push(pixels.to_vec());
            }
        }
        assert!(audible);
        std::thread::sleep(std::time::Duration::from_millis(110));
        let input = json!({"panel":{"focused":true,"keys":[]}});
        assert_eq!(job.step(input, &mut TestHost).unwrap(), reply);
        assert_eq!(job.take_frame().unwrap().len(), 320 * 200 * 2 + 17640);
        frames
    };
    let idle = capture("escape");
    let menu = capture("m");
    assert!(idle[0] == menu[0]);
    assert!(idle[1] != menu[1]);
    if let Some(output) = env::var_os("FREEDOOM_PACKAGE") {
        fs::File::create_new(output).unwrap().write_all(package.bytes()).unwrap();
    }
}
