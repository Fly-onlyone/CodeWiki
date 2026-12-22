use super::*;

#[test]
fn stubs_a_csharp_member_for_the_type_that_takes_it_on() {
    assert_eq!(csharp_override("string Name()"), "public string Name()");
    assert_eq!(
        csharp_override("public string Name()"),
        "public string Name()"
    );
    assert_eq!(
        csharp_override("protected abstract void Run(int a)"),
        "protected override void Run(int a)"
    );
    assert_eq!(
        csharp_override("public virtual Task<int> Load()"),
        "public override Task<int> Load()"
    );
    assert_eq!(build_role("src/App/App.Core.csproj"), "C# project");
    assert_eq!(
        build_role("Directory.Packages.props"),
        "central NuGet package versions"
    );
    assert_eq!(build_role("a/b/App.slnx"), "solution");
    assert_eq!(language_name(Language::CSharp), "C#");
    assert_eq!(unit_noun(Language::CSharp), "project");
    assert_eq!(language_name(Language::Go), "Go");
    assert_eq!(unit_noun(Language::Go), "module");
    assert_eq!(build_role("services/api/go.mod"), "Go module");
    assert_eq!(build_role("go.work"), "Go workspace");
    assert_eq!(language_name(Language::Kotlin), "Kotlin");
    assert_eq!(unit_noun(Language::Kotlin), "module");
    assert_eq!(build_role("app/build.gradle.kts"), "Gradle build");
    // A Kotlin name keeps its capital at the start of a list item.
    assert_eq!(lower_first("Kotlin module `app`."), "Kotlin module `app`.");
}

#[test]
fn a_kotlin_stub_repeats_the_type_parameters_of_its_supertype() {
    let parameters = |signature: &str, name: &str| kotlin_type_parameters(signature, name);
    assert_eq!(
        parameters("interface Codec<T> : Encoding<T>", "Codec"),
        ["T"]
    );
    assert_eq!(
        parameters(
            "interface Mapper<in T, out R : Comparable<R>> : Base<T>",
            "Mapper"
        ),
        ["T", "R"]
    );
    assert!(parameters("interface Named", "Named").is_empty());
    // The name's own generics, not a supertype's.
    assert!(parameters("interface Named : Base<T>", "Named").is_empty());
    assert_eq!(
        kotlin_override("abstract fun total(): Int"),
        "override fun total(): Int"
    );
    assert_eq!(
        kotlin_override("open suspend fun load(id: Int): Item?"),
        "override suspend fun load(id: Int): Item?"
    );
}

#[test]
fn formats_lists_and_labels() {
    assert_eq!(
        join_and(&["a".into(), "b".into(), "c".into()]),
        "a, b, and c"
    );
    assert_eq!(zone_label("01-Core"), "Core");
    assert_eq!(zone_label("cl-core"), "cl-core");
    assert_eq!(lower_first("Holds values."), "holds values.");
    assert_eq!(lower_first("HTTP server."), "HTTP server.");
    assert_eq!(lower_first("`code` first."), "`code` first.");
    assert_eq!(
        lower_first("CodeLore command line."),
        "CodeLore command line."
    );
    assert_eq!(
        lower_first("Obsidian vault model."),
        "Obsidian vault model."
    );
    assert_eq!(lower_first("A graph."), "A graph.");
}

#[test]
fn a_unit_sentence_keeps_the_name_of_its_language() {
    // The names that are no plain word keep their spelling.
    for text in [
        "C project `core` with 3 modules.",
        "C++ project `net` with 1 module.",
        "C# project `App` with 2 modules.",
        "Go module `ledger` with 5 packages.",
        "Go test module `ledger` with 1 package.",
    ] {
        assert_eq!(lower_first(text), text);
    }
    // An ordinary sentence that starts with the word still lowers it.
    assert_eq!(lower_first("Go to the store."), "go to the store.");
    assert_eq!(
        lower_first("Go modules are folders."),
        "go modules are folders."
    );
    assert_eq!(language_name(Language::C), "C");
    assert_eq!(language_name(Language::Cpp), "C++");
    assert_eq!(unit_noun(Language::Cpp), "project");
}

#[test]
fn stubs_a_cpp_member_for_the_class_that_takes_it_on() {
    assert_eq!(
        cpp_override("virtual double area() const = 0"),
        "double area() const override"
    );
    assert_eq!(
        cpp_override("virtual void run() override;"),
        "void run() override"
    );
    assert_eq!(
        cpp_override("int size() const"),
        "int size() const override"
    );
}

#[test]
fn the_functions_of_each_note_are_the_ones_a_pass_over_all_symbols_finds() {
    let dir = crate::plan::tests::sample_repo();
    let facts = cl_parse::scan_repo(dir.path()).unwrap();
    let repo = Repo::at(dir.path(), &facts, &[]);
    let plan = crate::plan::plan(&repo, &HashMap::new(), &Default::default());
    let registry = Registry::new();
    let ctx = RenderCtx::new(&repo, &plan, &registry, "sample");
    let mut found = 0;
    for note in &plan.notes {
        let scan: Vec<&str> = facts
            .symbols
            .iter()
            .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
            .filter(|s| plan.owner.get(&s.qualified) == Some(&note.id) && !repo.is_test(s))
            .map(|s| s.qualified.as_str())
            .collect();
        let cached: Vec<&str> = ctx
            .functions_of(&note.id)
            .iter()
            .map(|s| s.qualified.as_str())
            .collect();
        assert_eq!(cached, scan, "{}", note.id);
        found += scan.len();
    }
    assert!(found > 0);
    let entries: std::collections::HashSet<&str> = repo
        .units
        .list
        .iter()
        .flat_map(|u| u.entries.iter().map(|e| e.symbol.as_str()))
        .collect();
    assert_eq!(ctx.entry_points(), &entries);
}
