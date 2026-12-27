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
    pub scrobble: Option<(u64, Listen)>,
}

struct Play {
    identity: Value,
    listen: Listen,
    counter: u64,
    elapsed: u64,
    announced: bool,
    sent: bool,
}

#[derive(Default)]
pub struct Tracker(Option<Play>);

impl Tracker {
    pub fn sample(&mut self, state: &Value, gap: u64, now: u64) -> Events {
        // An external player can leave a paused local track in the same snapshot.
        // Keep its play ID so returning to that track cannot submit it twice.
        if !state["external"].is_null() {
            return Events::default();
        }
        let playing = state["playback"] == "playing";
        let current = &state["current"];
        let (Some(id), Some(counter)) = (state["play_id"].as_u64(), state["played_ms"].as_u64()) else {
            return Events::default();
        };
        if id == 0 || current["entry_id"].is_null() || (!playing && state["playback"] != "paused") {
            return Events::default();
        }
        let identity = serde_json::json!([current["entry_id"], current["id"], current["provider"], id]);
        if self.0.as_ref().is_none_or(|play| play.identity != identity) {
            let Ok(track) = serde_json::from_value::<Track>(current.clone()) else {
                return Events::default();
            };
            if !playing || track.artist.trim().is_empty() || track.title.trim().is_empty() || track.duration_ms == 0 {
                return Events::default();
            }
            // Never import a partial listen from before the service started.
            let elapsed = if counter <= gap.min(2000) { counter } else { 0 };
            self.0 = Some(Play {
                identity,
                listen: Listen { track, timestamp: now.saturating_sub(elapsed / 1000) },
                counter,
                elapsed,
                announced: false,
                sent: false,
            });
        }
        let play = self.0.as_mut().expect("active play");
        play.elapsed = play.elapsed.saturating_add(counter.saturating_sub(play.counter));
        play.counter = play.counter.max(counter);
        let mut events = Events::default();
        if playing && play.elapsed > 0 && !play.announced {
            events.now = Some(play.listen.track.clone());
            play.announced = true;
        }
        let duration = play.listen.track.duration_ms;
        if !play.sent && duration > 30_000 && play.elapsed >= duration.div_ceil(2).min(240_000) {
            play.sent = true;
            events.scrobble = Some((id, play.listen.clone()));
        }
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
                assert_eq!(e.scrobble.map(|(play, l)| (play, l.timestamp)), (duration > 30000).then_some((id, 1000)));
                assert!(t.sample(&s, 500, 1030).scrobble.is_none());
            }
        }
    }

    #[test]
    fn positions_never_count_and_external_playback_cannot_resubmit_a_track() {
        let mut t = Tracker::default();
        let mut s = state(40000, 0);
        for i in 0..=45 {
            s["position_ms"] = json!(500 * i);
            let e = t.sample(&s, 500, 100 + i / 2);
            assert!(e.now.is_none() && e.scrobble.is_none());
        }
        s["play_id"] = json!(1);
        s["played_ms"] = json!(0);
        t.sample(&s, 500, 130);
        s["playback"] = json!("paused");
        s["position_ms"] = json!(39000);
        assert!(t.sample(&s, 60000, 190).scrobble.is_none());
        s["playback"] = json!("playing");
        s["played_ms"] = json!(20000);
        assert!(t.sample(&s, 500, 210).scrobble.is_some());
        s["external"] = json!({"playing": true});
        assert!(t.sample(&s, 500, 211).now.is_none());
        s["external"] = Value::Null;
        s["played_ms"] = json!(41000);
        let e = t.sample(&s, 500, 232);
        assert!(e.now.is_none() && e.scrobble.is_none());
        s["current"]["provider"] = json!("music");
        s["play_id"] = json!(2);
        s["played_ms"] = json!(250);
        assert!(t.sample(&s, 500, 233).now.is_some());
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
        assert_eq!(t.0.unwrap().elapsed, 0);
    }
}
