// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Spec patches (B05-T01): JSON Patch operations (RFC 6902) on the session's spec. A patch
//! applies atomically: if one operation fails, the spec does not change. Every applied
//! patch is one undoable edit on the command bus (FR-111).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// One JSON Patch operation (RFC 6902 §4). Paths are JSON pointers (RFC 6901), the same
/// pointers diagnostics carry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "lowercase")]
#[non_exhaustive]
pub enum PatchOp {
    /// Adds a member or inserts an array element (`-` appends).
    Add {
        /// Where.
        path: String,
        /// The value.
        value: Value,
    },
    /// Removes a member or element.
    Remove {
        /// What.
        path: String,
    },
    /// Replaces an existing value.
    Replace {
        /// What.
        path: String,
        /// The new value.
        value: Value,
    },
    /// Moves a value.
    Move {
        /// From where.
        from: String,
        /// To where.
        path: String,
    },
    /// Copies a value.
    Copy {
        /// From where.
        from: String,
        /// To where.
        path: String,
    },
    /// Checks a value; the patch fails if it differs.
    Test {
        /// Where.
        path: String,
        /// The expected value.
        value: Value,
    },
}

/// Applies `ops` to `document`, all or nothing.
///
/// # Errors
///
/// A message naming the failed operation (by position) and why.
pub fn apply(document: &Value, ops: &[PatchOp]) -> Result<Value, String> {
    let mut doc = document.clone();
    for (index, op) in ops.iter().enumerate() {
        apply_one(&mut doc, op).map_err(|why| format!("operation {index} failed: {why}"))?;
    }
    Ok(doc)
}

fn apply_one(doc: &mut Value, op: &PatchOp) -> Result<(), String> {
    match op {
        PatchOp::Add { path, value } => add(doc, path, value.clone()),
        PatchOp::Remove { path } => remove(doc, path).map(|_| ()),
        PatchOp::Replace { path, value } => {
            let target = get_mut(doc, &tokens(path)?).ok_or_else(|| missing(path))?;
            *target = value.clone();
            Ok(())
        }
        PatchOp::Move { from, path } => {
            if path != from
                && path.starts_with(from.as_str())
                && path[from.len()..].starts_with('/')
            {
                return Err(format!("cannot move {from} into its own child {path}"));
            }
            let value = remove(doc, from)?;
            add(doc, path, value)
        }
        PatchOp::Copy { from, path } => {
            let value = get(doc, &tokens(from)?)
                .ok_or_else(|| missing(from))?
                .clone();
            add(doc, path, value)
        }
        PatchOp::Test { path, value } => {
            let found = get(doc, &tokens(path)?).ok_or_else(|| missing(path))?;
            if same(found, value) {
                Ok(())
            } else {
                Err(format!("the value at {path} is not the expected one"))
            }
        }
    }
}

/// Whether two values are equal as RFC 6902 §4.6 says: numbers by their value. A patch comes
/// back from a page, where `1400.0` has become `1400`.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (whole(x), whole(y)) {
            // Whole numbers are compared as such: beyond 2^53 two of them can be one f64.
            (Some(x), Some(y)) => x == y,
            (None, None) => x == y,
            _ => false,
        },
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, x)| y.get(k).is_some_and(|y| same(x, y)))
        }
        _ => a == b,
    }
}

/// The number exactly, if it is a whole one, however it is written; `None` for a fraction
/// and for a number beyond every whole number JSON keeps apart.
fn whole(number: &serde_json::Number) -> Option<i128> {
    if let Some(value) = number.as_i64() {
        return Some(i128::from(value));
    }
    if let Some(value) = number.as_u64() {
        return Some(i128::from(value));
    }
    // 2^64: any f64 up to there fits an i128, and every whole number JSON keeps is below it.
    let value = number.as_f64()?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number below 2^64 in magnitude"
    )]
    (value.fract() == 0.0 && value.abs() < 18_446_744_073_709_551_616.0).then_some(value as i128)
}

fn missing(path: &str) -> String {
    format!("nothing is at {path}")
}

/// The unescaped tokens of a JSON pointer (RFC 6901).
fn tokens(pointer: &str) -> Result<Vec<String>, String> {
    if pointer.is_empty() {
        return Ok(Vec::new());
    }
    let Some(rest) = pointer.strip_prefix('/') else {
        return Err(format!("`{pointer}` is not a JSON pointer"));
    };
    Ok(rest
        .split('/')
        .map(|t| t.replace("~1", "/").replace("~0", "~"))
        .collect())
}

fn index(token: &str, len: usize, allow_end: bool) -> Result<usize, String> {
    if token == "-" && allow_end {
        return Ok(len);
    }
    let valid = !token.is_empty()
        && token.bytes().all(|b| b.is_ascii_digit())
        && (token == "0" || !token.starts_with('0'));
    let i: usize = valid
        .then(|| token.parse().ok())
        .flatten()
        .ok_or_else(|| format!("`{token}` is not an array index"))?;
    let max = if allow_end {
        len
    } else {
        len.saturating_sub(1)
    };
    if i > max || (!allow_end && len == 0) {
        return Err(format!("index {i} is outside the array"));
    }
    Ok(i)
}

fn get<'a>(doc: &'a Value, tokens: &[String]) -> Option<&'a Value> {
    tokens.iter().try_fold(doc, |node, token| match node {
        Value::Object(map) => map.get(token),
        Value::Array(items) => index(token, items.len(), false)
            .ok()
            .and_then(|i| items.get(i)),
        _ => None,
    })
}

fn get_mut<'a>(doc: &'a mut Value, tokens: &[String]) -> Option<&'a mut Value> {
    tokens.iter().try_fold(doc, |node, token| match node {
        Value::Object(map) => map.get_mut(token),
        Value::Array(items) => {
            let i = index(token, items.len(), false).ok()?;
            items.get_mut(i)
        }
        _ => None,
    })
}

fn add(doc: &mut Value, path: &str, value: Value) -> Result<(), String> {
    let tokens = tokens(path)?;
    let Some((last, parents)) = tokens.split_last() else {
        *doc = value;
        return Ok(());
    };
    let parent = get_mut(doc, parents).ok_or_else(|| missing(path))?;
    match parent {
        Value::Object(map) => {
            map.insert(last.clone(), value);
            Ok(())
        }
        Value::Array(items) => {
            let i = index(last, items.len(), true)?;
            items.insert(i, value);
            Ok(())
        }
        _ => Err(format!("the parent of {path} is not an object or array")),
    }
}

fn remove(doc: &mut Value, path: &str) -> Result<Value, String> {
    let tokens = tokens(path)?;
    let Some((last, parents)) = tokens.split_last() else {
        return Err("the whole spec cannot be removed".to_owned());
    };
    let parent = get_mut(doc, parents).ok_or_else(|| missing(path))?;
    match parent {
        Value::Object(map) => map.remove(last).ok_or_else(|| missing(path)),
        Value::Array(items) => {
            let i = index(last, items.len(), false)?;
            Ok(items.remove(i))
        }
        _ => Err(missing(path)),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn op(json: Value) -> PatchOp {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn the_rfc_6902_appendix_examples_apply() {
        let doc = json!({ "foo": "bar", "baz": ["a", "c"], "q": { "bar": 2 } });
        let out = apply(
            &doc,
            &[
                op(json!({ "op": "add", "path": "/baz/1", "value": "b" })),
                op(json!({ "op": "add", "path": "/baz/-", "value": "d" })),
                op(json!({ "op": "replace", "path": "/foo", "value": "qux" })),
                op(json!({ "op": "move", "from": "/q/bar", "path": "/moved" })),
                op(json!({ "op": "copy", "from": "/baz/0", "path": "/first" })),
                op(json!({ "op": "remove", "path": "/q" })),
                op(json!({ "op": "test", "path": "/moved", "value": 2 })),
                op(json!({ "op": "add", "path": "/a~1b", "value": 1 })),
            ],
        )
        .unwrap();
        assert_eq!(
            out,
            json!({ "foo": "qux", "baz": ["a", "b", "c", "d"], "moved": 2, "first": "a", "a/b": 1 })
        );
    }

    /// RFC 6902 §4.6, C05-T11: a page writes `1400.0` as `1400`, and the test still holds.
    #[test]
    fn a_test_compares_numbers_by_value() {
        let doc: Value = serde_json::from_str(
            r#"{ "range": { "hz": [65.0, 1400.0] }, "big": 9007199254740993 }"#,
        )
        .unwrap();
        let test = |path: &str, value: Value| {
            apply(
                &doc,
                &[op(json!({ "op": "test", "path": path, "value": value }))],
            )
            .is_ok()
        };
        assert!(test("/range", json!({ "hz": [65, 1400] })));
        assert!(!test("/range", json!({ "hz": [65, 1400.5] })));
        assert!(!test("/range", json!({ "hz": [65] })));
        assert!(!test("/range", json!({ "hz": [65, "1400"] })));
        assert!(!test("/range", json!({ "hz": [65.5, 1400] })));
        // 2^53 + 1 and its neighbours: as f64 the first two are the same number.
        assert!(test("/big", json!(9_007_199_254_740_993_u64)));
        assert!(!test("/big", json!(9_007_199_254_740_992_u64)));
        assert!(!test("/big", json!(9_007_199_254_740_992.0)));
        assert!(!test("/big", json!(9_007_199_254_740_994_u64)));
    }

    #[test]
    fn a_failing_operation_changes_nothing() {
        let doc = json!({ "a": [1, 2] });
        for bad in [
            json!({ "op": "remove", "path": "/missing" }),
            json!({ "op": "replace", "path": "/a/5", "value": 0 }),
            json!({ "op": "add", "path": "/a/01", "value": 0 }),
            json!({ "op": "test", "path": "/a/0", "value": 9 }),
            json!({ "op": "move", "from": "/a", "path": "/a/0" }),
            json!({ "op": "add", "path": "nope", "value": 0 }),
        ] {
            let ops = [
                op(json!({ "op": "add", "path": "/b", "value": 1 })),
                op(bad.clone()),
            ];
            assert!(apply(&doc, &ops).is_err(), "{bad}");
        }
    }
}
