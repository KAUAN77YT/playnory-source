import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

export const MEMBER_LIST_STORAGE_KEY = 'playnory_members_sidebar_mode_v1';
export const VALID_MEMBER_MODES = ['normal', 'compact', 'collapsed'];

function hasLocalStorage() {
  try {
    return typeof window !== 'undefined' && Boolean(window.localStorage);
  } catch {
    return false;
  }
}

function readSavedMode() {
  if (!hasLocalStorage()) return 'normal';
  try {
    const raw = window.localStorage.getItem(MEMBER_LIST_STORAGE_KEY);
    if (raw && VALID_MEMBER_MODES.includes(raw)) return raw;
  } catch {
    // Ignora falhas de acesso ao localStorage
  }
  return 'normal';
}

function getViewportWidth() {
  if (typeof window === 'undefined') return 1280;
  return window.innerWidth || 1280;
}

export function useMemberListMode() {
  const [savedMode, setSavedModeState] = useState(readSavedMode);
  const [viewportWidth, setViewportWidth] = useState(getViewportWidth);
  const [mobileDrawerOpen, setMobileDrawerOpen] = useState(false);

  const mobileTriggerRef = useRef(null);
  const lastFocusedBeforeDrawerRef = useRef(null);
  const wasDrawerOpenRef = useRef(false);

  useEffect(() => {
    if (typeof window === 'undefined') return undefined;
    const handleResize = () => setViewportWidth(getViewportWidth());
    window.addEventListener('resize', handleResize);
    return () => window.removeEventListener('resize', handleResize);
  }, []);

  const isMobileViewport = viewportWidth < 700;

  const captureFocusOrigin = useCallback(() => {
    if (typeof document !== 'undefined') lastFocusedBeforeDrawerRef.current = document.activeElement;
  }, []);

  const restoreFocusToTrigger = useCallback(() => {
    const target = mobileTriggerRef.current || lastFocusedBeforeDrawerRef.current;
    if (target && typeof target.focus === 'function') {
      if (typeof requestAnimationFrame === 'function') requestAnimationFrame(() => target.focus());
      else target.focus();
    }
  }, []);

  useEffect(() => {
    if (!isMobileViewport && mobileDrawerOpen) setMobileDrawerOpen(false);
  }, [isMobileViewport, mobileDrawerOpen]);

  useEffect(() => {
    if (wasDrawerOpenRef.current && !mobileDrawerOpen) restoreFocusToTrigger();
    wasDrawerOpenRef.current = mobileDrawerOpen;
  }, [mobileDrawerOpen, restoreFocusToTrigger]);

  useEffect(() => {
    if (!mobileDrawerOpen || typeof window === 'undefined') return undefined;
    const handleKeyDown = (event) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        setMobileDrawerOpen(false);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [mobileDrawerOpen]);

  const setSavedMode = useCallback((nextMode) => {
    if (!VALID_MEMBER_MODES.includes(nextMode)) return;
    setSavedModeState(nextMode);
    if (!hasLocalStorage()) return;
    try {
      window.localStorage.setItem(MEMBER_LIST_STORAGE_KEY, nextMode);
    } catch {
      // Ignora falhas de escrita no localStorage
    }
  }, []);

  const openMobileDrawer = useCallback(() => {
    captureFocusOrigin();
    setMobileDrawerOpen(true);
  }, [captureFocusOrigin]);

  const closeMobileDrawer = useCallback(() => setMobileDrawerOpen(false), []);

  const toggleMobileDrawer = useCallback(() => {
    if (!mobileDrawerOpen) captureFocusOrigin();
    setMobileDrawerOpen((prev) => !prev);
  }, [mobileDrawerOpen, captureFocusOrigin]);

  const { effectiveMode, isResponsiveOverride } = useMemo(() => {
    if (isMobileViewport) return {
      effectiveMode: 'collapsed',
      isResponsiveOverride: savedMode !== 'collapsed',
    };
    if (viewportWidth <= 960 && savedMode === 'normal') return {
      effectiveMode: 'compact',
      isResponsiveOverride: true,
    };
    return { effectiveMode: savedMode, isResponsiveOverride: false };
  }, [isMobileViewport, savedMode, viewportWidth]);

  return {
    savedMode,
    setSavedMode,
    effectiveMode,
    isResponsiveOverride,
    isMobileViewport,
    mobileDrawerOpen,
    mobileTriggerRef,
    openMobileDrawer,
    closeMobileDrawer,
    toggleMobileDrawer,
    viewportWidth,
  };
}
