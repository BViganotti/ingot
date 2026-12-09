//! JSON parser/serializer contract tests.

use ingot::json::{parse, parse_with_limits, JsonLimits, Value};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn value(rng: &mut Rng, depth: usize) -> Value {
    match rng.next() % 7 {
        0 => Value::Null,
        1 => Value::Bool(rng.next() % 2 == 0),
        2 => Value::Number((rng.next() % 10_000) as f64 / 100.0 - 50.0),
        3 => Value::str(format!("s{}\n\t\"{}", rng.next() % 100, rng.next() % 10)),
        4 if depth < 4 => {
            let n = (rng.next() % 5) as usize;
            Value::Array((0..n).map(|_| value(rng, depth + 1)).collect())
        }
        5 if depth < 4 => {
            let n = (rng.next() % 5) as usize;
            let mut obj = Value::object();
            for _ in 0..n {
                obj.set(
                    &format!("k{}", rng.next() % 20),
                    value(rng, depth + 1),
                );
            }
            obj
        }
        _ => Value::Number(0.0),
    }
}

#[test]
fn random_values_round_trip_exactly() {
    let mut rng = Rng(0x1234_9876_abcd_ef01);
    for _ in 0..2000 {
        let v = value(&mut rng, 0);
        let text = v.to_string();
        let back = parse(&text).unwrap();
        assert_eq!(v, back, "text={text}");
        let pretty = v.to_string_pretty();
        assert_eq!(parse(&pretty).unwrap(), v);
    }
}

#[test]
fn unicode_and_escapes_round_trip() {
    let v = Value::str("日本語 — Ω — emoji 😀 — \u{0}\u{1f}");
    let text = v.to_string();
    let back = parse(&text).unwrap();
    assert_eq!(v, back);
}

#[test]
fn limits_are_enforced_without_panic() {
    let mut deep = String::new();
    for _ in 0..500 {
        deep.push('[');
    }
    for _ in 0..500 {
        deep.push(']');
    }
    assert!(parse_with_limits(
        &deep,
        JsonLimits {
            max_depth: 128,
            ..JsonLimits::default()
        }
    )
    .is_err());
    assert!(parse_with_limits(
        &format!("\"{}\"", "a".repeat(1000)),
        JsonLimits {
            max_string: 100,
            ..JsonLimits::default()
        }
    )
    .is_err());
    assert!(parse_with_limits(
        &"[1,2,3,4,5]",
        JsonLimits {
            max_nodes: 3,
            ..JsonLimits::default()
        }
    )
    .is_err());
}

#[test]
fn invalid_documents_are_typed_errors() {
    for text in [
        "",
        "{",
        "[1,]",
        "{\"a\":}",
        "{\"a\" 1}",
        "tru",
        "nul",
        "NaN",
        "Infinity",
        "1e9999",
        "\"\\uZZZZ\"",
        "\"\\uD800\"",
        "{} x",
        "[1 2]",
    ] {
        assert!(parse(text).is_err(), "accepted invalid {text:?}");
    }
}

#[test]
fn object_order_is_preserved() {
    let mut o = Value::object();
    o.set("z", Value::num(1.0));
    o.set("a", Value::num(2.0));
    o.set("m", Value::num(3.0));
    assert_eq!(o.to_string(), r#"{"z":1,"a":2,"m":3}"#);
}
