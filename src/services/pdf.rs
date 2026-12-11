

use crate::error::{AppError, AppResult};
use crate::models::{BookmakerRef, EventComparison, MarketComparison, OutcomeComparison};
use printpdf::*;

const FONT_BYTES: &[u8] = include_bytes!("../../assets/fonts/DejaVuSans.ttf");

const PAGE_W: f32 = 297.0;
const PAGE_H: f32 = 210.0;
const MARGIN: f32 = 12.0;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN;
const FIRST_COL_W: f32 = 55.0;
const HEADER_H: f32 = 8.0;
const SECTION_H: f32 = 7.5;
const ROW_H: f32 = 7.5;
const BOTTOM: f32 = 18.0;
const MM_PER_PT: f32 = 0.352_778;
const MAX_BOOKMAKERS_PER_PAGE: usize = 8;

// Цвета в долях 0..1.
const DARK: (f32, f32, f32) = (0.059, 0.090, 0.165); // #0f172a
const MUTED: (f32, f32, f32) = (0.278, 0.333, 0.412); // #475569
const ACCENT: (f32, f32, f32) = (0.145, 0.388, 0.922); // #2563eb
const GREEN: (f32, f32, f32) = (0.086, 0.639, 0.290); // #16a34a
const GREEN_BG: (f32, f32, f32) = (0.863, 0.988, 0.906); // #dcfce7
const HEADER_BG: (f32, f32, f32) = (0.886, 0.910, 0.941); // #e2e8f0
const SECTION_BG: (f32, f32, f32) = (0.945, 0.961, 0.976); // #f1f5f9
const BORDER: (f32, f32, f32) = (0.796, 0.835, 0.882); // #cbd5e1

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

/// Собирает PDF-отчёт по готовой сводке. Возвращает байты документа.
pub fn render_comparison(comparison: &EventComparison, max_age_seconds: i64) -> AppResult<Vec<u8>> {
    let mut font_warnings = Vec::new();
    let font = ParsedFont::from_bytes(FONT_BYTES, 0, &mut font_warnings).ok_or_else(|| {
        AppError::Internal(format!(
            "не удалось разобрать шрифт отчёта: {font_warnings:?}"
        ))
    })?;

    let mut doc = PdfDocument::new("Сравнение коэффициентов");
    let font_id = doc.add_font(&font);

    let chunks: Vec<&[BookmakerRef]> = if comparison.bookmakers.is_empty() {
        vec![&[]]
    } else {
        comparison
            .bookmakers
            .chunks(MAX_BOOKMAKERS_PER_PAGE)
            .collect()
    };

    let mut renderer = Renderer {
        font: &font,
        font_id,
        pages: Vec::new(),
        ops: Vec::new(),
        y: 0.0,
        page_no: 0,
        page_open: false,
        columns: Vec::new(),
        chunk_note: String::new(),
        event: &comparison.event,
        generated_at: comparison.generated_at,
        max_age_seconds,
    };

    for (index, chunk) in chunks.iter().enumerate() {
        renderer.end_page();
        renderer.columns = chunk.to_vec();
        renderer.chunk_note = if chunks.len() > 1 {
            let from = index * MAX_BOOKMAKERS_PER_PAGE + 1;
            let to = from + chunk.len() - 1;
            format!("БК {from}–{to} из {}", comparison.bookmakers.len())
        } else {
            String::new()
        };
        renderer.begin_page();

        if comparison.markets.is_empty() {
            renderer.ensure(SECTION_H);
            renderer.draw_note("В событии пока нет рынков и коэффициентов.");
            continue;
        }

        for market in &comparison.markets {
            let needed = SECTION_H + ROW_H * market.outcomes.len().min(3) as f32;
            renderer.ensure(needed);
            renderer.draw_market(market);
            for outcome in &market.outcomes {
                renderer.ensure(ROW_H);
                renderer.draw_outcome(outcome);
            }
            renderer.y -= 1.0;
        }

        if comparison.bookmakers.is_empty() {
            renderer.draw_note("Активные букмекерские конторы не найдены.");
        }
    }
    renderer.end_page();

    let mut warnings = Vec::new();
    doc.with_pages(renderer.pages);
    let bytes = doc.save(&PdfSaveOptions::default(), &mut warnings);
    for warning in warnings {
        tracing::debug!("PDF: {}", warning.msg);
    }
    Ok(bytes)
}

struct Renderer<'a> {
    font: &'a ParsedFont,
    font_id: FontId,
    pages: Vec<PdfPage>,
    ops: Vec<Op>,
    /// Верх текущей строки, мм от нижнего края.
    y: f32,
    page_no: usize,
    page_open: bool,
    columns: Vec<BookmakerRef>,
    chunk_note: String,
    event: &'a crate::models::Event,
    generated_at: chrono::DateTime<chrono::Utc>,
    max_age_seconds: i64,
}

impl Renderer<'_> {
    fn begin_page(&mut self) {
        self.page_no += 1;
        self.page_open = true;
        self.ops.clear();
        self.draw_header();
        self.y = PAGE_H - 45.0;
        self.draw_table_header();
    }

    fn end_page(&mut self) {
        if !self.page_open {
            return;
        }
        self.draw_footer();
        self.pages.push(PdfPage::new(
            Mm(PAGE_W),
            Mm(PAGE_H),
            std::mem::take(&mut self.ops),
        ));
        self.page_open = false;
    }

    fn ensure(&mut self, needed_mm: f32) {
        if !self.page_open || self.y - needed_mm < BOTTOM {
            self.end_page();
            self.begin_page();
        }
    }

    fn draw_header(&mut self) {
        let event = self.event;
        let font = self.font;

        fill_rect(&mut self.ops, 0.0, PAGE_H - 5.0, PAGE_W, 5.0, ACCENT);

        draw_text(
            &mut self.ops,
            &self.font_id,
            font,
            "Сравнение коэффициентов",
            MARGIN,
            PAGE_H - 16.0,
            17.0,
            DARK,
            Align::Left,
        );

        let teams = format!("{} — {}", event.home_team_name, event.away_team_name);
        let teams = fit(font, &teams, 13.0, CONTENT_W);
        draw_text(
            &mut self.ops,
            &self.font_id,
            font,
            &teams,
            MARGIN,
            PAGE_H - 24.0,
            13.0,
            DARK,
            Align::Left,
        );

        let start = event.start_time.format("%d.%m.%Y %H:%M UTC");
        let left = format!("{} · начало {}", event.tournament_name, start);
        let left = fit(font, &left, 8.5, CONTENT_W * 0.6);
        draw_text(
            &mut self.ops,
            &self.font_id,
            font,
            &left,
            MARGIN,
            PAGE_H - 30.5,
            8.5,
            MUTED,
            Align::Left,
        );

        let generated = format!(
            "Сформировано: {}",
            self.generated_at.format("%d.%m.%Y %H:%M UTC")
        );
        draw_text(
            &mut self.ops,
            &self.font_id,
            font,
            &generated,
            PAGE_W - MARGIN,
            PAGE_H - 30.5,
            8.5,
            MUTED,
            Align::Right,
        );

        let legend = "Лучший коэффициент выделен зелёным; * — коэффициент устарел или недоступен";
        draw_text(
            &mut self.ops,
            &self.font_id,
            font,
            legend,
            MARGIN,
            PAGE_H - 36.5,
            7.5,
            MUTED,
            Align::Left,
        );

        if !self.chunk_note.is_empty() {
            draw_text(
                &mut self.ops,
                &self.font_id,
                font,
                &self.chunk_note,
                PAGE_W - MARGIN,
                PAGE_H - 36.5,
                7.5,
                ACCENT,
                Align::Right,
            );
        }

        draw_line(
            &mut self.ops,
            MARGIN,
            PAGE_H - 39.0,
            PAGE_W - MARGIN,
            PAGE_H - 39.0,
            BORDER,
        );
    }

    fn draw_table_header(&mut self) {
        let top = self.y;
        fill_rect(
            &mut self.ops,
            MARGIN,
            top - HEADER_H,
            CONTENT_W,
            HEADER_H,
            HEADER_BG,
        );
        draw_text(
            &mut self.ops,
            &self.font_id,
            self.font,
            "Исход",
            MARGIN + 2.0,
            top - 5.4,
            8.5,
            DARK,
            Align::Left,
        );

        let col_w = self.col_width();
        for (index, bookmaker) in self.columns.iter().enumerate() {
            let name = fit(self.font, &bookmaker.name, 7.5, col_w - 2.0);
            let center = MARGIN + FIRST_COL_W + col_w * index as f32 + col_w / 2.0;
            draw_text(
                &mut self.ops,
                &self.font_id,
                self.font,
                &name,
                center,
                top - 5.4,
                7.5,
                DARK,
                Align::Center,
            );
        }
        draw_line(
            &mut self.ops,
            MARGIN,
            top - HEADER_H,
            PAGE_W - MARGIN,
            top - HEADER_H,
            BORDER,
        );
        self.y = top - HEADER_H;
    }

    fn draw_market(&mut self, market: &MarketComparison) {
        let top = self.y;
        fill_rect(
            &mut self.ops,
            MARGIN,
            top - SECTION_H,
            CONTENT_W,
            SECTION_H,
            SECTION_BG,
        );
        let line = market
            .line
            .map(|line| format!(" · линия {line}"))
            .unwrap_or_default();
        let title = format!(
            "Рынок {} · период {}{}",
            market.market_type, market.period, line
        );
        draw_text(
            &mut self.ops,
            &self.font_id,
            self.font,
            &title,
            MARGIN + 2.0,
            top - 5.2,
            8.5,
            DARK,
            Align::Left,
        );
        draw_line(
            &mut self.ops,
            MARGIN,
            top - SECTION_H,
            PAGE_W - MARGIN,
            top - SECTION_H,
            BORDER,
        );
        self.y = top - SECTION_H;
    }

    fn draw_outcome(&mut self, outcome: &OutcomeComparison) {
        let top = self.y;
        let col_w = self.col_width();
        let baseline = top - 5.2;

        for (index, bookmaker) in self.columns.iter().enumerate() {
            let x = MARGIN + FIRST_COL_W + col_w * index as f32;
            let is_best = outcome
                .best
                .as_ref()
                .is_some_and(|best| best.bookmaker_id == bookmaker.id);

            let (text, color) = match outcome.prices.get(&bookmaker.id) {
                None => ("—".to_string(), MUTED),
                Some(price) if price.is_available && price.age_seconds <= self.max_age_seconds => {
                    let text = format!("{:.2}", price.value);
                    (text, if is_best { GREEN } else { DARK })
                }
                Some(price) => (format!("{:.2}*", price.value), MUTED),
            };

            if is_best {
                fill_rect(&mut self.ops, x, top - ROW_H, col_w, ROW_H, GREEN_BG);
            }
            draw_text(
                &mut self.ops,
                &self.font_id,
                self.font,
                &text,
                x + col_w / 2.0,
                baseline,
                8.5,
                color,
                Align::Center,
            );
        }

        let label = format!("{} ({})", outcome_label(&outcome.code), outcome.code);
        draw_text(
            &mut self.ops,
            &self.font_id,
            self.font,
            &label,
            MARGIN + 2.0,
            baseline,
            8.5,
            DARK,
            Align::Left,
        );

        draw_line(
            &mut self.ops,
            MARGIN,
            top - ROW_H,
            PAGE_W - MARGIN,
            top - ROW_H,
            BORDER,
        );
        self.y = top - ROW_H;
    }

    fn draw_note(&mut self, message: &str) {
        let top = self.y;
        draw_text(
            &mut self.ops,
            &self.font_id,
            self.font,
            message,
            MARGIN + 2.0,
            top - 5.2,
            9.0,
            MUTED,
            Align::Left,
        );
        self.y = top - ROW_H;
    }

    fn draw_footer(&mut self) {
        draw_line(&mut self.ops, MARGIN, 13.0, PAGE_W - MARGIN, 13.0, BORDER);
        draw_text(
            &mut self.ops,
            &self.font_id,
            self.font,
            "Odds Consolidation Service",
            MARGIN,
            7.5,
            7.5,
            MUTED,
            Align::Left,
        );
        draw_text(
            &mut self.ops,
            &self.font_id,
            self.font,
            &format!("Стр. {}", self.page_no),
            PAGE_W - MARGIN,
            7.5,
            7.5,
            MUTED,
            Align::Right,
        );
    }

    fn col_width(&self) -> f32 {
        let count = self.columns.len().max(1);
        (CONTENT_W - FIRST_COL_W) / count as f32
    }
}

fn outcome_label(code: &str) -> &str {
    match code {
        "1" => "П1",
        "2" => "П2",
        "X" | "x" | "draw" => "X",
        "over" => "ТБ",
        "under" => "ТМ",
        other => other,
    }
}

fn color(rgb: (f32, f32, f32)) -> Color {
    Color::Rgb(Rgb::new(rgb.0, rgb.1, rgb.2, None))
}

fn mm_to_pt(mm: f32) -> f32 {
    mm / MM_PER_PT
}

fn text_width_mm(font: &ParsedFont, text: &str, size_pt: f32) -> f32 {
    let units = font.units_per_em.max(1) as f32;
    let mut width = 0.0;
    for ch in text.chars() {
        let advance = font
            .lookup_glyph_index(ch as u32)
            .and_then(|gid| font.glyph_widths.get(&gid).copied())
            .map(f32::from)
            .unwrap_or(units * 0.5);
        width += advance;
    }
    width / units * size_pt * MM_PER_PT
}

fn fit(font: &ParsedFont, text: &str, size_pt: f32, max_width_mm: f32) -> String {
    if text_width_mm(font, text, size_pt) <= max_width_mm {
        return text.to_string();
    }
    let ellipsis = "…";
    let ellipsis_width = text_width_mm(font, ellipsis, size_pt);
    if ellipsis_width >= max_width_mm {
        return String::new();
    }
    let mut out = String::new();
    let mut width = 0.0;
    for ch in text.chars() {
        let chunk = ch.to_string();
        let chunk_width = text_width_mm(font, &chunk, size_pt);
        if width + chunk_width + ellipsis_width > max_width_mm {
            break;
        }
        out.push(ch);
        width += chunk_width;
    }
    out.push_str(ellipsis);
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    ops: &mut Vec<Op>,
    font_id: &FontId,
    font: &ParsedFont,
    text: &str,
    x_mm: f32,
    baseline_mm: f32,
    size_pt: f32,
    rgb: (f32, f32, f32),
    align: Align,
) {
    let width = text_width_mm(font, text, size_pt);
    let x = match align {
        Align::Left => x_mm,
        Align::Center => x_mm - width / 2.0,
        Align::Right => x_mm - width,
    };
    ops.push(Op::SetFillColor { col: color(rgb) });
    ops.push(Op::StartTextSection);
    ops.push(Op::SetFont {
        font: PdfFontHandle::External(font_id.clone()),
        size: Pt(size_pt),
    });
    ops.push(Op::SetTextCursor {
        pos: Point::new(Mm(x.max(0.0)), Mm(baseline_mm)),
    });
    ops.push(Op::ShowText {
        items: vec![TextItem::Text(text.to_string())],
    });
    ops.push(Op::EndTextSection);
}

fn fill_rect(ops: &mut Vec<Op>, x: f32, y: f32, width: f32, height: f32, rgb: (f32, f32, f32)) {
    ops.push(Op::SetFillColor { col: color(rgb) });
    ops.push(Op::DrawRectangle {
        rectangle: Rect {
            x: Pt(mm_to_pt(x)),
            y: Pt(mm_to_pt(y)),
            width: Pt(mm_to_pt(width)),
            height: Pt(mm_to_pt(height)),
            mode: Some(PaintMode::Fill),
            winding_order: None,
        },
    });
}

fn draw_line(ops: &mut Vec<Op>, x1: f32, y1: f32, x2: f32, y2: f32, rgb: (f32, f32, f32)) {
    ops.push(Op::SetOutlineColor { col: color(rgb) });
    ops.push(Op::SetOutlineThickness { pt: Pt(0.3) });
    ops.push(Op::DrawLine {
        line: Line {
            points: vec![
                LinePoint {
                    p: Point::new(Mm(x1), Mm(y1)),
                    bezier: false,
                },
                LinePoint {
                    p: Point::new(Mm(x2), Mm(y2)),
                    bezier: false,
                },
            ],
            is_closed: false,
        },
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{BestPrice, BookmakerPrice, Event, MarketComparison, OutcomeComparison};
    use chrono::{Duration, Utc};
    use std::collections::HashMap;
    use uuid::Uuid;

    #[test]
    fn report_with_many_rows_and_bookmakers_is_valid_pdf() {
        let now = Utc::now();
        let event = Event {
            id: Uuid::new_v4(),
            created_at: now,
            sport_id: 1,
            tournament_name: "РПЛ".into(),
            home_team_name: "Спартак Москва".into(),
            away_team_name: "Зенит".into(),
            tournament_id: 1,
            home_team_id: 1,
            away_team_id: 2,
            start_time: now + Duration::hours(2),
            status: "scheduled".into(),
            sources: vec![],
        };
        let bookmakers: Vec<BookmakerRef> = (0..10)
            .map(|i| BookmakerRef {
                id: Uuid::new_v4(),
                name: format!("Букмекер {i}"),
            })
            .collect();

        let markets: Vec<MarketComparison> = (0..12)
            .map(|i| {
                let outcomes = (0..4)
                    .map(|j| {
                        let mut prices = HashMap::new();
                        for (k, bookmaker) in bookmakers.iter().enumerate() {
                            prices.insert(
                                bookmaker.id,
                                BookmakerPrice {
                                    value: 1.5 + (i + j + k) as f64 / 100.0,
                                    collected_at: now,
                                    age_seconds: 0,
                                    is_available: true,
                                    event_url: None,
                                },
                            );
                        }
                        let best_bookmaker = &bookmakers[(i + j) % bookmakers.len()];
                        OutcomeComparison {
                            outcome_id: Uuid::new_v4(),
                            code: format!("outcome-{j}"),
                            prices,
                            best: Some(BestPrice {
                                bookmaker_id: best_bookmaker.id,
                                value: 2.0,
                            }),
                        }
                    })
                    .collect();
                MarketComparison {
                    market_id: Uuid::new_v4(),
                    market_type: format!("market-{i}"),
                    period: "regular".into(),
                    line: None,
                    outcomes,
                }
            })
            .collect();

        let comparison = EventComparison {
            event,
            generated_at: now,
            bookmakers,
            markets,
        };

        let bytes = render_comparison(&comparison, 300).expect("PDF собирается");
        assert!(bytes.starts_with(b"%PDF"));
        assert!(bytes.len() > 10_000, "ожидался непустой документ");
    }
}
