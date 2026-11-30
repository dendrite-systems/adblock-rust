#[cfg(test)]
mod tests {
    use super::super::*;

    fn build_request(
        raw_type: &str,
        url: &str,
        schema: &str,
        hostname: &str,
        domain: &str,
        source_hostname: &str,
        source_domain: &str,
    ) -> Request {
        let third_party = source_domain != domain;

        Request::from_detailed_parameters(
            raw_type,
            url,
            schema,
            hostname,
            domain,
            source_hostname,
            source_domain,
            third_party,
            url.to_string(),
            None,
        )
    }

    #[test]
    fn new_works() {
        let simple_example = build_request(
            "document",
            "https://example.com/ad",
            "https",
            "example.com",
            "example.com",
            "example.com",
            "example.com",
        );
        assert!(simple_example.is_https);
        assert!(simple_example.is_supported);
        assert!(!simple_example.is_third_party);
        assert_eq!(simple_example.request_type, RequestType::Document);
        assert_eq!(
            simple_example.source_hostname_hashes,
            Some(vec![
                utils::fast_hash("example.com"),
                utils::fast_hash("com"),
                utils::fast_hash("example.*"),
            ]),
        );

        let unsupported_example = build_request(
            "document",
            "file://example.com/ad",
            "file",
            "example.com",
            "example.com",
            "example.com",
            "example.com",
        );
        assert!(!unsupported_example.is_https);
        assert!(!unsupported_example.is_http);
        assert!(!unsupported_example.is_supported);

        let first_party = build_request(
            "document",
            "https://subdomain.example.com/ad",
            "https",
            "subdomain.example.com",
            "example.com",
            "example.com",
            "example.com",
        );
        assert!(first_party.is_https);
        assert!(first_party.is_supported);
        assert!(!first_party.is_third_party);

        let third_party = build_request(
            "document",
            "https://subdomain.anotherexample.com/ad",
            "https",
            "subdomain.anotherexample.com",
            "anotherexample.com",
            "example.com",
            "example.com",
        );
        assert!(third_party.is_https);
        assert!(third_party.is_supported);
        assert!(third_party.is_third_party);

        let websocket = build_request(
            "document",
            "wss://subdomain.anotherexample.com/ad",
            "wss",
            "subdomain.anotherexample.com",
            "anotherexample.com",
            "example.com",
            "example.com",
        );
        assert!(!websocket.is_https);
        assert!(!websocket.is_https);
        assert!(websocket.is_supported);
        assert!(websocket.is_third_party);
        assert_eq!(websocket.request_type, RequestType::Websocket);

        let assumed_https = build_request(
            "document",
            "//subdomain.anotherexample.com/ad",
            "",
            "subdomain.anotherexample.com",
            "anotherexample.com",
            "example.com",
            "example.com",
        );
        assert!(assumed_https.is_https);
        assert!(!assumed_https.is_http);
        assert!(assumed_https.is_supported);
    }

    fn tokenize(tokens: &[&str], extra_tokens: &[utils::Hash]) -> Vec<utils::Hash> {
        let mut tokens: Vec<_> = tokens.iter().map(|t| utils::fast_hash(t)).collect();
        tokens.extend(extra_tokens);
        tokens
    }

    #[test]
    fn tokens_works() {
        let simple_example = build_request(
            "document",
            "https://subdomain.example.com/ad",
            "https",
            "subdomain.example.com",
            "example.com",
            "subdomain.example.com",
            "example.com",
        );
        assert_eq!(
            simple_example
                .source_hostname_hashes
                .as_ref()
                .unwrap()
                .as_slice(),
            tokenize(
                &[
                    "subdomain.example.com",
                    "example.com",
                    "com",
                    "subdomain.example.*",
                    "example.*",
                ],
                &[]
            )
            .as_slice()
        );
        let tokens = simple_example.get_tokens();
        assert_eq!(
            tokens.as_slice(),
            tokenize(&["https", "subdomain", "example", "com", "ad"], &[0]).as_slice()
        )
    }

    #[test]
    fn parses_urls() {
        let parsed = Request::new(
            "https://subdomain.example.com/ad",
            "https://example.com/",
            "document",
            "",
        )
        .unwrap();
        assert!(parsed.is_https);
        assert!(parsed.is_supported);
        assert!(!parsed.is_third_party);
        assert_eq!(parsed.request_type, RequestType::Document);

        // assert_eq!(parsed.domain, "example.com");
        assert_eq!(parsed.hostname, "subdomain.example.com");

        // assert_eq!(parsed.source_domain, "example.com");
        assert_eq!(
            parsed.source_hostname_hashes,
            Some(vec![
                utils::fast_hash("example.com"),
                utils::fast_hash("com"),
                utils::fast_hash("example.*"),
            ]),
        );
        // assert_eq!(parsed.source_hostname, "example.com");

        let bad_url = Request::new(
            "subdomain.example.com/ad",
            "https://example.com/",
            "document",
            "",
        );
        assert_eq!(bad_url.err(), Some(RequestError::HostnameParseError));
    }

    fn source_hashes(request: &Request) -> Vec<utils::Hash> {
        request.source_hostname_hashes.clone().unwrap_or_default()
    }

    #[test]
    fn source_hostname_hashes_include_entities() {
        let hashes = |names: &[&str]| -> Vec<utils::Hash> {
            names.iter().map(|name| utils::fast_hash(name)).collect()
        };

        // `Request::new` resolves the source's registrable domain while parsing it.
        let request = Request::new(
            "https://cdn.example.net/ad.js",
            "https://www.google.co.uk/search",
            "script",
            "",
        )
        .unwrap();
        assert_eq!(
            source_hashes(&request),
            hashes(&[
                "www.google.co.uk",
                "google.co.uk",
                "co.uk",
                "uk",
                "www.google.*",
                "google.*",
            ])
        );

        // `Request::preparsed` asks the domain resolver itself.
        let request = Request::preparsed(
            "https://cdn.example.net/ad.js",
            "cdn.example.net",
            "a.b.google.com",
            "script",
            true,
            "get",
        );
        assert_eq!(
            source_hashes(&request),
            hashes(&[
                "a.b.google.com",
                "b.google.com",
                "google.com",
                "com",
                "a.b.google.*",
                "b.google.*",
                "google.*",
            ])
        );

        // The entity is built from the registrable domain, so `google.evil.biz` is not `google.*`.
        let request = Request::preparsed(
            "https://cdn.example.net/ad.js",
            "cdn.example.net",
            "google.evil.biz",
            "script",
            true,
            "get",
        );
        assert!(!source_hashes(&request).contains(&utils::fast_hash("google.*")));
        assert!(source_hashes(&request).contains(&utils::fast_hash("google.evil.*")));

        // IP addresses and single-label hosts have no entity forms.
        for host in ["127.0.0.1", "[::1]", "localhost"] {
            let request = Request::preparsed(
                "https://cdn.example.net/ad.js",
                "cdn.example.net",
                host,
                "script",
                true,
                "get",
            );
            assert!(
                !source_hashes(&request).iter().any(|h| hashes(&[
                    "127.0.*",
                    "0.0.1.*",
                    "1.*",
                    "localhost.*",
                    "[::1].*"
                ])
                .contains(h)),
                "{host}"
            );
            assert_eq!(
                source_hashes(&request).first(),
                Some(&utils::fast_hash(host))
            );
        }
    }

    #[test]
    fn parse_method_works() {
        assert_eq!(
            Request::new("https://example.com", "https://example.com", "xhr", "get")
                .unwrap()
                .method,
            Some(RequestMethod::Get),
        );
        assert_eq!(
            Request::new("https://example.com", "https://example.com", "xhr", "PUT")
                .unwrap()
                .method,
            Some(RequestMethod::Put),
        );
        assert_eq!(
            Request::new("https://example.com", "https://example.com", "xhr", "TRACE")
                .unwrap()
                .method,
            Some(RequestMethod::Other),
        );
        assert_eq!(
            Request::new("https://example.com", "https://example.com", "xhr", "")
                .unwrap()
                .method,
            None,
        );
    }

    #[test]
    fn fuzzing_errors() {
        {
            let parsed = Request::new("https://߶", "https://example.com", "other", "");
            assert!(parsed.is_ok());
        }
        {
            let parsed = Request::new(
                &format!("https://{}", std::str::from_utf8(&[9, 9, 64]).unwrap()),
                "https://example.com",
                "other",
                "",
            );
            assert!(parsed.is_err());
        }
    }
}
