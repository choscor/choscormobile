use crate::server::NOW;
use choscormobile_tls::channel::{Channel, Failure, Read, Trust};
use rustls::pki_types::CertificateDer;
use std::cell::Cell;

const AUTHORITY: &str = "3082014f3081f5a003020102020101300a06082a8648ce3d040302300f310d300b0603550403130454657374\
     301e170d3330303331373136343634305a170d3330303331383137343634305a300f310d300b060355040313\
     04546573743059301306072a8648ce3d020106082a8648ce3d03010703420004d8b1f474312855ca85d56443\
     f087df54ffff3e43ab1cc6dc5d54a11ebba85dcb5e4fe5ea0d597aa38d565a588a68b3daef56dde6a1e0a88b\
     398d513110f16240a3423040300e0603551d0f0101ff040403020204300f0603551d130101ff040530030101\
     ff301d0603551d0e041604142ca470f8b232b1070178eb73982922b58023c79a300a06082a8648ce3d040302\
     0349003046022100b8ceadf929d894e2c6ac7081006c8fc16465add8abcf7a330d6e1f46e45e71d602210095\
     0b98801d115dd7652cd4b56f8a4f3c9de2d92dce2a8c7223537ec848837f62";
const SENT_BY_GO_WITH_X25519_MLKEM768: &str = "16030304ba020004b603030f01bb0f4b95ffdfe7be1e69856b52af644a10497ae4cc2cddcdcd7bb85a62b320\
     00c78ed2fb60a9f96bc1b1e4603f325f32d92cbcb3384278aa113a2e45db6e94130300046e002b0002030400\
     33046411ec0460fbe58918634dd5fb0f83ed9c7139084ddba13288b60ce4b3b465155c9430553a7a4d326c0c\
     89ac3384fe9d048e8b01f91b2bf907eaaa980b3ce8ee2f049d624669696dbf2419c86c052f24a02f3f69d3a1\
     6f5a9220f1cd2939a34559313e670bc6220e7fd0ca29a7178495481bae1700eea16217fa30603d0d8e4491c9\
     5c31c864f154ceabf54eddd038f11e52ca21a26cfb4e15961a9ba6a5908a32d7b97a0cc19f9879ddebbd7d2d\
     1e17acf67ef5b6358a6e105115631580ba863be4cb66701f0f0a915d5c590d3cb415d728ee466477eef5d939\
     1e586767daf349602267d7a6eba3b73eb9473159e74e97d1aa85d9871ec9e0df660ca1c2b6a03c63720542bf\
     f93491ef6ead52bde1a2ae897f6da8abfacacd9d938da304bf2a420b13dcd3c04f501480bfd399f4c7ce9f98\
     278f08f8784a1d8fb3a1e60de4b0f702d6d3f33ecc4d61051778373f8066ce6297df49fef757d2de0da0268d\
     c7f59531209368159858d182a84c34bb680fb08a223c01f445753a633f13e015a3f6d811c7cae06081015fec\
     e35d180c22bf334c383f6e9bab88ceea8984e15be44f81223227789e32ea677bc8f03b99bdf32540d334ac12\
     3cfbefef63cfcc580c44d92d269a59f2b71797e2428718b2a36b1493107b748a2936afdab4e0f543fe91653f\
     1a5a9679ba672558ea3e8c4565df209484649c56afb12dbb2ae182c81c9849c8a42c9bde8bff5c4d170d7f3c\
     dc7a9c2f4d48ee1d5276efa16fd9a25bf9284d9d05b36abab3da848aac6a163a6153e965bc0149596fe1da6a\
     eb03a0d185c6b322850f9a63a8a533e5161ffeb2b36205b85b8a1e55c596d2d7e59fcffa1efc267c419029c8\
     183be7b49720c97c7f813d218c21758a350a133834362fce811ee504d2b9ab9b0753af7f9a702a6cf528f167\
     47b1fceec3f7668d8b326b4afe6d9cbcad73a603ba1b898670c654774b1d902a139bceee16aee7c0f22c3e48\
     25935b81de4b32c730e5a3bbfcceba469f8872194fb74fd24b989ed4d7d997db8f7d6db448b9667e91f5161b\
     b3e635ae790535185426c1fa97bba161691d6d4bf1b2312bf279375d24859ed7c6821c0128e4859e7dbfa8b8\
     b0b8813b06c78c629dd363c3bb81d6ce4ed7a4ebaed4eae3bdf74bb28465f3c81be4b040aa0a0ecd62ec65f9\
     e4d0393366f2cb84387b3449493eddb2fbe6a6694d028f3bca9ef17e6db32d9c696b83ea2d58a84cae8ce258\
     426aaeed5f743ffddc0b96a7887f257729383daeb620bc2e21f6cc5916314463a9d0309728399b2ee19513f5\
     02026b963316a16676409c8fc7a580cf6ab3ec362212a67e90b8a84b659d284a57a04db7c47b893031ae3c31\
     3b59a05b392137f689b8f96899da4b718335d897c8d59608a4f115452f112287777efd73d554406564950b06\
     4b9026a05877a37a7034815659428be0561e7a431dc8a0eadce08d238264783c7792a8f46f661bda744b5e51\
     c7d35accdcbd64bb6ed4af9b4075ab2af05957fccd2eda48f974c8e886ed455535a459f8a2cb5782618c5d79\
     40c410dafd9530a078b53d5e086cc814f6bf8b88265d04d2252d72140303000101170303001b9f973ecd76b1\
     29af8aa96ecab016cbb12427854ec41dbdf8e02f5a17030301534c29ee6869b8f91996f8e691ffa83bf9a336\
     6d59d8396a80016456a0e3754de2c280bbf84c54dfa26bd8f9e8d10d1838a69f4ac28f3a1a56a68f64e665f6\
     f24eb3bf69063a35a9cddcddcbed56e6a78c8f5d20fabeefe6ee6c15fa061420154ecc633f7101ea1465022f\
     fa99a573a6df6803dd8cdf7ec2b47cd646866228a2d1dc392bee48941b5ea5f5fd5df89311bb0386a9e9baa7\
     9fbcf708c5e9356507dec9efbb3c6dd53bd63f352e7bc1420b11ad591745cadf814b906670cfe38c8fffec97\
     f9f51f11b8513351225767d1de6a958dd418827d51afffea3539be2f81a5e815573b6a904a998f6bc7e5e365\
     38f2d75033619def82bbbea304cad8a0fe55928c56149639ac415dfea9baaaec118068ce96d89215408f46aa\
     bbebcea6a201fd1ba2e61aceb20e87e141ced49291224ca05bfb859211559549df21de05b93a1bdf95de0440\
     60f33abb672174d071fb6c313617030300604f525a82069e820165b53786dcda366121a22b4cf12b391c35ce\
     faf9ad41a9c39dc0e7b419060f06b89e62dcbc713cbdc371f16607536f18865ca685f898ca0909cc268f9868\
     88b68432d9655a0bbc8a1246a6ec5800f06639fad50589b4add01703030035cad22278cb7ef625c1b835afc7\
     f9cda908890346546a4214600268a806b98d3c9d0d68c99a14e38e3bb73c583bdd2d78db84bbc70017030300\
     1df941ea4f25a85f05c244b0f330761fbccc0c98b4c81f7552229f2772491703030013a4312f2cc0bbd4071e\
     c22d12f108e1a828c380";
pub const SEED: u64 = 0x5EED;
const FIRST_BYTE_OF_LATTICE_PART: usize = 95;

thread_local!(static DICE: Cell<u64> = const { Cell::new(0) });

fn fixed(bytes: &mut [u8]) -> bool {
    for byte in bytes {
        let mut state = DICE.get();
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        DICE.set(state);
        *byte = state.to_be_bytes()[0];
    }
    true
}

fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<_> = hex.chars().map(|digit| digit.to_digit(16)).collect();
    digits
        .chunks(2)
        .map(|pair| u8::try_from(pair[0].unwrap() * 16 + pair[1].unwrap()).unwrap())
        .collect()
}

pub fn sent_by_go() -> Vec<u8> {
    bytes(SENT_BY_GO_WITH_X25519_MLKEM768)
}

pub fn replay(seed: u64, sent: &[u8]) -> Channel {
    DICE.set(seed);
    let root = CertificateDer::from(bytes(AUTHORITY));
    let root = webpki::anchor_from_trusted_cert(&root).unwrap().to_owned();
    let trust = Trust::in_authorities(vec![root], fixed, || NOW).unwrap();
    let mut channel = Channel::open(&trust, "www.example.vn").unwrap();
    channel.receive(sent);
    channel
}

#[test]
fn the_exchange_that_resists_quantum_computers_agrees_with_another_program() {
    let sent = sent_by_go();
    let mut room = [0; 64];
    let mut channel = replay(SEED, &sent);
    assert_eq!(channel.read(&mut room), Read::Bytes(12));
    assert!(room.starts_with(b"heard hello\n"));
    assert_eq!(channel.read(&mut room), Read::Finished);

    let mut other_secret = replay(0x5EEE, &sent);
    assert_eq!(other_secret.read(&mut room), Read::Failed(Failure::Broken));
    let mut changed = sent;
    changed[FIRST_BYTE_OF_LATTICE_PART] ^= 1;
    let mut changed = replay(SEED, &changed);
    assert_eq!(changed.read(&mut room), Read::Failed(Failure::Broken));
}
