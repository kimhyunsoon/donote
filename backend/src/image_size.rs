//! 이미지의 가로와 세로. 앞부분만 읽고 그림을 풀지 않는다
use crate::files;

/// 화면에 보이는 방향의 가로와 세로. 알 수 없으면 None
pub fn of(b: &[u8]) -> Option<(u32, u32)> {
    let (w, h) = match files::sniff(b) {
        "image/png" => png(b),
        "image/gif" => Some((le16(b, 6)?, le16(b, 8)?)),
        "image/webp" => webp(b),
        "image/jpeg" => jpeg(b),
        _ => None,
    }?;
    (w > 0 && h > 0 && w <= 100_000 && h <= 100_000).then_some((w, h))
}

fn be16(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from(*b.get(i)?) << 8 | u32::from(*b.get(i + 1)?))
}

fn le16(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from(*b.get(i + 1)?) << 8 | u32::from(*b.get(i)?))
}

fn be32(b: &[u8], i: usize) -> Option<u32> {
    Some(be16(b, i)? << 16 | be16(b, i + 2)?)
}

fn le24(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from(*b.get(i + 2)?) << 16 | le16(b, i)?)
}

fn png(b: &[u8]) -> Option<(u32, u32)> {
    if b.get(12..16)? != b"IHDR" {
        return None;
    }
    Some((be32(b, 16)?, be32(b, 20)?))
}

fn webp(b: &[u8]) -> Option<(u32, u32)> {
    match b.get(12..16)? {
        b"VP8X" => Some((le24(b, 24)? + 1, le24(b, 27)? + 1)),
        b"VP8L" if *b.get(20)? == 0x2f => {
            let v = le16(b, 23)? << 16 | le16(b, 21)?;
            Some(((v & 0x3fff) + 1, (v >> 14 & 0x3fff) + 1))
        }
        b"VP8 " if b.get(23..26)? == [0x9d, 0x01, 0x2a] => {
            Some((le16(b, 26)? & 0x3fff, le16(b, 28)? & 0x3fff))
        }
        _ => None,
    }
}

fn jpeg(b: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    let mut turned = false;
    loop {
        while *b.get(at)? == 0xff && *b.get(at + 1)? == 0xff {
            at += 1;
        }
        if b[at] != 0xff {
            return None;
        }
        let marker = *b.get(at + 1)?;
        if matches!(marker, 0x01 | 0xd0..=0xd8) {
            at += 2;
            continue;
        }
        let len = be16(b, at + 2)? as usize;
        if len < 2 || matches!(marker, 0xd9 | 0xda) {
            return None;
        }
        match marker {
            0xe1 => turned |= sideways(b.get(at + 4..at + 2 + len)?),
            // 크기가 적힌 표식. c4, c8, cc 는 다른 표식이다
            0xc0..=0xcf if !matches!(marker, 0xc4 | 0xc8 | 0xcc) => {
                let (h, w) = (be16(b, at + 5)?, be16(b, at + 7)?);
                return Some(if turned { (h, w) } else { (w, h) });
            }
            _ => {}
        }
        at += 2 + len;
    }
}

/// EXIF 의 방향이 옆으로 누운 것인지
fn sideways(b: &[u8]) -> bool {
    let read = || -> Option<bool> {
        let t = b.strip_prefix(b"Exif\0\0")?;
        let big = match t.get(..2)? {
            b"MM" => true,
            b"II" => false,
            _ => return None,
        };
        let u16 = |i| if big { be16(t, i) } else { le16(t, i) };
        let u32 = |i: usize| {
            if big {
                be32(t, i)
            } else {
                Some(le16(t, i + 2)? << 16 | le16(t, i)?)
            }
        };
        let dir = u32(4)? as usize;
        for n in 0..u16(dir)? as usize {
            let entry = dir.checked_add(2 + n * 12)?;
            if u16(entry)? == 0x0112 {
                return Some((5..=8).contains(&u16(entry + 8)?));
            }
        }
        None
    };
    read().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpg(orientation: Option<u16>, little: bool) -> Vec<u8> {
        let mut b = vec![0xff, 0xd8];
        if let Some(o) = orientation {
            let mut t: Vec<u8> = vec![];
            let w16 = |t: &mut Vec<u8>, v: u16| {
                t.extend(if little {
                    v.to_le_bytes()
                } else {
                    v.to_be_bytes()
                })
            };
            t.extend(if little { b"II" } else { b"MM" });
            w16(&mut t, 42);
            t.extend(if little {
                8u32.to_le_bytes()
            } else {
                8u32.to_be_bytes()
            });
            for v in [1, 0x0112, 3] {
                w16(&mut t, v);
            }
            t.extend(if little {
                1u32.to_le_bytes()
            } else {
                1u32.to_be_bytes()
            });
            w16(&mut t, o);
            t.extend([0; 6]);
            b.extend([0xff, 0xe1]);
            b.extend(((t.len() + 8) as u16).to_be_bytes());
            b.extend(b"Exif\0\0");
            b.extend(t);
        }
        b.extend([0xff, 0xc4, 0, 4, 1, 2]);
        b.extend([
            0xff, 0xff, 0xc2, 0, 11, 8, 0x02, 0x58, 0x03, 0x84, 1, 1, 0x11, 0,
        ]);
        b
    }

    #[test]
    fn reads_shown_size() {
        assert_eq!(of(&jpg(None, false)), Some((900, 600)));
        for little in [false, true] {
            assert_eq!(of(&jpg(Some(1), little)), Some((900, 600)));
            assert_eq!(of(&jpg(Some(6), little)), Some((600, 900)));
        }
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0, 0, 1, 0, 0, 0, 2, 0]);
        assert_eq!(of(&png), Some((256, 512)));
        assert_eq!(of(b"GIF89a\x10\0\x20\0"), Some((16, 32)));
        let mut vp8x = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0".to_vec();
        vp8x.extend([0xff, 0, 0, 0x57, 2, 0]);
        assert_eq!(of(&vp8x), Some((256, 600)));
        let mut vp8 = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0\0\0\0\x9d\x01\x2a".to_vec();
        vp8.extend([0x2c, 1, 0x58, 2]);
        assert_eq!(of(&vp8), Some((300, 600)));
        let mut vp8l = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f".to_vec();
        vp8l.extend((299u32 | 599 << 14).to_le_bytes());
        assert_eq!(of(&vp8l), Some((300, 600)));
    }

    #[test]
    fn broken_is_unknown() {
        let full = jpg(Some(6), true);
        for n in 0..full.len() - 4 {
            assert_eq!(of(&full[..n]), None, "{n}");
        }
        for b in [
            &b"\x89PNG\r\n\x1a\nxxxx"[..],
            b"GIF89a",
            b"RIFF\0\0\0\0WEBPVP8X",
            b"\xff\xd8\xff\xe0\0\0",
            b"%PDF-1.7",
            b"GIF89a\0\0\0\0",
            b"",
        ] {
            assert_eq!(of(b), None);
        }
        // 방향을 적은 곳이 바깥을 가리킨다
        let far = b"\xff\xd8\xff\xe1\0\x10Exif\0\0II*\0\xff\xff\xff\xff\xff\xc0\0\x0b\x08\0\x02\0\x01\x01\x01\x11\0";
        assert_eq!(of(far), Some((1, 2)));
    }
}
