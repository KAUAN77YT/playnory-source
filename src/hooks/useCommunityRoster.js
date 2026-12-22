import { useCallback, useEffect, useRef, useState } from 'react';

const ROLE_RANK = { owner: 0, admin: 1, moderator: 2, member: 3 };
export const DEFAULT_ROSTER_STALE_MS = 60_000;

function normalizeRoleName(role) {
  return String(role || 'member').toLowerCase();
}

function buildRosterSnapshot({ membersRows, profilesRows, rolesRows, assignmentsRows }) {
  const profilesById = new Map();
  for (const p of profilesRows || []) {
    if (p?.id) profilesById.set(String(p.id), p);
  }

  const rolesById = new Map();
  const sortedRoles = [...(rolesRows || [])].sort((a, b) => {
    const posA = Number.isFinite(Number(a?.position)) ? Number(a.position) : 999;
    const posB = Number.isFinite(Number(b?.position)) ? Number(b.position) : 999;
    if (posA !== posB) return posA - posB;
    return String(a?.name || '').localeCompare(String(b?.name || ''), 'pt-BR');
  });
  for (const r of sortedRoles) {
    if (r?.id) rolesById.set(String(r.id), r);
  }

  const assignmentsByUser = new Map();
  for (const row of assignmentsRows || []) {
    if (!row?.user_id || !row?.role_id) continue;
    const roleObj = rolesById.get(String(row.role_id));
    if (!roleObj) continue;
    const uid = String(row.user_id);
    const list = assignmentsByUser.get(uid) || [];
    if (!list.some((item) => item.id === roleObj.id)) list.push(roleObj);
    assignmentsByUser.set(uid, list);
  }

  const members = (membersRows || []).map((m) => {
    const uid = String(m.user_id);
    const profile = profilesById.get(uid) || {};
    const customRoles = [...(assignmentsByUser.get(uid) || [])].sort((a, b) => {
      const posA = Number.isFinite(Number(a?.position)) ? Number(a.position) : 999;
      const posB = Number.isFinite(Number(b?.position)) ? Number(b.position) : 999;
      if (posA !== posB) return posA - posB;
      return String(a?.name || '').localeCompare(String(b?.name || ''), 'pt-BR');
    });

    const hideStatus = Boolean(profile.hide_status || profile.private_status);
    const hideFavoriteGame = Boolean(profile.hide_favorite_game || profile.private_favorite_game);

    return {
      user_id: uid,
      role: normalizeRoleName(m.role),
      joined_at: m.joined_at || null,
      username: profile.username || profile.full_name || uid,
      avatar_url: profile.avatar_url || '',
      banner_url: profile.banner_url || '',
      bio: profile.bio || '',
      status_text: hideStatus ? '' : profile.status_text || '',
      favorite_game: hideFavoriteGame ? '' : profile.favorite_game || '',
      customRoles,
    };
  }).sort((a, b) => {
    const rankDiff = (ROLE_RANK[a.role] ?? 9) - (ROLE_RANK[b.role] ?? 9);
    if (rankDiff !== 0) return rankDiff;
    return String(a.username || '').localeCompare(String(b.username || ''), 'pt-BR');
  });

  return {
    members,
    roles: sortedRoles,
    assignments: assignmentsRows || [],
    profilesById: Object.fromEntries(profilesById),
  };
}

function createEmptyEntry(ownerUserId = '') {
  return {
    ownerUserId: ownerUserId || '',
    members: [],
    roles: [],
    assignments: [],
    profilesById: {},
    status: 'idle',
    error: '',
    partialErrors: {},
    loadedAt: null,
  };
}

function filterCacheByOwner(cacheMap, ownerUserId) {
  const filtered = {};
  for (const [key, entry] of Object.entries(cacheMap || {})) {
    if (entry && entry.ownerUserId === ownerUserId) filtered[key] = entry;
  }
  return filtered;
}

function isRosterEntryStale(entry, staleAfterMs = DEFAULT_ROSTER_STALE_MS) {
  if (!entry || !entry.loadedAt) return true;
  return Date.now() - entry.loadedAt > staleAfterMs;
}

export function useCommunityRoster({
  supabase,
  serverId,
  currentUserId = '',
  enabled = true,
  staleAfterMs = DEFAULT_ROSTER_STALE_MS,
}) {
  const normalizedUserId = String(currentUserId || '');
  const [cacheByServer, setCacheByServer] = useState({});
  const [realtimeStatus, setRealtimeStatus] = useState('idle');

  const cacheRef = useRef({});
  const requestSeqRef = useRef(new Map());
  const inflightByServerRef = useRef(new Map());
  const staleRefreshTokensRef = useRef(new Map());
  const tokenCounterRef = useRef(0);
  const sessionEpochRef = useRef(0);
  const lastUserIdRef = useRef(normalizedUserId);

  const isValidServer = Boolean(supabase && serverId && serverId !== 'demo');

  const clearRosterCache = useCallback(() => {
    sessionEpochRef.current += 1;
    requestSeqRef.current.clear();
    inflightByServerRef.current.clear();
    staleRefreshTokensRef.current.clear();
    cacheRef.current = {};
    setCacheByServer({});
    setRealtimeStatus('idle');
  }, []);

  useEffect(() => {
    if (lastUserIdRef.current !== normalizedUserId) {
      lastUserIdRef.current = normalizedUserId;
      clearRosterCache();
    }
  }, [normalizedUserId, clearRosterCache]);

  const fetchRoster = useCallback(
    async (targetServerId, { force = false, silent = false, staleToken = null } = {}) => {
      if (!supabase || !targetServerId || targetServerId === 'demo') return null;

      const epochAtStart = sessionEpochRef.current;
      const ownerAtStart = lastUserIdRef.current;
      const existing = cacheRef.current[targetServerId];

      if (
        !force &&
        existing &&
        existing.ownerUserId === ownerAtStart &&
        existing.status === 'ready' &&
        !isRosterEntryStale(existing, staleAfterMs)
      ) return existing;

      const currentInflight = inflightByServerRef.current.get(targetServerId);
      if (
        !force &&
        currentInflight &&
        currentInflight.epoch === epochAtStart &&
        currentInflight.ownerUserId === ownerAtStart
      ) return currentInflight.promise;

      const nextSeq = (requestSeqRef.current.get(targetServerId) || 0) + 1;
      requestSeqRef.current.set(targetServerId, nextSeq);
      const isCurrentRequest = () =>
        epochAtStart === sessionEpochRef.current &&
        ownerAtStart === lastUserIdRef.current &&
        requestSeqRef.current.get(targetServerId) === nextSeq;

      const promise = (async () => {
        if (!silent) {
          const base = cacheRef.current[targetServerId]?.ownerUserId === ownerAtStart
            ? cacheRef.current[targetServerId]
            : createEmptyEntry(ownerAtStart);
          const loadingEntry = { ...base, ownerUserId: ownerAtStart, status: 'loading', error: '' };
          if (isCurrentRequest()) {
            cacheRef.current = { ...cacheRef.current, [targetServerId]: loadingEntry };
            setCacheByServer((prev) =>
              isCurrentRequest()
                ? { ...filterCacheByOwner(prev, ownerAtStart), [targetServerId]: loadingEntry }
                : prev
            );
          }
        }

        try {
          const [membersRes, rolesRes, assignmentsRes] = await Promise.all([
            supabase.from('server_members').select('user_id, role, joined_at').eq('server_id', targetServerId),
            supabase.from('community_roles').select('*').eq('server_id', targetServerId),
            supabase.from('community_member_roles').select('user_id, role_id').eq('server_id', targetServerId),
          ]);

          if (!isCurrentRequest()) return null;
          if (membersRes.error) throw membersRes.error;

          const partialErrors = {};
          if (rolesRes.error) partialErrors.roles = rolesRes.error.message || 'Falha ao carregar cargos da comunidade.';
          if (assignmentsRes.error) partialErrors.assignments = assignmentsRes.error.message || 'Falha ao carregar atribuições de cargos.';

          const userIds = Array.from(new Set([
            ...(membersRes.data || []).map((m) => m.user_id),
            ...(!assignmentsRes.error ? (assignmentsRes.data || []).map((a) => a.user_id) : []),
          ].filter(Boolean)));

          let profilesRows = [];
          if (userIds.length > 0) {
            const profRes = await supabase
              .from('profiles')
              .select('id, username, avatar_url, banner_url, bio, status_text, favorite_game')
              .in('id', userIds);
            if (!isCurrentRequest()) return null;
            if (profRes.error) partialErrors.profiles = profRes.error.message || 'Falha ao carregar perfis dos membros.';
            else if (Array.isArray(profRes.data)) profilesRows = profRes.data;
          }

          if (!isCurrentRequest()) return null;
          const snapshot = buildRosterSnapshot({
            membersRows: membersRes.data || [],
            profilesRows,
            rolesRows: rolesRes.error ? [] : rolesRes.data || [],
            assignmentsRows: assignmentsRes.error ? [] : assignmentsRes.data || [],
          });

          const hasPartialError = Object.keys(partialErrors).length > 0;
          const entry = {
            ownerUserId: ownerAtStart,
            ...snapshot,
            status: hasPartialError ? 'partial' : 'ready',
            error: hasPartialError ? Object.values(partialErrors).join(' ') : '',
            partialErrors,
            loadedAt: Date.now(),
          };

          if (isCurrentRequest()) {
            cacheRef.current = { ...cacheRef.current, [targetServerId]: entry };
            setCacheByServer((prev) =>
              isCurrentRequest()
                ? { ...filterCacheByOwner(prev, ownerAtStart), [targetServerId]: entry }
                : prev
            );
          }
          return entry;
        } catch (err) {
          if (!isCurrentRequest()) return null;
          const message = err?.message || 'Não foi possível carregar os membros da comunidade.';
          const base = cacheRef.current[targetServerId]?.ownerUserId === ownerAtStart
            ? cacheRef.current[targetServerId]
            : createEmptyEntry(ownerAtStart);
          const errorEntry = { ...base, ownerUserId: ownerAtStart, status: 'error', error: message };
          if (isCurrentRequest()) {
            cacheRef.current = { ...cacheRef.current, [targetServerId]: errorEntry };
            setCacheByServer((prev) =>
              isCurrentRequest()
                ? { ...filterCacheByOwner(prev, ownerAtStart), [targetServerId]: errorEntry }
                : prev
            );
          }
          return null;
        } finally {
          const activeInflight = inflightByServerRef.current.get(targetServerId);
          if (activeInflight?.promise === promise) inflightByServerRef.current.delete(targetServerId);
          if (staleToken != null) {
            const refreshKey = `${ownerAtStart}:${targetServerId}`;
            if (staleRefreshTokensRef.current.get(refreshKey) === staleToken) staleRefreshTokensRef.current.delete(refreshKey);
          }
        }
      })();

      inflightByServerRef.current.set(targetServerId, {
        seq: nextSeq,
        epoch: epochAtStart,
        ownerUserId: ownerAtStart,
        promise,
      });
      return promise;
    },
    [supabase, staleAfterMs]
  );

  const invalidateRoster = useCallback(
    (targetServerId, { reload = true, silent = true } = {}) => {
      if (!targetServerId || targetServerId === 'demo') return;
      requestSeqRef.current.set(targetServerId, (requestSeqRef.current.get(targetServerId) || 0) + 1);
      inflightByServerRef.current.delete(targetServerId);
      staleRefreshTokensRef.current.delete(`${lastUserIdRef.current}:${targetServerId}`);

      if (cacheRef.current[targetServerId]) {
        const nextRef = { ...cacheRef.current };
        delete nextRef[targetServerId];
        cacheRef.current = nextRef;
      }
      setCacheByServer((prev) => {
        const next = filterCacheByOwner(prev, lastUserIdRef.current);
        delete next[targetServerId];
        return next;
      });

      if (reload && enabled) void fetchRoster(targetServerId, { force: true, silent });
    },
    [enabled, fetchRoster]
  );

  useEffect(() => {
    if (!enabled || !isValidServer) return;
    const current = cacheRef.current[serverId];
    const belongsToCurrentUser = current && current.ownerUserId === normalizedUserId;

    if (!belongsToCurrentUser || current.status === 'idle' || current.status === 'error') {
      void fetchRoster(serverId, { force: false, silent: false });
      return;
    }

    if (
      (current.status === 'ready' || current.status === 'partial') &&
      isRosterEntryStale(current, staleAfterMs)
    ) {
      const refreshKey = `${normalizedUserId}:${serverId}`;
      if (!staleRefreshTokensRef.current.has(refreshKey)) {
        const staleToken = ++tokenCounterRef.current;
        staleRefreshTokensRef.current.set(refreshKey, staleToken);
        void fetchRoster(serverId, { force: true, silent: true, staleToken });
      }
    }
  }, [enabled, isValidServer, serverId, normalizedUserId, staleAfterMs, fetchRoster]);

  useEffect(() => {
    if (!enabled || !isValidServer || typeof supabase.channel !== 'function') return undefined;

    let debounceTimer = null;
    const epochAtSub = sessionEpochRef.current;
    const scheduleRefresh = () => {
      if (epochAtSub !== sessionEpochRef.current) return;
      if (debounceTimer) clearTimeout(debounceTimer);
      debounceTimer = setTimeout(() => {
        if (epochAtSub !== sessionEpochRef.current) return;
        void fetchRoster(serverId, { force: true, silent: true });
      }, 250);
    };

    const channel = supabase
      .channel(`roster-${serverId}-${epochAtSub}`)
      .on('postgres_changes', { event: '*', schema: 'public', table: 'server_members', filter: `server_id=eq.${serverId}` }, scheduleRefresh)
      .on('postgres_changes', { event: '*', schema: 'public', table: 'community_roles', filter: `server_id=eq.${serverId}` }, scheduleRefresh)
      .on('postgres_changes', { event: '*', schema: 'public', table: 'community_member_roles', filter: `server_id=eq.${serverId}` }, scheduleRefresh)
      .on('postgres_changes', { event: 'UPDATE', schema: 'public', table: 'profiles' }, (payload) => {
        const changedId = payload?.new?.id ? String(payload.new.id) : '';
        if (!changedId) return;
        const currentEntry = cacheRef.current[serverId];
        if (
          currentEntry &&
          currentEntry.ownerUserId === lastUserIdRef.current &&
          currentEntry.profilesById &&
          changedId in currentEntry.profilesById
        ) scheduleRefresh();
      })
      .subscribe((status, err) => {
        if (epochAtSub !== sessionEpochRef.current) return;
        setRealtimeStatus(status);
        if (err && typeof console !== 'undefined' && console.warn) {
          console.warn('[Playnory Roster] Erro na assinatura Realtime:', serverId, status, err);
        }
      });

    return () => {
      if (debounceTimer) clearTimeout(debounceTimer);
      if (typeof supabase.removeChannel === 'function') supabase.removeChannel(channel);
    };
  }, [enabled, isValidServer, serverId, normalizedUserId, supabase, fetchRoster]);

  const safeCacheByServer = filterCacheByOwner(cacheByServer, normalizedUserId);
  const cachedEntry = isValidServer ? safeCacheByServer[serverId] : null;
  const roster = cachedEntry && cachedEntry.ownerUserId === normalizedUserId
    ? cachedEntry
    : createEmptyEntry(normalizedUserId);

  return {
    roster,
    realtimeStatus,
    cacheByServer: safeCacheByServer,
    fetchRoster,
    invalidateRoster,
    clearRosterCache,
  };
}
