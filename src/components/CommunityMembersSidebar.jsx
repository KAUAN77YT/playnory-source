import React, { useEffect, useMemo, useRef } from 'react';
import { AlertTriangle, Crown, Radio, RefreshCw, Shield, UserCheck, Users, X } from 'lucide-react';

const BASE_ROLE_META = {
  owner: { label: 'Dono', Icon: Crown },
  admin: { label: 'Admin', Icon: Shield },
  moderator: { label: 'Moderador', Icon: UserCheck },
  member: { label: 'Membro', Icon: null },
};

const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'textarea:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',');

function getInitials(name) {
  const clean = String(name || '?').trim();
  if (!clean) return '?';
  const parts = clean.split(/\s+/);
  return parts.length > 1 ? `${parts[0][0]}${parts[1][0]}`.toUpperCase() : clean.slice(0, 2).toUpperCase();
}

function getBaseRoleLabel(role) {
  return BASE_ROLE_META[role]?.label || 'Membro';
}

function buildVoiceUserIdSet(voiceParticipants, knownUserIds) {
  const matched = new Set();
  if (!Array.isArray(voiceParticipants) || voiceParticipants.length === 0) return matched;
  for (const p of voiceParticipants) {
    const ids = [p?.userId, p?.profileId, p?.identity].filter(Boolean);
    for (const candidateId of ids) {
      const normalized = String(candidateId).trim();
      if (knownUserIds.has(normalized)) matched.add(normalized);
    }
  }
  return matched;
}

function getProfileSummary(member, inVoiceUserIds) {
  const inVoice = inVoiceUserIds.has(member.user_id);
  const parts = [];
  if (inVoice) parts.push('Na call');
  if (member.status_text) parts.push(member.status_text);
  if (!member.status_text && member.favorite_game) parts.push(`Favorito: ${member.favorite_game}`);
  return { inVoice, text: parts.join(' • ') };
}

export function CommunityMembersSidebar({
  panelId = 'playnory-members-sidebar-panel',
  mode = 'normal',
  isResponsiveOverride = false,
  isMobileOverlay = false,
  roster,
  voiceParticipants = [],
  currentUserId = '',
  onOpenPublicProfile,
  onRefresh,
  onCloseMobileOverlay,
}) {
  const drawerRef = useRef(null);
  const closeBtnRef = useRef(null);
  const members = roster?.members || [];

  const inVoiceUserIds = useMemo(() => {
    const known = new Set(members.map((m) => String(m.user_id)));
    return buildVoiceUserIdSet(voiceParticipants, known);
  }, [members, voiceParticipants]);

  useEffect(() => {
    if (!isMobileOverlay) return undefined;

    const focusFirst = () => {
      if (closeBtnRef.current && typeof closeBtnRef.current.focus === 'function') {
        closeBtnRef.current.focus();
        return;
      }
      const el = drawerRef.current;
      if (!el) return;
      const focusables = el.querySelectorAll(FOCUSABLE_SELECTOR);
      if (focusables.length > 0) focusables[0].focus();
      else if (typeof el.focus === 'function') el.focus();
    };

    const rafId = typeof requestAnimationFrame === 'function'
      ? requestAnimationFrame(focusFirst)
      : setTimeout(focusFirst, 0);

    const handleTrapKeyDown = (event) => {
      if (event.key !== 'Tab') return;
      const container = drawerRef.current;
      if (!container || typeof document === 'undefined') return;
      const focusables = Array.from(container.querySelectorAll(FOCUSABLE_SELECTOR))
        .filter((node) => node.offsetParent !== null);
      if (focusables.length === 0) {
        event.preventDefault();
        if (typeof container.focus === 'function') container.focus();
        return;
      }
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement;
      if (event.shiftKey) {
        if (active === first || !container.contains(active)) {
          event.preventDefault();
          last.focus();
        }
      } else if (active === last || !container.contains(active)) {
        event.preventDefault();
        first.focus();
      }
    };

    if (typeof document !== 'undefined') document.addEventListener('keydown', handleTrapKeyDown);
    return () => {
      if (typeof requestAnimationFrame === 'function') cancelAnimationFrame(rafId);
      else clearTimeout(rafId);
      if (typeof document !== 'undefined') document.removeEventListener('keydown', handleTrapKeyDown);
    };
  }, [isMobileOverlay]);

  if (!isMobileOverlay && mode === 'collapsed') return null;

  const isCompact = !isMobileOverlay && mode === 'compact';
  const hasPartialError = roster?.status === 'partial';

  const handleSelectMember = (memberUserId) => {
    if (isMobileOverlay && typeof onCloseMobileOverlay === 'function') {
      onCloseMobileOverlay();
      if (typeof requestAnimationFrame === 'function') requestAnimationFrame(() => onOpenPublicProfile?.(memberUserId));
      else setTimeout(() => onOpenPublicProfile?.(memberUserId), 0);
      return;
    }
    onOpenPublicProfile?.(memberUserId);
  };

  const aside = (
    <aside
      id={panelId}
      ref={drawerRef}
      tabIndex={isMobileOverlay ? -1 : undefined}
      className={[
        'chat-members-sidebar',
        isCompact ? 'is-compact' : 'is-normal',
        isMobileOverlay ? 'is-mobile-overlay' : '',
      ].filter(Boolean).join(' ')}
      role={isMobileOverlay ? 'dialog' : undefined}
      aria-modal={isMobileOverlay ? 'true' : undefined}
      aria-label="Membros da comunidade"
    >
      <div className="chat-members-header">
        {!isCompact && (
          <div className="chat-members-title">
            <Users size={15} /><span>Membros</span><small>{members.length}</small>
          </div>
        )}
        <div className="chat-members-header-actions">
          {typeof onRefresh === 'function' && (
            <button
              type="button"
              className="chat-members-icon-btn"
              onClick={onRefresh}
              disabled={roster?.status === 'loading'}
              title="Atualizar lista de membros"
              aria-label="Atualizar lista de membros"
            >
              <RefreshCw size={14} className={roster?.status === 'loading' ? 'spin' : ''} />
            </button>
          )}
          {isMobileOverlay && typeof onCloseMobileOverlay === 'function' && (
            <button
              ref={closeBtnRef}
              type="button"
              className="chat-members-icon-btn"
              onClick={onCloseMobileOverlay}
              title="Fechar lista de membros (Esc)"
              aria-label="Fechar lista de membros"
            >
              <X size={15} />
            </button>
          )}
        </div>
      </div>

      {!isCompact && hasPartialError && (
        <div className="chat-members-partial-warning" role="alert">
          <AlertTriangle size={13} />
          <span>Alguns dados (cargos ou perfis) falharam ao carregar. Clique em atualizar para tentar novamente.</span>
        </div>
      )}
      {!isCompact && isResponsiveOverride && !isMobileOverlay && (
        <div className="chat-members-responsive-note" role="status">
          Modo compacto por largura da janela. Sua preferência salva permanece intacta.
        </div>
      )}

      {roster?.status === 'loading' && members.length === 0 ? (
        <div className="chat-members-state">{!isCompact && <span>Carregando membros...</span>}</div>
      ) : roster?.status === 'error' && members.length === 0 ? (
        <div className="chat-members-state is-error" role="alert">
          {!isCompact && <span>{roster.error || 'Erro ao carregar membros.'}</span>}
        </div>
      ) : members.length === 0 ? (
        <div className="chat-members-state">{!isCompact && <span>Nenhum membro encontrado.</span>}</div>
      ) : (
        <ul className="chat-members-list" role="list">
          {members.map((member) => {
            const baseRoleLabel = getBaseRoleLabel(member.role);
            const customRoles = Array.isArray(member.customRoles) ? member.customRoles : [];
            const accessibleRoleParts = [baseRoleLabel, ...customRoles.map((r) => r?.name).filter(Boolean)];
            const summary = getProfileSummary(member, inVoiceUserIds);
            const isSelf = Boolean(currentUserId && member.user_id === currentUserId);
            const accessibleLabel = `${member.username} — ${accessibleRoleParts.join(', ')}${summary.text ? ` — ${summary.text}` : ''}`;

            return (
              <li key={member.user_id} className="chat-member-item">
                <button
                  type="button"
                  className="chat-member-btn"
                  onClick={() => handleSelectMember(member.user_id)}
                  title={accessibleLabel}
                  aria-label={`Abrir perfil público de ${accessibleLabel}`}
                >
                  <span className="chat-member-avatar-wrap">
                    <span className="avatar chat-member-avatar">
                      {member.avatar_url ? (
                        <img src={member.avatar_url} alt={member.username} loading="lazy" />
                      ) : getInitials(member.username)}
                    </span>
                    {summary.inVoice && <span className="chat-member-voice-dot" aria-hidden="true" title="Na call" />}
                  </span>

                  {!isCompact && (
                    <span className="chat-member-meta">
                      <span className="chat-member-name-row">
                        <strong className="chat-member-name">{member.username}</strong>
                        {isSelf && <span className="chat-member-you">você</span>}
                      </span>
                      <span className="chat-member-roles-list">
                        <span className={`chat-member-role-badge ${member.role !== 'member' ? 'is-base' : 'is-member-base'}`}>
                          {member.role === 'owner' && <Crown size={10} className="chat-member-crown" />}
                          <span>{baseRoleLabel}</span>
                        </span>
                        {customRoles.map((roleObj) => (
                          <span
                            key={roleObj.id}
                            className="chat-member-role-badge"
                            style={roleObj.color ? { borderColor: `${roleObj.color}66`, color: roleObj.color } : undefined}
                          >
                            {roleObj.name}
                          </span>
                        ))}
                      </span>
                      {summary.text && (
                        <span className="chat-member-status">
                          {summary.inVoice && <Radio size={10} />}
                          <span>{summary.text}</span>
                        </span>
                      )}
                    </span>
                  )}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </aside>
  );

  if (!isMobileOverlay) return aside;

  return (
    <div
      className="chat-members-mobile-backdrop"
      role="presentation"
      onClick={(event) => {
        if (event.target === event.currentTarget) onCloseMobileOverlay?.();
      }}
    >
      {aside}
    </div>
  );
}
