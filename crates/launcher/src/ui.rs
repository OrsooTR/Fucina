//! La finestra del launcher: immagine, novità, stato e un solo pulsante grande.
use crate::lavoro::{Banco, Comando, Fase, Lavoro, Vista, VERSIONE};
use crate::pacchetto::piu_nuova;
use crate::{rete, win};
use eframe::egui::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

const L: f32 = 900.0;
const A: f32 = 560.0;
const TESTATA: f32 = 315.0;

// gli stessi colori dell'app
const BG0: Color32 = Color32::from_rgb(14, 15, 19);
const BG2: Color32 = Color32::from_rgb(31, 34, 42);
const BG3: Color32 = Color32::from_rgb(44, 48, 60);
const LINEA: Color32 = Color32::from_rgb(38, 41, 51);
const TESTO: Color32 = Color32::from_rgb(226, 229, 237);
const SPENTO: Color32 = Color32::from_rgb(158, 164, 181);
const TENUE: Color32 = Color32::from_rgb(112, 119, 138);
const ACCESO: Color32 = Color32::from_rgb(255, 126, 51);
const CALDO: Color32 = Color32::from_rgb(255, 200, 96);
const BENE: Color32 = Color32::from_rgb(88, 208, 142);
const OCCHIO: Color32 = Color32::from_rgb(244, 186, 82);
const MALE: Color32 = Color32::from_rgb(244, 104, 96);

mod ic {
    pub const MENU: &str = "\u{E1FE}";
    pub const RIDUCI: &str = "\u{E32A}";
    pub const CHIUDI: &str = "\u{E4F6}";
    pub const CONTROLLA: &str = "\u{E094}";
    pub const INDIETRO: &str = "\u{E038}";
    pub const CARTELLA: &str = "\u{E256}";
    pub const REGISTRO: &str = "\u{E23A}";
    pub const GITHUB: &str = "\u{E576}";
    pub const LINK: &str = "\u{E2E2}";
    pub const CESTINO: &str = "\u{E4A6}";
    pub const SPUNTA: &str = "\u{E182}";
    pub const RIPARA: &str = "\u{E5D4}";
}

fn normale(s: f32) -> FontId { FontId::proportional(s) }
fn medio(s: f32) -> FontId { FontId::new(s, FontFamily::Name("medio".into())) }
fn forte(s: f32) -> FontId { FontId::new(s, FontFamily::Name("forte".into())) }
fn mescola(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
fn velato(c: Color32, a: f32) -> Color32 { c.gamma_multiply(a.clamp(0.0, 1.0)) }

pub fn apri(l: Lavoro) -> Result<(), String> {
    let icona = icona();
    let vp = ViewportBuilder::default().with_title(win::TITOLO).with_inner_size([L, A]).with_resizable(false).with_maximize_button(false).with_decorations(false).with_app_id("fucina-launcher").with_icon(icona);
    let opt = eframe::NativeOptions { viewport: vp, renderer: eframe::Renderer::Glow, centered: true, persist_window: false, ..Default::default() };
    eframe::run_native(win::TITOLO, opt, Box::new(move |cc| Ok(Box::new(Finestra::nuova(cc, l))))).map_err(|e| e.to_string())
}

/// L'icona si legge dal file .ico già dentro l'eseguibile dell'app: qui basta la versione PNG.
fn icona() -> IconData {
    let mut d = png_rgba(include_bytes!("../../app/assets/icona.png")).unwrap_or_default();
    IconData { width: d.0 as u32, height: d.1 as u32, rgba: std::mem::take(&mut d.2) }
}
fn png_rgba(b: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut r = png::Decoder::new(std::io::Cursor::new(b)).read_info().ok()?;
    let mut o = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut o).ok()?;
    (i.color_type == png::ColorType::Rgba && i.bit_depth == png::BitDepth::Eight).then(|| (i.width as usize, i.height as usize, o))
}

struct Finestra {
    banco: Banco,
    testata: Option<TextureHandle>,
    nata: Instant,
    menu: bool,
    collegamenti: bool,
    /// Conto alla rovescia dell'avvio automatico: parte una volta sola per apertura.
    conto: Option<Instant>,
    conto_usato: bool,
    aperta: bool,
    ultimo_sguardo: Instant,
}

impl Finestra {
    fn nuova(cc: &eframe::CreationContext, l: Lavoro) -> Finestra {
        stile(&cc.egui_ctx);
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
                win::angoli(h.hwnd.get());
            }
        }
        let testata = (|| {
            use zune_jpeg::{zune_core::{colorspace::ColorSpace, options::DecoderOptions}, JpegDecoder};
            let mut d = JpegDecoder::new_with_options(include_bytes!("../assets/testata.jpg").as_slice(), DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB));
            let p = d.decode().ok()?;
            let (w, h) = d.dimensions()?;
            Some(cc.egui_ctx.load_texture("testata", ColorImage::from_rgb([w, h], &p), TextureOptions::LINEAR))
        })();
        let banco = l.banco();
        let ctx = cc.egui_ctx.clone();
        let l = l.con_sveglia(move |_| ctx.request_repaint());
        std::thread::spawn(move || l.gira());
        let ora = Instant::now();
        Finestra { banco, testata, nata: ora, menu: false, collegamenti: true, conto: None, conto_usato: false, aperta: false, ultimo_sguardo: ora - Duration::from_secs(9) }
    }
}

fn stile(ctx: &Context) {
    let mut f = FontDefinitions::empty();
    let mut metti = |n: &str, b: &'static [u8]| {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(b)));
    };
    metti("regular", include_bytes!("../../app/assets/Inter-Regular.otf"));
    metti("medium", include_bytes!("../../app/assets/Inter-Medium.otf"));
    metti("semibold", include_bytes!("../../app/assets/Inter-SemiBold.otf"));
    metti("mono", include_bytes!("../../app/assets/JetBrainsMono-Regular.ttf"));
    metti("icone", include_bytes!("../assets/icone.ttf"));
    for (k, n) in [(FontFamily::Proportional, "regular"), (FontFamily::Name("medio".into()), "medium"), (FontFamily::Name("forte".into()), "semibold"), (FontFamily::Monospace, "mono")] {
        f.families.insert(k, vec![n.into(), "icone".into()]);
    }
    ctx.set_fonts(f);
    let mut s = Style::default();
    s.text_styles = [(TextStyle::Small, normale(11.0)), (TextStyle::Body, normale(13.0)), (TextStyle::Button, medio(13.0)), (TextStyle::Heading, forte(16.0)), (TextStyle::Monospace, FontId::monospace(12.0))].into();
    s.interaction.selectable_labels = false;
    s.animation_time = 0.12;
    s.spacing.scroll = style::ScrollStyle { bar_width: 6.0, handle_min_length: 24.0, ..style::ScrollStyle::floating() };
    s.visuals = Visuals::dark();
    s.visuals.panel_fill = BG0;
    let s = Arc::new(s);
    ctx.set_theme(ThemePreference::Dark);
    for t in [Theme::Dark, Theme::Light] {
        ctx.set_style_of(t, s.clone());
    }
}

/// Cosa fa il pulsante grande in questo momento.
enum Azione {
    Installa,
    Avvia,
    AvviaSubito,
    Riprova,
    Niente,
}

impl eframe::App for Finestra {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let v = self.banco.vista().clone();
        if v.chiudi {
            return ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.ultimo_sguardo.elapsed() > Duration::from_millis(900) {
            (self.ultimo_sguardo, self.aperta) = (Instant::now(), win::app_aperta());
        }
        CentralPanel::default().frame(Frame::new().fill(BG0)).show(ctx, |ui| {
            self.sfondo(ui);
            self.barra(ui, &v);
            self.novita(ui, &v);
            self.stato(ui, &v);
            ui.painter().rect_stroke(ui.max_rect(), 0.0, Stroke::new(1.0_f32, LINEA), StrokeKind::Inside);
        });
        if self.menu {
            self.tendina(ctx, &v);
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            match () {
                _ if self.menu => self.menu = false,
                _ if self.conto.is_some() => self.conto = None,
                _ => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        // le scintille si muovono solo finché qualcuno guarda
        let attiva = ctx.input(|i| i.focused);
        ctx.request_repaint_after(Duration::from_millis(if attiva { 33 } else { 500 }));
    }
}

impl Finestra {
    fn sfondo(&self, ui: &mut Ui) {
        let p = ui.painter();
        let r = Rect::from_min_size(Pos2::ZERO, vec2(L, TESTATA));
        if let Some(t) = &self.testata {
            // entra con una dissolvenza breve e resta quasi ferma: un respiro, non un'animazione
            let k = (self.nata.elapsed().as_secs_f32() / 0.35).min(1.0);
            let z = 0.012 + 0.012 * (self.nata.elapsed().as_secs_f32() * 0.25).sin();
            p.image(t.id(), r, Rect::from_min_max(pos2(z, z), pos2(1.0 - z, 1.0 - z)), Color32::WHITE.gamma_multiply(k));
        }
        self.scintille(p, r);
        let nulla = velato(BG0, 0.0);
        sfuma(p, Rect::from_min_max(pos2(0.0, TESTATA - 120.0), pos2(L, TESTATA)), nulla, BG0, true);
        sfuma(p, Rect::from_min_max(Pos2::ZERO, pos2(430.0, TESTATA)), BG0, nulla, false);
        sfuma(p, Rect::from_min_max(Pos2::ZERO, pos2(L, 70.0)), velato(BG0, 0.75), nulla, true);
        p.text(pos2(36.0, 236.0), Align2::LEFT_BOTTOM, "Fucina", forte(46.0), Color32::WHITE);
        p.text(pos2(39.0, 244.0), Align2::LEFT_TOP, "Editor 3D di VFX e animazioni per Roblox", normale(14.5), SPENTO);
    }

    /// Poche scintille che salgono: stesse posizioni a ogni apertura, nessuna memoria da tenere.
    fn scintille(&self, p: &Painter, r: Rect) {
        let t = self.nata.elapsed().as_secs_f32();
        let caso = |i: f32, k: f32| ((i * 12.9898 + k * 78.233).sin() * 43758.547).rem_euclid(1.0);
        for i in 0..34 {
            let i = i as f32;
            let vita = 3.0 + 3.5 * caso(i, 1.0);
            let eta = ((t + caso(i, 2.0) * vita) / vita).fract();
            let x = 600.0 + (caso(i, 3.0) - 0.5) * 420.0 + (t * (0.6 + caso(i, 4.0)) + i).sin() * 10.0;
            let y = r.bottom() - 40.0 - eta * (170.0 + 90.0 * caso(i, 5.0));
            let luce = (eta * std::f32::consts::PI).sin() * (0.35 + 0.65 * caso(i, 6.0));
            let g = 0.6 + 1.1 * caso(i, 7.0);
            p.circle_filled(pos2(x, y), g * 2.6, velato(ACCESO, luce * 0.13));
            p.circle_filled(pos2(x, y), g, velato(mescola(ACCESO, CALDO, caso(i, 8.0)), luce));
        }
    }

    /// Striscia in alto: si trascina la finestra, a destra menu, riduci e chiudi.
    fn barra(&mut self, ui: &mut Ui, v: &Vista) {
        let zona = ui.interact(Rect::from_min_size(Pos2::ZERO, vec2(L, TESTATA)), ui.id().with("trascina"), Sense::click_and_drag());
        if zona.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let mut x = L - 8.0;
        let mut tasto = |ui: &mut Ui, i: &str, nome: &str, rosso: bool, on: bool| {
            let r = Rect::from_min_size(pos2(x - 36.0, 8.0), vec2(36.0, 30.0));
            x -= 38.0;
            let p = ui.interact(r, ui.id().with(nome), Sense::click()).on_hover_text(nome);
            let c = if p.hovered() && rosso { MALE } else if p.hovered() || on { velato(Color32::WHITE, 0.12) } else { Color32::TRANSPARENT };
            ui.painter().rect_filled(r, 6.0, c);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, i, normale(17.0), if p.hovered() || on { Color32::WHITE } else { TESTO });
            p.clicked()
        };
        if tasto(ui, ic::CHIUDI, "Chiudi", true, false) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        if tasto(ui, ic::RIDUCI, "Riduci a icona", false, false) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if tasto(ui, ic::MENU, "Altro", false, self.menu) {
            self.menu = !self.menu;
        }
        let _ = v;
    }

    fn tendina(&mut self, ctx: &Context, v: &Vista) {
        let occupato = matches!(v.fase, Fase::Controllo | Fase::Scarico { .. } | Fase::Installo | Fase::Apro);
        let ce = v.installata.is_some();
        let mut fatto = false;
        let r = Area::new(Id::new("tendina")).order(Order::Foreground).fixed_pos(pos2(L - 8.0 - 252.0, 44.0)).show(ctx, |ui| {
            Frame::new().fill(Color32::from_rgb(26, 28, 36)).stroke(Stroke::new(1.0_f32, BG3)).corner_radius(9.0).inner_margin(6.0).shadow(Shadow { offset: [0, 8], blur: 22, spread: 0, color: Color32::from_black_alpha(150) }).show(ui, |ui| {
                ui.set_width(240.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                let mut voce = |ui: &mut Ui, i: &str, t: &str, si: bool| {
                    let (r, p) = ui.allocate_exact_size(vec2(240.0, 29.0), if si { Sense::click() } else { Sense::hover() });
                    if p.hovered() && si {
                        ui.painter().rect_filled(r, 5.0, BG3);
                    }
                    let c = if si { TESTO } else { velato(TENUE, 0.6) };
                    ui.painter().text(r.left_center() + vec2(17.0, 0.0), Align2::CENTER_CENTER, i, normale(15.0), if si { SPENTO } else { c });
                    ui.painter().text(r.left_center() + vec2(34.0, 0.0), Align2::LEFT_CENTER, t, normale(13.0), c);
                    fatto |= p.clicked();
                    p.clicked()
                };
                if voce(ui, ic::CONTROLLA, "Controlla aggiornamenti", !occupato) {
                    self.banco.manda(Comando::Controlla);
                }
                if voce(ui, ic::RIPARA, "Reinstalla i file", !occupato && ce) {
                    self.banco.manda(Comando::Reinstalla);
                }
                let prec = v.precedente.as_ref().map_or("Torna alla versione precedente".into(), |p| format!("Torna alla {p}"));
                if voce(ui, ic::INDIETRO, &prec, !occupato && v.precedente.is_some()) {
                    self.banco.manda(Comando::Indietro);
                }
                riga(ui);
                if voce(ui, ic::CARTELLA, "Apri la cartella di Fucina", ce) {
                    win::apri(&self.banco.dir.radice.to_string_lossy());
                }
                let reg = registro_app();
                if voce(ui, ic::REGISTRO, "Registro di Fucina", reg.is_some()) {
                    win::apri(&reg.unwrap_or_default());
                }
                if voce(ui, ic::REGISTRO, "Registro del launcher", self.banco.dir.registro().exists()) {
                    win::apri(&self.banco.dir.registro().to_string_lossy());
                }
                if voce(ui, ic::GITHUB, "Pagina su GitHub", true) {
                    win::apri(&format!("https://github.com/{}", rete::REPO));
                }
                riga(ui);
                if voce(ui, ic::LINK, "Ricrea i collegamenti", !occupato && ce) {
                    self.banco.manda(Comando::Collegamenti);
                }
                if voce(ui, ic::CESTINO, "Disinstalla…", !occupato && ce) {
                    if let Err(e) = std::process::Command::new(self.banco.dir.launcher()).arg("--disinstalla").spawn() {
                        self.banco.vista().avviso = Some(format!("Non riesco ad aprire la rimozione: {e}"));
                    } else {
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
                ui.add_space(3.0);
                let (r, _) = ui.allocate_exact_size(vec2(240.0, 18.0), Sense::hover());
                ui.painter().text(r.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, format!("Launcher {VERSIONE}"), normale(11.0), TENUE);
            });
        });
        let fuori = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !r.response.rect.contains(p) && !(p.y < 40.0 && p.x > L - 125.0 && p.x < L - 84.0)));
        if fatto || fuori {
            self.menu = false;
        }
    }

    fn novita(&self, ui: &mut Ui, v: &Vista) {
        let r = Rect::from_min_max(pos2(38.0, 300.0), pos2(548.0, A - 22.0));
        ui.painter().text(r.min, Align2::LEFT_TOP, "Novità", forte(14.0), TESTO);
        let dentro = Rect::from_min_max(pos2(r.left(), r.top() + 26.0), r.max);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(dentro));
        if v.novita.is_empty() {
            let t = if v.fase == Fase::Controllo { "" } else { "Le novità di ogni versione compaiono qui." };
            ui.label(RichText::new(t).font(normale(13.0)).color(TENUE));
            return;
        }
        ScrollArea::vertical().auto_shrink(false).show(&mut ui, |ui| {
            ui.set_width(dentro.width() - 14.0);
            for (i, n) in v.novita.iter().enumerate() {
                if i > 0 {
                    ui.add_space(10.0);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(RichText::new(&n.versione).font(forte(13.0)).color(TESTO));
                    ui.label(RichText::new(data_estesa(&n.data)).font(normale(12.0)).color(TENUE));
                    if v.da.as_ref().is_some_and(|d| piu_nuova(&n.versione, d)) {
                        etichetta(ui, "Nuova", ACCESO);
                    }
                });
                ui.add_space(3.0);
                for l in n.testo.lines().map(str::trim).filter(|l| !l.is_empty()) {
                    let (punto, l) = l.strip_prefix("- ").map_or((false, l), |l| (true, l));
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if punto {
                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
                            ui.painter().circle_filled(r.min + vec2(4.0, 9.0), 1.8, TENUE);
                        }
                        let g = ui.available_width();
                        ui.add(Label::new(con_grassetti(l, g)).wrap());
                    });
                    ui.add_space(2.0);
                }
            }
        });
    }

    fn stato(&mut self, ui: &mut Ui, v: &Vista) {
        let (x0, x1) = (594.0, L - 38.0);
        let p = ui.painter().clone();
        p.vline(570.0, Rangef::new(304.0, A - 26.0), Stroke::new(1.0_f32, LINEA));

        let numero = match v.fase {
            Fase::DaInstallare | Fase::Scarico { .. } | Fase::Installo => v.ultima.as_ref().or(v.installata.as_ref()),
            _ => v.installata.as_ref().or(v.ultima.as_ref()),
        };
        p.text(pos2(x0, 300.0), Align2::LEFT_TOP, "Versione", forte(14.0), TESTO);
        p.text(pos2(x0, 324.0), Align2::LEFT_TOP, numero.map_or("–", |n| n), forte(30.0), Color32::WHITE);
        let ok = v.fase == Fase::Pronta && v.ultima.is_some() && v.ultima == v.installata;
        let (segno, colore) = match &v.fase {
            Fase::Pronta if ok => ("Aggiornata", BENE),
            Fase::Pronta if v.ultima.is_some() => ("Scelta da te", OCCHIO),
            Fase::Pronta => ("Offline", OCCHIO),
            Fase::DaInstallare => ("Da installare", CALDO),
            Fase::Scarico { .. } | Fase::Installo if v.installata.is_some() => ("In arrivo", ACCESO),
            Fase::Errore(_) | Fase::Caduta(_) => ("Problema", MALE),
            _ => ("", TENUE),
        };
        if !segno.is_empty() {
            let g = p.layout_no_wrap(segno.into(), medio(11.5), colore);
            let r = Rect::from_min_size(pos2(x1 - g.size().x - 20.0, 333.0), g.size() + vec2(20.0, 8.0));
            p.rect_filled(r, r.height() / 2.0, mescola(BG0, colore, 0.17));
            p.galley(r.min + vec2(10.0, 4.0), g, colore);
        }

        let (testo, mut quanto, mut tinta): (String, Option<Option<f32>>, Color32);
        (quanto, tinta) = (None, SPENTO);
        match &v.fase {
            Fase::Controllo => {
                testo = "Controllo se c'è una versione nuova…".into();
                quanto = Some(None);
            }
            Fase::DaInstallare => testo = format!("Verrà installata in {}", self.banco.dir.radice.display()),
            Fase::Scarico { fatti, totale, al_secondo } => {
                testo = format!("Scarico: {} di {} MB{}", mb(*fatti), mb(*totale), if *al_secondo > 1000.0 { format!(", {} MB/s", mb(*al_secondo as u64)) } else { String::new() });
                quanto = Some(Some(*fatti as f32 / (*totale).max(1) as f32));
            }
            Fase::Installo => {
                testo = "Installo i file…".into();
                quanto = Some(None);
            }
            Fase::Apro => {
                testo = "Apro Fucina…".into();
                quanto = Some(None);
            }
            Fase::Errore(e) => (testo, tinta) = (e.clone(), OCCHIO),
            Fase::Caduta(e) => (testo, tinta) = (format!("{e} {}", if v.precedente.is_some() { "Puoi tornare alla versione precedente." } else { "Il registro dice perché." }), OCCHIO),
            Fase::Pronta => {
                testo = match (&v.avviso, &v.da) {
                    (Some(a), _) => a.clone(),
                    (_, Some(_)) if self.aperta => "Aggiornamento pronto: chiudi e riapri Fucina per usarlo.".into(),
                    (_, Some(d)) => format!("Aggiornata adesso dalla {d}."),
                    _ if self.aperta => "Fucina è già aperta.".into(),
                    _ => "Hai l'ultima versione.".into(),
                };
                if v.avviso.is_some() {
                    tinta = OCCHIO;
                }
            }
        }
        let g = p.layout(testo, normale(12.5), tinta, x1 - x0);
        let sotto = 372.0 + g.size().y;
        p.galley(pos2(x0, 372.0), g, tinta);
        if let Some(q) = quanto {
            let r = Rect::from_min_size(pos2(x0, sotto + 9.0), vec2(x1 - x0, 5.0));
            p.rect_filled(r, 2.5, BG2);
            let t = self.nata.elapsed().as_secs_f32();
            let (a, b) = q.map_or_else(|| ((t * 0.8).fract() * 1.3 - 0.3, (t * 0.8).fract() * 1.3), |q| (0.0, q.max(0.02)));
            let pieno = Rect::from_min_max(pos2(r.left() + r.width() * a.max(0.0), r.top()), pos2(r.left() + r.width() * b.min(1.0), r.bottom()));
            p.rect_filled(pieno, 2.5, ACCESO);
        }

        // avvio automatico: un attimo per ripensarci, poi parte da solo
        let puo = v.automatico && v.fase == Fase::Pronta && !self.aperta;
        if puo && !self.conto_usato {
            (self.conto, self.conto_usato) = (Some(Instant::now()), true);
        }
        if self.conto.is_some() && !puo {
            self.conto = None;
        }
        let conto = self.conto.map(|c| c.elapsed().as_secs_f32() / 1.6);

        let sano = v.installata.is_some();
        let (azione, scritta) = match &v.fase {
            Fase::DaInstallare => (Azione::Installa, "Installa".to_string()),
            Fase::Controllo if sano => (Azione::AvviaSubito, "Avvia".into()),
            Fase::Scarico { .. } if sano => (Azione::AvviaSubito, format!("Avvia subito la {}", v.installata.as_deref().unwrap_or(""))),
            Fase::Pronta if self.aperta => (Azione::Avvia, "Mostra Fucina".into()),
            Fase::Pronta if conto.is_some() => (Azione::Niente, "Avvio… clicca per fermare".into()),
            Fase::Pronta => (Azione::Avvia, "Avvia".into()),
            Fase::Errore(_) | Fase::Caduta(_) => (Azione::Riprova, "Riprova".into()),
            Fase::Apro => (Azione::Niente, "Avvio…".into()),
            Fase::Installo => (Azione::Niente, "Installo…".into()),
            _ => (Azione::Niente, if sano { "Avvia" } else { "Installa" }.into()),
        };
        let r = Rect::from_min_size(pos2(x0, 452.0), vec2(x1 - x0, 48.0));
        let attivo = !matches!(azione, Azione::Niente) || conto.is_some();
        let secondario = matches!(azione, Azione::AvviaSubito) && matches!(v.fase, Fase::Scarico { .. });
        let invio = !self.menu && ui.input(|i| i.key_pressed(Key::Enter));
        let premuto = grande(ui, r, &scritta, attivo, secondario, conto) || (invio && attivo);
        if conto.is_some_and(|c| c >= 1.0) {
            self.conto = None;
            self.banco.manda(Comando::Avvia);
        } else if premuto && conto.is_some() {
            self.conto = None;
        } else if premuto {
            match azione {
                Azione::Installa => self.banco.manda(Comando::Installa { collegamenti: self.collegamenti }),
                Azione::Avvia => self.banco.manda(Comando::Avvia),
                Azione::AvviaSubito => self.banco.avvia_subito(),
                Azione::Riprova => self.banco.manda(if matches!(v.fase, Fase::Caduta(_)) { Comando::Avvia } else { Comando::Controlla }),
                Azione::Niente => {}
            }
            // lo stesso clic non deve valere due volte mentre il lavoro si mette in moto
            if !matches!(azione, Azione::Niente | Azione::AvviaSubito) {
                self.banco.vista().fase = if matches!(azione, Azione::Installa) { Fase::Scarico { fatti: 0, totale: 0, al_secondo: 0.0 } } else if matches!(azione, Azione::Riprova) && matches!(v.fase, Fase::Errore(_)) { Fase::Controllo } else { Fase::Apro };
            }
            self.conto_usato = true;
        }

        let sotto = Rect::from_min_size(pos2(x0, 510.0), vec2(x1 - x0, 24.0));
        match &v.fase {
            Fase::DaInstallare => {
                casella(ui, sotto, &mut self.collegamenti, "Collegamenti sul Desktop e nel menu Start");
            }
            Fase::Caduta(_) => {
                let mut x = x0;
                if let Some(n) = &v.precedente {
                    if link(ui, &mut x, sotto.top(), &format!("Torna alla {n}")) {
                        self.banco.manda(Comando::Indietro);
                    }
                }
                if let Some(f) = registro_app() {
                    if link(ui, &mut x, sotto.top(), "Apri il registro") {
                        win::apri(&f);
                    }
                }
            }
            Fase::Errore(_) => {}
            _ if sano => {
                let mut a = v.automatico;
                if casella(ui, sotto, &mut a, "Avvia da sola appena è pronta") {
                    self.conto_usato = true;
                    self.conto = None;
                    self.banco.vista().automatico = a;
                    self.banco.manda(Comando::Automatico(a));
                }
            }
            _ => {}
        }
    }
}

/// Il registro scritto dall'app, se c'è.
fn registro_app() -> Option<String> {
    let d = std::env::var_os("FUCINA_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("Fucina")))?;
    let f = d.join("registro.txt");
    f.exists().then(|| f.to_string_lossy().into_owned())
}

fn sfuma(p: &Painter, r: Rect, a: Color32, b: Color32, giu: bool) {
    let mut m = Mesh::default();
    let (c1, c3) = if giu { (a, b) } else { (b, a) };
    for (q, c) in [(r.left_top(), a), (r.right_top(), c1), (r.right_bottom(), b), (r.left_bottom(), c3)] {
        m.colored_vertex(q, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

fn grande(ui: &mut Ui, r: Rect, t: &str, attivo: bool, secondario: bool, conto: Option<f32>) -> bool {
    let p = ui.interact(r, ui.id().with("grande"), if attivo { Sense::click() } else { Sense::hover() });
    let k = ui.ctx().animate_bool(p.id, p.hovered() && attivo);
    let giu = p.is_pointer_button_down_on();
    let (fondo, scritta) = match (attivo, secondario) {
        (false, _) => (BG2, TENUE),
        (_, true) => (mescola(BG2, BG3, k), TESTO),
        _ => (mescola(ACCESO, Color32::from_rgb(255, 158, 92), if giu { 0.0 } else { k * 0.7 }), Color32::from_rgb(32, 14, 4)),
    };
    let w = ui.painter();
    if let Some(c) = conto {
        w.rect_filled(r, 9.0, BG2);
        w.with_clip_rect(Rect::from_min_size(r.min, vec2(r.width() * c.clamp(0.0, 1.0), r.height()))).rect_filled(r, 9.0, mescola(BG2, ACCESO, 0.45));
        w.text(r.center(), Align2::CENTER_CENTER, t, medio(14.0), Color32::WHITE);
    } else {
        w.rect_filled(r, 9.0, fondo);
        w.text(r.center(), Align2::CENTER_CENTER, t, forte(if secondario { 14.0 } else { 16.0 }), scritta);
    }
    if attivo {
        p.on_hover_cursor(CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

fn casella(ui: &mut Ui, r: Rect, v: &mut bool, t: &str) -> bool {
    let p = ui.interact(r, ui.id().with(t), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    if p.clicked() {
        *v = !*v;
    }
    let q = Rect::from_center_size(r.left_center() + vec2(8.0, 0.0), vec2(16.0, 16.0));
    let w = ui.painter();
    if *v {
        w.rect_filled(q, 4.0, ACCESO);
        w.text(q.center(), Align2::CENTER_CENTER, ic::SPUNTA, normale(12.5), Color32::from_rgb(32, 14, 4));
    } else {
        w.rect(q, 4.0, BG2, Stroke::new(1.0_f32, if p.hovered() { SPENTO } else { BG3 }), StrokeKind::Inside);
    }
    w.text(r.left_center() + vec2(25.0, 0.0), Align2::LEFT_CENTER, t, normale(12.5), if p.hovered() { TESTO } else { SPENTO });
    p.clicked()
}

fn link(ui: &mut Ui, x: &mut f32, y: f32, t: &str) -> bool {
    let g = ui.painter().layout_no_wrap(t.into(), medio(12.5), CALDO);
    let r = Rect::from_min_size(pos2(*x, y), vec2(g.size().x, 24.0));
    *x += g.size().x + 20.0;
    let p = ui.interact(r, ui.id().with(t), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let c = if p.hovered() { Color32::WHITE } else { CALDO };
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, t, medio(12.5), c);
    p.clicked()
}

fn riga(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(240.0, 9.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0_f32, BG3));
}

fn etichetta(ui: &mut Ui, t: &str, c: Color32) {
    let g = ui.painter().layout_no_wrap(t.into(), medio(10.5), c);
    let (r, _) = ui.allocate_exact_size(g.size() + vec2(14.0, 4.0), Sense::hover());
    ui.painter().rect_filled(r, r.height() / 2.0, mescola(BG0, c, 0.17));
    ui.painter().galley(r.min + vec2(7.0, 2.0), g, c);
}

/// Una riga di testo in cui `**così**` diventa più marcato e `` `così` `` a spaziatura fissa.
fn con_grassetti(t: &str, larghezza: f32) -> text::LayoutJob {
    let mut j = text::LayoutJob::default();
    j.wrap.max_width = larghezza;
    let mut metti = |s: &str, f: FontId, c: Color32| j.append(s, 0.0, TextFormat { font_id: f, color: c, line_height: Some(18.0), valign: Align::Center, ..Default::default() });
    for (i, p) in t.split("**").enumerate() {
        for (k, q) in p.split('`').enumerate() {
            match (i % 2 == 1, k % 2 == 1) {
                (_, true) => metti(q, FontId::monospace(12.0), TESTO),
                (true, _) => metti(q, medio(13.0), TESTO),
                _ => metti(q, normale(13.0), SPENTO),
            }
        }
    }
    j
}

fn mb(b: u64) -> String {
    format!("{:.1}", b as f64 / 1e6).replace('.', ",")
}

/// "2026-12-25" → "25 dicembre 2026".
fn data_estesa(d: &str) -> String {
    const MESI: [&str; 12] = ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"];
    let n: Vec<usize> = d.split('-').filter_map(|x| x.parse().ok()).collect();
    match n[..] {
        [a, m @ 1..=12, g] => format!("{g} {} {a}", MESI[m - 1]),
        _ => d.into(),
    }
}
