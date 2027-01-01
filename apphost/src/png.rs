use choscormobile_ui::Canvas;

const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
const LARGEST_BLOCK: usize = 65_535;

#[must_use]
pub fn encode(canvas: &Canvas) -> Vec<u8> {
    let width = usize::try_from(canvas.bounds().width()).unwrap_or(0);
    let pixels: Vec<[u8; 3]> = canvas
        .pixels()
        .iter()
        .map(|pixel| {
            let [_, red, green, blue] = pixel.to_be_bytes();
            [red, green, blue]
        })
        .collect();
    encode_pixels(width, &pixels)
}

#[must_use]
pub fn encode_pixels(width: usize, pixels: &[[u8; 3]]) -> Vec<u8> {
    let lines = pixels.chunks(width.max(1));
    let side = |length: usize| u32::try_from(length).unwrap_or(0).to_be_bytes();
    let mut header = Vec::new();
    header.extend(side(width));
    header.extend(side(lines.len()));
    header.extend([8, 2, 0, 0, 0]);

    let mut rows = Vec::new();
    for line in lines {
        rows.push(0);
        rows.extend(line.iter().flatten());
    }

    let mut file = SIGNATURE.to_vec();
    chunk(&mut file, *b"IHDR", &header);
    chunk(&mut file, *b"IDAT", &store(&rows));
    chunk(&mut file, *b"IEND", &[]);
    file
}

fn chunk(file: &mut Vec<u8>, name: [u8; 4], body: &[u8]) {
    let length = u32::try_from(body.len()).unwrap_or(u32::MAX);
    file.extend(length.to_be_bytes());
    let start = file.len();
    file.extend(name);
    file.extend(body);
    let check = crc32(&file[start..]);
    file.extend(check.to_be_bytes());
}

fn store(data: &[u8]) -> Vec<u8> {
    let mut stream = vec![0x78, 0x01];
    let blocks = data.chunks(LARGEST_BLOCK);
    let last = blocks.len().saturating_sub(1);
    for (index, block) in blocks.enumerate() {
        let length = u16::try_from(block.len()).unwrap_or(u16::MAX);
        stream.push(u8::from(index == last));
        stream.extend(length.to_le_bytes());
        stream.extend((!length).to_le_bytes());
        stream.extend(block);
    }
    stream.extend(adler32(data).to_be_bytes());
    stream
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(u32::MAX, |check, &byte| {
        (0..8).fold(check ^ u32::from(byte), |check, _| {
            (check >> 1) ^ (0xEDB8_8320 * (check & 1))
        })
    })
}

fn adler32(data: &[u8]) -> u32 {
    let (low, high) = data.iter().fold((1, 0), |(low, high), &byte| {
        let low = (low + u32::from(byte)) % 65_521;
        (low, (high + low) % 65_521)
    });
    (high << 16) | low
}

#[cfg(test)]
mod tests {
    use super::{adler32, crc32};

    #[test]
    fn checksums_match_their_published_examples() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }
}
