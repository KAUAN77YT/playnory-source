use std::{env, path::PathBuf};

fn main() {
    let env_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.env");
    println!("cargo:rerun-if-changed={}", env_path.display());

    for key in [
        "PLAYNORY_LIVEKIT_URL",
        "VITE_LIVEKIT_URL",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    if env_path.is_file() {
        if let Err(error) = dotenvy::from_path(&env_path) {
            println!("cargo:warning=Não foi possível ler o .env para a configuração da Playnory: {error}");
        }
    }

    forward("PLAYNORY_LIVEKIT_URL", &["VITE_LIVEKIT_URL"]);
}

fn forward(target: &str, fallbacks: &[&str]) {
    let value = env::var(target).ok().filter(|value| !value.trim().is_empty()).or_else(|| {
        fallbacks.iter().find_map(|key| env::var(key).ok())
    });

    if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
        println!("cargo:rustc-env={target}={value}");
    }
}
