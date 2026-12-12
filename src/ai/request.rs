use super::message::AIMessage;

#[derive(Debug, Clone)]
pub struct AIRequest {
    pub system_prompt: String,
    pub messages: Vec<AIMessage>,
    pub max_tokens: u32,
    pub temperature: f32,
}

impl AIRequest {
    pub fn new(system_prompt: impl Into<String>) -> Self {
        Self {
            system_prompt: system_prompt.into(),
            messages: Vec::new(),
            max_tokens: 256,
            temperature: 0.7,
        }
    }
}
