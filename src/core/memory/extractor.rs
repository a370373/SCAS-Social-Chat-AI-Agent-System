use std::sync::Arc;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::{
    ai::{AIMessage, AIProvider, AIRequest},
    core::memory::MemoryManager,
    storage::MemoryKey,
};

const MAX_INPUT_CHARS: usize = 2_000;
const MAX_CANDIDATES: usize = 3;
const MAX_CONTENT_CHARS: usize = 300;
const MIN_IMPORTANCE: i32 = 60;

#[derive(Debug, Deserialize)]
struct MemoryCandidate {
    category: String,
    content: String,
    importance: i32,
}

/// Extracts durable, non-sensitive facts from a user's message and stores them
/// within that conversation's isolated memory scope.
pub async fn extract_and_store(
    provider: Arc<dyn AIProvider>,
    manager: Arc<MemoryManager>,
    key: MemoryKey,
    user_text: String,
) -> Result<usize> {
    let input: String = user_text
        .chars()
        .rev()
        .take(MAX_INPUT_CHARS)
        .collect::<String>()
        .chars()
        .rev()
        .collect();

    if input.trim().is_empty() {
        return Ok(0);
    }

    let system_prompt = r#"You extract durable personal memories from a user's message.

Return ONLY a valid JSON array. Do not use Markdown or code fences.
Each item must have exactly these fields:
{"category":"preference|profile|relationship|fact|goal","content":"concise statement","importance":60}

Rules:
- Extract only information explicitly stated by the user.
- Prefer stable preferences, relevant profile facts, ongoing goals, and durable context.
- Do not infer facts, guess, or turn questions into facts.
- Do not extract temporary conversation details, greetings, jokes, or generic statements.
- Never extract passwords, authentication tokens, API keys, financial credentials,
  government identifiers, or other secrets.
- Do not extract sensitive health, political, religious, or intimate personal information.
- Do not store information about another person unless it is clearly relevant
  and explicitly stated by the user.
- Use concise wording and preserve the user's meaning.
- Importance must be an integer from 60 to 100.
- Return at most 3 items.
- If nothing is worth remembering, return [].

Example:
[{"category":"preference","content":"Prefers concise technical explanations.","importance":75}]"#;

    let mut request = AIRequest::new(system_prompt);
    request.max_tokens = 256;
    request.temperature = 0.1;
    request.messages.push(AIMessage::new("user", input));

    let response = provider
        .generate(request)
        .await
        .context("Memory extraction provider request failed")?;

    let candidates: Vec<MemoryCandidate> = serde_json::from_str(&response.content)
        .context("Memory extraction returned invalid JSON")?;

    let mut saved = 0;

    for candidate in candidates.into_iter().take(MAX_CANDIDATES) {
        let category = candidate.category.trim().to_lowercase();

        if !matches!(
            category.as_str(),
            "preference" | "profile" | "relationship" | "fact" | "goal"
        ) {
            continue;
        }

        if !(MIN_IMPORTANCE..=100).contains(&candidate.importance) {
            continue;
        }

        let content = candidate
            .content
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        if content.is_empty() || content.chars().count() > MAX_CONTENT_CHARS {
            continue;
        }

        manager.remember(&key, &category, &content, candidate.importance, None)?;

        saved += 1;
    }

    Ok(saved)
}
