# 🔎 Buscador de empleo

![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![egui](https://img.shields.io/badge/GUI-egui-orange?style=for-the-badge)
![Platform](https://img.shields.io/badge/Platform-Windows-blue?style=for-the-badge)

> Encuentra prácticas, cargos junior o cualquier trabajo — todos los avisos de
> varios portales en una sola app, con alertas por correo.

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

1. Descarga `buscador-de-empleo.exe` (o compílalo, ver abajo) y ejecútalo.
2. En **Qué busco** elige tu carrera, añade palabras y tu ubicación.
3. En **Portales** activa los sitios donde quieres buscar.
4. Pulsa **Buscar ahora** — los avisos aparecen en **Resultados**; haz clic en
   uno para abrirlo en tu navegador.
5. *(Opcional)* En **Correo** activa el envío automático de los avisos nuevos.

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
├── src/
│   ├── main.rs      # interfaz (egui) y lógica de la app
│   ├── fuentes.rs   # lectores de los 13 portales
│   ├── filtros.rs   # presets de palabras clave por carrera
│   ├── correo.rs    # envío de avisos por Gmail (lettre)
│   └── config.rs    # carga/guardado de configuración
└── assets/          # iconos Font Awesome
```

## 📄 Licencia

MIT
