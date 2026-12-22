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
        bail!("`tg-mcp login` питає код і пароль, тому його треба запускати в терміналі");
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
            println!("Вхід уже виконано, нічого робити не треба.");
            return Ok(());
        }
        client.disconnect();
    }

    let session = Arc::new(MemorySession::default());
    let client = connect(session.clone(), config.api_id);
    let phone = prompt("Номер телефону в міжнародному форматі (+380…): ")?;
    let token = client
        .request_login_code(&phone, &config.api_hash)
        .await
        .map_err(|e| anyhow::anyhow!(explain(&e)))?;

    let mut tries = 0;
    let user = loop {
        tries += 1;
        let code = prompt("Код із Telegram: ")?;
        match client.sign_in(&token, &code).await {
            Ok(user) => break user,
            Err(SignInError::PasswordRequired(token)) => break password(&client, token).await?,
            Err(SignInError::InvalidCode) if tries < TRIES => println!("Код не підходить."),
            Err(e) => bail!(sign_in_error(&e)),
        }
    };

    session::save_login(&session, paths)?;
    println!("Готово: {}. Сесію збережено в {}", user.full_name(), paths.session.display());
    Ok(())
}

async fn password(client: &Client, mut token: PasswordToken) -> Result<User> {
    let mut tries = 0;
    loop {
        tries += 1;
        let hint = token.hint().map(|h| format!(" (підказка: {h})")).unwrap_or_default();
        let password = rpassword::prompt_password(format!("Пароль 2FA{hint}: "))
            .context("не вдалося прочитати пароль")?;
        match client.check_password(token, password).await {
            Ok(user) => return Ok(user),
            Err(SignInError::InvalidPassword(next)) if tries < TRIES => {
                println!("Пароль не підходить.");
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
        SignInError::InvalidCode => "код не підходить; почніть спочатку".into(),
        SignInError::InvalidPassword(_) => "пароль не підходить; почніть спочатку".into(),
        SignInError::SignUpRequired => "для цього номера немає акаунта Telegram".into(),
        SignInError::Other(e) => explain(e),
        SignInError::PasswordRequired(_) => "потрібен пароль 2FA".into(),
    }
}

fn prompt(text: &str) -> Result<String> {
    print!("{text}");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    let line = line.trim().to_owned();
    if line.is_empty() {
        bail!("вхід скасовано");
    }
    Ok(line)
}
