-- PLAYNORY — CENTRAL DE NOTIFICAÇÕES
-- Cria notificações privadas, preferências e eventos automáticos.
-- Eventos: pedidos/aceites de amizade, PVs, menções em canais,
-- respostas nos fóruns e entrada de novos membros.
-- Não altera políticas existentes de mensagens, amizades, fóruns ou Storage.

begin;

create table if not exists public.user_notifications (
  id uuid primary key default gen_random_uuid(),
  recipient_id uuid not null references auth.users(id) on delete cascade,
  actor_id uuid references auth.users(id) on delete set null,
  type text not null check (type in (
    'friend_request',
    'friend_accepted',
    'direct_message',
    'channel_mention',
    'forum_reply',
    'community_member_joined'
  )),
  title text not null,
  body text not null default '',
  data jsonb not null default '{}'::jsonb,
  created_at timestamptz not null default now(),
  read_at timestamptz
);

create index if not exists user_notifications_recipient_created_idx
  on public.user_notifications (recipient_id, created_at desc);

create index if not exists user_notifications_recipient_unread_idx
  on public.user_notifications (recipient_id, created_at desc)
  where read_at is null;

create table if not exists public.notification_preferences (
  user_id uuid primary key references auth.users(id) on delete cascade,
  direct_messages_enabled boolean not null default true,
  friend_requests_enabled boolean not null default true,
  mentions_enabled boolean not null default true,
  forum_replies_enabled boolean not null default true,
  community_activity_enabled boolean not null default true,
  do_not_disturb boolean not null default false,
  desktop_notifications_enabled boolean not null default false,
  updated_at timestamptz not null default now()
);

alter table public.user_notifications enable row level security;
alter table public.notification_preferences enable row level security;

-- Cada usuário só pode consultar as próprias notificações.
drop policy if exists user_notifications_select_own on public.user_notifications;
create policy user_notifications_select_own
on public.user_notifications
for select to authenticated
using (recipient_id = (select auth.uid()));

-- O usuário pode atualizar somente o estado de leitura da própria notificação.
drop policy if exists user_notifications_update_own on public.user_notifications;
create policy user_notifications_update_own
on public.user_notifications
for update to authenticated
using (recipient_id = (select auth.uid()))
with check (recipient_id = (select auth.uid()));

revoke all on table public.user_notifications from anon, authenticated;
grant select on table public.user_notifications to authenticated;
grant update (read_at) on table public.user_notifications to authenticated;

-- Preferências privadas, alteráveis apenas pelo próprio usuário.
drop policy if exists notification_preferences_select_own on public.notification_preferences;
create policy notification_preferences_select_own
on public.notification_preferences
for select to authenticated
using (user_id = (select auth.uid()));

drop policy if exists notification_preferences_insert_own on public.notification_preferences;
create policy notification_preferences_insert_own
on public.notification_preferences
for insert to authenticated
with check (user_id = (select auth.uid()));

drop policy if exists notification_preferences_update_own on public.notification_preferences;
create policy notification_preferences_update_own
on public.notification_preferences
for update to authenticated
using (user_id = (select auth.uid()))
with check (user_id = (select auth.uid()));

grant select, insert, update on table public.notification_preferences to authenticated;

-- Função central: verifica as preferências antes de gravar a notificação.
create or replace function public.create_playnory_notification(
  p_recipient_id uuid,
  p_actor_id uuid,
  p_type text,
  p_title text,
  p_body text,
  p_data jsonb default '{}'::jsonb
)
returns void
language plpgsql
security definer
set search_path = ''
as $function$
declare
  v_enabled boolean := true;
begin
  if p_recipient_id is null or p_recipient_id = p_actor_id then
    return;
  end if;

  select case p_type
    when 'direct_message' then coalesce(np.direct_messages_enabled, true)
    when 'friend_request' then coalesce(np.friend_requests_enabled, true)
    when 'friend_accepted' then coalesce(np.friend_requests_enabled, true)
    when 'channel_mention' then coalesce(np.mentions_enabled, true)
    when 'forum_reply' then coalesce(np.forum_replies_enabled, true)
    when 'community_member_joined' then coalesce(np.community_activity_enabled, true)
    else true
  end
  into v_enabled
  from (select 1) seed
  left join public.notification_preferences np
    on np.user_id = p_recipient_id;

  if not coalesce(v_enabled, true) then
    return;
  end if;

  insert into public.user_notifications (
    recipient_id, actor_id, type, title, body, data
  ) values (
    p_recipient_id,
    p_actor_id,
    p_type,
    left(coalesce(nullif(p_title, ''), 'Notificação do Playnory'), 120),
    left(coalesce(p_body, ''), 240),
    coalesce(p_data, '{}'::jsonb)
  );
end;
$function$;

revoke all on function public.create_playnory_notification(uuid, uuid, text, text, text, jsonb)
  from public, anon, authenticated;

-- Amizades: novo pedido para o destinatário e aceite para quem solicitou.
create or replace function public.notify_playnory_friendship()
returns trigger
language plpgsql
security definer
set search_path = ''
as $function$
declare
  v_username text;
begin
  if tg_op = 'INSERT' and new.status = 'pending' then
    select p.username into v_username
    from public.profiles p
    where p.id = new.requester_id;

    perform public.create_playnory_notification(
      new.addressee_id,
      new.requester_id,
      'friend_request',
      'Novo pedido de amizade',
      coalesce(v_username, 'Um jogador') || ' enviou um pedido de amizade.',
      jsonb_build_object('friendship_id', new.id, 'actor_id', new.requester_id)
    );
  elsif tg_op = 'UPDATE'
        and old.status is distinct from new.status
        and new.status = 'accepted' then
    select p.username into v_username
    from public.profiles p
    where p.id = new.addressee_id;

    perform public.create_playnory_notification(
      new.requester_id,
      new.addressee_id,
      'friend_accepted',
      'Pedido de amizade aceito',
      coalesce(v_username, 'Um jogador') || ' aceitou seu pedido de amizade.',
      jsonb_build_object('friendship_id', new.id, 'actor_id', new.addressee_id)
    );
  end if;
  return new;
end;
$function$;

revoke all on function public.notify_playnory_friendship() from public, anon, authenticated;
drop trigger if exists playnory_friendship_notifications on public.friendships;
create trigger playnory_friendship_notifications
after insert or update of status on public.friendships
for each row execute function public.notify_playnory_friendship();

-- Mensagens privadas: notifica o outro participante da conversa.
create or replace function public.notify_playnory_direct_message()
returns trigger
language plpgsql
security definer
set search_path = ''
as $function$
declare
  v_recipient_id uuid;
  v_username text;
  v_body text;
begin
  select case
    when dc.user_one_id = new.sender_id then dc.user_two_id
    when dc.user_two_id = new.sender_id then dc.user_one_id
    else null
  end
  into v_recipient_id
  from public.direct_conversations dc
  where dc.id = new.conversation_id;

  if v_recipient_id is null then
    return new;
  end if;

  select p.username into v_username
  from public.profiles p
  where p.id = new.sender_id;

  if new.content like 'PG_MEDIA_V1:%' then
    v_body := 'Enviou uma imagem ou vídeo.';
  else
    v_body := left(coalesce(new.content, ''), 180);
  end if;

  perform public.create_playnory_notification(
    v_recipient_id,
    new.sender_id,
    'direct_message',
    'Nova mensagem de ' || coalesce(v_username, 'um amigo'),
    v_body,
    jsonb_build_object(
      'conversation_id', new.conversation_id,
      'sender_id', new.sender_id
    )
  );

  return new;
end;
$function$;

revoke all on function public.notify_playnory_direct_message() from public, anon, authenticated;
drop trigger if exists playnory_direct_message_notification on public.direct_messages;
create trigger playnory_direct_message_notification
after insert on public.direct_messages
for each row execute function public.notify_playnory_direct_message();

-- Menções em canais: digite @username como uma palavra no texto da mensagem.
create or replace function public.notify_playnory_channel_mentions()
returns trigger
language plpgsql
security definer
set search_path = ''
as $function$
declare
  v_server_id uuid;
  v_target record;
begin
  select c.server_id into v_server_id
  from public.channels c
  where c.id = new.channel_id;

  if v_server_id is null then
    return new;
  end if;

  for v_target in
    select p.id, p.username
    from public.profiles p
    join public.server_members sm
      on sm.user_id = p.id
     and sm.server_id = v_server_id
    where p.id <> new.user_id
      and p.username is not null
      and exists (
        select 1
        from regexp_split_to_table(lower(coalesce(new.content, '')), E'\\s+') as parts(token)
        where btrim(parts.token, '.,!?;:()[]{}<>') = '@' || lower(p.username)
      )
  loop
    perform public.create_playnory_notification(
      v_target.id,
      new.user_id,
      'channel_mention',
      'Você foi mencionado em um canal',
      coalesce((select p.username from public.profiles p where p.id = new.user_id), 'Um membro')
        || ' mencionou você: ' || left(new.content, 150),
      jsonb_build_object(
        'server_id', v_server_id,
        'channel_id', new.channel_id,
        'message_id', new.id,
        'actor_id', new.user_id
      )
    );
  end loop;

  return new;
end;
$function$;

revoke all on function public.notify_playnory_channel_mentions() from public, anon, authenticated;
drop trigger if exists playnory_channel_mention_notifications on public.messages;
create trigger playnory_channel_mention_notifications
after insert on public.messages
for each row execute function public.notify_playnory_channel_mentions();

-- Respostas no fórum: avisa o autor do tópico quando outra pessoa responder.
create or replace function public.notify_playnory_forum_reply()
returns trigger
language plpgsql
security definer
set search_path = ''
as $function$
declare
  v_post record;
  v_username text;
begin
  select p.id, p.server_id, p.author_id, p.title
    into v_post
  from public.community_forum_posts p
  where p.id = new.post_id;

  if v_post.id is null or v_post.author_id = new.author_id then
    return new;
  end if;

  select p.username into v_username
  from public.profiles p
  where p.id = new.author_id;

  perform public.create_playnory_notification(
    v_post.author_id,
    new.author_id,
    'forum_reply',
    'Nova resposta no seu tópico',
    coalesce(v_username, 'Um membro') || ' respondeu: ' || left(new.content, 150),
    jsonb_build_object(
      'server_id', v_post.server_id,
      'post_id', v_post.id,
      'reply_id', new.id
    )
  );

  return new;
end;
$function$;

revoke all on function public.notify_playnory_forum_reply() from public, anon, authenticated;
drop trigger if exists playnory_forum_reply_notification on public.community_forum_replies;
create trigger playnory_forum_reply_notification
after insert on public.community_forum_replies
for each row execute function public.notify_playnory_forum_reply();

-- Comunidade: avisa o proprietário quando um novo membro entrar.
create or replace function public.notify_playnory_new_member()
returns trigger
language plpgsql
security definer
set search_path = ''
as $function$
declare
  v_owner_id uuid;
  v_username text;
  v_server_name text;
begin
  select s.owner_id, s.name
    into v_owner_id, v_server_name
  from public.servers s
  where s.id = new.server_id;

  if v_owner_id is null or v_owner_id = new.user_id then
    return new;
  end if;

  select p.username into v_username
  from public.profiles p
  where p.id = new.user_id;

  perform public.create_playnory_notification(
    v_owner_id,
    new.user_id,
    'community_member_joined',
    'Novo membro na comunidade',
    coalesce(v_username, 'Um jogador') || ' entrou em ' || coalesce(v_server_name, 'sua comunidade') || '.',
    jsonb_build_object('server_id', new.server_id, 'member_id', new.user_id)
  );

  return new;
end;
$function$;

revoke all on function public.notify_playnory_new_member() from public, anon, authenticated;
drop trigger if exists playnory_new_member_notification on public.server_members;
create trigger playnory_new_member_notification
after insert on public.server_members
for each row execute function public.notify_playnory_new_member();

-- Habilita o realtime para a central, sem adicionar a tabela duas vezes.
do $publication$
begin
  if exists (select 1 from pg_publication where pubname = 'supabase_realtime')
     and not exists (
       select 1
       from pg_publication_tables
       where pubname = 'supabase_realtime'
         and schemaname = 'public'
         and tablename = 'user_notifications'
     ) then
    execute 'alter publication supabase_realtime add table public.user_notifications';
  end if;
end;
$publication$;

commit;

-- Preferências padrão:
-- mensagens, pedidos, menções, respostas e atividade de comunidade ativados;
-- Não perturbe desativado; notificações do Windows desativadas até consentimento.
