mod lines;
mod recorded;
mod server;
mod wire;

use choscormobile_tls::channel::{
    Channel, Failure, MOST_INCOMING, MOST_TO_READ, MOST_TO_SEND, Read, Trust,
};
use server::{Authority, Identity, LATER, NOW, Server, trust_at};

const HOST: &str = "www.example.vn";
const LARGE: usize = 300_000;

fn large() -> Vec<u8> {
    (0..250)
        .flat_map(|byte| [byte; 7])
        .cycle()
        .take(LARGE)
        .collect()
}

#[test]
fn every_kind_of_certificate_cipher_and_group_works_with_another_program() {
    let keys = ["P-256", "P-384", "ED25519", "RSA"];
    let ciphers = [
        "TLS_CHACHA20_POLY1305_SHA256",
        "TLS_AES_128_GCM_SHA256",
        "TLS_AES_256_GCM_SHA384",
    ];
    for (place, authority) in keys.iter().enumerate() {
        let authority = Authority::new(authority);
        for (number, key) in keys.iter().enumerate() {
            let identity = authority.identity(key, HOST, NOW);
            let cipher = ciphers[(place + number) % ciphers.len()];
            let group = ["X25519", "P-256"][number % 2];
            let server = Server::echoing(&identity, &["-ciphersuites", cipher, "-groups", group]);
            let mut line = server.connect(&trust_at(&authority, NOW), HOST);
            let case = format!("{key} {cipher} {group}");
            assert_eq!(line.open(), Ok(()), "{case}");
            line.write(b"hello\n");
            assert_eq!(line.read(6), b"olleh\n", "{case}");
        }
    }
}

#[test]
fn long_answers_arrive_whole_and_then_end() {
    let authority = Authority::new("P-256");
    let identity = authority.identity("P-256", HOST, NOW);
    let server = Server::with_file(&identity, &large());
    let mut line = server.connect(&trust_at(&authority, NOW), HOST);
    assert_eq!(line.open(), Ok(()));
    line.write(b"GET /file HTTP/1.0\r\n\r\n");
    let (answer, end) = line.read_all();
    assert_eq!(end, Read::Finished);
    assert!(answer.ends_with(&large()));
}

#[test]
fn a_server_that_is_not_the_right_one_is_refused() {
    let authority = Authority::new("P-256");
    let other = Authority::new("P-256");
    let trust = trust_at(&authority, NOW);
    let refusal = |identity: &Identity, trust: &Trust, host: &str| {
        Server::echoing(identity, &[]).connect(trust, host).open()
    };
    let right = authority.identity("P-256", HOST, NOW);
    assert_eq!(refusal(&right, &trust, HOST), Ok(()));
    assert_eq!(
        refusal(&right, &trust, "www.example.com"),
        Err(Failure::WrongName)
    );
    assert_eq!(
        refusal(&other.identity("P-256", HOST, NOW), &trust, HOST),
        Err(Failure::NotTrusted)
    );
    assert_eq!(
        refusal(&right, &trust_at(&authority, LATER), HOST),
        Err(Failure::OutOfDate)
    );
    assert_eq!(
        refusal(&right, &trust_at(&authority, NOW - 400 * 86_400), HOST),
        Err(Failure::OutOfDate)
    );
    let own = Identity::signed_by_itself(HOST);
    assert_eq!(refusal(&own, &trust, HOST), Err(Failure::NotTrusted));
    let known = server::known_authorities(NOW);
    assert_eq!(refusal(&right, &known, HOST), Err(Failure::NotTrusted));
}

#[test]
fn a_server_without_the_newest_version_is_refused() {
    let authority = Authority::new("P-256");
    let identity = authority.identity("P-256", HOST, NOW);
    let server = Server::echoing(&identity, &["-tls1_2"]);
    let mut line = server.connect(&trust_at(&authority, NOW), HOST);
    assert_eq!(line.open(), Err(Failure::TooOld));
}

#[test]
fn a_change_on_the_way_never_changes_what_arrives() {
    let authority = Authority::new("P-256");
    let identity = authority.identity("P-256", HOST, NOW);
    let server = Server::echoing(&identity, &[]);
    let trust = trust_at(&authority, NOW);
    for place in (0..).step_by(7) {
        let mut line = server.connect(&trust, HOST);
        line.change(place);
        let mut answer = Vec::new();
        if line.open() == Ok(()) {
            line.write(b"hello\n");
            (answer, _) = line.read_line();
            if line.received.len() <= place {
                assert!(place > 600);
                break;
            }
        }
        let is_unread = line.is_kind_or_version_of_a_record(place);
        assert!(
            answer.is_empty() || is_unread && answer == b"olleh\n",
            "{place}"
        );
    }
}

#[test]
fn a_line_that_is_cut_off_does_not_look_finished() {
    let authority = Authority::new("P-256");
    let identity = authority.identity("P-256", HOST, NOW);
    let server = Server::echoing(&identity, &[]);
    let mut line = server.connect(&trust_at(&authority, NOW), HOST);
    assert_eq!(line.open(), Ok(()));
    line.channel.network_ended();
    assert_eq!(
        line.channel.read(&mut [0; 8]),
        Read::Failed(Failure::CutOff)
    );
    assert_eq!(line.channel.write(b"more"), 0);
}

#[test]
fn nothing_is_sent_in_the_open() {
    let authority = Authority::new("P-256");
    let identity = authority.identity("P-256", HOST, NOW);
    let server = Server::echoing(&identity, &[]);
    let mut line = server.connect(&trust_at(&authority, NOW), HOST);
    assert_eq!(line.channel.write(b"too early"), 0);
    assert_eq!(line.open(), Ok(()));
    line.write(b"my secret\n");
    assert_eq!(line.read(10), b"terces ym\n");
    assert!(!line.sent.windows(9).any(|part| part == b"my secret"));
}

#[test]
fn a_damaged_answer_is_never_taken_for_an_answer() {
    let sent = recorded::sent_by_go();
    let start_of_answer = sent.len() - 24 - 12 - 17 - 5;
    for bit in 0..8 * (12 + 17) {
        let mut damaged = sent.clone();
        damaged[start_of_answer + 5 + bit / 8] ^= 1 << (bit % 8);
        let mut channel = recorded::replay(recorded::SEED, &damaged);
        assert!(channel.is_open() || channel.failure().is_some());
        let end = channel.read(&mut [0; 64]);
        assert_eq!(end, Read::Failed(Failure::Broken), "{bit}");
    }
}

#[test]
fn noise_from_a_server_never_stops_the_phone() {
    let authority = Authority::new("P-256");
    let trust = trust_at(&authority, NOW);
    let mut state = 0x5EED_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state.to_le_bytes()
    };
    for round in 0..3_000_u16 {
        let mut channel = Channel::open(&trust, HOST).unwrap();
        let mut noise: Vec<u8> = (0..40).flat_map(|_| next()).collect();
        if round % 4 > 0 {
            noise[..5].copy_from_slice(&[22, 3, 3, 0, 200]);
            noise[5..9].copy_from_slice(&[2, 0, 0, 196]);
        }
        channel.receive(&noise);
        assert!(!channel.is_open());
    }
}

#[test]
fn a_false_signature_is_refused_by_every_algorithm() {
    let signers = server::signers();
    let algorithms = server::algorithms();
    assert_eq!(signers.len(), algorithms.len());
    for (signer, algorithm) in signers.iter().zip(algorithms) {
        let message = b"the certificate of a server";
        let signature = signer.sign(message);
        let key = signer.public_key();
        let is_right = |key: &[u8], message: &[u8], signature: &[u8]| {
            algorithm.verify_signature(key, message, signature).is_ok()
        };
        let name = signer.name;
        assert!(is_right(&key, message, &signature), "{name}");
        assert!(
            !is_right(&key, b"the certificate of a thief", &signature),
            "{name}"
        );
        assert!(
            !is_right(&signer.other_public_key(), message, &signature),
            "{name}"
        );
        assert!(!is_right(&key, message, &[]), "{name}");
        for place in (0..signature.len()).step_by(5) {
            let mut changed = signature.clone();
            changed[place] ^= 1;
            assert!(!is_right(&key, message, &changed), "{name} {place}");
        }
    }
}

#[test]
fn a_flood_waits_until_someone_reads() {
    let authority = Authority::new("P-256");
    let identity = authority.identity("P-256", HOST, NOW);
    let server = Server::with_file(&identity, &large());
    let mut line = server.connect(&trust_at(&authority, NOW), HOST);
    assert_eq!(line.open(), Ok(()));
    line.write(b"GET /file HTTP/1.0\r\n\r\n");
    while line.channel.room_to_receive() > 0 {
        line.exchange();
    }
    assert!(line.received.len() < MOST_INCOMING + MOST_TO_READ + 20_000);
    assert_eq!(line.channel.receive(b"more"), 0);
    let (answer, end) = line.read_all();
    assert_eq!(end, Read::Finished);
    assert!(answer.ends_with(&large()));
}

#[test]
fn what_waits_to_be_sent_has_a_limit() {
    let authority = Authority::new("P-256");
    let identity = authority.identity("P-256", HOST, NOW);
    let server = Server::echoing(&identity, &[]);
    let mut line = server.connect(&trust_at(&authority, NOW), HOST);
    assert_eq!(line.open(), Ok(()));
    let taken: usize = (0..100).map(|_| line.channel.write(&[7; 1_000])).sum();
    assert!((16_000..20_000).contains(&taken), "{taken}");
    assert!(line.channel.to_send().len() <= MOST_TO_SEND);
}
