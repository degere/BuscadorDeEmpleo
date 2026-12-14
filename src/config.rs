//! Configuración, secretos e historial de avisos vistos.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub carrera: String,
    pub palabras_rol: Vec<String>,
    pub tipo_practica: bool,
    pub tipo_junior: bool,
    pub ubicacion: String,
    pub incluir_remoto: bool,
    pub incluir_ingles: bool,
    pub fuentes: std::collections::BTreeMap<String, bool>,
    pub firstjob_paginas: u32,
    pub correo_destino: String,
    pub enviar_auto: bool,
    pub auto_horas: f64,
}

impl Default for Config {
    fn default() -> Self {
        let mut fuentes = std::collections::BTreeMap::new();
        for k in [
            "chiletrabajos", "chiletrabajos_practicas", "jooble", "computrabajo",
            "firstjob", "getonboard", "remotive", "remoteok", "weworkremotely",
            "himalayas", "jobicy", "workingnomads",
        ] {
            fuentes.insert(k.to_string(), true);
        }
        fuentes.insert("linkedin".to_string(), false);
        Self {
            carrera: "Analista Programador / Informática".into(),
            palabras_rol: [
                "programador", "desarrollador", "developer", "software", "backend",
                "frontend", "full stack", "python", "django", "informatica", "sql",
                "web", "devops", "inteligencia artificial", "automatizacion",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            tipo_practica: true,
            tipo_junior: true,
            ubicacion: String::new(),
            incluir_remoto: true,
            incluir_ingles: true,
            fuentes,
            firstjob_paginas: 4,
            correo_destino: String::new(),
            enviar_auto: true,
            auto_horas: 0.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Secretos {
    pub smtp_user: String,
    pub smtp_password: String,
    #[serde(default)]
    pub jooble_key: String,
}

/// Carpeta donde viven los datos: junto al ejecutable.
/// En desarrollo (target/debug|release) usa la raíz del proyecto.
pub fn base() -> PathBuf {
    let mut exe = std::env::current_exe().expect("no pude hallar el ejecutable");
    exe.pop();
    let en_target = exe
        .ancestors()
        .position(|p| p.file_name().is_some_and(|n| n == "target"));
    if let Some(i) = en_target {
        if let Some(proyecto) = exe.ancestors().nth(i + 3) {
            return proyecto.to_path_buf();
        }
    }
    exe
}

fn ruta(nombre: &str) -> PathBuf {
    base().join(nombre)
}

pub fn cargar_config() -> Config {
    fs::read_to_string(ruta("config.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn guardar_config(cfg: &Config) {
    let json = serde_json::to_string_pretty(cfg).expect("serializar config");
    let _ = fs::write(ruta("config.json"), json);
}

pub fn cargar_secretos() -> Secretos {
    fs::read_to_string(ruta("secretos.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn guardar_secretos(sec: &Secretos) {
    let json = serde_json::to_string(sec).expect("serializar secretos");
    let _ = fs::write(ruta("secretos.json"), json);
}

pub fn cargar_vistos() -> HashSet<String> {
    fs::read_to_string(ruta("seen.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn guardar_vistos(vistos: &HashSet<String>) {
    let mut v: Vec<&String> = vistos.iter().collect();
    v.sort();
    if v.len() > 5000 {
        v = v.split_off(v.len() - 5000);
    }
    if let Ok(json) = serde_json::to_string(&v) {
        let _ = fs::write(ruta("seen.json"), json);
    }
}
