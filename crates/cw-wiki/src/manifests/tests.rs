use super::*;
use crate::plan::Repo;

fn packages(lock: &str) -> Packages {
    Packages::read(&|path| (path == "Cargo.lock").then(|| lock.to_string()))
}

#[test]
fn picks_the_locked_version_a_requirement_accepts() {
    let lock = "[[package]]\nname = \"windows-sys\"\nversion = \"0.52.0\"\n\n[[package]]\nname = \"windows-sys\"\nversion = \"0.61.2\"\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.230\"\n\n[[package]]\nname = \"rand\"\nversion = \"0.8.5\"\n\n[[package]]\nname = \"rand\"\nversion = \"0.9.2\"\n";
    let p = packages(lock);
    assert_eq!(p.locked("windows_sys", "0.61"), Some("0.61.2"));
    assert_eq!(p.locked("windows_sys", "0.52.0"), Some("0.52.0"));
    // A newer patch of the version asked for.
    assert_eq!(p.locked("serde", "1.0.229"), Some("1.0.230"));
    assert_eq!(p.locked("serde", "^1"), Some("1.0.230"));
    // The one version there is, whatever the requirement says.
    assert_eq!(p.locked("serde", ">=1, <3"), Some("1.0.230"));
    // Two versions and a requirement that names neither: not known.
    assert_eq!(p.locked("rand", ">=0.8"), None);
    assert_eq!(p.locked("rand", "0.7"), None);
    assert_eq!(p.locked("missing", "1"), None);
    assert_eq!(p.published("windows_sys"), "windows-sys");
    assert_eq!(p.published("unknown_crate"), "unknown_crate");
}

/// Knows `axum` at the version the lock file holds, and nothing else.
struct OnlyAxum;

impl PackageInfo for OnlyAxum {
    fn describe(&self, language: Language, package: &str, version: Option<&str>) -> Option<String> {
        (language == Language::Rust && package == "axum" && version == Some("0.8.9"))
            .then(|| "Web framework".to_string())
    }
}

#[test]
fn a_description_found_once_is_kept_in_the_vault() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\n[dependencies]\naxum = { version = \"0.8\", features = [\"macros\"] }\n[dev-dependencies]\ntempfile = \"3\"\n",
    );
    write(
        "Cargo.lock",
        "[[package]]\nname = \"axum\"\nversion = \"0.8.9\"\n",
    );
    write("src/lib.rs", "use axum::Router;\nuse tempfile::tempdir;\n");
    let facts = cw_parse::scan_repo(root).unwrap();
    let repo = Repo::at(root, &facts, &[]);

    assert_eq!(
        declared(&repo.units, &repo.packages, "axum"),
        [Declared {
            manifest: "Cargo.toml".into(),
            requirement: "0.8".into(),
            locked: "0.8.9".into(),
            features: vec!["macros".into()],
            default_features: true,
        }]
    );
    // A dependency of the tests is declared too, and not locked here.
    assert_eq!(
        declared(&repo.units, &repo.packages, "tempfile")[0].requirement,
        "3"
    );
    assert_eq!(
        declared(&repo.units, &repo.packages, "tempfile")[0].locked,
        ""
    );
    assert!(declared(&repo.units, &repo.packages, "serde").is_empty());

    let vault = root.join(cw_core::VAULT_DIR);
    let saved = saved_path(&vault);
    let wanted = ["axum", "tempfile"];
    let known = describe(
        &repo.units,
        &repo.packages,
        &repo.facts.external_uses,
        &vault,
        &wanted,
        &OnlyAxum,
    )
    .unwrap();
    assert_eq!(known.get("axum").map(String::as_str), Some("Web framework"));
    assert!(!known.contains_key("tempfile"));
    let text = std::fs::read_to_string(&saved).unwrap();
    assert!(
        text.contains("\"description\": \"Web framework\""),
        "{text}"
    );

    // A machine that knows nothing writes the same.
    let again = describe(
        &repo.units,
        &repo.packages,
        &repo.facts.external_uses,
        &vault,
        &wanted,
        &NoPackageInfo,
    )
    .unwrap();
    assert_eq!(again, known);
    assert_eq!(std::fs::read_to_string(&saved).unwrap(), text);

    // A package that is no integration any more leaves the file.
    let none = describe(
        &repo.units,
        &repo.packages,
        &repo.facts.external_uses,
        &vault,
        &[],
        &NoPackageInfo,
    )
    .unwrap();
    assert!(none.is_empty());
    assert!(!saved.exists());
}

#[test]
fn reads_requirements_of_other_languages() {
    let npm_text = "{\"dependencies\": {\"react\": \"^18.2.0\"}, \"devDependencies\": {\"vitest\": \"1.6.0\"}}";
    assert_eq!(npm(npm_text, "react").as_deref(), Some("^18.2.0"));
    assert_eq!(npm(npm_text, "vitest").as_deref(), Some("1.6.0"));
    assert_eq!(npm(npm_text, "vue"), None);

    let pom = "<dependencies>\n<dependency>\n<groupId>org.slf4j</groupId>\n<artifactId>slf4j-api</artifactId>\n<version>2.0.9</version>\n</dependency>\n<dependency>\n<groupId>org.junit.jupiter</groupId>\n<artifactId>junit-jupiter</artifactId>\n</dependency>\n</dependencies>";
    assert_eq!(maven(pom, "org.slf4j").as_deref(), Some("2.0.9"));
    // A version the parent manages is not written here.
    assert_eq!(maven(pom, "org.junit").as_deref(), Some(""));
    assert_eq!(maven(pom, "org.slf"), None);

    let build = "dependencies {\n    implementation 'org.slf4j:slf4j-api:2.0.9'\n    testImplementation(\"org.junit.jupiter:junit-jupiter\")\n}\n";
    assert_eq!(gradle(build, "org.slf4j").as_deref(), Some("2.0.9"));
    assert_eq!(gradle(build, "org.junit").as_deref(), Some(""));
    assert_eq!(gradle(build, "com.google"), None);

    let asked = |text: &str| python(text, "requests");
    let plain = |spec: &str| Some((spec.to_string(), Vec::new()));
    assert_eq!(asked("flask\nrequests==2.31.0\n"), plain("==2.31.0"));
    assert_eq!(
        asked("requests >= 2.0, < 3  # http\n"),
        plain(">= 2.0, < 3")
    );
    assert_eq!(
        asked("dependencies = [\"requests[security,socks]>=2.28\"]\n"),
        Some((
            ">=2.28".to_string(),
            vec!["security".into(), "socks".into()]
        ))
    );
    assert_eq!(asked("[packages]\nrequests = \"^2.31\"\n"), plain("^2.31"));
    // Named with no version, and not named at all.
    assert_eq!(asked("requests\n"), plain(""));
    assert_eq!(asked("# uses requests and more\n"), plain(""));
    assert_eq!(asked("requests-oauthlib==1.0\n"), None);
}

fn kotlin_unit(build: &str, catalog: Option<&str>) -> Unit {
    Unit {
        name: "app".into(),
        package: "app".into(),
        slug: "app".into(),
        dir: "app".into(),
        description: String::new(),
        deps: Vec::new(),
        has_lib: false,
        has_bin: false,
        language: Language::Kotlin,
        manifests: vec![Manifest {
            path: "app/build.gradle.kts".into(),
            text: build.into(),
        }],
        root: None,
        strip: 0,
        entries: Vec::new(),
        scripts: Vec::new(),
        tests: false,
        pm: None,
        lock: catalog.map(|text| Manifest {
            path: "gradle/libs.versions.toml".into(),
            text: text.into(),
        }),
    }
}

#[test]
fn reads_the_libraries_of_a_kotlin_build() {
    let build = "dependencies {
    implementation(\"org.jetbrains.kotlinx:kotlinx-coroutines-core:1.7.3\")
    implementation(\"io.ktor:ktor-client-core\")
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.ktor.client.cio)
    testImplementation(kotlin(\"test\"))
    testImplementation(libs.junit)
}
";
    // The Kotlin DSL writes the coordinates in a string, as Groovy does.
    assert_eq!(
        gradle(build, "kotlinx.coroutines").as_deref(),
        Some("1.7.3")
    );
    assert_eq!(gradle(build, "kotlinx.serialization"), None);
    assert_eq!(gradle(build, "io.ktor").as_deref(), Some(""));
    // Only the `kotlinx` libraries are named by their artifact.
    assert_eq!(gradle("implementation(\"a.b:kotlinx-x:1\")", "org.z"), None);

    let catalog = "[versions]
serialization = \"1.6.0\"
ktor = \"2.3.0\"

[libraries]
kotlinx-serialization-json = { module = \"org.jetbrains.kotlinx:kotlinx-serialization-json\", version.ref = \"serialization\" }
ktor-client-core = { module = \"io.ktor:ktor-client-core\", version.ref = \"ktor\" }
ktor-client-cio = { module = \"io.ktor:ktor-client-cio\", version.ref = \"ktor\" }
unused = \"com.unused:lib:9.9\"
junit = \"junit:junit:4.13.2\"
";
    let unit = kotlin_unit(build, Some(catalog));
    let asked = |package: &str| -> Vec<(String, String)> {
        other(&unit, package)
            .into_iter()
            .map(|d| (d.manifest, d.requirement))
            .collect()
    };
    let build_file = "app/build.gradle.kts".to_string();
    // In the string, and through the alias of the catalog.
    assert_eq!(
        asked("kotlinx.coroutines"),
        [(build_file.clone(), "1.7.3".to_string())]
    );
    assert_eq!(
        asked("kotlinx.serialization"),
        [(build_file.clone(), "1.6.0".to_string())]
    );
    assert_eq!(asked("junit"), [(build_file.clone(), "4.13.2".to_string())]);
    // `libs.ktor.client.cio` names `io.ktor`; the string names it too, and
    // the build file is listed once, with the version its text writes.
    assert_eq!(asked("io.ktor"), [(build_file, String::new())]);
    // A library of the catalog that no build file uses is not declared.
    assert!(asked("com.unused").is_empty());
    // Without the catalog the alias still names the library, and no
    // version is known.
    let bare = other(&kotlin_unit(build, None), "kotlinx.serialization");
    assert_eq!(bare.len(), 1);
    assert_eq!(bare[0].requirement, "");
    assert!(uses_accessor("api(libs.ktor.client)", "libs.ktor.client"));
    assert!(!uses_accessor(
        "api(libs.ktor.client.core)",
        "libs.ktor.client"
    ));
    assert!(!uses_accessor(
        "api(mylibs.ktor.client)",
        "libs.ktor.client"
    ));

    let pom = "<dependency><groupId>org.jetbrains.kotlinx</groupId><artifactId>kotlinx-coroutines-core</artifactId><version>1.7.3</version></dependency>";
    assert_eq!(maven(pom, "kotlinx.coroutines").as_deref(), Some("1.7.3"));
}

#[test]
fn reads_node_modules_of_a_workspace_package_and_of_pnpms_store() {
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "repo/packages/ui/node_modules/react/package.json",
        "{\"description\": \"The UI library\"}",
    );
    write(
        "repo/node_modules/.pnpm/node_modules/hoisted/package.json",
        "{\"description\": \"Hoisted by pnpm\"}",
    );
    write(
        "repo/node_modules/lodash/package.json",
        "{\"description\": \"Utilities\"}",
    );
    let machine = Machine::with_cargo_home(&dir.path().join("repo"), None);
    let ask = |package: &str, folders: &[&str]| {
        machine.describe_in(Language::TypeScript, package, None, folders)
    };
    // The package's own folder first, then the root, then pnpm's store.
    assert_eq!(
        ask("react", &["packages/ui"]).as_deref(),
        Some("The UI library")
    );
    assert_eq!(ask("react", &["packages/web"]), None);
    assert_eq!(
        ask("lodash", &["packages/ui"]).as_deref(),
        Some("Utilities")
    );
    assert_eq!(ask("hoisted", &[]).as_deref(), Some("Hoisted by pnpm"));
}

#[test]
fn reads_a_description_from_the_cargo_cache_and_node_modules() {
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let registry = "cargo/registry/src/index.crates.io-1949cf8c6b5b557f";
    write(
        &format!("{registry}/tree-sitter-0.24.7/Cargo.toml"),
        "[package]\nname = \"tree-sitter\"\ndescription = \"Rust bindings to the Tree-sitter parsing library\"\n",
    );
    write(
        &format!("{registry}/tree-sitter-0.25.1/Cargo.toml"),
        "[package]\nname = \"tree-sitter\"\ndescription = \"Newer bindings\"\n",
    );
    write(
        &format!("{registry}/tree-sitter-rust-0.24.0/Cargo.toml"),
        "[package]\nname = \"tree-sitter-rust\"\ndescription = \"Rust grammar\"\n",
    );
    write(
        "repo/node_modules/@scope/sdk/package.json",
        "{\"name\": \"@scope/sdk\", \"description\": \"Client for\\n the service\"}",
    );
    let machine =
        Machine::with_cargo_home(&dir.path().join("repo"), Some(&dir.path().join("cargo")));
    let rust = |version| machine.describe(Language::Rust, "tree-sitter", version);
    assert_eq!(
        rust(Some("0.24.7")).as_deref(),
        Some("Rust bindings to the Tree-sitter parsing library")
    );
    // With no lock file, the newest copy; `tree-sitter-rust` is another
    // package.
    assert_eq!(rust(None).as_deref(), Some("Newer bindings"));
    assert_eq!(rust(Some("9.9.9")), None);
    assert_eq!(
        machine
            .describe(Language::TypeScript, "@scope/sdk", None)
            .as_deref(),
        Some("Client for the service")
    );
    assert_eq!(machine.describe(Language::Python, "requests", None), None);
    // No cargo home at all.
    let bare = Machine::with_cargo_home(dir.path(), None);
    assert_eq!(bare.describe(Language::Rust, "tree-sitter", None), None);
}

fn csharp_unit(manifests: &[(&str, &str)], lock: Option<&str>) -> Unit {
    Unit {
        name: "core".into(),
        package: "Core".into(),
        slug: "core".into(),
        dir: "src/Core".into(),
        description: String::new(),
        deps: Vec::new(),
        has_lib: false,
        has_bin: false,
        language: Language::CSharp,
        manifests: manifests
            .iter()
            .map(|(path, text)| Manifest {
                path: path.to_string(),
                text: text.to_string(),
            })
            .collect(),
        root: None,
        strip: 0,
        entries: Vec::new(),
        scripts: Vec::new(),
        tests: false,
        pm: None,
        lock: lock.map(|text| Manifest {
            path: "src/Core/packages.lock.json".into(),
            text: text.into(),
        }),
    }
}

#[test]
fn reads_nuget_requirements_from_the_project_the_props_and_the_lock() {
    let project = r#"<Project Sdk="Microsoft.NET.Sdk">
  <ItemGroup>
    <PackageReference Include="Serilog" Version="4.2.0" />
    <PackageReference Include="Serilog.Sinks.File" />
    <PackageReference Include="Avalonia" />
    <PackageReference Include="xunit.v3">
      <Version>3.2.2</Version>
    </PackageReference>
  </ItemGroup>
</Project>"#;
    let central = r#"<Project><ItemGroup>
  <PackageVersion Include="Serilog.Sinks.File" Version="6.0.0" />
  <PackageVersion Include="Avalonia" Version="11.3.0" />
</ItemGroup></Project>"#;
    let lock = r#"{"version": 2, "dependencies": {"net10.0": {
  "Serilog.Sinks.File": {"type": "Direct", "requested": "[6.0.0, )", "resolved": "6.0.1"},
  "Avalonia": {"type": "Direct", "requested": "[11.3.0, )", "resolved": "11.3.2"}
}}}"#;
    let unit = csharp_unit(
        &[
            ("src/Core/Core.csproj", project),
            ("Directory.Packages.props", central),
        ],
        Some(lock),
    );
    let asked = |package: &str| -> Vec<(String, String, String)> {
        nuget(&unit, package)
            .into_iter()
            .map(|d| (d.manifest, d.requirement, d.locked))
            .collect()
    };
    let csproj = "src/Core/Core.csproj".to_string();
    // A version beside the reference; no lock entry for it.
    assert_eq!(
        asked("Serilog"),
        [(csproj.clone(), "4.2.0".into(), "".into())]
    );
    // A namespace root two segments long names the package that continues
    // it, and the central file gives the version the reference lacks.
    assert_eq!(
        asked("Serilog.Sinks"),
        [(csproj.clone(), "6.0.0".into(), "6.0.1".into())]
    );
    assert_eq!(
        asked("Avalonia.Controls"),
        [(csproj.clone(), "11.3.0".into(), "11.3.2".into())]
    );
    // The id and the namespace differ in case and in shape.
    assert_eq!(
        asked("Xunit"),
        [(csproj.clone(), "3.2.2".into(), "".into())]
    );
    assert!(asked("Newtonsoft.Json").is_empty());
    // The central file and the lock are no declarations of their own.
    assert!(
        nuget(&unit, "Avalonia")
            .iter()
            .all(|d| d.manifest == csproj)
    );
}

fn go_unit(go_mod: &str, go_sum: Option<&str>) -> Unit {
    Unit {
        name: "app".into(),
        package: "app".into(),
        slug: "app".into(),
        dir: String::new(),
        description: String::new(),
        deps: Vec::new(),
        has_lib: false,
        has_bin: false,
        language: Language::Go,
        manifests: vec![Manifest {
            path: "go.mod".into(),
            text: go_mod.into(),
        }],
        root: None,
        strip: 0,
        entries: Vec::new(),
        scripts: Vec::new(),
        tests: false,
        pm: None,
        lock: go_sum.map(|text| Manifest {
            path: "go.sum".into(),
            text: text.into(),
        }),
    }
}

#[test]
fn reads_go_requirements_from_the_go_mod_and_the_go_sum() {
    let unit = go_unit(
        "module example.com/app\n\nrequire (\n\tgithub.com/spf13/cobra v1.8.0\n\tgolang.org/x/sync v0.7.0 // indirect\n\tgithub.com/google/uuid v1.6.0\n\tgithub.com/local/lib v0.1.0\n)\n\nreplace github.com/google/uuid => github.com/fork/uuid v1.6.1\nreplace github.com/local/lib => ../lib\n",
        Some(
            "github.com/spf13/cobra v1.8.0 h1:a=\ngithub.com/spf13/cobra v1.8.0/go.mod h1:b=\ngithub.com/spf13/cobra v1.7.0 h1:c=\ngolang.org/x/sync v0.6.0 h1:d=\n",
        ),
    );
    let asked = |package: &str| -> Vec<(String, String, String)> {
        go(&unit, package)
            .into_iter()
            .map(|d| (d.manifest, d.requirement, d.locked))
            .collect()
    };
    assert_eq!(
        asked("github.com/spf13/cobra"),
        [("go.mod".into(), "v1.8.0".into(), "v1.8.0".into())]
    );
    // `// indirect` is said; go.sum holds another version than go.mod
    // asks for, and the newest of those stands.
    assert_eq!(
        asked("golang.org/x/sync"),
        [("go.mod".into(), "v0.7.0 (indirect)".into(), "v0.6.0".into())]
    );
    // A replace by another module, and by a folder of this machine.
    assert_eq!(
        asked("github.com/google/uuid"),
        [(
            "go.mod".into(),
            "v1.6.0, replaced by github.com/fork/uuid v1.6.1".into(),
            "".into()
        )]
    );
    assert_eq!(
        asked("github.com/local/lib"),
        [(
            "go.mod".into(),
            "v0.1.0, replaced by ../lib".into(),
            "".into()
        )]
    );
    assert!(asked("github.com/other/thing").is_empty());
    // Without a go.sum nothing is locked.
    let bare = go_unit("module x\nrequire a.com/b/c v1.0.0\n", None);
    assert_eq!(go(&bare, "a.com/b/c")[0].locked, "");
    // A package from outside has no description on a machine without one.
    let machine = Machine::with_cargo_home(Path::new("."), None);
    assert_eq!(
        machine.describe(Language::Go, "github.com/spf13/cobra", None),
        None
    );
}

#[test]
fn a_nuget_description_comes_from_the_unpacked_package() {
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "nuget/serilog.sinks.file/6.0.0/serilog.sinks.file.nuspec",
        "<package><metadata><id>Serilog.Sinks.File</id><description>Write log events\n  to files.</description></metadata></package>",
    );
    write(
        "nuget/serilog.sinks.file/5.0.0/serilog.sinks.file.nuspec",
        "<package><metadata><description>Old.</description></metadata></package>",
    );
    write(
        "nuget/avalonia/11.3.2/avalonia.nuspec",
        "<package><metadata><description>Cross-platform UI.</description></metadata></package>",
    );
    let machine =
        Machine::with_cargo_home(dir.path(), None).with_nuget(Some(dir.path().join("nuget")));
    let describe = |package, version| machine.describe(Language::CSharp, package, version);
    assert_eq!(
        describe("Serilog.Sinks", Some("6.0.0")).as_deref(),
        Some("Write log events to files.")
    );
    // The locked version, else the newest unpacked.
    assert_eq!(
        describe("Serilog.Sinks", Some("5.0.0")).as_deref(),
        Some("Old.")
    );
    assert_eq!(
        describe("Serilog.Sinks", None).as_deref(),
        Some("Write log events to files.")
    );
    assert_eq!(
        describe("Avalonia", None).as_deref(),
        Some("Cross-platform UI.")
    );
    assert_eq!(describe("Newtonsoft.Json", None), None);
    // A machine with no NuGet folder knows nothing.
    let bare = Machine::with_cargo_home(dir.path(), None).with_nuget(None);
    assert_eq!(bare.describe(Language::CSharp, "Avalonia", None), None);
}

fn c_unit(manifests: &[(&str, &str)], lock: Option<&str>) -> Unit {
    Unit {
        name: "core".into(),
        package: "core".into(),
        slug: "core".into(),
        dir: String::new(),
        description: String::new(),
        deps: Vec::new(),
        has_lib: true,
        has_bin: false,
        language: Language::Cpp,
        manifests: manifests
            .iter()
            .map(|(path, text)| Manifest {
                path: (*path).into(),
                text: (*text).into(),
            })
            .collect(),
        root: None,
        strip: 0,
        entries: Vec::new(),
        scripts: Vec::new(),
        tests: false,
        pm: None,
        lock: lock.map(|text| Manifest {
            path: "conan.lock".into(),
            text: text.into(),
        }),
    }
}

#[test]
fn reads_c_requirements_from_cmake_vcpkg_and_conan() {
    let unit = c_unit(
        &[
            (
                "CMakeLists.txt",
                "find_package(fmt 10.1 REQUIRED)\nfind_package(Boost 1.80 COMPONENTS system)\nfind_package(Threads)\nFetchContent_Declare(googletest GIT_REPOSITORY https://x/googletest.git GIT_TAG v1.14.0)\n",
            ),
            (
                "vcpkg.json",
                "{\"builtin-baseline\": \"0123456789abcdef\", \"dependencies\": [\"fmt\", {\"name\": \"boost-asio\", \"version>=\": \"1.80.0\"}, \"zlib\"], \"overrides\": [{\"name\": \"fmt\", \"version\": \"10.1.1\"}]}",
            ),
            ("conanfile.txt", "[requires]\nfmt/10.1.0\nspdlog/1.12.0\n"),
        ],
        Some("{\"requires\": [\"fmt/10.1.0#aa%1\", \"spdlog/1.12.0#bb%2\"]}"),
    );
    let asked = |package: &str| -> Vec<(String, String, String)> {
        other(&unit, package)
            .into_iter()
            .map(|d| (d.manifest, d.requirement, d.locked))
            .collect()
    };
    let row = |m: &str, r: &str, l: &str| (m.to_string(), r.to_string(), l.to_string());
    // The version CMake asks, vcpkg's override, and Conan's pin.
    assert_eq!(
        asked("fmt"),
        [
            row("CMakeLists.txt", "10.1", ""),
            row("vcpkg.json", "", "10.1.1"),
            row("conanfile.txt", "10.1.0", "10.1.0"),
        ]
    );
    // A library of a family: CMake's `Boost` and vcpkg's `boost-asio`.
    assert_eq!(
        asked("Boost"),
        [
            row("CMakeLists.txt", "1.80", ""),
            row("vcpkg.json", ">=1.80.0", ""),
        ]
    );
    // No version written: vcpkg's baseline says which registry state.
    assert_eq!(asked("zlib"), [row("vcpkg.json", "baseline 01234567", "")]);
    assert_eq!(asked("Threads"), [row("CMakeLists.txt", "", "")]);
    assert_eq!(asked("googletest"), [row("CMakeLists.txt", "v1.14.0", "")]);
    assert_eq!(asked("spdlog"), [row("conanfile.txt", "1.12.0", "1.12.0")]);
    assert!(asked("openssl").is_empty());
    // `conanfile.py` states its requirements in the class.
    let python = c_unit(
        &[(
            "conanfile.py",
            "class P(ConanFile):\n    requires = \"zlib/1.3.1\"\n    def requirements(self):\n        self.requires(\"fmt/10.2.0\")\n",
        )],
        None,
    );
    assert_eq!(other(&python, "fmt")[0].requirement, "10.2.0");
    assert_eq!(other(&python, "zlib")[0].requirement, "1.3.1");
}
