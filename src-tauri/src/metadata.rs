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

    fn read_metadata(&self, path: &Path) -> Result<Map<String, Value>, String> {
        let args = ["-json", "-G1", "-s", "-n", "-charset", "filename=UTF8"]
            .map(OsString::from)
            .into_iter()
            .chain([path.as_os_str().to_owned()])
            .collect::<Vec<_>>();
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
        let path = validate_image(input)?;
        let metadata = self.read_metadata(&path)?;
        confirm_format(&path, &metadata)?;
        Ok(image_info(&path, metadata))
    }

    pub fn clean(&self, input: &Path, output: &Path, mode: &str) -> Result<CleanResult, String> {
        if !matches!(mode, "private" | "location") {
            return Err("Невідомий режим очищення".into());
        }
        let _guard = self.worker.lock().map_err(|_| "Двигун недоступний")?;
        let source = validate_image(input)?;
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
        let before = self.read_metadata(&temporary)?;
        confirm_format(&source, &before)?;
        if before.contains_key("ExifTool:Warning") {
            return Err(
                "Файл має попередження ExifTool. Очищення зупинено; оригінал не змінено.".into(),
            );
        }
        let mut args: Vec<OsString> = vec!["-overwrite_original".into()];
        if mode == "private" {
            args.push("-all=".into());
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
            if let Some(orientation) = orientation(&before)? {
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
        let after = self.read_metadata(&temporary)?;
        confirm_format(&source, &after)?;
        if orientation(&before)? != orientation(&after)? {
            return Err("Орієнтація зображення змінилася. Копію не збережено.".into());
        }
        for (key, value) in &before {
            if key.starts_with("ICC") && after.get(key) != Some(value) {
                return Err("Колірний профіль змінився. Копію не збережено.".into());
            }
        }
        let info = image_info(&temporary, after);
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
                        output_path: destination.to_string_lossy().into_owned(),
                        remaining_sensitive: info.sensitive_count,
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

fn validate_image(input: &Path) -> Result<PathBuf, String> {
    let path = input
        .canonicalize()
        .map_err(|e| format!("Файл недоступний: {e}"))?;
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp") {
        return Err("Підтримуються JPEG, PNG і WebP".into());
    }
    let file = fs::metadata(&path).map_err(|e| e.to_string())?;
    if !file.is_file() {
        return Err("Потрібен звичайний файл".into());
    }
    if file.len() > MAX_FILE_BYTES {
        return Err("Ліміт першої версії — 200 МБ на зображення".into());
    }
    Ok(path)
}

fn confirm_format(path: &Path, metadata: &Map<String, Value>) -> Result<(), String> {
    let actual = metadata
        .get("File:FileType")
        .and_then(Value::as_str)
        .unwrap_or("");
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let expected = match extension.as_str() {
        "jpg" | "jpeg" => "JPEG",
        "png" => "PNG",
        "webp" => "WEBP",
        _ => "",
    };
    let matches = actual == expected
        || (expected == "WEBP" && matches!(actual, "Extended WEBP" | "Lossless WEBP"));
    if !matches {
        return Err(format!(
            "Вміст файлу ({actual}) не відповідає розширенню ({extension})"
        ));
    }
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
    if matches!(group, "System" | "File" | "ExifTool" | "Composite" | "JFIF") {
        return false;
    }
    // Preserve color profiles as a unit. Their descriptive contents remain visible in the UI.
    if group.starts_with("ICC") {
        return false;
    }
    if group == "IFD0"
        && matches!(
            name,
            "Orientation" | "XResolution" | "YResolution" | "ResolutionUnit" | "YCbCrPositioning"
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

fn image_info(path: &Path, metadata: Map<String, Value>) -> ImageInfo {
    let format = metadata
        .get("File:FileType")
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_owned();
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
        path: path.to_string_lossy().into_owned(),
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
    fn unmarked_images_and_xmp_orientation_are_handled() {
        let engine = test_engine();
        let directory = tempfile::tempdir().unwrap();
        for extension in ["jpg", "png", "webp"] {
            let input = directory.path().join(format!("plain.{extension}"));
            fs::copy(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("tests/fixtures/sample.{extension}")),
                &input,
            )
            .unwrap();
            engine.clean(&input, directory.path(), "private").unwrap();
            engine.clean(&input, directory.path(), "location").unwrap();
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
