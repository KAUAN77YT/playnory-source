use std::{env, path::PathBuf};

fn main() {
    let env_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.env");
    println!("cargo:rerun-if-changed={}", env_path.display());

    for key in [
        "PLAYNORY_SUPABASE_URL",
        "PLAYNORY_SUPABASE_PUBLISHABLE_KEY",
        "VITE_SUPABASE_URL",
        "VITE_SUPABASE_PUBLISHABLE_KEY",
        "VITE_SUPABASE_ANON_KEY",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    if env_path.is_file() {
        if let Err(error) = dotenvy::from_path(&env_path) {
            println!("cargo:warning=Não foi possível ler o .env para a configuração da Playnory: {error}");
        }
    }

    forward("PLAYNORY_SUPABASE_URL", &["VITE_SUPABASE_URL"]);
    forward(
        "PLAYNORY_SUPABASE_PUBLISHABLE_KEY",
        &["VITE_SUPABASE_PUBLISHABLE_KEY", "VITE_SUPABASE_ANON_KEY"],
    );
}

fn forward(target: &str, fallbacks: &[&str]) {
    let value = env::var(target).ok().filter(|value| !value.trim().is_empty()).or_else(|| {
        fallbacks.iter().find_map(|key| env::var(key).ok())
    });

    if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
        println!("cargo:rustc-env={target}={value}");
    }
}
