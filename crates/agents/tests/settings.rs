//! The settings file in all the shapes it may have, and one agent with one command.

use agents::{Answer, Attachment, Letter, Person, Target, ask, opened, read, send};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The example of docs/tell-an-agent.md.
const MAILBOX: &str = r#"{
  "ask": ["/usr/bin/python3", "/Users/you/mailbox.py", "who", "-json"],
  "send": ["/usr/bin/python3", "/Users/you/mailbox.py", "send", "-to", "{to}", "-"],
  "here": ["my-mac"],
  "leave_out": ["night*"],
  "first": "front-desk",
  "call": { "front-desk": "Robin" }
}"#;

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn a_mailbox_is_read() {
    let program = ["/usr/bin/python3", "/Users/you/mailbox.py"];
    let wanted = Target {
        place: 0,
        ask: words(&[&program[..], &["who", "-json"]].concat()),
        agent: None,
        send: words(&[&program[..], &["send", "-to", "{to}", "-"]].concat()),
        opened: vec![],
        here: words(&["my-mac"]),
        leave_out: words(&["night*"]),
        first: Some("front-desk".into()),
        call: vec![("front-desk".into(), "Robin".into())],
    };
    assert_eq!(read(MAILBOX), Ok(vec![wanted.clone()]));
    let without_first = MAILBOX.replace("\"first\": \"front-desk\",", "");
    assert_eq!(read(&without_first).unwrap()[0].first, None);

    let robin = r#"{"agent":"Robin","send":["/bin/cat","{marked.png}"]}"#;
    let both = read(&format!("[{MAILBOX}, {robin}]")).unwrap();
    assert_eq!(both[0], wanted, "the same among several");
    assert_eq!((both[1].place, both[1].agent.as_deref()), (1, Some("Robin")));
    assert!(
        both[1].wants("marked.png") && !both[1].wants("picture.png") && !both[0].wants("to me")
    );
}

#[test]
fn what_is_missing_is_said() {
    let wrong = |text: &str| read(text).unwrap_err();
    assert_eq!(wrong("{}"), "it names no agent");
    assert_eq!(wrong(r#"{"agent":" ","send":["/bin/cat"]}"#), "it names no agent");
    assert_eq!(wrong(r#"{"agent":"Robin"}"#), "send is missing");
    assert_eq!(wrong(r#"{"ask":["/bin/ls"],"send":["/bin/cat"]}"#), "send names no {to}");
    assert_eq!(wrong(r#"{"agent":"Robin","send":"/bin/cat"}"#), "send is not a list");
    assert!(!wrong("not JSON").is_empty());
    assert_eq!(wrong("[]"), "it names no agent");
    let robin = r#"{"agent":"Robin","send":["/bin/cat"]}"#;
    assert_eq!(wrong(&format!(r#"[{robin},{{"agent":"Ada"}}]"#)), "entry 2: send is missing");
    assert_eq!(wrong(&format!("[{robin},{robin}]")), "two are called Robin");
    let alike = robin.replace("Robin", "ro bin ");
    assert_eq!(wrong(&format!("[{robin},{alike}]")), "two are called ro bin ", "to a quick eye");
}

#[test]
fn the_examples_in_the_docs_are_in_order() {
    let doc = include_str!("../../../docs/tell-an-agent.md");
    let blocks = doc.split("```json\n").skip(1);
    let read: Vec<_> = blocks
        .map(|rest| agents::read(rest.split("```").next().unwrap()).unwrap())
        .map(|targets| targets.iter().map(|target| target.ask.is_empty()).collect::<Vec<_>>())
        .collect();
    let alone = || vec![true];
    let wanted = [alone(), alone(), alone(), vec![true, true], vec![false]];
    assert_eq!(read, wanted, "as the text says");
}

#[test]
fn nobody_is_offered_whose_name_reads_otherwise_than_it_is() {
    let list = r#"[{"name":"anna","ref":"a1","host":"mac"},{"name":"an\u200bna","ref":"b2","host":"mac"},
        {"name":"-rf","ref":"c3","host":"mac"},{"name":"robin\nrobin","ref":"d4","host":"mac"},
        {"name":"robin","ref":"\u202ee5","host":"mac"},{"name":"Ada 👩\u200d💻","ref":"f6","host":"mac"},
        {"name":"LONG","ref":"g7","host":"mac"}]"#;
    let list = list.replace("LONG", &"long".repeat(26));
    let folder = std::env::temp_dir().join(format!("nark-names-{}", std::process::id()));
    std::fs::write(&folder, list).unwrap();
    let file = folder.display();
    let text = format!(r#"{{"ask":["/bin/sh","-c","cat '{file}'"],"send":["/bin/cat","{{to}}"]}}"#);
    let people = agents::ask(&agents::read(&text).unwrap()[0]).unwrap();
    std::fs::remove_file(&folder).unwrap();
    let names: Vec<_> = people.iter().map(|person| person.address()).collect();
    assert_eq!(names, ["Ada 👩\u{200d}💻 [f6]", "anna [a1]"]);
}

#[test]
fn an_agent_that_connects_itself_writes_what_is_understood() {
    let doc = include_str!("../../../docs/connect.md");
    let entry = doc.split("```json\n").nth(1).unwrap().split("```").next().unwrap();
    let [target] = &agents::read(entry).unwrap()[..] else { panic!("one entry") };
    assert_eq!(target.agent.as_deref(), Some("Claude"));
    assert!(target.wants("picture.png") && target.opened.len() == 3);
    // Beside a Claude that is there already, by the name the page gives it, and first on the button.
    let here = entry.replace("\"Claude\"", "\"Claude here\"");
    let both = agents::read(&format!("[{here}, {entry}]")).unwrap();
    assert_eq!(both[0].first.as_deref(), Some("Claude here"));
    assert!(agents::read(&format!("[{entry}, {entry}]")).is_err(), "why the page says so");
}

#[test]
fn two_who_read_the_same_say_more_of_themselves() {
    let person = |shown: &str, reference: &str, target| Person {
        name: shown.into(),
        reference: reference.into(),
        shown: shown.into(),
        reachable: true,
        target,
    };
    let all = [
        person("Claude", "", 0),
        person("claude ", "a1", 1),
        person("Claude", "a1", 2),
        person("Robin", "b2", 1),
        person("Ro\u{200B}bin", "c3", 1),
        person("\u{200E}Robin\u{E0041}\u{FE00}", "\u{202E}4d", 1),
        person("\u{202E}Ada 👩\u{200D}💻", "d4", 1),
    ];
    let names: Vec<_> = all.iter().map(|person| person.name_among(&all)).collect();
    let wanted = [
        "Claude, entry 1",
        "claude  [a1], entry 2",
        "Claude [a1], entry 3",
        "Robin [b2]",
        "Robin [c3]",
        "Robin [4d]",
        "Ada 👩\u{200D}💻",
    ];
    assert_eq!(names, wanted);
    assert_eq!(all[5].address(), "\u{200E}Robin\u{E0041}\u{FE00} [\u{202E}4d]", "as it came");
}

#[test]
fn a_failure_is_told_though_something_runs_on() {
    let script = "echo 'claude is not found' >&2; sleep 20 & exit 1";
    let text = format!(r#"{{"agent":"Robin","send":["/bin/sh","-c",{script:?}]}}"#);
    let target = read(&text).unwrap().remove(0);
    let robin = ask(&target).unwrap().remove(0);
    let letter = Letter { text: "Look.\n".into(), attachments: vec![] };
    assert_eq!(send(&target, &robin, &letter), Answer::Refused("claude is not found".into()));
}

#[test]
fn a_letter_is_asked_for_by_the_number_it_was_given() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("read here");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let place = folder.display();
    let entry = |says: &str| {
        let script = format!("printf -- {says:?}");
        let text = format!(
            r#"{{"agent":"Robin","send":["/bin/sh","-c",{script:?}],"opened":["/bin/sh","-c","test -e '{place}/{{letter}}'"]}}"#
        );
        read(&text).unwrap().remove(0)
    };
    let letter = Letter { text: "Look.\n".into(), attachments: vec![] };
    let told = |target: &Target| send(target, &ask(target).unwrap()[0], &letter);

    let robin = entry("it lies there\\n20261224-1952.a_b:c\\n");
    let number = "20261224-1952.a_b:c";
    assert_eq!(told(&robin), Answer::TakenAs(number.into()));
    assert_eq!(opened(&robin, number), Some(false));
    fs::write(folder.join(number), "").unwrap();
    assert_eq!(opened(&robin, number), Some(true));

    let long = "a".repeat(129);
    for no_number in ["", "two words", "-e", "../up", "a/b", ".hidden", "a\\n\\n", "ä1", &long] {
        assert_eq!(told(&entry(no_number)), Answer::Taken, "{no_number:?}");
    }
    let nobody =
        Target { opened: vec!["/no/such/program".into(), "{letter}".into()], ..robin.clone() };
    assert_eq!(opened(&nobody, number), None);
    let unsure = ["/bin/sh", "-c", "exit 3", "{letter}"].map(String::from).to_vec();
    assert_eq!(opened(&Target { opened: unsure, ..robin.clone() }, number), None);
    let without = Target { opened: Vec::new(), ..robin };
    assert_eq!(told(&without), Answer::Taken, "nobody would ask for it");
    let nameless = r#"{"agent":"Robin","send":["/bin/cat"],"opened":["/bin/test","-e","/tmp"]}"#;
    assert_eq!(read(nameless).unwrap_err(), "opened names no {letter}");
}

#[test]
fn a_command_that_finds_no_way_may_have_been_kept_in() {
    let script = "echo 'ssh: connect to host studio port 22: No route to host' >&2; exit 255";
    let text = format!(r#"{{"agent":"Robin","send":["/bin/sh","-c",{script:?}]}}"#);
    let target = read(&text).unwrap().remove(0);
    let robin = ask(&target).unwrap().remove(0);
    let letter = Letter { text: "Look.\n".into(), attachments: vec![] };
    let why = "ssh: connect to host studio port 22: No route to host".to_owned();
    let elsewhere = Answer::Refused(why.clone());
    let wanted = if cfg!(target_os = "macos") { Answer::KeptIn(why) } else { elsewhere };
    assert_eq!(send(&target, &robin, &letter), wanted);
}

#[test]
fn nobody_knows_what_a_command_did_that_was_ended() {
    let text = r#"{"agent":"Robin","send":["/bin/sh","-c","kill -9 $$"]}"#;
    let target = read(text).unwrap().remove(0);
    let robin = ask(&target).unwrap().remove(0);
    let letter = Letter { text: "Look.\n".into(), attachments: vec![] };
    assert_eq!(send(&target, &robin, &letter), Answer::Unsure);
}

#[test]
fn one_agent_gets_the_letter_by_one_command() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("one agent");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let program = folder.join("tell.sh");
    // What it leaves running holds the line open, as an agent would that is started by it.
    let script = "printf '%s\\n' \"$@\" > \"${0%/*}/arguments\"\n\
                  cat > \"${0%/*}/letter\"\n\
                  sleep 20 &\n";
    fs::write(&program, script).unwrap();
    let command = ["/bin/sh", program.to_str().unwrap(), "{picture.png}", "{marks.json}", "{x}"];
    let text = format!(r#"{{"agent":"Robin","send":{command:?}}}"#);
    let target = read(&text).unwrap().remove(0);
    assert_eq!(target.first.as_deref(), Some("Robin"), "offered from the start");
    let robin = Person {
        name: "Robin".into(),
        reference: String::new(),
        shown: "Robin".into(),
        reachable: true,
        target: 0,
    };
    assert_eq!(ask(&target), Ok(vec![robin.clone()]));

    let attach = |name: &str| Attachment {
        name: name.into(),
        media_type: "a/b".into(),
        path: PathBuf::from("/a folder").join(name),
    };
    let letter = Letter {
        text: "Look at 1.\n".into(),
        attachments: vec![attach("picture.png"), attach("marks.json")],
    };
    let began = Instant::now();
    assert_eq!(send(&target, &robin, &letter), Answer::Taken);
    assert!(began.elapsed() < Duration::from_secs(15), "it waits for what was left running");
    let written = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!(written("arguments"), "/a folder/picture.png\n/a folder/marks.json\n{x}\n");
    assert_eq!(
        written("letter"),
        "Look at 1.\n\nAttachment picture.png (a/b): /a folder/picture.png\n\
         Attachment marks.json (a/b): /a folder/marks.json"
    );
}
