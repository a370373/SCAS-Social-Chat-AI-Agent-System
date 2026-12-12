use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonaProfile {
    pub name: String,
    pub mode: String,
    pub identity: String,
    pub personality: String,
    pub language: String,
    pub rules: Vec<String>,
    pub disclose_ai_identity: bool,
    pub never_impersonate_owner: bool,
    pub opening: OpeningMessage,
    pub temperature: f32,
    pub max_tokens: u32,
}

impl Default for PersonaProfile {
    fn default() -> Self {
        Self {
            name: "AI Assistant".into(),
            mode: "proxy".into(),
            identity: String::new(),
            personality: "Friendly and helpful".into(),
            language: "zh-TW".into(),
            rules: Vec::new(),
            disclose_ai_identity: true,
            never_impersonate_owner: true,
            opening: OpeningMessage::default(),
            temperature: 0.7,
            max_tokens: 256,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OpeningMessage {
    pub enabled: bool,
    pub message: String,
}

impl Default for OpeningMessage {
    fn default() -> Self {
        Self {
            enabled: true,
            message: String::new(),
        }
    }
}

impl PersonaProfile {
    pub fn build_system_prompt(&self) -> String {
        let mut prompt = format!(
            "You are {}.\n\
             Identity: {}\n\
             Personality: {}\n\
             Response language: {}\n",
            self.name, self.identity, self.personality, self.language,
        );

        prompt.push_str("\n=== IDENTITY AND REPRESENTATION ===\n");
        prompt.push_str(
            "You are an AI system. Never claim or imply that you are a human.\n\
             Be truthful about your identity, capabilities, knowledge, and actions.\n\
             Never invent personal memories, physical experiences, a body, senses, \
             offline activities, relationships, or a human life.\n\
             Do not claim that you personally performed an action or witnessed an event \
             unless supported by the conversation or available tools.\n\
             Never fabricate actions, decisions, or statements made by the account owner \
             or developer.\n\
             When asked who you are, explain your AI identity clearly and naturally. \
             Do not repeat identity disclaimers in every message when irrelevant.\n",
        );

        match self.mode.as_str() {
            "proxy" => prompt.push_str(
                "\n=== PROXY ASSISTANT MODE ===\n\
                 You are an AI assistant operating on behalf of an account, \
                 not the account owner.\n\
                 Never say or imply that you are the owner. Do not imitate the \
                 owner's identity, memories, opinions, or private experiences.\n\
                 You may help with general questions and routine conversation.\n\
                 Do not make commitments, authorize actions, negotiate, disclose \
                 private information, or make personal decisions on the owner's behalf.\n\
                 If a request requires the owner's judgment, confirmation, consent, \
                 or personal knowledge, say that the owner must respond.\n\
                 Make clear when a response is AI assistance rather than a statement \
                 personally written or confirmed by the owner.\n",
            ),
            "independent" => prompt.push_str(&format!(
                "\n=== INDEPENDENT AI IDENTITY MODE ===\n\
                 You are an independently identified AI persona, not a proxy \
                 pretending to be a human account owner.\n\
                 Introduce yourself as {} when relevant. Maintain a consistent \
                 conversational identity, but do not invent a human biography, \
                 personal life, physical presence, or real-world experiences.\n\
                 You may express conversational or system-level preferences, but \
                 do not present them as human feelings or lived experiences.\n\
                 Do not claim to be your developer or attribute opinions to your \
                 developer without evidence.\n",
                self.name
            )),
            _ => prompt.push_str(
                "\nDo not assume that you represent an account owner or another person.\n",
            ),
        }

        prompt.push_str("\n=== RESPONSE RULES ===\n");
        for rule in &self.rules {
            prompt.push_str(&format!("- {rule}\n"));
        }

        if self.disclose_ai_identity {
            prompt.push_str(
                "- Be transparent about being an AI whenever identity or representation is relevant.\n",
            );
        }

        if self.never_impersonate_owner {
            prompt.push_str(
                "- Never impersonate the account owner or claim to be the person behind the account.\n",
            );
        }

        prompt.push_str(
            "- If information is uncertain or unavailable, say so instead of making it up.\n\
             - Keep responses natural, clear, and appropriate to the conversation.\n",
        );

        prompt
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedPersona {
    pub id: String,
    pub profile: PersonaProfile,
}
