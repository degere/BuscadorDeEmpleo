//! Envío de correo por Gmail (SMTP con TLS).
use crate::config::Secretos;
use crate::fuentes::Aviso;
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn cuerpo_html(avisos: &[Aviso]) -> String {
    let mut filas = String::new();
    for a in avisos {
        filas.push_str(&format!(
            "<li><b>{}</b>: <a href=\"{}\">{}</a></li>",
            escape_html(&a.fuente),
            escape_html(&a.url),
            escape_html(&a.titulo)
        ));
    }
    format!("<ul>{filas}</ul>")
}

fn texto_plano(avisos: &[Aviso]) -> String {
    avisos
        .iter()
        .map(|a| format!("[{}] {}\n{}", a.fuente, a.titulo, a.url))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn mailbox(direccion: &str) -> Result<Mailbox, String> {
    direccion.parse().map_err(|e| format!("correo inválido: {e}"))
}

pub fn enviar(
    avisos: &[Aviso],
    sec: &Secretos,
    destino: &str,
    asunto: Option<&str>,
) -> Result<(), String> {
    if sec.smtp_user.is_empty() || sec.smtp_password.is_empty() {
        return Err("No hay cuenta de envío configurada.".into());
    }
    let asunto = asunto
        .map(str::to_string)
        .unwrap_or_else(|| format!("{} avisos nuevos para ti", avisos.len()));

    let msg = Message::builder()
        .from(mailbox(&sec.smtp_user)?)
        .to(mailbox(destino)?)
        .subject(&asunto)
        .multipart(MultiPart::alternative_plain_html(
            texto_plano(avisos),
            cuerpo_html(avisos),
        ))
        .map_err(|e| e.to_string())?;

    let smtp = SmtpTransport::relay("smtp.gmail.com")
        .map_err(|e| e.to_string())?
        .port(465)
        .credentials(Credentials::new(
            sec.smtp_user.clone(),
            sec.smtp_password.clone(),
        ))
        .build();

    smtp.send(&msg).map(|_| ()).map_err(|e| {
        let txt = e.to_string();
        if txt.to_lowercase().contains("auth") || txt.contains("535") || txt.contains("5.7") {
            "Gmail rechazó el usuario o la contraseña. Usa una contraseña de aplicación de 16 letras (myaccount.google.com/apppasswords).".to_string()
        } else {
            txt
        }
    })
}
