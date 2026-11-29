//! `tinsel check` and the `--json` output of `check` and `test`, for
//! editors and other tools (SPEC 2.7). These run the interpreter and check
//! what it prints.

use std::path::PathBuf;
use std::process::Command;
use tinsel::runner::json_string;

fn save(name: &str, src: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tools");
    std::fs::create_dir_all(&dir).expect("temporary directory");
    let path = dir.join(name);
    std::fs::write(&path, src).expect("temporary program");
    path.to_str().expect("utf-8 path").to_string()
}

/// Runs `tinsel` with `args`, giving (success, stdout, stderr).
fn tinsel(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_tinsel"))
        .args(args)
        .output()
        .expect("run tinsel");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// [`tinsel`], with `input` on standard input.
fn tinsel_with_input(args: &[&str], input: &str) -> (bool, String, String) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_tinsel"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run tinsel");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let out = child.wait_with_output().expect("run tinsel");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn check_reports_the_first_error_without_running() {
    // `check` doesn't run anything, so a runtime error isn't reported.
    let good = save("good.tin", "part1 = [1][5]\n");
    assert_eq!(
        tinsel(&["check", &good]),
        (true, String::new(), String::new())
    );
    assert_eq!(
        tinsel(&["check", "--json", &good]),
        (true, "{\"errors\":[]}\n".into(), String::new())
    );

    let bad = save("bad.tin", "x = 1\npart1 = x + nope\n");
    // Paths are compared as the CLI writes them: quoted as JSON, which
    // escapes a Windows path's backslashes.
    let bad_q = json_string(&bad);
    let (ok, out, _) = tinsel(&["check", "--json", &bad]);
    assert!(!ok);
    assert_eq!(
        out.trim(),
        format!(
            "{{\"errors\":[{{\"file\":{bad_q},\"line\":2,\"column\":13,\"end_line\":2,\"end_column\":17,\"message\":\"unknown name `nope`\"}}]}}"
        )
    );
    // Without --json, the usual report.
    let (ok, out, err) = tinsel(&["check", &bad]);
    assert!(!ok && out.is_empty());
    assert!(err.contains("unknown name `nope`"), "{err}");
}

#[test]
fn check_json_finds_errors_in_included_files() {
    save("lib_bad.tin", "helper(x) = x + \"a\\tb\" + missing\n");
    let main = save(
        "uses_lib.tin",
        "include \"lib_bad.tin\"\npart1 = helper(1)\n",
    );
    let (ok, out, _) = tinsel(&["check", "--json", &main]);
    assert!(!ok);
    // The error is in the included file, at its own line and column.
    let lib = main.replace("uses_lib.tin", "lib_bad.tin");
    let lib_q = json_string(&lib);
    assert!(out.contains(&format!("\"file\":{lib_q}")), "{out}");
    assert!(out.contains("\"line\":1,\"column\":26"), "{out}");
    assert!(out.contains("unknown name `missing`"), "{out}");

    let quoted = save("quoted.tin", "part1 = (1 +\n");
    let (_, out, _) = tinsel(&["check", "--json", &quoted]);
    assert!(out.contains("\"line\":2,\"column\":1"), "{out}");
}

#[test]
fn check_can_read_unsaved_text() {
    // The file on disk is fine; the editor's text isn't, and is what's
    // checked. Includes are still read from disk, relative to the file.
    save("stdin_lib.tin", "helper(x) = x + 1\n");
    let main = save("check_stdin.tin", "include \"stdin_lib.tin\"\npart1 = 1\n");
    let main_q = json_string(&main);
    let (ok, out, _) = tinsel_with_input(
        &["check", "--json", "--stdin", &main],
        "include \"stdin_lib.tin\"\npart1 = helper(nope)\n",
    );
    assert!(!ok);
    assert_eq!(
        out.trim(),
        format!(
            "{{\"errors\":[{{\"file\":{main_q},\"line\":2,\"column\":16,\"end_line\":2,\"end_column\":20,\"message\":\"unknown name `nope`\"}}]}}"
        )
    );
    // And the other way round: a broken file, fixed in the editor.
    let broken = save("check_stdin_broken.tin", "part1 = (1 +\n");
    assert_eq!(
        tinsel_with_input(&["check", "--json", "--stdin", &broken], "part1 = 1\n"),
        (true, "{\"errors\":[]}\n".into(), String::new())
    );
    // Without --json, the report quotes the text it was given.
    let (ok, out, err) = tinsel_with_input(&["check", "--stdin", &main], "part1 = oops\n");
    assert!(!ok && out.is_empty());
    assert!(err.contains("part1 = oops"), "{err}");
}

#[test]
fn test_json_gives_a_line_per_check_and_a_summary() {
    let file = save(
        "checks.tin",
        "test \"ok\" = 1 == 1\ntest \"say \\\"no\\\"\" = 1 == 2\ntest_error \"err\" = 1 / 0\n\n\
         example \"\"\"\n1 2\n\"\"\"\n  part1 = 4\n\npart1 = input.ints.sum\n",
    );
    let broken = save("broken.tin", "part1 = nope\n");
    let (file_q, broken_q) = (json_string(&file), json_string(&broken));
    let (ok, out, _) = tinsel(&["test", "--json", &broken, &file]);
    assert!(!ok);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines,
        [
            format!(
                "{{\"file\":{broken_q},\"kind\":\"load\",\"outcome\":\"fail\",\"message\":\"unknown name `nope`\",\"error\":{{\"file\":{broken_q},\"line\":1,\"column\":9,\"end_line\":1,\"end_column\":13,\"message\":\"unknown name `nope`\"}}}}"
            ),
            format!(
                "{{\"file\":{file_q},\"line\":1,\"kind\":\"test\",\"name\":\"ok\",\"outcome\":\"pass\",\"message\":\"\"}}"
            ),
            format!(
                "{{\"file\":{file_q},\"line\":2,\"kind\":\"test\",\"name\":\"say \\\"no\\\"\",\"outcome\":\"fail\",\"message\":\"evaluated to false\"}}"
            ),
            format!(
                "{{\"file\":{file_q},\"line\":3,\"kind\":\"test_error\",\"name\":\"err\",\"outcome\":\"pass\",\"message\":\"\"}}"
            ),
            format!(
                "{{\"file\":{file_q},\"line\":5,\"kind\":\"example\",\"name\":\"example 1\",\"outcome\":\"fail\",\"message\":\"part1: expected 4, got 3\"}}"
            ),
            "{\"passed\":2,\"failed\":3,\"skipped\":0}".to_string(),
        ]
    );
}

#[test]
fn check_usage_errors() {
    for args in [
        &["check"][..],
        &["check", "a.tin", "b.tin"],
        &["check", "--bad"],
    ] {
        let (ok, _, err) = tinsel(args);
        assert!(!ok);
        assert!(err.contains("usage:"), "{args:?}: {err}");
    }
}

#[test]
fn doc_prints_a_builtins_entries() {
    let (ok, out, err) = tinsel(&["doc", "split"]);
    assert!(ok, "{err}");
    assert!(out.starts_with("s.split(sep) → list    (Strings)\n\nSplits on"));
    assert!(out.contains("\n    \"abc\".split(\"\")  # error\n"));
    // The method form works too, and a name can have several entries.
    let (ok, out, _) = tinsel(&["doc", ".set"]);
    assert!(ok);
    assert!(out.contains("set(xs), set() → set"));
    assert!(out.contains("g.set(p, v) → grid    (Grids and positions)"));
}

#[test]
fn doc_reports_a_name_without_an_entry() {
    let (ok, out, err) = tinsel(&["doc", "nonexistent"]);
    assert!(!ok);
    assert_eq!(out, "");
    assert_eq!(
        err,
        "Error: no entry for `nonexistent` in the library reference\n"
    );
}

#[test]
fn doc_json_gives_one_object_per_entry() {
    let (ok, out, err) = tinsel(&["doc", "--json", "chr"]);
    assert!(ok, "{err}");
    assert_eq!(
        out,
        "{\"section\":\"Strings\",\"signature\":\"chr(n) → char\",\"names\":[\"chr\"],\
         \"description\":\"The char for a Unicode code point. An invalid code point is an error.\",\
         \"examples\":[\"chr(97) == 'a'\",\"chr(ord('a') + 2) == 'c'\",\"chr(-1) # error\"]}\n"
    );
    let (ok, all, _) = tinsel(&["doc", "--json"]);
    assert!(ok);
    assert_eq!(all.lines().count(), tinsel::docs::ENTRIES.len());
    assert!(all.lines().all(|l| l.starts_with("{\"section\":")));
}

#[test]
fn test_names_keep_their_braces() {
    let path = save("brace_names.tin", "test \"{{x}} and {\" = true\n");
    let (ok, out, err) = tinsel(&["test", "--json", &path]);
    assert!(ok, "{err}");
    assert!(
        out.contains("\"name\":\"{{x}} and {\""),
        "the name is as written: {out}"
    );
}

#[test]
fn a_where_under_one_match_arm_is_explained() {
    let path = save(
        "where_arm.tin",
        "f(x) = match x\n  0 => a\n    where\n      a = 1\n  _ => 2\n",
    );
    let (ok, _, err) = tinsel(&["check", &path]);
    assert!(!ok);
    assert!(
        err.starts_with(
            "Error: a `where` block can't belong to one `match` arm: put it after the last \
             arm, lined up with the arms, where it serves every arm, or move this arm's work \
             into a function\n"
        ),
        "{err}"
    );
}

#[test]
fn a_bad_prefixed_literal_is_one_error() {
    // SPEC 3: a digit outside the base, or no digits, is a compile error
    // naming the whole literal.
    for (name, literal, kind) in [
        ("bad_binary.tin", "0b102", "binary"),
        ("bad_hex.tin", "0xfg", "hex"),
        ("bad_octal.tin", "0o8", "octal"),
        ("empty_hex.tin", "0x", "hex"),
        ("leading_underscore.tin", "0x_ff", "hex"),
    ] {
        let path = save(name, &format!("x = {literal}\n"));
        let (ok, _, err) = tinsel(&["check", &path]);
        assert!(!ok, "{name}");
        assert!(
            err.starts_with(&format!("Error: `{literal}` isn't a {kind} integer\n")),
            "{name}: {err}"
        );
    }
}

/// A quest program (SPEC 2.5) in a directory of its own, `dir`, with an
/// input file for each of `parts` (part N's text is `inN`), giving the
/// program's path. The quest is 99, which Everybody Codes never has: the
/// runner looks for inputs in every parent directory too, so a real quest
/// would find the repository's own `input/` once that quest is solved.
fn quest(dir: &str, src: &str, parts: &[usize]) -> String {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("quests")
        .join(dir);
    let _ = std::fs::remove_dir_all(&root);
    let inputs = root.join("input").join("ec2024");
    std::fs::create_dir_all(&inputs).expect("input directory");
    for k in parts {
        std::fs::write(inputs.join(format!("q99p{k}.txt")), format!("in{k}\n")).expect("input");
    }
    let path = root.join("q99.tin");
    std::fs::write(&path, src).expect("program");
    path.to_str().expect("utf-8 path").to_string()
}

const QUEST: &str = "quest 2024.99\n\npart1 = input.trim\npart2 = input.trim\npart3 = input.trim\n";

#[test]
fn each_quest_part_reads_its_own_input() {
    let path = quest("all", QUEST, &[1, 2, 3]);
    for engine in ["--tree", "--ir", "--native"] {
        let (ok, out, err) = tinsel(&["run", &path, engine]);
        assert!(ok, "{engine}: {err}");
        assert_eq!(out, "part1: in1\npart2: in2\npart3: in3\n", "{engine}");
    }
}

#[test]
fn a_quest_part_without_its_input_is_skipped_with_a_note() {
    let path = quest("first", QUEST, &[1]);
    let (ok, out, err) = tinsel(&["run", &path]);
    assert!(ok, "{err}");
    assert_eq!(out, "part1: in1\n");
    assert!(
        err.contains("part2: no input yet (input/ec2024/q99p2.txt)"),
        "{err}"
    );
    assert!(
        err.contains("part3: no input yet (input/ec2024/q99p3.txt)"),
        "{err}"
    );
}

/// The steps `run --time` shows on stderr, in order, checking each line's
/// form: `time`, the step, and seconds to six decimal places.
fn timed_steps(err: &str) -> Vec<String> {
    err.lines()
        .filter(|l| l.starts_with("time "))
        .map(|l| {
            let words: Vec<&str> = l.split_whitespace().collect();
            assert_eq!(words.len(), 4, "{l}");
            assert_eq!(words[3], "s", "{l}");
            let (whole, frac) = words[2].split_once('.').expect("a decimal point");
            assert!(whole.parse::<u64>().is_ok() && frac.len() == 6, "{l}");
            assert!(frac.chars().all(|c| c.is_ascii_digit()), "{l}");
            words[1].to_string()
        })
        .collect()
}

#[test]
fn run_time_shows_each_step() {
    let path = save(
        "timed.tin",
        "example \"ab\"\n  part1 = 2\n\npart1 = input.trim.len\npart2 = part1 * 10\n",
    );
    let input = save("timed.txt", "abc\n");
    for engine in ["--tree", "--ir", "--native"] {
        let (ok, out, err) = tinsel(&["run", &path, "--input", &input, "--time", engine]);
        assert!(ok, "{engine}: {err}");
        assert_eq!(out, "part1: 3\npart2: 30\n", "{engine}");
        let steps = ["load", "compile", "examples", "part1", "part2", "total"];
        assert_eq!(timed_steps(&err), steps, "{engine}");
    }
    let (_, _, err) = tinsel(&[
        "run",
        &path,
        "--input",
        &input,
        "--time",
        "--no-examples",
        "--part",
        "2",
    ]);
    assert_eq!(timed_steps(&err), ["load", "compile", "part2", "total"]);
    let (_, _, err) = tinsel(&["run", &path, "--input", &input]);
    assert!(timed_steps(&err).is_empty(), "{err}");
}

#[test]
fn run_time_still_times_a_part_that_fails() {
    let path = save("timed_fail.tin", "part1 = 1 / 0\npart2 = 2\n");
    let input = save("timed_fail.txt", "\n");
    let (ok, out, err) = tinsel(&["run", &path, "--input", &input, "--time"]);
    assert!(!ok);
    assert_eq!(out, "part2: 2\n");
    assert_eq!(
        timed_steps(&err),
        ["load", "compile", "examples", "part1", "part2", "total"]
    );
}

#[test]
fn run_part_runs_one_part() {
    let path = quest("one", QUEST, &[1, 2, 3]);
    let (ok, out, _) = tinsel(&["run", &path, "--part", "2"]);
    assert!(ok);
    assert_eq!(out, "part2: in2\n");
    let (ok, _, err) = tinsel(&["run", &path, "--part", "4"]);
    assert!(!ok);
    assert!(err.contains("the program doesn't define `part4`"), "{err}");
    let (ok, _, err) = tinsel(&["run", &path, "--part", "0"]);
    assert!(!ok);
    assert!(
        err.contains("--part needs a number from 1, found `0`"),
        "{err}"
    );
}

#[test]
fn run_part_checks_only_that_parts_examples() {
    // Part 2's example is wrong, and an example without a part1 line
    // would fail if it ran; neither stops `--part 1`.
    let src = format!(
        "{QUEST}\nexample \"ab\"\n  part1 = \"ab\"\n  part2 = \"wrong\"\n\n\
         example \"cd\"\n  part3 = 1 / 0\n"
    );
    let path = quest("examples", &src, &[1, 2, 3]);
    let (ok, out, err) = tinsel(&["run", &path, "--part", "1"]);
    assert!(ok, "{err}");
    assert_eq!(out, "part1: in1\n");
    let (ok, out, err) = tinsel(&["run", &path, "--part", "2"]);
    assert!(!ok);
    assert_eq!(out, "");
    assert!(
        err.contains("part2: expected \"wrong\", got \"ab\""),
        "{err}"
    );
    assert!(!err.contains("part3"), "{err}");
    let (ok, _, err) = tinsel(&["run", &path]);
    assert!(!ok);
    assert!(err.contains("part3"), "{err}");
}

#[test]
fn eval_part_uses_that_parts_input() {
    let path = quest("eval", QUEST, &[1, 2, 3]);
    let (ok, out, err) = tinsel(&["eval", &path, "input.trim", "--part", "3"]);
    assert!(ok, "{err}");
    assert_eq!(out, "\"in3\"\n");
    // Without --part, part 1's input (SPEC 2.2).
    let (ok, out, _) = tinsel(&["eval", &path, "input.trim"]);
    assert!(ok);
    assert_eq!(out, "\"in1\"\n");
    let (ok, _, err) = tinsel(&["eval", &path, "1", "--part", "2", "--example", "1"]);
    assert!(!ok);
    assert!(
        err.contains("use only one of --example, --input and --part"),
        "{err}"
    );
}

#[test]
fn quest_answers_are_checked_part_by_part() {
    let src =
        format!("{QUEST}\nanswers\n  part1 = \"in1\"\n  part2 = \"in2\"\n  part3 = \"in3\"\n");
    let path = quest("answers", &src, &[1, 2]);
    let (ok, out, _) = tinsel(&["test", &path]);
    assert!(ok, "{out}");
    assert!(out.contains("skip"), "{out}");
    assert!(
        out.contains("answers \"answers part3\" (no input file input/ec2024/q99p3.txt found)"),
        "{out}"
    );
    assert!(out.ends_with("2 passed, 0 failed, 1 skipped\n"), "{out}");
}

#[test]
fn quest_is_an_ordinary_name_elsewhere() {
    // An item word only at the start of an item (SPEC 3).
    let path = save("quest_fn.tin", "quest(n) = n + 1\npart1 = quest(1)\n");
    let (ok, out, err) = tinsel(&["run", "--input", "/dev/null", &path]);
    assert!(ok, "{err}");
    assert_eq!(out, "part1: 2\n");
    let path = save("two_headers.tin", "day 2024.1\nquest 2024.1\npart1 = 1\n");
    let (ok, _, err) = tinsel(&["check", &path]);
    assert!(!ok);
    assert!(
        err.contains("a program can have only one `day` or `quest` header"),
        "{err}"
    );
}

#[test]
fn a_lazy_chain_reports_the_first_failure_element_by_element() {
    // SPEC 9.2: in a chain read lazily, each element goes through the whole
    // chain in turn, so the filter's failure on the second element comes
    // before the map's on the third (built stage by stage, the map's
    // would come first). The same on every engine.
    let path = save("lazy_order.tin", "x = 1\n");
    let chain = "[1, 2, 3].map(x => if x == 3 then 1 / 0 else x)\
                 .filter(x => if x == 2 then int(\"x\") > 0 else true).first(_ > 1)";
    for engine in ["--tree", "--ir", "--native"] {
        let (ok, _, err) = tinsel(&["eval", &path, chain, engine]);
        assert!(!ok, "{engine}");
        assert!(
            err.starts_with("Error: `int` cannot parse \"x\"\n"),
            "{engine}: {err}"
        );
    }
}

#[test]
fn three_dots_are_explained_as_a_spread() {
    // `...` isn't Tinsel (SPEC 3); without its own error it would read as
    // a range ending in an accessor lambda.
    for (name, src, line) in [
        ("spread_tuple.tin", "r = [1, 2]\nx = (1, ...r)\n", 2),
        (
            "spread_call.tin",
            "f(a, b) = a\nr = (1, 2)\nx = f(...r)\n",
            3,
        ),
        ("spread_pattern.tin", "f([a, ...rest]) = a\n", 1),
    ] {
        let path = save(name, src);
        let (ok, _, err) = tinsel(&["check", &path]);
        assert!(!ok, "{name}");
        assert!(
            err.starts_with(
                "Error: Tinsel has no `...`: to join lists, use `++` (`[a] ++ rest`); \
                 in a list pattern, `..rest` matches the rest\n"
            ),
            "{name}: {err}"
        );
        assert!(err.contains(&format!("{name}:{line}:")), "{name}: {err}");
    }
}

#[test]
fn an_open_start_range_suggests_concatenation() {
    // `[1, ..r]` looks like a spread too, but it is an open-start range,
    // which is a runtime error outside a slice, the same on every engine.
    let path = save("open_start.tin", "r = [1, 2]\n");
    for engine in ["--tree", "--ir", "--native"] {
        let (ok, _, err) = tinsel(&["eval", &path, "[1, ..r]", engine]);
        assert!(!ok, "{engine}");
        assert!(
            err.starts_with(
                "Error: a range needs a start (open-start ranges are only for slicing; \
                 to join lists, use `++`)\n"
            ),
            "{engine}: {err}"
        );
    }
}

#[test]
fn a_pattern_definition_must_bind_a_name() {
    // Constants are lazy, so one that binds nothing would never be checked
    // (SPEC 7.1).
    for (name, src) in [
        (
            "binds_none_tuple.tin",
            "f(x) = 7\n  where\n    (1, _) = x\n",
        ),
        ("binds_none_str.tin", "\"done\" = 1\n"),
        (
            "binds_none_wild.tin",
            "f(x) = 7\n  where\n    \"a{_}\" = x\n",
        ),
    ] {
        let path = save(name, src);
        let (ok, _, err) = tinsel(&["check", &path]);
        assert!(!ok, "{name}");
        assert!(
            err.starts_with("Error: this pattern binds no names, so nothing would ever check it\n"),
            "{name}: {err}"
        );
    }
}

#[test]
fn a_keyword_used_as_a_name_is_named_as_a_keyword() {
    // Keywords (SPEC 3) can't be names; where a name could have been meant,
    // the error says so instead of only that something else was expected.
    let not_a_name = "which can't be used as a name";
    for (name, src, expected) in [
        (
            "kw_def.tin",
            "then(a, b) = a\n",
            "a definition, found the keyword `then`",
        ),
        (
            "kw_where.tin",
            "f(x) = y\n  where\n    in = 1\n",
            "a definition, found the keyword `in`",
        ),
        (
            "kw_param.tin",
            "f(match) = 1\n",
            "a pattern, found the keyword `match`",
        ),
        (
            "kw_for.tin",
            "xs = [x for if in [1]]\n",
            "a pattern, found the keyword `if`",
        ),
        (
            "kw_lambda.tin",
            "f = g(when => 1)\n",
            "an expression, found the keyword `when`",
        ),
    ] {
        let path = save(name, src);
        let (ok, _, err) = tinsel(&["check", &path]);
        assert!(!ok, "{name}");
        assert!(
            err.starts_with(&format!("Error: expected {expected}, {not_a_name}\n")),
            "{name}: {err}"
        );
    }
    // A keyword in its own place, with something missing before it, keeps
    // the plain message.
    let path = save("kw_missing.tin", "x = if c then else 2\n");
    let (ok, _, err) = tinsel(&["check", &path]);
    assert!(!ok);
    assert!(
        err.starts_with("Error: expected an expression, found `else`\n"),
        "{err}"
    );
}

#[test]
fn an_include_path_keeps_its_braces() {
    // Not interpolated (SPEC 3), so a lone `{` in the path is plain text.
    save("lone{brace.tin", "helper = 41\n");
    let main = save(
        "includes_brace.tin",
        "include \"lone{brace.tin\"\n\npart1 = helper + 1\n",
    );
    let (ok, out, err) = tinsel(&["run", "--input", "/dev/null", &main]);
    assert!(ok, "{err}");
    assert_eq!(out, "part1: 42\n");
    // A function named `include` is still an ordinary definition.
    let f = save("include_fn.tin", "include(x) = x + 1\npart1 = include(1)\n");
    let (ok, out, err) = tinsel(&["run", "--input", "/dev/null", &f]);
    assert!(ok, "{err}");
    assert_eq!(out, "part1: 2\n");
}

#[test]
fn a_capture_in_a_triple_quoted_pattern_is_located() {
    // The newline after the opening quotes is dropped from the text, but
    // the capture's position still counts it.
    let path = save(
        "triple_capture.tin",
        "f(\"\"\"\nName: {name}\nAge: {age:float}\"\"\") = 1\n",
    );
    let (ok, out, _) = tinsel(&["check", "--json", &path]);
    assert!(!ok);
    assert!(out.contains("\"line\":3,\"column\":6"), "{out}");
}

#[test]
fn symbols_link_each_use_to_its_definition() {
    save("sym_lib.tin", "twice(n) = n * 2\n");
    let main = save(
        "sym_main.tin",
        "include \"sym_lib.tin\"\n\
         example \"x\"\n  with x = 2\n  part1 = 8\n\n\
         x = 5\n\
         f(0) = 0\n\
         f(x) = g(x)\n  where\n    g(y) = twice(y) + k\n    k = 1\n\n\
         part1 = f(x).map(_ + 1)\n",
    );
    let (ok, out, err) = tinsel(&["symbols", "--json", &main]);
    assert!(ok, "{err}");
    let lines: Vec<&str> = out.lines().collect();
    let field = |l: &str, name: &str| -> String {
        let rest = l.split(&format!("\"{name}\":")).nth(1).unwrap_or("");
        rest.split([',', '}'])
            .next()
            .unwrap_or("")
            .trim_matches('"')
            .to_string()
    };
    let lib = PathBuf::from(&main).with_file_name("sym_lib.tin");
    // The id of the definition of `name`, checking what it is, where, and
    // what it is inside.
    let def = |name: &str, what: &str, file: &str, at: (u32, u32), container: Option<&str>| {
        let l = lines
            .iter()
            .find(|l| l.starts_with("{\"kind\":\"def\"") && field(l, "name") == name)
            .unwrap_or_else(|| panic!("no definition of {name} in\n{out}"));
        assert_eq!(field(l, "what"), what, "{l}");
        assert_eq!(field(l, "file"), file, "{l}");
        assert_eq!(
            (field(l, "line"), field(l, "column")),
            (at.0.to_string(), at.1.to_string()),
            "{l}"
        );
        assert_eq!(
            field(l, "end_column"),
            (at.1 as usize + name.len()).to_string(),
            "{l}"
        );
        assert_eq!(field(l, "container"), container.unwrap_or("null"), "{l}");
        field(l, "id")
    };
    let f = def("f", "function", &main, (7, 1), None);
    let twice = def("twice", "function", lib.to_str().unwrap(), (1, 1), None);
    let x = def("x", "constant", &main, (6, 1), None);
    def("g", "where function", &main, (10, 5), Some(&f));
    def("k", "where constant", &main, (11, 5), Some(&f));
    // What the use at (line, column) refers to.
    let ref_at = |line: u32, column: u32| {
        lines
            .iter()
            .find(|l| {
                l.starts_with("{\"kind\":\"ref\"")
                    && field(l, "line") == line.to_string()
                    && field(l, "column") == column.to_string()
            })
            .map(|l| field(l, "def"))
            .unwrap_or_else(|| panic!("no use at {line}:{column} in\n{out}"))
    };
    // The second clause's parameter `x` hides the constant: the use in
    // `g(x)` refers to the parameter.
    let param = lines
        .iter()
        .find(|l| {
            field(l, "what") == "parameter" && field(l, "line") == "8" && field(l, "column") == "3"
        })
        .map(|l| field(l, "id"))
        .expect("the parameter x");
    assert_eq!(ref_at(8, 10), param);
    // The constant is used by `part1`, and named by the example's `with`.
    assert_eq!(ref_at(13, 11), x);
    assert_eq!(ref_at(3, 8), x);
    // The second clause's head names `f` again; `twice` is used from the
    // included file.
    assert_eq!(ref_at(8, 1), f);
    assert_eq!(ref_at(10, 12), twice);
    // `_` makes a lambda, but isn't a name in the program.
    assert!(!out.contains("\"name\":\"_\""), "{out}");
}

#[test]
fn symbols_can_read_unsaved_text() {
    let main = save("sym_stdin.tin", "old = 1\n");
    let (ok, text, _) =
        tinsel_with_input(&["symbols", "--stdin", &main], "new = 2\nused = new + 1\n");
    assert!(ok);
    assert!(text.contains(":1:1: constant new (1 use)"), "{text}");
    assert!(!text.contains("old"), "{text}");
}
