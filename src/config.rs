use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HttpMethod {
    Get,
    Post,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub outer_hostname: String,
    pub inner_hostname: String,
    pub port: u16,
    pub path: String,
    pub host: Option<String>,
    pub use_cloudflare_dns: bool,
    pub grease: bool,
    pub ech_config_file: Option<String>,
    pub ca_file: Option<String>,
    pub method: HttpMethod,
    pub body: Option<String>,
    pub headers: Vec<(String, String)>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            outer_hostname: String::new(),
            inner_hostname: String::new(),
            port: 443,
            path: "ech-check.php".to_string(),
            host: None,
            use_cloudflare_dns: false,
            grease: false,
            ech_config_file: None,
            ca_file: None,
            method: HttpMethod::Get,
            body: None,
            headers: Vec::new(),
        }
    }
}

impl Config {
    pub fn new(outer_hostname: String, inner_hostname: String) -> Self {
        Self {
            outer_hostname,
            inner_hostname,
            ..Default::default()
        }
    }

    pub fn with_port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    pub fn with_path(mut self, path: String) -> Self {
        self.path = path;
        self
    }

    pub fn with_host(mut self, host: String) -> Self {
        self.host = Some(host);
        self
    }

    pub fn with_cloudflare_dns(mut self) -> Self {
        self.use_cloudflare_dns = true;
        self
    }

    pub fn with_grease(mut self) -> Self {
        self.grease = true;
        self
    }

    pub fn with_ech_config_file(mut self, path: String) -> Self {
        self.ech_config_file = Some(path);
        self
    }

    pub fn with_ca_file(mut self, path: String) -> Self {
        self.ca_file = Some(path);
        self
    }

    pub fn with_method(mut self, method: HttpMethod) -> Self {
        self.method = method;
        self
    }

    pub fn with_body(mut self, body: String) -> Self {
        self.body = Some(body);
        self
    }

    pub fn with_header(mut self, key: String, value: String) -> Self {
        self.headers.push((key, value));
        self
    }

    pub fn with_headers(mut self, headers: Vec<(String, String)>) -> Self {
        self.headers = headers;
        self
    }
}
