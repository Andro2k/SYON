//! De quién es la sesión de Twitch.

use crate::{ApiError, TokenManager, api::TwitchApi};

/// El nombre de usuario y el id de quien autorizó la sesión de `tokens`.
pub async fn own_account(tokens: &TokenManager) -> Result<(String, String), ApiError> {
    let token = tokens
        .access_token()
        .await
        .map_err(|_| ApiError::Unauthorized)?;
    let info = TwitchApi::new(tokens.client_id())?.validate(&token).await?;
    Ok((info.login, info.user_id))
}
