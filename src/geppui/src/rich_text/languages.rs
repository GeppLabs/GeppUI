//! The languages that code may say it is in.

/// The name of each language and the words for it, in small letters.
pub(super) const LANGUAGES: &[(&str, &[&str])] = &[
    ("Batch", &["batch", "bat", "cmd"]),
    ("C", &["c", "h"]),
    ("C#", &["csharp", "cs", "c#"]),
    ("C++", &["cpp", "c++", "cxx", "cc", "hpp"]),
    ("Clojure", &["clojure", "clj"]),
    ("CMake", &["cmake"]),
    ("CSS", &["css"]),
    ("CSV", &["csv"]),
    ("Dart", &["dart"]),
    ("Diff", &["diff", "patch"]),
    ("Dockerfile", &["dockerfile", "docker"]),
    ("Elixir", &["elixir", "ex", "exs"]),
    ("Erlang", &["erlang", "erl"]),
    ("F#", &["fsharp", "fs", "f#"]),
    ("Go", &["go", "golang"]),
    ("GraphQL", &["graphql", "gql"]),
    ("Haskell", &["haskell", "hs"]),
    ("HTML", &["html", "htm", "xhtml"]),
    (
        "INI",
        &["ini", "conf", "cfg", "properties", "env", "dotenv"],
    ),
    ("Java", &["java"]),
    ("JavaScript", &["javascript", "js", "jsx", "mjs", "cjs"]),
    ("JSON", &["json", "jsonc", "json5", "jsonl"]),
    ("Julia", &["julia", "jl"]),
    ("Kotlin", &["kotlin", "kt", "kts"]),
    ("LaTeX", &["latex", "tex"]),
    ("Lua", &["lua"]),
    ("Makefile", &["makefile", "make", "mk"]),
    ("Markdown", &["markdown", "md", "mdx"]),
    ("Mermaid", &["mermaid"]),
    ("Nix", &["nix"]),
    ("Objective-C", &["objectivec", "objective-c", "objc"]),
    ("Perl", &["perl", "pl"]),
    ("PHP", &["php"]),
    (
        "PowerShell",
        &["powershell", "ps1", "psm1", "psd1", "pwsh", "ps"],
    ),
    ("Protobuf", &["protobuf", "proto"]),
    ("Python", &["python", "py", "python3", "pyi"]),
    ("R", &["r"]),
    ("Ruby", &["ruby", "rb"]),
    ("Rust", &["rust", "rs"]),
    ("Scala", &["scala"]),
    ("SCSS", &["scss", "sass"]),
    (
        "Shell",
        &[
            "shell",
            "sh",
            "bash",
            "zsh",
            "fish",
            "console",
            "shellsession",
        ],
    ),
    (
        "SQL",
        &["sql", "mysql", "postgresql", "sqlite", "plsql", "tsql"],
    ),
    ("Svelte", &["svelte"]),
    ("SVG", &["svg"]),
    ("Swift", &["swift"]),
    ("Terraform", &["terraform", "tf", "hcl"]),
    ("TOML", &["toml"]),
    ("TypeScript", &["typescript", "ts", "tsx", "mts", "cts"]),
    ("Vue", &["vue"]),
    ("WebAssembly", &["wasm", "wat"]),
    ("XML", &["xml", "xsd", "xslt", "xaml"]),
    ("YAML", &["yaml", "yml"]),
    ("Zig", &["zig"]),
];

/// The words for a text in no language.
pub(super) const PLAIN: &[&str] = &["text", "txt", "plaintext", "plain", "output", "log", "none"];

/// What the word after a fence says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Said {
    /// The code is in the language of this name.
    Language(&'static str),
    /// It is in none.
    Plain,
    /// The word is not known here.
    Unknown,
}

/// What `word`, the only one after a fence, says about the code.
pub(super) fn said(word: &str) -> Said {
    let is = |known: &&str| known.eq_ignore_ascii_case(word);
    if word.is_empty() || PLAIN.iter().any(is) {
        return Said::Plain;
    }
    let language = LANGUAGES.iter().find(|(_, words)| words.iter().any(is));
    language.map_or(Said::Unknown, |(name, _)| Said::Language(name))
}
