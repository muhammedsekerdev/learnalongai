//! Keeps passwords and keys out of what LearnAlongAI asks about and shows. A file
//! that holds them by its name is left out whole; in any other file, a line
//! that looks like it has one becomes `…`. It goes by names and shapes, so it
//! hides some harmless lines, and it can miss a password under a name that
//! doesn't tell, or one cut over several lines.

use crate::changes::{self, Piece};

/// What stands where a line was hidden.
pub const HIDDEN: &str = "…";

/// Programs: a password there is a text in quotes. In every other file
/// (JSON, YAML, `.ini`, a Dockerfile, one without an extension) it may stand bare.
const CODE: [&str; 38] = [
    "bas", "c", "cc", "cpp", "cs", "cshtml", "css", "dart", "ex", "fs", "go", "h", "hpp", "html", "java", "js", "jsx", "kt", "less", "lua", "m", "mjs", "php", "pl", "py", "r", "razor", "rb", "rs", "sass", "scala", "scss",
    "sql", "svelte", "swift", "ts", "tsx", "vue",
];

/// Files of keys, certificates and settings with passwords in them.
const EXTENSIONS: [&str; 26] = [
    "asc", "cer", "crt", "csr", "der", "env", "envrc", "gpg", "jks", "kdb", "kdbx", "key", "keystore", "keytab", "mobileprovision", "ovpn", "p12", "p7b", "p8", "pem", "pfx", "pgpass", "ppk", "publishsettings", "snk", "tfstate",
];
const NAMES: [&str; 12] = [".dockercfg", ".dockerconfigjson", ".git-credentials", ".htpasswd", ".my.cnf", ".netrc", ".npmrc", ".pypirc", ".s3cfg", ".vault-token", "_netrc", "kubeconfig"];
const KEYS: [&str; 5] = ["id_dsa", "id_ecdsa", "id_ed25519", "id_rsa", "id_xmss"];
/// Folders where programs keep the user's own keys.
const FOLDERS: [&str; 7] = [".aws", ".azure", ".docker", ".gnupg", ".kube", ".ssh", "usersecrets"];

/// An agent's change to a file, without what's private: nothing of a private
/// file, and `…` for a line with a password. Every program that shows or
/// asks about code gets it here. `path` is from the project's folder on: a
/// project in a folder named for secrets has ordinary files.
pub fn pieces(path: &str, old: &str, new: &str) -> Vec<Piece> {
    if is_private(path) {
        return Vec::new();
    }
    let data = !is_code(&name_of(path));
    // Before they're compared: a password that changed isn't even a change.
    changes::pieces(&hide(old, data), &hide(new, data))
}

/// Whether a file is left out whole, by its name: `.env`, `server.key`,
/// `id_rsa`, `secrets.json`, anything in `.ssh`.
pub fn is_private(path: &str) -> bool {
    let name = name_of(path);
    let folders = path.rsplit(['/', '\\']).skip(1).map(str::to_lowercase);
    let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
    let stem = name.trim_start_matches('.').split('.').next().unwrap_or_default();
    let code = is_code(&name);
    let secret = |text: &str| ["secret", "credential"].iter().any(|w| text.contains(w));
    // `SecretService.cs` is a program; `secrets.py` is a list of them.
    let named = if code { matches!(stem, "secret" | "secrets" | "credential" | "credentials") } else { secret(&name) };
    name.starts_with(".env")
        || EXTENSIONS.contains(&extension)
        || name.contains(".tfvars")
        || NAMES.contains(&name.as_str())
        || KEYS.iter().any(|key| name.starts_with(key))
        || named
        || folders.into_iter().any(|f| FOLDERS.contains(&f.as_str()) || !code && secret(&f))
}

/// Whether a folder is, or is in, one where programs keep the user's own keys.
/// For the project's own folder, which a path from it on doesn't tell: with
/// `~/.ssh` open as a project, all of its files are private.
pub fn in_key_folder(folder: &str) -> bool {
    folder.split(['/', '\\']).any(|name| FOLDERS.contains(&name.to_lowercase().as_str()))
}

/// The file's name in small letters, without what a copy of it ends with.
/// Windows leaves out dots and spaces at the end: `server.key.` is `server.key`.
fn name_of(path: &str) -> String {
    let whole = |name: &str| name.trim_end_matches(['.', ' ']).to_string();
    let mut name = whole(&path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase());
    while let Some(copied) = ["~", ".bak", ".backup", ".old", ".orig", ".save", ".swp", ".tmp"].iter().find_map(|end| name.strip_suffix(end)) {
        name = whole(copied);
    }
    name
}

fn is_code(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, extension)| CODE.contains(&extension))
}

/// `text` with `…` for the lines that look like they have a password or key.
fn hide(text: &str, data: bool) -> String {
    // An edit may begin in the middle of a key.
    let mut in_key = text.find("-----END").is_some_and(|end| text.find("-----BEGIN").is_none_or(|begin| end < begin));
    let mut before = String::new();
    let mut out = String::with_capacity(text.len());
    for whole in text.split_inclusive('\n') {
        let line = whole.trim_end_matches(['\n', '\r']);
        let small = line.to_ascii_lowercase();
        in_key |= line.contains("-----BEGIN");
        if !line.trim().is_empty() && (in_key || has_secret(line, &small, data) || goes_on(&before, &small, data)) {
            out.push_str(&line[..line.len() - line.trim_start().len()]);
            out.push_str(HIDDEN);
            out.push_str(&whole[line.len()..]);
        } else {
            out.push_str(whole);
        }
        in_key &= !line.contains("-----END");
        before = small;
    }
    out
}

/// Whether this line is the value of a name on the one before:
/// `name: DB_PASSWORD`, then `value: …`; or `password =`, then the text.
fn goes_on(before: &str, line: &str, data: bool) -> bool {
    if names(before).next().is_none() {
        return false;
    }
    let line = line.trim_start_matches([' ', '\t', '-']);
    let open = before.trim_end().ends_with(['=', ':', '(', ',', '|', '>']);
    line.trim_start_matches(['"', '\'']).starts_with("value") || open && (line.trim_start_matches(['$', '@']).starts_with(['"', '\'', '`']) || data && !line.starts_with(['{', '[', '<']))
}

fn has_secret(line: &str, small: &str, data: bool) -> bool {
    known(line) || in_address(line) || line.split(|c: char| !key_letter(c)).any(random) || names(small).any(|(start, end)| given(small, start, end, data)) || data && jwt_key(small)
}

fn key_letter(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '_' | '-')
}

/// Keys that begin with whose they are, and what follows `Bearer`.
fn known(line: &str) -> bool {
    const BEGIN: [&str; 24] = [
        "AIza", "AKIA", "ASIA", "Basic ", "Bearer ", "SG.", "dop_v1_", "eyJ", "gho_", "ghp_", "ghr_", "ghs_", "ghu_", "github_pat_", "glpat-", "hf_", "npm_", "pypi-", "rk_live_", "sk-", "sk_live_", "sk_test_", "whsec_", "xox",
    ];
    BEGIN.iter().any(|begin| {
        line.match_indices(begin).any(|(at, _)| {
            let alone = !line[..at].ends_with(|c: char| c.is_alphanumeric());
            let rest = &line[at + begin.len()..];
            let key = &rest[..rest.find(|c| !key_letter(c)).unwrap_or(rest.len())];
            alone && key.len() >= 12 && key.contains(|c: char| c.is_ascii_digit())
        })
    })
}

/// `postgres://user:password@host`.
fn in_address(line: &str) -> bool {
    line.split("://").skip(1).any(|rest| {
        let host = &rest[..rest.find(|c: char| c.is_whitespace() || matches!(c, '/' | '"' | '\'' | '`')).unwrap_or(rest.len())];
        host.rsplit_once('@').and_then(|(user, _)| user.split_once(':')).is_some_and(|(_, password)| filled(password))
    })
}

/// A long run of mixed letters and digits, as a key or a hash is.
fn random(word: &str) -> bool {
    let digits = word.chars().filter(char::is_ascii_digit).count();
    let mixed = word.contains(|c: char| c.is_ascii_uppercase()) && word.contains(|c: char| c.is_ascii_lowercase());
    word.len() >= 32 && digits >= 3 && (mixed || word.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
}

/// Where a line in small letters names a password, a token or a key.
fn names(line: &str) -> impl Iterator<Item = (usize, usize)> {
    const WORDS: [&str; 12] = ["credential", "identified by", "parola", "passphrase", "passwd", "password", "passwort", "pwd", "secret", "sifre", "token", "şifre"];
    const KEYS: [&str; 11] = ["access", "account", "api", "auth", "client", "encryption", "master", "private", "shared", "signing", "storage"];
    let words = WORDS.iter().flat_map(move |word| line.match_indices(word)).map(|(at, word)| (at, at + word.len()));
    let keys = line.match_indices("key").filter(move |(at, _)| {
        let before = line[..*at].trim_end_matches(['_', '-', ' ']);
        KEYS.iter().any(|key| before.ends_with(key))
    });
    // `DB_PASS`, not `bypass` or `passed`.
    let pass = line.match_indices("pass").filter(move |(at, _)| {
        let (before, after) = (&line[..*at], &line[at + 4..]);
        !after.starts_with(|c: char| c.is_alphanumeric()) && (!before.ends_with(|c: char| c.is_alphanumeric()) || before.ends_with("db") || before.ends_with("user"))
    });
    words.chain(keys.chain(pass).map(|(at, word)| (at, at + word.len())))
}

/// `"Jwt": { "Key": "…" }`.
fn jwt_key(line: &str) -> bool {
    line.split_once("\"key\"").is_some_and(|(_, rest)| rest.trim_start().strip_prefix(':').is_some_and(|v| v.trim_start().strip_prefix('"').is_some_and(filled)))
}

/// Whether the name at `start..end` is given a value on this line.
fn given(line: &str, start: usize, end: usize, data: bool) -> bool {
    let rest = line[end..].trim_start_matches(|c: char| c.is_alphanumeric() || matches!(c, '_' | '-'));
    // `--password x`
    let flag = line[..start].rsplit(char::is_whitespace).next().is_some_and(|word| word.starts_with("--"));
    if flag && rest.strip_prefix(' ').is_some_and(|value| bare(value.trim_start())) {
        return true;
    }
    // `Password=x;` in a text, `?token=x`, a shell's `export TOKEN=x`
    if rest.strip_prefix('=').is_some_and(|value| bare(value) && (data || !value.starts_with('$'))) {
        return true;
    }
    let closed = rest.trim_start_matches(['"', '\'', '`', '\\', ']']);
    let was_quoted = closed.len() < rest.len();
    let next = closed.trim_start();
    // `<add key="Password" value="x" />`
    let next = next.strip_prefix("value").filter(|_| was_quoted).unwrap_or(next).trim_start();
    let mut after = next.trim_start_matches(['=', ':', '!', '?', '+', '>']);
    let assigned = after.len() < next.len();
    if !assigned {
        after = match next.chars().next() {
            Some('(') => &next[1..],
            Some(',') if was_quoted => &next[1..],
            // `PASSWORD 'x'`, or a type first: `password string = "x"`
            Some(_) if next.len() < closed.len() => next,
            _ => return false,
        };
    }
    // `password: string = "x"`
    if !data
        && let Some((kind, value)) = after.split_once('=')
        && kind.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '&' | '\'' | '?' | '|' | '<' | '>' | '[' | ']' | '*' | '.'))
    {
        after = value.trim_start_matches('=');
    }
    let value = after.trim_start();
    let text = value.trim_start_matches(['$', '@', '\\', 'b', 'f', 'r', 'u', '#']);
    if text.starts_with(['"', '\'', '`']) {
        return filled(&text[1..]);
    }
    assigned && data && bare(value)
}

/// Whether a text goes on with something that isn't only a place for it:
/// not `""`, `"{password}"` or `"<your password>"`.
fn filled(text: &str) -> bool {
    !text.is_empty() && !text.starts_with(['"', '\'', '`', '\\', '{', '<']) && !text.starts_with("${") && !text.starts_with("$(")
}

/// Whether a value without quotes begins here.
fn bare(value: &str) -> bool {
    let word = value.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default();
    filled(value) && !value.starts_with(|c: char| c.is_whitespace() || matches!(c, '[' | ']' | '}' | '>' | '|' | '&' | '*' | '=' | '(' | ')' | ',' | ';')) && !matches!(word, "null" | "none" | "nil" | "true" | "false" | "undefined")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hidden(path: &str, line: &str) -> bool {
        let found = pieces(path, "", line);
        let shown: Vec<&str> = found.iter().flat_map(Piece::added).collect();
        assert_eq!(shown.len(), line.lines().count(), "every line is there: {line}");
        shown.iter().all(|l| l.trim() == HIDDEN)
    }

    #[test]
    fn private_files_are_left_out() {
        for path in [
            ".env", "C:\\shop\\.env.local", "app/.env.example", "prod.env", ".ENV", ".env.bak", "certs/server.pem", "server.key", "site.pfx", "a.p12", "/home/a/.ssh/config", "id_rsa", "id_ed25519.pub", "secrets.json",
            "C:/Users/a/AppData/Roaming/Microsoft/UserSecrets/0f/secrets.json", "client_secret_12.json", "db-credentials.yml", ".aws/credentials", "config/credentials.yml.enc", "secrets.py", "k8s/secrets/db.yaml", ".npmrc", "terraform.tfstate",
            "prod.auto.tfvars", ".kube/config", "server.key.old", "docker/secrets/db_password", "server.key.", ".env. ", ".env..bak",
        ] {
            assert!(is_private(path), "{path}");
            assert!(pieces(path, "", "using System.Linq;\n").is_empty(), "{path}");
        }
        for path in ["src/Order.cs", "appsettings.json", "SecretService.cs", "src/Secrets/Vault.cs", "environment.ts", "keyboard.rs", "Key.cs", "TokenHandler.go", "docker-compose.yml", "README.md", "Dockerfile"] {
            assert!(!is_private(path), "{path}");
        }
    }

    #[test]
    fn a_line_with_a_password_is_hidden() {
        for (path, line) in [
            ("appsettings.json", r#""Password": "hunter2","#),
            ("appsettings.json", r#"    "Default": "Server=db;User Id=sa;Password=hunter2;Encrypt=true""#),
            ("appsettings.Development.json", r#""Jwt": { "Key": "my-very-own-key" }"#),
            ("appsettings.json", r#""ApiKey": "abc","#),
            ("appsettings.json", r#""Mongo": "mongodb://root:hunter2@db:27017""#),
            ("web.config", r#"<add key="SmtpPassword" value="hunter2" />"#),
            ("pom.xml", "<password>hunter2</password>"),
            ("docker-compose.yml", "      POSTGRES_PASSWORD: hunter2"),
            ("docker-compose.yml", "      - DB_PASS=hunter2"),
            ("Dockerfile", "ENV API_TOKEN=abc"),
            ("deploy.sh", "mysql --password hunter2"),
            ("application.properties", "spring.datasource.password = hunter2"),
            ("Program.cs", r#"var password = "hunter2";"#),
            ("Program.cs", r#"options.Password = @"hunter2";"#),
            ("Program.cs", r#"config["Jwt:Secret"] = "hunter2";"#),
            ("Program.cs", r#"Environment.SetEnvironmentVariable("DB_PASSWORD", "hunter2");"#),
            ("Program.cs", r#"UseNpgsql("Host=db;Username=a;Password=hunter2")"#),
            ("Program.cs", r#"builder.WithPassword("hunter2")"#),
            ("main.go", r#"var password string = "hunter2""#),
            ("main.rs", r#"const API_KEY: &str = "hunter2";"#),
            ("app.ts", r#"const token: string = 'hunter2'"#),
            ("app.py", r#"client = Client(api_key="hunter2")"#),
            ("database.php", r#"'password' => env('DB_PASSWORD', 'hunter2'),"#),
            ("init.sql", "CREATE USER a WITH PASSWORD 'hunter2';"),
            ("init.sql", "CREATE USER a IDENTIFIED BY 'hunter2';"),
            ("Program.cs", r#"Use("ghp_0123456789abcdefABCDEF");"#),
            ("Program.cs", r#"Add("Authorization", "Bearer abcdef0123456789");"#),
            ("Program.cs", r#"var a = "Zm9vYmFyMTIzNDU2Nzg5MGFiY2RlZg+aB/9=";"#),
            ("Program.cs", "-----BEGIN PRIVATE KEY-----\nabc\ndef\n-----END PRIVATE KEY-----"),
            ("Program.cs", "abc\n-----END PRIVATE KEY-----"),
        ] {
            assert!(hidden(path, line), "{path}: {line}");
        }
    }

    #[test]
    fn a_value_on_the_next_line_is_hidden() {
        for (path, text) in [
            ("deploy.yaml", "- name: DB_PASSWORD\n  value: hunter2\n"),
            ("deploy.yaml", "password: |\n  hunter2\n"),
            ("Program.cs", "var password =\n    \"hunter2\";\n"),
        ] {
            let found = pieces(path, "", text);
            assert!(!found[0].added().join("\n").contains("hunter2"), "{path}: {text}");
        }
    }

    #[test]
    fn ordinary_code_stays() {
        for (path, line) in [
            ("Program.cs", "public async Task<Order> Get(int id, CancellationToken cancellationToken = default)"),
            ("Program.cs", "await db.SaveChangesAsync(cancellationToken);"),
            ("Program.cs", "public string Password { get; set; } = \"\";"),
            ("Program.cs", r#"var password = config["Password"];"#),
            ("Program.cs", r#"if (string.IsNullOrEmpty(request.Password)) return BadRequest("Wrong");"#),
            ("Program.cs", r#"var key = $"order:{id}";"#),
            ("Program.cs", r#"[JsonPropertyName("password")]"#),
            ("app.ts", "function login(name: string, password: string) {"),
            ("app.tsx", r#"<input type="password" value={password} />"#),
            ("app.py", "token = os.environ[\"TOKEN\"]"),
            ("main.go", "hash, err := bcrypt.GenerateFromPassword(password, 12)"),
            ("docker-compose.yml", "POSTGRES_PASSWORD: ${DB_PASSWORD}"),
            ("appsettings.json", r#""Password": "","#),
            ("appsettings.json", r#""AllowedHosts": "*","#),
            ("Dockerfile", "RUN dotnet publish -c Release -o /app"),
            ("lib.rs", "let passed = tests.iter().all(|t| t.passed);"),
        ] {
            assert!(!hidden(path, line), "{path}: {line}");
        }
    }

    #[test]
    fn lines_keep_their_places() {
        let old = "{\n  \"Host\": \"a\",\n  \"Password\": \"one\"\n}\n";
        assert!(pieces("appsettings.json", old, &old.replace("one", "two")).is_empty(), "only the password changed");
        let found = pieces("appsettings.json", old, &old.replace("\"a\"", "\"b\""));
        let lines: Vec<&str> = found[0].lines.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!((found[0].line, lines), (1, vec!["{", "  \"Host\": \"a\",", "  \"Host\": \"b\",", "  …", "}"]));
    }
}
