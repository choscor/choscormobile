use choscormobile_unpack::{brotli, gzip};
use std::fmt::Write as _;

const WORDS: &str = "\
    1b8d00e8c5cfdd933ea08c02a9ad75c98376ab852d4ce40b7c3b8ce818030edc57fa8468d880630c24599e7f8a3d\
    b162960cbe6f419adb2154dc2e54decf0a6dc470db9fe0b672960980ba36742a2400";
const PAGE: &str = "\
    1b229d009c05768c1e668c251a1e90bcf679a303e58633f58704884c5a7e63a1a5b949909761faffb807750d2d3e\
    3c78f10b646255693b9dc4229d09160b58e782db1082e17186f957df77bce6fb61d86f1d1ffc7ff8a0fdbe177f3f\
    cff466f07bf0f8050b4c456c255c355fcca07cac557b3c513976d53b8ed51d1f55ff3001be8ce05a64bcb699ae53\
    36d78d722d2ddbeb0dcbf555bd7a6476d7a16a6ce04cb83619afcf4af5aa6cae5f94eb68d95ebfa8d44f65effaac\
    ae3e53352e7036b80e15ff3621e3747d655373c35c4bebf6ba61a92765afb6cdae5e91350e70675c1f19eb1733d5\
    e7b2a93b515e0b5ab63519965a287bf5c0ec6a83acf102678b3a2063fd60a6fa50367519e5f540cbb6e684a596cb\
    5e3d31bbda47d638c059503f91b13e9ba96eaa666d34ccb5b46cebd9b0d4beb257476657bf90352e70f5b05e988c\
    35cf4cf5a86c6abf30d7d1b2addf0b4b5d55bd75706657cb648d0d9c1dea0d19eb2733d57755b37ed830d7d2b2ad\
    a761a93765af7e36bbbaa2eaf8089c15b58e8cb563a63a2e9bfa26caeb42cbb616c3521b65af0eccae3ef03d7757\
    3e409f07a35ca0636ed8290fea263f86794e68dde69ab8e476ddcb13bbcbefc8ba16813b221fd1315fdb297fa99b\
    bc0df37ca4759b7be392e7ea5e5e99dddc0c5d6b0377421ed331bf33d37ca9bac9e7c5398fd66d7e2f2cf350752f\
    9fb3bb3ca66b5de06c307f0c1d73cb4e79ae6ef26e98e727addbdc8d4bfe52f6e685ed2e1fd1b50e7067e477547c\
    5c60ec94db7593bf09f39cd0bacd8771c983ba971766379740d77a81bb457e20e37c083be546dde48f619e1b5ab7\
    f94c5cf2b8eee58dd9cd5747d73ac05d9057649c47b653bea99bfc1ae6f993d66dbe1b97fcaeeccd4fb2bb7c43d7\
    bac0d9c3bc321df33d3be555d53c3ed08b731eaddbbc2f2c738eea5e9e33bbb960bad606ee0ef90b19e743d929f7\
    d54d7e1be6b9a5759b6fe39237656fbe63bbcb9fc8ba0e81bb22f7d131bf9869fee4bac933619e1fb46e73332ef9\
    a1eccd2bd85d1ef03d7fcb7c803e0f951b74cc0f669a53a89b3c0cf35cd0bacd3d71c9cf656f3e8adde539b2ae4d\
    e08ec85774cc6b33cd775237f96b98e791d66d9e0dcbfce1ea5ebeb2bbbc21ebfa0cdc09f9998cf3eaec943f55cd\
    e30bbe38e7d1b29d132f2ef9aaeee53db39bcba66b5de06c309f091df39399e6d6d54dfe36ccf395d66d9e86651e\
    a6eee5b1d9cd1f45d73ac099313f1c1df38d99e685eb26df89f2e301b46ef36558e604ea5ebe30bbb900bad60b9c\
    2de603d0315f98696ea06ef26598e70baddb7c272cf3c0752fdf98ddfce1e85a07380be647d1318fcd342f533779\
    1ae5c71fa4759bbf0dcb9cbaba979fcc6eae095deb02670ff3b1e998f7cc34f7aa6ce68b17e73c5ab6f3f0c5257f\
    2a7bf3a7b3bbfc4cd6f519b83be40d19e75d59e9f103ae6ef26c98e794d66dfe1a96b926752fafcd6e3e2bb2ae4d\
    e0aec873649caf62a7fc5c36f378c23c7fd0bacdc3b0cc4fa87bf9c1ece635a8fa7001a01b200fc838a760a7fc50\
    367399619e0fb46ef34c58e696eb5e7e31bbf9fac8ba0e813b227f22e3fc8ded94376533bf6d98e795d66d7e1b95\
    7f9c80afb837276578f90b5dd7327027cc0726649eb3d3dca3c2c9fbe23cdf68ddcea31798bcaa7bf3b76777f393\
    095b17b81bccbb21e3e38464a8fcae6ee6dc8df35cd2c2cdaf7199cfa6eecd2d1b5e5ed175bd01ee8c797484cc1b\
    3bcd5f5c37f39b89f3bcd0c2cd1fc3f2b860d4bd3909c3cb0f745d6b81bbc57c0442e6859de60eea66bec338cf03\
    2ddcfc4d5ce6cfae7bf3630c2fbfa3ebba01ce82c707233ace091b2a7fa99bb9dc38cf475ab879372e73e7eade7c\
    2dbb9b87216c5de0ee61fe623ace6fce4ef3528593df0bf3e346b46ee79c1797b9a8c297dfd9dd7c62baae6de0ee\
    305f86907965a7797275337fde38cf4f5ab8791b97795fcadee38bb5ddcd39a2eb5a040e8bfc8e8ef349ec34b75d\
    37f3d5c4791e68e1e6c7b8cc5f50f7e667d8ddbc025f14";
const ZIPPED: &str = "\
    1f8b08000000000002039d9d4b8e5db91105e75ec583c606c4cc64f203546b1d9e5637d45601fa0052f57e7a2fde\
    98f1669e19111bb8af6e91e7323fc1932f5fdf1e7f7c7dfdf5ebb70f6fef9fbf7df8f4f2faf8f2f3f39fbf7df8f8\
    fef3f5fbbf3f8e0f9ffef5f6fdf1c797fffcfde39f8ff72f6fbf1e6fbf1eef5f3e3fdebefff9e3e7b7d7f7b71fdf\
    1fafbffff8ebfdf1fdaf6fbf7ffef9182f1f5f3fbd7cfcfaf6e91f2fffeff1c11f1fe0f1933f3ec1e32f7f7c917f\
    cee2cf9fe0f9d9fcf90d9e5fe2ef5f6475c5ff7f83e72fb17d0e78fe11bbff92fd33847a03c9378d808982638a45\
    88442a13db28908eaf104220251b2947a36f857907a2e63c661d889e2bcd5e3ae88b67f440343d8da693687a4ef1\
    0e894ee563ce65a2e94eb1979268bab7d043124d2fa3e9249a5eea1d88a6b75a07a2e9adf6123aa5951e88a6afd1\
    74114d5ff35d2a744e0ff3712d74500f7342143aa9c31c733551c864745d8d7ec2041c45841d65a2a6da2cf2333b\
    8a483bdac4af8562f065c43d5110be4c223191bab7c9852652f731e9dc6471b8c948270ac48751f7449178a8ba00\
    0ac57398b520eace1a66471175e71c461717654546dd4dd49dcbbc451375e7366bd189923bb3a39aa83bafd14513\
    75975277a39a59986f542f96069bb540997699f3a251aa3dcda9d71765f346dd8ba8bbb689401651771d13472da2\
    eeba261a5c85ea1e26a65d44dd5345e68ba87b96c92f162a8a4f93252da2eeb94caeb788bae73619eb4295349576\
    6fa2ee1ea676b089ba3b4c0164a3625a992ace46d5b4694a519ba8bb553d6d37aa09aab720eaeeabd60275bd86da\
    51079536952e2eeadd19751fa2eed5e61b75025568cd97f61075af63ce8b43d4bd8739f5ce448566a3ee43d4bdcb\
    44200795cbdbc45107d5cbb789060f51f7be26a63d1775ce8dba2f51f749d59e0fd4593059d225ea3ecbe47a97a8\
    fb1c93b1de891a2446dd97a8fba6a91e5ca2ee3b4d0de46ed4e731959c4bd47d8fa9475dc8ad387265b086957991\
    18ac2b36cd82c4607db16536568c62cd37239018a837164ae83150772cb2d49ba0fe58cca9d60475c8622db5bb50\
    8f2cce513ab98c23538a87b05a395c0d293e5b116b0c59cbada03546ade555dc1a02d7a21cba86d8b5a8a9e8b580\
    1d7105b021822dea2a860d416c3143616c88638ba912f440285bcc650a0d918c503d4731aa48f11da6f01388698b\
    2e53c00a84b5852bc40522dba28f7b13a4f825d704297e95db5d48f14bea849130aae01e08748bedbe5d8c75db53\
    7d8519edb6dd79c278b77dd5c9c888b7e3ce78c6bc9da9a21546bd1d177731eeed0e154132f2edba5898b16f5735\
    d083d16fd7e527887fcb112ad342045c0e973322062ec756d92fa3e0641e0f39b852150946c285abad3016ee2979\
    f32388864b57ef623c9c03e2821171a94a90c198b80ab5268c8a2b55120ec6c5d5563a41645c4ea778c4c6e52cf5\
    ed42745c4ed53209c4c7e5bcea3c41845cb66a61453302d69df18892cb562dc5409c5cae54711722e572a9166f20\
    562ed751b130a2e5d2b5dc03f172b9dbdd3b458adf0a8108c4cce5499533226a2e8f4252027173795c1e8fc8b9bc\
    0a110ac4cee56d555b41f45c5e856c05e2e76aa4aa776d46bfbbca1d62e86a5cf7268b41f66e4d10031fcbed2e44\
    c1e7703ab9ecc280523ca2e92a15f21b88a7ab0ae7018068f852087620a6aeeaa893115175e590f8405c5dcd56d1\
    0a22eb6aaa2b0a81d8baea521124a2ebaad5959138ece68bebc723c2ae96bac21388b1ab7554a68528bbdaea4a55\
    20ceaef652d92f22edeab83c1eb17675a6aa4820daae8eba721888b7ab9baa4a8488bbbaea0a685ce82be39c6590\
    b5cc505772133177731cb3268998bb19ea8a7422e6eec961188796c16ebd29c52762ee66ce526f826ebea5b21048\
    c4dccdcaa57617bafd56cad221117337a73ae333989994b2d848c4dccd794ddc9588b99bad2c4f123177b3b78985\
    13317773a9a83e117337d76af52648f15b59022562eee6ee54bb8bdd7755164dc9bce38e738f63f671c719663107\
    b99bce430e29fe3afb32e6233742b9b021e6ae5de52e1173d731dc9ba0fbafe1acfd1073d771ddee3ac8a2d0192d\
    22e6ae53d5ea1331775dcaf6321173d775d4571831773d95096916bcebae4e46c4dc75bb331e3177dd4b452b88b9\
    eba50c7a133177bd968a201173d75bd9252762ee7aab7e7c22e6aecf50f90962eefab4cab41073d777a89c113177\
    7d5b65bf88b95bc3e5f188b95ba35545023177cfdab35a13e47211adaa4493f95c0c55ef42ccdd72cc5d22e66e95\
    7b13c4dcad726b8298bba73188d95d88b95bd3e9043177ab9de21173b7da7dbb1073b796fb0a23e6ee599050bb0b\
    297ebb931131774b9ef188b95bc7452b88b97b36e7cc9a20e66e5d174122e66e5d170b23e66e0f17d523e66e0f97\
    9f20e66e87cbb41073b7c3e58c88b9dbe9b25fc4dc6d99c723e66e97ab4820e66e97abad20e66e4f572542ccdd6e\
    57ef42ccdd76b7651331777bb91a2462eef692c32098bb95ab0b23e66e6f57e146ccdd96b57ac4dcede3ba0e88b9\
    dbd7f54f10737786eb0421e6ee0cd7d342ccdd710322123177275c9f113177275dc7143177275def173177a75c17\
    9b79dac97e3c73b59b8e2c60be76ed1809e66cd78ef660de76cb712b88b93bdbe5f188b93bdbb14488b93bc75151\
    88b93bc7f15d88b93bd7916a17ce7d72939fd0e8a7a1e8c142ccdd0dc5411662ee6e28a2b31073f7bc7764862721\
    e6eeba41128598bb5b8a17aec13c2d15f95c88b9bb5331dc8598bbdb8a462fc4dc5dc7d557b0616fea864021e6ee\
    6e75d7a1107377b7bab55188b9bb47dd3f29c4dcddebc6be21e6ee5e7527a898cfdd18ea7a5331a3bb11eaa65631\
    a7bb277ca5a472e16844a57ae675374a5d052c6676374add6a2ce67637a6baa059ccee6e4c75d7b498dfdd7025bc\
    62867763a57b17a6fd75ddba30edef767b8c69ffa4d3cb85334b95f699ebddb8eae27f31dbbb18cac3a098ef5d8c\
    e3e6bcb241afa19c258a39df45ba63bfa0a1b5f2fb28e67d17a5ac4b8a99dfc5542e2cc5dcef622a439962f677e1\
    bc718af9dfc552363fc506c0c6528e45c566c03ee7cc9a3dc6c6c0c6513e523599f6ddd48a9a4cfb57b97b1522f2\
    9ed51d557a41485e6428cfb5424c5e6428fbb89a174ef956da6fea68afdea599a57d297fc26ae6693f95d5623533\
    b56fe51a59cd66bc2fa7fd6663de97f2f2ac66dadfca96b49a69ff2887d56aa6fda3cc62ab99f69def6d213e2f6a\
    280bdf42805e3c6d30cdba20422f2a94b17221442f9e838f8d5e169b68e1465ad462232d4a3977d762332da63221\
    afc5865ab4f2532fc4e9452d650d5f08d48b722ef7b599f6b732ecafcdb47fd4ec81da4cfb578d51a8cdb47fd544\
    8842b45e4c77d1b610ae1733cabd0bd2fe4cb92e9bfdca717b8c4db429a91738d2c6d5f90f9b69d3ee3b76d8509b\
    5693860a517b31973b5f10b61773abf94f7598f6dd988b3a4cfb474de5aac3b47f5d3c86d0bde8a166a51562f7a2\
    c3c5c908de8b7613ec0ad17bd1e9f21784ef45979a2b58974db49a2eafbc6ca455ab698f75e14c2b97ef5f36d46a\
    a9199c8518be78de2057ebc2b47fd464d4ba4cfbd7d5c7fe17e3fb2f33b1604e239d0000";

const SENTENCE: &str = "Trang web này hiển thị thông tin về the government of the United States, \
    in the world of international development and the University.";

fn bytes(text: &str) -> Vec<u8> {
    let digit = |byte: u8| char::from(byte).to_digit(16).unwrap();
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::try_from(digit(pair[0]) * 16 + digit(pair[1])).unwrap())
        .collect()
}

fn page() -> Vec<u8> {
    let mut text = String::new();
    for number in 0..400 {
        writeln!(
            text,
            "<li class=\"item\"><a href=\"/trang/{}\">Xin chào, this is the information about \
            number {number}</a></li>",
            number * number
        )
        .unwrap();
    }
    text.into_bytes()
}

#[test]
fn a_page_packed_by_another_program_comes_back_whole() {
    let page = page();
    assert_eq!(brotli(&bytes(PAGE), page.len()).unwrap(), page);
    assert_eq!(gzip(&bytes(ZIPPED), page.len()).unwrap(), page);
}

#[test]
fn words_from_the_shared_list_are_found() {
    let found = brotli(&bytes(WORDS), 1000).unwrap();
    assert_eq!(String::from_utf8(found).unwrap(), SENTENCE);
}

#[test]
fn nothing_grows_past_its_limit() {
    let page = page();
    assert_eq!(brotli(&bytes(PAGE), page.len() - 1), None);
    assert_eq!(gzip(&bytes(ZIPPED), page.len() - 1), None);
}

type Unpack = fn(&[u8], usize) -> Option<Vec<u8>>;

#[test]
fn damaged_files_never_crash() {
    let files: [(Vec<u8>, Unpack); 3] = [
        (bytes(WORDS), brotli),
        (bytes(PAGE), brotli),
        (bytes(ZIPPED), gzip),
    ];
    for (whole, unpack) in files {
        for place in 0..whole.len() {
            let is_checksum = whole[0] == 0x1F && place + 8 >= whole.len();
            assert!(is_checksum || unpack(&whole[..place], 1 << 16).is_none());
            let mut damaged = whole.clone();
            damaged[place] ^= 1 << (place % 8);
            if let Some(found) = unpack(&damaged, 1 << 16) {
                assert!(found.len() <= 1 << 16);
            }
        }
    }
}
