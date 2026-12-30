use honeyamp_plugins::{
    Host, Package, Registry,
    source::{Reply, Request, SOURCE},
};
use serde_json::json;

pub fn upgrade(package: &Package, action: &str, tab: &str, host: &mut dyn Host) -> Registry {
    // Exercise the previous manifest and saved row format without distributing an older binary.
    let mut previous = package.manifest().clone();
    previous.version = "0.1.0".parse().unwrap();
    previous.provides.insert(SOURCE.into(), "1.0.0".parse().unwrap());
    let id = previous.id.as_str();
    let old = Package::build(&previous, package.payload()).unwrap();
    let mut registry = Registry::open(":memory:".as_ref()).unwrap();
    registry.install(&old, "local").unwrap();
    registry.approve(id, old.digest()).unwrap();
    registry.select(SOURCE, Some(id)).unwrap();
    let row = serde_json::from_value(json!({"id":"gb:song:12","kind":"track","title":"Saved"})).unwrap();
    registry.invoke_item_action(id, old.digest(), action, &row, host).unwrap();
    registry.install(package, "local").unwrap();
    let browse = Request::Browse { tab: tab.into(), cursor: None };
    assert!(registry.invoke_source(id, package.digest(), &browse, host).is_err());
    registry.approve(id, package.digest()).unwrap();
    registry.select(SOURCE, Some(id)).unwrap();
    assert!(registry.invoke_item_action(id, old.digest(), action, &row, host).is_err());
    let Reply::Page(page) = registry.invoke_source(id, package.digest(), &browse, host).unwrap() else { panic!() };
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].id, row.id);
    assert_eq!(page.items[0].play, action == "queue");
    registry.invoke_item_action(id, package.digest(), action, &page.items[0], host).unwrap();
    registry
}
