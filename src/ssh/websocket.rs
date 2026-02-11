pub fn is_websocket_upgrade(headers: &[(String, String)]) -> bool {
    let mut has_upgrade = false;
    let mut has_connection_upgrade = false;

    for (name, value) in headers {
        if name.eq_ignore_ascii_case("upgrade") && value.eq_ignore_ascii_case("websocket") {
            has_upgrade = true;
        }

        if name.eq_ignore_ascii_case("connection")
            && value
                .split(',')
                .any(|v| v.trim().eq_ignore_ascii_case("upgrade"))
        {
            has_connection_upgrade = true;
        }
    }

    has_upgrade && has_connection_upgrade
}

#[cfg(test)]
mod tests {
    use super::is_websocket_upgrade;

    #[test]
    fn test_detect_websocket_upgrade() {
        let headers = vec![
            ("Upgrade".to_string(), "websocket".to_string()),
            ("Connection".to_string(), "Upgrade".to_string()),
        ];
        assert!(is_websocket_upgrade(&headers));
    }

    #[test]
    fn test_not_websocket() {
        let headers = vec![("Content-Type".to_string(), "application/json".to_string())];
        assert!(!is_websocket_upgrade(&headers));
    }
}
