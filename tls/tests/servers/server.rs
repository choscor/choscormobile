use choscormobile_tls::channel::{Channel, Failure, Read, Trust};
use choscormobile_tls::provider::provider;
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, SignatureVerificationAlgorithm, TrustAnchor};
use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Read as _, Write as _};
use std::iter;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const NOW: u64 = 1_900_000_000;
pub const LATER: u64 = NOW + 400 * 86_400;
const WAIT_FOR_CHANGED_LENGTH: Duration = Duration::from_millis(400);
const MOST_WAITING: Duration = Duration::from_secs(20);

static FOLDERS: AtomicU32 = AtomicU32::new(0);

pub struct Folder(PathBuf);

pub struct Authority {
    folder: Folder,
}

pub struct Identity {
    folder: Folder,
}

pub struct Server {
    process: Child,
    port: u16,
    _folder: Option<Folder>,
}

pub struct Line {
    stream: TcpStream,
    pub channel: Channel,
    pub sent: Vec<u8>,
    pub received: Vec<u8>,
    pub change_at: Option<usize>,
}

impl Folder {
    fn new() -> Self {
        let number = FOLDERS.fetch_add(1, Ordering::Relaxed);
        let name = format!("choscormobile-tls-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn openssl(folder: &Folder, arguments: &[&str]) {
    let output = Command::new("openssl")
        .current_dir(&folder.0)
        .args(arguments)
        .output()
        .expect("the tests need OpenSSL 3");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{arguments:?}: {errors}");
}

fn create_key(folder: &Folder, kind: &str, file: &str) {
    let curve = format!("ec_paramgen_curve:{kind}");
    let mut arguments = vec!["genpkey", "-out", file, "-algorithm"];
    match kind {
        "ED25519" => arguments.push(kind),
        "RSA" => arguments.extend([kind, "-pkeyopt", "rsa_keygen_bits:2048"]),
        _ => arguments.extend(["EC", "-pkeyopt", &curve]),
    }
    openssl(folder, &arguments);
}

fn date(unix_seconds: u64) -> String {
    let output = Command::new("date")
        .args(["-u", "-d", &format!("@{unix_seconds}"), "+%Y%m%d%H%M%SZ"])
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

impl Authority {
    pub fn new(kind: &str) -> Self {
        let folder = Folder::new();
        create_key(&folder, kind, "root.key");
        let days = "36500";
        openssl(
            &folder,
            &[
                "req",
                "-x509",
                "-new",
                "-key",
                "root.key",
                "-out",
                "root.pem",
                "-days",
                days,
                "-subj",
                "/CN=Test authority",
                "-addext",
                "keyUsage=critical,keyCertSign",
            ],
        );
        Self { folder }
    }

    pub fn identity(&self, kind: &str, host: &str, from: u64) -> Identity {
        let folder = Folder::new();
        create_key(&folder, kind, "server.key");
        openssl(
            &folder,
            &[
                "req",
                "-new",
                "-key",
                "server.key",
                "-out",
                "asked.pem",
                "-subj",
                "/CN=server",
            ],
        );
        let about = format!("subjectAltName=DNS:{host}\nextendedKeyUsage=serverAuth\n");
        fs::write(folder.0.join("about"), about).unwrap();
        fs::write(folder.0.join("index"), "").unwrap();
        fs::write(folder.0.join("serial"), "01").unwrap();
        fs::write(
            folder.0.join("config"),
            "[ca]\ndefault_ca=own\n[own]\ndatabase=index\nserial=serial\nnew_certs_dir=.\npolicy=any\n[any]\ncommonName=supplied\n",
        )
        .unwrap();
        let root = |file: &str| self.folder.0.join(file).to_str().unwrap().to_owned();
        openssl(
            &folder,
            &[
                "ca",
                "-batch",
                "-config",
                "config",
                "-in",
                "asked.pem",
                "-out",
                "server.pem",
                "-cert",
                &root("root.pem"),
                "-keyfile",
                &root("root.key"),
                "-md",
                "default",
                "-startdate",
                &date(from - 86_400),
                "-enddate",
                &date(from + 90 * 86_400),
                "-extfile",
                "about",
                "-notext",
            ],
        );
        Identity { folder }
    }
}

pub struct Signer {
    folder: Folder,
    pub name: &'static str,
    digest: &'static str,
    options: &'static [&'static str],
    length_of_prefix: usize,
}

const PSS: [&str; 4] = [
    "-pkeyopt",
    "rsa_padding_mode:pss",
    "-pkeyopt",
    "rsa_pss_saltlen:digest",
];

pub fn algorithms() -> &'static [&'static dyn SignatureVerificationAlgorithm] {
    provider(fill).signature_verification_algorithms.all
}

pub fn signers() -> Vec<Signer> {
    [
        ("P-256", "sha256", &[][..], 26),
        ("P-256", "sha384", &[], 26),
        ("P-384", "sha256", &[], 23),
        ("P-384", "sha384", &[], 23),
        ("ED25519", "", &[], 12),
        ("RSA", "sha256", &[], 24),
        ("RSA", "sha384", &[], 24),
        ("RSA", "sha512", &[], 24),
        ("RSA", "sha256", &PSS, 24),
        ("RSA", "sha384", &PSS, 24),
        ("RSA", "sha512", &PSS, 24),
    ]
    .map(|(name, digest, options, length_of_prefix)| {
        let folder = Folder::new();
        for file in ["right", "other"] {
            create_key(&folder, name, file);
            let public = format!("{file}.der");
            openssl(
                &folder,
                &[
                    "pkey", "-in", file, "-pubout", "-outform", "DER", "-out", &public,
                ],
            );
        }
        Signer {
            folder,
            name,
            digest,
            options,
            length_of_prefix,
        }
    })
    .into()
}

impl Signer {
    pub fn public_key(&self) -> Vec<u8> {
        self.key_in("right.der")
    }

    pub fn other_public_key(&self) -> Vec<u8> {
        self.key_in("other.der")
    }

    fn key_in(&self, file: &str) -> Vec<u8> {
        fs::read(self.folder.0.join(file)).unwrap()[self.length_of_prefix..].to_vec()
    }

    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        fs::write(self.folder.0.join("message"), message).unwrap();
        let mut arguments = vec![
            "pkeyutl",
            "-sign",
            "-rawin",
            "-inkey",
            "right",
            "-in",
            "message",
            "-out",
            "signature",
        ];
        if !self.digest.is_empty() {
            arguments.extend(["-digest", self.digest]);
        }
        arguments.extend(self.options);
        openssl(&self.folder, &arguments);
        fs::read(self.folder.0.join("signature")).unwrap()
    }
}

impl Identity {
    pub fn signed_by_itself(host: &str) -> Self {
        let folder = Folder::new();
        create_key(&folder, "P-256", "server.key");
        openssl(
            &folder,
            &[
                "req",
                "-x509",
                "-new",
                "-key",
                "server.key",
                "-out",
                "server.pem",
                "-days",
                "36500",
                "-subj",
                "/CN=server",
                "-addext",
                &format!("subjectAltName=DNS:{host}"),
            ],
        );
        Self { folder }
    }
}

fn fill(bytes: &mut [u8]) -> bool {
    fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(bytes))
        .is_ok()
}

pub fn trust_at(authority: &Authority, now: u64) -> Trust {
    let root = CertificateDer::from_pem_file(authority.folder.0.join("root.pem")).unwrap();
    let root: TrustAnchor<'static> = webpki::anchor_from_trusted_cert(&root).unwrap().to_owned();
    Trust::in_authorities(vec![root], fill, clock(now)).unwrap()
}

pub fn known_authorities(now: u64) -> Trust {
    Trust::in_known_authorities(fill, clock(now)).unwrap()
}

fn clock(now: u64) -> fn() -> u64 {
    match now {
        NOW => || NOW,
        LATER => || LATER,
        _ => || NOW - 400 * 86_400,
    }
}

fn reached_itself(stream: &TcpStream) -> bool {
    stream.local_addr().unwrap() == stream.peer_addr().unwrap()
}

fn port_of_its_own() -> u16 {
    static GIVEN_OUT: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());
    let free = || {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut given_out = GIVEN_OUT.lock().unwrap();
    iter::repeat_with(free)
        .find(|port| given_out.insert(*port))
        .unwrap()
}

impl Server {
    pub fn echoing(identity: &Identity, options: &[&str]) -> Self {
        Self::start(identity, None, &[&["-rev"], options].concat())
    }

    pub fn with_file(identity: &Identity, contents: &[u8]) -> Self {
        let folder = Folder::new();
        fs::write(folder.0.join("file"), contents).unwrap();
        Self::start(identity, Some(folder), &["-HTTP"])
    }

    fn start(identity: &Identity, folder: Option<Folder>, options: &[&str]) -> Self {
        let port = port_of_its_own();
        let file = |name: &str| identity.folder.0.join(name);
        let process = Command::new("openssl")
            .current_dir(
                folder
                    .as_ref()
                    .map_or(&identity.folder.0, |folder| &folder.0),
            )
            .args([
                "s_server",
                "-quiet",
                "-accept",
                &format!("127.0.0.1:{port}"),
            ])
            .arg("-cert")
            .arg(file("server.pem"))
            .arg("-key")
            .arg(file("server.key"))
            .args(options)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        Self {
            process,
            port,
            _folder: folder,
        }
    }

    pub const fn port(&self) -> u16 {
        self.port
    }

    pub fn wait_until_it_listens(&self) {
        drop(self.reach());
    }

    fn reach(&self) -> TcpStream {
        let give_up = Instant::now() + MOST_WAITING;
        loop {
            match TcpStream::connect(("127.0.0.1", self.port)) {
                Ok(stream) if !reached_itself(&stream) => return stream,
                Ok(_) => {}
                Err(error) => assert!(Instant::now() < give_up, "{error}"),
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn connect(&self, trust: &Trust, host: &str) -> Line {
        let stream = self.reach();
        stream.set_read_timeout(Some(MOST_WAITING)).unwrap();
        Line {
            stream,
            channel: Channel::open(trust, host).unwrap(),
            sent: Vec::new(),
            received: Vec::new(),
            change_at: None,
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.process.kill());
        drop(self.process.wait());
    }
}

impl Line {
    pub fn change(&mut self, place: usize) {
        self.change_at = Some(place);
        self.stream
            .set_read_timeout(Some(WAIT_FOR_CHANGED_LENGTH))
            .unwrap();
    }

    pub fn is_kind_or_version_of_a_record(&self, place: usize) -> bool {
        let mut start = 0;
        while let Some([_, _, _, high, low]) = self.received.get(start..start + 5) {
            if (start..start + 3).contains(&place) {
                return true;
            }
            start += 5 + usize::from(u16::from_be_bytes([*high, *low]));
        }
        false
    }

    fn send(&mut self) {
        let sent = self.channel.to_send().to_vec();
        drop(self.stream.write_all(&sent));
        self.channel.sent(sent.len());
        self.sent.extend(sent);
    }

    pub fn exchange(&mut self) {
        self.send();
        let mut room = vec![0; 1_400.min(self.channel.room_to_receive())];
        let count = match self.stream.read(&mut room) {
            Ok(count) => count,
            Err(error) if error.kind() == ErrorKind::ConnectionReset => 0,
            Err(error) if error.kind() == ErrorKind::WouldBlock && self.change_at.is_some() => 0,
            Err(error) => panic!("{error}"),
        };
        if count == 0 {
            self.channel.network_ended();
        }
        let before = self.received.len();
        self.received.extend(&room[..count]);
        if let Some(place) = self.change_at
            && (before..before + count).contains(&place)
        {
            room[place - before] ^= 1;
        }
        assert_eq!(self.channel.receive(&room[..count]), count);
        self.send();
    }

    pub fn open(&mut self) -> Result<(), Failure> {
        loop {
            if let Some(failure) = self.channel.failure() {
                return Err(failure);
            }
            if self.channel.is_open() {
                return Ok(());
            }
            self.exchange();
        }
    }

    pub fn write(&mut self, bytes: &[u8]) {
        assert_eq!(self.channel.write(bytes), bytes.len());
        self.send();
    }

    pub fn read(&mut self, count: usize) -> Vec<u8> {
        let (answer, _) = self.read_until(|answer| answer.len() >= count);
        answer
    }

    pub fn read_line(&mut self) -> (Vec<u8>, Read) {
        self.read_until(|answer| answer.ends_with(b"\n"))
    }

    pub fn read_all(&mut self) -> (Vec<u8>, Read) {
        self.read_until(|_| false)
    }

    fn read_until(&mut self, is_enough: impl Fn(&[u8]) -> bool) -> (Vec<u8>, Read) {
        let mut answer = Vec::new();
        let mut room = [0; 5_000];
        loop {
            match self.channel.read(&mut room) {
                Read::Bytes(count) => answer.extend(&room[..count]),
                Read::NothingYet if !is_enough(&answer) => self.exchange(),
                end => return (answer, end),
            }
        }
    }
}

#[test]
fn the_clock_of_the_tests_is_not_the_clock_of_this_computer() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    assert!(now.as_secs().abs_diff(NOW) > 90 * 86_400);
}
