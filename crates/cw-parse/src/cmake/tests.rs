use super::*;

fn read(files: &[(&str, &str)]) -> Cmake {
    let mut paths: Vec<String> = files.iter().map(|(p, _)| p.to_string()).collect();
    paths.sort();
    let texts: HashMap<String, String> = files
        .iter()
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .collect();
    read_cmake(&paths, &|p| texts.get(p).cloned())
}

#[test]
fn splits_commands_and_skips_comments() {
    let found = commands(
        "# a comment\nadd_library(core STATIC # trailing\n  a.c \"b c.c\" [[raw]])\n#[[ block\nadd_library(no) ]]\nIF(X AND (Y OR Z))\nendif()\n",
    );
    let names: Vec<&str> = found.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["add_library", "if", "endif"]);
    assert_eq!(
        found[0].args,
        ["core", "STATIC", "a.c", "\u{1}b c.c", "\u{1}raw"]
    );
}

#[test]
fn reads_targets_sources_through_variables_and_links() {
    let cmake = read(&[
        (
            "CMakeLists.txt",
            "cmake_minimum_required(VERSION 3.20)\nproject(demo VERSION 1.2)\nset(CORE_SRC src/core.c src/util.c)\nlist(APPEND CORE_SRC src/extra.c)\nadd_library(core ${CORE_SRC})\ntarget_include_directories(core PUBLIC include ${CMAKE_CURRENT_SOURCE_DIR}/src)\nadd_executable(demo_app main.c)\ntarget_link_libraries(demo_app PRIVATE core m)\n",
        ),
        ("main.c", ""),
        ("src/core.c", ""),
        ("src/util.c", ""),
        ("src/extra.c", ""),
        ("src/ghost.c", ""),
    ]);
    let core = cmake.targets.iter().find(|t| t.name == "core").unwrap();
    assert_eq!(core.kind, TargetKind::Library);
    assert_eq!(core.sources, ["src/core.c", "src/extra.c", "src/util.c"]);
    assert_eq!(core.include_dirs, ["include", "src"]);
    let app = cmake.targets.iter().find(|t| t.name == "demo_app").unwrap();
    assert_eq!(app.kind, TargetKind::Executable);
    assert_eq!(app.sources, ["main.c"]);
    assert_eq!(app.links, ["core", "m"]);
    // The executable sees the library's include directories.
    assert_eq!(cmake.include_dirs("main.c"), ["include", "src"]);
}

#[test]
fn follows_subdirectories_and_globs() {
    let cmake = read(&[
        (
            "CMakeLists.txt",
            "project(top)\nadd_subdirectory(lib)\nadd_subdirectory(app)\n",
        ),
        (
            "lib/CMakeLists.txt",
            "file(GLOB LIB_SRC CONFIGURE_DEPENDS ${CMAKE_CURRENT_SOURCE_DIR}/*.cpp)\nadd_library(net ${LIB_SRC})\ntarget_sources(net PRIVATE extra/more.cpp)\ninclude_directories(${PROJECT_SOURCE_DIR}/lib/inc)\n",
        ),
        ("lib/a.cpp", ""),
        ("lib/b.cpp", ""),
        ("lib/deep/c.cpp", ""),
        ("lib/extra/more.cpp", ""),
        ("lib/a.hpp", ""),
        (
            "app/CMakeLists.txt",
            "add_executable(app main.cpp)\ntarget_link_libraries(app net)\nadd_test(NAME smoke COMMAND app --quick)\nadd_test(plain app)\n",
        ),
        ("app/main.cpp", ""),
    ]);
    let net = cmake.targets.iter().find(|t| t.name == "net").unwrap();
    assert_eq!(
        net.sources,
        ["lib/a.cpp", "lib/b.cpp", "lib/extra/more.cpp"]
    );
    assert_eq!(net.dir, "lib");
    assert_eq!(net.file, "lib/CMakeLists.txt");
    assert_eq!(
        cmake.dir_includes,
        [("lib".to_string(), vec!["lib/inc".to_string()])]
    );
    let names: Vec<(&str, Option<&str>)> = cmake
        .tests
        .iter()
        .map(|t| (t.name.as_str(), t.target.as_deref()))
        .collect();
    assert_eq!(names, [("smoke", Some("app")), ("plain", Some("app"))]);
    // A header with no listing falls to the target of its folder; a
    // header beside a listed source pairs with it.
    assert_eq!(cmake.target_of("lib/a.hpp").unwrap().name, "net");
    assert_eq!(cmake.target_of("lib/deep/x.hpp").unwrap().name, "net");
    assert!(cmake.target_of("tools/x.c").is_none());
}

#[test]
fn exports_with_parent_scope_and_skips_what_it_cannot_read() {
    let cmake = read(&[
        (
            "CMakeLists.txt",
            "add_subdirectory(src)\nadd_executable(tool ${SRC_LIST} $<TARGET_OBJECTS:x> ${UNKNOWN}/y.c)\nfunction(helper)\nadd_library(hidden a.c)\nendfunction()\nif(WIN32)\nadd_library(win win.c)\nelse()\nadd_library(posix posix.c)\nendif()\n",
        ),
        (
            "src/CMakeLists.txt",
            "set(SRC_LIST src/a.c src/b.c PARENT_SCOPE)\n",
        ),
        ("src/a.c", ""),
        ("src/b.c", ""),
        ("win.c", ""),
        ("posix.c", ""),
        ("a.c", ""),
    ]);
    let names: Vec<&str> = cmake.targets.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["tool", "win", "posix"]);
    assert_eq!(cmake.targets[0].sources, ["src/a.c", "src/b.c"]);
}

#[test]
fn reads_packages_and_registered_tests() {
    let cmake = read(&[
        (
            "CMakeLists.txt",
            "find_package(Boost 1.74 REQUIRED COMPONENTS system)\nfind_package(Threads)\nFetchContent_Declare(googletest GIT_REPOSITORY https://x/googletest.git GIT_TAG v1.14.0)\nCPMAddPackage(\"gh:fmtlib/fmt#10.1.1\")\nadd_executable(unit_tests t.cpp)\ngtest_discover_tests(unit_tests)\nadd_library(alias_real r.cpp)\nadd_library(ns::real ALIAS alias_real)\nadd_executable(user u.cpp)\ntarget_link_libraries(user ns::real)\n",
        ),
        ("t.cpp", ""),
        ("r.cpp", ""),
        ("u.cpp", ""),
    ]);
    let packages: Vec<(&str, &str, PackageSource)> = cmake
        .packages
        .iter()
        .map(|p| (p.name.as_str(), p.version.as_str(), p.source))
        .collect();
    assert_eq!(
        packages,
        [
            ("Boost", "1.74", PackageSource::FindPackage),
            ("Threads", "", PackageSource::FindPackage),
            ("googletest", "v1.14.0", PackageSource::FetchContent),
            ("fmt", "10.1.1", PackageSource::FetchContent),
        ]
    );
    assert_eq!(
        cmake.tests,
        [Test {
            name: "unit_tests".into(),
            target: Some("unit_tests".into()),
            discovered: Some("gtest"),
        }]
    );
    let user = cmake.targets.iter().find(|t| t.name == "user").unwrap();
    assert_eq!(user.links, ["alias_real"]);
}
