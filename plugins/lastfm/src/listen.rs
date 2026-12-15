use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Track {
    pub artist: String,
    pub title: String,
    #[serde(default)]
    pub album: Option<String>,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Listen {
    pub track: Track,
    pub timestamp: u64,
}

#[derive(Default)]
pub struct Events {
    pub now: Option<Track>,
    pub scrobble: Option<Listen>,
}

struct Play {
    identity: Value,
    listen: Listen,
    position: u64,
    counter: Option<u64>,
    playing: bool,
    elapsed: u64,
    announced: bool,
    sent: bool,
}

#[derive(Default)]
pub struct Tracker(Option<Play>);

impl Tracker {
    pub fn sample(&mut self, state: &Value, gap: u64, now: u64) -> Events {
        let playing = state["playback"] == "playing";
        let current = &state["current"];
        let Ok(track) = serde_json::from_value::<Track>(current.clone()) else {
            self.0 = None;
            return Events::default();
        };
        let Some(position) = state["position_ms"].as_u64() else {
            self.0 = None;
            return Events::default();
        };
        if (!playing && state["playback"] != "paused")
            || !state["external"].is_null()
            || track.artist.trim().is_empty()
            || track.title.trim().is_empty()
            || track.duration_ms == 0
            || current["entry_id"].is_null()
        {
            self.0 = None;
            return Events::default();
        }
        let id = state["play_id"].as_u64().filter(|n| *n > 0);
        let counter = id.and_then(|_| state["played_ms"].as_u64());
        let identity = serde_json::json!([current["entry_id"], current["id"], current["provider"], id]);
        let previous = self.0.take();
        let mut play = match previous {
            Some(p)
                if p.identity == identity
                    && !(id.is_none()
                        && playing
                        && p.playing
                        && p.position > position
                        && p.position.abs_diff(track.duration_ms) <= 1500
                        && position < 1500
                        && p.sent) =>
            {
                p
            }
            _ => {
                if !playing {
                    return Events::default();
                }
                // Do not import listening time from before the service started.
                let initial = counter.unwrap_or(position);
                let elapsed = if initial <= gap.min(2000) { initial } else { 0 };
                Play {
                    identity,
                    listen: Listen { track, timestamp: now.saturating_sub(elapsed / 1000) },
                    position,
                    counter,
                    playing,
                    elapsed,
                    announced: false,
                    sent: false,
                }
            }
        };
        let delta = match (play.counter, counter) {
            (Some(old), Some(new)) => new.saturating_sub(old),
            (None, None) if playing && play.playing && gap <= 2000 => {
                let step = position.saturating_sub(play.position);
                if step <= gap + 150 { step.min(gap) } else { 0 }
            }
            _ => 0,
        };
        play.counter = counter;
        play.position = position;
        play.playing = playing;
        play.elapsed = play.elapsed.saturating_add(delta);
        let mut events = Events::default();
        if playing && play.elapsed > 0 && !play.announced {
            events.now = Some(play.listen.track.clone());
            play.announced = true;
        }
        let duration = play.listen.track.duration_ms;
        if !play.sent && duration > 30_000 && play.elapsed >= duration.div_ceil(2).min(240_000) {
            play.sent = true;
            events.scrobble = Some(play.listen.clone());
        }
        self.0 = Some(play);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub fn state(duration: u64, pos: u64) -> Value {
        json!({"playback":"playing","current":{"entry_id":1,"id":"x","artist":"A","title":"B","duration_ms":duration},"position_ms":pos})
    }

    #[test]
    fn exact_boundaries_and_repeat() {
        for (duration, threshold) in [(30000, 15000), (30001, 15001), (900000, 240000)] {
            let mut t = Tracker::default();
            let mut s = state(duration, 0);
            for id in [1, 2] {
                s["play_id"] = json!(id);
                s["played_ms"] = json!(0);
                assert!(t.sample(&s, 500, 1000).now.is_none());
                s["played_ms"] = json!(threshold - 1);
                s["position_ms"] = json!(duration - 10);
                let e = t.sample(&s, 500, 1010);
                assert!(e.now.is_some() && e.scrobble.is_none());
                s["played_ms"] = json!(threshold);
                s["position_ms"] = json!(0);
                let e = t.sample(&s, 500, 1020);
                assert!(e.now.is_none());
                assert_eq!(e.scrobble.map(|l| l.timestamp), (duration > 30000).then_some(1000));
                assert!(t.sample(&s, 500, 1030).scrobble.is_none());
            }
        }
    }

    #[test]
    fn legacy_pause_seek_stall_and_wrap() {
        let mut t = Tracker::default();
        let mut s = state(40000, 0);
        t.sample(&s, 500, 100);
        for pos in [35000, 35000, 5000] {
            s["position_ms"] = json!(pos);
            assert!(t.sample(&s, 500, 101).now.is_none());
        }
        for i in 1..=20 {
            if i == 10 {
                s["playback"] = json!("paused");
                t.sample(&s, 60000, 171);
                s["playback"] = json!("playing");
                t.sample(&s, 500, 172);
            }
            s["position_ms"] = json!(5000 + i * 1000);
            let e = t.sample(&s, 1000, 172 + i);
            assert_eq!(e.now.is_some(), i == 1);
            assert_eq!(e.scrobble.is_some(), i == 20);
        }
        t.sample(&state(40000, 39900), 500, 195);
        assert!(t.sample(&state(40000, 300), 500, 196).now.is_some());
    }

    #[test]
    fn no_credit_for_old_or_unrelated_audio() {
        let mut t = Tracker::default();
        let mut s = state(40000, 30000);
        s["play_id"] = json!(1);
        s["played_ms"] = json!(30000);
        assert!(t.sample(&s, 500, 100).scrobble.is_none());
        s["external"] = json!({"playing":true});
        s["played_ms"] = json!(60000);
        assert!(t.sample(&s, 500, 130).scrobble.is_none());
        assert!(t.0.is_none());
    }
}
