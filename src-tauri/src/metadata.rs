use serde::Serialize;
use serde_json::{Map, Value};
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use wait_timeout::ChildExt;

const MAX_FILE_BYTES: u64 = 200 * 1024 * 1024;
const MAX_OUTPUT_BYTES: u64 = 4 * 1024 * 1024;
/// Larger originals are previewed through an embedded thumbnail instead.
const MAX_PREVIEW_BYTES: u64 = 48 * 1024 * 1024;
const MAX_COLLECTED_FILES: usize = 2000;
const MAX_FOLDER_DEPTH: usize = 8;

/// Supported containers. ExifTool reports the real type, which must match the extension.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Jpeg,
    Png,
    Webp,
    Tiff,
    Gif,
    Heic,
    Avif,
}

impl Format {
    pub fn from_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        Some(match extension.as_str() {
            "jpg" | "jpeg" => Self::Jpeg,
            "png" => Self::Png,
            "webp" => Self::Webp,
            "tif" | "tiff" => Self::Tiff,
            "gif" => Self::Gif,
            "heic" | "heif" => Self::Heic,
            "avif" => Self::Avif,
            _ => return None,
        })
    }

    fn accepts(self, file_type: &str) -> bool {
        match self {
            Self::Jpeg => file_type == "JPEG",
            Self::Png => file_type == "PNG",
            Self::Webp => matches!(file_type, "WEBP" | "Extended WEBP" | "Lossless WEBP"),
            Self::Tiff => file_type == "TIFF",
            Self::Gif => file_type == "GIF",
            Self::Heic => matches!(file_type, "HEIC" | "HEIF"),
            Self::Avif => file_type == "AVIF",
        }
    }

    /// GIF viewers ignore orientation and GIF cannot hold EXIF, so it is not carried over.
    fn keeps_orientation(self) -> bool {
        self != Self::Gif
    }

    /// Formats a system web view can usually decode directly.
    fn web_previewable(self) -> bool {
        match self {
            Self::Jpeg | Self::Png | Self::Webp | Self::Gif | Self::Avif => true,
            Self::Heic => cfg!(target_os = "macos"),
            Self::Tiff => false,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectedPaths {
    files: Vec<String>,
    skipped: usize,
    truncated: bool,
}

#[derive(Clone)]
pub struct Engine {
    directory: PathBuf,
    // Bound resource use even if the UI submits several commands concurrently.
    worker: Arc<Mutex<()>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataEntry {
    key: String,
    group: String,
    name: String,
    value: String,
    sensitive: bool,
    location: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    path: String,
    name: String,
    size: u64,
    format: String,
    width: Option<u64>,
    height: Option<u64>,
    entries: Vec<MetadataEntry>,
    sensitive_count: usize,
    location_count: usize,
    warnings: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanResult {
    output_path: String,
    remaining_sensitive: usize,
    /// Fields that were present in the source and are absent from the copy.
    removed: usize,
    /// True when ExifTool hashed the image data before and after and both matched.
    pixels_verified: bool,
    warnings: Vec<String>,
}

impl Engine {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            worker: Arc::new(Mutex::new(())),
        }
    }

    fn execute(&self, args: &[OsString]) -> Result<Vec<u8>, String> {
        #[cfg(windows)]
        let mut command = {
            // Start Perl directly: the timeout then terminates the actual worker,
            // rather than just an executable launcher. A relative script name
            // and the worker's UTF-8 manifest support Unicode install paths.
            let runtime = self.directory.join("bin/exiftool_files");
            let mut command = Command::new(runtime.join("trace-perl.exe"));
            command.current_dir(runtime).arg("exiftool.pl");
            command
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut command = Command::new(self.directory.join("runtime/bin/perl"));
            command.arg(self.directory.join("bin/exiftool"));
            command
        };
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut argument_file = String::new();
        for argument in args {
            let text = argument
                .to_str()
                .ok_or("Шлях містить непідтримуване кодування")?;
            if text.contains(['\r', '\n']) {
                return Err("Переноси рядка в назві файлу не підтримуються".into());
            }
            argument_file.push_str(text);
            argument_file.push('\n');
        }
        command
            .env("LC_ALL", "C")
            .env("LC_CTYPE", "C")
            .env("LANG", "C")
            .env_remove("PERL5OPT")
            .env_remove("PERL5LIB")
            .env_remove("PERLLIB")
            .env_remove("PERL_UNICODE")
            .env_remove("PERL_LOCAL_LIB_ROOT")
            // UTF-8 argument files avoid Perl/Windows command-line encoding loss.
            .args(["-config", "", "-charset", "filename=UTF8", "-@", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|e| {
            format!("Не вдалося запустити вбудований компонент очищення: {e}. Спробуйте перевстановити Trace.")
        })?;
        let mut stdin = child.stdin.take().ok_or("Немає stdin")?;
        let input_writer = thread::spawn(move || stdin.write_all(argument_file.as_bytes()));
        let stdout = child.stdout.take().ok_or("Немає stdout")?;
        let stderr = child.stderr.take().ok_or("Немає stderr")?;
        let out_reader = thread::spawn(move || read_bounded(stdout));
        let err_reader = thread::spawn(move || read_bounded(stderr));
        let status = child
            .wait_timeout(Duration::from_secs(60))
            .map_err(|e| e.to_string());
        let timed_out = matches!(status, Ok(None));
        if timed_out || status.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let out = out_reader
            .join()
            .map_err(|_| "Помилка читання ExifTool")??;
        let err = err_reader
            .join()
            .map_err(|_| "Помилка читання ExifTool")??;
        input_writer
            .join()
            .map_err(|_| "Помилка передачі аргументів")?
            .map_err(|e| e.to_string())?;
        if timed_out {
            return Err("Час обробки перевищив 60 секунд. Оригінал не змінено.".into());
        }
        let status = status?.ok_or("ExifTool не завершився")?;
        if !status.success() {
            return Err(format!(
                "ExifTool: {}",
                String::from_utf8_lossy(&err).trim()
            ));
        }
        // Treat write warnings as failures rather than claiming a clean result.
        if !err.is_empty() {
            return Err(format!(
                "ExifTool: {}",
                String::from_utf8_lossy(&err).trim()
            ));
        }
        Ok(out)
    }

    fn read_metadata(&self, path: &Path, with_hash: bool) -> Result<Map<String, Value>, String> {
        let mut args: Vec<OsString> = ["-json", "-G1", "-s", "-n", "-charset", "filename=UTF8"]
            .map(OsString::from)
            .into();
        if with_hash {
            // Hash only the image data, so metadata edits must leave it identical.
            args.extend(
                ["-all", "-ImageDataHash", "-api", "ImageHashType=SHA256"].map(OsString::from),
            );
        }
        args.push(path.as_os_str().to_owned());
        let bytes = self.execute(&args)?;
        let mut parsed: Vec<Map<String, Value>> = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Некоректна відповідь ExifTool: {e}"))?;
        let metadata = parsed.pop().ok_or("ExifTool не повернув метаданих")?;
        if let Some(error) = metadata.get("ExifTool:Error") {
            return Err(format!("ExifTool: {error}"));
        }
        Ok(metadata)
    }

    pub fn inspect(&self, input: &Path) -> Result<ImageInfo, String> {
        let _guard = self.worker.lock().map_err(|_| "Двигун недоступний")?;
        let (path, format) = validate_image(input)?;
        let metadata = self.read_metadata(&path, false)?;
        confirm_format(format, &path, &metadata)?;
        Ok(image_info(&path, metadata))
    }

    /// Bytes for an on-screen preview: the original when a web view can decode it,
    /// otherwise an embedded JPEG preview or thumbnail if the file carries one.
    pub fn preview(&self, input: &Path) -> Result<Vec<u8>, String> {
        let (path, format) = validate_image(input)?;
        let size = fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if format.web_previewable() && size <= MAX_PREVIEW_BYTES {
            return fs::read(&path).map_err(|e| format!("Не вдалося прочитати файл: {e}"));
        }
        let _guard = self.worker.lock().map_err(|_| "Двигун недоступний")?;
        for tag in ["-PreviewImage", "-JpgFromRaw", "-ThumbnailImage"] {
            let args = ["-b", tag]
                .map(OsString::from)
                .into_iter()
                .chain([path.as_os_str().to_owned()])
                .collect::<Vec<_>>();
            if let Ok(bytes) = self.execute(&args) {
                if bytes.starts_with(&[0xff, 0xd8]) {
                    return Ok(bytes);
                }
            }
        }
        Err("Попередній перегляд недоступний для цього файлу".into())
    }

    pub fn clean(&self, input: &Path, output: &Path, mode: &str) -> Result<CleanResult, String> {
        if !matches!(mode, "private" | "location") {
            return Err("Невідомий режим очищення".into());
        }
        let _guard = self.worker.lock().map_err(|_| "Двигун недоступний")?;
        let (source, format) = validate_image(input)?;
        let output = output
            .canonicalize()
            .map_err(|_| "Папка результату не існує")?;
        if !output.is_dir() {
            return Err("Оберіть папку для результатів".into());
        }
        let extension = source
            .extension()
            .and_then(|s| s.to_str())
            .ok_or("Немає розширення")?;
        // Close the handle before ExifTool rewrites it (required on Windows).
        let mut temporary = tempfile::Builder::new()
            .prefix(".trace-")
            .suffix(&format!(".{extension}"))
            .tempfile_in(&output)
            .map_err(|e| e.to_string())?;
        io::copy(
            &mut File::open(&source).map_err(|e| e.to_string())?,
            temporary.as_file_mut(),
        )
        .map_err(|e| e.to_string())?;
        let temporary = temporary.into_temp_path();
        let before = self.read_metadata(&temporary, true)?;
        confirm_format(format, &source, &before)?;
        if before.contains_key("ExifTool:Warning") {
            return Err(
                "Файл має попередження ExifTool. Очищення зупинено; оригінал не змінено.".into(),
            );
        }
        let before_orientation = if format.keeps_orientation() {
            orientation(&before)?
        } else {
            None
        };
        let mut args: Vec<OsString> = vec!["-overwrite_original".into()];
        if format == Format::Tiff {
            // TIFF keeps IFD0 as the image directory, so `-all=` reports a minor
            // warning and leaves its descriptive tags. They are removed one by one
            // below; the re-read afterwards is what decides whether the copy is clean.
            args.push("-m".into());
        }
        if mode == "private" {
            args.push("-all=".into());
            if format == Format::Tiff {
                for key in before.keys() {
                    if let Some((group, name)) = key.split_once(':') {
                        if is_image_directory(group) && is_sensitive(group, name) {
                            args.push(format!("-{group}:{name}=").into());
                        }
                    }
                }
            }
            let has_profile = before.keys().any(|key| key.starts_with("ICC"));
            let has_color_space = before.contains_key("ExifIFD:ColorSpace");
            if has_profile || has_color_space {
                args.extend(["-tagsFromFile", "@"].map(OsString::from));
                if has_profile {
                    args.push("-ICC_Profile".into());
                }
                if has_color_space {
                    args.push("-EXIF:ColorSpace".into());
                }
            }
            if let Some(orientation) = before_orientation {
                args.push(format!("-EXIF:Orientation#={orientation}").into());
            }
        } else {
            args.extend(
                [
                    "-GPS:all=",
                    "-XMP-exif:GPS*=",
                    "-XMP-iptcExt:Location*=",
                    "-XMP-photoshop:City=",
                    "-XMP-photoshop:State=",
                    "-XMP-photoshop:Country=",
                    "-XMP-iptcCore:Location=",
                    "-IPTC:City=",
                    "-IPTC:Sub-location=",
                    "-IPTC:Province-State=",
                    "-IPTC:Country-PrimaryLocationName=",
                    "-IPTC:Country-PrimaryLocationCode=",
                ]
                .map(OsString::from),
            );
        }
        args.push(temporary.as_os_str().to_owned());
        self.execute(&args)?;
        let after = self.read_metadata(&temporary, true)?;
        confirm_format(format, &source, &after)?;
        if format.keeps_orientation() && before_orientation != orientation(&after)? {
            return Err("Орієнтація зображення змінилася. Копію не збережено.".into());
        }
        for (key, value) in &before {
            if key.starts_with("ICC") && after.get(key) != Some(value) {
                return Err("Колірний профіль змінився. Копію не збережено.".into());
            }
        }
        let before_hash = image_hash(&before);
        let pixels_verified = match (before_hash, image_hash(&after)) {
            (Some(old), Some(new)) if old == new => true,
            (Some(_), _) => {
                return Err("Дані зображення змінилися. Копію не збережено.".into());
            }
            (None, _) => false,
        };
        let before_keys = image_info(&temporary, before).entries;
        let info = image_info(&temporary, after);
        let removed = before_keys
            .iter()
            .filter(|old| {
                old.group != "Composite" && !info.entries.iter().any(|e| e.key == old.key)
            })
            .count();
        let remaining = if mode == "private" {
            info.sensitive_count
        } else {
            info.location_count
        };
        if remaining > 0 || !info.warnings.is_empty() {
            return Err(format!("Перевірка не пройдена: залишилися цільові поля або попередження ({remaining}). Результат не збережено; оригінал не змінено."));
        }
        let stem = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("image");
        // persist_noclobber publishes only a verified file and never overwrites an existing one.
        let mut temporary = temporary;
        for index in 0..10_000 {
            let suffix = if index == 0 {
                String::new()
            } else {
                format!("_{index}")
            };
            let destination = output.join(format!("{stem}_clean{suffix}.{extension}"));
            match temporary.persist_noclobber(&destination) {
                Ok(()) => {
                    return Ok(CleanResult {
                        output_path: plain_path(&destination),
                        remaining_sensitive: info.sensitive_count,
                        removed,
                        pixels_verified,
                        warnings: info.warnings,
                    })
                }
                Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                    temporary = error.path;
                }
                Err(error) => return Err(format!("Не вдалося зберегти копію: {}", error.error)),
            }
        }
        Err("Забагато копій з однаковим іменем".into())
    }
}

fn read_bounded(mut stream: impl Read) -> Result<Vec<u8>, String> {
    let mut buffer = Vec::new();
    (&mut stream)
        .take(MAX_OUTPUT_BYTES + 1)
        .read_to_end(&mut buffer)
        .map_err(|e| e.to_string())?;
    // Drain the pipe so a verbose child cannot block before the timeout.
    io::copy(&mut stream, &mut io::sink()).map_err(|e| e.to_string())?;
    if buffer.len() as u64 > MAX_OUTPUT_BYTES {
        return Err("Метадані перевищують ліміт 4 МБ".into());
    }
    Ok(buffer)
}

fn orientation(metadata: &Map<String, Value>) -> Result<Option<u64>, String> {
    let mut result = None;
    for (key, value) in metadata {
        if key.ends_with(":Orientation") {
            let value = value
                .as_u64()
                .filter(|n| (1..=8).contains(n))
                .ok_or("Некоректна орієнтація зображення")?;
            if result.is_some_and(|previous| previous != value) {
                return Err("Файл має суперечливі поля орієнтації".into());
            }
            result = Some(value);
        }
    }
    Ok(result)
}

fn validate_image(input: &Path) -> Result<(PathBuf, Format), String> {
    let path = input
        .canonicalize()
        .map_err(|e| format!("Файл недоступний: {e}"))?;
    let format =
        Format::from_path(&path).ok_or("Підтримуються JPEG, PNG, WebP, TIFF, GIF, HEIC та AVIF")?;
    let file = fs::metadata(&path).map_err(|e| e.to_string())?;
    if !file.is_file() {
        return Err("Потрібен звичайний файл".into());
    }
    if file.len() > MAX_FILE_BYTES {
        return Err("Ліміт — 200 МБ на зображення".into());
    }
    Ok((path, format))
}

fn confirm_format(
    format: Format,
    path: &Path,
    metadata: &Map<String, Value>,
) -> Result<(), String> {
    let actual = metadata
        .get("File:FileType")
        .and_then(Value::as_str)
        .unwrap_or("");
    if !format.accepts(actual) {
        let extension = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        return Err(format!(
            "Вміст файлу ({actual}) не відповідає розширенню ({extension})"
        ));
    }
    Ok(())
}

fn image_hash(metadata: &Map<String, Value>) -> Option<&str> {
    metadata
        .iter()
        .find(|(key, _)| key.ends_with(":ImageDataHash"))
        .and_then(|(_, value)| value.as_str())
        .filter(|hash| !hash.is_empty())
}

/// TIFF image directories: IFD0, IFD1… and SubIFD, SubIFD1…
fn is_image_directory(group: &str) -> bool {
    let digits = |rest: &str| rest.chars().all(|c| c.is_ascii_digit());
    group
        .strip_prefix("IFD")
        .is_some_and(|rest| !rest.is_empty() && digits(rest))
        || group.strip_prefix("SubIFD").is_some_and(digits)
}

/// Windows canonical paths start with `\\?\`; show and pass on the ordinary form.
pub fn plain_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

/// Expands dropped or chosen folders into supported image files.
/// Hidden entries and symbolic links are skipped; the walk is bounded.
pub fn collect_images(inputs: &[PathBuf]) -> CollectedPaths {
    let mut result = CollectedPaths {
        files: Vec::new(),
        skipped: 0,
        truncated: false,
    };
    let mut stack: Vec<(PathBuf, usize)> = inputs.iter().map(|p| (p.clone(), 0)).collect();
    stack.reverse();
    while let Some((path, depth)) = stack.pop() {
        if result.files.len() >= MAX_COLLECTED_FILES {
            result.truncated = true;
            break;
        }
        let Ok(kind) = fs::symlink_metadata(&path) else {
            result.skipped += 1;
            continue;
        };
        if kind.is_dir() {
            if depth >= MAX_FOLDER_DEPTH {
                result.truncated = true;
                continue;
            }
            let Ok(read) = fs::read_dir(&path) else {
                result.skipped += 1;
                continue;
            };
            let mut children: Vec<PathBuf> = read
                .filter_map(Result::ok)
                .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
                .map(|e| e.path())
                .collect();
            children.sort();
            stack.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
        } else if kind.is_file() && Format::from_path(&path).is_some() {
            result.files.push(path.to_string_lossy().into_owned());
        } else if depth == 0 || kind.is_file() {
            result.skipped += 1;
        }
    }
    result
}

/// Opens the system file manager with the file selected (or its folder on Linux).
pub fn reveal(path: &Path) -> Result<(), String> {
    let path = path.canonicalize().map_err(|_| "Файл уже не існує")?;
    let shown = PathBuf::from(plain_path(&path));
    #[cfg(windows)]
    let status = {
        use std::os::windows::process::CommandExt;
        // Windows paths cannot contain quotes, so this argument is unambiguous.
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", shown.display()))
            .spawn()
    };
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg("-R").arg(&shown).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = Command::new("xdg-open")
        .arg(shown.parent().unwrap_or(&shown))
        .spawn();
    let mut child = status.map_err(|e| format!("Не вдалося відкрити файловий менеджер: {e}"))?;
    // Reap the helper process without blocking the command.
    thread::spawn(move || child.wait());
    Ok(())
}

fn is_location(group: &str, name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    group == "GPS"
        || lower.contains("gps")
        || lower.contains("location")
        || matches!(
            lower.as_str(),
            "city"
                | "state"
                | "country"
                | "countrycode"
                | "province-state"
                | "sublocation"
                | "sub-location"
                | "country-primarylocationname"
                | "country-primarylocationcode"
        )
}

fn is_sensitive(group: &str, name: &str) -> bool {
    // JPEG COM segments and GIF comment extensions are reported in the File group.
    if group == "File" && name == "Comment" {
        return true;
    }
    if matches!(group, "System" | "File" | "ExifTool" | "Composite" | "JFIF") {
        return false;
    }
    // Preserve color profiles as a unit. Their descriptive contents remain visible in the UI.
    if group.starts_with("ICC") {
        return false;
    }
    if is_image_directory(group) && is_image_structure(name) {
        return false;
    }
    // HEIF/AVIF boxes (brands, item properties, codec configuration) describe how
    // to decode the picture and cannot be removed. Treat them as technical unless
    // the tag name points at personal or descriptive content.
    if matches!(group, "QuickTime" | "Meta") {
        if matches!(name, "HandlerDescription" | "ContentDescribes") {
            return false;
        }
        let lower = name.to_ascii_lowercase();
        return [
            "date",
            "time",
            "make",
            "model",
            "software",
            "author",
            "artist",
            "creator",
            "copyright",
            "gps",
            "location",
            "comment",
            "description",
            "title",
            "serial",
            "owner",
            "user",
            "keyword",
            "content",
            "name",
            "rating",
            "label",
            "encoder",
        ]
        .iter()
        .any(|word| lower.contains(word));
    }
    if group == "GIF"
        && matches!(
            name,
            "GIFVersion"
                | "ImageWidth"
                | "ImageHeight"
                | "HasColorMap"
                | "ColorResolutionDepth"
                | "BitsPerPixel"
                | "BackgroundColor"
                | "AnimationIterations"
                | "FrameCount"
                | "Duration"
                | "PixelAspectRatio"
                | "TransparentColor"
        )
    {
        return false;
    }
    if group == "ExifIFD"
        && matches!(
            name,
            "ExifVersion"
                | "ComponentsConfiguration"
                | "FlashpixVersion"
                | "ColorSpace"
                | "ExifImageWidth"
                | "ExifImageHeight"
        )
    {
        return false;
    }
    if matches!(group, "PNG" | "RIFF" | "VP8" | "VP8L" | "VP8X")
        && matches!(
            name,
            "ImageWidth"
                | "ImageHeight"
                | "BitDepth"
                | "ColorType"
                | "Compression"
                | "Filter"
                | "Interlace"
                | "Gamma"
                | "SRGBRendering"
                | "PixelsPerUnitX"
                | "PixelsPerUnitY"
                | "PixelUnits"
                | "AnimationFrameCount"
                | "AnimationLoopCount"
                | "BackgroundColor"
                | "VP8Version"
                | "HorizontalScale"
                | "VerticalScale"
                | "AlphaIsUsed"
                | "ImageSize"
                | "AnimationIterations"
                | "CanvasWidth"
                | "CanvasHeight"
                | "WebP_Flags"
        )
    {
        return false;
    }
    true
}

/// Tags that describe how TIFF/EXIF image data is laid out, not who made it.
fn is_image_structure(name: &str) -> bool {
    matches!(
        name,
        "ImageWidth"
            | "ImageHeight"
            | "BitsPerSample"
            | "Compression"
            | "PhotometricInterpretation"
            | "Orientation"
            | "SamplesPerPixel"
            | "RowsPerStrip"
            | "StripOffsets"
            | "StripByteCounts"
            | "PlanarConfiguration"
            | "XResolution"
            | "YResolution"
            | "ResolutionUnit"
            | "YCbCrPositioning"
            | "YCbCrSubSampling"
            | "YCbCrCoefficients"
            | "ReferenceBlackWhite"
            | "TileWidth"
            | "TileLength"
            | "TileOffsets"
            | "TileByteCounts"
            | "Predictor"
            | "ExtraSamples"
            | "SampleFormat"
            | "FillOrder"
            | "SubfileType"
            | "OldSubfileType"
            | "ColorMap"
            | "TransferFunction"
            | "WhitePoint"
            | "PrimaryChromaticities"
            | "JPEGTables"
            | "InkSet"
            | "NumberOfInks"
            | "DotRange"
            | "Threshholding"
            | "CellWidth"
            | "CellLength"
            | "MinSampleValue"
            | "MaxSampleValue"
    )
}

fn image_info(path: &Path, metadata: Map<String, Value>) -> ImageInfo {
    let format = metadata
        .get("File:FileType")
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_owned();
    let dimensions = metadata
        .get("Composite:ImageSize")
        .and_then(Value::as_str)
        .and_then(|size| {
            let (w, h) = size.split_once([' ', 'x'])?;
            Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
        });
    let warnings = metadata
        .iter()
        .filter(|(k, _)| k.ends_with(":Warning") || k.ends_with(":Error"))
        .map(|(_, v)| display_value(v))
        .collect();
    let entries: Vec<_> = metadata
        .into_iter()
        .filter_map(|(key, value)| {
            let (group, name) = key.split_once(':')?;
            if matches!(group, "System" | "ExifTool")
                || key == "File:Directory"
                || key == "File:FileName"
                || name == "ImageDataHash"
            {
                return None;
            }
            Some(MetadataEntry {
                group: group.into(),
                name: name.into(),
                value: display_value(&value),
                sensitive: is_sensitive(group, name),
                location: is_location(group, name),
                key,
            })
        })
        .collect();
    ImageInfo {
        path: plain_path(path),
        width: dimensions.map(|(w, _)| w),
        height: dimensions.map(|(_, h)| h),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        size: fs::metadata(path).map(|s| s.len()).unwrap_or(0),
        format,
        sensitive_count: entries.iter().filter(|e| e.sensitive).count(),
        location_count: entries
            .iter()
            .filter(|e| e.location && e.group != "Composite")
            .count(),
        entries,
        warnings,
    }
}

fn display_value(value: &Value) -> String {
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_and_unknown_fields_are_sensitive_but_rendering_fields_are_not() {
        assert!(is_sensitive("IFD0", "Artist"));
        assert!(is_sensitive("PNG", "Comment"));
        assert!(is_sensitive("File", "Comment"));
        assert!(!is_sensitive("File", "FileType"));
        assert!(is_sensitive("XMP-custom", "UnknownPrivateField"));
        assert!(!is_sensitive("IFD0", "Orientation"));
        assert!(!is_sensitive("ICC-header", "ProfileVersion"));
        assert!(!is_sensitive("PNG", "ImageWidth"));
    }

    #[test]
    fn location_includes_descriptive_fields_and_xmp_gps() {
        assert!(is_location("XMP-exif", "GPSLatitude"));
        assert!(is_location("IPTC", "City"));
        assert!(is_location("XMP-iptcExt", "LocationShownCity"));
        assert!(!is_location("IFD0", "Model"));
    }

    fn test_engine() -> Engine {
        let directory = std::env::var_os("TRACE_TEST_ENGINE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/engine"));
        Engine::new(directory)
    }

    fn pixel_payload(bytes: &[u8], extension: &str) -> Vec<u8> {
        if extension == "jpg" {
            let start = bytes.windows(2).position(|w| w == [0xff, 0xda]).unwrap();
            let end = bytes.windows(2).rposition(|w| w == [0xff, 0xd9]).unwrap();
            return bytes[start..end + 2].to_vec();
        }
        let mut payload = Vec::new();
        let mut offset = if extension == "png" { 8 } else { 12 };
        while offset + 8 <= bytes.len() {
            let (name, length, start) = if extension == "png" {
                (
                    &bytes[offset + 4..offset + 8],
                    u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize,
                    offset + 8,
                )
            } else {
                (
                    &bytes[offset..offset + 4],
                    u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize,
                    offset + 8,
                )
            };
            if matches!(
                name,
                b"IDAT" | b"PLTE" | b"tRNS" | b"VP8 " | b"VP8L" | b"ALPH" | b"ANIM" | b"ANMF"
            ) {
                payload.extend_from_slice(name);
                payload.extend_from_slice(&bytes[start..start + length]);
            }
            offset = start + length + if extension == "png" { 4 } else { length % 2 };
        }
        assert!(!payload.is_empty());
        payload
    }

    #[test]
    fn bundled_engine_cleans_all_formats_without_touching_originals_or_existing_outputs() {
        let engine = test_engine();
        for extension in ["jpg", "png", "webp"] {
            let directory = tempfile::tempdir().unwrap();
            let input = directory
                .path()
                .join(format!("Знімок із даними.{extension}"));
            fs::copy(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("tests/fixtures/sample.{extension}")),
                &input,
            )
            .unwrap();
            engine
                .execute(&[
                    "-overwrite_original".into(),
                    "-Artist=Private Author".into(),
                    "-GPSLatitude=50.45".into(),
                    "-GPSLatitudeRef=N".into(),
                    "-GPSLongitude=30.52".into(),
                    "-GPSLongitudeRef=E".into(),
                    "-Orientation#=6".into(),
                    input.as_os_str().to_owned(),
                ])
                .unwrap();
            let original = fs::read(&input).unwrap();
            let before = engine.inspect(&input).unwrap();
            assert!(before.sensitive_count > 0, "{extension}");
            assert!(before.location_count > 0, "{extension}");
            let output = directory.path().join("copies");
            fs::create_dir(&output).unwrap();
            let first = engine
                .clean(&input, &output, "private")
                .unwrap_or_else(|e| panic!("{extension}: {e}"));
            assert_eq!(first.remaining_sensitive, 0, "{extension}");
            let first_bytes = fs::read(&first.output_path).unwrap();
            assert_eq!(
                pixel_payload(&original, extension),
                pixel_payload(&first_bytes, extension),
                "Compressed pixels changed: {extension}"
            );
            let second = engine.clean(&input, &output, "private").unwrap();
            assert_ne!(first.output_path, second.output_path);
            assert_eq!(fs::read(&first.output_path).unwrap(), first_bytes);
            assert_eq!(fs::read(&input).unwrap(), original);
            let after = engine.inspect(Path::new(&first.output_path)).unwrap();
            assert_eq!(after.location_count, 0);
            assert!(after
                .entries
                .iter()
                .any(|e| e.name == "Orientation" && e.value == "6"));
        }
    }

    #[test]
    fn location_mode_preserves_author_and_rejects_disguised_and_corrupt_files() {
        let engine = test_engine();
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("photo.jpg");
        fs::copy(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.jpg"),
            &input,
        )
        .unwrap();
        engine
            .execute(&[
                "-overwrite_original".into(),
                "-Artist=Keep Author".into(),
                "-XMP-photoshop:City=Kyiv".into(),
                input.as_os_str().to_owned(),
            ])
            .unwrap();
        let result = engine.clean(&input, directory.path(), "location").unwrap();
        let after = engine.inspect(Path::new(&result.output_path)).unwrap();
        assert_eq!(after.location_count, 0);
        assert!(after.entries.iter().any(|e| e.value == "Keep Author"));
        let fake = directory.path().join("fake.png");
        fs::copy(&input, &fake).unwrap();
        assert!(engine.inspect(&fake).is_err());
        assert!(engine.clean(&fake, directory.path(), "private").is_err());
        fs::write(&fake, b"broken image").unwrap();
        assert!(engine.inspect(&fake).is_err());
        assert!(engine
            .clean(&input, directory.path(), "unsupported")
            .is_err());
    }

    #[test]
    fn new_format_fields_are_classified() {
        assert!(!is_sensitive("IFD0", "StripOffsets"));
        assert!(!is_sensitive("IFD2", "BitsPerSample"));
        assert!(is_sensitive("IFD0", "Artist"));
        assert!(is_sensitive("IFD0", "Make"));
        assert!(!is_sensitive("GIF", "AnimationIterations"));
        assert!(is_sensitive("GIF", "Comment"));
        assert!(!is_sensitive("QuickTime", "ImageSpatialExtent"));
        assert!(!is_sensitive("QuickTime", "HandlerDescription"));
        assert!(is_sensitive("QuickTime", "CreateDate"));
        assert!(is_sensitive("QuickTime", "Make"));
        assert!(is_image_directory("IFD0") && is_image_directory("SubIFD1"));
        assert!(!is_image_directory("IFD") && !is_image_directory("ExifIFD"));
        assert_eq!(
            plain_path(Path::new(r"\\?\C:\Фото\a.jpg")),
            r"C:\Фото\a.jpg"
        );
        assert_eq!(
            plain_path(Path::new(r"\\?\UNC\srv\share\a.jpg")),
            r"\\srv\share\a.jpg"
        );
        assert_eq!(Format::from_path(Path::new("x.HEIF")), Some(Format::Heic));
        assert_eq!(Format::from_path(Path::new("x.bmp")), None);
    }

    /// Image descriptors, LZW data and graphic control blocks of a GIF:
    /// everything that affects rendering, without comments or XMP.
    fn gif_payload(bytes: &[u8]) -> Vec<u8> {
        let mut payload = Vec::new();
        let packed = bytes[10];
        let mut offset = 13;
        if packed & 0x80 != 0 {
            let table = 3 << ((packed & 7) + 1);
            payload.extend_from_slice(&bytes[offset..offset + table]);
            offset += table;
        }
        let skip_blocks = |mut offset: usize, keep: Option<&mut Vec<u8>>| {
            let mut keep = keep;
            while bytes[offset] != 0 {
                let end = offset + 1 + bytes[offset] as usize;
                if let Some(target) = keep.as_deref_mut() {
                    target.extend_from_slice(&bytes[offset..end]);
                }
                offset = end;
            }
            offset + 1
        };
        while offset < bytes.len() {
            match bytes[offset] {
                0x21 => {
                    let label = bytes[offset + 1];
                    let keep = matches!(label, 0xf9);
                    if keep {
                        payload.push(label);
                    }
                    offset = skip_blocks(offset + 2, keep.then_some(&mut payload));
                }
                0x2c => {
                    let packed = bytes[offset + 9];
                    let mut end = offset + 10;
                    if packed & 0x80 != 0 {
                        end += 3 << ((packed & 7) + 1);
                    }
                    payload.extend_from_slice(&bytes[offset..end + 1]);
                    offset = skip_blocks(end + 1, Some(&mut payload));
                }
                0x3b => break,
                other => panic!("Unexpected GIF block {other:#x}"),
            }
        }
        assert!(!payload.is_empty());
        payload
    }

    #[test]
    fn new_formats_are_cleaned_with_verified_image_data() {
        let engine = test_engine();
        for name in [
            "sample.tif",
            "sample.gif",
            "animated.gif",
            "sample.avif",
            "sample.heic",
        ] {
            let directory = tempfile::tempdir().unwrap();
            let input = directory.path().join(format!("Знімок {name}"));
            fs::copy(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures")
                    .join(name),
                &input,
            )
            .unwrap();
            let gif = name.ends_with(".gif");
            let mut tags: Vec<OsString> = vec![
                "-overwrite_original".into(),
                "-XMP-dc:Creator=Private Author".into(),
                "-XMP-photoshop:City=Kyiv".into(),
            ];
            if gif {
                tags.push("-Comment=private note".into());
            } else {
                tags.extend(
                    [
                        "-Artist=Private Author",
                        "-Make=Camera Maker",
                        "-GPSLatitude=50.45",
                        "-GPSLatitudeRef=N",
                        "-GPSLongitude=30.52",
                        "-GPSLongitudeRef=E",
                        "-Orientation#=6",
                    ]
                    .map(OsString::from),
                );
            }
            tags.push(input.as_os_str().to_owned());
            engine
                .execute(&tags)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            let original = fs::read(&input).unwrap();
            let before = engine
                .inspect(&input)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(before.sensitive_count >= 2, "{name}");
            assert!(before.location_count > 0, "{name}");
            assert!(before.width.is_some(), "{name}");

            let output = directory.path().join("out");
            fs::create_dir(&output).unwrap();
            let result = engine
                .clean(&input, &output, "private")
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(result.remaining_sensitive, 0, "{name}");
            assert!(result.removed >= 2, "{name}");
            assert_eq!(result.pixels_verified, !gif, "{name}");
            assert_eq!(fs::read(&input).unwrap(), original, "{name}");
            let cleaned = fs::read(&result.output_path).unwrap();
            if gif {
                assert_eq!(gif_payload(&original), gif_payload(&cleaned), "{name}");
            }
            let after = engine.inspect(Path::new(&result.output_path)).unwrap();
            assert_eq!(
                after.sensitive_count,
                0,
                "{name}: {:?}",
                after
                    .entries
                    .iter()
                    .filter(|e| e.sensitive)
                    .map(|e| &e.key)
                    .collect::<Vec<_>>()
            );
            if !gif {
                assert!(
                    after
                        .entries
                        .iter()
                        .any(|e| e.name == "Orientation" && e.value == "6"),
                    "{name}"
                );
            }

            let location = engine.clean(&input, &output, "location").unwrap();
            let after = engine.inspect(Path::new(&location.output_path)).unwrap();
            assert_eq!(after.location_count, 0, "{name}");
            assert!(
                after.entries.iter().any(|e| e.value == "Private Author"),
                "{name}"
            );
        }
    }

    #[test]
    fn folders_expand_to_supported_images_and_previews_are_bounded() {
        let engine = test_engine();
        let directory = tempfile::tempdir().unwrap();
        let nested = directory.path().join("Альбом/вкладена");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(directory.path().join(".hidden")).unwrap();
        let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        fs::copy(
            fixtures.join("sample.jpg"),
            directory.path().join("Альбом/a.jpg"),
        )
        .unwrap();
        fs::copy(fixtures.join("sample.tif"), nested.join("b.TIFF")).unwrap();
        fs::copy(
            fixtures.join("sample.png"),
            directory.path().join(".hidden/c.png"),
        )
        .unwrap();
        fs::write(directory.path().join("Альбом/notes.txt"), "x").unwrap();

        let collected = collect_images(&[directory.path().to_path_buf()]);
        assert_eq!(collected.files.len(), 2, "{:?}", collected.files);
        assert_eq!(collected.skipped, 1);
        assert!(!collected.truncated);

        let jpeg = engine
            .preview(&directory.path().join("Альбом/a.jpg"))
            .unwrap();
        assert!(jpeg.starts_with(&[0xff, 0xd8]));
        // A tiny synthetic TIFF has no embedded preview, and a web view cannot decode it.
        assert!(engine.preview(&nested.join("b.TIFF")).is_err());
        assert!(engine
            .preview(&directory.path().join("Альбом/notes.txt"))
            .is_err());
    }

    #[test]
    fn unmarked_images_and_xmp_orientation_are_handled() {
        let engine = test_engine();
        let directory = tempfile::tempdir().unwrap();
        for extension in ["jpg", "png", "webp", "tif", "gif", "avif", "heic"] {
            let input = directory.path().join(format!("plain.{extension}"));
            fs::copy(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("tests/fixtures/sample.{extension}")),
                &input,
            )
            .unwrap();
            engine
                .clean(&input, directory.path(), "private")
                .unwrap_or_else(|e| panic!("{extension}: {e}"));
            engine.clean(&input, directory.path(), "location").unwrap();
            if extension == "gif" {
                continue;
            }
            engine
                .execute(&[
                    "-overwrite_original".into(),
                    "-XMP-tiff:Orientation#=8".into(),
                    input.as_os_str().to_owned(),
                ])
                .unwrap();
            let result = engine.clean(&input, directory.path(), "private").unwrap();
            let after = engine.inspect(Path::new(&result.output_path)).unwrap();
            assert!(after
                .entries
                .iter()
                .any(|e| e.name == "Orientation" && e.value == "8"));
        }
    }
}
