use std::fs;
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use choscormobile_app::{Failure, Received};
use choscormobile_apphost::network::Network;

const MOST_WAITING: Duration = Duration::from_secs(20);
const PAGE: &str = "<p>A page from another program</p>";

struct Site {
    folder: PathBuf,
    process: Child,
    port: u16,
    authority: Vec<u8>,
}

impl Drop for Site {
    fn drop(&mut self) {
        drop(self.process.kill());
        drop(self.process.wait());
        drop(fs::remove_dir_all(&self.folder));
    }
}

fn openssl(folder: &Path, arguments: &str) {
    let output = Command::new("openssl")
        .current_dir(folder)
        .args(arguments.split(' '))
        .output()
        .expect("the tests need OpenSSL 3");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{arguments}: {errors}");
}

fn free_port() -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    listener.local_addr().expect("an address").port()
}

fn site(name: &str) -> Site {
    let folder = format!("choscormobile-network-{}-{name}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    fs::create_dir_all(&folder).expect("a folder");
    let new = "req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 2";
    openssl(
        &folder,
        &format!("{new} -keyout root.key -out root.pem -subj /CN=root"),
    );
    openssl(&folder, "x509 -in root.pem -outform DER -out root.der");
    openssl(
        &folder,
        &format!(
            "{new} -keyout site.key -out site.pem -subj /CN=site -CA root.pem -CAkey root.key -addext subjectAltName=DNS:localhost -addext basicConstraints=critical,CA:FALSE"
        ),
    );
    fs::write(folder.join("page"), PAGE).expect("a page");
    let port = free_port();
    let arguments =
        format!("s_server -quiet -accept {port} -cert site.pem -key site.key -tls1_3 -WWW");
    let process = Command::new("openssl")
        .current_dir(&folder)
        .args(arguments.split(' '))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("a server");
    let start = Instant::now();
    while TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err() {
        assert!(start.elapsed() < MOST_WAITING, "the server never started");
        thread::sleep(Duration::from_millis(20));
    }
    let authority = fs::read(folder.join("root.der")).expect("the authority");
    Site {
        folder,
        process,
        port,
        authority,
    }
}

fn answer(network: &mut Network, port: u16) -> Result<String, Failure> {
    network.open(1, "localhost", port)?;
    let mut question = &b"GET /page HTTP/1.0\r\n\r\n"[..];
    let mut answer = Vec::new();
    let mut piece = [0; 1000];
    let start = Instant::now();
    let result = loop {
        assert!(start.elapsed() < MOST_WAITING, "no end");
        question = &question[network.write(1, question)..];
        match network.read(1, &mut piece) {
            Received::Bytes(count) => answer.extend(&piece[..count]),
            Received::NothingYet => thread::sleep(Duration::from_millis(2)),
            Received::Finished => break Ok(String::from_utf8(answer).expect("text")),
            Received::Failed(failure) => break Err(failure),
        }
    };
    network.close(1);
    result
}

fn proxy(answer: &'static str) -> String {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let place = listener.local_addr().expect("an address").to_string();
    thread::spawn(move || {
        let (mut near, _) = listener.accept().expect("a line");
        let mut reader = BufReader::new(near.try_clone().expect("a copy"));
        let mut first = String::new();
        reader.read_line(&mut first).expect("a question");
        let mut line = first.clone();
        while line != "\r\n" {
            line.clear();
            reader.read_line(&mut line).expect("a line");
        }
        near.write_all(answer.as_bytes()).expect("an answer");
        let target = first.split(' ').nth(1).expect("a target");
        let Ok(mut far) = TcpStream::connect(target) else {
            return;
        };
        let mut back = far.try_clone().expect("a copy");
        thread::spawn(move || {
            drop(io::copy(&mut back, &mut near));
            drop(near.shutdown(Shutdown::Both));
        });
        drop(io::copy(&mut reader, &mut far));
    });
    place
}

#[test]
fn a_page_arrives_from_another_program() {
    let site = site("direct");
    let mut network = Network::new(&site.authority, None).expect("a network");
    let page = answer(&mut network, site.port).expect("an answer");
    assert!(page.ends_with(PAGE), "{page}");
}

#[test]
fn a_page_arrives_through_a_proxy() {
    let site = site("proxy");
    let through = proxy("HTTP/1.1 200 Go on\r\nVia: test\r\n\r\n");
    let mut network = Network::new(&site.authority, Some(through)).expect("a network");
    let page = answer(&mut network, site.port).expect("an answer");
    assert!(page.ends_with(PAGE), "{page}");
}

#[test]
fn a_site_that_nobody_vouches_for_is_refused() {
    let site = site("stranger");
    let mut network = Network::new(&[], None).expect("a network");
    assert_eq!(answer(&mut network, site.port), Err(Failure::NotTrusted));
}

#[test]
fn nobody_there_and_a_proxy_that_refuses_are_no_answer() {
    let port = free_port();
    let mut network = Network::new(&[], None).expect("a network");
    assert_eq!(answer(&mut network, port), Err(Failure::NoAnswer));
    let refusing = proxy("HTTP/1.1 403 Forbidden\r\n\r\n");
    let mut network = Network::new(&[], Some(refusing)).expect("a network");
    assert_eq!(answer(&mut network, port), Err(Failure::NoAnswer));
}
