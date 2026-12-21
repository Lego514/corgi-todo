//! 柯基鐘上的柯基：用向量手繪，和 App 圖示是同一張臉。
//! 座標沿用 assets/logo.svg 的 512×512 畫布，畫的時候再縮放。

use crate::theme;
use eframe::egui::{Color32, Painter, Pos2, Rect, Rounding, Shape, Stroke, Vec2};

/// 臉在 logo 畫布上的中心點。
const ORIGIN: Pos2 = Pos2::new(256.0, 252.0);
const CANVAS_WIDTH: f32 = 512.0;
const CURVE_STEPS: usize = 12;

const EAR_INNER: Color32 = Color32::from_rgb(0xf6, 0xcf, 0xb4);
const TONGUE: Color32 = Color32::from_rgb(0xe8, 0x83, 0x7a);

type Point = (f32, f32);
/// 一段三次貝茲曲線：兩個控制點加終點（起點是上一段的終點）。
type Curve = [Point; 3];

const EAR_OUTER: (Point, [Curve; 2]) = (
    (96.0, 250.0),
    [
        [(70.0, 150.0), (96.0, 72.0), (140.0, 58.0)],
        [(190.0, 70.0), (232.0, 130.0), (240.0, 200.0)],
    ],
);
const EAR_INNER_PATH: (Point, [Curve; 2]) = (
    (124.0, 214.0),
    [
        [(112.0, 152.0), (126.0, 106.0), (146.0, 94.0)],
        [(176.0, 108.0), (198.0, 148.0), (206.0, 194.0)],
    ],
);
const FACE: (Point, [Curve; 4]) = (
    (256.0, 150.0),
    [
        [(360.0, 150.0), (428.0, 214.0), (428.0, 296.0)],
        [(428.0, 386.0), (350.0, 446.0), (256.0, 446.0)],
        [(162.0, 446.0), (84.0, 386.0), (84.0, 296.0)],
        [(84.0, 214.0), (152.0, 150.0), (256.0, 150.0)],
    ],
);

#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    /// 還沒開始：瞇眼笑，嘴巴是打勾。
    Idle,
    /// 專心中：睜大眼睛盯著你。
    Focus,
    /// 暫停：眼睛變成兩條線，等你回來。
    Paused,
    /// 休息：瞇眼吐舌頭。
    Break,
}

struct Pen<'a> {
    painter: &'a Painter,
    center: Pos2,
    scale: f32,
}

impl Pen<'_> {
    fn at(&self, (x, y): Point) -> Pos2 {
        self.center + (Pos2::new(x, y) - ORIGIN) * self.scale
    }

    fn stroke(&self, width: f32) -> Stroke {
        Stroke::new((width * self.scale).max(1.5), theme::INK)
    }

    fn filled_path<const N: usize>(&self, (start, curves): &(Point, [Curve; N]), mirror: bool, fill: Color32) {
        let flip = |(x, y): Point| if mirror { (CANVAS_WIDTH - x, y) } else { (x, y) };
        let mut points = vec![self.at(flip(*start))];
        let mut from = *start;
        for [c1, c2, to] in curves {
            for step in 1..=CURVE_STEPS {
                let t = step as f32 / CURVE_STEPS as f32;
                points.push(self.at(flip(cubic(from, *c1, *c2, *to, t))));
            }
            from = *to;
        }
        self.painter.add(Shape::convex_polygon(points, fill, Stroke::NONE));
    }

    fn ellipse(&self, center: Point, radii: Point, fill: Color32) {
        let radius = Vec2::new(radii.0, radii.1) * self.scale;
        self.painter.add(Shape::ellipse_filled(self.at(center), radius, fill));
    }

    /// 一條從 `from` 經過控制點 `bend` 彎到 `to` 的弧線。
    fn arc(&self, from: Point, bend: Point, to: Point, width: f32) {
        let points: Vec<Pos2> = (0..=CURVE_STEPS)
            .map(|step| {
                let t = step as f32 / CURVE_STEPS as f32;
                let u = 1.0 - t;
                let x = u * u * from.0 + 2.0 * u * t * bend.0 + t * t * to.0;
                let y = u * u * from.1 + 2.0 * u * t * bend.1 + t * t * to.1;
                self.at((x, y))
            })
            .collect();
        self.painter.add(Shape::line(points, self.stroke(width)));
    }

    fn eyes(&self, mood: Mood) {
        for x in [178.0_f32, 334.0] {
            match mood {
                Mood::Idle | Mood::Break => self.arc((x - 28.0, 268.0), (x, 240.0), (x + 28.0, 268.0), 15.0),
                Mood::Paused => self.arc((x - 26.0, 262.0), (x, 262.0), (x + 26.0, 262.0), 15.0),
                Mood::Focus => {
                    self.ellipse((x, 258.0), (19.0, 22.0), theme::INK);
                    self.ellipse((x + 6.0, 250.0), (6.0, 6.0), theme::SHEET);
                }
            }
        }
    }

    fn mouth(&self, mood: Mood) {
        match mood {
            Mood::Idle => {
                let check = [(206.0, 384.0), (244.0, 418.0), (318.0, 366.0)].map(|p| self.at(p));
                self.painter.add(Shape::line(check.to_vec(), self.stroke(20.0)));
            }
            Mood::Break => {
                self.ellipse((256.0, 404.0), (24.0, 30.0), TONGUE);
                self.arc((212.0, 380.0), (256.0, 404.0), (300.0, 380.0), 15.0);
            }
            Mood::Focus | Mood::Paused => self.arc((228.0, 390.0), (256.0, 406.0), (284.0, 390.0), 15.0),
        }
    }
}

fn cubic(p0: Point, p1: Point, p2: Point, p3: Point, t: f32) -> Point {
    let u = 1.0 - t;
    let blend = |a: f32, b: f32, c: f32, d: f32| {
        u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
    };
    (blend(p0.0, p1.0, p2.0, p3.0), blend(p0.1, p1.1, p2.1, p3.1))
}

/// 以 `center` 為臉的中心畫一隻柯基，`width` 是臉的寬度（不含耳朵往上凸出的部分）。
pub fn paint(painter: &Painter, center: Pos2, width: f32, mood: Mood) {
    const FACE_WIDTH: f32 = 344.0;
    let pen = Pen { painter, center, scale: width / FACE_WIDTH };

    for mirror in [false, true] {
        pen.filled_path(&EAR_OUTER, mirror, theme::FUR);
        pen.filled_path(&EAR_INNER_PATH, mirror, EAR_INNER);
    }
    pen.filled_path(&FACE, false, theme::FUR);

    // 白色額線 + 口鼻
    let blaze = Rect::from_min_max(pen.at((232.0, 152.0)), pen.at((280.0, 310.0)));
    painter.rect_filled(blaze, Rounding::same(22.0 * pen.scale), theme::SHEET);
    pen.ellipse((256.0, 362.0), (110.0, 84.0), theme::SHEET);

    pen.eyes(mood);
    pen.ellipse((256.0, 326.0), (30.0, 24.0), theme::INK);
    pen.mouth(mood);
}
