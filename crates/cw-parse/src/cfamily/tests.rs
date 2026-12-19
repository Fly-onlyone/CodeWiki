use super::*;

#[test]
fn tells_cpp_headers_by_what_only_cpp_has() {
    for text in [
        "class Foo {};\n",
        "namespace a { int f(); }\n",
        "template <typename T> T id(T x);\n",
        "#include <vector>\nint x;\n",
        "struct S {\npublic:\n  int a;\n};\n",
        "auto f() noexcept -> int;\n",
        "std::string name();\n",
    ] {
        assert!(looks_cpp(text), "{text}");
    }
    for text in [
        "#ifndef X_H\n#define X_H\n#include <stdio.h>\n#include <sys/types.h>\nint f(int class_id);\n#endif\n",
        // The block C++ callers see is not C++ in a C header.
        "#ifdef __cplusplus\nextern \"C\" {\nnamespace n { class A; }\n#endif\nint f(void);\n#ifdef __cplusplus\n}\n#endif\n",
        "/* a class of its own, a namespace of names */\nint f(void); // template\n",
        "const char *s = \"std::vector class\";\n",
    ] {
        assert!(!looks_cpp(text), "{text}");
    }
    // Outside the guard it is C++ again.
    assert!(looks_cpp(
        "#ifdef __cplusplus\nnamespace a {}\n#endif\nclass B {};\n"
    ));
}

fn plan(files: &[(&str, &str)]) -> CPlan {
    let mut paths: Vec<String> = files.iter().map(|(p, _)| p.to_string()).collect();
    paths.sort();
    let texts: HashMap<String, String> = files
        .iter()
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .collect();
    CPlan::build(&paths, &|p| texts.get(p).cloned()).unwrap()
}

#[test]
fn decides_the_language_of_a_dot_h() {
    let p = plan(&[
        ("c/a.h", "int a(void);\n"),
        ("c/a.c", ""),
        ("c/lonely.h", "int l(void);\n"),
        ("cpp/b.h", "int b(void);\n"),
        ("cpp/b.cpp", ""),
        ("cpp/other.h", "int o(void);\n"),
        ("cpp/other2.cpp", ""),
        ("mixed/m.h", "int m(void);\n"),
        ("mixed/m.c", ""),
        ("mixed/m2.cpp", ""),
        ("mixed/own.h", "class X {};\n"),
        ("x/up.hpp", ""),
    ]);
    let language = |path: &str| p.language[path];
    assert_eq!(language("c/a.h"), Language::C);
    assert_eq!(language("c/lonely.h"), Language::C);
    // The source of its name is C++.
    assert_eq!(language("cpp/b.h"), Language::Cpp);
    // A folder with C++ sources and no C.
    assert_eq!(language("cpp/other.h"), Language::Cpp);
    // A folder of both: the source of its name decides, else C.
    assert_eq!(language("mixed/m.h"), Language::C);
    // Its own text decides first.
    assert_eq!(language("mixed/own.h"), Language::Cpp);
    assert_eq!(language("x/up.hpp"), Language::Cpp);
}

#[test]
fn pairs_a_header_with_its_source_into_one_module() {
    let p = plan(&[
        ("src/net/socket.h", ""),
        ("src/net/socket.c", ""),
        ("src/net/other.c", ""),
        ("include/proj/util.h", ""),
        ("src/util.cpp", ""),
        ("src/dup.c", ""),
        ("tools/dup.c", ""),
        ("lib/a/x.h", ""),
        ("lib/b/x.h", ""),
    ]);
    let m = |path: &str| p.module[path].as_str();
    assert_eq!(m("src/net/socket.h"), "net::socket");
    assert_eq!(m("src/net/socket.c"), "net::socket");
    assert_eq!(m("src/net/other.c"), "net::other");
    // Each the only one of its name, in different folders.
    assert_eq!(m("include/proj/util.h"), "proj::util");
    assert_eq!(m("src/util.cpp"), "proj::util");
    // Two sources of one name with no header: modules of their own,
    // named in full.
    assert_ne!(m("src/dup.c"), m("tools/dup.c"));
    assert_eq!(m("lib/a/x.h"), "a::x");
    assert_eq!(m("lib/b/x.h"), "b::x");
}

#[test]
fn resolves_includes_to_files_libraries_and_the_platform() {
    let p = plan(&[
        (
            "CMakeLists.txt",
            "find_package(fmt REQUIRED)\nfind_package(Boost 1.80)\nadd_library(core src/core.c)\ntarget_include_directories(core PUBLIC include)\n",
        ),
        ("vcpkg.json", "{\"dependencies\": [\"zlib\"]}"),
        ("include/core/api.h", ""),
        ("src/core.c", ""),
        ("src/local.h", ""),
        ("third_party/png/png.h", ""),
        ("third_party/png/png.c", ""),
    ]);
    let dirs = p.include_dirs("src/core.c");
    let inc = |spec: &str, quoted: bool| p.include("src/core.c", &dirs, spec, quoted);
    assert_eq!(inc("local.h", true), Include::Repo(vec!["local".into()]));
    assert_eq!(
        inc("core/api.h", false),
        Include::Repo(vec!["core".into(), "api".into()])
    );
    assert_eq!(
        inc("fmt/core.h", false),
        Include::Library {
            package: "fmt".into(),
            name: "core.h".into()
        }
    );
    assert_eq!(
        inc("boost/asio.hpp", false),
        Include::Library {
            package: "Boost".into(),
            name: "asio.hpp".into()
        }
    );
    assert_eq!(
        inc("zlib.h", false),
        Include::Library {
            package: "zlib".into(),
            name: String::new()
        }
    );
    // Into a vendored tree: the folder names the library.
    assert_eq!(
        inc("png/png.h", false),
        Include::Library {
            package: "png".into(),
            name: "png/png.h".into()
        }
    );
    // The platform and what nothing declares are not named.
    assert_eq!(inc("stdio.h", false), Include::Unknown);
    assert_eq!(inc("vector", false), Include::Unknown);
    assert_eq!(inc("sys/types.h", false), Include::Unknown);
    assert_eq!(inc("curl/curl.h", false), Include::Unknown);
    assert_eq!(inc("missing.h", true), Include::Unknown);
    assert!(p.vendored.contains("third_party/png/png.h"));
    assert!(!p.module.contains_key("third_party/png/png.h"));
}

#[test]
fn a_repository_of_only_vendored_code_is_parsed() {
    let p = plan(&[("third_party/x/a.c", ""), ("third_party/x/a.h", "")]);
    assert!(p.vendored.is_empty());
    assert!(p.module.contains_key("third_party/x/a.c"));
}

/// Parse `files` as the scan does, then put their symbols together.
fn merged(files: &[(String, String)]) -> Vec<Symbol> {
    let p = {
        let paths: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
        let texts: HashMap<&str, &str> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        CPlan::build(&paths, &|path| texts.get(path).map(|t| t.to_string())).unwrap()
    };
    let mut parsed: Vec<(String, ParsedFile)> = files
        .iter()
        .map(|(path, text)| {
            let dirs = p.include_dirs(path);
            let include = |spec: &str, quoted: bool| p.include(path, &dirs, spec, quoted);
            let input = crate::c::CInput {
                module: &p.module[path],
                cpp: p.language[path] == Language::Cpp,
                include: &include,
            };
            (path.clone(), crate::c::parse_c(path, text, &input).unwrap())
        })
        .collect();
    merge(&mut parsed, &p)
}

/// `count` headers that declare a function each, an umbrella header that
/// includes them all, and a source for each function that includes the
/// umbrella and defines it.
fn umbrella_files(count: usize) -> Vec<(String, String)> {
    let mut all = String::from("#ifndef ALL_H\n#define ALL_H\n");
    let mut files = Vec::new();
    for i in 0..count {
        all.push_str(&format!("#include \"h{i}.h\"\n"));
        files.push((format!("include/h{i}.h"), format!("int f{i}(int x);\n")));
        files.push((
            format!("src/s{i}.c"),
            format!("#include \"../include/all.h\"\n\nint f{i}(int x) {{\n    return x;\n}}\n"),
        ));
    }
    all.push_str("#endif\n");
    files.push(("include/all.h".to_string(), all));
    files
}

#[test]
fn definitions_behind_an_umbrella_header_follow_a_few_includes_each() {
    for count in [500, 1_000] {
        REACH_STEPS.with(|n| n.set(0));
        let symbols = merged(&umbrella_files(count));
        for i in [0, count / 2, count - 1] {
            let found: Vec<&Symbol> = symbols
                .iter()
                .filter(|s| s.name == format!("f{i}"))
                .collect();
            // The definition joined the declaration of its header.
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].qualified, format!("h{i}::f{i}"));
            assert!(found[0].attrs.contains(&format!("{IMPL_ATTR}src/s{i}.c")));
        }
        // Listing what each source sees lists every header for each.
        let steps = REACH_STEPS.with(std::cell::Cell::get);
        assert!(
            steps <= 10 * count,
            "{steps} includes followed for {count} sources"
        );
    }
}

/// The modules reachable from `from` through includes, three levels deep,
/// listed: what `within_three` answers for.
fn reach(includes: &HashMap<String, HashSet<String>>, from: &str) -> HashSet<String> {
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(from.to_string());
    let mut frontier = vec![from.to_string()];
    for _ in 0..3 {
        let mut next = Vec::new();
        for module in frontier {
            for included in includes.get(&module).into_iter().flatten() {
                if seen.insert(included.clone()) {
                    next.push(included.clone());
                }
            }
        }
        frontier = next;
    }
    seen
}

#[test]
fn a_module_is_within_three_includes_exactly_when_the_walk_lists_it() {
    // Chains, cycles, a hub and modules that include nothing.
    let mut includes: HashMap<String, HashSet<String>> = HashMap::new();
    let modules: Vec<String> = (0..24).map(|i| format!("m{i}")).collect();
    for i in 0..20 {
        let list = includes.entry(modules[i].clone()).or_default();
        for j in [(i * 7 + 3) % 24, (i * 5 + 1) % 24, (i + 1) % 24] {
            if (i + j) % 3 != 0 {
                list.insert(modules[j].clone());
            }
        }
    }
    includes
        .entry("m5".to_string())
        .or_default()
        .extend(modules.iter().take(12).cloned());
    let mut included_by: HashMap<&str, HashSet<&str>> = HashMap::new();
    for (module, list) in &includes {
        for included in list {
            included_by
                .entry(included.as_str())
                .or_default()
                .insert(module.as_str());
        }
    }
    let mut near = 0;
    for from in &modules {
        let seen = reach(&includes, from);
        for to in &modules {
            let within = within_three(&includes, &included_by, from, to);
            assert_eq!(within, seen.contains(to), "{from} -> {to}");
            near += usize::from(within);
        }
    }
    assert!(near > 100 && near < 24 * 24, "{near}");
}
