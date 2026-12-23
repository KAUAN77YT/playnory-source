#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SupabaseConfig {
    project_url: &'static str,
    publishable_key: &'static str,
}

impl SupabaseConfig {
    pub fn from_build_environment() -> Option<Self> {
        let url = option_env!("PLAYNORY_SUPABASE_URL")?.trim().trim_end_matches('/');
        let key = option_env!("PLAYNORY_SUPABASE_PUBLISHABLE_KEY")?.trim();

        if url.is_empty() || key.is_empty() {
            return None;
        }

        Some(Self {
            project_url: url,
            publishable_key: key,
        })
    }

    pub fn project_url(&self) -> &'static str {
        self.project_url
    }

    pub fn publishable_key(&self) -> &'static str {
        self.publishable_key
    }
}
