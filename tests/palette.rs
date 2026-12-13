//! The palette checks of `scripts/validate-palette.py`, as a Rust test (#136):
//! every color a sigil draws comes from `theme/palette.json`, each tool's key
//! roles use the intended palette color, and each theme a configuration names
//! exists. Nothing is changed. TOML and plist files are read with the `toml`
//! and `plist` dev-dependencies and checked as JSON values.

use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Checked<T = ()> = Result<T, String>;

const CONFIG: &str = "dotfiles/.config";
const KITTY: &str = "kitty/kitty.conf";
const STARSHIP: &str = "starship.toml";
const BAT: &str = "bat/themes/Estate.tmTheme";
const MICRO: &str = "micro/colorschemes/estate.micro";
const BTOP: &str = "btop/themes/estate.theme";

/// Every file that must exist and carries the palette.
const SURFACES: [&str; 14] = [
    KITTY,
    STARSHIP,
    BAT,
    MICRO,
    BTOP,
    "bat/config",
    "micro/settings.json",
    "btop/btop.conf",
    "fastfetch/config.jsonc",
    "lazydocker/config.yml",
    "lazygit/config.yml",
    "trippy/trippy.toml",
    "yazi/theme.toml",
    "hallow/setup.zsh",
];

/// The palette's named roles.
const NAMES: [&str; 17] = [
    "bg",
    "panel",
    "panel_soft",
    "current",
    "selection",
    "fg",
    "muted",
    "dim",
    "comment",
    "cyan",
    "mint",
    "peach",
    "rose",
    "blush",
    "lilac",
    "red",
    "yellow",
];

/// Kitty's 16 ANSI colors; color15 is bright white, outside the palette.
const ANSI: [Option<&str>; 16] = [
    Some("panel_soft"),
    Some("red"),
    Some("mint"),
    Some("yellow"),
    Some("lilac"),
    Some("rose"),
    Some("cyan"),
    Some("fg"),
    Some("comment"),
    Some("red"),
    Some("mint"),
    Some("yellow"),
    Some("lilac"),
    Some("blush"),
    Some("cyan"),
    None,
];

const KITTY_CORE: [(&str, &str); 5] = [
    ("background", "bg"),
    ("foreground", "fg"),
    ("selection_background", "selection"),
    ("cursor", "rose"),
    ("url_color", "cyan"),
];
const BAT_CORE: [(&str, &str); 5] = [
    ("background", "bg"),
    ("foreground", "fg"),
    ("lineHighlight", "panel"),
    ("selection", "selection"),
    ("caret", "rose"),
];
const MICRO_CORE: [(&str, &str); 8] = [
    ("default", "fg"),
    ("comment", "comment"),
    ("constant.string", "yellow"),
    ("statement", "rose"),
    ("type", "cyan"),
    ("special", "mint"),
    ("current-line-number", "rose"),
    ("cursor-line", "panel"),
];
const BTOP_CORE: [(&str, &str); 5] = [
    ("main_bg", "bg"),
    ("main_fg", "fg"),
    ("selected_bg", "selection"),
    ("inactive_fg", "comment"),
    ("meter_bg", "panel"),
];
const BAT_SCOPES: [(&str, &str); 7] = [
    ("comment", "comment"),
    ("string", "yellow"),
    ("constant.numeric, constant.language", "lilac"),
    ("keyword, storage", "rose"),
    ("entity.name.function, support.function", "mint"),
    ("entity.name.type, support.type, storage.type", "cyan"),
    ("variable, variable.parameter", "fg"),
];
const TRIPPY_ROLES: [&str; 28] = [
    "bg-color",
    "border-color",
    "text-color",
    "tab-text-color",
    "hops-table-header-bg-color",
    "hops-table-header-text-color",
    "hops-table-row-active-text-color",
    "hops-table-row-inactive-text-color",
    "hops-chart-selected-color",
    "hops-chart-unselected-color",
    "hops-chart-axis-color",
    "frequency-chart-bar-color",
    "frequency-chart-text-color",
    "flows-chart-bar-selected-color",
    "flows-chart-bar-unselected-color",
    "flows-chart-text-current-color",
    "flows-chart-text-non-current-color",
    "samples-chart-color",
    "samples-chart-lost-color",
    "help-dialog-bg-color",
    "help-dialog-text-color",
    "settings-dialog-bg-color",
    "settings-tab-text-color",
    "info-bar-bg-color",
    "info-bar-text-color",
    "map-world-color",
    "map-radius-color",
    "map-selected-color",
];
const LAZY_ROLES: [&str; 6] = [
    "activeBorderColor",
    "inactiveBorderColor",
    "selectedLineBgColor",
    "inactiveViewSelectedLineBgColor",
    "optionsTextColor",
    "defaultFgColor",
];

fn require(condition: bool, path: &Path, role: &str, explanation: &str) -> Checked {
    if condition {
        Ok(())
    } else {
        Err(format!("{}: {role}: {explanation}", path.display()))
    }
}

fn mapping<'v>(
    value: Option<&'v Value>,
    path: &Path,
    role: &str,
) -> Checked<&'v Map<String, Value>> {
    match value {
        Some(Value::Object(map)) => Ok(map),
        _ => Err(format!("{}: {role}: expected object", path.display())),
    }
}

fn read(path: &Path) -> Checked<String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// `#RRGGBB`, either case.
fn is_hex(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// The palette's colors, by role.
struct Palette(BTreeMap<String, String>);

impl Palette {
    fn color(&self, name: &str) -> &str {
        &self.0[name]
    }

    /// `colors`: every value is `#RRGGBB` and in the palette, except a
    /// listed key may be white.
    fn colors<'a>(
        &self,
        values: impl IntoIterator<Item = (&'a str, &'a Value)>,
        path: &Path,
        exception: &[&str],
    ) -> Checked {
        for (key, color) in values {
            let text = color.as_str().filter(|text| is_hex(text));
            require(
                text.is_some(),
                path,
                key,
                &format!("invalid color {color}; expected #RRGGBB"),
            )?;
            let lower = text.unwrap().to_lowercase();
            require(
                self.0.values().any(|known| *known == lower)
                    || (exception.contains(&key) && lower == "#ffffff"),
                path,
                key,
                &format!("color {color} is not in palette"),
            )?;
        }
        Ok(())
    }

    /// `role`: `values[key]` is exactly the palette's `expected` color.
    fn role(&self, values: &Map<String, Value>, key: &str, expected: &str, path: &Path) -> Checked {
        let Some(value) = values.get(key) else {
            return require(false, path, key, "missing required role");
        };
        require(
            value.as_str() == Some(self.color(expected)),
            path,
            key,
            &format!(
                "expected {expected} ({}), got {value}",
                self.color(expected)
            ),
        )
    }

    /// `nested_colors`: every string starting with `#`, anywhere inside.
    fn nested(&self, value: &Value, path: &Path, prefix: &str) -> Checked {
        match value {
            Value::Object(map) => map.iter().try_for_each(|(key, child)| {
                let name = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                self.nested(child, path, &name)
            }),
            Value::Array(items) => items.iter().enumerate().try_for_each(|(index, child)| {
                self.nested(child, path, &format!("{prefix}[{index}]"))
            }),
            Value::String(text) if text.starts_with('#') => {
                self.colors([(prefix, value)], path, &[])
            }
            _ => Ok(()),
        }
    }

    /// `check`: a surface's colors, then its core roles.
    fn check(
        &self,
        values: &Map<String, Value>,
        core: &[(&str, &str)],
        path: &Path,
        exception: &[&str],
    ) -> Checked {
        self.colors(values.iter().map(|(k, v)| (k.as_str(), v)), path, exception)?;
        for (key, expected) in core {
            self.role(values, key, expected, path)?;
        }
        Ok(())
    }
}

/// `line_fields`: one `key value` pair per line that isn't blank or a
/// comment, parsed by `parse` from the stripped line; no key twice.
fn line_fields(
    path: &Path,
    parse: impl Fn(&str) -> Option<(String, String)>,
) -> Checked<Map<String, Value>> {
    let mut fields = Map::new();
    for (number, line) in read(path)?.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parsed = parse(line);
        require(
            parsed.is_some(),
            path,
            &format!("line {}", number + 1),
            "invalid themed field",
        )?;
        let (key, value) = parsed.unwrap();
        require(!fields.contains_key(&key), path, &key, "duplicate role")?;
        fields.insert(key, Value::String(value));
    }
    Ok(fields)
}

/// `([^\s#]+)\s+(.+)`: a Kitty setting.
fn kitty_field(line: &str) -> Option<(String, String)> {
    let end = line.find(|c: char| c.is_whitespace() || c == '#')?;
    let (key, rest) = line.split_at(end);
    let value = rest.strip_prefix(char::is_whitespace)?.trim_start();
    (!key.is_empty() && !value.is_empty()).then(|| (key.to_string(), value.to_string()))
}

/// `color-link\s+(\S+)\s+"([^"]+)"`: a Micro color link.
fn micro_field(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("color-link")?;
    let rest = rest.strip_prefix(char::is_whitespace)?.trim_start();
    let end = rest.find(char::is_whitespace)?;
    let (key, rest) = rest.split_at(end);
    let value = rest.trim_start().strip_prefix('"')?.strip_suffix('"')?;
    (!value.is_empty() && !value.contains('"')).then(|| (key.to_string(), value.to_string()))
}

/// `theme\[([^\]]+)\]="([^"]*)"`: a btop theme setting.
fn btop_field(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("theme[")?;
    let (key, rest) = rest.split_once(']')?;
    let value = rest.strip_prefix("=\"")?.strip_suffix('"')?;
    (!key.is_empty() && !value.contains('"')).then(|| (key.to_string(), value.to_string()))
}

/// A lazydocker/lazygit `gui.theme` line: `None` if it isn't a color field,
/// `Some(None)` if it is one but malformed.
fn lazy_field(line: &str) -> Option<Option<(String, String)>> {
    let rest = line.strip_prefix("    ")?;
    let word_end = rest
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    let (key, rest) = rest.split_at(word_end);
    if key.len() <= "Color".len() || !key.ends_with("Color") || !rest.starts_with(':') {
        return None;
    }
    let parse = || {
        let rest = rest[1..].trim_start().strip_prefix("[\"")?;
        let (value, rest) = rest.split_once('"')?;
        let rest = rest.strip_suffix(']')?;
        let bold = rest
            .strip_prefix(',')
            .map(|rest| rest.trim_start() == "bold");
        (rest.is_empty() || bold == Some(true)).then(|| (key.to_string(), value.to_string()))
    };
    Some(parse())
}

fn check_lazy_gui_theme(path: &Path, palette: &Palette) -> Checked {
    let mut fields = Map::new();
    for line in read(path)?.lines() {
        match lazy_field(line) {
            None => {}
            Some(None) => {
                return Err(format!(
                    "{}: {}: invalid theme color field",
                    path.display(),
                    line.trim()
                ));
            }
            Some(Some((key, value))) => {
                require(
                    !fields.contains_key(&key),
                    path,
                    &key,
                    "duplicate theme color",
                )?;
                fields.insert(key, Value::String(value));
            }
        }
    }
    palette.colors(fields.iter().map(|(k, v)| (k.as_str(), v)), path, &[])?;
    for key in LAZY_ROLES {
        require(fields.contains_key(key), path, key, "missing theme role")?;
    }
    Ok(())
}

fn toml_document(path: &Path) -> Checked<Value> {
    let table: toml::Table = read(path)?
        .parse()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::to_value(table).map_err(|error| format!("{}: {error}", path.display()))
}

fn plist_to_json(value: plist::Value) -> Value {
    match value {
        plist::Value::Dictionary(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, plist_to_json(value)))
                .collect(),
        ),
        plist::Value::Array(items) => Value::Array(items.into_iter().map(plist_to_json).collect()),
        plist::Value::String(text) => Value::String(text),
        plist::Value::Boolean(flag) => Value::Bool(flag),
        plist::Value::Integer(number) => number.as_signed().map(Value::from).unwrap_or(Value::Null),
        other => Value::String(format!("{other:?}")),
    }
}

/// The managed JSONC has only trailing commas: drop those outside strings.
fn strip_trailing_commas(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push(c);
                while let Some(c) = chars.next() {
                    out.push(c);
                    match c {
                        '\\' => out.extend(chars.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            ',' => {
                let rest: String = chars.clone().collect();
                let trimmed = rest.trim_start();
                if trimmed.starts_with('}') || trimmed.starts_with(']') {
                    let skip = rest.len() - trimmed.len();
                    for _ in 0..rest[..skip].chars().count() {
                        chars.next();
                    }
                } else {
                    out.push(c);
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// `validate`: every check, stopping at the first failure.
fn validate(root: &Path) -> Checked {
    let config = root.join(CONFIG);
    let surface = |relative: &str| config.join(relative);
    let palette_path = root.join("theme/palette.json");
    let canonical: Value = serde_json::from_str(&read(&palette_path)?)
        .map_err(|error| format!("{}: {error}", palette_path.display()))?;
    let colors = mapping(canonical.get("colors"), &palette_path, "colors")?;
    require(
        canonical["name"] == "Estate",
        &palette_path,
        "name",
        "unexpected palette name",
    )?;
    let mut names: Vec<&str> = colors.keys().map(String::as_str).collect();
    names.sort_unstable();
    let mut expected = NAMES.to_vec();
    expected.sort_unstable();
    require(
        names == expected,
        &palette_path,
        "colors",
        "missing or extra named roles",
    )?;
    let mut named = BTreeMap::new();
    for (name, color) in colors {
        named.insert(name.clone(), color.as_str().unwrap_or_default().to_string());
    }
    let palette = Palette(named);
    palette.colors(
        colors.iter().map(|(k, v)| (k.as_str(), v)),
        &palette_path,
        &[],
    )?;
    let mut distinct: Vec<&String> = palette.0.values().collect();
    distinct.sort_unstable();
    distinct.dedup();
    require(
        distinct.len() == palette.0.len(),
        &palette_path,
        "colors",
        "duplicate named colors",
    )?;
    for relative in SURFACES {
        let path = surface(relative);
        require(path.is_file(), &path, "surface", "missing themed file")?;
    }

    let shell = surface("hallow/setup.zsh");
    let bat_default = read(&shell)?.lines().find_map(|line| {
        line.strip_prefix("export BAT_THEME=\"${BAT_THEME:-")?
            .strip_suffix("}\"")
            .map(str::to_string)
    });
    require(
        bat_default.as_deref() == Some("Estate") && !bat_default.unwrap().contains('}'),
        &shell,
        "BAT_THEME",
        "default must reference the managed Bat theme",
    )?;

    let path = surface(STARSHIP);
    let starship = toml_document(&path)?;
    require(
        starship["palette"] == "estate",
        &path,
        "palette",
        "wrong palette reference",
    )?;
    let embedded = mapping(
        starship.get("palettes").and_then(|p| p.get("estate")),
        &path,
        "palettes.estate",
    )?;
    require(
        embedded.len() == colors.len()
            && embedded
                .iter()
                .all(|(key, value)| colors.get(key) == Some(value)),
        &path,
        "palettes.estate",
        "must exactly match named palette",
    )?;

    let path = surface(KITTY);
    let kitty: Map<String, Value> = line_fields(&path, kitty_field)?
        .into_iter()
        .filter(|(key, _)| {
            KITTY_CORE.iter().any(|(core, _)| core == key)
                || key.starts_with("color")
                || key.ends_with("_color")
                || key.ends_with("_background")
                || key.ends_with("_foreground")
                || key == "cursor"
        })
        .collect();
    palette.check(&kitty, &KITTY_CORE, &path, &["color15"])?;
    for (index, expected) in ANSI.iter().enumerate() {
        match expected {
            Some(expected) => palette.role(&kitty, &format!("color{index}"), expected, &path)?,
            None => require(
                kitty.get("color15").and_then(Value::as_str) == Some("#ffffff"),
                &path,
                "color15",
                "expected bright white",
            )?,
        }
    }

    let path = surface(BAT);
    let bat = plist::Value::from_file(&path)
        .map(plist_to_json)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let bat = mapping(Some(&bat), &path, "plist")?;
    require(
        bat.get("name").and_then(Value::as_str) == Some("Estate"),
        &path,
        "name",
        "wrong theme name",
    )?;
    let settings = bat.get("settings").and_then(Value::as_array);
    require(
        settings.is_some_and(|s| !s.is_empty()),
        &path,
        "settings",
        "missing syntax settings",
    )?;
    let settings = settings.unwrap();
    let base = mapping(
        mapping(settings.first(), &path, "settings[0]")?.get("settings"),
        &path,
        "settings[0].settings",
    )?;
    palette.check(base, &BAT_CORE, &path, &[])?;
    let mut scopes: BTreeMap<String, &Map<String, Value>> = BTreeMap::new();
    for entry in &settings[1..] {
        let entry = mapping(Some(entry), &path, "scope")?;
        let Some(scope) = entry
            .get("scope")
            .and_then(Value::as_str)
            .filter(|scope| !scopes.contains_key(*scope))
        else {
            return Err(format!(
                "{}: scope: missing/duplicate scope",
                path.display()
            ));
        };
        let values = mapping(entry.get("settings"), &path, scope)?;
        palette.nested(&Value::Object(values.clone()), &path, scope)?;
        scopes.insert(scope.to_string(), values);
    }
    let empty = Map::new();
    for (scope, expected) in BAT_SCOPES {
        let values = scopes.get(scope).copied().unwrap_or(&empty);
        palette.role(values, "foreground", expected, &path)?;
    }

    let path = surface(MICRO);
    let mut micro = Map::new();
    for (key, value) in line_fields(&path, micro_field)? {
        let value = value.as_str().unwrap_or_default();
        let parts: Vec<&str> = value.split(',').collect();
        require(
            parts.len() == 2,
            &path,
            &key,
            "expected foreground,background",
        )?;
        for part in &parts {
            let color = Value::String(part.strip_prefix("bold ").unwrap_or(part).to_string());
            palette.colors([(key.as_str(), &color)], &path, &[])?;
        }
        let foreground = parts[0].strip_prefix("bold ").unwrap_or(parts[0]);
        micro.insert(key, Value::String(foreground.to_string()));
    }
    for (key, expected) in MICRO_CORE {
        palette.role(&micro, key, expected, &path)?;
    }
    let path = surface(BTOP);
    palette.check(&line_fields(&path, btop_field)?, &BTOP_CORE, &path, &[])?;

    for (relative, field, extension) in [
        ("bat/config", "--theme", ".tmTheme"),
        ("btop/btop.conf", "color_theme", ".theme"),
    ] {
        let path = surface(relative);
        let name = read(&path)?.lines().find_map(|line| {
            let rest = line
                .strip_prefix(field)?
                .trim_start()
                .strip_prefix('=')?
                .trim();
            let name = rest.strip_prefix('"')?.strip_suffix('"')?;
            (!name.is_empty() && !name.contains('"')).then(|| name.to_string())
        });
        let Some(name) = name else {
            return Err(format!(
                "{}: {field}: missing theme reference",
                path.display()
            ));
        };
        let theme = path
            .parent()
            .unwrap()
            .join("themes")
            .join(format!("{name}{extension}"));
        require(
            theme.is_file(),
            &path,
            field,
            &format!("missing theme {name}{extension}"),
        )?;
    }
    let path = surface("micro/settings.json");
    let settings: Value = serde_json::from_str(&read(&path)?)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let settings = mapping(Some(&settings), &path, "document")?;
    let scheme = settings.get("colorscheme").and_then(Value::as_str);
    require(
        scheme.is_some_and(|name| {
            surface(MICRO)
                .with_file_name(format!("{name}.micro"))
                .is_file()
        }),
        &path,
        "colorscheme",
        "missing theme file",
    )?;

    let path = surface("fastfetch/config.jsonc");
    let fastfetch: Value = serde_json::from_str(&strip_trailing_commas(&read(&path)?))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let document = mapping(Some(&fastfetch), &path, "document")?;
    let logo = mapping(
        mapping(document.get("logo"), &path, "logo")?.get("color"),
        &path,
        "logo.color",
    )?;
    let display = mapping(
        mapping(document.get("display"), &path, "display")?.get("color"),
        &path,
        "display.color",
    )?;
    for (values, required) in [(logo, ["1", "2"]), (display, ["keys", "title"])] {
        palette.colors(values.iter().map(|(k, v)| (k.as_str(), v)), &path, &[])?;
        for key in required {
            require(values.contains_key(key), &path, key, "missing color role")?;
        }
    }
    palette.nested(&fastfetch, &path, "")?;
    check_lazy_gui_theme(&surface("lazydocker/config.yml"), &palette)?;
    check_lazy_gui_theme(&surface("lazygit/config.yml"), &palette)?;

    let path = surface("trippy/trippy.toml");
    let trippy = toml_document(&path)?;
    let values = mapping(trippy.get("theme-colors"), &path, "theme-colors")?;
    for key in TRIPPY_ROLES {
        require(values.contains_key(key), &path, key, "missing theme role")?;
    }
    let mut normalized = Map::new();
    for (key, value) in values {
        let bare = value
            .as_str()
            .filter(|text| text.len() == 6 && text.bytes().all(|b| b.is_ascii_hexdigit()));
        require(
            bare.is_some(),
            &path,
            key,
            &format!("invalid bare RGB hex {value}"),
        )?;
        normalized.insert(
            key.clone(),
            Value::String(format!("#{}", bare.unwrap().to_lowercase())),
        );
    }
    palette.colors(normalized.iter().map(|(k, v)| (k.as_str(), v)), &path, &[])?;
    palette.role(&normalized, "bg-color", "bg", &path)?;
    palette.role(&normalized, "text-color", "fg", &path)?;

    let path = surface("yazi/theme.toml");
    let yazi = toml_document(&path)?;
    let app = mapping(yazi.get("app"), &path, "app")?;
    require(
        app.contains_key("overall"),
        &path,
        "overall",
        "missing theme role",
    )?;
    palette.nested(&yazi, &path, "")?;
    palette.role(
        mapping(app.get("overall"), &path, "app.overall")?,
        "bg",
        "bg",
        &path,
    )?;
    Ok(())
}

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn every_sigil_draws_from_the_palette() {
    validate(&repository()).unwrap();
}

/// A copy of the palette and the themed dotfiles, with one file edited.
fn edited(relative: &str, edit: impl FnOnce(String) -> String) -> Checked {
    let root = tempfile::tempdir().unwrap();
    let copy = |from: &Path, to: &Path| {
        let mut stack = vec![(from.to_path_buf(), to.to_path_buf())];
        while let Some((from, to)) = stack.pop() {
            std::fs::create_dir_all(&to).unwrap();
            for item in std::fs::read_dir(&from).unwrap() {
                let item = item.unwrap();
                let target = to.join(item.file_name());
                if item.file_type().unwrap().is_dir() {
                    stack.push((item.path(), target));
                } else {
                    std::fs::copy(item.path(), target).unwrap();
                }
            }
        }
    };
    copy(&repository().join("theme"), &root.path().join("theme"));
    copy(&repository().join(CONFIG), &root.path().join(CONFIG));
    let path = root.path().join(relative);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, edit(text)).unwrap();
    validate(root.path())
        .map_err(|error| error.replace(&root.path().display().to_string(), "<root>"))
}

/// An edit to one file's text.
type Edit = Box<dyn FnOnce(String) -> String>;

#[test]
fn an_edited_role_or_a_stray_color_fails() {
    let replace = |from: &'static str, to: &'static str| {
        move |text: String| {
            assert!(text.contains(from), "{from}");
            text.replacen(from, to, 1)
        }
    };
    let cases: [(&str, Edit, &str); 6] = [
        (
            "dotfiles/.config/kitty/kitty.conf",
            Box::new(replace("background #14060b", "background #241018")),
            "kitty.conf: background: expected bg (#14060b)",
        ),
        (
            "dotfiles/.config/starship.toml",
            Box::new(replace("palette = \"estate\"", "palette = \"other\"")),
            "starship.toml: palette: wrong palette reference",
        ),
        (
            "dotfiles/.config/lazygit/config.yml",
            Box::new(replace("[\"#", "[\"#123456\", \"#")),
            "lazygit/config.yml",
        ),
        (
            "dotfiles/.config/trippy/trippy.toml",
            Box::new(replace("bg-color = \"14060b\"", "bg-color = \"#14060b\"")),
            "trippy.toml: bg-color: invalid bare RGB hex",
        ),
        (
            "dotfiles/.config/micro/colorschemes/estate.micro",
            Box::new(|text: String| format!("{text}color-link extra \"#123456,#14060b\"\n")),
            "estate.micro: extra: color \"#123456\" is not in palette",
        ),
        (
            "theme/palette.json",
            Box::new(replace("\"Estate\"", "\"Other\"")),
            "palette.json: name: unexpected palette name",
        ),
    ];
    for (relative, edit, expected) in cases {
        let error = edited(relative, edit).unwrap_err();
        assert!(error.contains(expected), "{relative}: {error}");
    }
}

#[test]
fn the_field_parsers_match_their_patterns() {
    assert_eq!(
        kitty_field("cursor   #e85d8f"),
        Some(("cursor".into(), "#e85d8f".into()))
    );
    assert_eq!(kitty_field("cursor#e85d8f x"), None);
    assert_eq!(kitty_field("lonely"), None);
    assert_eq!(
        micro_field("color-link comment \"#8f6b78,#14060b\""),
        Some(("comment".into(), "#8f6b78,#14060b".into()))
    );
    assert_eq!(micro_field("color-link comment \"\""), None);
    assert_eq!(
        btop_field("theme[main_bg]=\"#14060b\""),
        Some(("main_bg".into(), "#14060b".into()))
    );
    assert_eq!(btop_field("theme[]=\"#14060b\""), None);
    assert_eq!(
        lazy_field("    activeBorderColor: [\"#e85d8f\", bold]"),
        Some(Some(("activeBorderColor".into(), "#e85d8f".into())))
    );
    assert_eq!(
        lazy_field("    activeBorderColor:   [\"#e85d8f\"]"),
        Some(Some(("activeBorderColor".into(), "#e85d8f".into())))
    );
    assert_eq!(lazy_field("    activeBorderColor: \"#e85d8f\""), Some(None));
    assert_eq!(lazy_field("  activeBorderColor: [\"#e85d8f\"]"), None);
    assert_eq!(lazy_field("    border: x"), None);
    assert_eq!(
        strip_trailing_commas("{\"a\": [1, 2,], \"b,}\": 3,\n}"),
        "{\"a\": [1, 2], \"b,}\": 3}"
    );
}
