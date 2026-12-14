//! Filtros de relevancia: tipos (práctica/junior), palabras del cargo y ubicación.
use crate::config::Config;
use regex::RegexBuilder;
use unidecode::unidecode;

pub fn norm(s: &str) -> String {
    unidecode(s).to_lowercase()
}

fn coincide(palabra: &str, texto: &str) -> bool {
    let p = norm(palabra).trim().to_string();
    if p.is_empty() {
        return false;
    }
    if let Some(re) = p.strip_prefix("re:") {
        // "re:..." = expresión regular directa
        return RegexBuilder::new(re)
            .case_insensitive(true)
            .build()
            .map(|r| r.is_match(texto))
            .unwrap_or(false);
    }
    let escapado = regex::escape(&p);
    let patron = if p.chars().count() <= 3 {
        format!(r"\b{escapado}\b")
    } else {
        escapado
    };
    RegexBuilder::new(&patron)
        .case_insensitive(true)
        .build()
        .map(|r| r.is_match(texto))
        .unwrap_or(false)
}

fn coincide_algunas(palabras: &[String], texto: &str) -> bool {
    palabras.iter().any(|p| coincide(p, texto))
}

const TIPO_PRACTICA: &[&str] = &["practic", "pasant", "trainee", r"re:\bintern(s|ship|ships)?\b"];
const TIPO_JUNIOR: &[&str] = &[
    "junior",
    "sin experiencia",
    "recien egresad",
    r"re:\bentry.?level\b",
    r"re:\bgraduate\b",
];

pub fn es_relevante(titulo: &str, texto: &str, tipo_texto: &str, cfg: &Config) -> bool {
    let mut tipos: Vec<String> = Vec::new();
    if cfg.tipo_practica {
        tipos.extend(TIPO_PRACTICA.iter().map(|s| s.to_string()));
    }
    if cfg.tipo_junior {
        tipos.extend(TIPO_JUNIOR.iter().map(|s| s.to_string()));
    }
    if !tipos.is_empty() && !coincide_algunas(&tipos, tipo_texto) {
        return false;
    }
    if !cfg.palabras_rol.is_empty() {
        let juntos = format!("{titulo} {texto}");
        if !coincide_algunas(&cfg.palabras_rol, &juntos) {
            return false;
        }
    }
    let ubic = norm(&cfg.ubicacion).trim().to_string();
    if !ubic.is_empty() {
        let juntos = norm(&format!("{titulo} {texto}"));
        if !juntos.contains(&ubic) && !(cfg.incluir_remoto && juntos.contains("remot")) {
            return false;
        }
    }
    true
}

/// Prefijo de búsquedas: "practica " solo si se filtra por prácticas.
pub fn prefijo(cfg: &Config) -> &'static str {
    if cfg.tipo_practica {
        "practica "
    } else {
        ""
    }
}

pub fn palabras_busqueda(cfg: &Config, n: usize) -> Vec<String> {
    let v: Vec<String> = cfg
        .palabras_rol
        .iter()
        .map(|p| p.trim().to_string())
        .filter(|p| p.chars().count() > 2)
        .take(n)
        .collect();
    if v.is_empty() {
        vec![String::new()]
    } else {
        v
    }
}

pub static PRESETS: std::sync::LazyLock<std::collections::BTreeMap<String, Vec<String>>> =
    std::sync::LazyLock::new(|| {
        let p: &[(&str, &[&str])] = &[
            ("Analista Programador / Informática", &["programador", "desarrollador", "developer", "software", "backend", "frontend", "full stack", "python", "django", "informatica", "sql", "web", "devops", "inteligencia artificial", "automatizacion"]),
            ("Datos y análisis", &["datos", "data", "analista de datos", "bi", "power bi", "sql", "estadistica", "python", "machine learning"]),
            ("Redes y soporte TI", &["soporte ti", "soporte tecnico", "redes", "infraestructura", "sistemas", "helpdesk", "ciberseguridad", "servidores"]),
            ("Diseño gráfico / UX", &["diseno", "disenador", "grafico", "ux", "ui", "contenido", "audiovisual"]),
            ("Ventas y comercial", &["ventas", "comercial", "vendedor", "ejecutivo comercial", "televentas", "key account", "clientes", "retail"]),
            ("Marketing y redes", &["marketing", "community manager", "redes sociales", "publicidad", "seo", "sem", "contenido", "branding"]),
            ("Salud", &["enfermer", "kinesiolog", "nutricion", "psicolog", "paramedic", "odontolog", "medic", "fonoaudiolog"]),
            ("Educación", &["profesor", "educadora", "pedagog", "parvulos", "docente", "tutor", "ayudantia"]),
            ("Logística y bodega", &["logistica", "bodega", "almacen", "inventario", "abastecimiento", "distribucion", "operador", "conduct"]),
            ("Administración y finanzas", &["administracion", "finanzas", "contabilidad", "contable", "analista", "control de gestion", "recursos humanos", "rrhh"]),
            ("Prevención de riesgos", &["prevencion", "riesgos", "seguridad y salud", "ssoma", "hse"]),
            ("Personalizada", &[]),
        ];
        p.iter()
            .map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect()))
            .collect()
    });
