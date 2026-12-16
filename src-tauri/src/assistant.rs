//! Model discovery is a bounded GET, not a general HTTP proxy. The configured
//! endpoint comes from the editor, never from a model response or project file.
use std::time::Duration;

const MAX_BYTES: usize = 4 * 1024 * 1024;

fn model_list_url(address: &str, port: u16) -> Result<reqwest::Url, String> {
    if port == 0 || address.is_empty() || address.len() > 512 || address.trim() != address {
        return Err("Неверный адрес или порт сервера модели.".into());
    }
    let input = if address.contains("://") { address.to_string() } else { format!("http://{address}") };
    let authority = input.split_once("://").map(|(_, rest)| rest).unwrap_or("")
        .split(|c| c == '/' || c == '?' || c == '#').next().unwrap_or("");
    let explicit_port = if authority.starts_with('[') { !authority.ends_with(']') } else { authority.contains(':') };
    let mut url = reqwest::Url::parse(&input).map_err(|_| "Неверный адрес сервера модели.".to_string())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none()
        || !url.username().is_empty() || url.password().is_some() || url.port().is_some()
        || url.path() != "/" || url.query().is_some() || url.fragment().is_some() || explicit_port
    {
        return Err("Укажите только адрес сервера без пути, порта и учётных данных.".into());
    }
    url.set_port(Some(port)).map_err(|_| "Неверный порт сервера модели.".to_string())?;
    url.set_path("/v1/models");
    Ok(url)
}

/// Only the project owner performs network requests; detached views invoke the
/// owner, so project data and child-controlled URLs never select the endpoint.
#[tauri::command]
pub async fn assistant_discover_models(window: tauri::WebviewWindow, address: String, port: u16) -> Result<String, String> {
    if window.label() != "main" { return Err("Только основной редактор может подключаться к модели.".into()); }
    let url = model_list_url(&address, port)?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .build().map_err(|_| "Не удалось создать соединение с моделью.".to_string())?;
    let mut response = client.get(url).send().await.map_err(|error| {
        if error.is_timeout() { "Время ожидания сервера модели истекло." } else { "Не удалось подключиться к серверу модели." }.to_string()
    })?;
    if !response.status().is_success() { return Err(format!("Сервер модели вернул HTTP {}.", response.status().as_u16())); }
    if response.content_length().is_some_and(|length| length > MAX_BYTES as u64) { return Err("Ответ сервера модели слишком велик.".into()); }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "Ошибка чтения ответа сервера модели.".to_string())? {
        if chunk.len() > MAX_BYTES.saturating_sub(bytes.len()) { return Err("Ответ сервера модели слишком велик.".into()); }
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes).map_err(|_| "Ответ сервера модели не является UTF-8.".into())
}

#[cfg(test)]
mod tests {
    use super::model_list_url;
    #[test]
    fn endpoint_accepts_host_and_rejects_unsafe_urls() {
        assert_eq!(model_list_url("127.0.0.1", 1234).unwrap().as_str(), "http://127.0.0.1:1234/v1/models");
        for address in ["file:///tmp/x", "http://u:p@host", "http://host:5000", "http://host:80", "http://host/path", "http://host/?q=x"] {
            assert!(model_list_url(address, 1234).is_err(), "{address}");
        }
        assert!(model_list_url("localhost", 0).is_err());
    }
}
