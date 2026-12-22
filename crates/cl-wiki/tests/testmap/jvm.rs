use super::*;

#[test]
fn maps_jvm_tests_and_the_command_that_runs_them() {
    let (dir, index) = jvm_fixture();
    let map = testmap::test_map(dir.path(), &index).unwrap();
    let found = |path: &str| {
        let file = map
            .test_files
            .iter()
            .find(|t| t.path == path)
            .unwrap_or_else(|| panic!("no tests in {path}"));
        assert_eq!(file.kind, TestKind::Integration, "{path}");
        (
            file.tests
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            file.command.as_str(),
        )
    };
    // Methods with a test annotation of any framework, in either language,
    // and a spec class; a helper is no test.
    assert_eq!(
        found("core/src/test/kotlin/com/acme/core/PricesTest.kt"),
        (
            vec![
                "PricesTest.totals_a_price",
                "PricesTest.totalsMany",
                "Inner.nested"
            ],
            // The nested class has tests too, which `PricesTest` alone misses.
            "./gradlew :core:test --tests \"com.acme.core.PricesTest*\""
        )
    );
    assert_eq!(
        found("core/src/test/java/com/acme/core/MoneyTest.java"),
        (
            vec!["MoneyTest.cents", "MoneyTest.repeated"],
            "./gradlew :core:test --tests \"com.acme.core.MoneyTest\""
        )
    );
    assert_eq!(
        found("core/src/test/kotlin/com/acme/core/CartSpec.kt"),
        (
            vec!["CartSpec"],
            "./gradlew :core:test --tests \"com.acme.core.CartSpec\""
        )
    );
    assert_eq!(
        found("app/src/test/kotlin/com/acme/app/AppTest.kt"),
        (
            vec!["AppTest.runs"],
            "./gradlew :app:test --tests \"com.acme.app.AppTest\""
        )
    );
    // A Kotlin Multiplatform source set names its task; the shared tests run
    // through `allTests`, which takes no filter.
    assert_eq!(
        found("kmp/src/commonTest/kotlin/com/acme/kmp/SharedTest.kt").1,
        "./gradlew :kmp:allTests"
    );
    assert_eq!(
        found("kmp/src/jvmTest/kotlin/com/acme/kmp/JvmOnlyTest.kt").1,
        "./gradlew :kmp:jvmTest --tests \"com.acme.kmp.JvmOnlyTest\""
    );
    // A nested build is run from its own folder, with `gradle` when it has no
    // wrapper; Maven is told the module with `-pl` below an aggregator, and
    // by `-f` when the build has no other module.
    assert_eq!(
        found("plain/lib/src/test/java/com/acme/plain/PlainTest.java").1,
        "gradle -p plain :lib:test --tests \"com.acme.plain.PlainTest\""
    );
    assert_eq!(
        found("single/src/test/java/com/acme/single/CalcTest.java").1,
        "mvn -f single/pom.xml test -Dtest=CalcTest"
    );
    assert_eq!(
        found("reactor/svc/src/test/java/com/acme/svc/SvcTest.java").1,
        "mvn -f reactor/pom.xml -pl svc test -Dtest=SvcTest"
    );
    // Nine test files of Kotlin and Java, and nine more of the wide module.
    assert_eq!(map.test_files.len(), 18);
    assert_eq!(map.tests_total, 22);
    assert!(map.untested.is_empty(), "{:?}", map.untested);
}

#[test]
fn lists_the_jvm_tests_a_change_can_break() {
    let (dir, index) = jvm_fixture();
    let commands = |changed: &[&str]| {
        let changed: Vec<String> = changed.iter().map(|c| c.to_string()).collect();
        testmap::impacted_tests(dir.path(), &index, &changed).unwrap()
    };

    // A Kotlin file reaches its Kotlin test, a Java file reaches the tests of
    // both languages; one command runs a module's tests.
    let kotlin = commands(&["core/src/main/kotlin/com/acme/core/Prices.kt"]);
    assert_eq!(
        kotlin
            .test_files
            .iter()
            .map(|t| (t.path.as_str(), t.distance))
            .collect::<Vec<_>>(),
        [("core/src/test/kotlin/com/acme/core/PricesTest.kt", 1)]
    );
    assert_eq!(
        kotlin.commands,
        ["./gradlew :core:test --tests \"com.acme.core.PricesTest*\""]
    );
    let java = commands(&["core/src/main/java/com/acme/core/Money.java"]);
    assert_eq!(
        java.test_files
            .iter()
            .map(|t| t.path.as_str())
            .collect::<Vec<_>>(),
        [
            "core/src/test/java/com/acme/core/MoneyTest.java",
            "core/src/test/kotlin/com/acme/core/PricesTest.kt"
        ]
    );
    assert_eq!(
        java.commands,
        [
            "./gradlew :core:test --tests \"com.acme.core.MoneyTest\" --tests \"com.acme.core.PricesTest*\""
        ]
    );
    // Two changes of one module are one run; modules are separate runs.
    let both = commands(&[
        "core/src/main/kotlin/com/acme/core/Prices.kt",
        "core/src/main/java/com/acme/core/Money.java",
        "core/src/main/kotlin/com/acme/core/Cart.kt",
    ]);
    assert_eq!(
        both.commands,
        [
            "./gradlew :core:test --tests \"com.acme.core.MoneyTest\" --tests \"com.acme.core.CartSpec\" --tests \"com.acme.core.PricesTest*\"",
            "./gradlew :app:test --tests \"com.acme.app.AppTest\"",
        ]
    );
    // A test in another module reaches the code it imports.
    let cart = commands(&["core/src/main/kotlin/com/acme/core/Cart.kt"]);
    assert_eq!(
        cart.test_files
            .iter()
            .map(|t| (t.path.as_str(), t.distance))
            .collect::<Vec<_>>(),
        [
            ("core/src/test/kotlin/com/acme/core/CartSpec.kt", 1),
            ("app/src/test/kotlin/com/acme/app/AppTest.kt", 2),
        ]
    );

    // More than eight test classes in a module: the module runs whole.
    let wide = commands(&["wide/src/main/java/com/acme/wide/Wide.java"]);
    assert_eq!(wide.test_files.len(), 9);
    assert_eq!(wide.commands, ["./gradlew :wide:test"]);

    // Kotlin Multiplatform: each source set has its task.
    let kmp = commands(&["kmp/src/commonMain/kotlin/com/acme/kmp/Shared.kt"]);
    assert_eq!(
        kmp.commands,
        [
            "./gradlew :kmp:allTests",
            "./gradlew :kmp:jvmTest --tests \"com.acme.kmp.JvmOnlyTest\"",
        ]
    );

    // Maven names the classes, one run for the module.
    let maven = commands(&["reactor/svc/src/main/java/com/acme/svc/Svc.java"]);
    assert_eq!(maven.tests_total, 2);
    assert_eq!(
        maven.commands,
        ["mvn -f reactor/pom.xml -pl svc test -Dtest=SvcTest"]
    );
    let single = commands(&[
        "single/src/main/java/com/acme/single/Calc.java",
        "plain/lib/src/main/java/com/acme/plain/Plain.java",
    ]);
    assert_eq!(
        single.commands,
        [
            "gradle -p plain :lib:test --tests \"com.acme.plain.PlainTest\"",
            "mvn -f single/pom.xml test -Dtest=CalcTest",
        ]
    );
    assert!(single.untested_changes.is_empty());
}
