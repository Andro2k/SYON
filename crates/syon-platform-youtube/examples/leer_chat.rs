//! Imprime el chat de un directo: `cargo run -p syon-platform-youtube --example leer_chat -- <enlace>`.

use syon_platform_youtube::{ChatError, LiveChat};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), ChatError> {
    let video = std::env::args().nth(1).ok_or(ChatError::InvalidVideo)?;
    let mut chat = LiveChat::connect(&video).await?;
    loop {
        for message in chat.next_messages().await? {
            let amount = message
                .amount
                .map(|a| format!(" [{a}]"))
                .unwrap_or_default();
            println!("{}{amount}: {}", message.author, message.text);
        }
    }
}
