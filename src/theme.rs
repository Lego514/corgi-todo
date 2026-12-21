//! 外觀：顏色、字體、以及手繪的腳印和圓環。

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, RichText, Shape,
    Stroke, TextStyle, Vec2,
};
use std::f32::consts::TAU;
use std::fs::File;

pub const PAPER: Color32 = Color32::from_rgb(0xf5, 0xec, 0xdb);
pub const PAPER_DEEP: Color32 = Color32::from_rgb(0xe6, 0xd7, 0xbb);
pub const SHEET: Color32 = Color32::from_rgb(0xfb, 0xf6, 0xea);
pub const INK: Color32 = Color32::from_rgb(0x33, 0x27, 0x1f);
pub const INK_SOFT: Color32 = Color32::from_rgb(0x7b, 0x6a, 0x5b);
pub const INK_FADED: Color32 = Color32::from_rgb(0xb0, 0xa1, 0x90);
pub const FUR: Color32 = Color32::from_rgb(0xe0, 0x7b, 0x1f);
pub const FUR_DEEP: Color32 = Color32::from_rgb(0xa8, 0x52, 0x0b);
pub const TEAL: Color32 = Color32::from_rgb(0x2b, 0x8c, 0x86);
pub const SEAL: Color32 = Color32::from_rgb(0xb2, 0x3a, 0x2a);
pub const SEAL_TINT: Color32 = Color32::from_rgb(0xf0, 0xe0, 0xcf);

const BOLD_FAMILY: &str = "bold";
const REGULAR_FONT: (&str, &str) = ("jhenghei", r"C:\Windows\Fonts\msjh.ttc");
const BOLD_FONT: (&str, &str) = ("jhenghei-bold", r"C:\Windows\Fonts\msjhbd.ttc");
const RING_SEGMENTS: usize = 96;

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD_FAMILY.into()))
}

pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(bold_font(size))
}

pub fn soft(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).size(size).color(INK_SOFT)
}

/// 把系統字體對映進記憶體而不是整份讀進來：兩個字體檔共 35 MB，
/// 對映後只有實際用到的字形頁面才會佔用記憶體。
fn map_system_font(path: &str) -> Option<FontData> {
    let file = File::open(path).ok()?;
    // SAFETY: 對映的是唯讀的系統字體檔，執行期間不會被改寫。
    let mapped = unsafe { memmap2::Mmap::map(&file) }.ok()?;
    let leaked: &'static memmap2::Mmap = Box::leak(Box::new(mapped));
    Some(FontData::from_static(&leaked[..]))
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let fallback: Vec<String> =
        fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut regular_stack = fallback.clone();
    let mut bold_stack = fallback;

    // 找不到正黑體就退回 egui 內建字體（中文會缺字，但程式仍能開）
    if let Some(data) = map_system_font(REGULAR_FONT.1) {
        fonts.font_data.insert(REGULAR_FONT.0.to_owned(), data);
        regular_stack.insert(0, REGULAR_FONT.0.to_owned());
        bold_stack.insert(0, REGULAR_FONT.0.to_owned());
    }
    if let Some(data) = map_system_font(BOLD_FONT.1) {
        fonts.font_data.insert(BOLD_FONT.0.to_owned(), data);
        bold_stack.insert(0, BOLD_FONT.0.to_owned());
    }
    fonts.families.insert(FontFamily::Proportional, regular_stack.clone());
    fonts.families.insert(FontFamily::Monospace, regular_stack);
    fonts.families.insert(FontFamily::Name(BOLD_FAMILY.into()), bold_stack);
    ctx.set_fonts(fonts);
}

pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);

    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = PAPER;
    style.visuals.window_fill = PAPER;
    style.visuals.extreme_bg_color = SHEET;
    style.visuals.override_text_color = Some(INK);
    style.visuals.selection.bg_fill = Color32::from_rgb(0xf3, 0xc9, 0x9b);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, INK);
    style.visuals.hyperlink_color = FUR_DEEP;

    let widgets = &mut style.visuals.widgets;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, PAPER_DEEP);
    widgets.inactive.weak_bg_fill = SHEET;
    widgets.inactive.bg_fill = SHEET;
    widgets.inactive.bg_stroke = Stroke::new(1.0_f32, INK_SOFT);
    widgets.hovered.weak_bg_fill = PAPER_DEEP;
    widgets.hovered.bg_stroke = Stroke::new(1.0_f32, INK);
    widgets.active.weak_bg_fill = PAPER_DEEP;
    for visuals in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
        visuals.rounding = egui::Rounding::same(14.0);
        visuals.fg_stroke = Stroke::new(1.0_f32, INK);
    }

    style.spacing.item_spacing = Vec2::new(8.0, 5.0);
    style.spacing.button_padding = Vec2::new(14.0, 5.0);
    style.spacing.scroll.bar_width = 8.0;
    style.text_styles = [
        (TextStyle::Heading, FontId::new(30.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(14.0, FontFamily::Monospace)),
    ]
    .into();
    ctx.set_style(style);
}

/// 一個腳印：一塊掌墊加四個趾頭。`size` 是整個腳印的寬度。
pub fn paint_paw(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let pad_center = center + Vec2::new(0.0, 0.17 * size);
    painter.add(Shape::ellipse_filled(pad_center, Vec2::new(0.25 * size, 0.2 * size), color));
    let toes = [(-0.33, -0.06), (-0.12, -0.28), (0.12, -0.28), (0.33, -0.06)];
    for (dx, dy) in toes {
        let toe = center + Vec2::new(dx * size, dy * size);
        painter.add(Shape::ellipse_filled(toe, Vec2::new(0.095 * size, 0.125 * size), color));
    }
}

/// 從 12 點鐘方向順時針畫一段圓弧，`fraction` 是 0 到 1。
pub fn paint_ring(painter: &Painter, center: Pos2, radius: f32, fraction: f32, stroke: Stroke) {
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction <= 0.0 {
        return;
    }
    let steps = ((RING_SEGMENTS as f32 * fraction).ceil() as usize).max(2);
    let points: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let angle = -TAU / 4.0 + TAU * fraction * (i as f32 / steps as f32);
            center + radius * Vec2::new(angle.cos(), angle.sin())
        })
        .collect();
    painter.add(Shape::line(points, stroke));
}
