//! Cliente HTTP mínimo para un endpoint compatible con la API de
//! OpenAI (`/v1/chat/completions`), como llama.cpp server.

use std::time::Duration;

use serde_json::{json, Value};
use ureq::Agent;

use super::Config;

pub struct Client {
    agent: Agent,
    config: Config,
}

impl Client {
    pub fn new(config: Config) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(5))
            .timeout_read(Duration::from_secs(90))
            .build();
        Client { agent, config }
    }

    /// Conversación de un solo turno: devuelve el texto generado.
    pub fn complete(&self, system: &str, user: &str) -> Result<String, String> {
        let Some(api_key) = self.config.api_key.as_deref() else {
            return Err("MUD_AI_KEY no configurada; se usan plantillas locales".into());
        };
        let body = json!({
            "model": self.config.model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
            "temperature": 0.9,
            "max_tokens": 300,
        });

        let response: Value = self
            .agent
            .post(&self.config.url)
            .set("Authorization", &format!("Bearer {api_key}"))
            .set("Content-Type", "application/json")
            .send_json(body)
            .map_err(|e| e.to_string())?
            .into_json()
            .map_err(|e| e.to_string())?;

        let content = response["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();

        if content.is_empty() {
            return Err("respuesta vacía del modelo".into());
        }
        // Limpieza ligera: sin markdown ni asteriscos.
        Ok(content.replace('*', "").trim().to_string())
    }
}
