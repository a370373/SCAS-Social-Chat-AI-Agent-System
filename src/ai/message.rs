#[derive(Debug, Clone)]
pub struct AIMessage {
    pub role: String,
    pub content: String,
}

impl AIMessage {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }
}
