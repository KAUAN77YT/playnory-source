begin;

create table if not exists public.assistant_memories (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references auth.users(id) on delete cascade,
  content text not null check (char_length(content) between 1 and 1000),
  created_at timestamptz not null default now()
);

-- A tabela já pode existir em instalações anteriores. Reaplica a
-- restrição para garantir tanto o mínimo quanto o máximo de caracteres.
alter table public.assistant_memories
  drop constraint if exists assistant_memories_content_check;

alter table public.assistant_memories
  add constraint assistant_memories_content_check
  check (char_length(content) between 1 and 1000);

create index if not exists assistant_memories_user_created_idx
  on public.assistant_memories (user_id, created_at desc);

alter table public.assistant_memories enable row level security;

-- Remove políticas antigas para impedir que uma política permissiva
-- anterior amplie o acesso além do próprio usuário.
do $$
declare
  existing_policy record;
begin
  for existing_policy in
    select policyname
    from pg_policies
    where schemaname = 'public'
      and tablename = 'assistant_memories'
  loop
    execute format(
      'drop policy if exists %I on public.assistant_memories',
      existing_policy.policyname
    );
  end loop;
end;
$$;

revoke all on table public.assistant_memories from public, anon, authenticated;
grant select, insert on table public.assistant_memories to authenticated;

create policy assistant_memories_select_own
on public.assistant_memories
for select to authenticated
using (user_id = (select auth.uid()));

create policy assistant_memories_insert_own
on public.assistant_memories
for insert to authenticated
with check (user_id = (select auth.uid()));

commit;
