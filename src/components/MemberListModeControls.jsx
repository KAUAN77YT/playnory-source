import React from 'react';
import { Columns2, PanelRightClose, Rows3, Users } from 'lucide-react';

export function MemberListModeControls({
  panelId = 'playnory-members-sidebar-panel',
  savedMode,
  effectiveMode,
  isResponsiveOverride = false,
  isMobileViewport = false,
  mobileDrawerOpen = false,
  mobileTriggerRef,
  onSelectMode,
  onToggleMobileDrawer,
}) {
  if (isMobileViewport) {
    return (
      <button
        ref={mobileTriggerRef}
        type="button"
        className={`member-mode-btn member-mobile-trigger ${mobileDrawerOpen ? 'active' : ''}`}
        aria-controls={panelId}
        aria-pressed={mobileDrawerOpen}
        aria-expanded={mobileDrawerOpen}
        aria-haspopup="dialog"
        aria-label={mobileDrawerOpen ? 'Fechar lista de membros' : 'Abrir lista de membros'}
        title={mobileDrawerOpen ? 'Fechar lista de membros' : `Abrir lista de membros (preferência salva: ${savedMode})`}
        onClick={onToggleMobileDrawer}
      >
        <Users size={14} />
        <span>Membros</span>
      </button>
    );
  }

  const normalActive = effectiveMode === 'normal';
  const compactActive = effectiveMode === 'compact';
  const collapsedActive = effectiveMode === 'collapsed';

  return (
    <div className="member-mode-switch" role="group" aria-label="Modo da lista de membros">
      <button
        type="button"
        className={`member-mode-btn ${normalActive ? 'active' : ''}`}
        aria-controls={panelId}
        aria-pressed={normalActive}
        aria-label="Lista de membros normal"
        title={isResponsiveOverride && savedMode === 'normal' ? 'Normal (adaptado para Compacto nesta largura)' : 'Lista de membros: Normal'}
        onClick={() => onSelectMode('normal')}
      >
        <Columns2 size={14} /><span>Normal</span>
      </button>
      <button
        type="button"
        className={`member-mode-btn ${compactActive ? 'active' : ''}`}
        aria-controls={panelId}
        aria-pressed={compactActive}
        aria-label="Lista de membros compacta"
        title={isResponsiveOverride && compactActive ? 'Compacto (adaptação responsiva temporária)' : 'Lista de membros: Compacta'}
        onClick={() => onSelectMode('compact')}
      >
        <Rows3 size={14} /><span>Compacto</span>
      </button>
      <button
        type="button"
        className={`member-mode-btn ${collapsedActive ? 'active' : ''}`}
        aria-controls={panelId}
        aria-pressed={collapsedActive}
        aria-label="Recolher lista de membros"
        title="Lista de membros: Recolhido"
        onClick={() => onSelectMode('collapsed')}
      >
        <PanelRightClose size={14} /><span>Recolhido</span>
      </button>
    </div>
  );
}
