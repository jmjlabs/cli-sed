use assert_cmd::Command;

#[test]
fn executes_substitute_and_range_print() {
    Command::cargo_bin("cli-sed")
        .unwrap()
        .args(["s/world/rust/g"])
        .write_stdin("hello world, world\n")
        .assert()
        .success()
        .stdout("hello rust, rust\n");

    Command::cargo_bin("cli-sed")
        .unwrap()
        .args(["-n", "2,3p"])
        .write_stdin("1\n2\n3\n4\n")
        .assert()
        .success()
        .stdout("2\n3\n");
}
