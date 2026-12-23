# Playnory GPUI — configuração local

O desktop GPUI e o app React podem compartilhar o mesmo arquivo `.env` na raiz do repositório.

1. Copie `.env.example` para `.env`.
2. Preencha a URL do Supabase, a chave publicável e a URL pública do LiveKit.
3. Compile normalmente:

```powershell
cargo check --manifest-path .\desktop-gpui\Cargo.toml
cargo run --manifest-path .\desktop-gpui\Cargo.toml
```

Os scripts de build do Rust leem o `.env` durante a compilação e encaminham as variáveis públicas `VITE_*` para os nomes `PLAYNORY_*` usados pelo núcleo nativo. Eles também aceitam diretamente as variáveis `PLAYNORY_*` do ambiente.

## Segurança

- A chave `sb_publishable_*` é a chave pública do cliente e não concede acesso administrativo por si só. As políticas RLS continuam obrigatórias.
- A URL pública do LiveKit não é uma credencial.
- **Nunca** coloque `LIVEKIT_API_KEY`, `LIVEKIT_API_SECRET`, `service_role` ou `sb_secret_*` no `.env` do cliente, em variáveis Vite ou no executável. As credenciais do servidor LiveKit ficam somente nos segredos do Supabase.
- O arquivo `.env` é ignorado pelo Git.
