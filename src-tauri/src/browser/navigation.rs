use tauri::Url;

pub(super) fn allowed(url: &Url, dev_origin: Option<&Url>) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_end_matches('.');
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || matches!(
            host,
            "tauri.localhost" | "asset.localhost" | "ipc.localhost"
        )
    {
        return false;
    }
    !dev_origin.is_some_and(|dev| {
        fn loopback(host: &str) -> bool {
            host == "localhost"
                || host.ends_with(".localhost")
                || host == "[::1]"
                || host
                    .parse::<std::net::Ipv4Addr>()
                    .is_ok_and(|ip| ip.is_loopback())
        }
        let original = dev.host_str().unwrap_or("").trim_end_matches('.');
        url.port_or_known_default() == dev.port_or_known_default()
            && (host == original || (loopback(original) && loopback(host)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_tabs_exclude_the_assistant_and_its_protocols() {
        let dev = Url::parse("http://127.0.0.1:1432").unwrap();
        for address in [
            "tauri://localhost/index.html",
            "file:///test.png",
            "javascript:undefined",
            "http://tauri.localhost./",
            "https://asset.localhost/",
            "http://ipc.localhost/",
            "http://localhost:1432/",
            "http://[::1]:1432/",
            "http://127.1:1432/",
            "https://user:secret@example.com/",
        ] {
            assert!(
                !allowed(&Url::parse(address).unwrap(), Some(&dev)),
                "{address}"
            );
        }
        for address in ["https://example.com", "http://localhost:8123"] {
            assert!(
                allowed(&Url::parse(address).unwrap(), Some(&dev)),
                "{address}"
            );
        }
    }
}
