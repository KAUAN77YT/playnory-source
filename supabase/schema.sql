-- Plataforma Gamer: esquema inicial Supabase
-- Execute este arquivo UMA VEZ no SQL Editor do projeto.

create extension if not exists pgcrypto;

create table if not exists public.profiles (
  id uuid primary key references auth.users(id) on delete cascade,
  username text not null unique,
  avatar_url text,
  created_at timestamptz not null default now()
);

create table if not exists public.servers (
  id uuid primary key default gen_random_uuid(),
  name text not null check (char_length(name) between 2 and 60),
  icon text,
  owner_id uuid not null references auth.users(id) on delete cascade,
  created_at timestamptz not null default now()
);

create table if not exists public.server_members (
  server_id uuid not null references public.servers(id) on delete cascade,
  user_id uuid not null references auth.users(id) on delete cascade,
  role text not null default 'member' check (role in ('owner','admin','moderator','member')),
  joined_at timestamptz not null default now(),
  primary key (server_id,user_id)
);

create table if not exists public.channels (
  id uuid primary key default gen_random_uuid(),
  server_id uuid not null references public.servers(id) on delete cascade,
  name text not null check (char_length(name) between 1 and 80),
  type text not null default 'text' check (type in ('text','voice')),
  created_at timestamptz not null default now()
);

create table if not exists public.messages (
  id uuid primary key default gen_random_uuid(),
  channel_id uuid not null references public.channels(id) on delete cascade,
  user_id uuid not null references auth.users(id) on delete cascade,
  content text not null check (char_length(content) between 1 and 4000),
  created_at timestamptz not null default now()
);

create index if not exists messages_channel_created_idx on public.messages(channel_id,created_at);
create index if not exists server_members_user_idx on public.server_members(user_id);

-- Cria o perfil automaticamente quando uma conta é registrada.
create or replace function public.handle_new_user()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
declare
  chosen_name text;
begin
  chosen_name := coalesce(
    nullif(trim(new.raw_user_meta_data ->> 'username'),''),
    split_part(coalesce(new.email,''),'@',1),
    'Jogador'
  );
  insert into public.profiles(id,username)
  values(new.id, chosen_name)
  on conflict (id) do nothing;
  return new;
end;
$$;

drop trigger if exists on_auth_user_created on auth.users;
create trigger on_auth_user_created
after insert on auth.users
for each row execute procedure public.handle_new_user();

-- Ativa RLS em todas as tabelas expostas.
alter table public.profiles enable row level security;
alter table public.servers enable row level security;
alter table public.server_members enable row level security;
alter table public.channels enable row level security;
alter table public.messages enable row level security;

-- PROFILES
 drop policy if exists "Profiles visible to authenticated users" on public.profiles;
create policy "Profiles visible to authenticated users" on public.profiles
for select to authenticated using (true);

drop policy if exists "Users update own profile" on public.profiles;
create policy "Users update own profile" on public.profiles
for update to authenticated
using (id = (select auth.uid()))
with check (id = (select auth.uid()));

-- SERVER MEMBERS: cada usuário pode consultar sua própria associação.
-- Isso evita recursão de RLS; a lista de servidores do app usa este filtro.
drop policy if exists "Users can view own memberships" on public.server_members;
create policy "Users can view own memberships" on public.server_members
for select to authenticated using (user_id = (select auth.uid()));

-- A entrada de novos membros será adicionada depois por um fluxo de convite seguro.
-- Nesta primeira versão, apenas create_server() cria a associação do proprietário.

-- Cria comunidade, associação de proprietário e canal geral atomicamente.
create or replace function public.create_server(p_name text)
returns uuid
language plpgsql
security definer
set search_path = ''
as $$
declare
  new_server_id uuid;
begin
  if auth.uid() is null then
    raise exception 'É necessário entrar na conta.';
  end if;
  if p_name is null or length(trim(p_name)) < 2 or length(trim(p_name)) > 60 then
    raise exception 'O nome deve ter entre 2 e 60 caracteres.';
  end if;

  insert into public.servers(name,owner_id)
  values(trim(p_name),auth.uid())
  returning id into new_server_id;

  insert into public.server_members(server_id,user_id,role)
  values(new_server_id,auth.uid(),'owner');

  insert into public.channels(server_id,name,type)
  values(new_server_id,'geral','text');

  return new_server_id;
end;
$$;
revoke all on function public.create_server(text) from public;
revoke all on function public.create_server(text) from anon;
grant execute on function public.create_server(text) to authenticated;

-- SERVERS
drop policy if exists "Members can view their servers" on public.servers;
create policy "Members can view their servers" on public.servers
for select to authenticated using (
  exists(
    select 1 from public.server_members sm
    where sm.server_id = servers.id and sm.user_id = (select auth.uid())
  )
);

drop policy if exists "Owners can update servers" on public.servers;
create policy "Owners can update servers" on public.servers
for update to authenticated
using (owner_id = (select auth.uid()))
with check (owner_id = (select auth.uid()));

-- CHANNELS
drop policy if exists "Members can view channels" on public.channels;
create policy "Members can view channels" on public.channels
for select to authenticated using (
  exists(
    select 1 from public.server_members sm
    where sm.server_id = channels.server_id and sm.user_id = (select auth.uid())
  )
);

drop policy if exists "Server owners and admins create channels" on public.channels;
create policy "Server owners and admins create channels" on public.channels
for insert to authenticated with check (
  exists(
    select 1 from public.server_members sm
    where sm.server_id = channels.server_id
      and sm.user_id = (select auth.uid())
      and sm.role in ('owner','admin')
  )
);

-- MESSAGES
drop policy if exists "Members can read messages in their channels" on public.messages;
create policy "Members can read messages in their channels" on public.messages
for select to authenticated using (
  exists(
    select 1 from public.channels c
    join public.server_members sm on sm.server_id = c.server_id
    where c.id = messages.channel_id and sm.user_id = (select auth.uid())
  )
);

drop policy if exists "Members can send messages in their channels" on public.messages;
create policy "Members can send messages in their channels" on public.messages
for insert to authenticated with check (
  user_id = (select auth.uid())
  and exists(
    select 1 from public.channels c
    join public.server_members sm on sm.server_id = c.server_id
    where c.id = messages.channel_id and sm.user_id = (select auth.uid())
  )
);

-- GRANTS explícitos: não precisamos expor automaticamente toda tabela nova.
grant usage on schema public to authenticated;
grant select, update on public.profiles to authenticated;
grant select, update on public.servers to authenticated;
grant select on public.server_members to authenticated;
grant select, insert on public.channels to authenticated;
grant select, insert on public.messages to authenticated;

-- Habilita mensagens em tempo real sem falhar se a tabela já estiver publicada.
do $$
begin
  alter publication supabase_realtime add table public.messages;
exception
  when duplicate_object then null;
end;
$$;
