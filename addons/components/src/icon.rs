//! The icons of the components: a processor with its pins, a graphics card with its fan, a memory
//! stick with its chips, a thermometer and the network's arrows.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Cpu,
    Gpu,
    Memory,
    Network,
    Thermometer,
    Disk,
}

/// Whether the point (0..1, 0..1) is ink in the icon.
fn ink(kind: Icon, x: f32, y: f32, line: f32) -> bool {
    let inside = |x0: f32, y0: f32, x1: f32, y1: f32| x >= x0 && x < x1 && y >= y0 && y < y1;
    let frame = |x0: f32, y0: f32, x1: f32, y1: f32| inside(x0, y0, x1, y1) && !inside(x0 + line, y0 + line, x1 - line, y1 - line);
    if kind == Icon::Thermometer {
        // A thermometer: a tube with its mercury, a filled bulb and two scale marks. Every
        // temperature wears it, so it is not taken for the load of the same part.
        let d = ((x - 0.4).powi(2) + (y - 0.77).powi(2)).sqrt();
        return d < 0.21
            || frame(0.25, 0.04, 0.55, 0.62)
            || inside(0.4 - line / 2.0, 0.34, 0.4 + line / 2.0, 0.62)
            || inside(0.66, 0.14, 0.9, 0.14 + line)
            || inside(0.66, 0.3, 0.82, 0.3 + line)
            || inside(0.66, 0.46, 0.9, 0.46 + line);
    }
    match kind {
        Icon::Network => {
            // Two arrows, one down and one up.
            let head = |cx: f32, tip: f32, up: bool| {
                let from = if up { y - tip } else { tip - y };
                (0.0..0.3).contains(&from) && (x - cx).abs() < from * 0.75
            };
            inside(0.28 - line / 2.0, 0.08, 0.28 + line / 2.0, 0.7) || head(0.28, 0.94, false) || inside(0.72 - line / 2.0, 0.3, 0.72 + line / 2.0, 0.92) || head(0.72, 0.06, true)
        }
        Icon::Cpu => {
            let pin = [0.32, 0.5, 0.68].iter().any(|&p: &f32| {
                let on = |v: f32| (v - p).abs() < line / 2.0;
                (on(x) && (inside(0.0, 0.04, 1.0, 0.2) || inside(0.0, 0.8, 1.0, 0.96))) || (on(y) && (inside(0.04, 0.0, 0.2, 1.0) || inside(0.8, 0.0, 0.96, 1.0)))
            });
            pin || frame(0.18, 0.18, 0.82, 0.82) || inside(0.38, 0.38, 0.62, 0.62)
        }
        Icon::Gpu => {
            let d = ((x - 0.6).powi(2) + (y - 0.48).powi(2)).sqrt();
            inside(0.02, 0.16, 0.02 + line, 0.9) || frame(0.02, 0.24, 0.98, 0.74) || (d < 0.18 && d > 0.18 - line) || inside(0.2, 0.74, 0.54, 0.86)
        }
        Icon::Disk => {
            // A drive lying down: a body with round corners, a lid that narrows to the back, and two lights.
            let half = line * 0.55;
            let near = |(ax, ay): (f32, f32), (bx, by): (f32, f32)| {
                let (dx, dy) = (bx - ax, by - ay);
                let u = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (ax + u * dx - x).hypot(ay + u * dy - y) < half
            };
            // Distance to the edge of a box with corners of radius 0.13.
            let (qx, qy) = ((x - 0.5).abs() - 0.31, (y - 0.68).abs() - 0.05);
            let edge = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - 0.13;
            let light = |cx: f32| (x - cx).hypot(y - 0.68) < line * 0.75;
            edge.abs() < half || near((0.08, 0.6), (0.24, 0.2)) || near((0.92, 0.6), (0.76, 0.2)) || near((0.3, 0.15), (0.7, 0.15)) || near((0.24, 0.2), (0.3, 0.15)) || near((0.76, 0.2), (0.7, 0.15)) || light(0.68) || light(0.8)
        }
        _ => {
            let chip = [0.16f32, 0.42, 0.68].iter().any(|&a| inside(a, 0.38, a + 0.16, 0.58));
            let teeth = inside(0.1, 0.73, 0.44, 0.85) || inside(0.56, 0.73, 0.9, 0.85);
            frame(0.02, 0.26, 0.98, 0.74) || chip || teeth
        }
    }
}

/// The drawn icon of a sensor, `n` x `n` coverage values.
pub fn icon(kind: Icon, n: i32) -> Vec<u8> {
    const SUB: i32 = 4;
    let line = (1.25 / n as f32).max(0.075);
    let mut out = Vec::with_capacity((n * n) as usize);
    for py in 0..n {
        for px in 0..n {
            let mut hit = 0;
            for sy in 0..SUB {
                for sx in 0..SUB {
                    let at = |p: i32, s: i32| (p as f32 + (s as f32 + 0.5) / SUB as f32) / n as f32;
                    hit += ink(kind, at(px, sx), at(py, sy), line) as i32;
                }
            }
            out.push((hit * 255 / (SUB * SUB)) as u8);
        }
    }
    out
}

/// A temperature: a large thermometer with the icon of its part cut into the lower right of it, and
/// above the part its number, when there are several. Drawn by hand on 16 x 16 pixels, as smooth
/// shapes in the other sizes. `n` x `n` coverage values.
pub fn warm(part: Icon, number: Option<usize>, n: i32) -> Vec<u8> {
    const SUB: i32 = 4;
    let number = number.filter(|d| (1..100).contains(d));
    let mut out = Vec::with_capacity((n * n) as usize);
    // A little more room than 16 pixels: still those, in the middle.
    let by_hand = (16..20).contains(&n);
    let line = (1.25 * 1.6 / n as f32).max(0.075);
    for py in 0..n {
        for px in 0..n {
            if by_hand {
                out.push(by_hand_at(part, number, px - (n - 16) / 2, py - (n - 16) / 2));
                continue;
            }
            let mut hit = 0;
            for sy in 0..SUB {
                for sx in 0..SUB {
                    let at = |p: i32, s: i32| (p as f32 + (s as f32 + 0.5) / SUB as f32) * 16.0 / n as f32;
                    hit += warm_ink(part, number, at(px, sx), at(py, sy), line) as i32;
                }
            }
            out.push((hit * 255 / (SUB * SUB)) as u8);
        }
    }
    out
}

/// '#' is ink, '+' half of it.
const TUBE: [&str; 16] = [
    "..+##+..", "..#..#..", "..#..#..", "..#..#..", "..#..#..", "..####..", "..####..", "..####..", "..####..", ".######.", "########", "########", "########",
    "########", ".######.", "..####..",
];
const CHIP: [&str; 9] = ["..#.#.#..", ".#######.", "##.....##", ".#.###.#.", "##.###.##", ".#.###.#.", "##.....##", ".#######.", "..#.#.#.."];
const CARD: [&str; 7] = ["#.........", "##########", "#....###.#", "#....#.#.#", "#....###.#", "##########", "#.####...."];
const DRIVE: [&str; 7] = ["..######..", ".#......#.", ".#......#.", "+########+", "#........#", "#....#.#.#", ".########."];
/// 1 to 9, three pixels wide, five rows each.
const DIGITS: [[&str; 5]; 10] = [
    ["###", "#.#", "#.#", "#.#", "###"],
    [".#.", "##.", ".#.", ".#.", "###"],
    ["###", "..#", "###", "#..", "###"],
    ["###", "..#", "###", "..#", "###"],
    ["#.#", "#.#", "###", "..#", "..#"],
    ["###", "#..", "###", "..#", "###"],
    ["###", "#..", "###", "#.#", "###"],
    ["###", "..#", "..#", ".#.", ".#."],
    ["###", "#.#", "###", "#.#", "###"],
    ["###", "#.#", "###", "..#", "###"],
];
/// Where the part stands from the left, and the number from the top.
const PART_X: i32 = 5;
const DIGIT_Y: i32 = 2;

/// The digits of `number` (1 to 99), each with where it stands from the left.
fn digits(number: Option<usize>) -> impl Iterator<Item = (&'static [&'static str; 5], i32)> {
    let (one, two) = match number {
        Some(n @ 1..=9) => (Some((n, 10)), None),
        Some(n @ 10..=99) => (Some((n / 10, 8)), Some((n % 10, 12))),
        _ => (None, None),
    };
    one.into_iter().chain(two).map(|(d, x)| (&DIGITS[d], x))
}

/// How much ink the number has at (x, y).
fn digit(number: Option<usize>, x: i32, y: i32) -> u8 {
    digits(number).map(|(d, left)| cell(d, x - left, y - DIGIT_Y)).max().unwrap_or(0)
}

/// How much ink `rows` have at (x, y).
fn cell(rows: &[&str], x: i32, y: i32) -> u8 {
    let at = |v: i32| usize::try_from(v).unwrap_or(usize::MAX);
    match rows.get(at(y)).and_then(|r| r.as_bytes().get(at(x))) {
        Some(b'#') => 255,
        Some(b'+') => 130,
        _ => 0,
    }
}

/// Whether (x, y) is between the first and the last ink of its row.
fn within(rows: &[&str], x: i32, y: i32) -> bool {
    let Some(row) = usize::try_from(y).ok().and_then(|y| rows.get(y)) else { return false };
    let ink = |c: char| c != '.';
    matches!((row.find(ink), row.rfind(ink)), (Some(from), Some(to)) if (from as i32..=to as i32).contains(&x))
}

fn by_hand_at(part: Icon, number: Option<usize>, x: i32, y: i32) -> u8 {
    // The wide ones end a pixel higher: their corner would touch a ring.
    let (rows, bottom): (&[&str], i32) = match part {
        Icon::Cpu => (&CHIP, 16),
        Icon::Gpu => (&CARD, 15),
        _ => (&DRIVE, 15),
    };
    let (px, py) = (x - PART_X, y - bottom + rows.len() as i32);
    let ink = cell(rows, px, py).max(digit(number, x, y));
    if ink > 0 {
        return ink;
    }
    // One clear pixel around both.
    if (-1..=1).any(|dy| (-1..=1).any(|dx| within(rows, px + dx, py + dy) || digit(number, x + dx, y + dy) > 0)) {
        return 0;
    }
    let mark = number.is_none() && matches!((x, y), (7..=9, 1 | 5) | (7..=8, 3));
    if mark { 255 } else { cell(&TUBE, x, y) }
}

/// The same as shapes; (x, y) in sixteenths of the icon.
fn warm_ink(part: Icon, number: Option<usize>, x: f32, y: f32, line: f32) -> bool {
    let inside = |(x0, y0, x1, y1): (f32, f32, f32, f32), more: f32| x >= x0 - more && x < x1 + more && y >= y0 - more && y < y1 + more;
    // A little higher than by hand: the lid of the drive is not on whole pixels here.
    let dy = DIGIT_Y as f32 - 1.0;
    // Its top, and what it covers of the thermometer.
    let (top, covers): (f32, &[(f32, f32, f32, f32)]) = match part {
        Icon::Cpu => (6.2, &[(5.4, 6.6, 14.6, 15.8)]),
        Icon::Gpu => (6.0, &[(5.2, 7.6, 14.8, 15.0)]),
        _ => (6.0, &[(5.4, 10.8, 14.6, 15.0), (6.6, 7.2, 13.4, 10.8)]),
    };
    let left = PART_X as f32;
    if digit(number, x.floor() as i32, y.floor() as i32 + 1) > 0 || ink(part, (x - left) / 10.0, (y - top) / 10.0, line) {
        return true;
    }
    if covers.iter().any(|&c| inside(c, 0.9)) || digits(number).any(|(_, left)| inside((left as f32, dy, left as f32 + 3.0, dy + 5.0), 0.9)) {
        return false;
    }
    let round = |cx: f32, cy: f32, r: f32| (x - cx).hypot(y - cy) < r;
    let tube = round(4.0, 12.0, 4.0) || round(4.0, 2.0, 2.0) || inside((2.0, 2.0, 6.0, 12.0), 0.0);
    let empty = round(4.0, 2.0, 0.95) || inside((3.05, 2.0, 4.95, 5.0), 0.0);
    let marks = number.is_none() && [(1.0, 10.0), (3.0, 9.0), (5.0, 10.0)].iter().any(|&(y0, x1)| inside((7.0, y0, x1, y0 + 1.0), 0.0));
    (tube && !empty) || marks
}

/// One arrow (down or up) in the style of the network icon: a thin shaft with a triangular head,
/// `n` x `n` coverage values.
pub fn arrow(up: bool, n: i32) -> Vec<u8> {
    const SUB: i32 = 4;
    let line = (1.25 / n as f32).max(0.075);
    let painted = |x: f32, y: f32| {
        let inside = |x0: f32, y0: f32, x1: f32, y1: f32| x >= x0 && x < x1 && y >= y0 && y < y1;
        let shaft = if up { inside(0.5 - line / 2.0, 0.3, 0.5 + line / 2.0, 0.92) } else { inside(0.5 - line / 2.0, 0.08, 0.5 + line / 2.0, 0.7) };
        let head = if up { (0.06..0.36).contains(&y) && (x - 0.5).abs() < (y - 0.06) * 0.75 } else { (0.64..0.94).contains(&y) && (x - 0.5).abs() < (0.94 - y) * 0.75 };
        shaft || head
    };
    let mut out = Vec::with_capacity((n * n) as usize);
    for py in 0..n {
        for px in 0..n {
            let mut hit = 0;
            for sy in 0..SUB {
                for sx in 0..SUB {
                    let at = |p: i32, s: i32| (p as f32 + (s as f32 + 0.5) / SUB as f32) / n as f32;
                    hit += painted(at(px, sx), at(py, sy)) as i32;
                }
            }
            out.push((hit * 255 / (SUB * SUB)) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_temperature_has_its_part_cut_into_the_thermometer() {
        for n in [13, 16, 17, 20, 24, 32] {
            let at = |icon: &[u8], x: i32, y: i32| icon[((y * n / 16) * n + x * n / 16) as usize];
            let all: Vec<_> = [(Icon::Cpu, None), (Icon::Gpu, None), (Icon::Disk, None), (Icon::Disk, Some(1)), (Icon::Disk, Some(2))].map(|(part, number)| warm(part, number, n)).into();
            for (i, icon) in all.iter().enumerate() {
                assert_eq!(icon.len(), (n * n) as usize);
                assert!(all[..i].iter().all(|other| other != icon), "{n} px, {i}");
                // The bulb on the left is whole.
                assert!(at(icon, 2, 12) > 200, "{n} px, {i}");
            }
        }
        // Every number up to 99 is told apart; there is no 0 and no 100.
        for n in [13, 16, 20, 24, 32] {
            let all: std::collections::HashSet<_> = (0..=99).map(|d| warm(Icon::Disk, Some(d), n)).collect();
            assert_eq!(all.len(), 100, "{n} px");
        }
        // Clear between the bulb and the part.
        assert_eq!((3..6).map(|x| warm(Icon::Gpu, None, 16)[12 * 16 + x]).collect::<Vec<_>>(), [255, 0, 255]);
        assert!([0, 100].iter().all(|&d| warm(Icon::Disk, Some(d), 16) == warm(Icon::Disk, None, 16)));
        assert!(TUBE.iter().all(|r| r.len() == 8) && CHIP.iter().all(|r| r.len() == 9) && CARD.iter().chain(&DRIVE).all(|r| r.len() == 10));
    }

    #[test]
    fn each_speed_arrow_has_its_head_on_its_own_end() {
        let (down, up) = (arrow(false, 24), arrow(true, 24));
        let row = |a: &[u8], y: usize| (0..24).filter(|&x| a[y * 24 + x] > 0).count();
        assert!(row(&down, 16) > row(&down, 4));
        assert!(row(&up, 8) > row(&up, 20));
    }

    #[test]
    fn every_component_has_its_own_icon() {
        let icons = [Icon::Cpu, Icon::Gpu, Icon::Memory, Icon::Thermometer, Icon::Disk].map(|k| icon(k, 16));
        for (n, i) in icons.iter().enumerate() {
            assert_eq!(i.len(), 256);
            let inked = i.iter().filter(|&&a| a > 100).count();
            assert!((30..200).contains(&inked), "{inked}");
            assert!(icons[..n].iter().all(|other| other != i));
        }
    }
}
