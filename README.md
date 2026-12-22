# Plataforma Gamer — starter funcional

Projeto inicial React + Vite conectado ao Supabase: autenticação, perfis, comunidades, canais, mensagens, políticas RLS e Realtime.

## 1. Configure o Supabase
1. Crie o projeto Supabase na região desejada.
2. No painel, abra **SQL Editor → New query**.
3. Abra `supabase/schema.sql` deste pacote, copie o conteúdo completo e execute-o uma única vez.
4. No painel, clique em **Connect → Framework → React/Vite** (ou abra **Settings → API Keys**).
5. Copie a **Project URL** e a **Publishable key** (`sb_publishable_...`).

> Nunca use a `Secret key` (`sb_secret_...`) nem a antiga `service_role` no navegador. Não compartilhe essas chaves.

## 2. Configure o aplicativo
1. Extraia o ZIP para uma pasta no computador.
2. Abra a pasta `plataforma_gamer_starter` no VS Code.
3. Faça uma cópia de `.env.example` chamada `.env` (na mesma pasta do `package.json`).
4. Preencha:
   - `VITE_SUPABASE_URL` com a Project URL.
   - `VITE_SUPABASE_PUBLISHABLE_KEY` com a Publishable key.
5. Salve o arquivo. Não coloque aspas em volta dos valores.

Exemplo de formato:
```env
VITE_SUPABASE_URL=https://seu-id.supabase.co
VITE_SUPABASE_PUBLISHABLE_KEY=sb_publishable_sua_chave
```

## 3. Execute no Windows
Instale Node.js 20 ou superior e VS Code, caso ainda não tenha.
No VS Code, abra **Terminal → New Terminal** e execute:

```bash
npm install
npm run dev
```

Abra o endereço local informado no terminal, normalmente `http://localhost:5173`.

## O que está implementado
- Cadastro e login por e-mail/senha.
- Criação automática de perfil.
- Criação de comunidades e canal `geral`.
- Listagem das comunidades em que o usuário participa.
- Envio e recebimento de mensagens em tempo real.
- Layout responsivo com dock de comunidades inferior.
- Políticas RLS e permissões mínimas no banco.

## Estado e próximos trabalhos
Este é um starter local, ainda não é um serviço publicado. Ele só funciona com usuários reais depois de configurar o Supabase e executar o SQL. Antes de abrir ao público, ainda será necessário implementar convites e adesão segura, criação/moderação de canais, recuperação de senha, upload de arquivos, controles anti-spam, denúncias, bloqueios, testes, observabilidade e chamadas de voz/vídeo.

## Direitos autorais e licença

© 2026 Playnory. Direitos reservados aos respectivos titulares.

Este repositório não concede uma licença open source adicional. Não há autorização geral, por meio deste projeto, para reutilizar, modificar, redistribuir ou explorar comercialmente o código, a marca, a identidade visual ou os materiais do Playnory. Qualquer permissão adicional depende de autorização expressa dos respectivos titulares.

**Importante:** por estar público no GitHub, este repositório continua sujeito aos Termos de Serviço do GitHub, que permitem a outros usuários visualizar e fazer fork do conteúdo dentro da plataforma. Este aviso não substitui nem anula essas permissões: [Termos de Serviço do GitHub](https://docs.github.com/pt/site-policy/github-terms/github-terms-of-service).

Bibliotecas, dependências e outros materiais de terceiros continuam sujeitos às respectivas licenças e direitos de seus titulares.
