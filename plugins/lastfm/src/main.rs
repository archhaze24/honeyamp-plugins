mod account;
mod api;
mod listen;
mod queue;
mod service;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let Some(command) = args.next() else {
        let mut service = service::Service::default();
        return honeyamp_plugin_sdk::run_session(move |request| service.handle(request)).map_err(|e| e.to_string());
    };
    if args.next().is_some() || !matches!(command.as_str(), "login" | "logout" | "clear") {
        return Err("Usage: honeyamp-lastfm login | logout | clear".into());
    }
    let dir = dirs::data_dir().ok_or("No data folder.")?.join("honeyamp/plugins/plugin-honeyamp.lastfm");
    let _lock = queue::lock(&dir)?;
    match command.as_str() {
        "login" => account::login(&dir),
        "logout" => {
            account::logout(&dir)?;
            queue::Queue::clear(&dir)
        }
        _ => queue::Queue::clear(&dir),
    }
}
