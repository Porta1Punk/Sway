//! Local Spotify identity is only a wake-up hint. No native metadata or control is used.
use tauri::{AppHandle, Emitter};
pub fn spotify_identity(id: &str) -> bool {
    id.eq_ignore_ascii_case("Spotify.exe")
        || (id.starts_with("SpotifyAB.SpotifyMusic_") && id.ends_with("!Spotify"))
}
pub struct Watcher(
    Option<std::sync::mpsc::Sender<()>>,
    std::sync::Arc<std::sync::Mutex<String>>,
);
impl Watcher {
    pub fn stop(&self) {
        if let Some(tx) = &self.0 {
            let _ = tx.send(());
        }
    }
    pub fn status(&self) -> String {
        self.1.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}
impl Drop for Watcher {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            let _ = stop.send(());
        }
    }
}
pub fn start(app: AppHandle) -> Watcher {
    let (tx, rx) = std::sync::mpsc::channel();
    let status = std::sync::Arc::new(std::sync::Mutex::new("starting".to_string()));
    let thread_status = status.clone();
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            if watch(app, rx, thread_status.clone()).is_err() {
                *thread_status.lock().unwrap_or_else(|e| e.into_inner()) =
                    "unavailable · adaptive polling".into();
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (app, rx);
        }
    });
    Watcher(Some(tx), status)
}
#[cfg(windows)]
fn watch(
    app: AppHandle,
    stop: std::sync::mpsc::Receiver<()>,
    status: std::sync::Arc<std::sync::Mutex<String>>,
) -> windows::core::Result<()> {
    use windows::{
        Foundation::TypedEventHandler,
        Media::Control::{
            GlobalSystemMediaTransportControlsSession as Session,
            GlobalSystemMediaTransportControlsSessionManager as Manager,
        },
    };
    #[link(name = "runtimeobject")]
    unsafe extern "system" {
        fn RoInitialize(kind: u32) -> i32;
        fn RoUninitialize();
    }
    if unsafe { RoInitialize(1) } < 0 {
        *status.lock().unwrap_or_else(|e| e.into_inner()) = "unavailable · adaptive polling".into();
        return Ok(());
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() };
        }
    }
    let _apartment = Apartment;
    struct Subscription {
        session: Session,
        playback: i64,
        media: i64,
    }
    impl Drop for Subscription {
        fn drop(&mut self) {
            let _ = self.session.RemovePlaybackInfoChanged(self.playback);
            let _ = self.session.RemoveMediaPropertiesChanged(self.media);
        }
    }
    fn bind(
        manager: &Manager,
        app: &AppHandle,
        subs: &std::sync::Mutex<Vec<Subscription>>,
    ) -> windows::core::Result<()> {
        let mut list = subs.lock().unwrap_or_else(|e| e.into_inner());
        list.clear();
        for session in manager.GetSessions()? {
            if !spotify_identity(&session.SourceAppUserModelId()?.to_string()) {
                continue;
            }
            let app1 = app.clone();
            let playback = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                let _ = app1.emit("spotify-local-signal", ());
                Ok(())
            }))?;
            let app2 = app.clone();
            let media =
                match session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = app2.emit("spotify-local-signal", ());
                    Ok(())
                })) {
                    Ok(t) => t,
                    Err(e) => {
                        let _ = session.RemovePlaybackInfoChanged(playback);
                        return Err(e);
                    }
                };
            list.push(Subscription {
                session,
                playback,
                media,
            });
        }
        Ok(())
    }
    let manager = Manager::RequestAsync()?.join()?;
    let subs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    bind(&manager, &app, &subs)?;
    *status.lock().unwrap_or_else(|e| e.into_inner()) = format!(
        "listening · {} identified Spotify sessions",
        subs.lock().unwrap_or_else(|e| e.into_inner()).len()
    );
    let m = manager.clone();
    let a = app.clone();
    let s = subs.clone();
    let token = manager.SessionsChanged(&TypedEventHandler::new(move |_, _| {
        let _ = bind(&m, &a, &s);
        Ok(())
    }))?;
    let _ = stop.recv();
    let _ = manager.RemoveSessionsChanged(token);
    subs.lock().unwrap_or_else(|e| e.into_inner()).clear();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn does_not_associate_other_media_sessions() {
        assert!(spotify_identity("Spotify.exe"));
        assert!(spotify_identity(
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        ));
        for id in [
            "Chrome",
            "MSEdge",
            "SpotifyFake.exe",
            "fooSpotify.exe",
            "SpotifyAB.Other_zpd!Spotify",
        ] {
            assert!(!spotify_identity(id));
        }
    }
}
