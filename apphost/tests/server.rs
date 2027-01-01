use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::thread;

use choscormobile_apphost::app::{self, App};
use choscormobile_apphost::device::Alone;
use choscormobile_apphost::server::Server;
use choscormobile_ui::{Screen, Size, Theme};

fn ask(host: &str, path: &str, headers: &str, body: &str) -> Vec<u8> {
    let mut stream = TcpStream::connect(host).expect("connect");
    let length = body.len();
    write!(
        stream,
        "{path} HTTP/1.1\r\n{headers}Content-Length: {length}\r\n\r\n{body}"
    )
    .expect("send");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).expect("answer");
    answer
}

#[test]
fn only_its_own_page_can_use_it() {
    let server = Server::open(0).expect("server");
    let address = server.address();
    let host = address
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned();
    thread::spawn(move || {
        let size = Size {
            width: 360.0,
            height: 800.0,
        };
        let screen = Screen::new(size, 1.0, Theme::Light);
        let source = include_str!("../../apps/counter.luau");
        let mut device = Alone {
            app: app::start(source, screen).expect("app"),
            after: |_: &mut App| Ok(()),
        };
        server.run(&mut device).expect("server");
    });

    let status = |path: &str, headers: &str, body: &str| {
        String::from_utf8_lossy(&ask(&host, path, headers, body)[9..12]).into_owned()
    };
    let own = format!("Host: {host}\r\n");
    assert_eq!(status("GET /", &own, ""), "200");
    assert_eq!(status("GET /other", &own, ""), "404");
    assert_eq!(status("POST /touch", &own, "down 1 2"), "200");
    assert_eq!(status("POST /touch", &own, "down 1 NaN"), "400");
    assert_eq!(status("POST /key", &own, "text a"), "200");
    assert_eq!(status("POST /key", &own, "text \n"), "400");
    assert_eq!(status("POST /frame", &own, ""), "200");
    assert_eq!(status("GET /", "", ""), "403");
    assert_eq!(status("GET /", "Host: evil.example\r\n", ""), "403");
    let foreign = format!("{own}Origin: http://evil.example\r\n");
    assert_eq!(status("POST /screen", &foreign, ""), "403");

    let screen = ask(
        &host,
        "POST /screen",
        &format!("{own}Origin: http://{host}\r\n"),
        "",
    );
    let body = screen
        .windows(4)
        .position(|end| end == b"\r\n\r\n")
        .expect("body")
        + 4;
    assert_eq!(screen.len() - body, 28 + 360 * 800 * 4);
}
