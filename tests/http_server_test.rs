// Migrated from aria2 HttpServerTest.cc
//
// The C++ test spins up a real socket pair; the Rust port feeds the raw
// request bytes directly into the byte-oriented HttpServer, which mirrors
// the C++ receiveRequest()/authenticate() semantics without sockets.

use aria2_rs::http::server::HttpServer;

/// Performs an HTTP request against a fresh server, mirroring the C++
/// anonymous-namespace helper `performHttpRequest`.
fn perform_request(request: &str) -> HttpServer {
    let mut server = HttpServer::new();
    assert!(server.receive_request_str(request).unwrap());
    server
}

#[cfg(test)]
mod tests {
    use super::*;

    // CPPUNIT_TEST(testHttpBasicAuth);
    #[test]
    fn test_http_basic_auth() {
        {
            // Default is no auth
            let req = perform_request("GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\n\r\n");
            assert!(req.authenticate());
        }

        {
            // Empty user-name and password should come out as no auth.
            let mut req = perform_request("GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\n\r\n");
            req.set_username_password("", "");
            assert!(req.authenticate());
        }

        {
            // Empty user-name but set password should also come out as no auth.
            let mut req = perform_request("GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\n\r\n");
            req.set_username_password("", "pass");
            assert!(req.authenticate());
        }

        {
            // Client provided credentials should be ignored when there is no auth.
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic dXNlcjpwYXNz\r\n\r\n",
            );
            req.set_username_password("", "pass");
            assert!(req.authenticate());
        }

        {
            // Correct client provided credentials should match.
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic dXNlcjpwYXNz\r\n\r\n",
            );
            req.set_username_password("user", "pass");
            assert!(req.authenticate());
        }

        {
            // Correct client provided credentials should match (2).
            // Embedded nulls
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic dXNlcgBudWxsOnBhc3MAbnVsbA==\r\n\r\n",
            );
            req.set_username_password("user\0null", "pass\0null");
            assert!(req.authenticate());
        }

        {
            // Correct client provided credentials should match (3).
            // Embedded, leading nulls
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic AHVzZXI6AHBhc3M=\r\n\r\n",
            );
            req.set_username_password("\0user", "\0pass");
            assert!(req.authenticate());
        }

        {
            // Correct client provided credentials should match (4).
            // Whitespace
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic IHVzZXIJOgpwYXNzDQ==\r\n\r\n",
            );
            req.set_username_password(" user\t", "\npass\r");
            assert!(req.authenticate());
        }

        {
            // Wrong client provided credentials should NOT match.
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic dXNlcjpwYXNz\r\n\r\n",
            );
            req.set_username_password("user", "pass2");
            assert!(!req.authenticate());
        }

        {
            // Wrong client provided credentials should NOT match (2).
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic dXNlcjpwYXNz\r\n\r\n",
            );
            req.set_username_password("user2", "pass");
            assert!(!req.authenticate());
        }

        {
            // Wrong client provided credentials should NOT match (3).
            // Embedded null in pass config.
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic dXNlcjpwYXNz\r\n\r\n",
            );
            req.set_username_password("user", "pass\0three");
            assert!(!req.authenticate());
        }

        {
            // Wrong client provided credentials should NOT match (4).
            // Embedded null in user config.
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic dXNlcjpwYXNz\r\n\r\n",
            );
            req.set_username_password("user\0four", "pass");
            assert!(!req.authenticate());
        }

        {
            // Wrong client provided credentials should NOT match (5).
            // Embedded null in http auth.
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic dXNlcjpwYXNzAHRocmVl\r\n\r\n",
            );
            req.set_username_password("user", "pass");
            assert!(!req.authenticate());
        }

        {
            // Wrong client provided credentials should NOT match (6).
            // Embedded null in http auth.
            // Embedded, leading nulls
            let mut req = perform_request(
                "GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\nAuthorization: Basic AHVzZXI6AHBhc3M=\r\n\r\n",
            );
            req.set_username_password("\0user5", "\0pass");
            assert!(!req.authenticate());
        }

        {
            // When there is a user and password, the client must actually provide auth.
            let mut req = perform_request("GET / HTTP/1.1\r\nUser-Agent: aria2-test\r\n\r\n");
            req.set_username_password("user", "pass");
            assert!(!req.authenticate());
        }
    }
}