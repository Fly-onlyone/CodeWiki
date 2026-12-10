//! Scans of C# namespaces.

use super::*;

#[test]
fn the_parts_of_many_partial_types_are_one_symbol_each() {
    let mut files: Vec<(String, String)> = Vec::new();
    for i in 0..60 {
        files.push((
                format!("src/T{i:02}.a.cs"),
                format!("namespace Acme;\n\npublic partial class T{i:02} : IBase\n{{\n    public int A() => 1;\n}}\n"),
            ));
        files.push((
                format!("src/T{i:02}.b.cs"),
                format!("namespace Acme;\n\n/// <summary>Type {i}.</summary>\n[Serializable]\npublic partial class T{i:02}\n{{\n    public int B() => 2;\n}}\n"),
            ));
        files.push((
                format!("src/T{i:02}.c.cs"),
                format!("namespace Acme;\n\n[Obsolete]\npublic partial class T{i:02}\n{{\n    public int C() => 3;\n}}\n"),
            ));
    }
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let facts = scan_files(&files);
    for i in 0..60 {
        let name = format!("Acme::T{i:02}");
        let parts: Vec<&Symbol> = facts
            .symbols
            .iter()
            .filter(|s| s.qualified == name)
            .collect();
        assert_eq!(parts.len(), 1, "{name}");
        assert_eq!(parts[0].file, format!("src/T{i:02}.b.cs"));
        assert_eq!(parts[0].doc, format!("Type {i}."));
        assert_eq!(parts[0].attrs, ["Serializable", "Obsolete"]);
        for method in ["A", "B", "C"] {
            assert_eq!(
                kind_of(&facts, &format!("{name}::{method}")),
                Some(SymbolKind::Method)
            );
        }
    }
}

#[test]
fn scans_csharp_namespaces() {
    let facts = scans_csharp_namespaces_facts();
    scans_csharp_namespaces_symbols(&facts);
    scans_csharp_namespaces_edges(&facts);
    scans_csharp_namespaces_external_uses(&facts);
}

/// The scan of the files of `scans_csharp_namespaces`.
fn scans_csharp_namespaces_facts() -> RepoFacts {
    let facts = scan_files(&[
        (
            "src/Text/Words.cs",
            "using System;
using Microsoft.Win32;

namespace Acme.Text;

/// <summary>Word helpers.</summary>
public static class Words
{
    public static string Shout(string s) => s.ToUpperInvariant();
}
",
        ),
        (
            "src/Text/Named.cs",
            "namespace Acme.Text;

public interface INamed
{
    string Name();
}
",
        ),
        (
            "src/Text/Label.cs",
            "namespace Acme.Text;

public partial class Label : INamed
{
    public string Name() => Words.Shout(\"x\");
}
",
        ),
        (
            "src/Text/Label.Extra.cs",
            "namespace Acme.Text;

/// <summary>A label.</summary>
[Serializable]
public partial class Label
{
    public string Extra() => Name();
}
",
        ),
        (
            "src/App/Settings.cs",
            "namespace Acme.App;

public class Settings
{
    public int Level => 1;
}
",
        ),
        (
            "src/App/Sub/Deep.cs",
            "using Acme.Text;
using static Acme.Text.Words;
using Microsoft.Extensions.Logging;
using Serilog.Sinks.File;
using Alias = Newtonsoft.Json.JsonConvert;

namespace Acme.App.Sub;

public class Deep : Settings
{
    public string Run(Label label)
    {
        var s = new Settings();
        label.Extra();
        return Shout(label.Name()) + label.ToString() + Name();
    }

    public string Name() => \"deep\";

    public override string ToString() => \"d\";
}
",
        ),
        (
            "src/App/Globals.cs",
            "global using Acme.Text;
global using Xunit;
",
        ),
        (
            "src/App/Other.cs",
            "namespace Acme.App;

public class Other
{
    public string Go() => Words.Shout(\"y\");
}
",
        ),
    ]);
    facts
}

/// A part of the checks of `scans_csharp_namespaces`.
fn scans_csharp_namespaces_symbols(facts: &RepoFacts) {
    assert!(facts.files_with_errors.is_empty());

    assert_eq!(kind_of(facts, "Acme::Text"), Some(SymbolKind::Module));
    assert_eq!(kind_of(facts, "Acme::Text::Label"), Some(SymbolKind::Class));
    assert_eq!(
        kind_of(facts, "Acme::Text::INamed"),
        Some(SymbolKind::Interface)
    );
    assert_eq!(
        kind_of(facts, "Acme::Text::Words::Shout"),
        Some(SymbolKind::Method)
    );
    // The parts of a partial type are one symbol, which keeps what any
    // part says about it.
    let labels: Vec<&Symbol> = facts
        .symbols
        .iter()
        .filter(|s| s.qualified == "Acme::Text::Label")
        .collect();
    assert_eq!(labels.len(), 1);
    assert_eq!(labels[0].file, "src/Text/Label.Extra.cs");
    assert_eq!(labels[0].doc, "A label.");
    assert_eq!(labels[0].attrs, ["Serializable"]);
    assert_eq!(
        kind_of(facts, "Acme::Text::Label::Extra"),
        Some(SymbolKind::Method)
    );
}

/// A part of the checks of `scans_csharp_namespaces`.
fn scans_csharp_namespaces_edges(facts: &RepoFacts) {
    let edge = |src: &str, dst: &str, kind| edge_of(facts, src, dst, kind);
    // A class of the same namespace needs no using.
    assert_eq!(
        edge(
            "Acme::Text::Label::Name",
            "Acme::Text::Words::Shout",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "Acme::Text::Label",
            "Acme::Text::INamed",
            EdgeKind::Implements
        ),
        Some(Confidence::High)
    );
    // A member of the other part, through `this`.
    assert!(
        edge(
            "Acme::Text::Label::Extra",
            "Acme::Text::Label::Name",
            EdgeKind::Calls
        )
        .is_some()
    );
    // The namespaces around one's own are visible without a using.
    assert_eq!(
        edge(
            "Acme::App::Sub::Deep",
            "Acme::App::Settings",
            EdgeKind::Implements
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "Acme::App::Sub::Deep::Run",
            "Acme::App::Settings",
            EdgeKind::References
        ),
        Some(Confidence::High)
    );
    // `using static` and a bare call.
    assert_eq!(
        edge(
            "Acme::App::Sub::Deep::Run",
            "Acme::Text::Words::Shout",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "Acme::App::Sub::Deep::Run",
            "Acme::App::Sub::Deep::Name",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // `label.ToString()` is the object's own, not `Deep.ToString`.
    assert!(
        !facts
            .edges
            .iter()
            .any(|e| e.dst == "Acme::App::Sub::Deep::ToString" && e.kind == EdgeKind::Calls)
    );
    // A `global using` reaches the other namespaces.
    assert_eq!(
        edge(
            "Acme::App::Other::Go",
            "Acme::Text::Words::Shout",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert!(
        edge(
            "file:src/App/Sub/Deep.cs",
            "file:src/Text/Label.cs",
            EdgeKind::Imports
        )
        .is_some()
            || edge(
                "file:src/App/Sub/Deep.cs",
                "file:src/Text/Words.cs",
                EdgeKind::Imports
            )
            .is_some()
    );
}

/// A part of the checks of `scans_csharp_namespaces`.
fn scans_csharp_namespaces_external_uses(facts: &RepoFacts) {
    // `System` and `Microsoft.Win32` are the platform; the rest of
    // `Microsoft` is a package.
    let uses: Vec<(&str, &str, Vec<&str>)> = facts
        .external_uses
        .iter()
        .map(|u| {
            (
                u.file.as_str(),
                u.krate.as_str(),
                u.names.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        uses,
        vec![
            ("src/App/Globals.cs", "Xunit", vec!["*"]),
            (
                "src/App/Sub/Deep.cs",
                "Microsoft.Extensions.Logging",
                vec!["*"]
            ),
            (
                "src/App/Sub/Deep.cs",
                "Newtonsoft.Json",
                vec!["JsonConvert"]
            ),
            ("src/App/Sub/Deep.cs", "Serilog.Sinks", vec!["File.*"]),
        ]
    );
}
