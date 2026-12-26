//! Cratarr's fetchers (O2): the services an administrator sets up to fetch music, Lidarr and Soulseek (slskd). Their
//! kinds of trouble are `domain::failures`, so they need no `outside`.

pub mod lidarr;
pub mod slskd;

#[cfg(test)]
mod moved_tests;

/// Tests: `app` served on a port of this machine's own, at the address returned (`http://127.0.0.1:<port>`).
#[cfg(any(test, feature = "test-utils"))]
async fn served(app: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    cratarr_core::run::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}
