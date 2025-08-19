use std::error::Error;
use std::fs;
use std::io::{BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;

use crate::config::{Config, HttpMethod};
use hickory_resolver::{
    config::ResolverConfig,
    name_server::TokioConnectionProvider,
    proto::rr::{
        rdata::svcb::{SvcParamKey, SvcParamValue},
        RData, RecordType,
    },
    ResolveError, Resolver, TokioResolver,
};
use log::trace;
use rustls::{
    client::{EchConfig, EchGreaseConfig, EchMode, EchStatus},
    crypto::{
        aws_lc_rs,
        aws_lc_rs::hpke::ALL_SUPPORTED_SUITES,
        hpke::Hpke,
    },
    pki_types::{CertificateDer, EchConfigListBytes, ServerName},
    RootCertStore,
};
use rustls::pki_types::pem::PemObject;

/// Response from an ECH HTTP request
#[derive(Debug)]
pub struct EchResponse {
    pub status: String,
    pub headers: Vec<String>,
    pub body: Vec<u8>,
    pub ech_status: EchStatus,
}

impl EchResponse {
    pub fn body_as_string(&self) -> Result<String, std::string::FromUtf8Error> {
        String::from_utf8(self.body.clone())
    }
}

/// Builder for EchClient
pub struct EchClientBuilder {
    config: Config,
}

impl EchClientBuilder {
    pub fn new(outer_hostname: String, inner_hostname: String) -> Self {
        Self {
            config: Config::new(outer_hostname, inner_hostname),
        }
    }

    pub fn port(mut self, port: u16) -> Self {
        self.config = self.config.with_port(port);
        self
    }

    pub fn cloudflare_dns(mut self) -> Self {
        self.config = self.config.with_cloudflare_dns();
        self
    }

    pub fn grease(mut self) -> Self {
        self.config = self.config.with_grease();
        self
    }

    pub fn ech_config_file<S: Into<String>>(mut self, path: S) -> Self {
        self.config = self.config.with_ech_config_file(path.into());
        self
    }

    pub fn ca_file<S: Into<String>>(mut self, path: S) -> Self {
        self.config = self.config.with_ca_file(path.into());
        self
    }

    pub fn build(self) -> EchClient {
        EchClient::new(self.config)
    }
}

/// ECH-enabled HTTP client
pub struct EchClient {
    config: Config,
}

impl EchClient {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    pub fn builder(outer_hostname: String, inner_hostname: String) -> EchClientBuilder {
        EchClientBuilder::new(outer_hostname, inner_hostname)
    }

    /// Make an HTTP GET request
    pub async fn get(&self, path: &str) -> Result<EchResponse, Box<dyn Error>> {
        let mut config = self.config.clone();
        config.path = path.to_string();
        config.method = HttpMethod::Get;
        self.execute_request(config).await
    }

    /// Make an HTTP POST request
    pub async fn post(&self, path: &str, body: &str) -> Result<EchResponse, Box<dyn Error>> {
        let mut config = self.config.clone();
        config.path = path.to_string();
        config.method = HttpMethod::Post;
        config.body = Some(body.to_string());
        self.execute_request(config).await
    }

    /// Make an HTTP POST request with custom headers
    pub async fn post_with_headers(
        &self,
        path: &str,
        body: &str,
        headers: Vec<(String, String)>,
    ) -> Result<EchResponse, Box<dyn Error>> {
        let mut config = self.config.clone();
        config.path = path.to_string();
        config.method = HttpMethod::Post;
        config.body = Some(body.to_string());
        config.headers = headers;
        self.execute_request(config).await
    }

    /// Execute a request with the given configuration
    async fn execute_request(&self, config: Config) -> Result<EchResponse, Box<dyn Error>> {
        // Get ECH configuration
        let server_ech_configs = match (config.grease, &config.ech_config_file) {
            (true, Some(_)) => return Err("cannot specify both grease and ech_config_file".into()),
            (true, None) => {
                Vec::new() // Force the use of the GREASE ext by skipping ECH config lookup
            }
            (false, Some(path)) => {
                vec![read_ech_config(path)?]
            }
            (false, None) => {
                // Find raw ECH configs using DNS-over-HTTPS with Hickory DNS.
                let resolver_config = if config.use_cloudflare_dns {
                    ResolverConfig::cloudflare()
                } else {
                    ResolverConfig::google()
                };
                lookup_ech_configs(
                    &Resolver::builder_with_config(resolver_config, TokioConnectionProvider::default())
                        .build(),
                    &config.inner_hostname,
                    config.port,
                )
                .await?
            }
        };

        let ech_mode = match server_ech_configs.is_empty() {
            false => EchMode::from(
                server_ech_configs
                    .into_iter()
                    .find_map(|list| EchConfig::new(list, ALL_SUPPORTED_SUITES).ok())
                    .ok_or("no supported ECH configs")?,
            ),
            true => {
                let (public_key, _) = GREASE_HPKE_SUITE.generate_key_pair()?;
                EchMode::from(EchGreaseConfig::new(GREASE_HPKE_SUITE, public_key))
            }
        };

        // Set up root certificate store
        let root_store = match &config.ca_file {
            Some(file) => {
                let mut root_store = RootCertStore::empty();
                root_store.add_parsable_certificates(
                    CertificateDer::pem_file_iter(file)?
                        .map(|result| result.unwrap()),
                );
                root_store
            }
            None => RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.into(),
            },
        };

        // Construct a rustls client config with ECH enabled
        let mut tls_config =
            rustls::ClientConfig::builder_with_provider(aws_lc_rs::default_provider().into())
                .with_ech(ech_mode)?
                .with_root_certificates(root_store)
                .with_no_client_auth();

        // Allow using SSLKEYLOGFILE
        tls_config.key_log = Arc::new(rustls::KeyLogFile::new());
        let tls_config = Arc::new(tls_config);

        // The "inner" SNI that we're really trying to reach
        let server_name: ServerName<'static> = config.inner_hostname.clone().try_into()?;

        // Create TLS connection
        let mut conn = rustls::ClientConnection::new(tls_config, server_name)?;
        
        // Connect to the "outer" server
        let sock_addr = (config.outer_hostname.as_str(), config.port)
            .to_socket_addrs()?
            .next()
            .ok_or("cannot resolve hostname")?;
        let mut sock = TcpStream::connect(sock_addr)?;
        let mut tls = rustls::Stream::new(&mut conn, &mut sock);

        // Build HTTP request
        let request = build_http_request(&config)?;
        trace!("Request: {}", request);
        
        tls.write_all(request.as_bytes())?;
        
        // Ensure handshake is complete
        assert!(!tls.conn.is_handshaking());
        
        let ech_status = tls.conn.ech_status();
        
        // Read response
        let mut response_data = Vec::new();
        tls.read_to_end(&mut response_data)?;
        
        // Parse HTTP response
        let response_str = String::from_utf8_lossy(&response_data);
        let (status, headers, body) = parse_http_response(&response_str);

        Ok(EchResponse {
            status,
            headers,
            body: body.into_bytes(),
            ech_status,
        })
    }
}

/// Build HTTP request string based on configuration
fn build_http_request(config: &Config) -> Result<String, Box<dyn Error>> {
    let host = config.host.as_ref().unwrap_or(&config.inner_hostname);
    let method_str = match config.method {
        HttpMethod::Get => "GET",
        HttpMethod::Post => "POST",
    };

    let mut request = format!(
        "{} /{} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAccept-Encoding: identity\r\n",
        method_str, config.path, host
    );

    // Add custom headers
    for (key, value) in &config.headers {
        request.push_str(&format!("{}: {}\r\n", key, value));
    }

    // Add content for POST requests
    if let HttpMethod::Post = config.method {
        if let Some(body) = &config.body {
            request.push_str(&format!("Content-Length: {}\r\n", body.len()));
            if !config.headers.iter().any(|(k, _)| k.to_lowercase() == "content-type") {
                request.push_str("Content-Type: application/x-www-form-urlencoded\r\n");
            }
            request.push_str("\r\n");
            request.push_str(body);
        } else {
            request.push_str("Content-Length: 0\r\n\r\n");
        }
    } else {
        request.push_str("\r\n");
    }

    Ok(request)
}

/// Parse HTTP response into status, headers, and body
fn parse_http_response(response: &str) -> (String, Vec<String>, String) {
    let mut lines = response.lines();
    let status = lines.next().unwrap_or("HTTP/1.1 200 OK").to_string();
    
    let mut headers = Vec::new();
    let mut body_lines = Vec::new();
    let mut in_body = false;
    
    for line in lines {
        if in_body {
            body_lines.push(line);
        } else if line.is_empty() {
            in_body = true;
        } else {
            headers.push(line.to_string());
        }
    }
    
    let body = body_lines.join("\n");
    (status, headers, body)
}

/// Collect up all `EchConfigListBytes` found in the HTTPS record(s) for a given domain name/port.
async fn lookup_ech_configs(
    resolver: &TokioResolver,
    domain: &str,
    port: u16,
) -> Result<Vec<EchConfigListBytes<'static>>, ResolveError> {
    // For non-standard ports, lookup the ECHConfig using port-prefix naming
    // See: https://datatracker.ietf.org/doc/html/rfc9460#section-9.1
    let qname_to_lookup = match port {
        443 => domain.to_owned(),
        port => format!("_{port}._https.{domain}"),
    };

    let lookup = resolver
        .lookup(qname_to_lookup, RecordType::HTTPS)
        .await?;

    let mut ech_config_lists = Vec::new();
    for r in lookup.record_iter() {
        let RData::HTTPS(svcb) = r.data() else {
            continue;
        };

        ech_config_lists.extend(
            svcb.svc_params()
                .iter()
                .find_map(|sp| match sp {
                    (SvcParamKey::EchConfigList, SvcParamValue::EchConfigList(e)) => {
                        Some(EchConfigListBytes::from(e.clone().0))
                    }
                    _ => None,
                }),
        )
    }

    Ok(ech_config_lists)
}

/// Read ECH config from file
fn read_ech_config(path: &str) -> Result<EchConfigListBytes<'static>, Box<dyn Error>> {
    let file = fs::File::open(path)
        .map_err(|err| format!("cannot open ECH file {path}: {err}"))?;
    let mut reader = BufReader::new(file);
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|err| format!("cannot read ECH file {path}: {err}"))?;
    Ok(EchConfigListBytes::from(bytes))
}

/// A HPKE suite to use for GREASE ECH.
static GREASE_HPKE_SUITE: &dyn Hpke = aws_lc_rs::hpke::DH_KEM_X25519_HKDF_SHA256_AES_128;
