//! Aspetto: colori, font, icone e controlli di base.
use egui::*;
pub use egui_phosphor::regular as ic;
use std::sync::Arc;

pub const BG0: Color32 = Color32::from_rgb(14, 15, 19);
pub const BG1: Color32 = Color32::from_rgb(21, 23, 29);
pub const BG2: Color32 = Color32::from_rgb(31, 34, 42);
pub const BG3: Color32 = Color32::from_rgb(44, 48, 60);
pub const LINE: Color32 = Color32::from_rgb(38, 41, 51);
pub const TEXT: Color32 = Color32::from_rgb(226, 229, 237);
pub const DIM: Color32 = Color32::from_rgb(150, 156, 173);
pub const FAINT: Color32 = Color32::from_rgb(104, 111, 130);
pub const ACC: Color32 = Color32::from_rgb(255, 126, 51);
pub const HOT: Color32 = Color32::from_rgb(255, 200, 96);
pub const GOOD: Color32 = Color32::from_rgb(88, 208, 142);
pub const WARN: Color32 = Color32::from_rgb(244, 186, 82);
pub const BAD: Color32 = Color32::from_rgb(244, 104, 96);
/// Riga o elemento scelto: colore pieno, uguale su ogni scheda grafica.
pub const SEL: Color32 = Color32::from_rgb(62, 41, 33);
pub const AX: [Color32; 3] = [Color32::from_rgb(240, 92, 92), Color32::from_rgb(120, 205, 96), Color32::from_rgb(84, 146, 255)];

pub fn semi(s: f32) -> FontId { FontId::new(s, FontFamily::Name("semi".into())) }
pub fn med(s: f32) -> FontId { FontId::new(s, FontFamily::Name("med".into())) }
pub fn txt(s: f32) -> FontId { FontId::proportional(s) }
pub fn mono(s: f32) -> FontId { FontId::monospace(s) }
pub fn alpha(c: Color32, a: f32) -> Color32 { let k = a.clamp(0.0, 1.0); Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (255.0 * k) as u8) }
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 { let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8; Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b())) }
pub fn rgb(v: glam::Vec3) -> Color32 { let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8; Color32::from_rgb(f(v.x), f(v.y), f(v.z)) }

pub fn install(ctx: &Context, scale: f32) {
    let mut f = FontDefinitions::default(); let mut put = |n: &str, d: FontData| { f.font_data.insert(n.into(), Arc::new(d)); };
    put("inter", FontData::from_static(include_bytes!("../../assets/Inter-Regular.otf"))); put("inter_m", FontData::from_static(include_bytes!("../../assets/Inter-Medium.otf"))); put("inter_s", FontData::from_static(include_bytes!("../../assets/Inter-SemiBold.otf"))); put("jbm", FontData::from_static(include_bytes!("../../assets/JetBrainsMono-Regular.ttf"))); put("ph", egui_phosphor::Variant::Regular.font_data());
    let tail: Vec<String> = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default(); let mut fam = |k: FontFamily, n: &str| { let mut v = vec![n.to_string(), "ph".to_string()]; v.extend(tail.iter().cloned()); f.families.insert(k, v); };
    fam(FontFamily::Proportional, "inter"); fam(FontFamily::Name("med".into()), "inter_m"); fam(FontFamily::Name("semi".into()), "inter_s"); fam(FontFamily::Monospace, "jbm"); ctx.set_fonts(f);
    let mut s = Style::default(); s.text_styles = [(TextStyle::Small, txt(11.0)), (TextStyle::Body, txt(12.5)), (TextStyle::Button, med(12.5)), (TextStyle::Heading, semi(16.0)), (TextStyle::Monospace, mono(12.0))].into();
    s.spacing.item_spacing = vec2(6.0, 5.0); s.spacing.button_padding = vec2(9.0, 4.0); s.spacing.interact_size = vec2(28.0, 23.0); s.spacing.menu_margin = Margin::same(6); s.spacing.scroll = style::ScrollStyle { bar_width: 7.0, floating: true, floating_allocated_width: 6.0, handle_min_length: 24.0, ..style::ScrollStyle::floating() }; s.spacing.combo_height = 340.0; s.spacing.tooltip_width = 320.0; s.interaction.tooltip_delay = 0.45; s.interaction.selectable_labels = false; s.animation_time = 0.08;
    let mut v = Visuals::dark(); v.panel_fill = BG1; v.window_fill = Color32::from_rgb(26, 28, 36); v.extreme_bg_color = Color32::from_rgb(12, 13, 17); v.faint_bg_color = BG2; v.window_stroke = Stroke::new(1.0_f32, BG3); v.window_corner_radius = 9.into(); v.menu_corner_radius = 8.into(); v.window_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(150) }; v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(130) };
    v.selection.bg_fill = mix(BG2, ACC, 0.34); v.selection.stroke = Stroke::new(1.0_f32, TEXT); v.hyperlink_color = HOT; v.override_text_color = None; v.striped = false; v.slider_trailing_fill = true;
    let w = |bg: Color32, fg: Color32, st: Color32| style::WidgetVisuals { bg_fill: bg, weak_bg_fill: bg, bg_stroke: Stroke::new(1.0_f32, st), corner_radius: 5.into(), fg_stroke: Stroke::new(1.0_f32, fg), expansion: 0.0 };
    v.widgets.noninteractive = w(BG1, TEXT, LINE); v.widgets.inactive = w(BG2, TEXT, Color32::TRANSPARENT); v.widgets.hovered = w(BG3, Color32::WHITE, Color32::TRANSPARENT); v.widgets.active = w(mix(BG3, ACC, 0.35), Color32::WHITE, Color32::TRANSPARENT); v.widgets.open = w(BG3, Color32::WHITE, Color32::TRANSPARENT); s.visuals = v; ctx.set_theme(ThemePreference::Dark); let s = Arc::new(s); for t in [Theme::Dark, Theme::Light] { ctx.set_style_of(t, s.clone()); } ctx.send_viewport_cmd(ViewportCommand::SetTheme(SystemTheme::Dark)); ctx.set_zoom_factor(scale.clamp(0.6, 2.5));
}

pub fn kind_icon(k: &str) -> &'static str { match k { "emitter" => ic::SPARKLE, "mesh" => ic::CUBE, "beam" => ic::LINE_SEGMENT, "lightning" => ic::LIGHTNING, "trail" => ic::WIND, "light" => ic::LIGHTBULB, "null" => ic::CROSSHAIR_SIMPLE, "debris" => ic::SHAPES, "crater" => ic::MOUNTAINS, "rig" => ic::PERSON_SIMPLE_RUN, "afterimage" => ic::USERS, "highlight" => ic::SELECTION_BACKGROUND, "camera" => ic::VIDEO_CAMERA, "screen" => ic::MONITOR, "sound" => ic::SPEAKER_HIGH, "event" => ic::FLAG, _ => ic::CIRCLE } }
pub fn kind_col(k: &str) -> Color32 { match k { "emitter" => Color32::from_rgb(255, 146, 84), "mesh" => Color32::from_rgb(96, 170, 255), "beam" | "lightning" | "trail" => Color32::from_rgb(150, 132, 255), "light" => Color32::from_rgb(255, 214, 100), "debris" | "crater" => Color32::from_rgb(204, 160, 116), "rig" | "afterimage" | "highlight" => Color32::from_rgb(110, 212, 150), "camera" | "screen" => Color32::from_rgb(236, 126, 204), _ => Color32::from_rgb(158, 168, 188) } }
pub fn cat_col(c: &str) -> Color32 { match c { "Generatori" => Color32::from_rgb(96, 170, 255), "Forme VFX" => Color32::from_rgb(255, 146, 84), "Pattern" => Color32::from_rgb(120, 205, 200), "Distorsioni" => Color32::from_rgb(176, 132, 255), "Filtri" => Color32::from_rgb(236, 126, 204), "Colore" => Color32::from_rgb(255, 214, 100), "Combina" => Color32::from_rgb(110, 212, 150), "Tempo" => Color32::from_rgb(244, 104, 96), _ => Color32::from_rgb(158, 168, 188) } }

/// Pulsante quadrato con sola icona.
pub fn icon_btn(ui: &mut Ui, i: &str, tip: &str, on: bool) -> Response { icon_btn_s(ui, i, tip, on, 26.0) }
pub fn icon_btn_s(ui: &mut Ui, i: &str, tip: &str, on: bool, s: f32) -> Response { let (r, p) = ui.allocate_exact_size(vec2(s, s), Sense::click()); let en = ui.is_enabled(); let bg = if on { mix(BG1, ACC, 0.20) } else if p.is_pointer_button_down_on() { BG3 } else if p.hovered() { BG2 } else { Color32::TRANSPARENT }; ui.painter().rect_filled(r, 5.0, bg); ui.painter().text(r.center(), Align2::CENTER_CENTER, i, txt(s * 0.6), if !en { FAINT } else if on { ACC } else if p.hovered() { Color32::WHITE } else { DIM }); if tip.is_empty() { p } else { p.on_hover_text(tip) } }
pub fn primary(ui: &mut Ui, t: &str) -> Response { ui.add(Button::new(RichText::new(t).font(semi(12.5)).color(Color32::from_rgb(28, 14, 6))).fill(ACC).corner_radius(6.0).min_size(vec2(0.0, 27.0))) }
pub fn soft(ui: &mut Ui, t: &str) -> Response { ui.add(Button::new(RichText::new(t).font(med(12.5))).fill(BG2).corner_radius(6.0).min_size(vec2(0.0, 26.0))) }
pub fn head(ui: &mut Ui, t: &str) { ui.add_space(2.0); ui.label(RichText::new(t).font(semi(12.5)).color(TEXT)); }
pub fn hint(ui: &mut Ui, t: &str) { ui.add(Label::new(RichText::new(t).font(txt(11.5)).color(FAINT)).wrap()); }
pub fn pill(ui: &mut Ui, t: &str, c: Color32) -> Response { let g = ui.painter().layout_no_wrap(t.into(), med(11.0), c); let (r, p) = ui.allocate_exact_size(g.size() + vec2(18.0, 6.0), Sense::click()); ui.painter().rect_filled(r, r.height() / 2.0, mix(BG0, c, if p.hovered() { 0.26 } else { 0.17 })); ui.painter().galley(r.center() - g.size() / 2.0, g, c); p }
/// Scelta tra poche opzioni affiancate.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, v: &mut T, o: &[(T, &str)], w: f32) -> bool { let mut ch = false; let n = o.len() as f32; let (r, _) = ui.allocate_exact_size(vec2(w, 23.0), Sense::hover()); ui.painter().rect_filled(r, 5.0, BG2); for (i, (k, t)) in o.iter().enumerate() { let c = Rect::from_min_size(r.min + vec2(w / n * i as f32, 0.0), vec2(w / n, 23.0)); let p = ui.interact(c, ui.id().with(("seg", r.min.x as i32, r.min.y as i32, i)), Sense::click()); let on = *v == *k; if on { ui.painter().rect_filled(c.shrink(2.0), 4.0, mix(BG2, ACC, 0.24)); } else if p.hovered() { ui.painter().rect_filled(c.shrink(2.0), 4.0, BG3); } ui.painter().with_clip_rect(c).text(c.center(), Align2::CENTER_CENTER, *t, med(11.5), if on { HOT } else { DIM }); if p.clicked() && !on { *v = *k; ch = true; } } ch }
pub fn toggle(ui: &mut Ui, v: &mut bool) -> Response { let (r, mut p) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click()); if p.clicked() { *v = !*v; p.mark_changed(); } let t = ui.ctx().animate_bool_responsive(p.id, *v); ui.painter().rect_filled(r, 9.0, mix(BG3, ACC, t)); ui.painter().circle_filled(pos2(r.left() + 9.0 + 14.0 * t, r.center().y), 6.5, if *v { Color32::WHITE } else { DIM }); p }
/// Sezione richiudibile con titolo.
pub fn section(ui: &mut Ui, id: impl std::hash::Hash, title: &str, open: bool, body: impl FnOnce(&mut Ui)) { let id = ui.make_persistent_id(id); let mut on = ui.data_mut(|d| *d.get_persisted_mut_or(id, open)); let w = ui.available_width(); let (r, p) = ui.allocate_exact_size(vec2(w, 25.0), Sense::click()); if p.clicked() { on = !on; ui.data_mut(|d| d.insert_persisted(id, on)); } if p.hovered() { ui.painter().rect_filled(r, 5.0, BG2); } ui.painter().text(r.left_center() + vec2(8.0, 0.0), Align2::CENTER_CENTER, if on { ic::CARET_DOWN } else { ic::CARET_RIGHT }, txt(11.0), FAINT); ui.painter().text(r.left_center() + vec2(18.0, 0.0), Align2::LEFT_CENTER, title, semi(12.0), if on { TEXT } else { DIM }); if on { ui.add_space(1.0); body(ui); ui.add_space(6.0); } }
pub fn sep(ui: &mut Ui) { let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover()); ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0_f32, LINE)); }
/// Riga cliccabile di un elenco.
pub fn row(ui: &mut Ui, icon: &str, ic_col: Color32, text: &str, sel: bool, h: f32) -> Response { let (r, p) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag()); ui.painter().rect_filled(r, 5.0, if sel { SEL } else if p.hovered() { BG2 } else { Color32::TRANSPARENT }); ui.painter().text(r.left_center() + vec2(13.0, 0.0), Align2::CENTER_CENTER, icon, txt(14.0), ic_col); ui.painter().with_clip_rect(r.shrink2(vec2(4.0, 0.0))).text(r.left_center() + vec2(26.0, 0.0), Align2::LEFT_CENTER, text, if sel { med(12.5) } else { txt(12.5) }, if sel { Color32::WHITE } else { TEXT }); p }
/// Scorciatoia da tastiera: usa i modificatori registrati nell'evento, quindi funziona anche se i tasti vengono premuti e lasciati nello stesso fotogramma.
pub fn hit(ctx: &Context, m: Modifiers, k: Key) -> bool { ctx.input_mut(|i| i.consume_key(m, k)) }
pub const CMD: Modifiers = Modifiers::COMMAND;
pub const NO: Modifiers = Modifiers::NONE;
/// Stellina dei preferiti: piena quando è attiva.
pub fn stella(p: &Painter, c: Pos2, r: f32, piena: bool, col: Color32) { let v: Vec<Pos2> = (0..10).map(|i| { let a = i as f32 * std::f32::consts::PI / 5.0; let q = if i % 2 == 0 { r } else { r * 0.46 }; c + vec2(a.sin(), -a.cos()) * q }).collect(); if piena { let mut m = Mesh::default(); m.colored_vertex(c, col); for q in &v { m.colored_vertex(*q, col); } for i in 0..10u32 { m.add_triangle(0, 1 + i, 1 + (i + 1) % 10); } p.add(Shape::mesh(m)); } p.add(Shape::closed_line(v, Stroke::new(if piena { 0.8 } else { 1.2_f32 }, col))); }
