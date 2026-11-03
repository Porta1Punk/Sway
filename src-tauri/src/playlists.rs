use serde_json::Value;
pub fn can_read(metadata: &Value) -> bool {
    metadata.get("items").is_some_and(|v| !v.is_null())
        || metadata["collaborative"].as_bool() == Some(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn permissions() {
        assert!(!can_read(&json!({"name":"saved"})));
        assert!(!can_read(&json!({"items":null})));
        assert!(can_read(&json!({"items":{"total":3}})));
        assert!(can_read(&json!({"collaborative":true})));
    }
}
