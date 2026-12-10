//! 작업 표시줄 겹침 아이콘에 쓰는 숫자 그림. 글꼴 없이 3x5 픽셀 글자로 그려 작은 크기에서도 또렷하다.

/// 그림 한 변의 픽셀. 윈도우는 16px 로 줄여 보인다.
pub const SIZE: u32 = 32;
/// 이보다 많으면 `9+` 로 보인다.
pub const MAX: u32 = 9;

const RED: [u8; 3] = [0xd9, 0x30, 0x25];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];

/// 가로 3칸 세로 5칸 글자. 한 줄이 한 바이트이고 왼쪽 칸이 높은 비트다.
fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 7, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 1, 1],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        '+' => [0, 2, 7, 2, 0],
        _ => [0; 5],
    }
}

/// 빨간 원 위에 흰 숫자를 그린 RGBA. 0 이면 None.
pub fn rgba(count: u32) -> Option<Vec<u8>> {
    if count == 0 {
        return None;
    }
    let text = if count > MAX {
        format!("{MAX}+")
    } else {
        count.to_string()
    };
    let chars: Vec<char> = text.chars().collect();
    // 한 글자는 크게, 두 글자는 원 안에 들어가게 작게 그린다.
    let scale = if chars.len() == 1 { 4 } else { 3 };
    let gap = scale;
    let width = chars.len() as u32 * 3 * scale + (chars.len() as u32 - 1) * gap;
    let left = (SIZE - width) / 2;
    let top = (SIZE - 5 * scale) / 2;

    let mut out = vec![0u8; (SIZE * SIZE * 4) as usize];
    let center = SIZE as f32 / 2.0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let cover = circle_cover(x, y, center);
            if cover == 0.0 {
                continue;
            }
            let ink = chars.iter().enumerate().any(|(i, &c)| {
                let x0 = left + i as u32 * (3 * scale + gap);
                if x < x0 || x >= x0 + 3 * scale || y < top || y >= top + 5 * scale {
                    return false;
                }
                let row = glyph(c)[((y - top) / scale) as usize];
                let col = (x - x0) / scale;
                row & (4 >> col) != 0
            });
            let color = if ink { WHITE } else { RED };
            let at = ((y * SIZE + x) * 4) as usize;
            out[at..at + 3].copy_from_slice(&color);
            out[at + 3] = (cover * 255.0).round() as u8;
        }
    }
    Some(out)
}

/// 픽셀이 원 안에 든 몫. 한 픽셀을 4x4 로 나눠 잰다.
fn circle_cover(x: u32, y: u32, center: f32) -> f32 {
    let r2 = center * center;
    let mut inside = 0;
    for sy in 0..4 {
        for sx in 0..4 {
            let px = x as f32 + (sx as f32 + 0.5) / 4.0 - center;
            let py = y as f32 + (sy as f32 + 0.5) / 4.0 - center;
            if px * px + py * py <= r2 {
                inside += 1;
            }
        }
    }
    inside as f32 / 16.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_has_no_picture() {
        assert!(rgba(0).is_none());
    }

    #[test]
    fn digits_fit_in_circle() {
        for n in [1, 7, 9, 10, 250] {
            let px = rgba(n).unwrap();
            assert_eq!(px.len(), (SIZE * SIZE * 4) as usize);
            // 모서리는 원 밖이라 투명하고 가운데 줄에는 흰 글자가 있다.
            assert_eq!(px[3], 0);
            let row = (SIZE / 2 * SIZE * 4) as usize;
            let white = px[row..row + (SIZE * 4) as usize]
                .chunks(4)
                .filter(|p| p[..3] == WHITE && p[3] == 255)
                .count();
            assert!(white > 0, "{n}");
        }
    }
}
