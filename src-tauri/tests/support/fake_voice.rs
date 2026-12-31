//! Stands in for the one that hears: what it is given are letters, and it writes them down.

use base64::{Engine as _, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use std::{fs, io::stdin, path::Path, process::exit, thread::sleep, time::Duration};

/// "falls" makes it fall, and "breaks", also without the card. On leaving, it leaves a file.
pub(crate) fn run(folder: &Path, is_plain: bool) {
    if folder.join("bad-card").exists() && !is_plain {
        exit(3);
    }
    if is_plain {
        let _ = fs::write(folder.join("opened-plain"), "");
    }
    let (mut text, mut asked) = (String::new(), Value::Null);
    for line in stdin().lines().map_while(Result::ok) {
        let v: Value = serde_json::from_str(&line).unwrap();
        if let Some(listen) = v.get("listen") {
            (text, asked) = (String::new(), listen.clone());
        } else if let Some(heard) = v["hear"].as_str() {
            text += &String::from_utf8(BASE64_STANDARD.decode(heard).unwrap()).unwrap();
            if text.contains("breaks") || text.contains("falls") && !is_plain {
                exit(3);
            }
            let at = text.trim_end().rfind(' ').map_or(0, |at| at + 1);
            let heard = json!({"sure": text[..at], "unsure": text[at..]});
            println!("{}", json!({"of": asked["turn"], "heard": heard}));
        } else if v["stop"] == true {
            if text.contains("slow") {
                sleep(Duration::from_millis(600));
            }
            let first = asked["words"][0].as_str().unwrap_or_default();
            let language = asked["language"].as_str().unwrap_or_default();
            let said = format!("{} [{language}, {first}]", text.trim());
            println!("{}", json!({"of": asked["turn"], "said": said}));
        }
    }
    let _ = fs::write(folder.join("left"), "");
}
