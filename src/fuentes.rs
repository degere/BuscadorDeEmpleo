//! Fuentes de empleo: lectores de RSS, HTML y APIs, uno por portal.
use crate::config::{cargar_secretos, Config};
use crate::filtros::{norm, palabras_busqueda, prefijo};
use quick_xml::events::Event;
use quick_xml::Reader;
use regex::Regex;
use scraper::{Html, Selector};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Clone, serde::Serialize)]
pub struct Aviso {
    pub fuente: String,
    pub titulo: String,
    pub url: String,
    pub texto: String,
    pub tipo_texto: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

pub fn cliente() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .user_agent(UA)
        .cookie_store(true)
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .expect("cliente http")
}

fn get_texto(c: &reqwest::blocking::Client, url: &str, referer: Option<&str>) -> Result<String, String> {
    let mut peticion = c.get(url).header("Accept-Language", "es-CL,es;q=0.9,en;q=0.8");
    if let Some(r) = referer {
        peticion = peticion.header("Referer", r);
    }
    peticion
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .text()
        .map_err(|e| e.to_string())
}

fn get_json(c: &reqwest::blocking::Client, url: &str) -> Result<Value, String> {
    let t = get_texto(c, url, None)?;
    serde_json::from_str(&t).map_err(|e| e.to_string())
}

fn post_json(url: &str, cuerpo: &Value) -> Result<Value, String> {
    let c = reqwest::blocking::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|e| e.to_string())?;
    let r = c.post(url).json(cuerpo).send().and_then(|r| r.error_for_status());
    let t = r.map_err(|e| e.to_string())?.text().map_err(|e| e.to_string())?;
    serde_json::from_str(&t).map_err(|e| e.to_string())
}

/// (href, texto) de todos los <a> del documento.
fn enlaces(html: &str) -> Vec<(String, String)> {
    let doc = Html::parse_document(html);
    let sel = Selector::parse("a").expect("selector a");
    doc.select(&sel)
        .filter_map(|a| {
            let href = a.value().attr("href")?.to_string();
            let texto: String = a.text().collect::<Vec<_>>().join(" ");
            let texto = texto.split_whitespace().collect::<Vec<_>>().join(" ");
            Some((href, texto))
        })
        .collect()
}

fn sin_html(s: &str) -> String {
    let sin = Regex::new(r"<[^>]+>").unwrap().replace_all(s, " ");
    let dec = de_entidades(&sin);
    let plano: String = dec.split_whitespace().collect::<Vec<_>>().join(" ");
    plano.chars().take(1500).collect()
}

/// Decodifica las entidades HTML numéricas y las más comunes.
fn de_entidades(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut resto = s;
    while let Some(pos) = resto.find('&') {
        out.push_str(&resto[..pos]);
        resto = &resto[pos..];
        if let Some(fin) = resto[1..].find(';').map(|p| p + 1) {
            let entidad = &resto[..fin];
            let decodificada: Option<String> = match entidad {
                "&amp;" => Some("&".into()), "&lt;" => Some("<".into()), "&gt;" => Some(">".into()),
                "&quot;" => Some("\"".into()), "&#39;" | "&apos;" => Some("'".into()),
                "&nbsp;" => Some(" ".into()),
                _ => {
                    if let Some(hex) = entidad.strip_prefix("&#x").and_then(|e| e.strip_suffix(';')) {
                        u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).map(|c| c.to_string())
                    } else if let Some(dec) = entidad.strip_prefix("&#").and_then(|e| e.strip_suffix(';')) {
                        dec.parse::<u32>().ok().and_then(char::from_u32).map(|c| c.to_string())
                    } else { None }
                }
            };
            match decodificada {
                Some(d) => out.push_str(&d),
                None => out.push_str(entidad),
            }
            resto = &resto[fin..];
        } else {
            out.push('&');
            resto = &resto[1..];
        }
    }
    out.push_str(resto);
    out
}

/// Ítems de un RSS: (titulo, link, description, categories)
struct RssItem {
    titulo: String,
    link: String,
    descripcion: String,
    categorias: String,
}

fn parse_rss(xml: &str) -> Vec<RssItem> {
    let mut lector = Reader::from_str(xml);
    lector.config_mut().trim_text(true);
    let mut items = Vec::new();
    let mut actual: Option<RssItem> = None;
    let mut etiqueta = String::new();
    let mut en_item = false;
    let mut en_categoria = false;
    let mut buf = Vec::new();
    loop {
        match lector.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let nombre = String::from_utf8_lossy(e.name().as_ref()).to_string();
                etiqueta = nombre.clone();
                match nombre.as_str() {
                    "item" | "entry" => {
                        en_item = true;
                        actual = Some(RssItem {
                            titulo: String::new(),
                            link: String::new(),
                            descripcion: String::new(),
                            categorias: String::new(),
                        });
                    }
                    "category" if en_item => en_categoria = true,
                    _ => {}
                }
            }
            Ok(Event::Text(t)) => {
                let txt = t.unescape().unwrap_or_default().to_string();
                if let Some(a) = actual.as_mut() {
                    match etiqueta.as_str() {
                        "title" => a.titulo.push_str(&txt),
                        "link" => a.link.push_str(&txt),
                        "description" | "summary" | "content" => {
                            if a.descripcion.len() < 1500 {
                                a.descripcion.push_str(&txt)
                            }
                        }
                        _ => {}
                    }
                    if en_categoria {
                        if !a.categorias.is_empty() {
                            a.categorias.push(' ');
                        }
                        a.categorias.push_str(&txt);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let nombre = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if nombre == "category" {
                    en_categoria = false;
                }
                etiqueta.clear();
            }
            Ok(Event::Empty(e)) => {
                let nombre = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if let (true, Some(a)) = (en_item, actual.as_mut()) {
                    if nombre == "link" {
                        // Atom: el enlace está en el atributo href
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"href" {
                                a.link.push_str(&attr.unescape_value().unwrap_or_default());
                            }
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        if let (true, Some(a)) = (en_item, actual.take()) {
            items.push(a);
            en_item = false;
        }
        buf.clear();
    }
    items
}

// ---------------------------------------------------------------- helpers comunes
static REMOTO_OK: LazyLock<Vec<String>> = LazyLock::new(|| {
    ["worldwide", "anywhere", "latam", "latin america", "south america", "chile", "americas", "global"]
        .iter()
        .map(|s| s.to_string())
        .collect()
});

fn remoto_ok(ubicacion: &str) -> bool {
    let u = norm(ubicacion).trim().to_string();
    u.is_empty() || REMOTO_OK.iter().any(|k| u.contains(k.as_str()))
}

fn urljoin(base: &str, href: &str) -> String {
    if href.starts_with("http") {
        href.to_string()
    } else if let Some(raiz) = base.split('/').nth(2) {
        format!("https://{raiz}{}", if href.starts_with('/') { href.to_string() } else { format!("/{href}") })
    } else {
        href.to_string()
    }
}

// ---------------------------------------------------------------- Chiletrabajos
pub fn chiletrabajos(c: &reqwest::blocking::Client, _cfg: &Config) -> Result<Vec<Aviso>, String> {
    let xml = get_texto(c, "https://www.chiletrabajos.cl/rss.xml", None)?;
    Ok(parse_rss(&xml)
        .into_iter()
        .map(|i| Aviso {
            fuente: "Chiletrabajos".into(),
            titulo: i.titulo.clone(),
            url: i.link.clone(),
            texto: sin_html(&i.descripcion),
            tipo_texto: i.titulo,
            id: None,
        })
        .filter(|a| !a.url.is_empty())
        .collect())
}

pub fn chiletrabajos_practicas(c: &reqwest::blocking::Client, _cfg: &Config) -> Result<Vec<Aviso>, String> {
    let html = get_texto(c, "https://www.chiletrabajos.cl/trabajos/practicas", None)?;
    let patron = Regex::new(r"/trabajo/(?!postular)[^/?#]*\d").unwrap();
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    for (href, texto) in enlaces(&html) {
        if !patron.is_match(&href) || texto.is_empty() {
            continue;
        }
        let url = urljoin("https://www.chiletrabajos.cl", &href);
        if !vistos.insert(url.clone()) {
            continue;
        }
        let titulo: String = texto.chars().take(120).collect();
        out.push(Aviso {
            fuente: "Chiletrabajos".into(),
            url,
            texto: texto.clone(),
            titulo,
            tipo_texto: format!("práctica {texto}"),
            id: None,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------- FirstJob
pub fn firstjob(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    let patron = Regex::new(r"/oferta/\d+/").unwrap();
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    for p in 1..=cfg.firstjob_paginas.clamp(1, 10) {
        let url = if p > 1 {
            format!("https://firstjob.me/ofertas?page={p}")
        } else {
            "https://firstjob.me/ofertas".to_string()
        };
        let html = get_texto(c, &url, None)?;
        for (href, texto) in enlaces(&html) {
            if !patron.is_match(&href) || texto.is_empty() {
                continue;
            }
            let url = urljoin("https://firstjob.me", &href);
            if !vistos.insert(url.clone()) {
                continue;
            }
            let titulo: String = texto.chars().take(110).collect();
            out.push(Aviso {
                fuente: "FirstJob".into(),
                url,
                texto: texto.clone(),
                titulo,
                tipo_texto: texto,
                id: None,
            });
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- Get on Board
pub fn getonboard(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    let mut consultas: Vec<String> = if cfg.tipo_practica {
        vec!["practica", "practicante", "trainee"].iter().map(|s| s.to_string()).collect()
    } else {
        palabras_busqueda(cfg, 4)
    };
    if cfg.tipo_junior {
        consultas.push("junior".into());
    }
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    for q in consultas {
        let url = format!(
            "https://www.getonbrd.com/api/v0/search/jobs?per_page=50&query={}",
            urlencoding::encode(&q)
        );
        let data = get_json(c, &url)?;
        for it in data["data"].as_array().cloned().unwrap_or_default() {
            let attrs = &it["attributes"];
            let link = attrs["links"]["public_url"]
                .as_str()
                .or_else(|| it["links"]["public_url"].as_str())
                .unwrap_or("")
                .to_string();
            if link.is_empty() || !vistos.insert(link.clone()) {
                continue;
            }
            let paises: Vec<String> = attrs["countries"]
                .as_array()
                .map(|a| a.iter().map(|v| v.to_string()).collect())
                .unwrap_or_default();
            if !paises.is_empty()
                && !paises
                    .iter()
                    .any(|x| norm(x).contains("chile") || x.trim_matches('"').eq_ignore_ascii_case("CL"))
            {
                continue;
            }
            let titulo = attrs["title"].as_str().unwrap_or("").to_string();
            let texto = sin_html(attrs["description"].as_str().unwrap_or(""));
            out.push(Aviso {
                fuente: "Get on Board".into(),
                url: link,
                texto,
                titulo: titulo.clone(),
                tipo_texto: titulo,
                id: None,
            });
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- Jooble
pub fn jooble(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    let key = cargar_secretos().jooble_key.trim().to_string();
    if !key.is_empty() {
        return jooble_api(cfg, &key);
    }
    jooble_web(c, cfg)
}

fn jooble_api(cfg: &Config, key: &str) -> Result<Vec<Aviso>, String> {
    let mut lugar = cfg.ubicacion.trim().to_string();
    if lugar.is_empty() {
        lugar = "Chile".into();
    }
    if !norm(&lugar).contains("chile") {
        lugar = format!("{lugar}, Chile");
    }
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    for w in palabras_busqueda(cfg, 4) {
        let cuerpo = serde_json::json!({
            "keywords": format!("{}{}", prefijo(cfg), w).trim(),
            "location": lugar,
            "page": "1"
        });
        let data = post_json(&format!("https://jooble.org/api/{key}"), &cuerpo)?;
        for j in data["jobs"].as_array().cloned().unwrap_or_default() {
            let link = j["link"].as_str().unwrap_or("").to_string();
            let ident = match &j["id"] {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => link.clone(),
            };
            if link.is_empty() || !vistos.insert(ident.clone()) {
                continue;
            }
            let titulo = sin_html(j["title"].as_str().unwrap_or(""));
            let texto = [
                sin_html(j["snippet"].as_str().unwrap_or("")),
                j["company"].as_str().unwrap_or("").to_string(),
                j["location"].as_str().unwrap_or("").to_string(),
            ]
            .join(" ");
            let tipo_texto = format!("{titulo} {texto}");
            out.push(Aviso {
                fuente: "Jooble".into(),
                titulo,
                url: link.clone(),
                texto,
                tipo_texto,
                id: Some(format!("jooble:{ident}")),
            });
        }
    }
    Ok(out)
}

fn jooble_web(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    let _ = get_texto(c, "https://cl.jooble.org/", None); // cookies iniciales
    let lugar = if cfg.ubicacion.trim().is_empty() {
        "Chile".to_string()
    } else {
        cfg.ubicacion.trim().replace(' ', "-")
    };
    let lugar_url = urlencoding::encode(&lugar).to_string();
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    let mut hubo_error = None;
    let palabras: Vec<String> = {
        let v = palabras_busqueda(cfg, 4);
        v.iter().filter(|p| !p.is_empty()).cloned().collect()
    };
    for w in if palabras.is_empty() { vec![String::new()] } else { palabras } {
        let base = format!("{}{}", prefijo(cfg), w.trim()).trim().to_string();
        let slug: String = base.replace(' ', "-");
        let url = format!("https://cl.jooble.org/trabajo-{slug}/{lugar_url}");
        let html = match get_texto(c, &url, Some("https://cl.jooble.org/")) {
            Ok(h) => h,
            Err(e) => {
                hubo_error = Some(e);
                continue;
            }
        };
        let doc = Html::parse_document(&html);
        let sel_h2 = Selector::parse("h2 a").unwrap();
        for el in doc.select(&sel_h2) {
            let href = el.value().attr("href").unwrap_or("");
            if !href.contains("/away/") {
                continue;
            }
            let titulo: String = el.text().collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
            let url = urljoin("https://cl.jooble.org", href);
            let ident = url.split('?').next().unwrap_or(&url).to_string();
            if titulo.is_empty() || !vistos.insert(ident.clone()) {
                continue;
            }
            // texto: el bloque contenedor del resultado (empresa, lugar…)
            let mut texto = String::new();
            if let Some(padre) = el.parent().and_then(scraper::ElementRef::wrap) {
                let t: String = padre.text().collect::<Vec<_>>().join(" ");
                texto = t.split_whitespace().collect::<Vec<_>>().join(" ");
                if texto.len() > 400 {
                    texto = texto.chars().take(400).collect();
                }
            }
            let tipo_texto = format!("{titulo} {texto}");
            out.push(Aviso {
                fuente: "Jooble".into(),
                titulo,
                url: url.clone(),
                texto: texto.clone(),
                tipo_texto,
                id: Some(ident),
            });
        }
    }
    if out.is_empty() {
        if let Some(e) = hubo_error {
            let bloqueado = e.contains("403") || e.contains("429") || e.contains("401");
            return Err(if bloqueado {
                "Jooble bloqueó la lectura. Pide una clave gratis en jooble.org/api/about y pégala en «Dónde busco».".into()
            } else {
                e
            });
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- Computrabajo
pub fn computrabajo(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    let patron = Regex::new(r"/ofertas-de-trabajo/oferta-de-trabajo").unwrap();
    let lugar = norm(&cfg.ubicacion).trim().replace(' ', "-");
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    let mut error = None;
    for w in palabras_busqueda(cfg, 3) {
        let base = format!("{}{}", prefijo(cfg), w);
        let slug: String = norm(&base)
            .chars()
            .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        let url = if lugar.is_empty() {
            format!("https://cl.computrabajo.com/trabajo-de-{slug}")
        } else {
            format!("https://cl.computrabajo.com/trabajo-de-{slug}-en-{lugar}")
        };
        let html = match get_texto(c, &url, None) {
            Ok(h) => h,
            Err(e) => {
                error = Some(e);
                continue;
            }
        };
        for (href, texto) in enlaces(&html) {
            if !patron.is_match(&href) || texto.is_empty() {
                continue;
            }
            let url = urljoin("https://cl.computrabajo.com", &href).split('?').next().unwrap_or("").to_string();
            if !vistos.insert(url.clone()) {
                continue;
            }
            let titulo: String = texto.chars().take(120).collect();
            out.push(Aviso {
                fuente: "Computrabajo".into(),
                titulo,
                url,
                texto: format!("{texto} {w}"),
                tipo_texto: texto,
                id: None,
            });
        }
    }
    if out.is_empty() {
        if let Some(e) = error {
            return Err(e);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- LinkedIn
pub fn linkedin(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    let mut lugar = cfg.ubicacion.trim().to_string();
    lugar = if lugar.is_empty() { "Chile".into() } else { format!("{lugar}, Chile") };
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    let mut error = None;
    for w in palabras_busqueda(cfg, 3) {
        let url = format!(
            "https://www.linkedin.com/jobs-guest/jobs/api/seeMoreJobPostings/search?keywords={}&location={}&f_TPR=r2592000&start=0",
            urlencoding::encode(format!("{}{}", prefijo(cfg), w).trim()),
            urlencoding::encode(&lugar)
        );
        let html = match get_texto(c, &url, None) {
            Ok(h) => h,
            Err(e) => {
                error = Some(e);
                continue;
            }
        };
        for (href, texto) in enlaces(&html) {
            if !href.contains("/jobs/view/") || texto.is_empty() {
                continue;
            }
            let ident = href.split('?').next().unwrap_or("").to_string();
            if !vistos.insert(ident.clone()) {
                continue;
            }
            let titulo: String = texto.chars().take(120).collect();
            out.push(Aviso {
                fuente: "LinkedIn".into(),
                titulo,
                url: ident.clone(),
                texto: format!("{texto} {w}"),
                tipo_texto: texto,
                id: Some(ident),
            });
        }
    }
    if out.is_empty() {
        if let Some(e) = error {
            return Err(e);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- Remoto (JSON)
pub fn remotive(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    if !cfg.incluir_ingles {
        return Ok(vec![]);
    }
    let data = get_json(c, "https://remotive.com/api/remote-jobs?limit=300")?;
    Ok(data["jobs"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|j| {
            let url = j["url"].as_str()?;
            let ubic = j["candidate_required_location"].as_str().unwrap_or("");
            if !remoto_ok(ubic) {
                return None;
            }
            let titulo = j["title"].as_str().unwrap_or("").to_string();
            Some(Aviso {
                fuente: "Remotive (remoto)".into(),
                titulo: titulo.clone(),
                url: url.to_string(),
                texto: sin_html(j["description"].as_str().unwrap_or("")),
                tipo_texto: titulo,
                id: None,
            })
        })
        .collect())
}

pub fn remoteok(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    if !cfg.incluir_ingles {
        return Ok(vec![]);
    }
    let data = get_json(c, "https://remoteok.com/api")?;
    Ok(data
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|j| {
            let url = j["url"].as_str()?;
            let posicion = j["position"].as_str()?;
            if !remoto_ok(j["location"].as_str().unwrap_or("")) {
                return None;
            }
            let tags: Vec<&str> = j["tags"]
                .as_array()
                .map(|a| a.iter().filter_map(|t| t.as_str()).collect())
                .unwrap_or_default();
            Some(Aviso {
                fuente: "RemoteOK (remoto)".into(),
                titulo: posicion.to_string(),
                url: url.to_string(),
                texto: format!(
                    "{} {}",
                    sin_html(j["description"].as_str().unwrap_or("")),
                    tags.join(" ")
                ),
                tipo_texto: posicion.to_string(),
                id: None,
            })
        })
        .collect())
}

pub fn weworkremotely(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    if !cfg.incluir_ingles {
        return Ok(vec![]);
    }
    let categorias = [
        "remote-programming-jobs",
        "remote-full-stack-programming-jobs",
        "remote-back-end-programming-jobs",
        "remote-design-jobs",
        "remote-customer-support-jobs",
        "remote-devops-sysadmin-jobs",
    ];
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    let mut error = None;
    for cat in categorias {
        let url = format!("https://weworkremotely.com/categories/{cat}.rss");
        let xml = match get_texto(c, &url, None) {
            Ok(x) => x,
            Err(e) => {
                error = Some(e);
                continue;
            }
        };
        for i in parse_rss(&xml) {
            if i.link.is_empty() || !vistos.insert(i.link.clone()) || !remoto_ok(&i.categorias) {
                continue;
            }
            out.push(Aviso {
                fuente: "We Work Remotely (remoto)".into(),
                titulo: i.titulo.clone(),
                url: i.link,
                texto: sin_html(&i.descripcion),
                tipo_texto: i.titulo,
                id: None,
            });
        }
    }
    if out.is_empty() {
        if let Some(e) = error {
            return Err(e);
        }
    }
    Ok(out)
}

pub fn himalayas(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    if !cfg.incluir_ingles {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    let mut error = None;
    for w in palabras_busqueda(cfg, 2) {
        for nivel in ["intern", "junior"] {
            for pais in ["&country=CL", ""] {
                let texto_busqueda = format!("{nivel} {w}").trim().to_string();
                let q = urlencoding::encode(&texto_busqueda);
                let url = format!("https://himalayas.app/jobs/api/search?sort=recent&q={q}{pais}");
                let data = match get_json(c, &url) {
                    Ok(d) => d,
                    Err(e) => {
                        error = Some(e);
                        continue;
                    }
                };
                for j in data["jobs"].as_array().cloned().unwrap_or_default() {
                    let guid = j["guid"].as_str().unwrap_or("");
                    let link = if guid.starts_with("http") {
                        guid.to_string()
                    } else {
                        j["applicationLink"].as_str().unwrap_or("").to_string()
                    };
                    if link.is_empty() || !vistos.insert(link.clone()) {
                        continue;
                    }
                    if pais.is_empty() {
                        let restr: Vec<String> = j["locationRestrictions"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                            .unwrap_or_default();
                        if !restr.is_empty() && !restr.iter().any(|r| remoto_ok(r)) {
                            continue;
                        }
                    }
                    let titulo = j["title"].as_str().unwrap_or("").to_string();
                    let empresa = j["companyName"].as_str().unwrap_or("");
                    let texto = format!(
                        "{} {empresa}",
                        sin_html(j["description"].as_str().unwrap_or(j["excerpt"].as_str().unwrap_or("")))
                    );
                    let tipo = {
                        let sen: Vec<String> = j["seniority"]
                            .as_array()
                            .map(|a| a.iter().map(|v| v.to_string()).collect())
                            .unwrap_or_default();
                        format!("{titulo} {}", sen.join(" "))
                    };
                    out.push(Aviso {
                        fuente: "Himalayas (remoto)".into(),
                        titulo,
                        url: link,
                        texto,
                        tipo_texto: tipo,
                        id: None,
                    });
                }
            }
        }
    }
    if out.is_empty() {
        if let Some(e) = error {
            return Err(e);
        }
    }
    Ok(out)
}

pub fn jobicy(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    if !cfg.incluir_ingles {
        return Ok(vec![]);
    }
    let mut consultas = vec!["count=100".to_string()];
    for w in palabras_busqueda(cfg, 2).into_iter().filter(|w| !w.is_empty()) {
        consultas.push(format!("count=50&tag={}", urlencoding::encode(&w)));
    }
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    let mut error = None;
    for cons in consultas {
        let data = match get_json(c, &format!("https://jobicy.com/api/v2/remote-jobs?{cons}")) {
            Ok(d) => d,
            Err(e) => {
                error = Some(e);
                continue;
            }
        };
        for j in data["jobs"].as_array().cloned().unwrap_or_default() {
            let link = j["url"].as_str().unwrap_or("").to_string();
            let geo = match &j["jobGeo"] {
                Value::Array(a) => a.iter().map(|v| v.as_str().unwrap_or("")).collect::<Vec<_>>().join(" "),
                Value::String(s) => s.clone(),
                _ => String::new(),
            };
            if link.is_empty() || !vistos.insert(link.clone()) || !remoto_ok(&geo) {
                continue;
            }
            let nivel = match &j["jobLevel"] {
                Value::Array(a) => a.iter().map(|v| v.as_str().unwrap_or("")).collect::<Vec<_>>().join(" "),
                Value::String(s) => s.clone(),
                _ => String::new(),
            };
            let titulo = sin_html(j["jobTitle"].as_str().unwrap_or(""));
            let tipo_texto = format!("{titulo} {nivel}");
            out.push(Aviso {
                fuente: "Jobicy (remoto)".into(),
                titulo,
                url: link,
                texto: sin_html(j["jobDescription"].as_str().unwrap_or(j["jobExcerpt"].as_str().unwrap_or(""))),
                tipo_texto,
                id: None,
            });
        }
    }
    if out.is_empty() {
        if let Some(e) = error {
            return Err(e);
        }
    }
    Ok(out)
}

pub fn workingnomads(c: &reqwest::blocking::Client, cfg: &Config) -> Result<Vec<Aviso>, String> {
    if !cfg.incluir_ingles {
        return Ok(vec![]);
    }
    let data = get_json(c, "https://www.workingnomads.com/api/exposed_jobs/")?;
    Ok(data
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|j| {
            let link = j["url"].as_str()?;
            if !remoto_ok(j["location"].as_str().unwrap_or("")) {
                return None;
            }
            let titulo = j["title"].as_str().unwrap_or("").to_string();
            Some(Aviso {
                fuente: "Working Nomads (remoto)".into(),
                titulo: titulo.clone(),
                url: link.to_string(),
                texto: format!(
                    "{} {}",
                    sin_html(j["description"].as_str().unwrap_or("")),
                    j["tags"].to_string()
                ),
                tipo_texto: titulo,
                id: None,
            })
        })
        .collect())
}

// ---------------------------------------------------------------- despachador
pub fn buscar(cfg: &Config) -> (Vec<Aviso>, Vec<String>) {
    let cliente = cliente();
    let activas: Vec<(&str, fn(&reqwest::blocking::Client, &Config) -> Result<Vec<Aviso>, String>)> = vec![
        ("chiletrabajos", chiletrabajos),
        ("chiletrabajos_practicas", chiletrabajos_practicas),
        ("jooble", jooble),
        ("computrabajo", computrabajo),
        ("firstjob", firstjob),
        ("getonboard", getonboard),
        ("remotive", remotive),
        ("remoteok", remoteok),
        ("weworkremotely", weworkremotely),
        ("himalayas", himalayas),
        ("jobicy", jobicy),
        ("workingnomads", workingnomads),
        ("linkedin", linkedin),
    ];
    let activas: Vec<_> = activas
        .into_iter()
        .filter(|(k, _)| cfg.fuentes.get(*k).copied().unwrap_or(false))
        .collect();

    let resultados: Vec<(String, Result<Vec<Aviso>, String>)> = std::thread::scope(|s| {
        let manijas: Vec<_> = activas
            .iter()
            .map(|(k, f)| {
                let c = &cliente;
                let cfg_ref = cfg;
                s.spawn(move || ((*k).to_string(), f(c, cfg_ref)))
            })
            .collect();
        manijas.into_iter().filter_map(|m| m.join().ok()).collect()
    });

    let mut encontrados = Vec::new();
    let mut errores = Vec::new();
    let mut vistos = HashSet::new();
    for (nombre, res) in resultados {
        match res {
            Ok(items) => {
                let relevantes: Vec<Aviso> = items
                    .into_iter()
                    .filter(|a| {
                        crate::filtros::es_relevante(&a.titulo, &a.texto, &a.tipo_texto, cfg)
                    })
                    .collect();
                log::info!("{nombre}: {} relevantes", relevantes.len());
                for a in relevantes {
                    let clave = clave_aviso(&a);
                    if vistos.insert(clave) {
                        encontrados.push(a);
                    }
                }
            }
            Err(e) => errores.push(format!("{nombre} ({e})")),
        }
    }
    (encontrados, errores)
}

pub fn clave_aviso(a: &Aviso) -> String {
    a.id.clone().unwrap_or_else(|| a.url.clone())
}
