use std::time::Duration;

use reqwest::{Client, Request, RequestBuilder, Response, StatusCode};
use rusqlite::Connection;
use serde::Deserialize;

use super::{AppointmentFeed, ServicePush};
use crate::backend::db::tables::shop_settings::{self, WebSettings};

/// The header in which the API key is sent, checked by the web backend.
const API_KEY_HEADER: &str = "X-Api-Key";

/// Time a call may take before it fails, so a wrong address does not keep app
/// waiting.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The part of the web portal's error responses shown to the user.
#[derive(Deserialize)]
struct PortalErrorBody {
  message: String,
}

/// Calls the web portal's `/api/desktop` routes, authenticated with its API key.
///
/// Address and key come from shop settings (Q51), read each time a client is
/// made (see [`WebPortalClient::from_database`]).
#[derive(Debug, Clone)]
pub struct WebPortalClient {
  http: Client,
  base_url: String,
  api_key: String,
}

impl WebPortalClient {
  pub fn new(base_url: &str, api_key: &str) -> Self {
    Self {
      http: Client::builder()
        .timeout(TIMEOUT)
        .build()
        .unwrap_or_default(),
      base_url: base_url.trim().trim_end_matches('/').to_string(),
      api_key: api_key.trim().to_string(),
    }
  }

  /// A client for saved address and key, or `None` when one of them is
  /// missing: web portal is not set up.
  pub fn from_settings(settings: &WebSettings) -> Option<Self> {
    match (&settings.web_address, &settings.web_key) {
      (Some(address), Some(key)) => Some(Self::new(address, key)),
      _ => None,
    }
  }

  /// [`WebPortalClient::from_settings`] with settings saved in `connection`.
  ///
  /// # Errors
  ///
  /// Fails when settings cannot be read.
  pub fn from_database(connection: &Connection) -> Result<Option<Self>, String> {
    Ok(Self::from_settings(&shop_settings::read_web(connection)?))
  }

  /// Checks that web portal answers and accepts key
  /// (`GET /api/desktop/ping`, 204).
  ///
  /// # Errors
  ///
  /// Returns a message for user when address is not valid, web portal cannot
  /// be reached, it refuses key, or something else answers at address.
  pub async fn ping(&self) -> Result<(), String> {
    let request = self.ping_request()?;
    let response = self
      .http
      .execute(request)
      .await
      .map_err(|_| String::from("The web portal can't be reached."))?;

    match response.status() {
      StatusCode::NO_CONTENT => Ok(()),
      StatusCode::UNAUTHORIZED => Err(String::from("The web portal refused the key.")),
      status if status.is_success() || status == StatusCode::NOT_FOUND => {
        Err(String::from("No web portal answers at this address."))
      }
      _ => Err(Self::error_message(response).await),
    }
  }

  /// Creates or updates service `desktop_service_id` (a working copy) on web
  /// portal (`PUT /api/desktop/services/{id}`, 204).
  ///
  /// # Errors
  ///
  /// Fails as [`WebPortalClient::send`].
  pub async fn push_service(
    &self,
    desktop_service_id: i64,
    body: &ServicePush,
  ) -> Result<(), String> {
    let request = self
      .http
      .put(self.url(&format!("/services/{desktop_service_id}")))
      .json(body);

    self.send(request).await.map(|_| ())
  }

  /// Approved, rejected and cancelled appointments that changed since
  /// `since` (RFC 3339 UTC with `Z`), or all of them without it
  /// (`GET /api/desktop/appointments`).
  ///
  /// # Errors
  ///
  /// Fails as [`WebPortalClient::send`], or when answer is not a feed.
  pub async fn appointments(&self, since: Option<&str>) -> Result<AppointmentFeed, String> {
    let url = match since {
      Some(since) => self.url(&format!("/appointments?since={since}")),
      None => self.url("/appointments"),
    };
    self
      .send(self.http.get(url))
      .await?
      .json()
      .await
      .map_err(|_| String::from("The web portal sent appointments that can't be read."))
  }

  /// # Errors
  ///
  /// Fails when address is not an `http` or `https` URL.
  fn ping_request(&self) -> Result<Request, String> {
    let invalid = || String::from("The web address must start with http:// or https://.");
    let request = self
      .http
      .get(self.url("/ping"))
      .header(API_KEY_HEADER, &self.api_key)
      .build()
      .map_err(|_| invalid())?;

    match request.url().scheme() {
      "http" | "https" => Ok(request),
      _ => Err(invalid()),
    }
  }

  fn url(&self, path: &str) -> String {
    format!("{}/api/desktop{path}", self.base_url)
  }

  /// Sends a request with API key. An answer outside 2xx is an error.
  ///
  /// # Errors
  ///
  /// Returns a message that can be shown to user when web portal
  /// can't be reached or refuses request (see
  /// [`WebPortalClient::error_message`]).
  async fn send(&self, request: RequestBuilder) -> Result<Response, String> {
    let response = request
      .header(API_KEY_HEADER, &self.api_key)
      .send()
      .await
      .map_err(|_| String::from("The web portal can't be reached."))?;
    if !response.status().is_success() {
      return Err(Self::error_message(response).await);
    }

    Ok(response)
  }

  /// The message of an error response, or its status when it has none.
  async fn error_message(response: Response) -> String {
    let status = response.status();

    match response.json::<PortalErrorBody>().await {
      Ok(body) => body.message,
      Err(_) => format!("The web portal answered with {status}."),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn builds_urls_under_the_desktop_routes() {
    let client = WebPortalClient::new(" https://portal.example.com/ ", "key");

    assert_eq!(
      client.url("/services"),
      "https://portal.example.com/api/desktop/services"
    );
  }

  #[test]
  fn ping_sends_the_key_to_the_ping_route() {
    let client = WebPortalClient::new("http://localhost:3000", " secret ");

    let request = client.ping_request().unwrap();

    assert_eq!(request.method(), reqwest::Method::GET);
    assert_eq!(
      request.url().as_str(),
      "http://localhost:3000/api/desktop/ping"
    );
    assert_eq!(request.headers()[API_KEY_HEADER], "secret");
  }

  #[test]
  fn refuses_an_address_without_http() {
    for address in ["localhost:3000", "portal.example.com", "ftp://portal"] {
      let client = WebPortalClient::new(address, "key");

      assert!(
        client.ping_request().unwrap_err().contains("http://"),
        "{address}"
      );
    }
  }

  #[test]
  fn not_set_up_without_address_or_key() {
    let settings = |address: Option<&str>, key: Option<&str>| WebSettings {
      web_address: address.map(str::to_string),
      web_key: key.map(str::to_string),
    };

    assert!(WebPortalClient::from_settings(&settings(None, Some("key"))).is_none());
    assert!(WebPortalClient::from_settings(&settings(Some("http://a"), None)).is_none());
    assert!(WebPortalClient::from_settings(&settings(Some("http://a"), Some("key"))).is_some());
  }

  #[test]
  fn reads_address_and_key_from_database() {
    let connection = Connection::open_in_memory().unwrap();
    crate::backend::db::database_connection::prepare(&connection).unwrap();
    assert!(
      WebPortalClient::from_database(&connection)
        .unwrap()
        .is_none()
    );

    connection
      .execute(
        "UPDATE shop_settings SET web_address = 'http://localhost:3000', web_key = 'k'",
        (),
      )
      .unwrap();
    let client = WebPortalClient::from_database(&connection)
      .unwrap()
      .unwrap();
    assert_eq!(
      client.url("/ping"),
      "http://localhost:3000/api/desktop/ping"
    );
  }

  /// No local server: a port that was free a moment ago refuses a call.
  #[test]
  fn ping_fails_when_nothing_answers() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
      .unwrap()
      .local_addr()
      .unwrap()
      .port();
    let client = WebPortalClient::new(&format!("http://127.0.0.1:{port}"), "key");

    let result = tauri::async_runtime::block_on(client.ping());

    assert_eq!(result.unwrap_err(), "The web portal can't be reached.");
  }
}
