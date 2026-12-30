// SPDX-License-Identifier: MIT
// See LICENSE and NOTICE for copyright notices and Reformed Agent attribution.

use super::*;

/// The model for a request in the chat that `ctx` describes. A name without a provider gets
/// the chat's, or else the one in `default_model`.
pub fn resolve_model_for_gateway(
    config: &hermes_config::GatewayConfig,
    default_model: &str,
    ctx: &GatewayRuntimeContext,
) -> String {
    if let Some(model) = &ctx.model {
        return match &ctx.provider {
            Some(provider) if !model.contains(':') => format!("{provider}:{model}"),
            Some(provider) => config.keep_settings_provider(Some(&format!("{provider}:")), model),
            None => config.keep_settings_provider(Some(default_model), model),
        };
    }

    if let Some(provider) = &ctx.provider {
        if let Some((_, model_part)) = default_model.split_once(':') {
            return format!("{}:{}", provider, model_part);
        }
        return format!("{}:{}", provider, default_model);
    }

    default_model.to_string()
}

impl Gateway {
    /// Resolve the models that people choose in a chat with the settings that requests use.
    pub fn with_model_settings(mut self, settings: Arc<hermes_config::GatewayConfig>) -> Self {
        self.model_settings = settings;
        self
    }

    /// Switches the chat to the model in `request` and returns its full name, which the chat's
    /// requests and a saved default both use.
    pub(super) async fn choose_model(
        &self,
        session_key: &str,
        request: &ModelSwitchRequest,
    ) -> String {
        let default = self.default_model.read().await.clone();
        let default = default.or_else(|| self.model_settings.model.clone());
        let mut states = self.runtime_state.write().await;
        let state = states.entry(session_key.to_string()).or_default();
        let ctx = GatewayRuntimeContext {
            model: Some(request.model.clone()),
            provider: request.provider.clone().or_else(|| state.provider.take()),
            ..Default::default()
        };
        let default = default.unwrap_or_default();
        let full = resolve_model_for_gateway(&self.model_settings, &default, &ctx);
        // A name that starts with a provider replaces the one chosen for the chat.
        let has_own = request.provider.is_none() && full == request.model && full.contains(':');
        state.provider = ctx.provider.filter(|_| !has_own);
        let typed = request.model.clone();
        if state.provider.is_some() {
            state.model = Some(typed);
        } else {
            // A later default must not move this chat to another provider.
            state.model = Some(full.clone());
            state.typed_model = Some((typed, full.clone()));
        }
        full
    }

    /// Switches the chat to `provider`, also for a model typed without one.
    pub(super) async fn choose_provider(&self, session_key: &str, provider: String) {
        let mut states = self.runtime_state.write().await;
        let state = states.entry(session_key.to_string()).or_default();
        state.provider = Some(provider);
        if let Some((typed, full)) = state.typed_model.take() {
            if state.model.as_ref() == Some(&full) {
                state.model = Some(typed);
            }
        }
    }
}
