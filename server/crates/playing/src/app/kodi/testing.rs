//! A Kodi for the driver's tests, here and in the crates above.
use std::sync::{Arc, Mutex};

use axum::{Json, Router, routing::post};
use serde_json::{Value, json};

use cratarr_base::app::playon_base::QueueTrack;

/// A queue's track of Cratarr's named `id`.
pub fn t(id: &str) -> QueueTrack {
    QueueTrack { entry: format!("e-{id}"), source: "cratarr".into(), id: id.into(), name: id.into(), ..QueueTrack::default() }
}

/// A Kodi that writes down what it is asked and answers as Kodi does, playing what it was told to. Its playlist changing is not its
/// sound changing: a playlist emptied plays its track on, Next after the last leaves the playlist (`position` -1) with that track
/// playing on, and the playing place cannot be taken out (Kodi's PlayListPlayer.cpp and PlaylistOperations.cpp).
#[derive(Default)]
pub struct FakeKodi {
    pub calls: Vec<(String, Value)>,
    pub playlist: Vec<String>,
    pub position: i64,
    pub speed: f64,
    /// The file heard; none stopped, or before anything was opened.
    pub sounds: Option<String>,
    /// Stopped: no player is active.
    pub stopped: bool,
    /// Kodi's own repeat; off where never told.
    pub repeat: Option<String>,
}

impl FakeKodi {
    /// Plays its playlist from `at`.
    fn plays(&mut self, at: i64) {
        (self.position, self.speed, self.stopped) = (at, 1.0, false);
        self.sounds = usize::try_from(at).ok().and_then(|p| self.playlist.get(p)).cloned();
    }
}

/// Its address, and what it holds.
pub async fn fake() -> (String, Arc<Mutex<FakeKodi>>) {
    let k = Arc::new(Mutex::new(FakeKodi::default()));
    let state = k.clone();
    let app = Router::new().route(
        "/jsonrpc",
        post(move |Json(req): Json<Value>| {
            let k = state.clone();
            async move {
                let mut k = k.lock().unwrap();
                let (method, params) = (req["method"].as_str().unwrap_or_default().to_string(), req["params"].clone());
                k.calls.push((method.clone(), params.clone()));
                let result = match method.as_str() {
                    "Playlist.Clear" => {
                        k.playlist.clear();
                        k.position = -1;
                        json!("OK")
                    }
                    "Playlist.Add" => {
                        for i in params["item"].as_array().cloned().unwrap_or_default() {
                            k.playlist.push(i["file"].as_str().unwrap().to_string());
                        }
                        json!("OK")
                    }
                    "Playlist.Insert" => {
                        let at = params["position"].as_u64().unwrap() as usize;
                        k.playlist.insert(at, params["item"]["file"].as_str().unwrap().to_string());
                        k.position += i64::from(k.position >= at as i64);
                        json!("OK")
                    }
                    "Playlist.Remove" => {
                        let at = params["position"].as_u64().unwrap() as usize;
                        if k.sounds.is_some() && k.position == at as i64 {
                            return Json(json!({ "jsonrpc": "2.0", "id": req["id"], "error": { "code": -32602, "message": "Invalid params." } }));
                        }
                        k.playlist.remove(at);
                        k.position -= i64::from(k.position > at as i64);
                        json!("OK")
                    }
                    "Playlist.Swap" => {
                        let (a, b) = (params["position1"].as_u64().unwrap() as usize, params["position2"].as_u64().unwrap() as usize);
                        k.playlist.swap(a, b);
                        k.position = [(a, b), (b, a)].iter().find(|(x, _)| *x as i64 == k.position).map_or(k.position, |(_, y)| *y as i64);
                        json!("OK")
                    }
                    "Player.Open" => {
                        k.plays(params["item"]["position"].as_i64().unwrap_or(0));
                        if let Some(file) = params["item"]["file"].as_str() {
                            k.sounds = Some(file.to_string());
                        }
                        json!("OK")
                    }
                    "Player.GoTo" => {
                        let to = match params["to"].as_str() {
                            Some("next") => k.position + 1,
                            Some(_) => k.position - 1,
                            None => params["to"].as_i64().unwrap(),
                        };
                        if to >= 0 && to < k.playlist.len() as i64 {
                            k.plays(to);
                        } else if to > 0 {
                            k.position = -1;
                        }
                        json!("OK")
                    }
                    "Player.Stop" => {
                        (k.speed, k.sounds, k.stopped) = (0.0, None, true);
                        json!("OK")
                    }
                    "Player.SetRepeat" => {
                        k.repeat = params["repeat"].as_str().map(str::to_string);
                        json!("OK")
                    }
                    "Player.PlayPause" => {
                        k.speed = match &params["play"] {
                            Value::Bool(b) => f64::from(u8::from(*b)),
                            _ => 1.0 - k.speed,
                        };
                        json!({ "speed": k.speed })
                    }
                    "Player.GetActivePlayers" if k.stopped => json!([]),
                    "Player.GetActivePlayers" => json!([{ "playerid": 0, "type": "audio" }]),
                    "Player.GetProperties" => json!({
                        "position": k.position, "speed": k.speed, "repeat": k.repeat.as_deref().unwrap_or("off"),
                        "time": { "hours": 0, "minutes": 1, "seconds": 2, "milliseconds": 500 },
                        "totaltime": { "hours": 0, "minutes": 4, "seconds": 0, "milliseconds": 0 },
                    }),
                    "Player.GetItem" => json!({ "item": { "file": k.playlist.get(k.position as usize).cloned().unwrap_or_default() } }),
                    "Playlist.GetItems" => json!({ "items": k.playlist.iter().map(|f| json!({ "file": f })).collect::<Vec<_>>() }),
                    "Application.GetProperties" => json!({ "volume": 80 }),
                    _ => json!("OK"),
                };
                Json(json!({ "jsonrpc": "2.0", "id": req["id"], "result": result }))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    cratarr_core::run::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, k)
}
