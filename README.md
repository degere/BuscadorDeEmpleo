# 🔎 Buscador de empleo

![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/GUI-egui-orange?style=for-the-badge)
![Platform](https://img.shields.io/badge/Platform-Windows-blue?style=for-the-badge)

> 🐈 **degere** — Encuentra prácticas, cargos junior o cualquier trabajo —
> todos los avisos de varios portales en una sola app, con alertas por correo.

**Autor:** degere · Este proyecto es de mi autoría.

**Buscador de empleo** es una aplicación nativa escrita en **Rust** (sin
WebView ni navegador embebido) que revisa múltiples portales de empleo,
filtra los avisos según tus palabras clave y te muestra todo en una sola
lista. Si quieres, te envía lo nuevo a tu correo automáticamente.

## ✨ Características

- 🖥️ **Interfaz nativa ligera** con egui — un ejecutable de ~5 MB, sin Electron
  ni WebView.
- 🇨🇱 **13 portales de avisos**: Chiletrabajos, Jooble, Computrabajo, FirstJob,
  Get on Board, LinkedIn, Remotive, RemoteOK, We Work Remotely, Himalayas,
  Jobicy y Working Nomads.
- 🔍 **Filtros por carrera**: presets de palabras clave (programación, diseño,
  marketing, salud y más) o escribe las tuyas.
- 📧 **Alertas por correo**: envía automáticamente los avisos nuevos por Gmail.
- ⏰ **Búsqueda automática**: repite la búsqueda cada X horas en segundo plano.
- 🌙 **Tema oscuro** tipo dashboard con navegación por páginas.

## 🚀 Uso

1. En **Qué busco** elige tu carrera, añade palabras y tu ubicación.
2. En **Portales** activa los sitios donde quieres buscar.
3. Pulsa **Buscar ahora** — los avisos aparecen en **Resultados**; haz clic en
   uno para abrirlo en tu navegador.
4. *(Opcional)* En **Correo** activa el envío automático de los avisos nuevos.

## 📥 Instalación (sin conocimientos de programación)

1. En esta página, haz clic en el archivo **`BuscadorDeEmpleo.exe`**.
2. Haz clic en el botón de descarga (ícono ⬇ a la derecha del archivo).
3. Guarda el archivo en cualquier carpeta de tu PC (por ejemplo, Escritorio).
4. Haz doble clic en `BuscadorDeEmpleo.exe` — la app se abre y ya puedes usarla.

> 💡 **Nota de Windows**: la primera vez puede aparecer un aviso de
> «Windows protegió tu PC» (SmartScreen). Haz clic en **Más información →
> Ejecutar de todas formas**; es normal en apps sin firma digital.
>
> La app crea sus archivos de configuración (`config.json`, `seen.json`)
> automáticamente junto al ejecutable. No necesitas instalar nada más.

### ¿Quieres recibir avisos por correo?

Necesitas una cuenta de Gmail con "contraseña de aplicación":

1. Activa la verificación en 2 pasos de tu Google Account.
2. Crea una contraseña de aplicación en
   [myaccount.google.com/apppasswords](https://myaccount.google.com/apppasswords).
3. Crea un archivo `secretos.json` junto al ejecutable con este contenido
   (reemplaza los valores):

```json
{
  "smtp_user": "tucorreo@gmail.com",
  "smtp_password": "tu-contraseña-de-16-letras"
}
```

4. En la pestaña **Correo** de la app, escribe tu correo de destino y activa
   el envío automático.

## 🛠️ Compilar desde el código

```bash
git clone <url-de-este-repo>
cd BuscadorDeEmpleo
cargo build --release
# el ejecutable queda en target/release/buscador-de-empleo.exe
```

Requiere [Rust](https://rustup.rs) (toolchain stable).

### Configuración opcional

- `secretos.json` (junto al ejecutable): credenciales del correo de envío y
  clave de la API de Jooble.
- `config.json`: tus preferencias de búsqueda (se crea sola al usar la app).

## 🗂️ Estructura

```
├── BuscadorDeEmpleo.exe   # ⬇ ejecutable listo para usar (descarga este archivo)
├── src/
│   ├── main.rs      # interfaz (egui) y lógica de la app
│   ├── fuentes.rs   # lectores de los 13 portales
│   ├── filtros.rs   # presets de palabras clave por carrera
│   ├── correo.rs    # envío de avisos por Gmail (lettre)
│   └── config.rs    # carga/guardado de configuración
└── assets/          # iconos Font Awesome
```

## 📄 Licencia

MIT © degere
