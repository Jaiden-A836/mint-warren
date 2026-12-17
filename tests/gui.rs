//! Starts the real window server of mint-warren and talks to it like a browser would.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;

use mint_warren::app::App;
use mint_warren::gui::Server;

fn fetch(port: u16, method: &str, target: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    let request = format!(
        "{method} {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("send");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).expect("read");
    String::from_utf8_lossy(&answer).into_owned()
}

#[test]
fn the_window_plays_a_turn_and_serves_sound() {
    let server = Server::bind(0).expect("bind");
    let (port, token) = (server.port(), server.token().to_owned());
    thread::scope(|scope| {
        scope.spawn(|| {
            let mut app = App::new(7);
            server
                .serve(Some(5), move |request| app.handle(request))
                .expect("serve");
        });
        let page = fetch(port, "GET", &format!("/?t={token}"), "");
        assert!(page.starts_with("HTTP/1.1 200"), "{page}");
        assert!(page.contains("<canvas"));
        assert!(page.contains("Content-Security-Policy"));
        let step = fetch(port, "POST", &format!("/api/step?t={token}"), "input=wait");
        assert!(step.contains("\"turn\":1"), "{step}");
        let sound = fetch(port, "GET", &format!("/audio/music.wav?t={token}"), "");
        assert!(sound.contains("audio/wav") && sound.contains("RIFF"));
        assert!(fetch(port, "GET", "/api/state", "").starts_with("HTTP/1.1 404"));
        assert!(fetch(port, "GET", "/api/state?t=nope", "").starts_with("HTTP/1.1 404"));
    });
}
