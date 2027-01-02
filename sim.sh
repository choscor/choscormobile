#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

HOST_BUILD=target/inside-kernel/host
KERNEL_SOURCES='kernel/src kcore/src'
ONE_NS_PER_INSTRUCTION='shift=0,sleep=on'
TARGET=aarch64-unknown-none-softfloat
APP_TARGET=aarch64-unknown-none
IMAGE=target/$TARGET/release/choscormobile-kernel
LOADER=target/$TARGET/release/choscormobile-loader
SYSTEM=target/system
SYSTEM_AGE=1
SYSTEM_VERSION=1
AUTHORITY=target/test-authority
SERVER_PORT=24433
SYSTEM_KEY=target/system-secret-key
FLASH=target/flash
FLASH_MIB=64
COUNTER_BYTES=256
MIB_OF_SLOT=16
KIB_ERASED_TOGETHER=256
BYTES_BEFORE_LENGTH=7872
SYSTEM_MAKER=target/system-public-key
DIRTY_RAM=target/dirty-ram
DISK=target/disk
DISK_MIB=16
BLOCK_BYTES=4096
PREPARED_BLOCK=3
WRITTEN_BLOCK=9
TEST_DATE=2031-02-03T04:05:06
TEST_DATE_UNIX_SECONDS=1927857906
DIRTY_RAM_MIB=232
MILLISECONDS_OF_SILENCE=9000
SECONDS_TO_RELEASE_BUTTON=0.3
DELIVERY=target/delivery
MOST_DELIVERED_BYTES_IN_TEST=4096
RAM_MIB=512
INSTRUCTIONS_RUN=target/instructions-run.log
SCREENSHOT=target/screen.ppm
SOUND_HEARD=target/sound.wav
SOUND_TO_FILE="driver=wav,path=$SOUND_HEARD,out.frequency=48000,out.channels=1,out.format=s16"
APP_PICTURE=target/app.ppm
EXPECTED_APP_PICTURE=target/app-expected.ppm
NEW_APP_PICTURE=target/app-new.ppm
HOME_PICTURE=target/home.ppm
LOCKED_PICTURE=target/locked.ppm
WRONG_PICTURE=target/locked-wrong.ppm
WAITING_PICTURE=target/locked-waiting.ppm
GUESSES_PICTURE=target/app-guesses.ppm
GUESSES_PICTURE_AFTER_RESTART=target/app-guesses-after-restart.ppm
BYTES_ABOVE_APP=$((15 + 360 * 32 * 3))
BYTES_ABOVE_TYPING=$((360 * 200 * 3))
BYTES_ABOVE_KEYS=$((15 + 360 * 225 * 3))
BYTES_ABOVE_CARD=$((15 + 360 * 180 * 3))
BYTES_ABOVE_ICONS=$((15 + 360 * 300 * 3))
FIRST_APP=52,340
CLOCK_APP=138,340
SET_TIMER=("300,595" "67,339" "180,523")
STOP_ALARM=288,189
RINGING_PICTURE=target/alarm-rings.ppm
ALARM_SECONDS=60
SECONDS_BEFORE_ALARM=45
SECONDS_LOUD=4
SECONDS_MUTED=15
LONGEST_MESSAGE_SOUNDS=4
BYTES_ABOVE_RINGING=$((15 + 360 * 150 * 3))
BYTES_BELOW_CARD=$((15 + 360 * 240 * 3))
SECOND_APP=137,340
BUTTON=138,353
HOME_STRIP=180,630
LOCK_BUTTON=316,85
CALENDAR_APP=53,442
OTHER_PAGE=180,607
SETTINGS_APP=53,544
DARK_COLORS=180,312
VIETNAMESE=255,236
INTERNET_IN_SETTINGS=100,138
UPDATE_IN_SETTINGS=100,186
LOOK_FOR_UPDATE=100,200
UPDATE_ADDRESS=https://10.0.2.101
UPDATABLE_PICTURE=target/updatable.ppm
UPDATE_PICTURE=target/update.ppm
UPDATE_QUESTION_PICTURE=target/update-question.ppm
ADDRESS_PICTURE=target/address.ppm
CHANGED_SETTINGS_PICTURE=target/settings.ppm
CHANGED_HOME_PICTURE=target/settings-home.ppm
ADD_WIDGET=330,60
SMALL_WIDGET=110,168
FIRST_WIDGET=100,170
OFFERED_WIDGET_PICTURE=target/widget-offered.ppm
WIDGET_PICTURE=target/widget.ppm
PASSCODE=('97,346' '180,420' '263,494' '97,494' '180,346' '180,568' '263,568')
WRONG_PASSCODE=('97,346' '97,346' '97,346' '97,346' '97,346' '97,346' '263,568')
APP_PICTURE_AFTER_RESTART=target/app-after-restart.ppm
APP_TAPS=3
INTRUDERS=("$FIRST_APP" "$SECOND_APP" '222,340' '308,340' '52,442' '137,442')
INSTALLED_APP=222,544
BROWSER_APP=137,544
FIFTH_CARD=180,500
CONTACTS_APP=308,340
MESSAGES_APP=137,442
PLUS=325,70
NAME_FIELD=150,126
LETTER_KEY=180,488
NUMBER_FIELD=180,280
NUMBER_KEYS=('180,588' '298,538' '180,588' '62,438' '180,438' '298,438' '62,488' '180,488' '298,488' '62,538')
SAVE=322,58
ECHO_NUMBER=('180,588' '298,538' '180,588' '180,588' '180,588' '180,588' '180,588' '180,588' '180,588' '62,438')
CONTINUE=180,253
WORDS=150,584
WORD_KEYS=('218,488' '257,438')
TEXT_TAPS=("$MESSAGES_APP" "$PLUS" "$NAME_FIELD" "${ECHO_NUMBER[@]}" "$CONTINUE" "$WORDS" "${WORD_KEYS[@]}")
SEND=327,379
TEXT_PICTURE=target/text.ppm
TEXT_ON_HOME_PICTURE=target/text-on-home.ppm
TEXT_ON_LOCK_PICTURE=target/text-on-lock.ppm
NEW_TEXT=180,255
CHOOSE_CONTACT=150,179
FIRST_CONTACT=150,168
PICK_TAPS=("$CONTACTS_APP" "$PLUS" "$NAME_FIELD" "$LETTER_KEY" "$NUMBER_FIELD" "${NUMBER_KEYS[@]}" "$SAVE"
    "$HOME_STRIP" "$MESSAGES_APP" "$PLUS" "$CHOOSE_CONTACT")
NEW_LOCK_PICTURE=target/locked-new.ppm
AGAIN_PICTURE=target/locked-again.ppm
ASK_AGAIN=('29,58' "$PLUS" "$CHOOSE_CONTACT")
LEFT_PICTURE=target/pick-left.ppm
PICKER_PICTURE=target/pick.ppm
PICKED_PICTURE=target/picked.ppm
ANSWER_YES=290,336
ANSWER_UPDATE=285,353
REMOVE_IN_MENU=180,460
YES_REMOVE=282,320
OK_STOPPED=306,257
OK_STOLEN=302,336
OK_REFUSED=302,320
TALLY_BUTTON=180,338
TALLY=target/tally.pack
READER=target/reader.pack
READ_BUTTON=180,63
ANSWER_ALLOW=291,307
ANSWER_REFUSE=188,307
QUESTION_PICTURE=target/reader-asks.ppm
ADDRESS=150,585
NUMBERS=25,588
GO=320,588
DELETE=330,538
KEY_OF_1=20,438
KEY_OF_4=127,438
PLACE_KEYS=("$NUMBERS" "$KEY_OF_1" '340,438' '267,588' '340,438' '267,588' '55,438' '267,588' "$KEY_OF_1" '340,438' "$KEY_OF_1" '93,588' "$KEY_OF_1" "$GO")
LINK_ON_PAGE=100,190
BACK_IN_BROWSER=30,585
PAGE_ASKS_PICTURE=target/browser-asks.ppm
PAGE_PICTURE=target/browser-page.ppm
NEXT_PAGE_PICTURE=target/browser-next-page.ppm
BYTES_OF_HUNGRY_PAGE=4000000
DAMAGED_BYTE=8000
DAMAGED_TALLY=target/tally-damaged.pack
POSTCARD=target/postcard.pack
DOLLY=target/dolly.pack
CUT_OFF_DOLLY=target/dolly-cut-off.pack
NEWER_TALLY=target/tally-newer.pack
STOLEN_TALLY=target/tally-stolen.pack
UPDATE_PICTURE=target/install-update.ppm
UPDATED_TALLY_PICTURE=target/install-updated-tally.ppm
STOLEN_PICTURE=target/install-stolen.ppm
REFUSED_PICTURE=target/install-refused.ppm
OFFERED_DOLLY_PICTURE=target/install-offered-dolly.ppm
INSTALLED_DOLLY_PICTURE=target/install-done-dolly.ppm
STOPPED_DOLLY_PICTURE=target/install-stopped-dolly.ppm
INSTALL_PICTURE=target/install.ppm
OFFERED_PICTURE=target/install-offered.ppm
INSTALLED_PICTURE=target/install-done.ppm
NEW_TALLY_PICTURE=target/install-new.ppm
USED_TALLY_PICTURE=target/install-used.ppm
MOST_GUESSES=20
RESULTS=target/metrics.tsv
PREVIOUS=target/metrics-previous.tsv
BOOT_TIMEOUT_SECONDS=30
SECONDS_TO_RAID=3
STATUS_BAR=180,5
SECONDS_TO_FREEZE=12
SECONDS_TO_DRAW_A_FAILURE=3
FAILURE_CONTROL=target/failure-control.log
STORM_TIMEOUT_SECONDS=300
LATEST_WAKE_IN_STORM=9999999
STORMS=${STORMS:-1}
STORM_SEED=${STORM_SEED:-}
LATEST_WAKE_WHILE_BUSY=100000
MOST_INSTRUCTIONS_FOR_MESSAGE_AND_ANSWER=3000
LATEST_WAKE_AFTER_SLEEP=10100000
SECONDS_BETWEEN_TOUCHES=0.02
SECONDS_BETWEEN_TAPS=0.1
PHOTO_TAPS=("$ANSWER_YES" "$INSTALLED_APP" '180,456' '180,510' '180,502' '60,150' "$HOME_STRIP" '222,443' '60,150')
SECONDS_TO_SETTLE=1
LONGEST_PAUSE_OF_A_DRIVER=17
SECONDS_TO_JOIN_NETWORK=10
MILLISECONDS_TO_ANSWER=10000
IDLE_SECONDS=15
MOST_IDLE_KERNEL_ENTRIES=3
DARK_RECORD=target/dark-exceptions.log
DARK_ENTRIES=target/dark-entries
BLACK_PICTURE=target/black.ppm
DARK_PICTURE=target/dark.ppm
STILL_LIT_PICTURE=target/dark-not-yet.ppm
WAKING_PICTURES=target/dark-waking
SECONDS_STILL_LIT=20
MINUTES_FOR_A_PHONE=${MINUTES_FOR_A_PHONE:-10}
BYTES_OF_HEADER=15
BOARD='qemu-virt cortex-a76'
TIMED_BOOTS=${TIMED_BOOTS:-100}
PHONE_TESTS=(install_test dark_test app_test idle_test pick_test photo_test text_test alarm_test widget_test settings_test intruder_test raider_test turncoat_test rogue_test mutiny_test hoarder_test speaker_test online_test browser_test update_test)
SHARE=${SHARE:-0}
SHARES=${SHARES:-1}
CORES=${CORES:-2}
PROCESSOR=${PROCESSOR:-cortex-a76}
MACHINE=${MACHINE:-}
FIRST_MEMORY_MIB=
KEEPS_PHONE=0
HAS_SPEAKER=1
STORE_KILLS=5
MOST_SAVES_BEFORE_KILL=150
LONG_MINUTES=${LONG_MINUTES:-180}
LONG_CORES=${LONG_CORES:-1}
LONG_PART=${LONG_PART:-1}
LONG_PARTS=${LONG_PARTS:-1}
FEWEST_LONG_ROUNDS=12
ROUNDS_TO_WARM_UP=4
MOST_SLOWDOWN_PERCENT=10
MOST_GROWTH_PERCENT=10
MOST_PAGES_MORE=2
LONG_PICTURE=target/long.ppm
LONG_PICTURE_BEFORE=target/long-before.ppm
LONG_LAST_PICTURE=target/long-last.ppm
LONG_EXPECTED_PICTURE=target/long-expected.ppm
LONG_ROUNDS=target/long-rounds
LONG_LOG=target/long-log
LONG_PHONE=target/long-phone
LONG_STATE=target/long-state.tar
PLAIN_DESCRIPTION=target/plain-description
MIXED_DESCRIPTION=target/mixed-description
SAVED_TEXT='written before the power went off'

usage() {
    cat <<'EOF'
Usage: ./sim.sh [command] [--yes]

  run     Install what is missing, build, and boot in the emulator (default)
  test    The same, but fail unless the system reports a good boot
  boot    Only the part of test that checks the kernel
  app     Boot with the home screen, use two apps, and check the picture
  internet Boot with the network service, and talk to the network of the emulator
  storage Boot with encrypted storage, and kill the emulator while it saves
  measure Report the kernel's size and boot speed
  storm   Attack the kernel with random calls, for STORMS boots (default 1)
  long    Use the phone for LONG_MINUTES (default 180) on LONG_CORES (default 1), look for leaks and slowdowns
  cores   Use the phone on slow and fast cores, and report which work ran on which
  setup   Only install what is missing

  --yes   Install without asking first
EOF
}

say() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

confirm() {
    [ "$ASSUME_YES" = 1 ] && return
    [ -t 0 ] || die "$1 is missing. Run again with --yes to install it."
    printf '%s is missing. Install it with:\n    %s\nContinue? [y/N] ' "$1" "$2"
    read -r answer
    case $answer in y | Y | yes) ;; *) die "$1 is required." ;; esac
}

install_qemu() {
    local cmd sudo=''
    [ "$(id -u)" = 0 ] || sudo='sudo '
    if have brew; then cmd='brew install qemu'
    elif have apt-get; then cmd="${sudo}apt-get update && ${sudo}apt-get install -y --no-install-recommends qemu-system-arm"
    elif have dnf; then cmd="${sudo}dnf install -y qemu-system-aarch64"
    elif have pacman; then cmd="${sudo}pacman -S --needed --noconfirm qemu-system-aarch64"
    else die 'install QEMU (qemu-system-aarch64) yourself, then run this again.'
    fi
    confirm 'QEMU, the emulator,' "$cmd"
    bash -c "$cmd"
}

install_linker() {
    local cmd sudo=''
    [ "$(id -u)" = 0 ] || sudo='sudo '
    if [ "$(uname -s)" = Darwin ]; then die 'run xcode-select --install, then run this again.'
    elif have apt-get; then cmd="${sudo}apt-get update && ${sudo}apt-get install -y --no-install-recommends gcc libc6-dev"
    elif have dnf; then cmd="${sudo}dnf install -y gcc"
    elif have pacman; then cmd="${sudo}pacman -S --needed --noconfirm gcc"
    else die 'install a C compiler (cc) yourself, then run this again.'
    fi
    confirm 'The linker that Rust build scripts need' "$cmd"
    bash -c "$cmd"
}

install_clang() {
    local cmd sudo=''
    [ "$(id -u)" = 0 ] || sudo='sudo '
    if [ "$(uname -s)" = Darwin ]; then die 'run xcode-select --install, then run this again.'
    elif have apt-get; then cmd="${sudo}apt-get update && ${sudo}apt-get install -y --no-install-recommends clang g++"
    elif have dnf; then cmd="${sudo}dnf install -y clang gcc-c++"
    elif have pacman; then cmd="${sudo}pacman -S --needed --noconfirm clang gcc"
    else die 'install clang++ and a C++ compiler (c++) yourself, then run this again.'
    fi
    confirm 'The C++ compiler that builds the app engine' "$cmd"
    bash -c "$cmd"
}

get_app_engine() {
    [ -e third_party/luau/VM ] || git submodule update --init --depth 1
    { have clang++ && have c++; } || install_clang
    { have clang++ && have c++; } || die 'a C++ compiler was installed but clang++ and c++ are not on your PATH.'
}

install_rustup() {
    local cmd="curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none"
    have curl || die 'install curl, then run this again.'
    confirm "rustup, Rust's installer," "$cmd"
    bash -o pipefail -c "$cmd"
}

setup() {
    case $(uname -s) in
        Linux | Darwin) ;;
        *) die 'supported on Linux and macOS. On Windows, run this inside WSL2.' ;;
    esac

    have qemu-system-aarch64 || install_qemu
    have qemu-system-aarch64 || die 'QEMU was installed but qemu-system-aarch64 is not on your PATH.'
    grep virtio-sound-device >/dev/null < <(qemu-system-aarch64 -device help 2>&1) ||
        die 'this QEMU has no sound device. Install QEMU 8.2 or newer.'

    have cc || install_linker
    have cc || die 'a C compiler was installed but cc is not on your PATH.'

    export PATH="$PATH:${CARGO_HOME:-$HOME/.cargo}/bin"
    have rustup || install_rustup
    have rustup || die 'rustup was installed but is not on your PATH.'

    RUST_VERSION=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
    if ! rustup target list --toolchain "$RUST_VERSION" --installed 2>/dev/null | grep -x "$APP_TARGET" >/dev/null; then
        say "Installing Rust $RUST_VERSION for ARM64"
        rustup toolchain install "$RUST_VERSION" --profile minimal \
            --component clippy --component rustfmt --target "$TARGET" --target "$APP_TARGET"
    fi
}

build() {
    say "Building${1:+ (feature $1)}"
    rustup run "$RUST_VERSION" cargo build --release --locked --features "${1:-}"
    sign_system
    create_dirty_ram
}

build_storm() {
    say 'Building random attacks, with every kernel rule checked while it runs'
    CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true \
        rustup run "$RUST_VERSION" cargo build --release --locked --features storm
    sign_system
    create_dirty_ram
}

build_with_app() {
    local feature=${1:-app}
    say "Building the whole phone (feature $feature)"
    get_app_engine
    create_authority
    create_system_key
    CHOSCORMOBILE_TEST_AUTHORITY=$PWD/$AUTHORITY/certificate.der CHOSCORMOBILE_SYSTEM_MAKER=$PWD/$SYSTEM_MAKER \
        rustup run "$RUST_VERSION" cargo build --release --locked --features "$feature"
    sign_system
    create_dirty_ram
    rustup run "$RUST_VERSION" cargo build --quiet --locked --target host-tuple --target-dir "$HOST_BUILD" \
        --package choscormobile-apphost
}

build_with_storage() {
    say 'Building with encrypted storage'
    rustup run "$RUST_VERSION" cargo build --release --locked --features storage
    sign_system
    create_dirty_ram
}

build_with_internet() {
    say 'Building with the network service'
    rustup run "$RUST_VERSION" cargo build --release --locked --features internet
    sign_system
    create_dirty_ram
}

build_with_encryption() {
    say 'Building with the encryption between apps and the network'
    create_authority
    CHOSCORMOBILE_TEST_AUTHORITY=$PWD/$AUTHORITY/certificate.der \
        rustup run "$RUST_VERSION" cargo build --release --locked --features encryption
    sign_system
    create_dirty_ram
}

create_key() { openssl ecparam -genkey -name prime256v1 -noout -out "$1" 2>/dev/null; }

create_authority() {
    [ ! -f "$AUTHORITY/certificate.der" ] || return 0
    mkdir -p "$AUTHORITY"
    create_key "$AUTHORITY/key"
    printf '[req]\ndistinguished_name=name\n[name]\n[own]\nbasicConstraints=critical,CA:true\nkeyUsage=critical,keyCertSign\n' \
        >"$AUTHORITY/config"
    openssl req -x509 -new -key "$AUTHORITY/key" -config "$AUTHORITY/config" -extensions own -sha256 \
        -subj '/CN=Test authority' -days 3650 -out "$AUTHORITY/certificate.pem"
    openssl x509 -in "$AUTHORITY/certificate.pem" -outform DER -out "$AUTHORITY/certificate.der"
}

create_servers() {
    local folder=$1
    create_key "$folder/key"
    openssl req -new -key "$folder/key" -config "$AUTHORITY/config" -subj '/CN=server' -out "$folder/asked"
    printf 'subjectAltName=IP:10.0.2.101,IP:10.0.2.103\nextendedKeyUsage=serverAuth\n' >"$folder/about"
    openssl x509 -req -in "$folder/asked" -CA "$AUTHORITY/certificate.pem" -CAkey "$AUTHORITY/key" \
        -set_serial 1 -days 30 -sha256 -extfile "$folder/about" -out "$folder/known" 2>/dev/null
    openssl x509 -req -in "$folder/asked" -signkey "$folder/key" \
        -set_serial 2 -days 30 -sha256 -extfile "$folder/about" -out "$folder/unknown" 2>/dev/null
    yes 'The phone reads this over an encrypted line.' 2>/dev/null | head -c 1048576 >"$folder/file" || true
    { printf 'HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 1048576\r\n\r\n'; cat "$folder/file"; } >"$folder/page"
}

answer_once() {
    local folder=$1 certificate=$2 number=0 port server reader
    cd "$folder" || exit
    until mkdir "answer-$number" 2>/dev/null; do number=$((number + 1)); done
    port=$((SERVER_PORT + number))
    openssl s_server -quiet -accept "$port" -naccept 1 -cert "$certificate" -key key -HTTP \
        >/dev/null 2>&1 </dev/null &
    server=$!
    until exec 3<>"/dev/tcp/127.0.0.1/$port"; do sleep 0.02; done 2>/dev/null
    cat <&3 &
    reader=$!
    cat >&3
    kill "$server" "$reader"
}

connect_to_servers() {
    local folder=$1
    create_servers "$folder"
    { declare -p SERVER_PORT; declare -f answer_once; printf 'answer_once "$@"\n'; } >"$folder/answer"
    NETWORK="user,restrict=on,ipv6=off,guestfwd=tcp:10.0.2.101:443-cmd:bash $folder/answer $folder known"
    NETWORK+=",guestfwd=tcp:10.0.2.102:443-cmd:bash $folder/answer $folder known"
    NETWORK+=",guestfwd=tcp:10.0.2.103:443-cmd:bash $folder/answer $folder unknown"
}

encryption_test() {
    local log=target/encryption.log folder status=0
    folder=$(mktemp -d)
    connect_to_servers "$folder"
    (boot_logged "$log") || status=$?
    NETWORK=
    sleep 0.2
    rm -rf "$folder"
    cat "$log"
    [ "$status" = 0 ] || die "the phone did not finish, see $log"
    say "Encryption test passed: the phone read a file from OpenSSL over TLS 1.3, and refused the servers it can't trust"
}

sign_with() {
    local age=$1 version=$2
    shift 2
    rustup run "$RUST_VERSION" cargo run --quiet --release --locked --target host-tuple --target-dir "$HOST_BUILD" \
        --package choscormobile-signer -- "$IMAGE" "$age" "$version" "$@"
}

create_system_key() {
    rustup run "$RUST_VERSION" cargo run --quiet --release --locked --target host-tuple --target-dir "$HOST_BUILD" \
        --package choscormobile-signer -- "$SYSTEM_KEY" "$SYSTEM_MAKER"
}

sign_system() {
    sign_with "$SYSTEM_AGE" "$SYSTEM_VERSION" "$SYSTEM_KEY" "$SYSTEM_MAKER" "$SYSTEM"
    CHOSCORMOBILE_SYSTEM_MAKER=$PWD/$SYSTEM_MAKER rustup run "$RUST_VERSION" cargo build --release --locked \
        --package choscormobile-loader
}

create_flash() {
    head -c $((3 * KIB_ERASED_TOGETHER * 1024)) /dev/zero | LC_ALL=C tr '\0' '\377' >"$FLASH"
    dd if=/dev/zero of="$FLASH" bs=1048576 count=0 seek="$FLASH_MIB" 2>/dev/null
    [ -z "$SYSTEM" ] || put_copy 1 "$SYSTEM"
}

put_copy() {
    local copy=$1 system=$2
    dd if=/dev/zero of="$FLASH" bs=1048576 seek=$((copy * MIB_OF_SLOT)) count="$MIB_OF_SLOT" conv=notrunc 2>/dev/null
    dd if="$system" of="$FLASH" bs=1048576 seek=$((copy * MIB_OF_SLOT)) conv=notrunc 2>/dev/null
    head -c $((KIB_ERASED_TOGETHER * 1024)) /dev/zero | LC_ALL=C tr '\0' '\377' |
        dd of="$FLASH" bs=1024 seek=$((copy * KIB_ERASED_TOGETHER)) conv=notrunc 2>/dev/null
}

mark_copy_as_working() {
    printf '\0\0\0\0' | dd of="$FLASH" bs=4 seek=$(($1 * KIB_ERASED_TOGETHER * 256 + 1)) conv=notrunc 2>/dev/null
}

copy_is_marked_as_working() {
    [ "$(dd if="$FLASH" bs=4 skip=$(($1 * KIB_ERASED_TOGETHER * 256 + 1)) count=1 2>/dev/null | od -An -tx1 | tr -d ' ')" = 00000000 ]
}

create_phone() {
    create_disk
    create_flash
}

create_dirty_ram() {
    dd if=/dev/zero bs=1048576 count="$DIRTY_RAM_MIB" 2>/dev/null | LC_ALL=C tr '\0' '\245' >"$DIRTY_RAM"
    dd if=/dev/zero of="$DIRTY_RAM" bs=1048576 count=0 seek="$RAM_MIB" 2>/dev/null
}

create_disk() {
    rm -f "$DISK"
    dd if=/dev/zero of="$DISK" bs=1048576 count=0 seek="$DISK_MIB" 2>/dev/null
    for _ in $(seq $((BLOCK_BYTES / 8))); do printf 'from sim'; done |
        dd of="$DISK" bs="$BLOCK_BYTES" seek="$PREPARED_BLOCK" conv=notrunc 2>/dev/null
}

knows_the_date() {
    local seconds
    seconds=$(tr -d '\r' <"$1" | sed -n 's/^  unix seconds //p')
    [ -n "$seconds" ] && [ "$seconds" -ge "$TEST_DATE_UNIX_SECONDS" ] &&
        [ "$seconds" -le $((TEST_DATE_UNIX_SECONDS + BOOT_TIMEOUT_SECONDS)) ]
}

disk_kept_what_was_written() {
    [ "$(dd if="$DISK" bs=8 skip=$((WRITTEN_BLOCK * BLOCK_BYTES / 8)) count=1 2>/dev/null)" = 'from app' ]
}

delivered() { tr -d '\r' <"$1" | sed -n 's/^  delivered //p'; }

prepare_delivery() { head -c "$1" < <(seq 100000) >"$DELIVERY"; }

expected_delivery() {
    od -An -v -tu1 "$DELIVERY" | tr -s ' ' '\n' |
        awk 'NF { digest = (digest * 31 + $1) % 65521; count++ } END { print count " bytes, digest " digest }'
}

emulate() {
    local memory=(-machine "virt,memory-backend=ram$MACHINE" -object "memory-backend-file,id=ram,size=${RAM_MIB}M,mem-path=$DIRTY_RAM,share=off")
    [ -z "$FIRST_MEMORY_MIB" ] || memory=(-machine "virt$MACHINE"
        -object "memory-backend-ram,id=first,size=${FIRST_MEMORY_MIB}M" -numa 'node,memdev=first'
        -object "memory-backend-ram,id=second,size=$((RAM_MIB - FIRST_MEMORY_MIB))M" -numa 'node,memdev=second')
    [ "$KEEPS_PHONE" = 1 ] || create_phone
    local speaker=(-audiodev "${SOUND:-driver=none},id=sound" -device "virtio-sound-device,audiodev=sound")
    [ "$HAS_SPEAKER" = 1 ] || speaker=()
    exec qemu-system-aarch64 -global virtio-mmio.force-legacy=false \
        "${memory[@]}" -cpu "$PROCESSOR" -smp "$CORES" -m "${RAM_MIB}M" \
        -drive "file=$FLASH,if=pflash,unit=1,format=raw" \
        -drive "file=$DISK,if=none,id=disk,format=raw" -device virtio-blk-device,drive=disk \
        ${DELIVER:+-fw_cfg "name=opt/choscormobile/delivery,file=$DELIVER"} \
        ${speaker[@]+"${speaker[@]}"} \
        -netdev "${NETWORK:-user,restrict=on,ipv6=off},id=network" -device virtio-net-device,netdev=network \
        -device ramfb -display none -no-reboot \
        -kernel "$LOADER" "$@"
}

run_until_off() {
    local log=$1 pid waited=0 status=0
    shift
    (emulate -monitor none -serial stdio "$@") >"$log" 2>&1 </dev/null &
    pid=$!
    trap 'kill -9 "$pid" 2>/dev/null || true' EXIT
    while kill -0 "$pid" 2>/dev/null && [ "$waited" -lt $((BOOT_TIMEOUT_SECONDS * 10)) ]; do
        sleep 0.1
        waited=$((waited + 1))
    done
    kill -9 "$pid" 2>/dev/null || true
    wait "$pid" || status=$?
    trap - EXIT
    return "$status"
}

boot_logged() {
    local log=$1 status=0
    run_until_off "$@" || status=$?
    if [ "$status" != 0 ] || ! tr -d '\r' <"$log" | grep -x 'BOOT OK' >/dev/null; then
        cat "$log"
        die "boot FAILED: no \"BOOT OK\" line, no power-off within $BOOT_TIMEOUT_SECONDS seconds, or a bad emulator exit status ($status)"
    fi
}

stale_translations_are_cleared() {
    grep -Eq '^OBJD-T: ([0-9a-f]{8})*[45][0-9a-f]8308d5|d50883[45][0-9a-f]' "$1"
}

history_is_replaced() {
    awk '/^OBJD-T: 000400f1c1ffff54/ || (/: +54ffffc1 / && counted == NR - 1) { found = 1 }
        /: +f1000400 / { counted = NR }
        END { exit !found }' "$1"
}

watch_the_failure() {
    echo '{"execute":"qmp_capabilities"}'
    wait_for_line PANIC "$1"
    sleep "$SECONDS_TO_DRAW_A_FAILURE"
    take_picture "$2"
    wait_for_line SHUTDOWN "$FAILURE_CONTROL"
    grep SHUTDOWN "$FAILURE_CONTROL" >/dev/null || echo '{"execute":"quit"}'
}

failure_is_on_the_screen() {
    local log=$1 shown=$PWD/target/failure.ppm expected=target/failure-expected.ppm
    say 'Showing on the screen why the phone stops'
    : >"$log"
    : >"$FAILURE_CONTROL"
    rm -f "$shown"
    watch_the_failure "$log" "$shown" |
        (PROCESSOR=cortex-a57 emulate -monitor none -qmp stdio -serial "file:$log") >"$FAILURE_CONTROL"
    grep '"guest-shutdown"' "$FAILURE_CONTROL" >/dev/null || die 'the phone did not turn off after it stopped'
    tr -d '\r' <"$log" | sed -n '/^KERNEL PANIC: /,$ { s/^KERNEL PANIC: //; p; }' |
        rustup run "$RUST_VERSION" cargo run --quiet --locked --target host-tuple --target-dir "$HOST_BUILD" \
            --package choscormobile-notice --example failure >"$expected"
    cmp "$shown" "$expected" || die "the screen does not say why the phone stopped, see $shown"
}

processors_test() {
    say 'Starting on processors that guess in other ways'
    history_is_replaced "$INSTRUCTIONS_RUN" ||
        die 'the kernel never replaced the history of guesses that a process left'
    PROCESSOR=cortex-a53 boot_logged target/processor-test.log -smp 4 -d in_asm -D "$INSTRUCTIONS_RUN"
    ! history_is_replaced "$INSTRUCTIONS_RUN" ||
        die 'the kernel replaces a history that a simple processor does not have'
    for machine in gic-version=3 gic-version=3,virtualization=on; do
        say "Starting with $machine, as newer phones have it"
        MACHINE=,$machine boot_logged target/machine-test.log -smp 4
        grep -q 'cores : 4' target/machine-test.log || die "not every core started with $machine"
    done
    say 'Starting where the first piece of memory is too small'
    FIRST_MEMORY_MIB=64 boot_logged target/machine-test.log -smp 4
    grep -q 'memory : from 0x44000000' target/machine-test.log || die 'the system did not move to the memory that has room'
    say 'Starting with slow and fast cores'
    describe_mixed_cores 4 2
    boot_logged target/machine-test.log -smp 4 -dtb "$MIXED_DESCRIPTION"
    grep -q 'cores : 4, slow : 2' target/machine-test.log || die 'the kernel does not know which cores are slow'
    say 'Starting the loader at another address'
    { head -c 8 "$LOADER"; printf '\0\0\200\2'; tail -c +13 "$LOADER"; } >target/moved-loader
    LOADER=target/moved-loader boot_logged target/machine-test.log -smp 4
    failure_is_on_the_screen target/processor-test.log
    grep -q "apps could learn what the kernel knows on this processor" target/processor-test.log ||
        die 'the kernel started on a processor where it cannot protect itself'
    ! grep -q 'BOOT OK' target/processor-test.log ||
        die 'processes ran on a processor where the kernel cannot protect itself'
}

finger() {
    local slot=$1 state=$2 identity=$3 x=$4 y=${5:-$4}
    printf '{"type":"mtt","data":{"type":"%s","slot":%d,"tracking-id":%d,"axis":"x","value":0}},' \
        "$state" "$slot" "$identity"
    printf '{"type":"mtt","data":{"type":"data","slot":%d,"tracking-id":%d,"axis":"x","value":%d}},' \
        "$slot" "$identity" "$x"
    printf '{"type":"mtt","data":{"type":"data","slot":%d,"tracking-id":%d,"axis":"y","value":%d}}' \
        "$slot" "$identity" "$y"
}

touch_screen() {
    printf '{"execute":"input-send-event","arguments":{"events":[%s]}}\n' "$1"
}

lift_finger() {
    touch_screen "{\"type\":\"mtt\",\"data\":{\"type\":\"end\",\"slot\":$1,\"tracking-id\":-1,\"axis\":\"x\",\"value\":0}}"
}

press_button() { echo '{"execute":"system_powerdown"}'; }

wait_for_line() {
    for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 10))); do
        ! grep "$1" "$2" >/dev/null || return 0
        sleep 0.1
    done
}

use_screen() {
    local log=$1 position quarter=8192 half=16384 three_quarters=24576
    local finished='BOOT OK\|CHECKS FAILED\|PANIC'
    echo '{"execute":"qmp_capabilities"}'
    wait_for_line "waiting for a touch\|$finished" "$log"
    touch_screen "$(finger 0 begin 7 $quarter),$(finger 1 begin 8 $three_quarters)"
    for position in $(seq 8200 200 16200) $half; do
        touch_screen "$(finger 0 update 7 "$position")"
        sleep "$SECONDS_BETWEEN_TOUCHES"
    done
    lift_finger 1
    lift_finger 0
    wait_for_line "waiting for the button\|$finished" "$log"
    press_button
    wait_for_line "button pressed\|$finished" "$log"
    sleep "$SECONDS_TO_RELEASE_BUTTON"
    press_button
    wait_for_line "$finished" "$log"
    printf '{"execute":"screendump","arguments":{"filename":"%s"}}\n' "$SCREENSHOT"
    echo '{"execute":"quit"}'
}

screen_test() {
    local log=target/screen-test.log
    : >"$log"
    rm -f "$SCREENSHOT"
    use_screen "$log" | (SOUND="$SOUND_TO_FILE" emulate -device virtio-multitouch-device -no-shutdown -monitor none \
        -qmp stdio -serial "file:$log") >target/screen-test-control.log
    if ! tr -d '\r' <"$log" | grep -x 'BOOT OK' >/dev/null ||
        ! grep 'two fingers on the screen reach the app' "$log" >/dev/null ||
        ! grep 'each press of the button arrives once' "$log" >/dev/null; then
        cat "$log"
        die 'the screen and touch test failed'
    fi
    both_sounds_are_heard ||
        die "the alarm or the message sound has wrong notes, listen to $SOUND_HEARD"
    screen_shows_the_drawing ||
        die "the screen does not show what the referee drew, see $SCREENSHOT"
}

only_tone_heard_is() {
    samples_heard | awk -v tone="$1" -v longest="$2" '
        { sample += 1 }
        before <= 0 && $1 > 0 { waves[sample - rise] += 1; rise = sample }
        { before = $1 }
        END {
            seconds = sample / 48000
            heard["alarm"] = waves[54] + waves[55] > 200 && waves[43] + waves[44] > 150
            heard["message"] = waves[61] + waves[62] > 90 && waves[45] + waves[46] > 300
            other = tone == "alarm" ? "message" : "alarm"
            printf "heard %.1f seconds of sound\n", seconds
            exit !(heard[tone] && !heard[other] && seconds < longest)
        }'
}

samples_heard() { tail -c +45 "$SOUND_HEARD" | od -An -v -td2 | tr -s ' ' '\n' | grep .; }

both_sounds_are_heard() {
    samples_heard | awk '
        { sample += 1 }
        before <= 0 && $1 > 0 { waves[sample - rise] += 1; rise = sample }
        { before = $1 }
        END {
            alarm = waves[54] + waves[55] > 200 && waves[43] + waves[44] > 150
            message = waves[61] + waves[62] > 90 && waves[45] + waves[46] > 300
            if (!alarm || !message)
                printf "heard %.1f seconds of sound, waves of the alarm: %d and %d, of the message: %d and %d\n", \
                    sample / 48000, waves[54] + waves[55], waves[43] + waves[44], waves[61] + waves[62], waves[45] + waves[46]
            exit !(alarm && message)
        }'
}

screen_shows_the_drawing() {
    local colors expected='1 115200 ffc020 320 120 0000ff 320 120 00ff00 320 120 ff0000'
    colors=$(tail -c $((360 * 640 * 3)) "$SCREENSHOT" | od -An -v -tx1 | tr -d ' \n' | fold -w 6 |
        uniq -c | awk '{ print $1, $2 }' | sort | uniq -c | awk '{ print $1, $2, $3 }' | LC_ALL=C sort | xargs)
    [ "$colors" = "$expected" ]
}

tap() {
    local x=$((${1%,*} * 32768 / 360)) y=$((${1#*,} * 32768 / 640))
    touches=$((touches + 1))
    touch_screen "$(finger 0 begin "$touches" "$x" "$y")"
    sleep "$SECONDS_BETWEEN_TAPS"
    lift_finger 0
    sleep "$SECONDS_BETWEEN_TAPS"
}

hold() {
    local x=$((${1%,*} * 32768 / 360)) y=$((${1#*,} * 32768 / 640))
    touches=$((touches + 1))
    touch_screen "$(finger 0 begin "$touches" "$x" "$y")"
    sleep "$SECONDS_TO_SETTLE"
    lift_finger 0
    sleep "$SECONDS_TO_SETTLE"
}

enter() {
    local key
    for key in "$@"; do tap "$key"; done
    sleep "$SECONDS_TO_SETTLE"
}

wait_for_phone() {
    echo '{"execute":"qmp_capabilities"}'
    wait_for_line 'app 0 is open\|app 0 stopped\|PANIC' "$1"
    sleep "$SECONDS_TO_SETTLE"
}

draw_here() {
    local picture=$1
    shift
    rustup run "$RUST_VERSION" cargo run --quiet --locked --target host-tuple --target-dir "$HOST_BUILD" \
        --package choscormobile-apphost -- --phone --lock --simulated "$@" --picture "$picture" >&2
}

draw_expected() {
    local taps=() key _
    { printf 'P6\n360 640\n255\n'; head -c $((360 * 640 * 3)) /dev/zero; } >"$BLACK_PICTURE"
    draw_here "$NEW_LOCK_PICTURE"
    for key in "${PASSCODE[@]}"; do taps+=(--tap "$key"); done
    draw_here "$AGAIN_PICTURE" "${taps[@]}"
    taps=()
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}"; do taps+=(--tap "$key"); done
    draw_here "$HOME_PICTURE" "${taps[@]}"
    taps+=(--tap "$FIRST_APP")
    draw_here "$NEW_APP_PICTURE" "${taps[@]}"
    for _ in $(seq "$APP_TAPS"); do taps+=(--tap "$BUTTON"); done
    draw_here "$EXPECTED_APP_PICTURE" "${taps[@]}"
    taps=("${taps[@]:0:2*2*${#PASSCODE[@]}}" --tap "$LOCK_BUTTON")
    draw_here "$LOCKED_PICTURE" "${taps[@]}"
    for key in "${WRONG_PASSCODE[@]}"; do taps+=(--tap "$key"); done
    draw_here "$WRONG_PICTURE" "${taps[@]}"
    for _ in $(seq 4); do
        for key in "${WRONG_PASSCODE[@]}"; do taps+=(--tap "$key"); done
    done
    draw_here "$WAITING_PICTURE" "${taps[@]}"
}

take_picture() {
    printf '{"execute":"screendump","arguments":{"filename":"%s"}}\n' "$1"
}

wait_for_picture() {
    local above=${3:-$BYTES_ABOVE_APP} _
    for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 5))); do
        take_picture "$1"
        sleep 0.2
        ! cmp -s -i "$above" "$1" "$2" || return 0
    done
}

wait_for_home() {
    wait_for_picture "$1" "$HOME_PICTURE" "$BYTES_ABOVE_ICONS"
}

wait_for_lock() {
    wait_for_picture "$1" "$2" "$BYTES_ABOVE_KEYS"
}

choose_passcode() {
    shows "$NEW_LOCK_PICTURE" "$BYTES_ABOVE_KEYS"
    enter "${PASSCODE[@]}"
    shows "$AGAIN_PICTURE" "$BYTES_ABOVE_KEYS"
    enter "${PASSCODE[@]}"
    shows "${1:-$HOME_PICTURE}" "$BYTES_ABOVE_ICONS"
}

use_phone_again() {
    local log=$1 touches=0
    wait_for_phone "$log"
    wait_for_lock "$APP_PICTURE_AFTER_RESTART" "$LOCKED_PICTURE"
    tap "$FIRST_APP"
    enter "${WRONG_PASSCODE[@]}"
    wait_for_lock "$APP_PICTURE_AFTER_RESTART" "$WRONG_PICTURE"
    tap "$FIRST_APP"
    enter "${PASSCODE[@]}"
    wait_for_home "$APP_PICTURE_AFTER_RESTART"
    echo 'the passcode was typed' >>"$log"
    tap "$SECOND_APP"
    wait_for_line 'app 2 is open\|app 2 stopped\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$HOME_STRIP"
    wait_for_home "$APP_PICTURE_AFTER_RESTART"
    tap "$FIRST_APP"
    wait_for_line 'app 1 is open\|app 1 stopped\|PANIC' "$log"
    wait_for_picture "$APP_PICTURE_AFTER_RESTART" "$EXPECTED_APP_PICTURE"
    echo '{"execute":"quit"}'
}

kill_if_late() {
    local pid=$1 waited=0
    while kill -0 "$pid" 2>/dev/null; do
        if [ "$waited" -ge $((MINUTES_FOR_A_PHONE * 300)) ]; then
            cat "$2" >&2
            echo "error: the emulator hung, the phone was still running after $MINUTES_FOR_A_PHONE minutes, see $2" >&2
            kill -9 "$pid" 2>/dev/null || true
        fi
        sleep 0.2
        waited=$((waited + 1))
    done
    wait "$pid" || {
        echo "error: the emulator failed, see $2" >&2
        return 1
    }
}

run_phone() {
    local log=$1
    : >"$log"
    "$2" "$log" | (
        emulate -device virtio-multitouch-device -monitor none \
            -qmp stdio -chardev "file,id=serial,path=$log,append=on" \
            -serial chardev:serial "${@:3}" <&0 &
        kill_if_late "$!" "$log"
    ) >"${log%.log}-control.log"
    cat "$log"
}

use_phone() {
    local log=$1 touches=0 _
    wait_for_phone "$log"
    ! copy_is_marked_as_working 1 || echo 'the system counted as working before anyone used it' >>"$log"
    choose_passcode
    wait_for_home "$APP_PICTURE"
    tap "$FIRST_APP"
    wait_for_line 'app 1 is open\|app 1 stopped\|PANIC' "$log"
    wait_for_picture "$APP_PICTURE" "$NEW_APP_PICTURE"
    for _ in $(seq "$APP_TAPS"); do tap "$BUTTON"; done
    wait_for_picture "$APP_PICTURE" "$EXPECTED_APP_PICTURE"
    tap "$HOME_STRIP"
    wait_for_home "$APP_PICTURE"
    tap "$SECOND_APP"
    wait_for_line 'app 2 is open\|app 2 stopped\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$HOME_STRIP"
    wait_for_home "$APP_PICTURE"
    tap "$LOCK_BUTTON"
    wait_for_lock "$APP_PICTURE" "$LOCKED_PICTURE"
    enter "${PASSCODE[@]}"
    wait_for_home "$APP_PICTURE"
    tap "$FIRST_APP"
    wait_for_picture "$APP_PICTURE" "$EXPECTED_APP_PICTURE"
    echo '{"execute":"quit"}'
}

guess_too_often() {
    local log=$1 touches=0 _
    wait_for_phone "$log"
    wait_for_lock "$GUESSES_PICTURE" "$LOCKED_PICTURE"
    for _ in $(seq "$MOST_GUESSES"); do
        ! cmp -s -i "$BYTES_ABOVE_KEYS" "$GUESSES_PICTURE" "$WAITING_PICTURE" || break
        enter "${WRONG_PASSCODE[@]}" "${WRONG_PASSCODE[0]}"
        take_picture "$GUESSES_PICTURE"
        sleep 0.2
    done
    echo '{"execute":"quit"}'
}

guess_after_restart() {
    local log=$1 touches=0
    wait_for_phone "$log"
    wait_for_lock "$GUESSES_PICTURE_AFTER_RESTART" "$WAITING_PICTURE"
    enter "${PASSCODE[@]}"
    sleep "$SECONDS_TO_SETTLE"
    tap "$FIRST_APP"
    sleep "$SECONDS_TO_SETTLE"
    echo '{"execute":"quit"}'
}

prepare_packages() {
    local keys
    keys=$(mktemp -d)
    ./app.sh --new-key "$keys/maker" >/dev/null
    ./app.sh --new-key "$keys/thief" >/dev/null
    ./app.sh apps/tally --pack "$TALLY"
    sed 's/Tally/Dolly/; s/Đếm/Bềnh/; s/return function/return functiom/' "$TALLY" >"$DOLLY"
    head -c 300 "$DOLLY" >"$CUT_OFF_DOLLY"
    rm -rf "$NEWER_TALLY.app"
    cp -R apps/tally "$NEWER_TALLY.app"
    echo 'version = 2' >>"$NEWER_TALLY.app/about.toml"
    sed -i.old 's/One more/Count on/; s/:gap(16)/:gap(16):systemBars("dark")/' "$NEWER_TALLY.app/main.luau"
    ./app.sh "$NEWER_TALLY.app" --pack "$STOLEN_TALLY" --key "$keys/thief"
    ./app.sh "$NEWER_TALLY.app" --pack "$NEWER_TALLY" --key "$keys/maker"
    for package in "$TALLY" "$DOLLY" "$CUT_OFF_DOLLY"; do
        ./app.sh --sign "$package" --key "$keys/maker"
    done
    rm -r "$keys"
    cp "$TALLY" "$DAMAGED_TALLY"
    printf '\0' | dd of="$DAMAGED_TALLY" bs=1 seek="$DAMAGED_BYTE" conv=notrunc 2>/dev/null
    local unlock=() taps key package
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}"; do unlock+=(--tap "$key"); done
    draw_here "$REFUSED_PICTURE" --deliver "$DAMAGED_TALLY" "${unlock[@]}"
    draw_here "$OFFERED_DOLLY_PICTURE" --deliver "$DOLLY" "${unlock[@]}"
    draw_here "$INSTALLED_DOLLY_PICTURE" --deliver "$DOLLY" "${unlock[@]}" --tap "$ANSWER_YES"
    draw_here "$STOPPED_DOLLY_PICTURE" --deliver "$DOLLY" "${unlock[@]}" --tap "$ANSWER_YES" --tap "$INSTALLED_APP"
    taps=(--deliver "$TALLY" "${unlock[@]}")
    draw_here "$OFFERED_PICTURE" "${taps[@]}"
    taps+=(--tap "$ANSWER_YES")
    draw_here "$INSTALLED_PICTURE" "${taps[@]}"
    taps+=(--tap "$INSTALLED_APP")
    draw_here "$NEW_TALLY_PICTURE" "${taps[@]}"
    taps+=(--tap "$TALLY_BUTTON" --tap "$TALLY_BUTTON")
    draw_here "$USED_TALLY_PICTURE" "${taps[@]}"
    taps+=(--tap "$HOME_STRIP")
    draw_here "$STOLEN_PICTURE" "${taps[@]}" --deliver "$STOLEN_TALLY"
    taps+=(--deliver "$NEWER_TALLY")
    draw_here "$UPDATE_PICTURE" "${taps[@]}"
    draw_here "$UPDATED_TALLY_PICTURE" "${taps[@]}" --tap "$ANSWER_UPDATE" --tap "$INSTALLED_APP"
}

shows() {
    wait_for_picture "$INSTALL_PICTURE" "$1" "${2:-$BYTES_ABOVE_APP}"
    if ! cmp -s -i "${2:-$BYTES_ABOVE_APP}" "$INSTALL_PICTURE" "$1"; then
        echo "never saw $1" >>"$log"
        [ -f "${1%.ppm}-instead.ppm" ] || cp "$INSTALL_PICTURE" "${1%.ppm}-instead.ppm"
    fi
}

install_and_use() {
    local log=$1 touches=0
    wait_for_phone "$log"
    choose_passcode "$OFFERED_PICTURE"
    shows "$OFFERED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$ANSWER_YES"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$INSTALLED_APP"
    shows "$NEW_TALLY_PICTURE"
    tap "$TALLY_BUTTON"
    tap "$TALLY_BUTTON"
    shows "$USED_TALLY_PICTURE"
    tap "$HOME_STRIP"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    echo '{"execute":"quit"}'
}

prepare_reader() {
    local keys taps=(--deliver "$READER") key page pages=''
    keys=$(mktemp -d)
    for page in 10.0.2.101 10.0.2.102 10.0.2.103; do pages+="\"https:\\/\\/$page\\/page\", "; done
    cp -R apps/reader "$keys/reader"
    sed -i.old "s/^local PAGES = .*/local PAGES = { $pages}/" "$keys/reader/main.luau"
    rm "$keys/reader/main.luau.old"
    ./app.sh --new-key "$keys/maker" >/dev/null
    ./app.sh "$keys/reader" --pack "$READER" --key "$keys/maker"
    rm -r "$keys"
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}"; do taps+=(--tap "$key"); done
    draw_here "$OFFERED_PICTURE" "${taps[@]}"
    taps+=(--tap "$ANSWER_YES")
    draw_here "$INSTALLED_PICTURE" "${taps[@]}"
    draw_here "$QUESTION_PICTURE" "${taps[@]}" --tap "$INSTALLED_APP" --tap "$READ_BUTTON"
}

wait_for_lines() {
    for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 10))); do
        [ "$(grep -c "$2" "$3")" -lt "$1" ] || return 0
        sleep 0.1
    done
}

install_reader() {
    wait_for_phone "$log"
    choose_passcode "$OFFERED_PICTURE"
    tap "$ANSWER_YES"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$INSTALLED_APP"
    wait_for_line 'app 1001 is open\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$READ_BUTTON"
    shows "$QUESTION_PICTURE" "$BYTES_ABOVE_CARD"
    ! grep 'read ' "$log" >/dev/null || echo 'never saw the app wait for an answer' >>"$log"
}

refuse_the_internet() {
    local log=$1 touches=0
    install_reader
    tap "$ANSWER_REFUSE"
    wait_for_lines 3 'read ' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$READ_BUTTON"
    wait_for_lines 6 'read ' "$log"
    echo '{"execute":"quit"}'
}

allow_the_internet() {
    local log=$1 touches=0
    install_reader
    tap "$ANSWER_ALLOW"
    wait_for_lines 3 'read ' "$log"
    tap "$HOME_STRIP"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$LOCK_BUTTON"
    shows "$LOCKED_PICTURE" "$BYTES_ABOVE_KEYS"
    enter "${PASSCODE[@]}"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$INSTALLED_APP"
    sleep "$SECONDS_TO_SETTLE"
    tap "$READ_BUTTON"
    wait_for_lines 6 'read ' "$log"
    echo '{"execute":"quit"}'
}

read_after_restart() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$INSTALLED_APP"
    wait_for_line 'app 1001 is open\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$READ_BUTTON"
    wait_for_lines 3 'read ' "$log"
    echo '{"execute":"quit"}'
}

write_answer() {
    printf 'HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: %s\r\n\r\n' "$(wc -c <"$1" | tr -d ' ')" >"$2"
    cat "$1" >>"$2"
}

publish_update() {
    local folder=$1 system=$2 version=$3 part number=0
    split -b 1048576 "$system" "$folder/part-"
    for part in "$folder"/part-*; do
        number=$((number + 1))
        write_answer "$part" "$folder/system-$version-$number"
        rm "$part"
    done
    printf '%s %s\n' "$version" "$number" >"$folder/about-update"
    write_answer "$folder/about-update" "$folder/version"
}

look_for_update() {
    tap "$SETTINGS_APP"
    wait_for_line 'app 9 is open\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    shows "$UPDATABLE_PICTURE"
    tap "$UPDATE_IN_SETTINGS"
    shows "$UPDATE_PICTURE"
    tap "$LOOK_FOR_UPDATE"
}

install_update() {
    local log=$1 touches=0
    wait_for_phone "$log"
    choose_passcode
    look_for_update
    shows "$UPDATE_QUESTION_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$ANSWER_ALLOW"
    wait_for_line 'can be installed\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$LOOK_FOR_UPDATE"
    wait_for_line 'of the system is installed\|an update\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    echo '{"execute":"quit"}'
}

open_after_update() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    wait_for_home "$APP_PICTURE"
    sleep "$SECONDS_TO_SETTLE"
    echo '{"execute":"quit"}'
}

draw_update_steps() {
    local taps=() key
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}" "$SETTINGS_APP"; do taps+=(--tap "$key"); done
    draw_here "$UPDATABLE_PICTURE" "${taps[@]}"
    taps+=(--tap "$UPDATE_IN_SETTINGS")
    draw_here "$UPDATE_PICTURE" "${taps[@]}"
    draw_here "$UPDATE_QUESTION_PICTURE" "${taps[@]}" --tap "$LOOK_FOR_UPDATE"
}

update_test() {
    local -x CHOSCORMOBILE_UPDATES=$UPDATE_ADDRESS
    build_with_app online
    draw_expected
    local folder newer=target/newer-system copy
    local refused_log=target/update-refused.log log=target/update.log trial_log=target/update-trial.log last_log=target/update-works.log
    say 'Fetching and installing a newer system in Settings'
    draw_update_steps
    folder=$(mktemp -d)
    connect_to_servers "$folder"
    sign_with "$SYSTEM_AGE" "$((SYSTEM_VERSION + 1))" "$SYSTEM_KEY" "$SYSTEM_MAKER" "$newer"
    publish_update "$folder" "$newer" "$((SYSTEM_VERSION + 1))"
    create_phone
    KEEPS_PHONE=1
    run_phone "$log" install_update
    run_phone "$trial_log" open_after_update
    run_phone "$last_log" open_after_update
    for copy in 1 2; do copy_is_marked_as_working "$copy" || die "copy $copy of the system did not count as working after the update"; done
    printf 'changed' | dd of="$folder/system-$((SYSTEM_VERSION + 1))-2" bs=1 seek=500000 conv=notrunc 2>/dev/null
    create_phone
    run_phone "$refused_log" install_update
    run_phone "$refused_log.after" open_after_update
    KEEPS_PHONE=0
    NETWORK=
    sleep 0.2
    rm -rf "$folder"
    ! grep 'never saw\|PANIC\|stopped' "$log" "$trial_log" "$last_log" "$refused_log" "$refused_log.after" || die "updating the system went wrong, see $log and $INSTALL_PICTURE"
    grep "version $((SYSTEM_VERSION + 1)) of the system is installed" "$log" >/dev/null || die "the update was not installed, see $log"
    grep 'copy 2 of the system .* on trial' "$trial_log" >/dev/null || die "the new system did not start on trial, see $trial_log"
    grep 'this copy of the system works' "$trial_log" >/dev/null || die "the new system never counted as working, see $trial_log"
    grep 'copy 2 of the system is signed by its maker$' "$last_log" >/dev/null || die "the new system did not stay, see $last_log"
    grep 'an update was refused: Changed' "$refused_log" >/dev/null || die "a changed update was not refused, see $refused_log"
    grep 'copy 1 of the system is signed by its maker$' "$refused_log.after" >/dev/null || die "a changed update kept the phone from starting, see $refused_log.after"
    say 'Update test passed: Settings fetched a newer system from OpenSSL, the phone installed it beside the old one, started it on trial and kept it once the passcode opened the storage; it refused a changed one and went on with the old system'
}

what_was_read() { tr -d '\r' <"$1" | grep -o -E '(not read [a-zA-Z]+|read [0-9 ]+)$' | tr '\n' ','; }

online_test() {
    local refused_log=target/online-refused.log log=target/online.log second_log=target/online-after-restart.log
    local folder no='not read notAllowed' yes='read 200 1048576,not read notTrusted,not read notTrusted,'
    build_with_app online
    draw_expected
    prepare_reader
    folder=$(mktemp -d)
    connect_to_servers "$folder"
    DELIVER=$READER run_phone "$refused_log" refuse_the_internet
    create_phone
    KEEPS_PHONE=1
    DELIVER=$READER run_phone "$log" allow_the_internet
    run_phone "$second_log" read_after_restart
    KEEPS_PHONE=0
    NETWORK=
    sleep 0.2
    rm -rf "$folder"
    ! grep 'never saw\|PANIC\|stopped' "$refused_log" "$log" "$second_log" ||
        die "an app on the internet went wrong, see $log and $INSTALL_PICTURE"
    [ "$(what_was_read "$refused_log")" = "$no,$no,$no,$no,$no,$no," ] ||
        die "an app that was refused did not learn it, see $refused_log"
    [ "$(what_was_read "$log")" = "$yes$yes" ] || die "an allowed app did not read the page, see $log"
    [ "$(what_was_read "$second_log")" = "$yes" ] || die "the permission was lost after a restart, see $second_log"
    say 'Online test passed: an app read a file of 1 MiB from OpenSSL once the person allowed it, again after the phone was locked, and after a restart without a second question; it got nothing from servers that the phone does not trust, and nothing at all when the person refused'
}

draw_pick_steps() {
    local taps=() key step=0
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}"; do taps+=(--tap "$key"); done
    for key in "${PICK_TAPS[@]}"; do
        step=$((step + 1))
        taps+=(--tap "$key")
        draw_here "target/pick-step-$step.ppm" "${taps[@]}"
    done
    draw_here "$PICKER_PICTURE" "${taps[@]}"
    draw_here "$PICKED_PICTURE" "${taps[@]}" --tap "$FIRST_CONTACT"
    for key in "$FIRST_CONTACT" "${ASK_AGAIN[@]}" "$HOME_STRIP" "$MESSAGES_APP"; do taps+=(--tap "$key"); done
    draw_here "$LEFT_PICTURE" "${taps[@]}"
}

pick_contact() {
    local log=$1 touches=0 key step=0 above
    wait_for_phone "$log"
    choose_passcode
    for key in "${PICK_TAPS[@]}"; do
        step=$((step + 1))
        tap "$key"
        above=$BYTES_ABOVE_APP
        [ "$key" != "$HOME_STRIP" ] || above=$BYTES_ABOVE_ICONS
        shows "target/pick-step-$step.ppm" "$above"
    done
    shows "$PICKER_PICTURE"
    tap "$FIRST_CONTACT"
    shows "$PICKED_PICTURE"
    for key in "${ASK_AGAIN[@]}"; do
        tap "$key"
        sleep "$SECONDS_TO_SETTLE"
    done
    shows "$PICKER_PICTURE"
    tap "$HOME_STRIP"
    sleep "$SECONDS_TO_SETTLE"
    tap "$MESSAGES_APP"
    shows "$LEFT_PICTURE"
    echo '{"execute":"quit"}'
}

pick_test() {
    local log=target/pick-test.log
    say 'Picking a contact for another app'
    draw_pick_steps
    run_phone "$log" pick_contact
    ! grep 'never saw\|PANIC\|stopped \(home\|shell\|keeper\|store\)\|app [0-9]* stopped' "$log" ||
        die "picking a contact went wrong, see $log and $INSTALL_PICTURE"
    [ "$(grep -c 'app 4 is open to pick' "$log")" = 2 ] || die 'Contacts did not open to pick'
    say 'Pick test passed: Contacts opened in a place of its own, and Messages got the contact that was picked, and nothing when the person left'
}

draw_photo_steps() {
    local keys taps=(--deliver "$POSTCARD") key step=0
    keys=$(mktemp -d)
    ./app.sh --new-key "$keys/maker" >/dev/null
    ./app.sh apps/postcard --pack "$POSTCARD" --key "$keys/maker"
    rm -r "$keys"
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}"; do taps+=(--tap "$key"); done
    draw_here target/photo-step-0.ppm "${taps[@]}"
    for key in "${PHOTO_TAPS[@]}"; do
        step=$((step + 1))
        taps+=(--tap "$key")
        draw_here "target/photo-step-$step.ppm" "${taps[@]}"
    done
    draw_here target/photo-loading.ppm "${taps[@]}" --after 100
}

save_and_choose_photo() {
    local log=$1 touches=0 key step=0 above
    wait_for_phone "$log"
    choose_passcode target/photo-step-0.ppm
    for key in "${PHOTO_TAPS[@]}"; do
        step=$((step + 1))
        tap "$key"
        above=$BYTES_ABOVE_APP
        case $key in "$ANSWER_YES" | "$HOME_STRIP") above=$BYTES_ABOVE_CARD ;; esac
        shows "target/photo-step-$step.ppm" "$above"
    done
    echo '{"execute":"quit"}'
}

photo_test() {
    local log=target/photo-test.log
    say 'Saving a photo of 12 megapixels in Photos and choosing it'
    draw_photo_steps
    ! cmp -s -i "$BYTES_ABOVE_APP" target/photo-step-4.ppm target/photo-step-6.ppm ||
        die 'the chosen photo did not open on this computer'
    ! cmp -s -i "$BYTES_ABOVE_APP" target/photo-loading.ppm target/photo-step-9.ppm ||
        die 'Photos did not show the photo on this computer'
    DELIVER=$POSTCARD run_phone "$log" save_and_choose_photo
    ! grep 'never saw\|PANIC\|stopped \(home\|shell\|keeper\|store\)\|app [0-9]* stopped' "$log" ||
        die "saving or choosing a photo went wrong, see $log and $INSTALL_PICTURE"
    say 'Photo test passed: an app saved a photo of 12 megapixels in Photos, got it back when it was chosen, and Photos showed it'
}

draw_text_steps() {
    local taps=() key step=0
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}"; do taps+=(--tap "$key"); done
    for key in "${TEXT_TAPS[@]}"; do
        step=$((step + 1))
        taps+=(--tap "$key")
        draw_here "target/text-step-$step.ppm" "${taps[@]}"
    done
    for key in "$SEND" "${WORD_KEYS[@]}" "$SEND" "$HOME_STRIP"; do taps+=(--tap "$key"); done
    draw_here "$TEXT_ON_HOME_PICTURE" "${taps[@]}" --after "$MILLISECONDS_TO_ANSWER"
    draw_here "$TEXT_ON_LOCK_PICTURE" "${taps[@]}" --tap "$LOCK_BUTTON" --after "$MILLISECONDS_TO_ANSWER"
}

write_texts() {
    local log=$1 touches=0 key step=0
    wait_for_phone "$log"
    choose_passcode
    for key in "${TEXT_TAPS[@]}"; do
        step=$((step + 1))
        tap "$key"
        shows "target/text-step-$step.ppm"
    done
    tap "$SEND"
    wait_for_line 'texts: 0 waiting, 1 delivered\|PANIC' "$log"
    for key in "${WORD_KEYS[@]}"; do tap "$key"; done
    sleep "$SECONDS_TO_SETTLE"
    tap "$SEND"
    tap "$HOME_STRIP"
    shows "$HOME_PICTURE" "$BYTES_ABOVE_ICONS"
    tap "$LOCK_BUTTON"
    shows "$TEXT_ON_LOCK_PICTURE" "$BYTES_ABOVE_KEYS"
    enter "${PASSCODE[@]}"
    shows "$TEXT_ON_HOME_PICTURE" "$BYTES_ABOVE_CARD"
    wait_for_line 'texts: 0 waiting, 2 delivered\|PANIC' "$log"
    tap "$NEW_TEXT"
    sleep "$SECONDS_TO_SETTLE"
    tap "$HOME_STRIP"
    shows "$HOME_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$MESSAGES_APP"
    sleep "$SECONDS_TO_SETTLE"
    take_picture "$TEXT_PICTURE"
    echo '{"execute":"quit"}'
}

find_sent_texts() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    wait_for_line 'texts: 0 waiting, 2 delivered\|PANIC' "$log"
    echo '{"execute":"quit"}'
}

text_test() {
    local log=target/text-test.log second_log=target/text-after-restart.log
    say 'Sending texts to a number that answers'
    draw_text_steps
    create_phone
    KEEPS_PHONE=1
    rm -f "$SOUND_HEARD"
    SOUND=$SOUND_TO_FILE run_phone "$log" write_texts
    only_tone_heard_is message "$LONGEST_MESSAGE_SOUNDS" ||
        die "the sound for a new text was not heard, or something else was, listen to $SOUND_HEARD"
    run_phone "$second_log" find_sent_texts
    KEEPS_PHONE=0
    ! grep 'never saw\|PANIC\|stopped' "$log" "$second_log" || die "texting went wrong, see $log and $TEXT_PICTURE"
    grep 'texts: 1 waiting' "$log" >/dev/null || die 'no answer arrived'
    grep 'texts: 0 waiting, 2 delivered' "$log" >/dev/null || die 'Messages did not take both answers'
    grep 'texts: 0 waiting, 2 delivered' "$second_log" >/dev/null || die 'the sent texts were lost when the phone restarted'
    say 'Text test passed: two texts were sent, delivered and answered through the simulated network, a sound told of the answers, and the phone still knew them after a restart'
}

remove_installed_app() {
    hold "$INSTALLED_APP"
    tap "$REMOVE_IN_MENU"
    sleep "$SECONDS_TO_SETTLE"
    tap "$YES_REMOVE"
    shows "$HOME_PICTURE" "$BYTES_ABOVE_CARD"
}

refuse_stolen() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    shows "$STOLEN_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$OK_STOLEN"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$INSTALLED_APP"
    shows "$USED_TALLY_PICTURE"
    echo '{"execute":"quit"}'
}

update() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    shows "$UPDATE_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$ANSWER_UPDATE"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$INSTALLED_APP"
    shows "$UPDATED_TALLY_PICTURE"
    tap "$HOME_STRIP"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    echo '{"execute":"quit"}'
}

use_after_restart_and_remove() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$INSTALLED_APP"
    shows "$UPDATED_TALLY_PICTURE"
    tap "$HOME_STRIP"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    remove_installed_app
    echo '{"execute":"quit"}'
}

install_again() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    shows "$OFFERED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$ANSWER_YES"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$FIRST_APP"
    wait_for_line 'app 1 is open\|app 1 stopped\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$HOME_STRIP"
    shows "$INSTALLED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$INSTALLED_APP"
    shows "$NEW_TALLY_PICTURE"
    echo '{"execute":"quit"}'
}

refuse_damaged() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    shows "$REFUSED_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$OK_REFUSED"
    shows "$HOME_PICTURE" "$BYTES_ABOVE_CARD"
    echo '{"execute":"quit"}'
}

open_cut_off() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    shows "$OFFERED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$ANSWER_YES"
    shows "$INSTALLED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$INSTALLED_APP"
    wait_for_line 'app 1002 is open\|app 1002 stopped\|PANIC' "$log"
    shows "$STOPPED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$OK_STOPPED"
    shows "$INSTALLED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
    remove_installed_app
    echo '{"execute":"quit"}'
}

install_test() {
    local log=target/install-test.log part step package
    say 'Installing, using and removing apps that are not built in'
    prepare_packages
    create_phone
    KEEPS_PHONE=1
    : >"$log"
    for step in "install_and_use $TALLY" "refuse_stolen $STOLEN_TALLY" \
        "update $NEWER_TALLY" use_after_restart_and_remove \
        "refuse_damaged $DAMAGED_TALLY" "open_cut_off $CUT_OFF_DOLLY" "install_again $TALLY"; do
        read -r part package <<<"$step"
        echo "-- $part" >>"$log"
        DELIVER=$package run_phone "target/$part.log" "$part" >>"$log"
    done
    KEEPS_PHONE=0
    ! grep 'never saw\|PANIC\|stopped \(home\|shell\|keeper\|store\)\|app 0 stopped' "$log" ||
        die "installing or removing an app went wrong, see $log and $INSTALL_PICTURE"
    [ "$(grep -o 'app 100[0-9] [a-z]*' "$log" | uniq | tr '\n' ' ')" = \
        'app 1001 is app 1002 stopped app 1003 is ' ] ||
        die "an app got the wrong number, or a broken one opened, see $log"
    say 'Install test passed: a delivered app was installed, kept its data after a restart and an update, took no update from another maker, and was removed; installed again it got a new number and no old data; a damaged file was refused, and an app that was cut off stopped alone and could be removed'
}

meet_intruders() {
    local log=$1 touches=0 icon attack=0
    wait_for_phone "$log"
    choose_passcode
    wait_for_home "$APP_PICTURE"
    for icon in "${INTRUDERS[@]}"; do
        attack=$((attack + 1))
        tap "$icon"
        wait_for_line "intruder $attack is open\|PANIC" "$log"
        [ "$attack" != 1 ] || wait_for_line 'intruder ignores the shell\|PANIC' "$log"
        sleep "$SECONDS_TO_SETTLE"
        tap "$HOME_STRIP"
        sleep "$SECONDS_TO_SETTLE"
    done
    wait_for_line 'stopped app .*supervisor\|PANIC' "$log"
    echo '{"execute":"quit"}'
}

change_settings() {
    local log=$1 touches=0
    wait_for_phone "$log"
    choose_passcode
    tap "$SETTINGS_APP"
    wait_for_line 'app 9 is open\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$DARK_COLORS"
    sleep "$SECONDS_TO_SETTLE"
    tap "$VIETNAMESE"
    shows "$CHANGED_SETTINGS_PICTURE"
    tap "$HOME_STRIP"
    shows "$CHANGED_HOME_PICTURE" "$BYTES_ABOVE_ICONS"
    echo '{"execute":"quit"}'
}

find_settings_again() {
    local log=$1 touches=0
    wait_for_phone "$log"
    enter "${PASSCODE[@]}"
    shows "$CHANGED_HOME_PICTURE" "$BYTES_ABOVE_ICONS"
    tap "$SETTINGS_APP"
    shows "$CHANGED_SETTINGS_PICTURE"
    tap "$INTERNET_IN_SETTINGS"
    shows "$ADDRESS_PICTURE"
    echo '{"execute":"quit"}'
}

settings_test() {
    local log=target/settings-test.log second_log=target/settings-after-restart.log taps=() key
    draw_expected
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}" "$SETTINGS_APP" "$DARK_COLORS" "$VIETNAMESE"; do
        taps+=(--tap "$key")
    done
    draw_here "$CHANGED_SETTINGS_PICTURE" "${taps[@]}"
    draw_here "$ADDRESS_PICTURE" "${taps[@]}" --tap "$INTERNET_IN_SETTINGS"
    draw_here "$CHANGED_HOME_PICTURE" "${taps[@]}" --tap "$HOME_STRIP"
    ! cmp -s -i "$BYTES_ABOVE_ICONS" "$CHANGED_HOME_PICTURE" "$HOME_PICTURE" || die 'the settings changed nothing on this computer'
    create_phone
    KEEPS_PHONE=1
    run_phone "$log" change_settings
    run_phone "$second_log" find_settings_again
    KEEPS_PHONE=0
    ! grep 'never saw\|PANIC\|stopped \(home\|shell\|keeper\|store\)\|app [0-9]* stopped' "$log" "$second_log" ||
        die "the settings went wrong, see $log, $second_log and $INSTALL_PICTURE"
    say 'Settings test passed: dark colors and Vietnamese changed Settings and the home screen at once, and were there after a restart, and Settings showed the address that the network gave the phone'
}

place_widget() {
    local log=$1 touches=0
    wait_for_phone "$log"
    choose_passcode
    tap "$CALENDAR_APP"
    wait_for_line 'app 5 is open\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$HOME_STRIP"
    shows "$HOME_PICTURE" "$BYTES_ABOVE_ICONS"
    tap "$OTHER_PAGE"
    sleep "$SECONDS_TO_SETTLE"
    tap "$ADD_WIDGET"
    shows "$OFFERED_WIDGET_PICTURE"
    tap "$SMALL_WIDGET"
    shows "$WIDGET_PICTURE"
    echo '{"execute":"quit"}'
}

open_widget_after_restart() {
    local log=$1 touches=0
    wait_for_phone "$log"
    shows "$LOCKED_PICTURE" "$BYTES_ABOVE_KEYS"
    tap "$OTHER_PAGE"
    tap "$FIRST_WIDGET"
    shows "$LOCKED_PICTURE" "$BYTES_ABOVE_KEYS"
    enter "${PASSCODE[@]}"
    shows "$HOME_PICTURE" "$BYTES_ABOVE_ICONS"
    tap "$OTHER_PAGE"
    shows "$WIDGET_PICTURE"
    press_button
    shows "$BLACK_PICTURE" "$BYTES_OF_HEADER"
    press_button
    shows "$LOCKED_PICTURE" "$BYTES_ABOVE_RINGING"
    ! grep 'app 5 is open' "$log" >/dev/null || echo 'never saw the widget wait for a touch' >>"$log"
    enter "${PASSCODE[@]}"
    shows "$WIDGET_PICTURE"
    tap "$FIRST_WIDGET"
    wait_for_line 'app 5 is open\|PANIC' "$log"
    echo '{"execute":"quit"}'
}

widget_test() {
    local log=target/widget-test.log second_log=target/widget-after-restart.log taps=() key
    draw_expected
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}" "$CALENDAR_APP" "$HOME_STRIP" "$OTHER_PAGE" "$ADD_WIDGET"; do
        taps+=(--tap "$key")
    done
    draw_here "$OFFERED_WIDGET_PICTURE" "${taps[@]}"
    draw_here "$WIDGET_PICTURE" "${taps[@]}" --tap "$SMALL_WIDGET"
    create_phone
    KEEPS_PHONE=1
    run_phone "$log" place_widget
    run_phone "$second_log" open_widget_after_restart
    KEEPS_PHONE=0
    ! grep 'never saw\|PANIC\|stopped \(home\|shell\|keeper\|store\)\|app [0-9]* stopped' "$log" "$second_log" ||
        die "a widget went wrong, see $log, $second_log and $INSTALL_PICTURE"
    grep 'app 5 is open' "$second_log" >/dev/null || die "the widget did not open its app, see $second_log"
    say 'Widget test passed: a widget of Calendar was placed, was there after a restart and did not show while the phone was locked, and a tap on it opened Calendar'
}

entries_into_kernel() { grep -ac '^Taking exception ' "$1" || true; }

set_timer_and_lock() {
    local log=$1 touches=0 key
    wait_for_phone "$log"
    choose_passcode
    tap "$CLOCK_APP"
    wait_for_line 'app 2 is open\|PANIC' "$log"
    for key in "${SET_TIMER[@]}" "$HOME_STRIP" "$LOCK_BUTTON"; do
        sleep "$SECONDS_TO_SETTLE"
        tap "$key"
    done
    shows "$LOCKED_PICTURE" "$BYTES_BELOW_CARD"
    ! cmp -s -i "$BYTES_ABOVE_RINGING" "$INSTALL_PICTURE" "$LOCKED_PICTURE" || echo 'never saw the card of the timer' >>"$log"
    sleep "$SECONDS_BEFORE_ALARM"
    shows "$BLACK_PICTURE" "$BYTES_OF_HEADER"
    shows "$RINGING_PICTURE" "$BYTES_ABOVE_RINGING"
    sleep "$SECONDS_LOUD"
    press_button
    sleep "$SECONDS_MUTED"
    shows "$RINGING_PICTURE" "$BYTES_ABOVE_RINGING"
    tap "$STOP_ALARM"
    shows "$LOCKED_PICTURE" "$BYTES_BELOW_CARD"
    echo '{"execute":"quit"}'
}

set_timer_and_turn_off() {
    local log=$1 touches=0 key
    wait_for_phone "$log"
    choose_passcode
    tap "$CLOCK_APP"
    wait_for_line 'app 2 is open\|PANIC' "$log"
    for key in "${SET_TIMER[@]}"; do
        sleep "$SECONDS_TO_SETTLE"
        tap "$key"
    done
    sleep "$SECONDS_TO_SETTLE"
    echo '{"execute":"quit"}'
}

ring_before_passcode() {
    local log=$1 touches=0
    wait_for_phone "$log"
    shows "$LOCKED_PICTURE" "$BYTES_ABOVE_RINGING"
    sleep "$SECONDS_BEFORE_ALARM"
    shows "$RINGING_PICTURE" "$BYTES_ABOVE_RINGING"
    tap "$STOP_ALARM"
    shows "$LOCKED_PICTURE" "$BYTES_ABOVE_RINGING"
    echo '{"execute":"quit"}'
}

stay_silent() {
    local log=$1 touches=0
    wait_for_phone "$log"
    sleep "$SECONDS_TO_SETTLE"
    shows "$LOCKED_PICTURE" "$BYTES_ABOVE_RINGING"
    echo '{"execute":"quit"}'
}

restart_before_alarm() {
    local part log=target/alarm-after-restart.log
    say 'A timer that ends after a restart'
    create_phone
    KEEPS_PHONE=1
    : >"$log"
    for part in set_timer_and_turn_off ring_before_passcode stay_silent; do
        run_phone "target/$part.log" "$part" >>"$log"
    done
    KEEPS_PHONE=0
    ! grep 'never saw\|PANIC\|stopped\|not saved' "$log" || die "the timer went wrong after a restart, see $log and $INSTALL_PICTURE"
}

alarm_test() {
    ring_on_phone target/alarm-test.log speaker
    restart_before_alarm
    say 'Alarm test passed: a timer of one minute showed a card on the lock screen, left the locked phone dark for its first 45 seconds, then lit the lock screen and was heard until the button muted it, stayed on the screen, and was stopped there; another rang at its time after a restart, before the passcode, and once stopped it did not ring after the next restart'
}

speaker_test() {
    local log=target/speaker-test.log
    build_with_app crash
    draw_expected
    ring_on_phone "$log" store
    [ "$(grep -c 'stopped speaker' "$log")" = 1 ] || die "the sound driver did not crash exactly once, see $log"
    say 'Speaker test passed: the sound driver crashed at the start of an alarm, was started again, and the alarm was heard'
}

ring_on_phone() {
    local log=$1 must_run=$2 taps=() key
    say 'A timer that ends while the phone is locked'
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}" "$CLOCK_APP" "${SET_TIMER[@]}" "$HOME_STRIP" "$LOCK_BUTTON"; do
        taps+=(--tap "$key")
    done
    draw_here "$RINGING_PICTURE" "${taps[@]}" --after $((ALARM_SECONDS * 1000 + 1000))
    ! cmp -s -i "$BYTES_ABOVE_RINGING" "$RINGING_PICTURE" "$LOCKED_PICTURE" || die 'the timer did not ring on this computer'
    rm -f "$SOUND_HEARD"
    SOUND=$SOUND_TO_FILE run_phone "$log" set_timer_and_lock
    ! grep 'never saw\|PANIC\|stopped \(home\|shell\|keeper\|store\|'"$must_run"'\)\|app [0-9]* stopped\|refused' "$log" ||
        die "the timer went wrong, see $log and $INSTALL_PICTURE"
    only_tone_heard_is alarm "$SECONDS_MUTED" ||
        die "the alarm was not heard until the button muted it, listen to $SOUND_HEARD"
}

idle_test() {
    local log=target/idle-test.log record=target/idle-exceptions.log pid before entries
    : >"$log"
    : >"$record"
    (emulate -device virtio-multitouch-device -monitor none -serial "file:$log" \
        -rtc base="$TEST_DATE" -d int -D "$record") >/dev/null 2>&1 </dev/null &
    pid=$!
    trap 'kill -9 "$pid" 2>/dev/null || true' EXIT
    wait_for_line 'app 0 is open\|app 0 stopped\|PANIC' "$log"
    sleep "$SECONDS_TO_JOIN_NETWORK"
    before=$(entries_into_kernel "$record")
    [ "$before" -gt 0 ] || die 'nothing was recorded while the phone started'
    sleep "$IDLE_SECONDS"
    entries=$(($(entries_into_kernel "$record") - before))
    kill -0 "$pid" 2>/dev/null || die 'the emulator stopped while the phone was idle'
    kill -9 "$pid"
    wait "$pid" 2>/dev/null || true
    trap - EXIT
    [ "$entries" -le "$MOST_IDLE_KERNEL_ENTRIES" ] ||
        die "programs on the idle phone entered the kernel $entries times in $IDLE_SECONDS seconds, see $record"
    say "Idle test passed: with the home screen open, programs entered the kernel $entries times in $IDLE_SECONDS seconds"
}

use_dark_phone() {
    local log=$1 touches=0 before picture
    wait_for_phone "$log"
    choose_passcode
    wait_for_home "$DARK_PICTURE"
    tap "$FIRST_APP"
    wait_for_line 'app 1 is open\|app 1 stopped\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    press_button
    wait_for_picture "$DARK_PICTURE" "$BLACK_PICTURE" "$BYTES_OF_HEADER"
    tap "${PASSCODE[0]}"
    sleep "$SECONDS_TO_FREEZE"
    before=$(entries_into_kernel "$DARK_RECORD")
    sleep "$IDLE_SECONDS"
    echo $(($(entries_into_kernel "$DARK_RECORD") - before)) >"$DARK_ENTRIES"
    press_button
    for picture in $(seq 20); do
        take_picture "$WAKING_PICTURES-$picture.ppm"
        sleep 0.05
    done
    wait_for_lock "$DARK_PICTURE" "$LOCKED_PICTURE"
    enter "${PASSCODE[@]}"
    wait_for_picture "$DARK_PICTURE" "$NEW_APP_PICTURE"
    sleep "$SECONDS_STILL_LIT"
    take_picture "$STILL_LIT_PICTURE"
    wait_for_picture "$DARK_PICTURE" "$BLACK_PICTURE" "$BYTES_OF_HEADER"
    echo '{"execute":"quit"}'
}

has_only_lit_part_of() {
    { cmp -l -i "$BYTES_ABOVE_KEYS" "$1" "$2" || true; } | awk '$2 != 0 { exit 1 }'
}

dark_test() {
    local log=target/dark-test.log entries picture
    rm -f "$DARK_PICTURE" "$STILL_LIT_PICTURE" "$WAKING_PICTURES"-*.ppm "$DARK_ENTRIES"
    : >"$DARK_RECORD"
    draw_expected
    run_phone "$log" use_dark_phone -d int -D "$DARK_RECORD"
    ! grep 'stopped' "$log" || die 'a part of the phone stopped while the screen was dark'
    entries=$(cat "$DARK_ENTRIES")
    [ "$entries" -le "$MOST_IDLE_KERNEL_ENTRIES" ] ||
        die "programs on the dark phone entered the kernel $entries times in $IDLE_SECONDS seconds, see $DARK_RECORD"
    for picture in "$WAKING_PICTURES"-*.ppm; do
        has_only_lit_part_of "$picture" "$LOCKED_PICTURE" ||
            die "the screen showed something other than the lock while it lit up, see $picture"
    done
    cmp -i "$BYTES_ABOVE_APP" "$STILL_LIT_PICTURE" "$NEW_APP_PICTURE" ||
        die "the phone did not go back to its app, or went dark too soon, see $STILL_LIT_PICTURE"
    cmp "$DARK_PICTURE" "$BLACK_PICTURE" || die 'the screen stayed lit although nobody touched it'
    say "Dark screen test passed: the button and waiting both turn the screen off and lock the phone, a touch in the dark does nothing, the button lights up only the lock, the passcode leads back to the app that was open, and programs entered the kernel $entries times in $IDLE_SECONDS dark seconds"
}

intruder_test() {
    local log=target/intruder-test.log
    build_with_app intruder
    draw_expected
    run_phone "$log" meet_intruders
    ! grep 'FAILED\|PANIC\|stopped home\|stopped shell' "$log" >/dev/null || die 'an intruder got through'
    [ "$(grep -c 'intruder [1-6] is open' "$log")" = 6 ] || die 'the home screen did not open every intruder'
    [ "$(grep -c 'stopped app .*data access' "$log")" = 5 ] || die 'the kernel did not stop every spy'
    [ "$(grep -c 'stopped app .*supervisor' "$log")" = 1 ] || die 'the shell did not stop the app that ignores it'
    say 'Intruder test passed: an app that only asks for more and 5 spies were stopped, and the home screen opened the next one each time'
}

wait_for_count() {
    for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 10))); do
        [ "$(grep -c "$2" "$3")" -lt "$1" ] || return 0
        sleep 0.1
    done
    echo "never saw $1 lines with $2" >>"$3"
}

open_fifth_app() {
    touches=$((touches + 1))
    touch_screen "$(finger 0 begin "$touches" $((180 * 32768 / 360)) $((630 * 32768 / 640)))"
    sleep "$SECONDS_BETWEEN_TAPS"
    touch_screen "$(finger 0 update "$touches" $((180 * 32768 / 360)) $((300 * 32768 / 640)))"
    sleep "$SECONDS_BETWEEN_TAPS"
    lift_finger 0
    sleep "$SECONDS_TO_SETTLE"
    tap "$FIFTH_CARD"
    sleep "$SECONDS_TO_SETTLE"
}

meet_raiders() {
    local log=$1 touches=0 icon number=0
    wait_for_phone "$log"
    choose_passcode
    wait_for_home "$APP_PICTURE"
    for icon in "${INTRUDERS[@]}"; do
        number=$((number + 1))
        tap "$icon"
        wait_for_count "$number" 'raider .* is open' "$log"
        sleep "$SECONDS_TO_SETTLE"
        tap "$HOME_STRIP"
        sleep "$SECONDS_TO_SETTLE"
    done
    for _ in "${INTRUDERS[@]}"; do
        open_fifth_app
        tap "$ANSWER_ALLOW"
        sleep "$SECONDS_TO_SETTLE"
        tap "$ANSWER_ALLOW"
        sleep "$SECONDS_TO_RAID"
        tap "$HOME_STRIP"
        sleep "$SECONDS_TO_SETTLE"
    done
    wait_for_count 1 'raider .* sent' "$log"
    sleep "$SECONDS_TO_FREEZE"
    number=$(grep -c 'raider .* sent' "$log" || true)
    sleep "$SECONDS_TO_RAID"
    [ "$(grep -c 'raider .* sent' "$log")" = "$number" ] || echo 'never saw the raiders freeze' >>"$log"
    number=$(grep -c '^texts: ' "$log" || true)
    press_button
    wait_for_count $((number + 1)) '^texts: ' "$log"
    wait_for_picture "$APP_PICTURE" "$BLACK_PICTURE" "$BYTES_OF_HEADER"
    press_button
    wait_for_lock "$APP_PICTURE" "$LOCKED_PICTURE"
    enter "${PASSCODE[@]}"
    wait_for_count $((number + 2)) '^texts: ' "$log"
    echo 'the phone opened with its passcode again' >>"$log"
    echo '{"execute":"quit"}'
}

meet_turncoats() {
    local log=$1 touches=0 name
    wait_for_phone "$log"
    choose_passcode
    wait_for_home "$APP_PICTURE"
    tap "$FIRST_APP"
    wait_for_picture "$APP_PICTURE" "$NEW_APP_PICTURE"
    for name in modem texts webbox '\(netbox\|tlsbox\)'; do
        for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 4))); do
            ! grep "stopped $name .*finished\|PANIC" "$log" >/dev/null || break
            tap "$STATUS_BAR"
            sleep 1
        done
    done
    for _ in $(seq "$APP_TAPS"); do tap "$BUTTON"; done
    wait_for_picture "$APP_PICTURE" "$EXPECTED_APP_PICTURE"
    press_button
    wait_for_picture "$APP_PICTURE" "$BLACK_PICTURE" "$BYTES_OF_HEADER"
    press_button
    for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 5))); do
        take_picture "$APP_PICTURE"
        sleep 0.2
        cmp -s -i "$BYTES_OF_HEADER" "$APP_PICTURE" "$BLACK_PICTURE" || break
    done
    sleep "$SECONDS_TO_SETTLE"
    enter "${PASSCODE[@]}"
    wait_for_picture "$APP_PICTURE" "$EXPECTED_APP_PICTURE"
    echo '{"execute":"quit"}'
}

turncoat_test() {
    local log=target/turncoat-test.log name
    build_with_app turncoat
    draw_expected
    run_phone "$log" meet_turncoats
    ! grep 'PANIC' "$log" || die "the kernel stopped while hostile services ran, see $log"
    ! grep 'stopped' "$log" | grep -v 'stopped \(modem\|texts\|netbox\|tlsbox\|webbox\|network\) ' ||
        die "a service that was taken over harmed another part of the phone, see $log"
    for name in modem texts webbox '\(netbox\|tlsbox\)'; do
        grep "stopped $name .*finished" "$log" >/dev/null || die "no hostile $name finished its attacks, see $log"
    done
    cmp -i "$BYTES_ABOVE_APP" "$APP_PICTURE" "$EXPECTED_APP_PICTURE" ||
        die "the open app did not come back after the attack, see $APP_PICTURE"
    say 'Takeover test passed: with hostile programs in place of the modem, text, network, encryption and web page services, the open app went on, and the phone locked and opened again'
}

rogue_test() {
    local log=target/rogue-test.log name
    build_with_app rogue
    say 'Texting while the drivers of the network card and the speaker are silent or hostile'
    draw_text_steps
    run_phone "$log" write_texts
    ! grep 'PANIC' "$log" || die "the kernel stopped while a driver was hostile, see $log"
    ! grep 'stopped' "$log" | grep -v 'stopped \(netbox\|tlsbox\|network\|speaker\) ' ||
        die "a hostile driver harmed another part of the phone, see $log"
    for name in 'speaker .*by its supervisor' 'netbox .*finished' 'network .*by its supervisor' 'network .*finished'; do
        grep "stopped $name" "$log" >/dev/null || die "the drivers were not silent and then hostile ($name), see $log"
    done
    grep 'texts: 0 waiting, 2 delivered' "$log" >/dev/null || die "a hostile driver kept the phone from texting, see $log"
    say 'Rogue driver test passed: the drivers of the speaker and the network card were silent or answered at random, and the phone sent and showed texts all the same'
}

raider_test() {
    local log=target/raider-test.log
    build_with_app raider
    draw_expected
    run_phone "$log" meet_raiders
    ! grep 'FAILED\|PANIC\|stopped [^aw]\|stopped webbox .*finished' "$log" ||
        die "an app that sends random messages harmed another part of the phone, see $log"
    [ "$(grep -c 'raider .* attacks' "$log")" -ge 5 ] || die 'the running apps could not be opened one after the other'
    ! grep 'never saw' "$log" || die 'the phone did not go on as it should during or after the attack'
    grep 'a raider may use the internet' "$log" >/dev/null || die 'no raider was allowed to use the internet'
    grep 'opened with its passcode again' "$log" >/dev/null || die 'the phone did not lock and open again after the attack'
    say 'Raider test passed: apps that fill what they share with random bytes and send random messages to every service harmed nobody, and stopped using the processor soon after the person left them'
}

meet_hoarders() {
    local log=$1 touches=0 number
    wait_for_phone "$log"
    choose_passcode
    wait_for_home "$APP_PICTURE"
    for number in 1 2 3 4; do
        tap "${INTRUDERS[number - 1]}"
        wait_for_line "hoarder $number .* MiB\|PANIC" "$log"
        tap "$HOME_STRIP"
        sleep "$SECONDS_TO_SETTLE"
    done
    echo '{"execute":"quit"}'
}

use_phone_after_mutiny() {
    local log=$1 touches=0 name
    wait_for_phone "$log"
    for name in display touch button disk; do
        wait_for_line "stopped $name .*finished\|PANIC" "$log"
    done
    sleep "$LONGEST_PAUSE_OF_A_DRIVER"
    take_picture "$APP_PICTURE"
    sleep "$SECONDS_TO_SETTLE"
    ! cmp -s -i "$BYTES_OF_HEADER" "$APP_PICTURE" "$BLACK_PICTURE" || press_button
    choose_passcode
    tap "$FIRST_APP"
    wait_for_picture "$APP_PICTURE" "$NEW_APP_PICTURE"
    for _ in $(seq "$APP_TAPS"); do tap "$BUTTON"; done
    wait_for_picture "$APP_PICTURE" "$EXPECTED_APP_PICTURE"
    press_button
    wait_for_picture "$APP_PICTURE" "$BLACK_PICTURE" "$BYTES_OF_HEADER"
    press_button
    wait_for_lock "$APP_PICTURE" "$LOCKED_PICTURE"
    enter "${PASSCODE[@]}"
    wait_for_picture "$APP_PICTURE" "$EXPECTED_APP_PICTURE"
    echo '{"execute":"quit"}'
}

mutiny_test() {
    local log=target/mutiny-test.log name
    build_with_app mutiny
    draw_expected
    say 'Using the phone after its display, touch, button and disk drivers were silent and hostile'
    run_phone "$log" use_phone_after_mutiny
    ! grep 'PANIC' "$log" || die "the kernel stopped while a driver was hostile, see $log"
    ! grep 'stopped' "$log" | grep -v 'stopped \(display\|touch\|button\|disk\) ' ||
        die "a hostile driver stopped another part of the phone, see $log"
    for name in display touch button disk; do
        grep "stopped $name .*by its supervisor" "$log" >/dev/null || die "nobody noticed that the $name driver was silent, see $log"
        grep "stopped $name .*finished" "$log" >/dev/null || die "the $name driver was not hostile, see $log"
    done
    cmp -i "$BYTES_ABOVE_APP" "$APP_PICTURE" "$EXPECTED_APP_PICTURE" ||
        die "the phone did not recover from its drivers, see $APP_PICTURE"
    say 'Mutiny test passed: the display, touch, button and disk drivers were silent and then answered at random, nothing else stopped, and with its own drivers back the phone took a passcode, opened an app, went dark and opened again'
}

hoarder_test() {
    local log=target/hoarder-test.log
    build_with_app hoarder
    draw_expected
    run_phone "$log" meet_hoarders
    ! grep 'FAILED\|PANIC\|stopped [^a]' "$log" >/dev/null || die 'an app that takes much memory harmed another part of the phone'
    [ "$(grep -c 'hoarder [1-4] holds 50 MiB' "$log")" = 4 ] || die 'an app in front did not get the memory it asked for'
    [ "$(grep -c 'stopped app .*supervisor' "$log")" = 2 ] || die 'the shell did not close exactly the two oldest apps'
    say 'Memory test passed: four apps one after another each got 50 MiB, and the shell closed the two oldest to make room'
}

app_test() {
    local log=target/app-test.log second_log=target/app-after-restart.log
    local guess_log=target/app-guesses.log last_log=target/app-after-guesses.log
    rm -f "$APP_PICTURE" "$APP_PICTURE_AFTER_RESTART" "$EXPECTED_APP_PICTURE" \
        "$GUESSES_PICTURE" "$GUESSES_PICTURE_AFTER_RESTART"
    draw_expected
    create_phone
    KEEPS_PHONE=1
    run_phone "$log" use_phone
    run_phone "$second_log" use_phone_again
    run_phone "$guess_log" guess_too_often
    run_phone "$last_log" guess_after_restart
    KEEPS_PHONE=0
    ! grep 'stopped' "$log" "$second_log" "$guess_log" "$last_log" || die 'a part of the phone stopped'
    ! grep 'counted as working before' "$log" || die 'the system counted as working before its storage was open'
    copy_is_marked_as_working 1 || die 'the system did not count as working after its storage was open'
    grep 'copy 1 of the system .* on trial' "$log" >/dev/null || die "the first start of the system was not a trial, see $log"
    ! grep 'on trial' "$second_log" || die "a system that works was on trial again, see $second_log"
    [ "$(grep -c 'app [012] is open' "$log")" = 3 ] || die 'the home screen and two apps did not open once each'
    cmp -i "$BYTES_ABOVE_APP" "$APP_PICTURE" "$EXPECTED_APP_PICTURE" ||
        die "the phone and this computer draw the app differently, see $APP_PICTURE and $EXPECTED_APP_PICTURE"
    [ "$(sed -n '/the passcode was typed/,$p' "$second_log" | grep -c 'is open')" = 2 ] ||
        die 'an app opened before the right passcode was typed'
    cmp -i "$BYTES_ABOVE_APP" "$APP_PICTURE_AFTER_RESTART" "$EXPECTED_APP_PICTURE" ||
        die "the app lost what it saved when the phone restarted, see $APP_PICTURE_AFTER_RESTART"
    cmp -i "$BYTES_ABOVE_KEYS" "$GUESSES_PICTURE" "$WAITING_PICTURE" ||
        die "wrong passcodes did not lead to an empty screen with a wait, see $GUESSES_PICTURE"
    cmp -i "$BYTES_ABOVE_KEYS" "$GUESSES_PICTURE_AFTER_RESTART" "$WAITING_PICTURE" ||
        die "a restart ended or changed the wait after wrong passcodes, see $GUESSES_PICTURE_AFTER_RESTART"
    ! grep 'app 1 is open' "$guess_log" "$last_log" || die 'an app opened during the wait after wrong passcodes'
    say "App test passed: a restart did not end the wait after wrong passcodes, and the first app kept its $APP_TAPS taps while another was open, while the phone was locked and after a restart, and the screen below the clock matches the picture drawn on this computer"
}

last_save() {
    sed -n "s/^$2 save \([0-9]*\)"$'\r'"\$/\1/p" "$1" | tail -n 1
}

kill_while_saving() {
    local log=$1 saves=$2 pid
    : >"$log"
    (emulate -monitor none -serial stdio) >"$log" 2>&1 </dev/null &
    pid=$!
    for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 50))); do
        [ "$(grep -c 'finished save' "$log")" -lt "$saves" ] || break
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.02
    done
    kill -9 "$pid" 2>/dev/null || die "the emulator stopped before it was killed, see $log"
    wait "$pid" 2>/dev/null || true
    [ "$(grep -c 'finished save' "$log")" -ge "$saves" ] || { cat "$log"; die 'nothing was being saved'; }
    ! grep 'FAILED' "$log" || die "a storage check failed, see $log"
}

found_every_finished_save() {
    local finished found
    finished=$(last_save "$1" finished)
    found=$(last_save "$2" found)
    [ "$found" = "$finished" ] || [ "$found" = $((finished + 1)) ] ||
        die "save $finished had finished, but after the restart the last one is $found"
}

storage_test() {
    local before=target/storage-0.log log number saves
    create_phone
    KEEPS_PHONE=1
    boot_logged "$before"
    grep -v 'finished save' "$before"
    for number in $(seq "$STORE_KILLS"); do
        log=target/storage-$number.log
        saves=$((RANDOM % MOST_SAVES_BEFORE_KILL + 1))
        say "Starting again and killing the emulator after $saves saves"
        kill_while_saving "$log" "$saves"
        found_every_finished_save "$before" "$log"
        before=$log
    done
    log=target/storage-last.log
    boot_logged "$log"
    grep -v 'finished save' "$log"
    found_every_finished_save "$before" "$log"
    ! grep -a "$SAVED_TEXT" "$DISK" >/dev/null || die 'saved text is readable on the disk'
    KEEPS_PHONE=0
    say "Storage test passed: $STORE_KILLS kills while saving lost no finished save"
}

internet_test() {
    local log=target/internet.log
    NETWORK='user,restrict=on,ipv6=off,guestfwd=tcp:10.0.2.100:7-cmd:cat'
    boot_logged "$log"
    NETWORK=
    cat "$log"
    strangers_test
    say "Internet test passed: the phone exchanged bytes with the network of the emulator, which is another program, and found its server among false packets"
}

strangers_test() {
    local log=target/internet-strangers.log sent=target/internet-sent.log folder strangers pid ended last status=0
    folder=$(mktemp -d)
    rustup run "$RUST_VERSION" cargo build --quiet --release --locked --target host-tuple --target-dir "$HOST_BUILD" \
        --package choscormobile-internet --example strangers
    strangers=$(find "$HOST_BUILD" -path '*/release/examples/strangers' -type f | head -n 1)
    "$strangers" "$folder/network" "$folder/phone" "$sent" &
    pid=$!
    NETWORK="dgram,local.type=unix,local.path=$folder/phone,remote.type=unix,remote.path=$folder/network"
    (boot_logged "$log") || status=$?
    ended=$("$strangers" now)
    NETWORK=
    kill "$pid" 2>/dev/null || status=1
    wait "$pid" 2>/dev/null || true
    rm -rf "$folder"
    cat "$log"
    [ "$status" = 0 ] || die "the phone or the network of strangers stopped, see $log"
    last=$(tail -n 1 "$sent")
    [ $((ended - last)) -ge "$MILLISECONDS_OF_SILENCE" ] ||
        die "the phone still sent something $((ended - last)) ms before the end, while nothing was asked of it"
    say "The phone sent $(wc -l <"$sent" | tr -d ' ') packets, then nothing for the last $((ended - last)) ms"
}

sees() {
    wait_for_picture "$LONG_PICTURE" "$1" "$2"
    cmp -s -i "$2" "$LONG_PICTURE" "$1" || echo "never saw $1" >>"$log"
}

sees_an_app() {
    local _
    for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 5))); do
        mv -f "$LONG_PICTURE" "$LONG_PICTURE_BEFORE"
        take_picture "$LONG_PICTURE"
        sleep 0.3
        if cmp -s "$LONG_PICTURE" "$LONG_PICTURE_BEFORE" &&
            ! cmp -s -i "$BYTES_ABOVE_CARD" "$LONG_PICTURE" "$INSTALLED_DOLLY_PICTURE"; then
            return 0
        fi
    done
    echo 'never saw an app that stands still' >>"$log"
}

put_phone_aside() {
    echo '{"execute":"stop"}'
    printf '{"execute":"migrate","arguments":{"uri":"exec:cat >%s"}}\n' "$LONG_PHONE"
    for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 10))); do
        echo '{"execute":"query-migrate"}'
        sleep 1
        ! grep '"status": "\(completed\|failed\)"\|"error"' "$1" >/dev/null || break
    done
    echo '{"execute":"quit"}'
}

take_phone_up() {
    echo '{"execute":"qmp_capabilities"}'
    for _ in $(seq "$BOOT_TIMEOUT_SECONDS"); do
        ! grep '"event": "RESUME"' "$1" >/dev/null || break
        echo '{"execute":"cont"}'
        sleep 1
    done
}

use_phone_for_long() {
    local log=$1 touches=0 rounds=0 end app
    if [ "$LONG_PART" = 1 ]; then
        wait_for_phone "$log"
        choose_passcode "$OFFERED_DOLLY_PICTURE"
        sees "$OFFERED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
        tap "$ANSWER_YES"
    else
        rounds=$(cat "$LONG_ROUNDS")
        take_phone_up "${log%.log}-control.log"
    fi
    sees "$INSTALLED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
    end=$((SECONDS + LONG_MINUTES * 60))
    while [ "$SECONDS" -lt "$end" ] || [ "$rounds" -lt "$FEWEST_LONG_ROUNDS" ]; do
        rounds=$((rounds + 1))
        echo "round $rounds" >>"$log"
        for app in "${INTRUDERS[@]}"; do
            tap "$app"
            sees_an_app
            [ "$app" != "$FIRST_APP" ] || tap "$BUTTON"
            tap "$HOME_STRIP"
            sees "$INSTALLED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
        done
        tap "$INSTALLED_APP"
        sees "$STOPPED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
        tap "$OK_STOPPED"
        sees "$INSTALLED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
        press_button
        sees "$BLACK_PICTURE" "$BYTES_OF_HEADER"
        press_button
        sees "$LOCKED_PICTURE" "$BYTES_ABOVE_KEYS"
        enter "${PASSCODE[@]}"
        sees "$INSTALLED_DOLLY_PICTURE" "$BYTES_ABOVE_CARD"
        ! grep 'never saw\|PANIC' "$log" >/dev/null || break
    done
    echo "$rounds" >"$LONG_ROUNDS"
    if [ "$LONG_PART" != "$LONG_PARTS" ]; then
        put_phone_aside "${log%.log}-control.log"
        return
    fi
    tap "$FIRST_APP"
    sees_an_app
    take_picture "$LONG_LAST_PICTURE"
    sleep "$SECONDS_TO_SETTLE"
    echo '{"execute":"quit"}'
}

census_of_rounds() {
    tr -d '\r' <"$1" | awk '/^round / { first = 1 } /\[census\]/ && first { first = 0; print }'
}

nothing_grew() {
    census_of_rounds "$1" | awk -v warm="$ROUNDS_TO_WARM_UP" -v most="$MOST_SLOWDOWN_PERCENT" \
        -v percent="$MOST_GROWTH_PERCENT" -v pages="$MOST_PAGES_MORE" \
        -v timed="$([ "$LONG_CORES" != 1 ] || echo 1)" '
        function median(from, to,    i, j, swap, sorted) {
            for (i = from; i <= to; i++) sorted[i] = work[i]
            for (i = from; i <= to; i++) for (j = i + 1; j <= to; j++)
                if (sorted[j] < sorted[i]) { swap = sorted[i]; sorted[i] = sorted[j]; sorted[j] = swap }
            return sorted[int((from + to) / 2)]
        }
        {
            for (i = 2; i <= NF; i++) {
                split($i, field, "=")
                name = field[1]
                if (name == "busy_us") { work[NR] = field[2] - busy; busy = field[2]; continue }
                if (name ~ /(_us|moves)$/) continue
                names[name]
                value[NR, name] = field[2]
            }
        }
        END {
            middle = int((warm + NR) / 2)
            for (name in names) {
                before = after = 0
                for (round = warm + 1; round <= NR; round++)
                    if (round <= middle) { if (value[round, name] > before) before = value[round, name] }
                    else if (value[round, name] > after) after = value[round, name]
                allowed = name ~ /pages$/ ? before * (100 + percent) / 100 + pages : before
                if (after > allowed) { printf "%s grew from %d to %d\n", name, before, after; grew = 1 }
            }
            quarter = int((NR - warm) / 4)
            early = median(warm + 1, warm + quarter)
            late = median(NR - quarter + 1, NR)
            printf "work for each round: %d ms early, %d ms late\n", early / 1000, late / 1000
            if (timed && late * 100 > early * (100 + most)) { print "the phone got slower"; grew = 1 }
            exit grew
        }'
}

describe_mixed_cores() {
    local cores=$1 slow=$2
    rm -f "$PLAIN_DESCRIPTION"
    (MACHINE="$MACHINE,dumpdtb=$PLAIN_DESCRIPTION" emulate -smp "$cores" -device virtio-multitouch-device \
        -monitor none -serial null) >/dev/null 2>&1 || true
    rustup run "$RUST_VERSION" cargo run --quiet --locked --target host-tuple --target-dir "$HOST_BUILD" \
        --package choscormobile-kcore --example mixed_cores -- "$slow" <"$PLAIN_DESCRIPTION" >"$MIXED_DESCRIPTION"
}

show_work_on_cores() {
    census_of_rounds "$1" | tail -n 1 | tr ' ' '\n' | awk -F '[.=]' '
        $2 == "slow_us" { slow[$1] = $3; all += $3; all_slow += $3 }
        $2 == "fast_us" { fast[$1] = $3; all += $3 }
        $2 == "moves" { moves[$1] = $3; all_moves += $3 }
        END {
            printf "%-12s %12s %12s %10s\n", "process", "slow ms", "fast ms", "moves"
            for (name in slow) if (slow[name] + fast[name] > 1000)
                printf "%-12s %12d %12d %10d\n", name, slow[name] / 1000, fast[name] / 1000, moves[name]
            printf "%d%% of the work ran on slow cores, with %d moves between cores\n", 100 * all_slow / all, all_moves
        }'
}

measure_cores() {
    local log=target/cores-test.log LONG_MINUTES=0
    describe_mixed_cores 4 2
    say "Using the phone for $FEWEST_LONG_ROUNDS rounds on 2 slow and 2 fast cores"
    printf 'P6\n360 640\n255\n' >"$BLACK_PICTURE"
    head -c $((360 * 640 * 3)) /dev/zero >>"$BLACK_PICTURE"
    draw_expected
    prepare_packages
    MINUTES_FOR_A_PHONE=60 DELIVER=$DOLLY run_phone "$log" use_phone_for_long -smp 4 -dtb "$MIXED_DESCRIPTION" >/dev/null
    ! grep -a 'never saw\|PANIC\|stopped [^a]' "$log" || die "the phone did not keep working, see $log and $LONG_PICTURE"
    show_work_on_cores "$log"
}

long_test() {
    local log=target/long-test.log taps=() more=() key rounds
    case $LONG_MINUTES in '' | *[!0-9]*) die 'LONG_MINUTES must be a whole number' ;; esac
    case $LONG_CORES in [1-8]) ;; *) die 'LONG_CORES must be a number from 1 to 8' ;; esac
    [ "$LONG_CORES" != 1 ] || more=(-icount "$ONE_NS_PER_INSTRUCTION")
    say "Using the phone for $LONG_MINUTES minutes on $LONG_CORES cores, part $LONG_PART of $LONG_PARTS"
    if [ "$LONG_PART" = 1 ]; then
        rm -f "$LONG_ROUNDS" "$LONG_LOG" "$LONG_LAST_PICTURE"
        printf 'P6\n360 640\n255\n' >"$BLACK_PICTURE"
        head -c $((360 * 640 * 3)) /dev/zero >>"$BLACK_PICTURE"
        draw_expected
        prepare_packages
    else
        tar -xf "$LONG_STATE" || die "the phone of the part before is not in $LONG_STATE"
        more+=(-incoming "exec:cat $LONG_PHONE")
    fi
    HAS_SPEAKER=$((LONG_PARTS == 1)) KEEPS_PHONE=$((LONG_PART > 1)) MINUTES_FOR_A_PHONE=$((LONG_MINUTES + 60)) DELIVER=$DOLLY \
        run_phone "$log" use_phone_for_long -smp "$LONG_CORES" ${more[@]+"${more[@]}"} >/dev/null
    cat "$log" >>"$LONG_LOG"
    ! grep -a 'never saw\|PANIC\|stopped [^a]' "$log" || die "the phone did not keep working, see $log and $LONG_PICTURE"
    rounds=$(cat "$LONG_ROUNDS")
    [ "$(census_of_rounds "$LONG_LOG" | grep -c .)" = "$rounds" ] || die "a press of the power button was lost, see $LONG_LOG"
    if [ "$LONG_PART" != "$LONG_PARTS" ]; then
        grep '"status": "completed"' "${log%.log}-control.log" >/dev/null || die "the running phone was not put aside, see ${log%.log}-control.log"
        tar -cSf "$LONG_STATE" "$LONG_PHONE" "$LONG_LOG" "$LONG_ROUNDS" "$LOADER" "$DISK" "$FLASH" "$DOLLY" \
            "$BLACK_PICTURE" "$LOCKED_PICTURE" "$INSTALLED_DOLLY_PICTURE" "$STOPPED_DOLLY_PICTURE"
        say "The phone is put aside after $rounds rounds, still running, in $LONG_STATE"
        return
    fi
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}" "$FIRST_APP"; do taps+=(--tap "$key"); done
    for _ in $(seq "$rounds"); do taps+=(--tap "$BUTTON"); done
    draw_here "$LONG_EXPECTED_PICTURE" "${taps[@]}"
    cmp -i "$BYTES_ABOVE_APP" "$LONG_LAST_PICTURE" "$LONG_EXPECTED_PICTURE" ||
        die "the first app did not count one tap in each of $rounds rounds, see $LONG_LAST_PICTURE"
    nothing_grew "$LONG_LOG" || die "something grew or got slower over $rounds rounds, see $LONG_LOG"
    say "Long test passed: $rounds rounds of opening six apps, one that stops at once, and turning the screen off and on lost no tap and leaked nothing"
}

no_service_stopped() {
    ! grep -aE 'stopped (console|display|touch|button|speaker|disk|watcher) ' "$1" || die "a service stopped, see $1"
    ! grep -a 'data access at 0xbad00000' "$1" ||
        die "a program got memory that was not empty, lost what it wrote, or got a wrong answer about its memory, see $1"
    printf '%s' "$(grep -a 'cores :' "$1" | tr -d '\r')"
    grep -a 'storm:' "$1"
}

storm() {
    local number seed log=target/storm.log cores_log=target/storm-on-cores.log
    case $STORMS in '' | 0* | *[!0-9]*) die 'STORMS must be a whole number above 0' ;; esac
    describe_mixed_cores 4 2
    for number in $(seq "$STORMS"); do
        seed=${STORM_SEED:-$(od -An -tu4 -N4 /dev/urandom | tr -d ' ')}
        say "Storm $number of $STORMS. Repeat it with STORM_SEED=$seed ./sim.sh storm"
        BOOT_TIMEOUT_SECONDS=$STORM_TIMEOUT_SECONDS boot_logged "$log" \
            -seed "$seed" -rtc base="$TEST_DATE",clock=vm -smp 1 -icount "$ONE_NS_PER_INSTRUCTION"
        no_service_stopped "$log"
        [ "$(nanoseconds "$log" late_in_storm max)" -le "$LATEST_WAKE_IN_STORM" ] ||
            die "a more urgent process waited for a whole turn, see $log"
        BOOT_TIMEOUT_SECONDS=$STORM_TIMEOUT_SECONDS boot_logged "$cores_log" -smp 4 -seed "$seed" -rtc base="$TEST_DATE"
        no_service_stopped "$cores_log"
        BOOT_TIMEOUT_SECONDS=$STORM_TIMEOUT_SECONDS boot_logged "$cores_log" -smp 4 -seed "$seed" -rtc base="$TEST_DATE" \
            -dtb "$MIXED_DESCRIPTION"
        no_service_stopped "$cores_log"
    done
}

random_sample() { grep -a 'random sample' "$1" || die "no random sample in $1"; }

nanoseconds() {
    tr -d '\r' <"$1" | sed -n "s/^METRIC $2_ns .*$3=\([0-9]*\) .*/\1/p"
}

wakes_on_time() {
    local log=$1 busy asleep
    busy=$(nanoseconds "$log" late_while_busy max)
    asleep=$(nanoseconds "$log" late_after_sleep min)
    [ -n "$busy" ] && [ -n "$asleep" ] || return 1
    [ "$busy" -le "$LATEST_WAKE_WHILE_BUSY" ] || return 1
    [ "$(uname -s)" = Darwin ] || [ "$asleep" -le "$LATEST_WAKE_AFTER_SLEEP" ]
}

loader_says() {
    local name=$1 expected=$2 log=target/loader-test.log
    run_until_off "$log" || die "the phone did not turn off by itself after $name, see $log"
    [ "$(tr -d '\r' <"$log" | sed -n 's/^  \[loader\] //p')" = "$expected" ] ||
        die "the loader did something else after $name, see $log. Expected: $expected"
}

is_refused() {
    local name=$1 system=$2 expected=$3
    SYSTEM=$system create_flash
    loader_says "$name" "copy 1 of the system $expected"$'\n'"$NO_SECOND_COPY"$'\n'"$NOTHING_STARTED"
    ! grep -a 'ChoscorMobile' target/loader-test.log >/dev/null || die "$name was started"
}

loader_test() {
    local KEEPS_PHONE=1 FLASH=target/test-flash wrong=target/wrong-system newer=target/newer-system bytes try
    local changed='was changed, or someone else signed it' NO_SECOND_COPY='copy 2 of the system is empty'
    local NOTHING_STARTED='no copy of the system can be used, so nothing was started'
    local first_works='copy 1 of the system is signed by its maker' second_works='copy 2 of the system is signed by its maker'
    say 'Starting systems that must be refused'
    create_disk
    bytes=$(wc -c <"$SYSTEM")
    is_refused 'no system' '' 'is empty'
    tail -c +2 "$SYSTEM" >"$wrong"
    is_refused 'a system without a signature' "$wrong" 'is empty'
    head -c "$((bytes - 1))" "$SYSTEM" >"$wrong"
    [ "$(tail -c 1 "$SYSTEM" | od -An -tx1 | tr -d ' ')" != 00 ] || printf 'x' >>"$wrong"
    is_refused 'a system that lacks its last byte' "$wrong" "$changed"
    { head -c "$((bytes / 2))" "$SYSTEM"; printf 'changed'; tail -c +"$((bytes / 2 + 8))" "$SYSTEM"; } >"$wrong"
    is_refused 'a system with other bytes in the middle' "$wrong" "$changed"
    sign_with "$SYSTEM_AGE" "$SYSTEM_VERSION" target/other-secret-key target/other-public-key "$wrong"
    is_refused 'a system that someone else signed' "$wrong" "$changed"
    { head -c "$BYTES_BEFORE_LENGTH" "$SYSTEM"; printf '\1\0\340\0'; tail -c +"$((BYTES_BEFORE_LENGTH + 5))" "$SYSTEM"; } >"$wrong"
    is_refused 'a system that is larger than its room' "$wrong" 'is too large'
    sign_with "$((COUNTER_BYTES * 8 + 1))" "$SYSTEM_VERSION" "$SYSTEM_KEY" "$SYSTEM_MAKER" "$wrong"
    is_refused 'a system whose age does not fit the counter' "$wrong" "has an age that the counter can't hold"

    say 'Going back to the old system after a new one failed'
    sign_with "$((SYSTEM_AGE + 40))" "$((SYSTEM_VERSION + 1))" "$SYSTEM_KEY" "$SYSTEM_MAKER" "$newer"
    create_flash
    loader_says 'a first start' "$first_works, and is on trial"
    mark_copy_as_working 1
    loader_says 'a confirmed start' "$first_works"
    put_copy 2 "$newer"
    for try in 1 2 3; do
        loader_says "try $try of a new system" "$second_works, and is on trial"
    done
    loader_says 'three tries of a new system' "$first_works"

    say 'Refusing the old system after the new one worked'
    put_copy 2 "$newer"
    mark_copy_as_working 2
    loader_says 'a new system that works' "$second_works"
    printf 'changed' | dd of="$FLASH" bs=4096 seek=$((2 * MIB_OF_SLOT * 256 + 20)) conv=notrunc 2>/dev/null
    loader_says 'damage to the newer system' "copy 2 of the system $changed"$'\n''copy 1 of the system is older than one that worked here'$'\n'"$NOTHING_STARTED"
    sign_with "$((SYSTEM_AGE + 40))" "$SYSTEM_VERSION" "$SYSTEM_KEY" "$SYSTEM_MAKER" "$wrong"
    put_copy 1 "$wrong"
    loader_says 'damage while the other copy is new enough' "copy 2 of the system $changed"$'\n'"$first_works, and is on trial"
}

boot_test() {
    loader_test
    prepare_delivery "$MOST_DELIVERED_BYTES_IN_TEST"
    DELIVER=$DELIVERY boot_logged target/boot-test.log -smp 4 -rtc base="$TEST_DATE" -d in_asm -D "$INSTRUCTIONS_RUN"
    cat target/boot-test.log
    stale_translations_are_cleared "$INSTRUCTIONS_RUN" ||
        die 'the kernel never ran "tlbi aside1is", so a restarted process could reach old memory'
    [ "$(delivered target/boot-test.log)" = "$(expected_delivery)" ] ||
        die 'a file from this computer did not arrive whole'
    processors_test
    say 'Touching the screen and taking a picture of it'
    screen_test
    [ "$(random_sample target/boot-test.log)" != "$(random_sample target/screen-test.log)" ] ||
        die 'two boots gave the same random numbers'
    knows_the_date target/boot-test.log || die "the system does not know that it is $TEST_DATE"
    disk_kept_what_was_written || die 'the disk does not hold what the referee wrote'
    say 'Checking that deadlines are met, by counting instructions'
    prepare_delivery $((MOST_DELIVERED_BYTES_IN_TEST + 1))
    DELIVER=$DELIVERY boot_logged target/deadline-test.log -smp 1 -icount "$ONE_NS_PER_INSTRUCTION"
    [ "$(delivered target/deadline-test.log)" = '0 bytes, digest 0' ] ||
        die 'the kernel accepted a file that is too large'
    wakes_on_time target/deadline-test.log || {
        grep -a 'METRIC late' target/deadline-test.log
        die 'a process woke long after its deadline'
    }
    [ "$(nanoseconds target/deadline-test.log message_round_trip median)" -le "$MOST_INSTRUCTIONS_FOR_MESSAGE_AND_ANSWER" ] ||
        die 'a message and its answer take too many instructions, see target/deadline-test.log'
    say 'Boot test passed'
}

hidden_test() {
    boot_logged target/hidden-test.log -smp 4
    ! grep 'memory : from 0x40000000' target/hidden-test.log >/dev/null || die 'the system did not run from another address than it was built for'
    say 'The kernel also starts with its own page tables, and processes see none of its memory'
}

metric() {
    local value
    value=$(tr -d '\r' <"$1" | awk -v name="$2" '$1 == "METRIC" && $2 == name { print $3 }')
    case $value in '' | *[!0-9]*) die "the kernel did not report a number for $2" ;; esac
    printf '%s\n' "$value"
}

kernel_timings() {
    tr -d '\r' <"$1" | awk '
        $1 == "METRIC" && $2 ~ /_ns$/ && $3 ~ /^median=/ {
            name = substr($2, 1, length($2) - 3)
            for (i = 3; i <= NF; i++) {
                if (split($i, pair, "=") != 2 || pair[2] !~ /^[0-9]+$/) exit 1
                print name, pair[1], pair[2]
            }
        }'
}

show_kernel_timings() {
    local log=$1 prefix=$2 unit=$3 timings name statistic value
    timings=$(kernel_timings "$log") || die "the kernel reported a badly formed timing, see $log"
    [ -n "$timings" ] || return 0
    while read -r name statistic value; do
        case $statistic in
            samples) result "$prefix${name}_samples" "$name samples" "$value" samples ;;
            *) result "$prefix${name}_$statistic" "$name $statistic" "$value" "$unit" ;;
        esac
    done <<EOF
$timings
EOF
}

kernel_source() {
    local dir
    for dir in $KERNEL_SOURCES; do
        [ ! -d "$dir" ] || find "$dir" -name "$1" -exec cat {} +
    done
}

code_lines() {
    kernel_source "$1" | grep -c '[^[:space:]]' || true
}

unsafe_lines() {
    kernel_source '*.rs' | awk '
        /^[[:space:]]*$/ { next }
        {
            code = $0
            if (!depth) {
                start = index(code, "unsafe {")
                if (!start) next
                code = substr(code, start)
            }
            lines++
            depth += gsub(/{/, "", code) - gsub(/}/, "", code)
        }
        END { print lines + 0 }'
}

percentile() {
    awk -v p="$1" '{ v[NR] = $1 } END { i = int((NR * p + 99) / 100); print v[i] }'
}

record() { printf '%s\t%s\t%s\n' "$1" "$2" "$3" >>"$RESULTS"; }

change() {
    case $1 in emulated_*) return ;; esac
    [ -f "$PREVIOUS" ] || return 0
    awk -F '\t' -v name="$1" -v value="$2" \
        '$1 == name && $2 != value { printf "  (%+d since last run)", value - $2 }' "$PREVIOUS"
}

result() {
    printf '  %-34s %10s  %s%s\n' "$2" "$3" "$4" "$(change "$1" "$3")"
    record "$1" "$3" "$4"
}

commit() {
    local id
    id=$(git rev-parse --short=12 HEAD 2>/dev/null) || { echo unknown; return; }
    [ -z "$(git status --porcelain 2>/dev/null)" ] || id="$id+changes"
    echo "$id"
}

write_page() {
    local file=$1 kind=$2 body
    body=$(cat)
    printf 'HTTP/1.1 200 OK\r\nContent-Type: %s; charset=utf-8\r\nContent-Length: %s\r\n\r\n%s' \
        "$kind" "$(printf %s "$body" | wc -c | tr -d ' ')" "$body" >"$file"
}

create_pages() {
    local top='<!DOCTYPE html><meta name=viewport content="width=device-width">'
    write_page "$1/1" text/html <<<"$top<title>Chợ</title><link rel=stylesheet href=/2>
<h1>Chợ nhỏ</h1><p>Phở, bún và bánh mì <b>mỗi ngày</b>.</p>
<a href=/3>Xem thêm</a><div><i></i><i></i><i></i></div>"
    write_page "$1/2" text/css <<<'body { margin: 0; padding: 16px; background: linear-gradient(#fff, #bde) }
a { display: block; margin: 20px 0; padding: 20px; background: #2f7f8c; color: white; border-radius: 12px }
div { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px }
i { height: 900px; background: #e8a33d }'
    write_page "$1/3" text/html <<<"$top<h1>Trang thứ hai</h1><p>Chưa chạy.</p><section></section><script>
const deep = (left) => left ? 'a'.replace(/a/, () => deep(left - 1)) : document.body.getBoundingClientRect().width;
let inner = document.querySelector('section');
for (let level = 0; level < 480; level++) inner = inner.appendChild(Object.assign(document.createElement('div'), { style: level % 2 ? 'display:flex' : 'display:grid' }));
inner.textContent = 'Sâu';
fetch('/2').then((answer) => answer.text()).then((text) => {
localStorage.size = text.length;
document.querySelector('p').textContent = 'Đã mở từ một liên kết, rộng ' + deep(30) + ', tải ' + localStorage.size;
});
</script>"
    yes '<p>' 2>/dev/null | head -c "$BYTES_OF_HUNGRY_PAGE" | write_page "$1/4" text/html || true
}

draw_pages() {
    local folder=$1 taps=() key number
    for number in 1 2 3; do taps+=(--serve "10.0.2.101/$number=$folder/$number"); done
    for key in "${PASSCODE[@]}" "${PASSCODE[@]}" "$BROWSER_APP" "$ADDRESS" "${PLACE_KEYS[@]}"; do taps+=(--tap "$key"); done
    draw_here "$PAGE_ASKS_PICTURE" "${taps[@]}"
    taps+=(--tap "$ANSWER_ALLOW")
    draw_here "$PAGE_PICTURE" "${taps[@]}"
    draw_here "$NEXT_PAGE_PICTURE" "${taps[@]}" --tap "$LINK_ON_PAGE"
}

wait_for_change() {
    for _ in $(seq $((BOOT_TIMEOUT_SECONDS * 5))); do
        take_picture "$1"
        sleep 0.2
        cmp -s -i "$BYTES_ABOVE_APP" -n "$BYTES_ABOVE_TYPING" "$1" "$2" || break
    done
    sleep "$SECONDS_TO_SETTLE"
}

read_pages() {
    local log=$1 touches=0
    wait_for_phone "$log"
    choose_passcode
    wait_for_home "$APP_PICTURE"
    tap "$BROWSER_APP"
    wait_for_line 'app 10 is open\|PANIC' "$log"
    sleep "$SECONDS_TO_SETTLE"
    tap "$ADDRESS"
    sleep "$SECONDS_TO_SETTLE"
    enter "${PLACE_KEYS[@]}"
    shows "$PAGE_ASKS_PICTURE" "$BYTES_ABOVE_CARD"
    tap "$ANSWER_ALLOW"
    shows "$PAGE_PICTURE"
    tap "$LINK_ON_PAGE"
    shows "$NEXT_PAGE_PICTURE"
    tap "$BACK_IN_BROWSER"
    shows "$PAGE_PICTURE"
    tap "$ADDRESS"
    sleep "$SECONDS_TO_SETTLE"
    enter "$DELETE" "$NUMBERS" "$KEY_OF_4" "$GO"
    wait_for_line 'stopped webbox .*finished\|PANIC' "$log"
    wait_for_change "$INSTALL_PICTURE" "$PAGE_PICTURE"
    tap "$BACK_IN_BROWSER"
    shows "$PAGE_PICTURE"
    echo '{"execute":"quit"}'
}

browser_test() {
    local log=target/browser-test.log folder
    build_with_app online
    draw_expected
    folder=$(mktemp -d)
    connect_to_servers "$folder"
    create_pages "$folder"
    draw_pages "$folder"
    run_phone "$log" read_pages
    NETWORK=
    sleep 0.2
    rm -rf "$folder"
    ! grep 'never saw\|PANIC\|stopped [^w]' "$log" || die "the browser went wrong, see $log and $INSTALL_PICTURE"
    [ "$(grep -c 'stopped webbox .*finished' "$log")" = 1 ] || die "the page that needs too much memory was not stopped once, see $log"
    [ "$(grep -c 'stopped webbox .*supervisor' "$log")" = 2 ] || die "the browser did not ask for a fresh start once for each site, see $log"
    say 'Browser test passed: the browser opened a page from OpenSSL with its styles, followed a link to a page whose script loaded something more, and went back, and after a page that needs too much memory only the part that draws pages was stopped and started again'
}

phone_tests() {
    local place
    [[ "$SHARE $SHARES" =~ ^[0-9]+\ [1-9][0-9]*$ ]] && [ "$SHARE" -lt "$SHARES" ] && [ "$SHARES" -le "${#PHONE_TESTS[@]}" ] ||
        die 'SHARE counts from 0 up to SHARES, and each share needs a test'
    build_with_app
    draw_expected
    for place in "${!PHONE_TESTS[@]}"; do
        if [ $((place % SHARES)) = "$SHARE" ]; then "${PHONE_TESTS[place]}"; fi
    done
}

measure() {
    local counted=target/measure-counted.log timed=target/measure-timed.log
    local value times='' rust asm sorted
    case $TIMED_BOOTS in '' | 0* | *[!0-9]*) die 'TIMED_BOOTS must be a whole number above 0' ;; esac

    say 'Booting once, counting instructions'
    boot_logged "$counted" -smp 1 -icount "$ONE_NS_PER_INSTRUCTION"
    say "Booting $TIMED_BOOTS times, timing each"
    for _ in $(seq "$TIMED_BOOTS"); do
        boot_logged "$timed" -smp 1
        value=$(metric "$timed" boot_ns)
        times="$times$((value / 1000))
"
    done
    sorted=$(printf '%s' "$times" | sort -n)
    rust=$(code_lines '*.rs')
    asm=$(code_lines '*.s')

    [ ! -f "$RESULTS" ] || mv "$RESULTS" "$PREVIOUS"
    printf 'name\tvalue\tunit\n' >"$RESULTS"
    record commit "$(commit)" text
    record board "$BOARD" text
    record emulated yes text
    record emulator "$(qemu-system-aarch64 --version | sed -n 1p)" text
    record rust "$RUST_VERSION" text

    printf '\nRepeatable: compare these between versions\n'
    result kernel_lines 'Kernel code, total' $((rust + asm)) lines
    result kernel_unsafe_lines '  of which in unsafe blocks' "$(unsafe_lines)" lines
    result kernel_asm_lines '  of which assembly files' "$asm" lines
    result loaded_bytes 'Image size' "$(metric "$counted" loaded_bytes)" bytes
    result memory_bytes 'Memory used, with stack' "$(metric "$counted" memory_bytes)" bytes
    result boot_instructions 'Boot, kernel entry to ready' "$(metric "$counted" boot_ns)" instructions
    show_kernel_timings "$counted" counted_ instructions

    printf '\nTimes on this computer only: NOT a prediction of phone speed\n'
    result emulated_boot_median 'Boot, median' "$(echo "$sorted" | percentile 50)" microseconds
    result emulated_boot_p99 'Boot, 99th percentile' "$(echo "$sorted" | percentile 99)" microseconds
    result emulated_boot_worst 'Boot, worst' "$(echo "$sorted" | percentile 100)" microseconds
    result emulated_boot_samples 'Boot, samples' "$TIMED_BOOTS" boots
    show_kernel_timings "$timed" emulated_ nanoseconds
    cat <<EOF

Targets that need features the system may not have yet: message round trip,
longest kernel lock, app start, touch to screen, dropped frames, idle wake-ups
Needs a real phone: processor cycles, real boot time, battery use, heat

Saved to $RESULTS
EOF
}

COMMAND=
ASSUME_YES=0
for arg in "$@"; do
    case $arg in
        --yes) ASSUME_YES=1 ;;
        -h | --help | help) usage; exit ;;
        run | test | boot | app | internet | storage | storm | long | cores | measure | setup) [ -z "$COMMAND" ] || die 'give one command'; COMMAND=$arg ;;
        *) usage >&2; exit 2 ;;
    esac
done

setup
case ${COMMAND:-run} in
    setup) say 'Everything is installed. Start with ./sim.sh' ;;
    test) build; boot_test; build hide; hidden_test; build_with_storage; storage_test; build_with_internet; internet_test; build_with_encryption; encryption_test; phone_tests ;;
    boot) build; boot_test; build hide; hidden_test ;;
    app) phone_tests ;;
    internet) build_with_internet; internet_test; build_with_encryption; encryption_test ;;
    storage) build_with_storage; storage_test ;;
    storm) build_storm; storm ;;
    long)
        if [ "$LONG_PART" = 1 ]; then build_with_app census; else create_dirty_ram; fi
        long_test
        ;;
    cores) build_with_app census; measure_cores ;;
    measure) build; measure ;;
    run) build; say 'Booting (Ctrl-C stops it)'; emulate -monitor none -serial stdio ;;
esac
