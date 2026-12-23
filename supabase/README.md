# Playnory — Supabase

Este diretório contém as configurações locais, funções Edge e scripts SQL do backend Playnory. Não versione arquivos `.env`, credenciais, tokens ou o diretório `supabase/.temp/`.

## Chamadas de voz, vídeo e compartilhamento

A função `livekit-token` emite o token de acesso ao LiveKit somente depois de:

1. Validar a sessão Supabase do usuário.
2. Aceitar apenas salas no formato `community-<UUID>`.
3. Confirmar que o usuário autenticado possui uma associação em `public.server_members` para aquela comunidade.
4. Emitir um token limitado àquela sala, com permissão de publicar e receber mídia.

A identidade LiveKit vem do ID autenticado no Supabase. O cliente não pode escolher outro usuário nem solicitar permissões diferentes.

### Segredos necessários no Supabase

Configure estes dois segredos no projeto Supabase:

- `LIVEKIT_API_KEY`
- `LIVEKIT_API_SECRET`

Pelo Supabase CLI, usando o identificador do seu projeto:

```powershell
supabase secrets set LIVEKIT_API_KEY="SUA_CHAVE_LIVEKIT" LIVEKIT_API_SECRET="SEU_SEGREDO_LIVEKIT" --project-ref "ID_DO_PROJETO"
```

Depois publique a função:

```powershell
supabase functions deploy livekit-token --project-ref "ID_DO_PROJETO"
```

Não use prefixo `VITE_` nesses dois segredos e nunca os coloque no aplicativo, no arquivo `.env` do cliente ou no GitHub. O endereço público do servidor LiveKit continua sendo configurado separadamente no cliente por `VITE_LIVEKIT_URL` (React) ou `PLAYNORY_LIVEKIT_URL` (GPUI).

A função depende das tabelas `server_members(server_id, user_id)` e `profiles(id, username)`. A consulta de associação deve continuar protegida por RLS, permitindo ao usuário autenticado consultar apenas sua própria associação.

## Desenvolvimento e validação

Instale o Supabase CLI e execute `supabase --help` para consultar os comandos disponíveis. A verificação automatizada da função LiveKit executa `deno check` no GitHub Actions.

Documentação oficial: [Supabase local development](https://supabase.com/docs/guides/local-development).
