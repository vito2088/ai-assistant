use assistant_web_bridge::{Bridge, MAX_BYTES, Reject};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
#[serde(tag = "action", content = "payload", deny_unknown_fields)]
enum Preview {
    #[serde(rename = "preview.ready")]
    Ready {},
}

fn fixtures() -> Value {
    serde_json::from_str(include_str!("messages.json")).unwrap()
}

fn unpack(js: &str) -> Value {
    let literal = js
        .split_once("detail:")
        .unwrap()
        .1
        .strip_suffix("}));")
        .unwrap();
    let raw: String = serde_json::from_str(literal).unwrap();
    serde_json::from_str(&raw).unwrap()
}

#[test]
fn round_trip() {
    let mut b = Bridge::new("view-1".into());
    let f = fixtures();
    let mut msg = f["request"].clone();
    let request = b.receive::<Preview>(&msg.to_string()).unwrap();
    assert_eq!(
        unpack(&request.success(json!({"loaded":true})).unwrap()),
        f["reply"]
    );
    msg["id"] = json!(2);
    let req = b.receive::<Preview>(&msg.to_string()).unwrap();
    assert_eq!(unpack(&req.error("denied", "未授权").unwrap()), f["error"]);
    assert_eq!(
        unpack(&b.event("preview.changed", json!({"revision":3})).unwrap()),
        f["event"]
    );
    let text = "'\"});alert(1);//\n中文";
    assert_eq!(unpack(&b.event("text", text).unwrap())["payload"], text);
}

#[test]
fn rejects_malformed_stale_and_unknown() {
    let mut b = Bridge::new("view-1".into());
    let msg = fixtures()["request"].clone();
    for (key, value, expected) in [
        ("session", json!("old"), Reject::Stale),
        ("v", json!(2), Reject::WrongVersion),
        ("extra", json!(1), Reject::Malformed),
        ("action", json!("shell.run"), Reject::InvalidAction),
    ] {
        let mut invalid = msg.clone();
        invalid[key] = value;
        assert_eq!(
            b.receive::<Preview>(&invalid.to_string()).unwrap_err(),
            expected
        );
    }
    assert_eq!(
        b.receive::<Preview>(&msg.to_string()).unwrap_err(),
        Reject::Stale
    );
    assert_eq!(
        b.receive::<Preview>(&"a".repeat(MAX_BYTES + 1))
            .unwrap_err(),
        Reject::TooLarge
    );
}
