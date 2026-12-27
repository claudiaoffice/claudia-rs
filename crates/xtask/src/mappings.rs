//! The check of the mapping crates (D3242): between a file and a document nothing is left out in silence. A pattern there
//! names every field, so that a new field of a file library does not compile until somebody says what becomes of it.
//!
//! In the code of a mapping crate, its tests aside, this check refuses:
//!
//! - `..` in a pattern, which passes over fields: `Paragraph { items, .. }`, `Link(first, ..)`, `[first, ..]`;
//! - `_`, or a name that begins with it, for a field or for the value of a variant: `Table(_)`, `Row { unread: _ }`;
//! - `let _ = …`, which throws a value away;
//! - a crate that does not turn on Clippy's `wildcard_enum_match_arm`, which refuses an arm for all the rest of an enum.
//!
//! What is left out on purpose is bound to its name and given to a function that takes the reason. Then the compiler
//! complains of a name nobody uses.
//!
//! It reads the code without knowing types. So it cannot see a field that is read by its name while its neighbours are
//! forgotten (`link.items`), a value that a method or an iterator drops, an `if let` or `matches!` that asks about one
//! variant and is silent on the others, or a pattern inside a macro other than `matches!`. Clippy's lint does not see an arm for all
//! the rest that has a condition, or that matches several values at once.

use std::fmt;
use std::path::{Path, PathBuf};
use std::{fs, io};

use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

use crate::layering;

/// The lint that each mapping crate turns on for itself, as an attribute at the top of its `lib.rs`.
const LINT: &str = "wildcard_enum_match_arm";

/// Something a mapping crate may not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breach {
    /// The file, from the repository's root, with `/`.
    file: String,
    /// The line, the first being 1.
    line: usize,
    what: Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refused {
    Rest,
    IgnoredField,
    IgnoredValue,
    NoLint,
    NotRust,
}

impl fmt::Display for Breach {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.what {
            Refused::Rest => "`..` passes over fields; name each of them",
            Refused::IgnoredField => "a field is ignored; name it, and say what becomes of it",
            Refused::IgnoredValue => "`let _` throws a value away; say what becomes of it",
            Refused::NoLint => "a mapping crate begins with #![warn(clippy::wildcard_enum_match_arm)]",
            Refused::NotRust => "this is no Rust that can be checked",
        };
        write!(f, "{}:{}: {what}", self.file, self.line)
    }
}

/// Everything that the mapping crates in the checkout at `root` may not have.
///
/// # Errors
///
/// When a folder or a file cannot be read.
pub fn breaches(root: &Path) -> io::Result<Vec<Breach>> {
    let mut breaches = Vec::new();
    for krate in layering::mapping_crates() {
        let sources = root.join("crates").join(krate).join("src");
        // Later stories bring the crates that are not there yet.
        if !sources.is_dir() {
            continue;
        }
        for path in rust_files(&sources)? {
            let file = path.strip_prefix(root).unwrap_or(&path);
            let file = file.to_string_lossy().replace('\\', "/");
            let is_root = path == sources.join("lib.rs");
            breaches.extend(breaches_in(&file, &fs::read_to_string(&path)?, is_root));
        }
    }
    Ok(breaches)
}

/// The Rust files in `folder` and the folders in it, in order, without those that hold only tests.
fn rust_files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut entries = fs::read_dir(folder)?
        .map(|entry| Ok(entry?.path()))
        .collect::<io::Result<Vec<_>>>()?;
    entries.sort();
    let mut files = Vec::new();
    for path in entries {
        if path.file_stem().is_some_and(|stem| stem == "tests") {
            continue;
        }
        if path.is_dir() {
            files.extend(rust_files(&path)?);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    Ok(files)
}

/// What `code`, the file `file`, may not have; `is_root` for the `lib.rs` of a crate.
fn breaches_in(file: &str, code: &str, is_root: bool) -> Vec<Breach> {
    let mut found = Found::default();
    match syn::parse_file(code) {
        Ok(parsed) => {
            if is_root && !parsed.attrs.iter().any(turns_on_the_lint) {
                found.0.push((1, Refused::NoLint));
            }
            found.visit_file(&parsed);
        }
        Err(error) => found.0.push((error.span().start().line, Refused::NotRust)),
    }
    let breach = |(line, what)| Breach {
        file: file.to_owned(),
        line,
        what,
    };
    found.0.into_iter().map(breach).collect()
}

/// Whether `attribute` is `warn`, `deny` or `forbid` with the lint. The gate turns warnings into errors.
fn turns_on_the_lint(attribute: &syn::Attribute) -> bool {
    let is_strict = ["warn", "deny", "forbid"]
        .iter()
        .any(|level| attribute.path().is_ident(level));
    let mut has_lint = false;
    let read = attribute.parse_nested_meta(|lint| {
        has_lint |= lint.path.segments.last().is_some_and(|last| last.ident == LINT);
        Ok(())
    });
    is_strict && has_lint && read.is_ok()
}

fn is_only_for_tests(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        let is_test = |condition: syn::Path| condition.is_ident("test");
        attribute.path().is_ident("cfg") && attribute.parse_args().is_ok_and(is_test)
    })
}

/// Walks through the code of a file, and keeps each line with something refused.
#[derive(Default)]
struct Found(Vec<(usize, Refused)>);

impl Found {
    fn refuse(&mut self, at: &impl Spanned, what: Refused) {
        self.0.push((at.span().start().line, what));
    }

    /// A field, or the value of a variant, that is bound to `pattern`.
    fn field(&mut self, pattern: &syn::Pat) {
        let is_ignored = match pattern {
            syn::Pat::Wild(_) => true,
            syn::Pat::Ident(name) => name.ident.to_string().starts_with('_'),
            _ => false,
        };
        if is_ignored {
            self.refuse(pattern, Refused::IgnoredField);
        }
    }
}

impl<'ast> Visit<'ast> for Found {
    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        if !is_only_for_tests(&module.attrs) {
            visit::visit_item_mod(self, module);
        }
    }

    /// `..` among the fields of a tuple or the items of a slice. A range such as `1..` is another pattern.
    fn visit_pat_rest(&mut self, rest: &'ast syn::PatRest) {
        self.refuse(rest, Refused::Rest);
    }

    fn visit_pat_struct(&mut self, pattern: &'ast syn::PatStruct) {
        if let Some(rest) = &pattern.rest {
            self.refuse(rest, Refused::Rest);
        }
        for field in &pattern.fields {
            self.field(&field.pat);
            self.visit_pat(&field.pat);
        }
    }

    fn visit_pat_tuple_struct(&mut self, pattern: &'ast syn::PatTupleStruct) {
        for value in &pattern.elems {
            self.field(value);
        }
        visit::visit_pat_tuple_struct(self, pattern);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        if matches!(local.pat, syn::Pat::Wild(_)) {
            self.refuse(local, Refused::IgnoredValue);
        }
        visit::visit_local(self, local);
    }

    fn visit_macro(&mut self, called: &'ast syn::Macro) {
        if called.path.is_ident("matches")
            && let Ok(asked) = called.parse_body::<Asked>()
        {
            self.visit_expr(&asked.value);
            self.visit_pat(&asked.pattern);
        }
    }
}

/// What `matches!` is given, up to a condition after its pattern.
struct Asked {
    value: syn::Expr,
    pattern: syn::Pat,
}

impl Parse for Asked {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let value = input.parse()?;
        input.parse::<syn::Token![,]>()?;
        let pattern = syn::Pat::parse_multi_with_leading_vert(input)?;
        // The condition has nothing that is matched.
        input.parse::<proc_macro2::TokenStream>()?;
        Ok(Self { value, pattern })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the check says of `body` in a function.
    fn said_of(body: &str) -> Vec<Refused> {
        breaches_in("a.rs", &format!("fn f() {{ {body} }}"), false)
            .into_iter()
            .map(|breach| breach.what)
            .collect()
    }

    /// Must not break: E18.10. The key risk of a mapping: a field of a file is passed over, and nobody learns that it was
    /// lost.
    #[test]
    fn must_not_break_a_pattern_that_passes_over_something_is_refused() {
        let refused = [
            ("let Link { items, .. } = link;", Refused::Rest),
            ("let Link { items, unread: _ } = link;", Refused::IgnoredField),
            ("let Link { items, unread: _unread } = link;", Refused::IgnoredField),
            ("match block { Block::Table(_) => {} }", Refused::IgnoredField),
            ("match block { Block::Pair(first, ..) => {} }", Refused::Rest),
            ("match block { A(B { c, .. }) => {} }", Refused::Rest),
            ("match block { A { b: B(_) } => {} }", Refused::IgnoredField),
            ("if let Some(_) = block.properties {}", Refused::IgnoredField),
            ("let [first, ..] = items;", Refused::Rest),
            ("items.map(|Link { items, .. }| items);", Refused::Rest),
            ("let is = matches!(block, Block::Table(_));", Refused::IgnoredField),
            ("let is = matches!(block, A | B { .. } if yes);", Refused::Rest),
            ("let is = matches!(call(|A(_)| 1), B);", Refused::IgnoredField),
            ("let _ = block;", Refused::IgnoredValue),
        ];
        for (code, what) in refused {
            assert_eq!(said_of(code), [what], "{code}");
        }
    }

    #[test]
    fn harmless_code_is_not_refused() {
        let harmless = [
            "let all = &items[..]; let some = &items[1..]; for n in 0..9 {}",
            "let run = Run { items, ..Run::default() };",
            "match c { 'a'..='z' => 1, '0'.. => 2, _ => 3 };",
            "match shown { Shown::NoWords => {} Shown::Words(words) => say(words) }",
            "let count = items.iter().map(|_| 1); let (first, _) = pair;",
            "let is = matches!(c, 'a'..='z' | '\\n');",
            "let words = format!(\"{a:?}..{b}\"); harmless(\"nobody sees it\", unread);",
        ];
        for code in harmless {
            assert_eq!(said_of(code), Vec::<Refused>::new(), "{code}");
        }
    }

    #[test]
    fn tests_may_pass_over_what_they_do_not_ask_about() {
        let code = "#[cfg(test)] mod tests { fn f() { let A { .. } = a; } }";
        assert_eq!(breaches_in("a.rs", code, false), []);
        for other in ["#[cfg(unix)]", "#[doc(test)]", ""] {
            let code = format!("{other} mod tests {{ fn f() {{ let A {{ .. }} = a; }} }}");
            assert_eq!(breaches_in("a.rs", &code, false).len(), 1, "{other}");
        }
    }

    #[test]
    fn a_breach_says_where_it_is_and_what_to_do() {
        let code = "fn f() {\n    let A { b, .. } = a;\n}\n";
        let said: Vec<_> = breaches_in("crates/x/src/a.rs", code, false)
            .iter()
            .map(Breach::to_string)
            .collect();
        assert_eq!(
            said,
            ["crates/x/src/a.rs:2: `..` passes over fields; name each of them"]
        );
        let broken = breaches_in("a.rs", "\nfn", false);
        assert_eq!(broken[0].what, Refused::NotRust);
        let messages = [
            Refused::IgnoredField,
            Refused::IgnoredValue,
            Refused::NoLint,
            Refused::NotRust,
        ]
        .map(|what| {
            let file = "a.rs".to_owned();
            Breach { file, line: 1, what }.to_string()
        });
        assert!(messages.iter().all(|message| message.len() > "a.rs:1: ".len()));
    }

    #[test]
    fn a_mapping_crate_turns_on_the_lint_for_arms_for_all_the_rest() {
        let breaches = |attribute: &str| breaches_in("lib.rs", &format!("{attribute}\nmod a;"), true).len();
        for on in [
            "#![warn(clippy::wildcard_enum_match_arm)]",
            "#![deny(missing_docs, clippy::wildcard_enum_match_arm)]",
            "#![forbid(clippy::wildcard_enum_match_arm)]",
        ] {
            assert_eq!(breaches(on), 0, "{on}");
        }
        for off in [
            "",
            "#![allow(clippy::wildcard_enum_match_arm)]",
            "#![warn(missing_docs)]",
        ] {
            assert_eq!(breaches(off), 1, "{off}");
        }
        assert_eq!(breaches_in("other.rs", "mod a;", false), []);
    }

    #[test]
    fn it_reads_every_file_of_the_mapping_crates_and_of_no_others() {
        let root = crate::protocol::TempRoot::new("mappings");
        let write = |path: &str, code: &str| {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, code).unwrap();
        };
        assert_eq!(breaches(root.path()).unwrap(), [], "none of them is there yet");
        let bad = "fn f() { let _ = a; }";
        write("crates/claudia-composes-office/src/lib.rs", bad);
        write("crates/claudia-composes-office/src/docx/table.rs", bad);
        write("crates/claudia-composes-office/src/docx/tests.rs", bad);
        write("crates/claudia-composes-office/src/docx/notes.txt", bad);
        write("crates/claudia-composes-office/tests/a.rs", bad);
        write(
            "crates/claudia-creates-office/src/lib.rs",
            "#![warn(clippy::wildcard_enum_match_arm)]",
        );
        write("crates/claudia-composes/src/lib.rs", bad);
        let found: Vec<_> = breaches(root.path())
            .unwrap()
            .into_iter()
            .map(|breach| (breach.file, breach.what))
            .collect();
        let table = "crates/claudia-composes-office/src/docx/table.rs".to_owned();
        let lib = "crates/claudia-composes-office/src/lib.rs".to_owned();
        assert_eq!(
            found,
            [
                (table, Refused::IgnoredValue),
                (lib.clone(), Refused::NoLint),
                (lib, Refused::IgnoredValue)
            ]
        );
    }
}
