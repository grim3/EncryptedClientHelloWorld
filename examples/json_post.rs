use std::error::Error;
use echw::EchClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    // Create an ECH client with GREASE mode (for testing)
    let client = EchClient::builder(
        "public.test.defo.ie".to_string(),
        "min-ng.test.defo.ie".to_string(),
    )
    .port(443)
    .grease() // Use GREASE ECH for testing
    .build();

    // Prepare JSON data for POST request
    let json_data = r#"{
        "message": "Hello from ECH client!",
        "timestamp": "2025-01-17T12:00:00Z",
        "test_data": {
            "field1": "value1",
            "field2": 42
        }
    }"#;

    // Custom headers for JSON POST
    let headers = vec![
        ("Content-Type".to_string(), "application/json".to_string()),
        ("Accept".to_string(), "application/json".to_string()),
        ("User-Agent".to_string(), "echw-client/0.1.0".to_string()),
    ];

    println!("Making POST request with JSON data...");
    match client.post_with_headers("api/test", json_data, headers).await {
        Ok(response) => {
            println!("✅ POST Request successful!");
            println!("Status: {}", response.status);
            println!("ECH Status: {:?}", response.ech_status);
            
            // Print response headers
            println!("📋 Response Headers:");
            for header in &response.headers {
                println!("  {}", header);
            }
            
            // Print response body
            if let Ok(body) = response.body_as_string() {
                println!("📄 Response Body:");
                println!("{}", body);
            }
        }
        Err(e) => {
            eprintln!("❌ POST request failed: {}", e);
        }
    }

    Ok(())
}
