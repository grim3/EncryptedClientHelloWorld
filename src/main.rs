use std::error::Error;

use echw::{EchClient, HttpMethod};

/// ```text
/// # ECHW - Encrypted Client Hello Wrapper
/// Library for making HTTP requests with Encrypted Client Hello (ECH) support
/// 
/// Example usage:
/// - outer hostname: public.test.defo.ie  
/// - inner hostname: min-ng.test.defo.ie
/// ```

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // Initialize logging
    // env_logger::Builder::new()
    //     .parse_filters("trace")
    //     .init();
    
    let client = EchClient::builder(
        "public.test.defo.ie".to_string(),
        "min-ng.test.defo.ie".to_string(),
    )
    .port(443)
    .build();

    match client.get("echstat.php?format=json").await {
        Ok(response) => {
            if let Ok(body) = response.body_as_string() {
                println!("Response body: {}", body);
            }
        }
        Err(e) => {
            eprintln!("GET request failed: {}", e);
        }
    }

    // let post_data = r#"{"test": "data"}"#;
    // let headers = vec![
    //     ("Content-Type".to_string(), "application/json".to_string()),
    // ];
    
    // match client.post_with_headers("test-endpoint", post_data, headers).await {
    //     Ok(response) => {
    //         if let Ok(body) = response.body_as_string() {
    //             println!("Response body: {}", body);
    //         }
    //     }
    //     Err(e) => {
    //         eprintln!("POST request failed: {}", e);
    //     }
    //}

    Ok(())
}