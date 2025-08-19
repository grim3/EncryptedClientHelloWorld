use std::error::Error;
use echw::EchClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    // Create an ECH client
    let client = EchClient::builder(
        "public.test.defo.ie".to_string(),
        "min-ng.test.defo.ie".to_string(),
    )
    .port(443)
    .build();

    // Make a simple GET request
    println!("Making GET request to path: echstat.php...");
    match client.get("echstat.php?format=json").await {
        Ok(response) => {
            println!("✅ GET Request successful!");
            println!("Status: {}", response.status);
            println!("ECH Status: {:?}", response.ech_status);
            
            if let Ok(body) = response.body_as_string() {
                if body.contains("SSL_ECH_STATUS") {
                    println!("📋 Response contains ECH status info");
                }
                println!("📄 Response body preview: {}", 
                    body.chars().take(200).collect::<String>());
            }
        }
        Err(e) => {
            eprintln!("❌ GET request failed: {}", e);
        }
    }

    Ok(())
}
