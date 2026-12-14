//! Buscador de empleo — interfaz nativa con egui, tema oscuro tipo dashboard.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod correo;
mod filtros;
mod fuentes;

use config::{cargar_config, cargar_secretos, cargar_vistos, guardar_config, guardar_secretos, guardar_vistos, Config};
use fuentes::Aviso;
use std::sync::mpsc::{self, Receiver};
use std::thread::JoinHandle;

// ---------------------------------------------------------------- paleta
mod color {
    use egui::Color32;
    pub const FONDO: Color32 = Color32::from_rgb(17, 20, 30);      // azul marino profundo
    pub const LATERAL: Color32 = Color32::from_rgb(13, 16, 24);    // barra lateral más oscura
    pub const TARJETA: Color32 = Color32::from_rgb(23, 27, 40);    // tarjetas sobre el fondo
    pub const ELEVAR: Color32 = Color32::from_rgb(30, 35, 51);     // hover / inputs
    pub const SEPARADOR: Color32 = Color32::from_rgb(38, 44, 63);
    pub const TEXTO: Color32 = Color32::from_rgb(233, 236, 244);
    pub const TEXTO_SUAVE: Color32 = Color32::from_rgb(139, 147, 168);
    pub const ACENTO: Color32 = Color32::from_rgb(34, 128, 68);    // verde oscuro
    pub const VERDE: Color32 = Color32::from_rgb(52, 199, 123);    // acentos, enlaces, badges
    pub const AMBAR: Color32 = Color32::from_rgb(245, 185, 66);
}

// ---------------------------------------------------------------- Font Awesome
mod ico {
    // Puntos de código de Font Awesome 6 Free (solid)
    use egui::RichText;
    pub const BUSCAR: char = '\u{f002}';
    pub const FILTRO: char = '\u{f0b0}';
    pub const MALETA: char = '\u{f0b1}';
    pub const GLOBO: char = '\u{f0ac}';
    pub const SOBRE: char = '\u{f0e0}';
    pub const AVION_PAPEL: char = '\u{f1d8}';
    pub const PLAY: char = '\u{f04b}';
    pub const UBICACION: char = '\u{f3c5}';
    pub const XMARK: char = '\u{f00d}';
    pub const ADVERTENCIA: char = '\u{f071}';
    pub const RUEDA: char = '\u{f013}';
    pub const ESTRELLA: char = '\u{f005}';
    pub const RELOJ: char = '\u{f017}';
    pub const NUBE: char = '\u{f0c2}';
    pub const AJUSTES: char = '\u{f013}';
    pub const GATO: char = '\u{f6be}';

    pub fn c(codigo: char, tamano: f32, color: egui::Color32) -> RichText {
        RichText::new(codigo.to_string()).size(tamano).color(color)
    }
}

const FUENTES: &[(&str, &str)] = &[
    ("chiletrabajos", "Chiletrabajos (últimos avisos)"),
    ("chiletrabajos_practicas", "Chiletrabajos (categoría prácticas)"),
    ("jooble", "Jooble"),
    ("computrabajo", "Computrabajo"),
    ("firstjob", "FirstJob"),
    ("getonboard", "Get on Board"),
    ("linkedin", "LinkedIn (búsqueda pública)"),
    ("remotive", "Remotive"),
    ("remoteok", "RemoteOK"),
    ("weworkremotely", "We Work Remotely"),
    ("himalayas", "Himalayas"),
    ("jobicy", "Jobicy"),
    ("workingnomads", "Working Nomads"),
];

const CHILE: &[usize] = &[0, 1, 2, 3, 4, 5, 6];
const REMOTO: &[usize] = &[7, 8, 9, 10, 11, 12];

#[derive(Default)]
enum Mensaje {
    #[default]
    Nada,
    Resultados {
        avisos: Vec<Fila>,
        errores: Vec<String>,
        cuando: String,
        correo: String,
    },
    Error(String),
    CorreoPrueba(Result<String, String>),
}

#[derive(Clone)]
struct Fila {
    fuente: String,
    titulo: String,
    url: String,
    detalle: String,
    nuevo: bool,
}

// ---------------------------------------------------------------- páginas
#[derive(Clone, Copy, PartialEq)]
enum Pagina {
    Resultados,
    QueBusco,
    Portales,
    Correo,
}

struct App {
    cfg: Config,
    remitente: String,
    tiene_clave: bool,
    jooble_key: String,
    tiene_jooble: bool,
    palabra_nueva: String,
    avisos: Vec<Fila>,
    errores: Vec<String>,
    cuando: String,
    correo_msg: String,
    filtro: String,
    estado: String,
    receptor: Option<Receiver<Mensaje>>,
    trabajo: Option<JoinHandle<()>>,
    auto_ultima: Option<std::time::Instant>,
    pagina: Pagina,
}

impl App {
    fn new() -> Self {
        let cfg = cargar_config();
        let sec = cargar_secretos();
        Self {
            remitente: sec.smtp_user.clone(),
            tiene_clave: !sec.smtp_password.is_empty(),
            tiene_jooble: !sec.jooble_key.trim().is_empty(),
            jooble_key: String::new(),
            cfg,
            palabra_nueva: String::new(),
            avisos: vec![],
            errores: vec![],
            cuando: String::new(),
            correo_msg: String::new(),
            filtro: String::new(),
            estado: "Listo.".into(),
            receptor: None,
            trabajo: None,
            auto_ultima: None,
            pagina: Pagina::Resultados,
        }
    }

    fn secretos_actuales(&self) -> config::Secretos {
        let mut sec = cargar_secretos();
        if !self.jooble_key.trim().is_empty() {
            sec.jooble_key = self.jooble_key.trim().to_string();
        }
        sec
    }

    fn lanzar_busqueda(&mut self) {
        if self.trabajo.as_ref().is_some_and(|t| !t.is_finished()) {
            return;
        }
        self.guardar();
        self.estado = "Buscando en los portales…".into();
        let cfg = self.cfg.clone();
        let sec = self.secretos_actuales();
        let (tx, rx) = mpsc::channel();
        self.receptor = Some(rx);
        self.trabajo = Some(std::thread::spawn(move || {
            let res = buscar_y_enviar(&cfg, &sec);
            let _ = tx.send(res);
        }));
    }

    fn probar_correo(&mut self) {
        if self.trabajo.as_ref().is_some_and(|t| !t.is_finished()) {
            return;
        }
        self.guardar();
        self.estado = "Enviando correo de prueba…".into();
        let sec = self.secretos_actuales();
        let destino = if self.cfg.correo_destino.is_empty() {
            sec.smtp_user.clone()
        } else {
            self.cfg.correo_destino.clone()
        };
        let (tx, rx) = mpsc::channel();
        self.receptor = Some(rx);
        self.trabajo = Some(std::thread::spawn(move || {
            let aviso_prueba = Aviso {
                fuente: "Prueba".into(),
                titulo: "Si ves este correo, todo funciona".into(),
                url: "https://firstjob.me/ofertas".into(),
                texto: String::new(),
                tipo_texto: String::new(),
                id: None,
            };
            let r = if sec.smtp_user.is_empty() || sec.smtp_password.is_empty() {
                Err("No hay cuenta de envío en secretos.json.".into())
            } else {
                correo::enviar(&[aviso_prueba], &sec, &destino, Some("Prueba del buscador de empleo"))
                    .map(|_| destino)
            };
            let _ = tx.send(Mensaje::CorreoPrueba(r));
        }));
    }

    fn guardar(&self) {
        guardar_config(&self.cfg);
        let mut sec = cargar_secretos();
        if !self.jooble_key.trim().is_empty() {
            sec.jooble_key = self.jooble_key.trim().to_string();
            guardar_secretos(&sec);
        }
    }

    fn leyendo_mensajes(&mut self) {
        let mut recibido = None;
        if let Some(rx) = &self.receptor {
            if let Ok(msg) = rx.try_recv() {
                recibido = Some(msg);
            }
        }
        if let Some(msg) = recibido {
            self.receptor = None;
            match msg {
                Mensaje::Resultados { avisos, errores, cuando, correo } => {
                    let nuevos = avisos.iter().filter(|a| a.nuevo).count();
                    self.estado = format!(
                        "{} avisos, {} nuevos. Última búsqueda: {}.{}{}",
                        avisos.len(),
                        nuevos,
                        cuando,
                        if correo.is_empty() { String::new() } else { format!(" {correo}") },
                        if errores.is_empty() { String::new() } else { format!(" Fallaron {} fuentes.", errores.len()) },
                    );
                    self.avisos = avisos;
                    self.errores = errores;
                    self.cuando = cuando;
                    self.correo_msg = correo;
                }
                Mensaje::Error(e) => self.estado = format!("Error: {e}"),
                Mensaje::CorreoPrueba(Ok(destino)) => {
                    self.estado = format!("Correo de prueba enviado a {destino}.")
                }
                Mensaje::CorreoPrueba(Err(e)) => self.estado = format!("No pude enviar: {e}"),
                Mensaje::Nada => {}
            }
        }
    }

    fn buscando(&self) -> bool {
        self.trabajo.as_ref().is_some_and(|t| !t.is_finished())
    }
}

fn buscar_y_enviar(cfg: &Config, sec: &config::Secretos) -> Mensaje {
    let (avisos, errores) = fuentes::buscar(cfg);
    let vistos = cargar_vistos();
    let nuevos_claves: std::collections::HashSet<String> = avisos
        .iter()
        .map(fuentes::clave_aviso)
        .filter(|c| !vistos.contains(c))
        .collect();

    let mut correo_msg = String::new();
    if cfg.enviar_auto && !nuevos_claves.is_empty() && !sec.smtp_user.is_empty() && !sec.smtp_password.is_empty() {
        let nuevos: Vec<Aviso> = avisos
            .iter()
            .filter(|a| nuevos_claves.contains(&fuentes::clave_aviso(a)))
            .cloned()
            .collect();
        let destino = if cfg.correo_destino.is_empty() { sec.smtp_user.clone() } else { cfg.correo_destino.clone() };
        match correo::enviar(&nuevos, sec, &destino, None) {
            Ok(()) => {
                correo_msg = format!("Correo enviado con {} avisos nuevos.", nuevos.len());
                let mut v = vistos;
                v.extend(nuevos.iter().map(fuentes::clave_aviso));
                guardar_vistos(&v);
            }
            Err(e) => correo_msg = format!("No pude enviar el correo: {e}"),
        }
    }

    let mut filas: Vec<Fila> = avisos
        .iter()
        .map(|a| {
            let detalle: String = a.texto.split_whitespace().collect::<Vec<_>>().join(" ");
            let detalle = if detalle == a.titulo { String::new() } else { detalle.chars().take(170).collect() };
            Fila {
                fuente: a.fuente.clone(),
                titulo: a.titulo.clone(),
                url: a.url.clone(),
                detalle,
                nuevo: nuevos_claves.contains(&fuentes::clave_aviso(a)),
            }
        })
        .collect();
    filas.sort_by_key(|f| !f.nuevo);

    Mensaje::Resultados { avisos: filas, errores, cuando: ahora(), correo: correo_msg }
}

fn ahora() -> String {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let (y, m, d) = fecha_civil(t / 86400);
    let s = t % 86400;
    format!("{d:02}-{m:02} {:02}:{:02} ({y})", s / 3600, (s % 3600) / 60)
}

fn fecha_civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ---------------------------------------------------------------- helpers de UI

/// Item de la barra lateral: fila con icono + texto, resaltada si está activa.
fn item_lateral(ui: &mut egui::Ui, icono: char, texto: &str, activo: bool) -> egui::Response {
    let tam = egui::vec2(ui.available_width(), 32.0);
    let (rect, resp) = ui.allocate_exact_size(tam, egui::Sense::click());
    if activo {
        ui.painter().rect_filled(rect, 8.0, color::ELEVAR);
        // barra de acento a la izquierda del item activo
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.left_top() + egui::vec2(0.0, 4.0), egui::vec2(3.0, rect.height() - 8.0)),
            2.0,
            color::ACENTO,
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 8.0, color::TARJETA);
    }
    let (c_icono, c_texto) = if activo {
        (color::ACENTO, color::TEXTO)
    } else {
        (color::TEXTO_SUAVE, color::TEXTO_SUAVE)
    };
    ui.painter().text(
        rect.left_center() + egui::vec2(16.0, 0.0),
        egui::Align2::LEFT_CENTER,
        icono,
        egui::FontId::proportional(15.5),
        c_icono,
    );
    ui.painter().text(
        rect.left_center() + egui::vec2(40.0, 0.0),
        egui::Align2::LEFT_CENTER,
        texto,
        egui::FontId::proportional(16.0),
        c_texto,
    );
    resp
}

/// Tarjeta oscura redondeada que envuelve el contenido.
fn tarjeta(ui: &mut egui::Ui, titulo: &str, icono: char, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::default()
        .fill(color::TARJETA)
        .stroke(egui::Stroke::new(1.0, color::SEPARADOR))
        .rounding(10.0)
        .inner_margin(egui::Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            if !titulo.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(ico::c(icono, 13.0, color::ACENTO));
                    ui.label(egui::RichText::new(titulo).strong().color(color::TEXTO));
                });
                ui.add_space(8.0);
            }
            add(ui);
        });
}

/// Cuadrado de color con la inicial del portal (avatar).
fn avatar(ui: &mut egui::Ui, fuente: &str) {
    let paleta = [
        egui::Color32::from_rgb(34, 128, 68),
        egui::Color32::from_rgb(52, 199, 123),
        egui::Color32::from_rgb(99, 102, 241),
        egui::Color32::from_rgb(236, 72, 153),
        egui::Color32::from_rgb(56, 189, 248),
        egui::Color32::from_rgb(250, 204, 21),
    ];
    let mut h: usize = 0;
    for b in fuente.bytes() {
        h = (h * 31 + b as usize) % paleta.len();
    }
    let letra = fuente.chars().next().unwrap_or('?').to_uppercase().next().unwrap_or('?');
    let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 8.0, paleta[h]);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        letra,
        egui::FontId::proportional(18.0),
        egui::Color32::WHITE,
    );
}

/// Botón primario verde oscuro.
fn boton_primario(ui: &mut egui::Ui, texto: String, habilitado: bool) -> bool {
    let btn = egui::Button::new(egui::RichText::new(texto).strong().color(egui::Color32::WHITE))
        .fill(color::ACENTO)
        .rounding(8.0);
    ui.add_enabled(habilitado, btn).clicked()
}

/// Cabecera de página: título + subtítulo a la izquierda, acciones a la derecha.
fn cabecera(ui: &mut egui::Ui, titulo: &str, subtitulo: &str, app: &mut App) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(titulo).size(24.0).strong().color(color::TEXTO));
            ui.label(egui::RichText::new(subtitulo).size(13.5).color(color::TEXTO_SUAVE));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let texto = if app.buscando() {
                format!("{}  Buscando…", ico::RUEDA)
            } else {
                format!("{}  Buscar ahora", ico::PLAY)
            };
            if boton_primario(ui, texto, !app.buscando()) {
                app.lanzar_busqueda();
            }
        });
    });
    ui.add_space(2.0);
    ui.label(egui::RichText::new(&app.estado).size(13.5).color(color::TEXTO_SUAVE));
    ui.add_space(6.0);
}

// ---------------------------------------------------------------- app
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.leyendo_mensajes();

        // ---------- barra lateral: navegación ----------
        egui::SidePanel::left("lateral")
            .exact_width(230.0)
            .resizable(false)
            .frame(
                egui::Frame::default()
                    .fill(color::LATERAL)
                    .inner_margin(egui::Margin { left: 12.0, right: 12.0, top: 18.0, bottom: 12.0 }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(ico::c(ico::BUSCAR, 18.0, color::ACENTO));
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Buscador de empleo").size(18.0).strong().color(color::TEXTO));
                        ui.label(egui::RichText::new("Prácticas, junior o cualquier trabajo").size(12.5).color(color::TEXTO_SUAVE));
                    });
                });
                ui.add_space(18.0);

                for (pagina, icono, nombre) in [
                    (Pagina::Resultados, ico::MALETA, "Resultados"),
                    (Pagina::QueBusco, ico::FILTRO, "Qué busco"),
                    (Pagina::Portales, ico::GLOBO, "Portales"),
                    (Pagina::Correo, ico::SOBRE, "Correo"),
                ] {
                    if item_lateral(ui, icono, nombre, self.pagina == pagina).clicked() {
                        self.pagina = pagina;
                    }
                    ui.add_space(2.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(10.0);
                    // pie: logo del gato negro + degere
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 7.0, egui::Color32::from_rgb(233, 236, 244));
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            ico::GATO,
                            egui::FontId::proportional(16.0),
                            egui::Color32::BLACK,
                        );
                        ui.label(egui::RichText::new("degere").size(13.5).strong().color(color::TEXTO_SUAVE));
                    });
                    ui.add_space(8.0);
                    let nuevos = self.avisos.iter().filter(|a| a.nuevo).count();
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(ico::c(ico::ESTRELLA, 12.0, color::ACENTO));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} avisos · {} nuevos",
                                self.avisos.len(),
                                nuevos
                            ))
                            .size(13.0)
                            .color(color::TEXTO_SUAVE),
                        );
                    });
                });
            });

        // ---------- contenido según la página ----------
        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(color::FONDO)
                    .inner_margin(egui::Margin { left: 24.0, right: 24.0, top: 18.0, bottom: 14.0 }),
            )
            .show(ctx, |ui| {
                match self.pagina {
                    Pagina::Resultados => self.pagina_resultados(ui),
                    Pagina::QueBusco => self.pagina_que_busco(ui),
                    Pagina::Portales => self.pagina_portales(ui),
                    Pagina::Correo => self.pagina_correo(ui),
                }
            });

        // ---------- búsqueda automática ----------
        if self.cfg.auto_horas > 0.0 {
            if self.auto_ultima.is_none() {
                self.auto_ultima = Some(std::time::Instant::now());
            }
            if let Some(u) = self.auto_ultima {
                if u.elapsed().as_secs_f64() >= self.cfg.auto_horas * 3600.0 {
                    self.auto_ultima = Some(std::time::Instant::now());
                    self.lanzar_busqueda();
                }
            }
        } else {
            self.auto_ultima = None;
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }
}

impl App {
    fn pagina_resultados(&mut self, ui: &mut egui::Ui) {
        cabecera(ui, "Avisos que coinciden", "Los avisos de los portales activos que coinciden con tus palabras", self);

        if !self.errores.is_empty() {
            egui::Frame::default()
                .fill(color::TARJETA)
                .stroke(egui::Stroke::new(1.0, color::AMBAR.gamma_multiply(0.4)))
                .rounding(8.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(ico::c(ico::ADVERTENCIA, 13.0, color::AMBAR));
                        ui.label(
                            egui::RichText::new(format!(
                                "No pude leer: {}. Las demás fuentes sí respondieron.",
                                self.errores.join(" · ")
                            ))
                            .size(13.0)
                            .color(color::AMBAR),
                        );
                    });
                });
            ui.add_space(8.0);
        }

        if !self.avisos.is_empty() {
            ui.horizontal(|ui| {
                ui.label(ico::c(ico::FILTRO, 12.0, color::TEXTO_SUAVE));
                ui.add(
                    egui::TextEdit::singleline(&mut self.filtro)
                        .hint_text("Filtrar los resultados por palabra…")
                        .desired_width(ui.available_width() - 30.0),
                );
            });
            ui.add_space(8.0);
        }

        if self.avisos.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(70.0);
                ui.label(ico::c(ico::MALETA, 42.0, color::SEPARADOR));
                ui.label(
                    egui::RichText::new(if self.buscando() { "Buscando en los portales…" } else { "Todavía no hay resultados" })
                        .size(18.0)
                        .strong()
                        .color(color::TEXTO),
                );
                ui.label(
                    egui::RichText::new("Pulsa «Buscar ahora» y verás aquí los avisos que coinciden con tus palabras.")
                        .size(13.0)
                        .color(color::TEXTO_SUAVE),
                );
            });
        } else {
            let q = self.filtro.trim().to_lowercase();
            let visibles: Vec<&Fila> = self
                .avisos
                .iter()
                .filter(|a| q.is_empty() || format!("{} {}", a.titulo, a.detalle).to_lowercase().contains(&q))
                .collect();
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                egui::Frame::default()
                    .fill(color::TARJETA)
                    .stroke(egui::Stroke::new(1.0, color::SEPARADOR))
                    .rounding(10.0)
                    .inner_margin(egui::Margin::symmetric(6.0, 6.0))
                    .show(ui, |ui| {
                        for (i, a) in visibles.iter().enumerate() {
                            if i > 0 {
                                let ancho = ui.available_width();
                                let (_, r) = ui.allocate_exact_size(egui::vec2(ancho, 1.0), egui::Sense::hover());
                                ui.painter().rect_filled(r.rect, 0.0, color::SEPARADOR);
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                avatar(ui, &a.fuente);
                                ui.vertical(|ui| {
                                    let titulo = ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&a.titulo).size(16.0).color(color::TEXTO),
                                        )
                                        .sense(egui::Sense::click()),
                                    );
                                    if titulo.hovered() {
                                        ui.painter().rect_filled(titulo.rect, 4.0, color::ELEVAR);
                                    }
                                    if titulo.clicked() {
                                        let _ = webbrowser::open(&a.url);
                                    }
                                    ui.label(egui::RichText::new(&a.fuente).size(13.0).color(color::VERDE));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if a.nuevo {
                                        let pill = egui::Label::new(
                                            egui::RichText::new(" NUEVO ").size(12.0).strong().color(color::ACENTO),
                                        );
                                        ui.painter().rect_filled(
                                            ui.cursor().expand2(egui::vec2(2.0, 2.0)),
                                            6.0,
                                            color::ACENTO.gamma_multiply(0.15),
                                        );
                                        ui.add(pill);
                                    }
                                });
                            });
                            if !a.detalle.is_empty() {
                                ui.label(
                                    egui::RichText::new(&a.detalle)
                                        .size(13.0)
                                        .color(color::TEXTO_SUAVE),
                                );
                            }
                            ui.add_space(4.0);
                        }
                    });
            });
        }
    }

    fn pagina_que_busco(&mut self, ui: &mut egui::Ui) {
        cabecera(ui, "Qué busco", "Define el cargo, las palabras clave y la ubicación", self);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            tarjeta(ui, "Carrera y palabras clave", ico::FILTRO, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Carrera o área:");
                    egui::ComboBox::from_id_salt("carrera")
                        .selected_text(&self.cfg.carrera)
                        .width(ui.available_width() - 40.0)
                        .show_ui(ui, |ui| {
                            for k in crate::filtros::PRESETS.keys() {
                                if ui.selectable_label(self.cfg.carrera == *k, k).clicked() {
                                    self.cfg.carrera = k.clone();
                                    if let Some(p) = crate::filtros::PRESETS.get(k) {
                                        if !p.is_empty() {
                                            self.cfg.palabras_rol = p.clone();
                                        }
                                    }
                                }
                            }
                        });
                });

                ui.add_space(6.0);
                ui.label(egui::RichText::new("Palabras del cargo (Enter para añadir):").size(13.0).color(color::TEXTO_SUAVE));
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.palabra_nueva)
                            .hint_text("Escribe y pulsa Enter")
                            .desired_width(ui.available_width() - 20.0),
                    );
                    if resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && !self.palabra_nueva.trim().is_empty()
                    {
                        let p = self.palabra_nueva.trim().to_string();
                        if !self.cfg.palabras_rol.contains(&p) {
                            self.cfg.palabras_rol.push(p);
                        }
                        self.palabra_nueva.clear();
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let palabras = self.cfg.palabras_rol.clone();
                    for (i, p) in palabras.iter().enumerate() {
                        if ui
                            .button(egui::RichText::new(format!("{p}  {}", ico::XMARK)).size(13.0))
                            .on_hover_text("Quitar")
                            .clicked()
                        {
                            self.cfg.palabras_rol.remove(i);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.checkbox(&mut self.cfg.tipo_practica, "Prácticas y pasantías");
                ui.checkbox(&mut self.cfg.tipo_junior, "Cargos junior o sin experiencia");
                ui.label(
                    egui::RichText::new("Con ambos apagados busca todo tipo de trabajos.")
                        .size(13.0)
                        .color(color::TEXTO_SUAVE),
                );
            });

            ui.add_space(12.0);
            tarjeta(ui, "Ubicación", ico::UBICACION, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.cfg.ubicacion)
                        .hint_text("Ej: Los Lagos, Santiago")
                        .desired_width(ui.available_width() - 20.0),
                );
                ui.add_space(4.0);
                ui.checkbox(&mut self.cfg.incluir_remoto, "Incluir trabajos remotos");
                ui.checkbox(&mut self.cfg.incluir_ingles, "Incluir avisos en inglés");
            });
            ui.add_space(20.0);
        });
    }

    fn pagina_portales(&mut self, ui: &mut egui::Ui) {
        cabecera(ui, "Portales", "Elige en qué sitios buscar avisos", self);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            tarjeta(ui, "Portales de Chile", ico::MALETA, |ui| {
                for &i in CHILE {
                    let (id, nombre) = FUENTES[i];
                    let mut activo = self.cfg.fuentes.get(id).copied().unwrap_or(true);
                    if ui.checkbox(&mut activo, nombre).changed() {
                        self.cfg.fuentes.insert(id.to_string(), activo);
                    }
                }
            });

            ui.add_space(12.0);
            tarjeta(ui, "Trabajo remoto", ico::NUBE, |ui| {
                for &i in REMOTO {
                    let (id, nombre) = FUENTES[i];
                    let mut activo = self.cfg.fuentes.get(id).copied().unwrap_or(true);
                    if ui.checkbox(&mut activo, nombre).changed() {
                        self.cfg.fuentes.insert(id.to_string(), activo);
                    }
                }
            });

            ui.add_space(12.0);
            tarjeta(ui, "Opciones avanzadas", ico::AJUSTES, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Páginas de FirstJob:");
                    ui.add(egui::DragValue::new(&mut self.cfg.firstjob_paginas).range(1..=10));
                });
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Clave de la API de Jooble (opcional):").size(13.0).color(color::TEXTO_SUAVE));
                let hint = if self.tiene_jooble { "Ya está guardada" } else { "" };
                ui.add(
                    egui::TextEdit::singleline(&mut self.jooble_key)
                        .password(true)
                        .hint_text(hint)
                        .desired_width(ui.available_width() - 20.0),
                );
            });
            ui.add_space(20.0);
        });
    }

    fn pagina_correo(&mut self, ui: &mut egui::Ui) {
        cabecera(ui, "Avisos por correo", "Recibe lo nuevo en tu bandeja automáticamente", self);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            tarjeta(ui, "Entrega de avisos", ico::SOBRE, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Cuenta que envía (fija):");
                    ui.label(egui::RichText::new(&self.remitente).strong().color(color::VERDE));
                });
                if !self.tiene_clave {
                    ui.horizontal(|ui| {
                        ui.label(ico::c(ico::ADVERTENCIA, 12.0, color::AMBAR));
                        ui.label(
                            egui::RichText::new("No hay contraseña guardada en secretos.json")
                                .size(13.0)
                                .color(color::AMBAR),
                        );
                    });
                }
                ui.add_space(6.0);
                ui.label("Recibir los avisos en:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.cfg.correo_destino)
                        .hint_text("Si lo dejas vacío, la cuenta de envío")
                        .desired_width(ui.available_width() - 20.0),
                );
                ui.add_space(4.0);
                ui.checkbox(&mut self.cfg.enviar_auto, "Enviar lo nuevo en cada búsqueda");
                ui.horizontal(|ui| {
                    ui.label(ico::c(ico::RELOJ, 12.0, color::VERDE));
                    ui.label("Repetir la búsqueda cada (horas, 0 = nunca):");
                    ui.add(egui::DragValue::new(&mut self.cfg.auto_horas).range(0.0..=48.0).speed(1.0));
                });
                if !self.correo_msg.is_empty() {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(&self.correo_msg).size(13.0).color(color::VERDE));
                }
            });

            ui.add_space(12.0);
            tarjeta(ui, "Comprobar el envío", ico::AVION_PAPEL, |ui| {
                if ui
                    .button(egui::RichText::new(format!("{}  Enviar correo de prueba", ico::AVION_PAPEL)))
                    .clicked()
                {
                    self.probar_correo();
                }
            });
            ui.add_space(20.0);
        });
    }
}

fn main() -> eframe::Result {
    env_logger::init(); // RUST_LOG=info para diagnóstico

    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("Buscador de empleo"),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            // Vulkan + GPU dedicada: el driver Intel (2021) presenta las
            // ventanas en negro con OpenGL
            supported_backends: eframe::wgpu::Backends::VULKAN,
            power_preference: eframe::wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "Buscador de empleo",
        opciones,
        Box::new(|cc| {
            // ---- fuentes: Font Awesome como respaldo para los iconos ----
            let mut fuentes_texto = egui::FontDefinitions::default();
            fuentes_texto.font_data.insert(
                "fa_solid".into(),
                egui::FontData::from_static(include_bytes!("../assets/fa-solid-900.ttf")).into(),
            );
            fuentes_texto.font_data.insert(
                "fa_regular".into(),
                egui::FontData::from_static(include_bytes!("../assets/fa-regular-400.ttf")).into(),
            );
            fuentes_texto
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .push("fa_solid".into());
            fuentes_texto
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .push("fa_regular".into());
            cc.egui_ctx.set_fonts(fuentes_texto);

            // ---- tipografía más grande ----
            cc.egui_ctx.style_mut(|style| {
                use egui::TextStyle;
                style.text_styles.insert(TextStyle::Body, egui::FontId::proportional(15.0));
                style.text_styles.insert(TextStyle::Button, egui::FontId::proportional(15.0));
                style.text_styles.insert(TextStyle::Small, egui::FontId::proportional(13.0));
                style.text_styles.insert(TextStyle::Heading, egui::FontId::proportional(22.0));
            });

            // ---- tema oscuro tipo dashboard ----
            let mut visuals = egui::Visuals::dark();
            visuals.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
            visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, color::TEXTO);
            visuals.widgets.noninteractive.weak_bg_fill = color::TARJETA;
            visuals.widgets.noninteractive.bg_fill = color::TARJETA;
            visuals.widgets.inactive.bg_fill = color::ELEVAR;
            visuals.widgets.inactive.weak_bg_fill = color::ELEVAR;
            visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, color::TEXTO);
            visuals.widgets.hovered.bg_fill = color::SEPARADOR;
            visuals.widgets.hovered.weak_bg_fill = color::SEPARADOR;
            visuals.widgets.active.bg_fill = color::ACENTO;
            visuals.widgets.active.weak_bg_fill = color::ACENTO;
            visuals.selection.stroke = egui::Stroke::new(1.5, color::ACENTO);
            visuals.panel_fill = color::FONDO;
            visuals.extreme_bg_color = color::LATERAL; // fondos de inputs
            visuals.faint_bg_color = color::TARJETA;
            visuals.window_fill = color::TARJETA;

            cc.egui_ctx.set_visuals(visuals);
            Ok(Box::new(App::new()))
        }),
    )
}
