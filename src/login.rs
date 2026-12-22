//! Interactive sign-in. The user runs it in a terminal; the server itself never signs in.

use std::io::{IsTerminal as _, Write as _};
use std::sync::Arc;

use anyhow::{Context as _, Result, bail};
use grammers_client::client::PasswordToken;
use grammers_client::peer::User;
use grammers_client::{Client, SignInError};
use grammers_mtsender::SenderPool;
use grammers_session::storages::MemorySession;

use crate::config::{Config, Paths};
use crate::session;
use crate::telegram::{connection_params, explain, is_dead_session};

const TRIES: usize = 3;

pub async fn run(paths: &Paths) -> Result<()> {
    if !std::io::stdin().is_terminal() {
        bail!("`tg-mcp login` asks for a code and a password, so run it in a terminal");
    }
    let config = Config::load(&paths.config)?;

    if let Ok(saved) = session::load(paths) {
        let client = connect(Arc::new(saved), config.api_id);
        // A revoked key means "sign in again", even when Telegram does not answer with 401.
        let authorized = match client.is_authorized().await {
            Ok(authorized) => authorized,
            Err(e) if is_dead_session(&e) => false,
            Err(e) => bail!(explain(&e)),
        };
        if authorized {
            println!("Already logged in, nothing to do.");
            return Ok(());
        }
        client.disconnect();
    }

    let session = Arc::new(MemorySession::default());
    let client = connect(session.clone(), config.api_id);
    let phone = prompt("Phone number in international format (+380…): ")?;
    let token = client
        .request_login_code(&phone, &config.api_hash)
        .await
        .map_err(|e| anyhow::anyhow!(explain(&e)))?;

    let mut tries = 0;
    let user = loop {
        tries += 1;
        let code = prompt("Code from Telegram: ")?;
        match client.sign_in(&token, &code).await {
            Ok(user) => break user,
            Err(SignInError::PasswordRequired(token)) => break password(&client, token).await?,
            Err(SignInError::InvalidCode) if tries < TRIES => println!("Wrong code."),
            Err(e) => bail!(sign_in_error(&e)),
        }
    };

    session::save_login(&session, paths)?;
    println!("Done: {}. Session saved to {}", user.full_name(), paths.session.display());
    Ok(())
}

async fn password(client: &Client, mut token: PasswordToken) -> Result<User> {
    let mut tries = 0;
    loop {
        tries += 1;
        let hint = token.hint().map(|h| format!(" (hint: {h})")).unwrap_or_default();
        let password = rpassword::prompt_password(format!("2FA password{hint}: "))
            .context("could not read the password")?;
        match client.check_password(token, password).await {
            Ok(user) => return Ok(user),
            Err(SignInError::InvalidPassword(next)) if tries < TRIES => {
                println!("Wrong password.");
                token = next;
            }
            Err(e) => bail!(sign_in_error(&e)),
        }
    }
}

fn connect(session: Arc<MemorySession>, api_id: i32) -> Client {
    let SenderPool { runner, handle, .. } =
        SenderPool::with_configuration(session, api_id, connection_params());
    tokio::spawn(runner.run());
    Client::new(handle)
}

fn sign_in_error(error: &SignInError) -> String {
    match error {
        SignInError::InvalidCode => "wrong code; start over".into(),
        SignInError::InvalidPassword(_) => "wrong password; start over".into(),
        SignInError::SignUpRequired => "there is no Telegram account for this number".into(),
        SignInError::Other(e) => explain(e),
        SignInError::PasswordRequired(_) => "a 2FA password is required".into(),
    }
}

fn prompt(text: &str) -> Result<String> {
    print!("{text}");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    let line = line.trim().to_owned();
    if line.is_empty() {
        bail!("login cancelled");
    }
    Ok(line)
}
