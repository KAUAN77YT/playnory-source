
import React, { useEffect, useRef, useState } from 'react';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { supabase, isConfigured } from './supabase';
import { Room, RoomEvent, Track } from 'livekit-client';
import './style.css';
import './playnory-themes.css';
import './playnory-notifications.css';
import './playnory-stream.css';
import './playnory-squad-tools.css';
import './styles/playnory-members-sidebar.css';
import { useCommunityRoster } from './hooks/useCommunityRoster';
import { useMemberListMode } from './hooks/useMemberListMode';
import { CommunityMembersSidebar } from './components/CommunityMembersSidebar';
import { MemberListModeControls } from './components/MemberListModeControls';

import {
  Gamepad2,
  Bot,
  Plus,
  Hash,
  Headphones,
  Search,
  Bell,
  BellOff,
  AtSign,
  MessageSquare,
  Send,
  LogOut,
  Users,
  MessageCircle,
  Shield,
  LoaderCircle,
  Settings,
  Palette,
  Sun,
  Moon,
  Camera,
  Image as ImageIcon,
  Save,
  X,
  Sparkles,
  UserPlus,
  Check,
  UserX,
  Mic,
  MicOff,
  PhoneOff,
  Video,
  VideoOff,
  MonitorUp,
  Volume2,
  VolumeX,
  Hand,
  LayoutGrid,
  MoreVertical,
  Smile,
  Trash2,
  Pencil,
  Crown,
  AlertTriangle,
  Crosshair,
  ClipboardList,
  Film,
  MapPin,
  CheckCircle2,
  Clock3,
  Upload,
  Flag,
  Play
} from 'lucide-react';

const fallbackServers = [
  { id: 'demo', name: 'Comunidade Gamer', icon: '🎮' }
];

const PLAYNORY_APPEARANCE_STORAGE_KEY = 'playnory_appearance_v1';

const PLAYNORY_APPEARANCE_THEMES = [
  {
    id: 'purple',
    name: 'Roxo Playnory',
    description: 'A identidade original do Playnory.',
    accent: '#7C5CFF',
    accent2: '#9882FF'
  },
  {
    id: 'blue',
    name: 'Azul',
    description: 'Azul vibrante para destacar a interface.',
    accent: '#2563EB',
    accent2: '#60A5FA'
  },
  {
    id: 'green',
    name: 'Verde',
    description: 'Tons verdes com aparência gamer.',
    accent: '#1F8A5B',
    accent2: '#34B37A'
  },
  {
    id: 'red',
    name: 'Vermelho',
    description: 'Vermelho intenso com contraste alto.',
    accent: '#D93848',
    accent2: '#F05A68'
  },
  {
    id: 'pink',
    name: 'Rosa',
    description: 'Rosa e violeta para uma identidade diferente.',
    accent: '#E04F9F',
    accent2: '#F472B6'
  },
  {
    id: 'orange',
    name: 'Laranja',
    description: 'Laranja energético e dourado.',
    accent: '#E86A17',
    accent2: '#FB923C'
  },
  {
    id: 'cyan',
    name: 'Ciano',
    description: 'Ciano limpo com detalhes azulados.',
    accent: '#0891B2',
    accent2: '#22D3EE'
  },
  {
    id: 'black',
    name: 'Preto minimalista',
    description: 'Acentos neutros e aparência discreta.',
    accent: '#E6E8EC',
    accent2: '#A7AFC2'
  },
  {
    id: 'white',
    name: 'Branco',
    description: 'Tema claro minimalista, limpo e legível.',
    accent: '#181A20',
    accent2: '#5F6778'
  }
];

const DEFAULT_PLAYNORY_APPEARANCE = {
  preset: 'purple',
  mode: 'dark',
  customAccent: ''
};


const DEFAULT_NOTIFICATION_PREFERENCES = {
  direct_messages_enabled: true,
  friend_requests_enabled: true,
  mentions_enabled: true,
  forum_replies_enabled: true,
  community_activity_enabled: true,
  do_not_disturb: false,
  desktop_notifications_enabled: false
};

function formatNotificationTime(value) {
  if (!value) return '';
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return '';

  const now = Date.now();
  const diff = Math.max(0, now - date.getTime());
  const minutes = Math.floor(diff / 60000);
  if (minutes < 1) return 'Agora';
  if (minutes < 60) return `Há ${minutes} min`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `Há ${hours} h`;
  const days = Math.floor(hours / 24);
  if (days < 7) return `Há ${days} dia${days === 1 ? '' : 's'}`;
  return date.toLocaleDateString('pt-BR', { day: '2-digit', month: 'short' });
}

function readPlaynoryAppearance() {
  if (typeof window === 'undefined') {
    return DEFAULT_PLAYNORY_APPEARANCE;
  }

  try {
    const saved = JSON.parse(
      window.localStorage.getItem(PLAYNORY_APPEARANCE_STORAGE_KEY) || 'null'
    );

    const validPreset = PLAYNORY_APPEARANCE_THEMES.some(
      (theme) => theme.id === saved?.preset
    );

    const validMode = saved?.mode === 'light' || saved?.mode === 'dark';
    const validAccent =
      typeof saved?.customAccent === 'string' &&
      /^#[0-9a-fA-F]{6}$/.test(saved.customAccent);

    return {
      preset: validPreset ? saved.preset : 'purple',
      mode: validMode ? saved.mode : 'dark',
      customAccent: validAccent ? saved.customAccent : ''
    };
  } catch {
    return DEFAULT_PLAYNORY_APPEARANCE;
  }
}

const MAX_AVATAR_SIZE = 5 * 1024 * 1024;
const MAX_BANNER_SIZE = 8 * 1024 * 1024;
const ACCEPTED_IMAGE_TYPES = ['image/jpeg', 'image/png', 'image/webp'];

const CHAT_MEDIA_BUCKET = 'chat-media';
const CHAT_MEDIA_MAX_SIZE = 50 * 1024 * 1024;
const CHAT_MEDIA_PREFIX = 'PG_MEDIA_V1:';

const CHAT_MEDIA_TYPES = [
  'image/jpeg',
  'image/png',
  'image/webp',
  'image/gif',
  'video/mp4',
  'video/webm',
  'video/quicktime',
  'video/x-matroska'
];

const CHAT_EMOJIS = [
  '😀', '😃', '😄', '😁', '😆', '😅', '😂', '🤣',
  '😊', '😍', '🥰', '😘', '😎', '🤔', '😴', '😭',
  '😡', '🤯', '🥳', '😱', '👍', '👎', '👏', '🙏',
  '🔥', '💀', '❤️', '💙', '💜', '🎮', '🏆', '🚀'
];

const COMMUNITY_ROLE_PERMISSION_GROUPS = [
  {
    title: 'Comunidade',
    items: [
      { key: 'manage_community', label: 'Gerenciar comunidade' },
      { key: 'manage_channels', label: 'Criar, editar e excluir canais' },
      { key: 'manage_roles', label: 'Gerenciar cargos e permissões' }
    ]
  },
  {
    title: 'Membros e moderação',
    items: [
      { key: 'manage_members', label: 'Gerenciar membros' },
      { key: 'kick_members', label: 'Remover membros' },
      { key: 'ban_members', label: 'Banir membros' }
    ]
  },
  {
    title: 'Mensagens e mídia',
    items: [
      { key: 'send_messages', label: 'Enviar mensagens' },
      { key: 'delete_messages', label: 'Apagar mensagens' },
      { key: 'attach_media', label: 'Enviar imagens e vídeos' }
    ]
  },
  {
    title: 'Fóruns e enquetes',
    items: [
      { key: 'create_forum_posts', label: 'Criar publicações no fórum' },
      { key: 'manage_forum', label: 'Gerenciar publicações e respostas' },
      { key: 'create_polls', label: 'Criar enquetes' },
      { key: 'manage_polls', label: 'Gerenciar enquetes' }
    ]
  },
  {
    title: 'Canais de voz',
    items: [
      { key: 'join_voice', label: 'Entrar em canais de voz' },
      { key: 'mute_members', label: 'Silenciar membros' },
      { key: 'move_members', label: 'Mover membros entre canais' }
    ]
  }
];

const EMPTY_COMMUNITY_ROLE_PERMISSIONS = Object.fromEntries(
  COMMUNITY_ROLE_PERMISSION_GROUPS.flatMap((group) =>
    group.items.map((item) => [item.key, false])
  )
);

function parseChatMessageContent(content) {
  const raw = String(content || '');

  if (!raw.startsWith(CHAT_MEDIA_PREFIX)) {
    return { text: raw, attachment: null };
  }

  try {
    const parsed = JSON.parse(raw.slice(CHAT_MEDIA_PREFIX.length));

    return {
      text: typeof parsed.text === 'string' ? parsed.text : '',
      attachment:
        parsed.attachment &&
        typeof parsed.attachment.path === 'string'
          ? parsed.attachment
          : null
    };
  } catch {
    return { text: raw, attachment: null };
  }
}

async function hydrateChatMediaMessages(rows) {
  return Promise.all(
    (rows || []).map(async (row) => {
      const parsed = parseChatMessageContent(row.content);
      let mediaUrl = '';

      if (parsed.attachment?.path) {
        const { data, error } = await supabase.storage
          .from(CHAT_MEDIA_BUCKET)
          .createSignedUrl(parsed.attachment.path, 60 * 60 * 24 * 7);

        if (!error) {
          mediaUrl = data?.signedUrl || '';
        }
      }

      return {
        ...row,
        mediaText: parsed.text,
        mediaAttachment: parsed.attachment,
        mediaUrl
      };
    })
  );
}

function formatMediaSize(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) return '';

  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(0)} KB`;
  }

  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
async function uploadCommunityIcon(file, userId, serverId) {
  const allowedTypes = [
    'image/png',
    'image/jpeg',
    'image/webp'
  ];

  if (!allowedTypes.includes(file.type)) {
    throw new Error('Escolha uma imagem PNG, JPG ou WEBP.');
  }

  if (file.size > 5 * 1024 * 1024) {
    throw new Error('A imagem deve ter no máximo 5 MB.');
  }

  const extension =
    file.type === 'image/png' ? 'png' :
    file.type === 'image/webp' ? 'webp' : 'jpg';

  const filePath =
    `${userId}/server-icons/${serverId}-${Date.now()}.${extension}`;

  const { error } = await supabase.storage
    .from('profile-media')
    .upload(filePath, file, {
      cacheControl: '3600',
      contentType: file.type,
      upsert: false
    });

  if (error) throw error;

  const { data } = supabase.storage
    .from('profile-media')
    .getPublicUrl(filePath);

  if (!data?.publicUrl) {
    throw new Error('Não foi possível obter o endereço da imagem.');
  }

  return data.publicUrl;
}

function getAssistantReply(message) {
  const text = String(message || '').toLocaleLowerCase('pt-BR');

  if (/\b(oi|olá|ola|e aí|eai|bom dia|boa tarde|boa noite)\b/.test(text)) {
    return 'Olá! 😊 Sou o Assistente Pessoal Gamer. Posso orientar você pela Playnory e explicar como usar os recursos. O que você gostaria de fazer?';
  }

  if (/amigo|amizade|adicionar.*pessoa|pedido/.test(text)) {
    return 'Para adicionar alguém, abra Amigos & PV na barra inferior e entre na aba Adicionar. Pesquise pelo nome de jogador e use o botão de adicionar. Quando a pessoa aceitar o pedido, ela aparecerá na sua lista de amigos.';
  }

  if (/comunidade|servidor|criar.*grupo|grupo/.test(text)) {
    return 'Para criar uma comunidade, use o botão + na barra inferior, escolha um nome e confirme. Depois você poderá selecionar a comunidade e usar os canais disponíveis.';
  }

  if (/mensagem|pv|privad|conversa/.test(text)) {
    return 'Para mandar uma mensagem privada, abra Amigos & PV, selecione um amigo e escreva no campo de mensagem na parte inferior da conversa.';
  }

  if (/call|chamada|voz|microfone|áudio|audio|câmera|camera/.test(text)) {
    return 'Para entrar em uma call, selecione uma comunidade real na barra inferior e clique em Entrar na call, na seção Canais de voz. Depois, use os controles para ativar o microfone e a câmera.';
  }

  if (/compartilh|tela|ecrã|monitor/.test(text)) {
    return 'Durante uma call, clique no botão de compartilhar tela. Escolha a janela ou tela que deseja compartilhar e confirme.';
  }

  if (/perfil|foto|avatar|nick|nome de jogador|banner/.test(text)) {
    return 'Para editar seu perfil, clique no seu nome ou avatar no canto superior direito e abra as definições do perfil.';
  }

  if (/pesquis|encontrar.*jogador/.test(text)) {
    return 'Para encontrar alguém, entre em Amigos & PV, abra Adicionar e pesquise pelo nome de jogador.';
  }

  return 'Ainda estou na primeira etapa da minha construção. Por enquanto, consigo orientar sobre amigos, mensagens privadas, comunidades, perfil e chamadas. A conexão com o modelo de inteligência artificial será feita em uma próxima etapa.';
}

function formatCallDuration(totalSeconds) {
  const mins = Math.floor(totalSeconds / 60);
  const secs = totalSeconds % 60;

  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

const PLAYNORY_SQUAD_BOARD_STORAGE_KEY = 'playnory_squad_board_local_v1';
const PLAYNORY_REPLAY_ROOM_STORAGE_KEY = 'playnory_replay_room_local_v1';

// Mapas da rotação competitiva do VALORANT em dezembro de 2026.
const PLAYNORY_VALORANT_COMPETITIVE_MAPS = [
  'Abyss', 'Bind', 'Corrode', 'Haven', 'Lotus', 'Summit', 'Sunset'
];

// Minimap de terreno da ilha Barrier Bay (Fortnite Infinite, v44.00).
// Arquivo de referência: Fortnite Archives / 44_00.
const PLAYNORY_FORTNITE_BARRIER_BAY_IMAGE =
  'https://raw.githubusercontent.com/yaelbrinkert/fortnite-archives/1e2ef629a0a32eef3444af5032b5a2cdc044aa0d/chapter_unknown/season_unknown/44_00/Apollo_Terrain_Minimap.png';

function readPlaynoryLocalFeature(key, fallback) {
  if (typeof window === 'undefined') return fallback;
  try {
    const parsed = JSON.parse(window.localStorage.getItem(key) || 'null');
    return parsed && typeof parsed === 'object' ? parsed : fallback;
  } catch {
    return fallback;
  }
}

function createDefaultSquadBoard() {
  return {
    title: 'Operação Squad',
    game: 'Fortnite',
    mapName: 'Barrier Bay',
    phase: 'planejamento',
    strategy: '',
    members: [],
    markers: [],
    checklist: [
      { id: 'drop-point', label: 'Definir ponto de pouso', done: false },
      { id: 'rotation', label: 'Combinar a rota de rotação', done: false },
      { id: 'roles', label: 'Confirmar as funções da equipe', done: false }
    ]
  };
}

function createDefaultReplayRoom() {
  return {
    title: 'Revisão da partida',
    game: 'Fortnite',
    videoUrl: '',
    markers: []
  };
}

function formatReplayTimestamp(value) {
  const total = Math.max(0, Math.floor(Number(value) || 0));
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}`;
}

/* =========================================================
   COMPONENTE PRINCIPAL
========================================================= */

export default function App() {
  const [session, setSession] = useState(null);
  const [profile, setProfile] = useState(null);
  const [servers, setServers] = useState(fallbackServers);
  const [channels, setChannels] = useState([]);
  const [activeServer, setActiveServer] = useState('demo');
  const [activeChannel, setActiveChannel] = useState('');
  const [messages, setMessages] = useState([]);
  const [draft, setDraft] = useState('');

  const [authMode, setAuthMode] = useState('login');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [username, setUsername] = useState('');

  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');

  const [newServer, setNewServer] = useState(false);
  const [serverName, setServerName] = useState('');

  const [serverIconEmoji, setServerIconEmoji] = useState('\u{1F3AE}');
  const [serverIconFile, setServerIconFile] = useState(null);
  const [serverIconPreview, setServerIconPreview] = useState('');

  const [profileSettingsOpen, setProfileSettingsOpen] = useState(false);
  const [viewedProfile, setViewedProfile] = useState(null);
  const [appearance, setAppearance] = useState(readPlaynoryAppearance);


  // CENTRAL DE NOTIFICAÇÕES
  const [notifications, setNotifications] = useState([]);
  const [notificationsOpen, setNotificationsOpen] = useState(false);
  const [notificationSettingsOpen, setNotificationSettingsOpen] = useState(false);
  const [notificationsLoading, setNotificationsLoading] = useState(false);
  const [notificationPreferences, setNotificationPreferences] = useState({
    ...DEFAULT_NOTIFICATION_PREFERENCES
  });
  const notificationPreferencesRef = useRef(notificationPreferences);

  useEffect(() => {
    notificationPreferencesRef.current = notificationPreferences;
  }, [notificationPreferences]);

  useEffect(() => {
    const selectedTheme = PLAYNORY_APPEARANCE_THEMES.find(
      (theme) => theme.id === appearance.preset
    ) || PLAYNORY_APPEARANCE_THEMES[0];

    const accent = appearance.customAccent || selectedTheme.accent;
    const root = document.documentElement;

    root.dataset.playnoryMode = appearance.mode;
    root.dataset.playnoryPreset = appearance.preset;
    root.dataset.theme =
      appearance.preset === 'black'
        ? 'black-minimal'
        : appearance.preset === 'purple'
          ? 'playnory-purple'
          : appearance.preset;

    root.style.setProperty('--playnory-accent', accent);
    root.style.setProperty('--playnory-accent-2', selectedTheme.accent2);

    if (appearance.customAccent) {
      const hex = appearance.customAccent.replace('#', '');
      const channels = [0, 2, 4].map((index) =>
        parseInt(hex.slice(index, index + 2), 16) / 255
      );
      const linear = channels.map((value) =>
        value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
      );
      const luminance =
        0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
      const contrastText = luminance > 0.42 ? '#0A0B0D' : '#FFFFFF';

      root.style.setProperty('--theme-accent-primary', accent);
      root.style.setProperty(
        '--theme-accent-primary-hover',
        `color-mix(in srgb, ${accent} 82%, black)`
      );
      root.style.setProperty('--theme-accent-primary-text', contrastText);
    } else {
      root.style.removeProperty('--theme-accent-primary');
      root.style.removeProperty('--theme-accent-primary-hover');
      root.style.removeProperty('--theme-accent-primary-text');
    }

    root.style.colorScheme = appearance.mode;

    try {
      window.localStorage.setItem(
        PLAYNORY_APPEARANCE_STORAGE_KEY,
        JSON.stringify(appearance)
      );
    } catch (error) {
      console.warn('Não foi possível salvar a aparência neste dispositivo:', error);
    }
  }, [appearance]);

  // CONFIGURAÇÕES DA COMUNIDADE
  const [communitySettingsOpen, setCommunitySettingsOpen] = useState(false);
  const [communitySettingsTab, setCommunitySettingsTab] = useState('geral');

  const [assistantOpen, setAssistantOpen] = useState(false);
  const [assistantDraft, setAssistantDraft] = useState('');
  const [assistantLoading, setAssistantLoading] = useState(false);

  const [assistantMessages, setAssistantMessages] = useState([
    {
      id: 'assistant-welcome',
      role: 'assistant',
      content:
        'Olá! Eu sou o Assistente Pessoal Gamer. Posso ajudar você a conhecer a Plataforma Gamer, encontrar amigos, criar comunidades e usar as chamadas. O que você precisa?'
    }
  ]);

  const assistantEndRef = useRef(null);

  // 'community' = comunidades/canais | 'social' = Amigos & PV
  const [viewMode, setViewMode] = useState('community');

  // FÓRUM DA COMUNIDADE
  const [communitySection, setCommunitySection] = useState('chat');
  const [forumPosts, setForumPosts] = useState([]);
  const [forumLoading, setForumLoading] = useState(false);
  const [forumSaving, setForumSaving] = useState(false);
  const [forumError, setForumError] = useState('');
  const [forumAuthorProfiles, setForumAuthorProfiles] = useState({});
  const [forumComposerOpen, setForumComposerOpen] = useState(false);
  const [forumTitle, setForumTitle] = useState('');
  const [forumBody, setForumBody] = useState('');
  const [forumPostType, setForumPostType] = useState('discussion');
  const [forumPollOptions, setForumPollOptions] = useState(['', '']);
  const [forumFilter, setForumFilter] = useState('all');
  const [forumExpandedPostId, setForumExpandedPostId] = useState('');
  const [forumReplyDrafts, setForumReplyDrafts] = useState({});
  const [forumActionBusy, setForumActionBusy] = useState(false);
  const [socialTab, setSocialTab] = useState('friends');

  // PLAYNORY SQUAD IQ
  const [squadPreferences, setSquadPreferences] = useState([]);
  const [squadCandidates, setSquadCandidates] = useState([]);
  const [squadLoading, setSquadLoading] = useState(false);
  const [squadSaving, setSquadSaving] = useState(false);
  const [squadGameName, setSquadGameName] = useState('');
  const [squadPlayMode, setSquadPlayMode] = useState('ambos');
  const [squadSkillLevel, setSquadSkillLevel] = useState('qualquer');
  const [squadPreferredRole, setSquadPreferredRole] = useState('Qualquer função');
  const [squadVoiceChat, setSquadVoiceChat] = useState(true);
  const [squadLookingForTeam, setSquadLookingForTeam] = useState(true);


  // PLAYNORY SQUAD BOARD — protótipo local por comunidade
  const [squadBoards, setSquadBoards] = useState(() =>
    readPlaynoryLocalFeature(PLAYNORY_SQUAD_BOARD_STORAGE_KEY, {})
  );
  const [boardMemberDraft, setBoardMemberDraft] = useState('');
  const [boardRoleDraft, setBoardRoleDraft] = useState('Fragger');
  const [boardChecklistDraft, setBoardChecklistDraft] = useState('');
  const [boardMarkerDraft, setBoardMarkerDraft] = useState('');
  const [boardMarkerCell, setBoardMarkerCell] = useState('A1');
  const [boardMarkerKind, setBoardMarkerKind] = useState('objetivo');
  const [valorantMapImages, setValorantMapImages] = useState({});
  const [valorantMapsLoading, setValorantMapsLoading] = useState(false);

  // PLAYNORY REPLAY ROOM — revisão local de gravações
  const [replayRooms, setReplayRooms] = useState(() =>
    readPlaynoryLocalFeature(PLAYNORY_REPLAY_ROOM_STORAGE_KEY, {})
  );
  const [replayLocalVideo, setReplayLocalVideo] = useState(null);
  const [replayDuration, setReplayDuration] = useState(0);
  const [replayCurrentTime, setReplayCurrentTime] = useState(0);
  const [replayMarkerTitle, setReplayMarkerTitle] = useState('');
  const [replayMarkerNote, setReplayMarkerNote] = useState('');
  const [replayMarkerKind, setReplayMarkerKind] = useState('destaque');
  const replayVideoRef = useRef(null);
  const replayFileInputRef = useRef(null);

  const [friendSearch, setFriendSearch] = useState('');
  const [searchResults, setSearchResults] = useState([]);
  const [searchingUsers, setSearchingUsers] = useState(false);

  const [friendships, setFriendships] = useState([]);
  const [profilesById, setProfilesById] = useState(new Map());
// PLAYNORY GAME ACTIVITY
const [playnoryRunningProcesses, setPlaynoryRunningProcesses] = useState([]);
const [playnoryDetectedGame, setPlaynoryDetectedGame] = useState(null);
const [playnoryGameIcon, setPlaynoryGameIcon] = useState(null);
useEffect(() => {
  if (!isTauri()) return undefined;

  let active = true;
  let intervalId;
  let lastIconKey = '';
  let iconRequestId = 0;

  const checkRunningProcesses = async () => {
    try {
      const processes = await invoke('list_running_processes');
const gameSignatures = [
  {
    name: 'Fortnite',
    pattern: /fortniteclient-win64-shipping\.exe/i
  },
  {
    name: 'VALORANT',
    pattern: /valorant-win64-shipping\.exe/i
  },
  {
    name: 'Minecraft',
    pattern: /minecraft\.windows\.exe/i
  },
  {
    name: 'Counter-Strike 2',
    pattern: /(^|[\\/])cs2\.exe$/i
  },
  {
    name: 'Roblox',
    pattern: /robloxplayerbeta\.exe/i
  },
  {
    name: 'Grand Theft Auto V',
    pattern: /(^|[\\/])gta5\.exe$/i
  },
  {
    name: 'Rocket League',
    pattern: /rocketleague\.exe/i
  },
  {
    name: 'Apex Legends',
    pattern: /r5apex\.exe/i
  },
  {
    name: 'Overwatch 2',
    pattern: /overwatch\.exe/i
  },
  {
    name: 'Rainbow Six Siege',
    pattern: /rainbowsix(_vulkan)?\.exe/i
  },
  {
    name: 'League of Legends',
    pattern: /league of legends\.exe/i
  }
];

let detectedGame = null;

for (const game of gameSignatures) {
  const process = (processes || []).find((item) =>
    game.pattern.test(
      `${item.name || ''} ${item.executable || ''}`
    )
  );

  if (process) {
    detectedGame = {
      name: game.name,
      processName: process.name,
      executable: process.executable
    };
    break;
  }
}

// Reconhecimento genérico de jogos instalados pela Steam ou Epic Games
if (!detectedGame) {
  for (const process of processes || []) {
    const path = String(process.executable || '').replace(/\\/g, '/');

    const match = path.match(
      /\/(?:steamapps\/common|epic games)\/([^/]+)\//i
    );

    if (match && !/^(launcher|commonredist|steamworks shared|redist|prerequisites)$/i.test(match[1])) {
      detectedGame = {
        name: match[1].replace(/[_-]+/g, ' ').trim(),
        processName: process.name,
        executable: process.executable
      };
      break;
    }
  }
}

if (active) {
  setPlaynoryRunningProcesses(processes || []);
  setPlaynoryDetectedGame(detectedGame);

  if (detectedGame) {
    const iconKey = `${detectedGame.processName}|${detectedGame.executable || ''}`;

    if (iconKey !== lastIconKey) {
      lastIconKey = iconKey;
      const requestId = ++iconRequestId;

      setPlaynoryGameIcon(null);

      invoke('get_process_icon', {
        processName: detectedGame.processName,
        executable: detectedGame.executable || null
      })
        .then((iconDataUrl) => {
          if (active && requestId === iconRequestId) {
            setPlaynoryGameIcon(iconDataUrl || null);
          }
        })
        .catch((error) => {
          console.error('Erro ao extrair ícone do jogo:', error);
        });
    }
  } else if (lastIconKey) {
    lastIconKey = '';
    iconRequestId++;
    setPlaynoryGameIcon(null);
  }
}
    } catch (error) {
      console.error('Erro ao consultar processos:', error);
    }
  };

  checkRunningProcesses();
  intervalId = window.setInterval(checkRunningProcesses, 5000);

  return () => {
    active = false;
    window.clearInterval(intervalId);
  };
}, []);

  const [activeFriendId, setActiveFriendId] = useState('');
  const [activeDmConversationId, setActiveDmConversationId] = useState('');
  const [dmMessages, setDmMessages] = useState([]);
  const [dmDraft, setDmDraft] = useState('');
  const [dmLoading, setDmLoading] = useState(false);

  const channelMediaInputRef = useRef(null);
  const dmMediaInputRef = useRef(null);

  const [emojiPickerFor, setEmojiPickerFor] = useState('');
  const [mediaUpload, setMediaUpload] = useState(null);
  const [messageActionBusyId, setMessageActionBusyId] = useState('');
  const [chatPermissions, setChatPermissions] = useState({
    loading: true,
    sendMessages: false,
    attachMedia: false,
    deleteOthersMessages: false
  });

  // Estado da Call (LiveKit)
  const roomRef = useRef(null);

  const [voiceConnected, setVoiceConnected] = useState(false);
  const [voiceBusy, setVoiceBusy] = useState(false);

  const [voiceServerId, setVoiceServerId] = useState('');
  const [voiceServerName, setVoiceServerName] = useState('');

  const [microphoneEnabled, setMicrophoneEnabled] = useState(false);
  const [cameraEnabled, setCameraEnabled] = useState(false);
  const [deafened, setDeafened] = useState(false);
  const [handRaised, setHandRaised] = useState(false);
  const [screenShareEnabled, setScreenShareEnabled] = useState(false);
  const [screenShareOptionsOpen, setScreenShareOptionsOpen] = useState(false);
  const [screenShareAudioEnabled, setScreenShareAudioEnabled] = useState(true);
  const [screenShareQuality, setScreenShareQuality] = useState('720p30');
  const [screenShareBusy, setScreenShareBusy] = useState(false);

  const [voiceParticipants, setVoiceParticipants] = useState([]);
  const [callSeconds, setCallSeconds] = useState(0);
  const [stageTab, setStageTab] = useState('call');

  const memberListMode = useMemberListMode();
  const shouldLoadCommunityRoster = Boolean(
    isConfigured && session?.user?.id && activeServer !== 'demo' &&
    (communitySettingsOpen || (viewMode === 'community' && communitySection === 'chat' && stageTab === 'chat'))
  );
  const communityRoster = useCommunityRoster({
    supabase, serverId: activeServer, currentUserId: session?.user?.id || '', enabled: shouldLoadCommunityRoster,
  });
  const shouldShowMembersSidebar = Boolean(
    viewMode === 'community' && communitySection === 'chat' && stageTab === 'chat' &&
    activeServer !== 'demo' && session?.user?.id
  );
  const mobileMembersDrawerOpen = Boolean(
    shouldShowMembersSidebar && memberListMode.isMobileViewport && memberListMode.mobileDrawerOpen
  );
  const assistantSidebarOffset = !shouldShowMembersSidebar || memberListMode.isMobileViewport
    ? '0px'
    : memberListMode.effectiveMode === 'normal'
      ? 'calc(var(--pn-members-sidebar-normal-width, 260px) + var(--pn-members-sidebar-gap, 12px))'
      : memberListMode.effectiveMode === 'compact'
        ? 'calc(var(--pn-members-sidebar-compact-width, 68px) + var(--pn-members-sidebar-gap, 12px))'
        : '0px';

  useEffect(() => {
    if (!shouldShowMembersSidebar && memberListMode.mobileDrawerOpen) memberListMode.closeMobileDrawer();
  }, [shouldShowMembersSidebar, memberListMode.mobileDrawerOpen, memberListMode.closeMobileDrawer]);

  useEffect(() => {
    memberListMode.closeMobileDrawer();
  }, [activeServer, memberListMode.closeMobileDrawer]);

  const currentSquadBoardGameForEffect = (squadBoards[activeServer] || createDefaultSquadBoard()).game;

  useEffect(() => {
    try {
      window.localStorage.setItem(
        PLAYNORY_SQUAD_BOARD_STORAGE_KEY,
        JSON.stringify(squadBoards)
      );
    } catch (error) {
      console.warn('Não foi possível salvar o Squad Board neste dispositivo:', error);
    }
  }, [squadBoards]);

  useEffect(() => {
    const isValorant = String(currentSquadBoardGameForEffect || '').trim().toLowerCase() === 'valorant';
    if (!isValorant) return undefined;

    let cancelled = false;
    setValorantMapsLoading(true);

    fetch('https://valorant-api.com/v1/maps')
      .then((response) => {
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        return response.json();
      })
      .then((payload) => {
        if (cancelled) return;
        const nextImages = {};
        (payload?.data || []).forEach((map) => {
          if (PLAYNORY_VALORANT_COMPETITIVE_MAPS.includes(map.displayName)) {
            nextImages[map.displayName] = map.displayIcon || map.listViewIcon || '';
          }
        });
        setValorantMapImages(nextImages);
      })
      .catch((error) => {
        console.warn('Não foi possível carregar as imagens dos mapas do VALORANT:', error);
      })
      .finally(() => {
        if (!cancelled) setValorantMapsLoading(false);
      });

    return () => { cancelled = true; };
  }, [currentSquadBoardGameForEffect]);

  useEffect(() => {
    try {
      window.localStorage.setItem(
        PLAYNORY_REPLAY_ROOM_STORAGE_KEY,
        JSON.stringify(replayRooms)
      );
    } catch (error) {
      console.warn('Não foi possível salvar o Replay Room neste dispositivo:', error);
    }
  }, [replayRooms]);

  useEffect(() => {
    setReplayLocalVideo(null);
    setReplayDuration(0);
    setReplayCurrentTime(0);
  }, [activeServer]);

  useEffect(() => {
    return () => {
      if (replayLocalVideo?.url) {
        URL.revokeObjectURL(replayLocalVideo.url);
      }
    };
  }, [replayLocalVideo?.url]);

  const activeChannelObj = channels.find(
    (channel) => channel.id === activeChannel
  );

  const activeServerObj = servers.find(
    (server) => server.id === activeServer
  );


  const currentSquadBoard = squadBoards[activeServer] || createDefaultSquadBoard();
  const currentReplayRoom = replayRooms[activeServer] || createDefaultReplayRoom();
  const boardGameNormalized = String(currentSquadBoard.game || '').trim().toLowerCase();
  const isFortniteBoard = boardGameNormalized.includes('fortnite');
  const isValorantBoard = boardGameNormalized === 'valorant';
  const boardGameSelectValue = isFortniteBoard ? 'Fortnite' : isValorantBoard ? 'VALORANT' : 'Outro';
  const currentBoardMapName = isFortniteBoard
    ? 'Barrier Bay'
    : isValorantBoard
      ? (currentSquadBoard.mapName || PLAYNORY_VALORANT_COMPETITIVE_MAPS[0])
      : '';
  const currentBoardMapImage = isFortniteBoard
    ? PLAYNORY_FORTNITE_BARRIER_BAY_IMAGE
    : isValorantBoard
      ? (valorantMapImages[currentBoardMapName] || '')
      : '';

  function selectBoardGame(game) {
    if (game === 'Fortnite') {
      updateSquadBoard({ game: 'Fortnite', mapName: 'Barrier Bay' });
    } else if (game === 'VALORANT') {
      updateSquadBoard({
        game: 'VALORANT',
        mapName: currentSquadBoard.mapName && PLAYNORY_VALORANT_COMPETITIVE_MAPS.includes(currentSquadBoard.mapName)
          ? currentSquadBoard.mapName
          : 'Abyss'
      });
    } else {
      updateSquadBoard({ game: '', mapName: '' });
    }
  }

  function updateSquadBoard(updater) {
    setSquadBoards((current) => {
      const existing = current[activeServer] || createDefaultSquadBoard();
      const updated = typeof updater === 'function'
        ? updater(existing)
        : { ...existing, ...updater };
      return { ...current, [activeServer]: updated };
    });
  }

  function updateReplayRoom(updater) {
    setReplayRooms((current) => {
      const existing = current[activeServer] || createDefaultReplayRoom();
      const updated = typeof updater === 'function'
        ? updater(existing)
        : { ...existing, ...updater };
      return { ...current, [activeServer]: updated };
    });
  }

  function addBoardMember(event) {
    event.preventDefault();
    const name = boardMemberDraft.trim();
    if (!name) return;
    updateSquadBoard((current) => ({
      ...current,
      members: [
        ...(current.members || []),
        {
          id: `member-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
          name: name.slice(0, 40),
          role: boardRoleDraft,
          ready: false
        }
      ]
    }));
    setBoardMemberDraft('');
  }

  function toggleBoardMemberReady(memberId) {
    updateSquadBoard((current) => ({
      ...current,
      members: (current.members || []).map((member) =>
        member.id === memberId ? { ...member, ready: !member.ready } : member
      )
    }));
  }

  function removeBoardMember(memberId) {
    updateSquadBoard((current) => ({
      ...current,
      members: (current.members || []).filter((member) => member.id !== memberId)
    }));
  }

  function addBoardChecklistItem(event) {
    event.preventDefault();
    const label = boardChecklistDraft.trim();
    if (!label) return;
    updateSquadBoard((current) => ({
      ...current,
      checklist: [
        ...(current.checklist || []),
        { id: `task-${Date.now()}`, label: label.slice(0, 100), done: false }
      ]
    }));
    setBoardChecklistDraft('');
  }

  function toggleBoardChecklistItem(itemId) {
    updateSquadBoard((current) => ({
      ...current,
      checklist: (current.checklist || []).map((item) =>
        item.id === itemId ? { ...item, done: !item.done } : item
      )
    }));
  }

  function addBoardMarker(event) {
    event.preventDefault();
    const label = boardMarkerDraft.trim();
    if (!label) return;
    updateSquadBoard((current) => ({
      ...current,
      markers: [
        ...(current.markers || []),
        {
          id: `pin-${Date.now()}`,
          cell: boardMarkerCell,
          label: label.slice(0, 70),
          kind: boardMarkerKind
        }
      ]
    }));
    setBoardMarkerDraft('');
  }

  function removeBoardMarker(markerId) {
    updateSquadBoard((current) => ({
      ...current,
      markers: (current.markers || []).filter((marker) => marker.id !== markerId)
    }));
  }

  function handleReplayFile(event) {
    const file = event.target.files?.[0];
    if (!file) return;
    if (!file.type.startsWith('video/')) {
      setNotice('Escolha um arquivo de vídeo compatível.');
      event.target.value = '';
      return;
    }
    if (file.size > 250 * 1024 * 1024) {
      setNotice('Para esta primeira versão, o arquivo local deve ter até 250 MB.');
      event.target.value = '';
      return;
    }
    const url = URL.createObjectURL(file);
    setReplayLocalVideo({ url, name: file.name });
    setReplayDuration(0);
    setReplayCurrentTime(0);
    updateReplayRoom({ title: file.name.replace(/\.[^.]+$/, '').slice(0, 100) || 'Revisão da partida' });
    event.target.value = '';
  }

  function addReplayMarker(event) {
    event.preventDefault();
    const title = replayMarkerTitle.trim();
    if (!title) return;
    const seconds = Number(replayVideoRef.current?.currentTime || 0);
    updateReplayRoom((current) => ({
      ...current,
      markers: [
        ...(current.markers || []),
        {
          id: `replay-mark-${Date.now()}`,
          seconds,
          title: title.slice(0, 80),
          note: replayMarkerNote.trim().slice(0, 500),
          kind: replayMarkerKind
        }
      ].sort((a, b) => a.seconds - b.seconds)
    }));
    setReplayMarkerTitle('');
    setReplayMarkerNote('');
  }

  function jumpToReplayMarker(marker) {
    const video = replayVideoRef.current;
    if (!video) return;
    video.currentTime = Math.max(0, Number(marker.seconds) || 0);
    setReplayCurrentTime(video.currentTime);
    video.play().catch(() => {});
  }

  function removeReplayMarker(markerId) {
    updateReplayRoom((current) => ({
      ...current,
      markers: (current.markers || []).filter((marker) => marker.id !== markerId)
    }));
  }

  useEffect(() => {
    let active = true;

    async function loadChatPermissions() {
      if (!session?.user?.id || !activeServer || activeServer === 'demo') {
        setChatPermissions({
          loading: false,
          sendMessages: false,
          attachMedia: false,
          deleteOthersMessages: false
        });
        return;
      }

      setChatPermissions((current) => ({ ...current, loading: true }));

      try {
        const [sendResult, attachResult, deleteResult] = await Promise.all([
          supabase.rpc('can_use_community_message_permission', {
            p_server_id: activeServer,
            p_permission: 'send_messages'
          }),
          supabase.rpc('can_use_community_message_permission', {
            p_server_id: activeServer,
            p_permission: 'attach_media'
          }),
          supabase.rpc('can_delete_community_messages', {
            p_server_id: activeServer
          })
        ]);

        const failed = [sendResult, attachResult, deleteResult].find(
          (result) => result.error
        );
        if (failed?.error) throw failed.error;

        if (!active) return;
        setChatPermissions({
          loading: false,
          sendMessages: sendResult.data === true,
          attachMedia: attachResult.data === true,
          deleteOthersMessages: deleteResult.data === true
        });
      } catch (error) {
        if (!active) return;
        console.error('Não foi possível carregar as permissões do chat:', error);
        setChatPermissions({
          loading: false,
          sendMessages: false,
          attachMedia: false,
          deleteOthersMessages: false
        });
      }
    }

    void loadChatPermissions();
    return () => {
      active = false;
    };
  }, [activeServer, session?.user?.id]);

  const displayName =
    profile?.username ||
    session?.user?.user_metadata?.username ||
    session?.user?.email?.split('@')[0] ||
    'Jogador';

  function insertChatEmoji(target, emoji) {
    if (target === 'dm') {
      setDmDraft((current) => `${current}${emoji}`);
    } else {
      setDraft((current) => `${current}${emoji}`);
    }

    setEmojiPickerFor('');
  }

  /* =========================================================
     ANEXOS DO CHAT
  ========================================================= */

  async function sendChatAttachment(file, target) {
    if (!file || !session || !isConfigured) return;

    const isDm = target === 'dm';
    const destinationId = isDm
      ? activeDmConversationId
      : activeChannel;

    if (!destinationId) {
      setNotice(
        isDm
          ? 'Abra uma conversa privada antes de anexar mídia.'
          : 'Escolha um canal antes de anexar mídia.'
      );
      return;
    }

    if (!isDm && (!chatPermissions.sendMessages || !chatPermissions.attachMedia)) {
      setNotice('Seu cargo não permite enviar mensagens com anexos neste canal.');
      return;
    }

    if (!CHAT_MEDIA_TYPES.includes(file.type)) {
      setNotice(
        'Formato não suportado. Use JPG, PNG, WEBP, GIF, MP4, WEBM, MOV ou MKV.'
      );
      return;
    }

    if (file.size > CHAT_MEDIA_MAX_SIZE) {
      setNotice(
        'O arquivo ultrapassa o limite de 50 MB do Supabase Free. Escolha um arquivo menor.'
      );
      return;
    }

    if (file.size <= 0) {
      setNotice('O arquivo está vazio. Escolha outro arquivo.');
      return;
    }

    const caption = (isDm ? dmDraft : draft).trim();

    const safeName = file.name
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .replace(/[^a-zA-Z0-9._-]/g, '-')
      .replace(/-+/g, '-')
      .slice(-100) || 'media-file';

    const folder = isDm ? 'dms' : 'channels';

    const objectPath =
      `${folder}/${destinationId}/${session.user.id}-${Date.now()}-${safeName}`;

    setMediaUpload({
      target,
      name: file.name,
      percent: 0
    });

    setEmojiPickerFor('');

    try {
      const { data, error } = await supabase.storage
        .from(CHAT_MEDIA_BUCKET)
        .upload(objectPath, file, {
          cacheControl: '3600',
          contentType: file.type,
          upsert: false
        });

      if (error) throw error;

      const messageContent = `${CHAT_MEDIA_PREFIX}${JSON.stringify({
        text: caption,
        attachment: {
          path: data?.path || objectPath,
          name: file.name,
          mimeType: file.type,
          size: file.size
        }
      })}`;

      const table = isDm ? 'direct_messages' : 'messages';

      const payload = isDm
        ? {
            conversation_id: destinationId,
            sender_id: session.user.id,
            content: messageContent
          }
        : {
            channel_id: destinationId,
            user_id: session.user.id,
            content: messageContent
          };

      const { error: messageError } = await supabase
        .from(table)
        .insert(payload);

      if (messageError) throw messageError;

      if (isDm) {
        setDmDraft('');
      } else {
        setDraft('');
      }

      setNotice('Mídia enviada com sucesso!');
    } catch (uploadError) {
      setNotice(
        uploadError?.message ||
        'Não foi possível enviar a mídia. Confira o bucket chat-media e suas políticas.'
      );
    } finally {
      setMediaUpload(null);
    }
  }

  /* =========================================================
     ASSISTENTE
  ========================================================= */

async function addAssistantExchange(rawMessage) {
  const content = String(rawMessage || '').trim();

  if (!content || assistantLoading) return;

  const messageId =
    `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;

  const history = assistantMessages
    .filter(
      (message) =>
        ['user', 'assistant'].includes(message.role) &&
        typeof message.content === 'string'
    )
    .slice(-10)
    .map((message) => ({
      role: message.role,
      content: message.content
    }));

  setAssistantMessages((current) => [
    ...current,
    {
      id: `${messageId}-user`,
      role: 'user',
      content
    }
  ]);

  setAssistantDraft('');
  setAssistantLoading(true);

  try {
    const { data, error } = await supabase.functions.invoke(
      'playnory-assistant',
      {
        body: {
          message: content,
          history
        }
      }
    );

    if (error) {
      let errorMessage = error.message || 'Erro ao conectar com o assistente.';

      if (error.context && typeof error.context.json === 'function') {
        try {
          const details = await error.context.json();

          errorMessage =
            details.details ||
            details.error ||
            errorMessage;
        } catch {
          // Mantém a mensagem original.
        }
      }

      throw new Error(errorMessage);
    }

    if (data?.error) {
      throw new Error(data.error);
    }

    const reply =
      typeof data?.reply === 'string'
        ? data.reply.trim()
        : '';

    if (!reply) {
      throw new Error('A inteligência artificial não retornou uma resposta.');
    }

    setAssistantMessages((current) => [
      ...current,
      {
        id: `${messageId}-assistant`,
        role: 'assistant',
        content: reply
      }
    ]);

  } catch (error) {
    console.error('Erro no Assistente Playnory:', error);

    setAssistantMessages((current) => [
      ...current,
      {
        id: `${messageId}-assistant-error`,
        role: 'assistant',
        content: `Não consegui responder agora. ${error.message || 'Verifique sua conexão e tente novamente.'}`
      }
    ]);

  } finally {
    setAssistantLoading(false);
  }
}

function handleAssistantSubmit(event) {
  event.preventDefault();

  if (assistantLoading) return;

  addAssistantExchange(assistantDraft);
}


  useEffect(() => {
    if (!assistantOpen) return;

    assistantEndRef.current?.scrollIntoView({
      behavior: 'smooth',
      block: 'end'
    });
  }, [assistantMessages, assistantOpen]);

  /* =========================================================
     TEMPORIZADOR DA CALL
  ========================================================= */

  useEffect(() => {
    if (!voiceConnected) {
      setCallSeconds(0);
      return undefined;
    }

    const timer = window.setInterval(() => {
      setCallSeconds((prev) => prev + 1);
    }, 1000);

    return () => window.clearInterval(timer);
  }, [voiceConnected]);

  /* =========================================================
     AUTENTICAÇÃO
  ========================================================= */

  useEffect(() => {
    if (!isConfigured) return undefined;

    supabase.auth.getSession().then(({ data, error }) => {
      if (error) setNotice(error.message);
      setSession(data?.session ?? null);
    });

    const {
      data: { subscription }
    } = supabase.auth.onAuthStateChange((_event, nextSession) => {
      setSession(nextSession);
    });

    return () => subscription.unsubscribe();
  }, []);

  /* =========================================================
     CENTRAL DE NOTIFICAÇÕES — CARGA E TEMPO REAL
  ========================================================= */

  useEffect(() => {
    const userId = session?.user?.id;
    if (!userId || !isConfigured) {
      setNotifications([]);
      setNotificationsLoading(false);
      setNotificationPreferences({ ...DEFAULT_NOTIFICATION_PREFERENCES });
      return undefined;
    }

    let alive = true;
    setNotificationsLoading(true);

    async function loadNotificationData() {
      const [notificationResult, preferenceResult] = await Promise.all([
        supabase
          .from('user_notifications')
          .select('id,recipient_id,actor_id,type,title,body,data,created_at,read_at')
          .eq('recipient_id', userId)
          .order('created_at', { ascending: false })
          .limit(60),
        supabase
          .from('notification_preferences')
          .select('direct_messages_enabled,friend_requests_enabled,mentions_enabled,forum_replies_enabled,community_activity_enabled,do_not_disturb,desktop_notifications_enabled')
          .eq('user_id', userId)
          .maybeSingle()
      ]);

      if (!alive) return;

      if (notificationResult.error) {
        console.error('Erro ao carregar notificações:', notificationResult.error);
      } else {
        setNotifications(notificationResult.data || []);
      }

      if (preferenceResult.error) {
        console.error('Erro ao carregar preferências de notificações:', preferenceResult.error);
      } else {
        setNotificationPreferences({
          ...DEFAULT_NOTIFICATION_PREFERENCES,
          ...(preferenceResult.data || {})
        });
      }
      setNotificationsLoading(false);
    }

    void loadNotificationData();

    const realtimeChannel = supabase
      .channel(`user-notifications-${userId}`)
      .on(
        'postgres_changes',
        {
          event: 'INSERT',
          schema: 'public',
          table: 'user_notifications',
          filter: `recipient_id=eq.${userId}`
        },
        (payload) => {
          if (!alive || !payload?.new?.id) return;
          const incoming = payload.new;
          setNotifications((current) => {
            if (current.some((item) => item.id === incoming.id)) return current;
            return [incoming, ...current].slice(0, 60);
          });

          const preferences = notificationPreferencesRef.current;
          if (
            preferences.desktop_notifications_enabled &&
            !preferences.do_not_disturb &&
            typeof window !== 'undefined' &&
            'Notification' in window &&
            window.Notification.permission === 'granted'
          ) {
            try {
              new window.Notification(incoming.title || 'Playnory', {
                body: incoming.body || 'Você recebeu uma notificação.',
                tag: incoming.id
              });
            } catch (notificationError) {
              console.warn('Não foi possível exibir a notificação do sistema:', notificationError);
            }
          }
        }
      )
      .on(
        'postgres_changes',
        {
          event: 'UPDATE',
          schema: 'public',
          table: 'user_notifications',
          filter: `recipient_id=eq.${userId}`
        },
        (payload) => {
          if (!alive || !payload?.new?.id) return;
          setNotifications((current) => current.map((item) =>
            item.id === payload.new.id ? { ...item, ...payload.new } : item
          ));
        }
      )
      .subscribe();

    return () => {
      alive = false;
      supabase.removeChannel(realtimeChannel);
    };
  }, [session?.user?.id]);

  /* =========================================================
     CARREGAMENTO INICIAL
  ========================================================= */

  useEffect(() => {
    if (!session || !isConfigured) {
      setProfile(null);
      setServers(fallbackServers);
      setChannels([]);
      setMessages([]);
      setFriendships([]);
      setProfilesById(new Map());
      setActiveFriendId('');
      setActiveDmConversationId('');
      setDmMessages([]);
      setViewMode('community');

      return undefined;
    }

    let alive = true;

    (async () => {
      const { data: profileData, error: profileError } = await supabase
        .from('profiles')
        .select('*')
        .eq('id', session.user.id)
        .maybeSingle();

      if (profileError && alive) {
        setNotice(
          `Não foi possível carregar o teu perfil: ${profileError.message}`
        );
      }

      if (alive && profileData) {
        setProfile(profileData);
      }

      await loadServers(session.user.id, alive);
      await loadFriendships(session.user.id, alive);
    })();

    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session]);

  async function loadServers(userId, alive = true) {
    const { data, error } = await supabase
      .from('server_members')
      .select('server_id, servers(id,name,icon,owner_id)')
      .eq('user_id', userId);
  console.log('[Playnory] Resultado de loadServers:', { userId, data, error });

    if (error) {
      if (alive) setNotice(error.message);
      return;
    }

    const list = (data || [])
      .map((row) => row.servers)
      .filter(Boolean);

    if (!alive) return;

    setServers(list);

    if (list.length) {
      setActiveServer(list[0].id);
      await loadChannels(list[0].id, alive);
    } else {
      setChannels([]);
      setActiveChannel('');
      setMessages([]);
      setActiveServer('demo');
    }
  }

  async function loadChannels(serverId, alive = true) {
    const { data, error } = await supabase
      .from('channels')
      .select('*')
      .eq('server_id', serverId)
      .order('created_at');

    if (error) {
      if (alive) setNotice(error.message);
      return;
    }

    if (!alive) return;

    setChannels(data || []);

    if (data?.length) {
      setActiveChannel((current) =>
        data.some((channel) => channel.id === current)
          ? current
          : data[0].id
      );
    } else {
      setActiveChannel('');
      setMessages([]);
    }
  }

  async function loadFriendships(userId, alive = true) {
    if (!userId || !isConfigured) return;

    const { data, error } = await supabase
      .from('friendships')
      .select('*')
      .or(`requester_id.eq.${userId},addressee_id.eq.${userId}`)
      .order('created_at', { ascending: false });

    if (error) {
      if (alive) setNotice(error.message);
      return;
    }

    if (!alive) return;

    const rows = data || [];
    setFriendships(rows);

    const otherIds = [
      ...new Set(
        rows
          .map((item) =>
            item.requester_id === userId
              ? item.addressee_id
              : item.requester_id
          )
          .filter(Boolean)
      )
    ];

    if (otherIds.length) {
      const { data: usersData } = await supabase
        .from('profiles')
        .select('id,username,avatar_url,status_text,favorite_game')
        .in('id', otherIds);

      if (!alive) return;

      setProfilesById(
        new Map(
          (usersData || []).map((user) => [user.id, user])
        )
      );
    } else {
      setProfilesById(new Map());
    }
  }

  /* =========================================================
     PLAYNORY SQUAD IQ
  ========================================================= */

  async function loadSquadData() {
    if (!session?.user?.id) return;

    setSquadLoading(true);

    try {
      // Preferências do próprio jogador.
      const { data: ownRows, error: ownError } = await supabase
        .from('squad_preferences')
        .select('*')
        .eq('user_id', session.user.id)
        .order('updated_at', { ascending: false });

      if (ownError) throw ownError;

      const ownPreferences = ownRows || [];
      setSquadPreferences(ownPreferences);

      const activePreferences = ownPreferences.filter(
        (item) => item.looking_for_team
      );

      if (!activePreferences.length) {
        setSquadCandidates([]);
        return;
      }

      // Só aparecem jogadores que marcaram que estão procurando equipe.
      const { data: publicRows, error: candidatesError } = await supabase
        .from('squad_preferences')
        .select('*')
        .eq('looking_for_team', true)
        .neq('user_id', session.user.id)
        .limit(100);

      if (candidatesError) throw candidatesError;

      const ownGames = new Set(
        activePreferences.map((item) => item.game_name.trim().toLocaleLowerCase('pt-BR'))
      );

      const matchingRows = (publicRows || []).filter((candidate) =>
        ownGames.has(candidate.game_name.trim().toLocaleLowerCase('pt-BR'))
      );

      const candidateIds = [
        ...new Set(matchingRows.map((item) => item.user_id).filter(Boolean))
      ];

      if (!candidateIds.length) {
        setSquadCandidates([]);
        return;
      }

      const { data: profileRows, error: profilesError } = await supabase
        .from('profiles')
        .select('id,username,avatar_url,status_text,favorite_game')
        .in('id', candidateIds);

      if (profilesError) throw profilesError;

      const profileMap = new Map(
        (profileRows || []).map((item) => [item.id, item])
      );

      const scoredCandidates = matchingRows
        .map((candidate) => {
          const candidateGame = candidate.game_name.trim().toLocaleLowerCase('pt-BR');
          const possibleMatches = activePreferences.filter(
            (own) => own.game_name.trim().toLocaleLowerCase('pt-BR') === candidateGame
          );

          const scores = possibleMatches.map((own) => {
            let score = 50;

            const compatibleMode =
              own.play_mode === candidate.play_mode ||
              own.play_mode === 'ambos' ||
              candidate.play_mode === 'ambos';
            if (compatibleMode) score += 15;

            const compatibleLevel =
              own.skill_level === candidate.skill_level ||
              own.skill_level === 'qualquer' ||
              candidate.skill_level === 'qualquer';
            if (compatibleLevel) score += 15;

            if (own.voice_chat === candidate.voice_chat) score += 10;

            const ownRole = own.preferred_role || 'Qualquer função';
            const candidateRole = candidate.preferred_role || 'Qualquer função';
            if (
              ownRole !== 'Qualquer função' &&
              candidateRole !== 'Qualquer função' &&
              ownRole !== candidateRole
            ) {
              score += 10;
            }

            return Math.min(score, 100);
          });

          return {
            ...candidate,
            profile: profileMap.get(candidate.user_id) || null,
            compatibility: Math.max(...scores, 50)
          };
        })
        .sort((a, b) => b.compatibility - a.compatibility);

      setSquadCandidates(scoredCandidates);
    } catch (error) {
      console.error('Erro ao carregar Squad IQ:', error);
      setNotice(error.message || 'Não foi possível carregar o Squad IQ.');
    } finally {
      setSquadLoading(false);
    }
  }

  async function saveSquadPreference(event) {
    event.preventDefault();

    const gameName = squadGameName.trim();

    if (!session?.user?.id) {
      setNotice('Entre na sua conta para usar o Squad IQ.');
      return;
    }

    if (!gameName) {
      setNotice('Digite o nome de um jogo.');
      return;
    }

    setSquadSaving(true);

    try {
      const { error } = await supabase
        .from('squad_preferences')
        .upsert(
          {
            user_id: session.user.id,
            game_name: gameName,
            play_mode: squadPlayMode,
            skill_level: squadSkillLevel,
            preferred_role: squadPreferredRole,
            voice_chat: squadVoiceChat,
            looking_for_team: squadLookingForTeam,
            updated_at: new Date().toISOString()
          },
          { onConflict: 'user_id,game_name' }
        );

      if (error) throw error;

      setNotice(`Preferências de ${gameName} salvas!`);
      setSquadGameName('');
      await loadSquadData();
    } catch (error) {
      console.error('Erro ao salvar preferência do Squad IQ:', error);
      setNotice(error.message || 'Não foi possível salvar suas preferências.');
    } finally {
      setSquadSaving(false);
    }
  }

  async function deleteSquadPreference(preferenceId) {
    if (!preferenceId || !session?.user?.id) return;

    try {
      const { error } = await supabase
        .from('squad_preferences')
        .delete()
        .eq('id', preferenceId)
        .eq('user_id', session.user.id);

      if (error) throw error;

      setNotice('Preferência removida.');
      await loadSquadData();
    } catch (error) {
      console.error('Erro ao remover preferência do Squad IQ:', error);
      setNotice(error.message || 'Não foi possível remover a preferência.');
    }
  }

  /* =========================================================
     MENSAGENS DOS CANAIS EM TEMPO REAL
  ========================================================= */

  useEffect(() => {
    if (!session || !activeChannel || !isConfigured) {
      setMessages([]);
      return undefined;
    }

    let alive = true;

    const attachProfiles = async (rows) => {
      const withMedia = await hydrateChatMediaMessages(rows || []);

      const userIds = [
        ...new Set(
          withMedia.map((row) => row.user_id).filter(Boolean)
        )
      ];

      if (!userIds.length) return withMedia;

     const { data: profiles } = await supabase
      .from('profiles')
      .select('id,username,avatar_url,banner_url,bio,status_text,favorite_game')
      .in('id', userIds);

      const profileMap = new Map(
        (profiles || []).map((item) => [item.id, item])
      );

      return withMedia.map((row) => ({
        ...row,
        profile: profileMap.get(row.user_id) || null
      }));
    };

    (async () => {
      const { data, error } = await supabase
        .from('messages')
        .select('id,content,created_at,user_id,channel_id')
        .eq('channel_id', activeChannel)
        .order('created_at', { ascending: true })
        .limit(100);

      if (!alive) return;

      if (error) {
        setNotice(error.message);
        return;
      }

      setMessages(await attachProfiles(data || []));
    })();

    const channel = supabase
      .channel(`messages-${activeChannel}`)
      .on(
        'postgres_changes',
        {
          event: 'INSERT',
          schema: 'public',
          table: 'messages',
          filter: `channel_id=eq.${activeChannel}`
        },
        async (payload) => {
          const hydrated = await attachProfiles([payload.new]);

          if (alive) {
            setMessages((current) =>
              current.some(
                (message) => message.id === payload.new.id
              )
                ? current
                : [...current, hydrated[0]]
            );
          }
        }
      )
      .subscribe();

    return () => {
      alive = false;
      supabase.removeChannel(channel);
    };
  }, [session, activeChannel]);

  /* =========================================================
     MENSAGENS PRIVADAS EM TEMPO REAL
  ========================================================= */

  useEffect(() => {
    if (!session || !activeDmConversationId || !isConfigured) {
      setDmMessages([]);
      return undefined;
    }

    let alive = true;

    (async () => {
      setDmLoading(true);

      const { data, error } = await supabase
        .from('direct_messages')
        .select('id,conversation_id,sender_id,content,created_at')
        .eq('conversation_id', activeDmConversationId)
        .order('created_at', { ascending: true })
        .limit(150);

      if (!alive) return;

      setDmLoading(false);

      if (error) {
        setNotice(error.message);
        return;
      }

      setDmMessages(
        await hydrateChatMediaMessages(data || [])
      );
    })();

    const dmChannel = supabase
      .channel(`dm-${activeDmConversationId}`)
      .on(
        'postgres_changes',
        {
          event: 'INSERT',
          schema: 'public',
          table: 'direct_messages',
          filter: `conversation_id=eq.${activeDmConversationId}`
        },
        async (payload) => {
          if (!alive) return;

          const [hydratedMessage] =
            await hydrateChatMediaMessages([payload.new]);

          if (!alive) return;

          setDmMessages((current) =>
            current.some(
              (item) => item.id === payload.new.id
            )
              ? current
              : [...current, hydratedMessage]
          );
        }
      )
      .subscribe();

    return () => {
      alive = false;
      supabase.removeChannel(dmChannel);
    };
  }, [session, activeDmConversationId]);

  /* =========================================================
     AMIGOS E MENSAGENS PRIVADAS
  ========================================================= */

  async function searchPlayers(event) {
    event?.preventDefault?.();

    const term = friendSearch.trim();

    if (!term || !session) {
      setSearchResults([]);
      return;
    }

    setSearchingUsers(true);

    try {
      const { data, error } = await supabase
        .from('profiles')
        .select('id,username,avatar_url,status_text,favorite_game')
        .ilike('username', `%${term}%`)
        .neq('id', session.user.id)
        .limit(20);

      if (error) throw error;

      setSearchResults(data || []);
    } catch (error) {
      setNotice(error.message || 'Erro ao pesquisar jogadores.');
    } finally {
      setSearchingUsers(false);
    }
  }

  function findFriendshipWith(targetUserId) {
    if (!session) return null;

    return friendships.find(
      (item) =>
        (item.requester_id === session.user.id &&
          item.addressee_id === targetUserId) ||
        (item.addressee_id === session.user.id &&
          item.requester_id === targetUserId)
    );
  }

  async function sendFriendRequest(targetUserId) {
    if (!session || !targetUserId) return;

    setBusy(true);

    try {
      const { error } = await supabase
        .from('friendships')
        .insert({
          requester_id: session.user.id,
          addressee_id: targetUserId,
          status: 'pending'
        });

      if (error) throw error;

      await loadFriendships(session.user.id);
      setNotice('Pedido de amizade enviado!');
    } catch (error) {
      setNotice(error.message || 'Não foi possível enviar o pedido.');
    } finally {
      setBusy(false);
    }
  }

  async function respondFriendRequest(friendshipId, nextStatus) {
    if (!session || !friendshipId) return;

    setBusy(true);

    try {
      if (nextStatus === 'rejected') {
        const { error } = await supabase
          .from('friendships')
          .delete()
          .eq('id', friendshipId)
          .eq('addressee_id', session.user.id);

        if (error) throw error;

        setNotice('Pedido recusado.');
      } else {
        const { error } = await supabase
          .from('friendships')
          .update({ status: 'accepted' })
          .eq('id', friendshipId)
          .eq('addressee_id', session.user.id);

        if (error) throw error;

        setNotice('Amizade aceita!');
      }

      await loadFriendships(session.user.id);
    } catch (error) {
      setNotice(error.message || 'Não foi possível atualizar o pedido.');
    } finally {
      setBusy(false);
    }
  }

  async function openDirectMessageWith(friendId) {
    if (!session || !friendId) return;

    setActiveFriendId(friendId);
    setDmLoading(true);

    try {
      const { data: existingRows, error: fetchError } =
        await supabase
          .from('direct_conversations')
          .select('*')
          .or(
            `and(user_one_id.eq.${session.user.id},user_two_id.eq.${friendId}),and(user_one_id.eq.${friendId},user_two_id.eq.${session.user.id})`
          )
          .limit(1);

      if (fetchError) throw fetchError;

      if (existingRows && existingRows.length > 0) {
        setActiveDmConversationId(existingRows[0].id);
        return;
      }

      const [firstId, secondId] = [
        session.user.id,
        friendId
      ].sort();

      const { data: created, error: createError } =
        await supabase
          .from('direct_conversations')
          .insert({
            user_one_id: firstId,
            user_two_id: secondId
          })
          .select('*')
          .single();

      if (createError) throw createError;

      setActiveDmConversationId(created.id);
    } catch (error) {
      setNotice(error.message || 'Não foi possível abrir o PV.');
    } finally {
      setDmLoading(false);
    }
  }

  async function sendDirectMessage(event) {
    event.preventDefault();

    const content = dmDraft.trim();

    if (!content || !session || !activeDmConversationId) return;

    setDmDraft('');

    const { error } = await supabase
      .from('direct_messages')
      .insert({
        conversation_id: activeDmConversationId,
        sender_id: session.user.id,
        content
      });

    if (error) {
      setDmDraft(content);
      setNotice(error.message);
    }
  }

  /* =========================================================
     LIVEKIT
  ========================================================= */

  function updateVoiceParticipants(room) {
    const local = room.localParticipant;

    const localCameraPublication =
      local.getTrackPublication(Track.Source.Camera);

    const localScreenPublication =
      local.getTrackPublication(Track.Source.ScreenShare);

    setScreenShareEnabled(Boolean(localScreenPublication?.track));

    const participants = [
      {
        identity: local.identity,
        name: local.name || displayName,
        avatarUrl: profile?.avatar_url || '',
        isSpeaking: local.isSpeaking,
        isLocal: true,

        cameraTrack:
          localCameraPublication &&
          !localCameraPublication.isMuted
            ? localCameraPublication.track || null
            : null,

        screenTrack:
          localScreenPublication?.track || null
      },

      ...Array.from(room.remoteParticipants.values()).map(
        (participant) => {
          const cameraPublication =
            participant.getTrackPublication(Track.Source.Camera);

          const screenPublication =
            participant.getTrackPublication(Track.Source.ScreenShare);

          return {
            identity: participant.identity,
            name: participant.name || participant.identity,
            avatarUrl: '',
            isSpeaking: participant.isSpeaking,
            isLocal: false,

            cameraTrack:
              cameraPublication &&
              !cameraPublication.isMuted
                ? cameraPublication.track || null
                : null,

            screenTrack:
              screenPublication?.track || null
          };
        }
      )
    ];

    setVoiceParticipants(participants);
  }

  function applyAudioMuteState(muted) {
    document
      .querySelectorAll('audio[data-lk-voice-track="true"]')
      .forEach((audioEl) => {
        audioEl.muted = muted;
      });
  }

  function cleanupRemoteMedia() {
    document
      .querySelectorAll(
        'audio[data-lk-voice-track="true"], video[data-lk-voice-track="true"]'
      )
      .forEach((el) => el.remove());
  }

  async function joinVoice() {
    if (
      !session ||
      !activeServer ||
      activeServer === 'demo'
    ) {
      setNotice(
        'Entra numa comunidade real antes de aceder à call.'
      );
      return;
    }

    if (roomRef.current || voiceBusy) return;

    setVoiceBusy(true);
    setNotice('');

    let room = null;

    try {
      const livekitUrl = import.meta.env.VITE_LIVEKIT_URL;

      if (!livekitUrl) {
        throw new Error(
          'Endereço do LiveKit não configurado no .env.'
        );
      }

      const roomName = `community-${activeServer}`;

      const { data, error } = await supabase.functions.invoke(
        'livekit-token',
        {
          body: { roomName }
        }
      );

      if (error) {
        let message = error.message;

        try {
          if (
            error.context &&
            typeof error.context.json === 'function'
          ) {
            const details = await error.context.json();
            message = details.error || message;
          }
        } catch {
          // Mantém mensagem original.
        }

        throw new Error(message);
      }

      if (!data?.token) {
        throw new Error(
          data?.error ||
          'Não foi possível obter o token da call.'
        );
      }

      room = new Room({
        adaptiveStream: true,
        dynacast: true
      });

      roomRef.current = room;

      room.on(RoomEvent.TrackSubscribed, (track) => {
        if (track.kind === Track.Kind.Audio) {
          const audioElement = track.attach();

          audioElement.autoplay = true;
          audioElement.muted = deafened;
          audioElement.setAttribute('playsinline', '');
          audioElement.setAttribute(
            'data-lk-voice-track',
            'true'
          );

          audioElement.style.display = 'none';
          document.body.appendChild(audioElement);
        }

        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.TrackUnsubscribed, (track) => {
        track.detach().forEach((element) => element.remove());
        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.LocalTrackPublished, () => {
        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.LocalTrackUnpublished, () => {
        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.TrackMuted, () => {
        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.TrackUnmuted, () => {
        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.ParticipantConnected, () => {
        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.ParticipantDisconnected, () => {
        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.ParticipantNameChanged, () => {
        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.ActiveSpeakersChanged, () => {
        updateVoiceParticipants(room);
      });

      room.on(RoomEvent.Disconnected, () => {
        if (roomRef.current === room) {
          roomRef.current = null;
        }

        cleanupRemoteMedia();

        setVoiceConnected(false);
        setVoiceBusy(false);
        setMicrophoneEnabled(false);
        setCameraEnabled(false);
        setScreenShareEnabled(false);
        setHandRaised(false);
        setVoiceServerId('');
        setVoiceServerName('');
        setVoiceParticipants([]);
        setCallSeconds(0);
      });

      await room.connect(livekitUrl, data.token);

      if (roomRef.current !== room) {
        throw new Error(
          'A ligação da call foi interrompida.'
        );
      }

      setVoiceConnected(true);
      setStageTab('call');
      setVoiceServerId(activeServer);
      setVoiceServerName(
        activeServerObj?.name || 'Comunidade'
      );

      setMicrophoneEnabled(false);
      setCameraEnabled(false);
      setScreenShareEnabled(false);
      setHandRaised(false);
      setCallSeconds(0);

      updateVoiceParticipants(room);
      setNotice('Entraste na call!');
    } catch (error) {
      if (room) {
        try {
          await room.disconnect();
        } catch {
          // Ignora falha ao desligar ligação incompleta.
        }
      }

      if (roomRef.current === room) {
        roomRef.current = null;
      }

      cleanupRemoteMedia();

      setVoiceConnected(false);
      setMicrophoneEnabled(false);
      setCameraEnabled(false);
      setScreenShareEnabled(false);
      setHandRaised(false);
      setVoiceServerId('');
      setVoiceServerName('');
      setVoiceParticipants([]);
      setCallSeconds(0);

      setNotice(
        error.message || 'Não foi possível ligar à call.'
      );
    } finally {
      setVoiceBusy(false);
    }
  }

  async function leaveVoice() {
    const room = roomRef.current;
    roomRef.current = null;

    try {
      if (room) {
        await room.disconnect();
      }
    } catch (error) {
      console.error('Erro ao sair da call:', error);
    } finally {
      cleanupRemoteMedia();

      setVoiceConnected(false);
      setMicrophoneEnabled(false);
      setCameraEnabled(false);
      setScreenShareEnabled(false);
      setHandRaised(false);
      setVoiceServerId('');
      setVoiceServerName('');
      setVoiceParticipants([]);
      setCallSeconds(0);

      setNotice('Saíste da call.');
    }
  }

  async function toggleMicrophone() {
    const room = roomRef.current;

    if (!room || !voiceConnected) return;

    const nextState = !microphoneEnabled;

    try {
      await room.localParticipant.setMicrophoneEnabled(
        nextState
      );

      setMicrophoneEnabled(nextState);
      updateVoiceParticipants(room);
    } catch {
      setNotice(
        'Não foi possível alternar o microfone. Verifica as permissões de áudio.'
      );
    }
  }

  async function toggleCamera() {
    const room = roomRef.current;

    if (!room || !voiceConnected) return;

    const nextState = !cameraEnabled;

    try {
      await room.localParticipant.setCameraEnabled(
        nextState
      );

      setCameraEnabled(nextState);
      updateVoiceParticipants(room);
    } catch {
      setNotice(
        'Não foi possível alternar a câmara.'
      );
    }
  }

  function toggleDeafen() {
    const nextMuted = !deafened;

    setDeafened(nextMuted);
    applyAudioMuteState(nextMuted);
  }

  const SCREEN_SHARE_QUALITIES = {
    '4k120': { width: 3840, height: 2160, frameRate: 120 },
    '1080p60': { width: 1920, height: 1080, frameRate: 60 },
    '1080p30': { width: 1920, height: 1080, frameRate: 30 },
    '720p60': { width: 1280, height: 720, frameRate: 60 },
    '720p30': { width: 1280, height: 720, frameRate: 30 },
    '480p30': { width: 854, height: 480, frameRate: 30 }
  };

  async function startScreenShare() {
    const room = roomRef.current;

    if (!room || !voiceConnected || screenShareBusy) return;

    setScreenShareBusy(true);
    try {
      const resolution = SCREEN_SHARE_QUALITIES[screenShareQuality] ||
        SCREEN_SHARE_QUALITIES['720p30'];

      await room.localParticipant.setScreenShareEnabled(true, {
        audio: screenShareAudioEnabled,
        systemAudio: screenShareAudioEnabled ? 'include' : 'exclude',
        video: true,
        resolution,
        contentHint: 'motion',
        preferCurrentTab: false,
        selfBrowserSurface: 'exclude',
        surfaceSwitching: 'include'
      });

      setScreenShareEnabled(true);
      setScreenShareOptionsOpen(false);
      updateVoiceParticipants(room);
      setNotice(
        screenShareAudioEnabled
          ? 'Transmissão iniciada! O áudio do sistema foi solicitado; a disponibilidade depende da tela ou janela escolhida.'
          : 'Transmissão iniciada sem áudio do sistema.'
      );
    } catch (error) {
      setScreenShareEnabled(false);
      const message = error?.name === 'NotAllowedError' || error?.name === 'AbortError'
        ? 'A transmissão foi cancelada ou a permissão de compartilhamento foi negada.'
        : error?.message || 'Não foi possível iniciar a transmissão. Verifique o suporte de captura de tela do Windows.';
      setNotice(message);
    } finally {
      setScreenShareBusy(false);
    }
  }

  async function stopScreenShare() {
    const room = roomRef.current;
    if (!room) return;

    try {
      await room.localParticipant.setScreenShareEnabled(false);
      setScreenShareEnabled(false);
      updateVoiceParticipants(room);
      setNotice('Transmissão encerrada.');
    } catch (error) {
      setNotice(error?.message || 'Não foi possível encerrar a transmissão.');
    }
  }

  function toggleScreenShare() {
    const room = roomRef.current;

    if (!room || !voiceConnected) {
      setNotice('Entre em uma chamada de voz antes de transmitir sua tela.');
      return;
    }

    if (screenShareEnabled) {
      void stopScreenShare();
      return;
    }

    setScreenShareOptionsOpen(true);
  }

  async function selectServer(serverId) {
    setViewMode('community');
    setCommunitySection('chat');

    if (serverId === activeServer) return;

    setActiveServer(serverId);
    await loadChannels(serverId);
  }

  useEffect(() => {
    return () => {
      const room = roomRef.current;
      roomRef.current = null;

      if (room) {
        void room.disconnect();
      }

      cleanupRemoteMedia();
    };
  }, []);

  /* =========================================================
     AUTENTICAÇÃO E COMUNIDADES
  ========================================================= */

  async function authenticate(event) {
    event.preventDefault();

    setBusy(true);
    setNotice('');

    try {
      if (authMode === 'signup') {
        const { data, error } = await supabase.auth.signUp({
          email,
          password,
          options: {
            data: { username: username.trim() }
          }
        });

        if (error) throw error;

        setNotice(
          data.session
            ? 'Conta criada! Bem-vindo.'
            : 'Registo enviado. Verifica o teu e-mail para confirmar a conta.'
        );
      } else {
        const { error } =
          await supabase.auth.signInWithPassword({
            email,
            password
          });

        if (error) throw error;
      }
    } catch (error) {
      setNotice(
        error.message || 'Não foi possível entrar.'
      );
    } finally {
      setBusy(false);
    }
  }

  async function sendMessage(event) {
    event.preventDefault();

    const content = draft.trim();

    if (!content || !session || !activeChannel) return;
    if (chatPermissions.loading) return;
    if (!chatPermissions.sendMessages) {
      setNotice('Seu cargo não permite enviar mensagens neste canal.');
      return;
    }

    setDraft('');

    const { error } = await supabase
      .from('messages')
      .insert({
        channel_id: activeChannel,
        user_id: session.user.id,
        content
      });

    if (error) {
      setDraft(content);
      setNotice(error.message);
    }
  }

  async function deleteChannelMessage(message) {
    if (!message?.id || !session?.user?.id) return;

    const isOwnMessage = message.user_id === session.user.id;
    if (!isOwnMessage && !chatPermissions.deleteOthersMessages) {
      setNotice('Seu cargo não permite apagar mensagens de outros membros.');
      return;
    }

    const confirmed = window.confirm(
      isOwnMessage
        ? 'Deseja apagar sua mensagem?'
        : 'Deseja apagar esta mensagem da comunidade?'
    );
    if (!confirmed) return;

    setMessageActionBusyId(message.id);

    try {
      const { error } = await supabase
        .from('messages')
        .delete()
        .eq('id', message.id);

      if (error) throw error;

      setMessages((current) => current.filter((item) => item.id !== message.id));
    } catch (error) {
      setNotice(error.message || 'Não foi possível apagar esta mensagem.');
    } finally {
      setMessageActionBusyId('');
    }
  }

  async function loadForumPosts(serverId = activeServer) {
    if (!session?.user?.id || !serverId || serverId === 'demo') {
      setForumPosts([]);
      setForumError('Selecione uma comunidade para abrir o fórum.');
      return;
    }

    setForumLoading(true);
    setForumError('');

    try {
      const { data: posts, error: postsError } = await supabase
        .from('community_forum_posts')
        .select('id,server_id,author_id,title,body,post_type,created_at,updated_at')
        .eq('server_id', serverId)
        .order('created_at', { ascending: false })
        .limit(100);

      if (postsError) throw postsError;

      const postRows = posts || [];
      if (!postRows.length) {
        setForumPosts([]);
        setForumAuthorProfiles({});
        return;
      }

      const postIds = postRows.map((post) => post.id);
      const [replyResult, pollResult] = await Promise.all([
        supabase
          .from('community_forum_replies')
          .select('id,post_id,author_id,content,created_at')
          .in('post_id', postIds)
          .order('created_at', { ascending: true }),
        supabase
          .from('community_forum_polls')
          .select('id,post_id,created_at')
          .in('post_id', postIds)
      ]);

      if (replyResult.error) throw replyResult.error;
      if (pollResult.error) throw pollResult.error;

      const replies = replyResult.data || [];
      const polls = pollResult.data || [];
      const pollIds = polls.map((poll) => poll.id);

      let options = [];
      let votes = [];

      if (pollIds.length) {
        const [optionResult, voteResult] = await Promise.all([
          supabase
            .from('community_forum_poll_options')
            .select('id,poll_id,label,position')
            .in('poll_id', pollIds)
            .order('position', { ascending: true }),
          supabase
            .from('community_forum_poll_votes')
            .select('poll_id,option_id,user_id')
            .in('poll_id', pollIds)
        ]);

        if (optionResult.error) throw optionResult.error;
        if (voteResult.error) throw voteResult.error;
        options = optionResult.data || [];
        votes = voteResult.data || [];
      }

      const authorIds = Array.from(new Set([
        ...postRows.map((post) => post.author_id),
        ...replies.map((reply) => reply.author_id)
      ].filter(Boolean)));

      let authorProfiles = {};
      if (authorIds.length) {
        const { data: profiles, error: profilesError } = await supabase
          .from('profiles')
          .select('id,username,avatar_url,banner_url,bio,status_text,favorite_game')
          .in('id', authorIds);

        if (profilesError) throw profilesError;
        authorProfiles = Object.fromEntries(
          (profiles || []).map((item) => [item.id, item])
        );
      }

      const hydratedPosts = postRows.map((post) => {
        const postPoll = polls.find((poll) => poll.post_id === post.id);
        const pollOptions = postPoll
          ? options
              .filter((option) => option.poll_id === postPoll.id)
              .map((option) => {
                const optionVotes = votes.filter(
                  (vote) => vote.option_id === option.id
                );
                return {
                  ...option,
                  voteCount: optionVotes.length,
                  votedByMe: optionVotes.some(
                    (vote) => vote.user_id === session.user.id
                  )
                };
              })
          : [];

        return {
          ...post,
          replies: replies.filter((reply) => reply.post_id === post.id),
          poll: postPoll
            ? {
                ...postPoll,
                options: pollOptions,
                totalVotes: votes.filter(
                  (vote) => vote.poll_id === postPoll.id
                ).length,
                myVote: votes.find(
                  (vote) =>
                    vote.poll_id === postPoll.id &&
                    vote.user_id === session.user.id
                )?.option_id || ''
              }
            : null
        };
      });

      setForumAuthorProfiles(authorProfiles);
      setForumPosts(hydratedPosts);
    } catch (error) {
      setForumError(
        error?.message || 'Não foi possível carregar o fórum desta comunidade.'
      );
    } finally {
      setForumLoading(false);
    }
  }

  async function createForumPost(event) {
    event.preventDefault();

    const cleanTitle = forumTitle.trim();
    const cleanBody = forumBody.trim();
    const cleanOptions = forumPollOptions
      .map((option) => option.trim())
      .filter(Boolean);

    if (activeServer === 'demo' || !session?.user?.id) {
      setForumError('Entre em uma comunidade real para publicar um tópico.');
      return;
    }

    if (cleanTitle.length < 3 || cleanTitle.length > 120) {
      setForumError('O título precisa ter entre 3 e 120 caracteres.');
      return;
    }

    if (cleanBody.length > 15000) {
      setForumError('O texto ultrapassa o limite de 15.000 caracteres.');
      return;
    }

    if (forumPostType === 'poll' && (cleanOptions.length < 2 || cleanOptions.length > 6)) {
      setForumError('Uma enquete precisa ter de 2 a 6 opções preenchidas.');
      return;
    }

    setForumSaving(true);
    setForumError('');
    let createdPostId = '';

    try {
      const { data: post, error: postError } = await supabase
        .from('community_forum_posts')
        .insert({
          server_id: activeServer,
          author_id: session.user.id,
          title: cleanTitle,
          body: cleanBody,
          post_type: forumPostType
        })
        .select('id')
        .single();

      if (postError) throw postError;
      createdPostId = post.id;

      if (forumPostType === 'poll') {
        const { data: poll, error: pollError } = await supabase
          .from('community_forum_polls')
          .insert({ post_id: post.id })
          .select('id')
          .single();

        if (pollError) throw pollError;

        const { error: optionsError } = await supabase
          .from('community_forum_poll_options')
          .insert(cleanOptions.map((label, position) => ({
            poll_id: poll.id,
            label,
            position
          })));

        if (optionsError) throw optionsError;
      }

      setForumTitle('');
      setForumBody('');
      setForumPostType('discussion');
      setForumPollOptions(['', '']);
      setForumComposerOpen(false);
      await loadForumPosts(activeServer);
    } catch (error) {
      if (createdPostId) {
        // Se a criação de uma enquete falhar pela metade, remove o tópico vazio.
        await supabase
          .from('community_forum_posts')
          .delete()
          .eq('id', createdPostId);
      }
      setForumError(
        error?.message || 'Não foi possível publicar o tópico.'
      );
    } finally {
      setForumSaving(false);
    }
  }

  async function createForumReply(event, postId) {
    event.preventDefault();
    const content = String(forumReplyDrafts[postId] || '').trim();
    if (!content || !session?.user?.id) return;

    setForumActionBusy(true);
    setForumError('');
    try {
      const { error } = await supabase
        .from('community_forum_replies')
        .insert({
          post_id: postId,
          author_id: session.user.id,
          content
        });

      if (error) throw error;
      setForumReplyDrafts((current) => ({ ...current, [postId]: '' }));
      await loadForumPosts(activeServer);
    } catch (error) {
      setForumError(error?.message || 'Não foi possível enviar a resposta.');
    } finally {
      setForumActionBusy(false);
    }
  }

  async function voteForumPoll(post, optionId) {
    if (!post?.poll?.id || !session?.user?.id || forumActionBusy) return;
    if (post.poll.myVote === optionId) return;

    setForumActionBusy(true);
    setForumError('');
    try {
      const { error } = await supabase
        .from('community_forum_poll_votes')
        .upsert({
          poll_id: post.poll.id,
          option_id: optionId,
          user_id: session.user.id
        }, { onConflict: 'poll_id,user_id' });

      if (error) throw error;
      await loadForumPosts(activeServer);
    } catch (error) {
      setForumError(error?.message || 'Não foi possível registrar seu voto.');
    } finally {
      setForumActionBusy(false);
    }
  }

  async function createCommunity(event) {
    event.preventDefault();

    const cleanName = serverName.trim();

    if (cleanName.length < 2 || cleanName.length > 60) {
      setNotice('O nome deve ter entre 2 e 60 caracteres.');
      return;
    }

    setBusy(true);

    try {
      const { data: serverId, error } = await supabase.rpc(
        'create_server',
        { p_name: cleanName }
      );

      if (error) throw error;

      let iconWarning = '';

      try {
        let iconValue = serverIconEmoji.trim() || '\u{1F3AE}';

        if (serverIconFile) {
          iconValue = await uploadCommunityIcon(
            serverIconFile,
            session.user.id,
            serverId
          );
        }

        const { error: iconError } = await supabase
          .from('servers')
          .update({ icon: iconValue })
          .eq('id', serverId);

        if (iconError) throw iconError;
      } catch (iconError) {
        iconWarning =
          'A comunidade foi criada, mas o icone nao foi salvo: ' +
          iconError.message;
      }

      const { data: server, error: serverError } = await supabase
        .from('servers')
        .select('*')
        .eq('id', serverId)
        .single();

      if (serverError) throw serverError;

      const { data: channel, error: channelError } = await supabase
        .from('channels')
        .select('*')
        .eq('server_id', serverId)
        .order('created_at')
        .limit(1)
        .single();

      if (channelError) throw channelError;

      setServers((current) => [
        ...current.filter(
          (item) => item.id !== 'demo' && item.id !== server.id
        ),
        server
      ]);

      setChannels([channel]);
      setActiveServer(server.id);
      setActiveChannel(channel.id);
      setViewMode('community');
      setCommunitySection('chat');

      if (serverIconPreview) {
        URL.revokeObjectURL(serverIconPreview);
      }

      setNewServer(false);
      setServerName('');
      setServerIconEmoji('\u{1F3AE}');
      setServerIconFile(null);
      setServerIconPreview('');

      setNotice(iconWarning || 'Comunidade criada!');
    } catch (error) {
      setNotice(error.message || 'Erro ao criar comunidade.');
    } finally {
      setBusy(false);
    }
  }

  async function signOut() {
    communityRoster.clearRosterCache();
    memberListMode.closeMobileDrawer();
    if (roomRef.current) {
      const room = roomRef.current;
      roomRef.current = null;

      try {
        await room.disconnect();
      } catch (error) {
        console.error('Erro ao encerrar a call:', error);
      }
    }

    cleanupRemoteMedia();

    await supabase.auth.signOut();

    setProfileSettingsOpen(false);
    setCommunitySettingsOpen(false);
    setServers(fallbackServers);
    setChannels([]);
    setActiveServer('demo');
    setActiveChannel('');
    setViewMode('community');
    setCommunitySection('chat');
    setForumPosts([]);
    setForumAuthorProfiles({});

    setVoiceConnected(false);
    setVoiceBusy(false);
    setMicrophoneEnabled(false);
    setCameraEnabled(false);
    setScreenShareEnabled(false);
    setHandRaised(false);
    setVoiceServerId('');
    setVoiceServerName('');
    setVoiceParticipants([]);
    setCallSeconds(0);
    setNotifications([]);
    setNotificationsOpen(false);
    setNotificationSettingsOpen(false);
  }

 function handleProfileSaved(updatedProfile) {
  setProfile(updatedProfile);
  if (activeServer && activeServer !== 'demo') {
    communityRoster.invalidateRoster(activeServer, { reload: true, silent: true });
  }

  setMessages((current) =>
    current.map((message) =>
      message.user_id === updatedProfile.id
        ? {
            ...message,
            profile: {
              ...(message.profile || {}),
              ...updatedProfile
            }
          }
        : message
    )
  );

  setProfilesById((current) => {
    const next = new Map(current);
    next.set(updatedProfile.id, {
      ...(next.get(updatedProfile.id) || {}),
      ...updatedProfile
    });
    return next;
  });

  setViewedProfile((current) =>
    current?.id === updatedProfile.id
      ? updatedProfile
      : current
  );

  setProfileSettingsOpen(false);
  setNotice('Perfil atualizado com sucesso!');
}
  async function openPublicProfile(userId) {
  if (!userId) return;

  try {
    const { data, error } = await supabase
      .from('profiles')
      .select('id,username,avatar_url,banner_url,bio,status_text,favorite_game')
      .eq('id', userId)
      .maybeSingle();

    if (error) throw error;

    if (!data) {
      setNotice('Não foi possível encontrar este perfil.');
      return;
    }

    setViewedProfile(data);
  } catch (error) {
    console.error('Erro ao carregar perfil público:', error);
    setNotice(error.message || 'Não foi possível carregar o perfil.');
  }
}

function handleCommunityUpdated(updatedServer) {
    setServers((current) =>
      current.map((item) =>
        item.id === updatedServer.id
          ? { ...item, ...updatedServer }
          : item
      )
    );
  }

  async function saveNotificationPreferences(nextPreferences) {
    if (!session?.user?.id) return;
    const normalized = {
      ...DEFAULT_NOTIFICATION_PREFERENCES,
      ...nextPreferences
    };
    setNotificationPreferences(normalized);
    notificationPreferencesRef.current = normalized;

    const { error } = await supabase
      .from('notification_preferences')
      .upsert({
        user_id: session.user.id,
        ...normalized,
        updated_at: new Date().toISOString()
      }, { onConflict: 'user_id' });

    if (error) {
      setNotice(error.message || 'Não foi possível salvar as preferências de notificações.');
    }
  }

  async function toggleNotificationPreference(key) {
    await saveNotificationPreferences({
      ...notificationPreferences,
      [key]: !notificationPreferences[key]
    });
  }

  async function enableDesktopNotifications() {
    if (typeof window === 'undefined' || !('Notification' in window)) {
      setNotice('Este ambiente não oferece notificações do sistema. As notificações dentro do Playnory continuam disponíveis.');
      return;
    }

    let permission = window.Notification.permission;
    if (permission !== 'granted') {
      permission = await window.Notification.requestPermission();
    }

    if (permission === 'granted') {
      await saveNotificationPreferences({
        ...notificationPreferences,
        desktop_notifications_enabled: true
      });
      setNotice('Notificações do sistema ativadas!');
    } else {
      await saveNotificationPreferences({
        ...notificationPreferences,
        desktop_notifications_enabled: false
      });
      setNotice('A permissão de notificações do sistema não foi concedida.');
    }
  }

  async function markNotificationRead(notificationId) {
    if (!notificationId || !session?.user?.id) return;
    const readAt = new Date().toISOString();
    setNotifications((current) => current.map((item) =>
      item.id === notificationId ? { ...item, read_at: item.read_at || readAt } : item
    ));

    const { error } = await supabase
      .from('user_notifications')
      .update({ read_at: readAt })
      .eq('id', notificationId)
      .eq('recipient_id', session.user.id);

    if (error) {
      setNotice(error.message || 'Não foi possível marcar a notificação como lida.');
    }
  }

  async function markAllNotificationsRead() {
    if (!session?.user?.id) return;
    const readAt = new Date().toISOString();
    setNotifications((current) => current.map((item) => ({ ...item, read_at: item.read_at || readAt })));

    const { error } = await supabase
      .from('user_notifications')
      .update({ read_at: readAt })
      .eq('recipient_id', session.user.id)
      .is('read_at', null);

    if (error) {
      setNotice(error.message || 'Não foi possível marcar todas como lidas.');
    }
  }

  async function openNotification(notification) {
    if (!notification) return;
    if (!notification.read_at) await markNotificationRead(notification.id);
    setNotificationsOpen(false);
    setNotificationSettingsOpen(false);

    const data = notification.data || {};

    if (notification.type === 'friend_request') {
      setViewMode('social');
      setSocialTab('pending');
      if (session?.user?.id) await loadFriendships(session.user.id);
      return;
    }

    if (notification.type === 'friend_accepted') {
      setViewMode('social');
      setSocialTab('friends');
      if (session?.user?.id) await loadFriendships(session.user.id);
      return;
    }

    if (notification.type === 'direct_message') {
      setViewMode('social');
      setSocialTab('friends');
      setActiveFriendId(data.sender_id || '');
      setActiveDmConversationId(data.conversation_id || '');
      return;
    }

    if (notification.type === 'channel_mention') {
      if (data.server_id) await selectServer(data.server_id);
      setViewMode('community');
      setCommunitySection('chat');
      if (data.channel_id) setActiveChannel(data.channel_id);
      return;
    }

    if (notification.type === 'forum_reply') {
      if (data.server_id) await selectServer(data.server_id);
      setViewMode('community');
      setCommunitySection('forum');
      if (data.post_id) setForumExpandedPostId(data.post_id);
      if (data.server_id) await loadForumPosts(data.server_id);
      return;
    }

    if (notification.type === 'community_member_joined' && data.server_id) {
      await selectServer(data.server_id);
    }
  }

  function renderNotificationIcon(type) {
    if (type === 'friend_request') return <UserPlus size={17} />;
    if (type === 'friend_accepted') return <Check size={17} />;
    if (type === 'direct_message') return <MessageCircle size={17} />;
    if (type === 'channel_mention') return <AtSign size={17} />;
    if (type === 'forum_reply') return <MessageSquare size={17} />;
    if (type === 'community_member_joined') return <Users size={17} />;
    return <Bell size={17} />;
  }

  const unreadNotificationCount = notifications.filter((item) => !item.read_at).length;

  const acceptedFriends = friendships
    .filter((item) => item.status === 'accepted')
    .map((item) =>
      item.requester_id === session?.user?.id
        ? item.addressee_id
        : item.requester_id
    )
    .filter(Boolean);

  const pendingIncoming = friendships.filter(
    (item) =>
      item.status === 'pending' &&
      item.addressee_id === session?.user?.id
  );

  const activeFriendProfile = activeFriendId
    ? profilesById.get(activeFriendId)
    : null;

  const isConnectedInCurrentServer =
    voiceConnected && voiceServerId === activeServer;

  const hasActiveScreenShare = voiceConnected &&
    voiceParticipants.some((participant) => Boolean(participant.screenTrack));

  const gridParticipants = voiceConnected
    ? voiceParticipants
    : [
        {
          identity: session?.user?.id || 'local-preview',
          name: `${displayName} (tu)`,
          avatarUrl: profile?.avatar_url || '',
          isSpeaking: false,
          isLocal: true
        }
      ];

  if (!isConfigured) return <SetupScreen />;

  if (!session) {
    return (
      <div className="auth-shell">
        <div className="auth-card">
          <div className="brand-mark">
            <Gamepad2 />
          </div>

          <div className="eyebrow">
            A TUA PRÓXIMA COMUNIDADE COMEÇA AQUI
          </div>

          <h1>Entra no jogo.</h1>

          <p className="muted">
            Cria a tua conta ou entra para conversar com a tua comunidade.
          </p>

          <form
            onSubmit={authenticate}
            className="auth-form"
          >
            {authMode === 'signup' && (
              <label>
                Nome de jogador
                <input
                  required
                  minLength="2"
                  maxLength="24"
                  value={username}
                  onChange={(event) =>
                    setUsername(event.target.value)
                  }
                  placeholder="O teu nick"
                />
              </label>
            )}

            <label>
              E-mail
              <input
                type="email"
                required
                value={email}
                onChange={(event) =>
                  setEmail(event.target.value)
                }
                placeholder="tu@email.com"
              />
            </label>

            <label>
              Palavra-passe
              <input
                type="password"
                minLength="6"
                required
                value={password}
                onChange={(event) =>
                  setPassword(event.target.value)
                }
                placeholder="Mínimo de 6 caracteres"
              />
            </label>

            <button
              className="primary full"
              disabled={busy}
            >
              {busy ? (
                <LoaderCircle className="spin" />
              ) : authMode === 'login' ? (
                'Entrar'
              ) : (
                'Criar conta'
              )}
            </button>
          </form>

          <button
            className="link-btn"
            onClick={() =>
              setAuthMode(
                authMode === 'login' ? 'signup' : 'login'
              )
            }
          >
            {authMode === 'login'
              ? 'Ainda não tens conta? Criar registo'
              : 'Já tens conta? Entrar'}
          </button>

          {notice && (
            <p className="notice">{notice}</p>
          )}
        </div>
      </div>
    );
  }

  return (
    <div className="app" style={{ "--pn-members-sidebar-offset": assistantSidebarOffset }}>
      <header className="topbar">
        <div className="brand">
          <div className="brand-mark small">
            <Gamepad2 />
          </div>

          <b>
            PLAY<span>NORY</span>
          </b>
        </div>

        <div className="search">
          <Search size={16} />
          <input placeholder="Pesquisar comunidades e jogadores" />
        </div>

        <div className="top-right">
          <div className="notification-wrap">
            <button
              type="button"
              className={`icon-button notification-bell ${notificationsOpen ? 'is-open' : ''}`}
              title="Notificações"
              aria-label="Abrir notificações"
              aria-expanded={notificationsOpen}
              onClick={() => {
                setNotificationsOpen((current) => !current);
                setNotificationSettingsOpen(false);
              }}
            >
              <Bell size={18} />
              {unreadNotificationCount > 0 && (
                <span className="notification-count">
                  {unreadNotificationCount > 99 ? '99+' : unreadNotificationCount}
                </span>
              )}
            </button>

            {notificationsOpen && (
              <section className="notification-panel" role="dialog" aria-label="Central de notificações">
                <div className="notification-panel-header">
                  <div>
                    <strong>{notificationSettingsOpen ? 'Preferências' : 'Notificações'}</strong>
                    <small>
                      {notificationSettingsOpen
                        ? 'Escolha o que deseja receber.'
                        : `${unreadNotificationCount} não lida${unreadNotificationCount === 1 ? '' : 's'}`}
                    </small>
                  </div>
                  <div className="notification-header-actions">
                    {!notificationSettingsOpen && (
                      <button
                        type="button"
                        className="notification-text-action"
                        onClick={() => void markAllNotificationsRead()}
                        disabled={unreadNotificationCount === 0}
                      >
                        Marcar todas como lidas
                      </button>
                    )}
                    <button
                      type="button"
                      className="notification-icon-action"
                      title={notificationSettingsOpen ? 'Voltar às notificações' : 'Preferências'}
                      onClick={() => setNotificationSettingsOpen((current) => !current)}
                    >
                      {notificationSettingsOpen ? <X size={16} /> : <Settings size={16} />}
                    </button>
                    <button
                      type="button"
                      className="notification-icon-action"
                      title="Fechar"
                      onClick={() => setNotificationsOpen(false)}
                    >
                      <X size={16} />
                    </button>
                  </div>
                </div>

                {notificationSettingsOpen ? (
                  <div className="notification-preferences">
                    <div className="notification-preference-group">
                      <span className="notification-preference-title">TIPOS DE NOTIFICAÇÃO</span>
                      {[
                        ['direct_messages_enabled', 'Mensagens privadas'],
                        ['friend_requests_enabled', 'Pedidos de amizade'],
                        ['mentions_enabled', 'Menções nos canais'],
                        ['forum_replies_enabled', 'Respostas nos fóruns'],
                        ['community_activity_enabled', 'Novos membros nas comunidades']
                      ].map(([key, label]) => (
                        <button
                          key={key}
                          type="button"
                          className={`notification-toggle-row ${notificationPreferences[key] ? 'enabled' : ''}`}
                          aria-pressed={Boolean(notificationPreferences[key])}
                          onClick={() => void toggleNotificationPreference(key)}
                        >
                          <span>{label}</span>
                          <span className="notification-switch"><i /></span>
                        </button>
                      ))}
                    </div>

                    <div className="notification-preference-group">
                      <span className="notification-preference-title">FOCO E DISPOSITIVO</span>
                      <button
                        type="button"
                        className={`notification-toggle-row ${notificationPreferences.do_not_disturb ? 'enabled' : ''}`}
                        aria-pressed={Boolean(notificationPreferences.do_not_disturb)}
                        onClick={() => void toggleNotificationPreference('do_not_disturb')}
                      >
                        <span>Não perturbe</span>
                        <span className="notification-switch"><i /></span>
                      </button>
                      <div className="notification-desktop-row">
                        <div>
                          <b>Notificações do Windows</b>
                          <small>
                            {notificationPreferences.desktop_notifications_enabled
                              ? 'Ativadas neste dispositivo'
                              : 'Mostrar alertas fora do aplicativo'}
                          </small>
                        </div>
                        <button
                          type="button"
                          className="notification-enable-button"
                          onClick={() => void enableDesktopNotifications()}
                        >
                          {notificationPreferences.desktop_notifications_enabled ? 'Reconfigurar' : 'Ativar'}
                        </button>
                      </div>
                    </div>
                    <p className="notification-settings-note">
                      O modo Não perturbe silencia os alertas do sistema, mas mantém as notificações guardadas na central.
                    </p>
                  </div>
                ) : (
                  <div className="notification-list">
                    {notificationsLoading ? (
                      <div className="notification-empty">
                        <LoaderCircle size={20} className="spin" />
                        <span>Carregando notificações...</span>
                      </div>
                    ) : notifications.length === 0 ? (
                      <div className="notification-empty">
                        <BellOff size={25} />
                        <b>Tudo tranquilo por aqui</b>
                        <span>Quando algo importante acontecer, aparecerá aqui.</span>
                      </div>
                    ) : (
                      notifications.map((item) => (
                        <button
                          type="button"
                          key={item.id}
                          className={`notification-item ${item.read_at ? '' : 'unread'}`}
                          onClick={() => void openNotification(item)}
                        >
                          <span className="notification-item-icon">{renderNotificationIcon(item.type)}</span>
                          <span className="notification-item-content">
                            <b>{item.title || 'Notificação do Playnory'}</b>
                            <span>{item.body || ''}</span>
                            <small>{formatNotificationTime(item.created_at)}</small>
                          </span>
                          {!item.read_at && <i className="notification-unread-dot" />}
                        </button>
                      ))
                    )}
                  </div>
                )}
              </section>
            )}
          </div>

          <button
            className="user-pill profile-trigger"
            onClick={() => setProfileSettingsOpen(true)}
            title="Abrir definições do perfil"
          >
            <Avatar
              url={profile?.avatar_url}
              name={displayName}
              size="small"
            />

            <span>{displayName}</span>
            <Settings size={14} />
          </button>

          <button
            className="icon-button"
            onClick={signOut}
            title="Sair"
          >
            <LogOut size={17} />
          </button>
        </div>
      </header>

      <div className="layout">
        {viewMode === 'social' ? (
          <>
            <aside className="sidebar">
              <div className="server-heading">
                <div>
                  <b>Amigos &amp; PV</b>
                  <small>Amizades e mensagens diretas</small>
                </div>
              </div>

              <div className="social-tabs">
                <button
                  type="button"
                  className={`channel ${
                    socialTab === 'friends' ? 'selected' : ''
                  }`}
                  onClick={() => setSocialTab('friends')}
                >
                  <Users size={15} />
                  Amigos ({acceptedFriends.length})
                </button>

                <button
                  type="button"
                  className={`channel ${
                    socialTab === 'pending' ? 'selected' : ''
                  }`}
                  onClick={() => setSocialTab('pending')}
                >
                  <Bell size={15} />
                  Pendentes ({pendingIncoming.length})
                </button>

                <button
                  type="button"
                  className={`channel ${
                    socialTab === 'add' ? 'selected' : ''
                  }`}
                  onClick={() => setSocialTab('add')}
                >
                  <UserPlus size={15} />
                  Adicionar
                </button>
              </div>

              {socialTab === 'friends' && (
                <>
                  <div className="side-label">
                    MENSAGENS DIRETAS (PV)
                  </div>

                  <div className="channel-list">
                    {acceptedFriends.length === 0 ? (
                      <p className="muted tiny">
                        Ainda não tens amigos adicionados. Vai a Adicionar para pesquisar jogadores.
                      </p>
                    ) : (
                      acceptedFriends.map((friendId) => {
                        const friendUser =
                          profilesById.get(friendId);

                        const label =
                          friendUser?.username || 'Jogador';

                        return (
                          <button
                            key={friendId}
                            type="button"
                            className={`channel ${
                              activeFriendId === friendId
                                ? 'selected'
                                : ''
                            }`}
                            onClick={() =>
                              openDirectMessageWith(friendId)
                            }
                          >
                            <Avatar
                              url={friendUser?.avatar_url}
                              name={label}
                              size="small"
                            />
                            <span>{label}</span>
                          </button>
                        );
                      })
                    )}
                  </div>
                </>
              )}

              {socialTab === 'pending' && (
                <>
                  <div className="side-label">
                    PEDIDOS RECEBIDOS
                  </div>

                  <div className="channel-list">
                    {pendingIncoming.length === 0 ? (
                      <p className="muted tiny">
                        Sem pedidos de amizade pendentes.
                      </p>
                    ) : (
                      pendingIncoming.map((req) => {
                        const sender =
                          profilesById.get(req.requester_id);

                        return (
                          <div
                            key={req.id}
                            className="friend-request-row"
                          >
                            <span>
                              {sender?.username || 'Jogador'}
                            </span>

                            <div className="friend-request-actions">
                              <button
                                type="button"
                                className="icon-button"
                                title="Aceitar"
                                disabled={busy}
                                onClick={() =>
                                  respondFriendRequest(
                                    req.id,
                                    'accepted'
                                  )
                                }
                              >
                                <Check size={15} />
                              </button>

                              <button
                                type="button"
                                className="icon-button"
                                title="Recusar"
                                disabled={busy}
                                onClick={() =>
                                  respondFriendRequest(
                                    req.id,
                                    'rejected'
                                  )
                                }
                              >
                                <UserX size={15} />
                              </button>
                            </div>
                          </div>
                        );
                      })
                    )}
                  </div>
                </>
              )}

              {socialTab === 'add' && (
                <>
                  <div className="side-label">
                    PESQUISAR JOGADOR
                  </div>

                  <form
                    className="friend-search-form"
                    onSubmit={searchPlayers}
                  >
                    <input
                      value={friendSearch}
                      onChange={(event) =>
                        setFriendSearch(event.target.value)
                      }
                      placeholder="Escreve o nick do jogador..."
                    />

                    <button
                      type="submit"
                      className="primary"
                      disabled={searchingUsers}
                    >
                      {searchingUsers ? '...' : 'Pesquisar'}
                    </button>
                  </form>

                  <div className="channel-list">
                    {searchResults.map((candidate) => {
                      const existing =
                        findFriendshipWith(candidate.id);

                      return (
                        <div
                          key={candidate.id}
                          className="friend-request-row"
                        >
                          <div className="friend-candidate-info">
                            <Avatar
                              url={candidate.avatar_url}
                              name={candidate.username}
                              size="small"
                            />
                            <span>{candidate.username}</span>
                          </div>

                          {existing?.status === 'accepted' ? (
                            <span className="soon">AMIGO</span>
                          ) : existing?.status === 'pending' ? (
                            <span className="soon">PENDENTE</span>
                          ) : (
                            <button
                              type="button"
                              className="icon-button"
                              title="Enviar pedido de amizade"
                              disabled={busy}
                              onClick={() =>
                                sendFriendRequest(candidate.id)
                              }
                            >
                              <UserPlus size={15} />
                            </button>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </>
              )}

              {voiceConnected && (
                <div className="voice-status-card">
                  <div className="voice-status-top">
                    <div>
                      <div className="voice-live-label">
                        Voz Ligada
                      </div>

                      <small>
                        Call / {voiceServerName || 'Comunidade'} ·{' '}
                        {formatCallDuration(callSeconds)}
                      </small>
                    </div>

                    <button
                      type="button"
                      className="voice-hangup-btn"
                      onClick={leaveVoice}
                      title="Sair da call"
                    >
                      <PhoneOff size={15} />
                    </button>
                  </div>

                  <div className="voice-controls-bar">
                    <button
                      type="button"
                      className={`voice-ctrl-btn ${
                        microphoneEnabled ? 'active' : ''
                      }`}
                      onClick={toggleMicrophone}
                      title={
                        microphoneEnabled
                          ? 'Desativar microfone'
                          : 'Ativar microfone'
                      }
                    >
                      {microphoneEnabled ? (
                        <Mic size={15} />
                      ) : (
                        <MicOff size={15} />
                      )}
                    </button>

                    <button
                      type="button"
                      className={`voice-ctrl-btn ${
                        deafened ? 'active' : ''
                      }`}
                      onClick={toggleDeafen}
                      title={
                        deafened ? 'Ativar áudio' : 'Silenciar áudio'
                      }
                    >
                      {deafened ? (
                        <VolumeX size={15} />
                      ) : (
                        <Volume2 size={15} />
                      )}
                    </button>

                    <button
                      type="button"
                      className={`voice-ctrl-btn ${
                        screenShareEnabled ? 'active' : ''
                      }`}
                      onClick={toggleScreenShare}
                      title={screenShareEnabled ? 'Parar transmissão' : 'Transmitir tela ou jogo'}
                    >
                      <MonitorUp size={15} />
                    </button>
                  </div>
                </div>
              )}

              <div className="side-bottom">
                <Shield size={15} />
                Ligação protegida por autenticação
              </div>
            </aside>

            <main className="chat-area">
              <div className="chat-header">
                <div>
                  <div className="channel-name">
                    <MessageCircle size={19} />
                    <b>
                      {activeFriendProfile?.username ||
                        'Conversa Privada (PV)'}
                    </b>
                  </div>

                  <small>
                    {activeFriendProfile
                      ? activeFriendProfile.status_text ||
                        'Chat privado em tempo real com o teu amigo.'
                      : 'Seleciona um amigo na barra lateral para abrir o PV.'}
                  </small>
                </div>

                {voiceConnected && (
                  <div className="header-actions">
                    <Headphones size={16} />
                    <span>
                      Em call: {voiceServerName} (
                      {formatCallDuration(callSeconds)})
                    </span>
                  </div>
                )}
              </div>

              <div className="messages" id="dm-messages">
                {!activeFriendId ? (
                  <div className="empty">
                    <div className="empty-icon">
                      <MessageCircle />
                    </div>

                    <h2>O teu PV está pronto.</h2>

                    <p>
                      Escolhe um amigo na lista ou adiciona novos jogadores para conversar em privado.
                    </p>
                  </div>
                ) : dmLoading ? (
                  <div className="empty">
                    <p className="muted">
                      A carregar conversa privada...
                    </p>
                  </div>
                ) : dmMessages.length === 0 ? (
                  <div className="empty">
                    <div className="empty-icon">
                      <MessageCircle />
                    </div>

                    <h2>
                      Início do PV com{' '}
                      {activeFriendProfile?.username || 'amigo'}.
                    </h2>

                    <p>Envia a primeira mensagem privada.</p>
                  </div>
                ) : (
                  dmMessages.map((msg) => {
                    const isMine =
                      msg.sender_id === session.user.id;

                    const senderProfile = isMine
                      ? profile
                      : profilesById.get(msg.sender_id);

                    return (
                      <article
                        className="message"
                        key={msg.id}
                      >
                        <Avatar
                          url={senderProfile?.avatar_url}
                          name={
                            senderProfile?.username || 'Jogador'
                          }
                        />

                        <div className="msg-body">
                          <div className="msg-meta">
                            <b>
                              {senderProfile?.username ||
                                (isMine ? displayName : 'Jogador')}
                            </b>

                            <time>
                              {new Date(
                                msg.created_at
                              ).toLocaleTimeString('pt-BR', {
                                hour: '2-digit',
                                minute: '2-digit'
                              })}
                            </time>
                          </div>

                          <MessageContent message={msg} />
                        </div>
                      </article>
                    );
                  })
                )}
              </div>

              <form
                className="composer"
                onSubmit={sendDirectMessage}
              >
                {emojiPickerFor === 'dm' && (
                  <div
                    className="emoji-picker-popover"
                    aria-label="Selecionar emoji"
                  >
                    {CHAT_EMOJIS.map((emoji) => (
                      <button
                        type="button"
                        key={emoji}
                        onClick={() =>
                          insertChatEmoji('dm', emoji)
                        }
                      >
                        {emoji}
                      </button>
                    ))}
                  </div>
                )}

                <input
                  ref={dmMediaInputRef}
                  className="composer-file-input"
                  type="file"
                  accept="image/jpeg,image/png,image/webp,image/gif,video/mp4,video/webm,video/quicktime,video/x-matroska"
                  onChange={(event) => {
                    const file = event.target.files?.[0];

                    if (file) {
                      void sendChatAttachment(file, 'dm');
                    }

                    event.target.value = '';
                  }}
                />

                <button
                  type="button"
                  className="composer-tool-button"
                  title="Anexar foto, GIF ou vídeo"
                  aria-label="Anexar foto, GIF ou vídeo"
                  disabled={
                    !activeDmConversationId ||
                    Boolean(mediaUpload)
                  }
                  onClick={() =>
                    dmMediaInputRef.current?.click()
                  }
                >
                  <ImageIcon size={18} />
                </button>

                <button
                  type="button"
                  className={`composer-tool-button ${
                    emojiPickerFor === 'dm' ? 'active' : ''
                  }`}
                  title="Emojis"
                  aria-label="Abrir emojis"
                  disabled={!activeDmConversationId}
                  onClick={() =>
                    setEmojiPickerFor((current) =>
                      current === 'dm' ? '' : 'dm'
                    )
                  }
                >
                  <Smile size={18} />
                </button>

                <input
                  value={dmDraft}
                  onChange={(event) =>
                    setDmDraft(event.target.value)
                  }
                  placeholder={
                    activeFriendProfile
                      ? `Mensagem privada para ${activeFriendProfile.username}`
                      : 'Seleciona um amigo para enviar mensagem'
                  }
                  disabled={
                    !activeDmConversationId ||
                    mediaUpload?.target === 'dm'
                  }
                />

                <button
                  type="submit"
                  className="send-button"
                  disabled={
                    !activeDmConversationId ||
                    !dmDraft.trim() ||
                    mediaUpload?.target === 'dm'
                  }
                >
                  <Send size={17} />
                </button>
              </form>

              {mediaUpload?.target === 'dm' && (
                <div className="media-upload-status">
                  <span>
                    Enviando {mediaUpload.name}
                  </span>
                </div>
              )}
            </main>
          </>
        ) : viewMode === 'squad' ? (
          <>
            <aside className="sidebar">
              <div className="server-heading">
                <div>
                  <b><Sparkles size={16} style={{ verticalAlign: 'middle', marginRight: 7 }} /> Squad IQ</b>
                  <small>Encontre jogadores compatíveis</small>
                </div>
              </div>

              <div className="side-label">SEU PERFIL DE JOGO</div>

              <form
                onSubmit={saveSquadPreference}
                style={{ display: 'grid', gap: 12, padding: '0 2px' }}
              >
                <label style={{ display: 'grid', gap: 6, fontSize: 12 }}>
                  Jogo
                  <input
                    value={squadGameName}
                    onChange={(event) => setSquadGameName(event.target.value)}
                    placeholder="Ex.: Fortnite, Minecraft..."
                    maxLength={80}
                    required
                    style={{ width: '100%', minWidth: 0 }}
                  />
                </label>

                <label style={{ display: 'grid', gap: 6, fontSize: 12 }}>
                  Estilo de jogo
                  <select
                    value={squadPlayMode}
                    onChange={(event) => setSquadPlayMode(event.target.value)}
                    style={{ width: '100%', minWidth: 0 }}
                  >
                    <option value="ambos">Casual e competitivo</option>
                    <option value="casual">Casual</option>
                    <option value="competitivo">Competitivo</option>
                  </select>
                </label>

                <label style={{ display: 'grid', gap: 6, fontSize: 12 }}>
                  Nível de experiência
                  <select
                    value={squadSkillLevel}
                    onChange={(event) => setSquadSkillLevel(event.target.value)}
                    style={{ width: '100%', minWidth: 0 }}
                  >
                    <option value="qualquer">Qualquer nível</option>
                    <option value="iniciante">Iniciante</option>
                    <option value="intermediario">Intermediário</option>
                    <option value="avancado">Avançado</option>
                  </select>
                </label>

                <label style={{ display: 'grid', gap: 6, fontSize: 12 }}>
                  Função preferida
                  <select
                    value={squadPreferredRole}
                    onChange={(event) => setSquadPreferredRole(event.target.value)}
                    style={{ width: '100%', minWidth: 0 }}
                  >
                    <option>Qualquer função</option>
                    <option>Líder</option>
                    <option>Ataque</option>
                    <option>Suporte</option>
                    <option>Estratégia</option>
                    <option>Defesa</option>
                  </select>
                </label>

                <label style={{ display: 'flex', alignItems: 'center', gap: 9, fontSize: 12 }}>
                  <input
                    type="checkbox"
                    checked={squadVoiceChat}
                    onChange={(event) => setSquadVoiceChat(event.target.checked)}
                  />
                  Aceito jogar com chat de voz
                </label>

                <label style={{ display: 'flex', alignItems: 'center', gap: 9, fontSize: 12 }}>
                  <input
                    type="checkbox"
                    checked={squadLookingForTeam}
                    onChange={(event) => setSquadLookingForTeam(event.target.checked)}
                  />
                  Estou procurando uma equipe
                </label>

                <button className="primary" type="submit" disabled={squadSaving}>
                  {squadSaving ? 'Salvando...' : 'Salvar preferência'}
                </button>
              </form>

              <div className="side-label" style={{ marginTop: 20 }}>MEUS JOGOS</div>
              <div className="channel-list">
                {squadPreferences.length === 0 ? (
                  <p className="muted tiny">Você ainda não cadastrou jogos.</p>
                ) : (
                  squadPreferences.map((preference) => (
                    <div
                      key={preference.id}
                      className="friend-request-row"
                      style={{ alignItems: 'center', gap: 8 }}
                    >
                      <div style={{ minWidth: 0, flex: 1 }}>
                        <b style={{ display: 'block', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                          {preference.game_name}
                        </b>
                        <small className="muted">
                          {preference.looking_for_team ? 'Procurando equipe' : 'Não está procurando'}
                        </small>
                      </div>
                      <button
                        type="button"
                        className="icon-button"
                        title={`Remover ${preference.game_name}`}
                        onClick={() => deleteSquadPreference(preference.id)}
                      >
                        <Trash2 size={14} />
                      </button>
                    </div>
                  ))
                )}
              </div>

              <div className="side-bottom">
                <Shield size={15} />
                Suas preferências são protegidas pela sua conta
              </div>
            </aside>

            <main className="chat-area">
              <div className="chat-header">
                <div>
                  <div className="channel-name">
                    <Sparkles size={19} />
                    <b>Playnory Squad IQ</b>
                  </div>
                  <small>Encontre pessoas que combinam com seu estilo de jogo.</small>
                </div>
                <button
                  type="button"
                  className="icon-button"
                  title="Atualizar jogadores"
                  onClick={() => void loadSquadData()}
                  disabled={squadLoading}
                >
                  <LoaderCircle size={17} className={squadLoading ? 'spin' : ''} />
                </button>
              </div>

              <div className="messages">
                <div style={{ width: 'min(900px, 100%)', margin: '0 auto', padding: '24px 18px' }}>
                  <div style={{ marginBottom: 22 }}>
                    <div className="side-label">DESCOBERTA DE EQUIPES</div>
                    <h2 style={{ margin: '6px 0 8px' }}>Encontre seu próximo squad.</h2>
                    <p className="muted" style={{ margin: 0 }}>
                      Cadastre seus jogos e encontre jogadores que também estão procurando equipe.
                    </p>
                  </div>

                  {squadLoading ? (
                    <div className="empty">
                      <LoaderCircle className="spin" size={28} />
                      <p>Procurando jogadores compatíveis...</p>
                    </div>
                  ) : squadPreferences.filter((item) => item.looking_for_team).length === 0 ? (
                    <div className="empty">
                      <div className="empty-icon"><Gamepad2 /></div>
                      <h2>Vamos montar seu perfil gamer?</h2>
                      <p>Cadastre um jogo no painel ao lado e marque que está procurando equipe para começar.</p>
                    </div>
                  ) : squadCandidates.length === 0 ? (
                    <div className="empty">
                      <div className="empty-icon"><Users /></div>
                      <h2>Ainda não encontramos jogadores compatíveis.</h2>
                      <p>Seu perfil está cadastrado. Quando outros jogadores procurarem equipe nos mesmos jogos, eles aparecerão aqui.</p>
                    </div>
                  ) : (
                    <div style={{ display: 'grid', gap: 12 }}>
                      {squadCandidates.map((candidate) => {
                        const relationship = findFriendshipWith(candidate.user_id);
                        const candidateName = candidate.profile?.username || 'Jogador Playnory';

                        return (
                          <article
                            key={candidate.id}
                            className="friend-request-row"
                            style={{ display: 'flex', alignItems: 'center', gap: 14, padding: 16, borderRadius: 14 }}
                          >
                            <Avatar
                              url={candidate.profile?.avatar_url}
                              name={candidateName}
                            />
                            <div style={{ flex: 1, minWidth: 0 }}>
                              <b>{candidateName}</b>
                              <div className="muted tiny" style={{ marginTop: 4 }}>
                                {candidate.game_name} · {candidate.play_mode} · {candidate.skill_level}
                              </div>
                              <div className="muted tiny" style={{ marginTop: 3 }}>
                                Função: {candidate.preferred_role || 'Qualquer função'}
                                {' · '}
                                {candidate.voice_chat ? 'Aceita voz' : 'Sem preferência por voz'}
                              </div>
                              <small style={{ display: 'block', marginTop: 7, color: '#8b72ff' }}>
                                Compatibilidade estimada: {candidate.compatibility}%
                              </small>
                            </div>
                            {relationship?.status === 'accepted' ? (
                              <span className="soon">AMIGO</span>
                            ) : relationship?.status === 'pending' ? (
                              <span className="soon">PENDENTE</span>
                            ) : (
                              <button
                                type="button"
                                className="icon-button"
                                title={`Enviar pedido de amizade para ${candidateName}`}
                                disabled={busy}
                                onClick={() => sendFriendRequest(candidate.user_id)}
                              >
                                <UserPlus size={17} />
                              </button>
                            )}
                          </article>
                        );
                      })}
                    </div>
                  )}

                  <p className="muted tiny" style={{ marginTop: 20 }}>
                    A compatibilidade é uma estimativa inicial baseada nas preferências cadastradas. A inteligência de formação de equipes será aprimorada nas próximas etapas.
                  </p>
                </div>
              </div>
            </main>
          </>
        ) : viewMode === 'board' ? (
          <>
            <aside className="sidebar pn-tools-sidebar">
              <div className="server-heading">
                <div>
                  <b><Crosshair size={16} style={{ verticalAlign: 'middle', marginRight: 7 }} /> Squad Board</b>
                  <small>{activeServerObj?.name || 'Área pessoal de planejamento'}</small>
                </div>
              </div>

              <div className="side-label">PLANO DA EQUIPE</div>
              <label className="pn-tool-field">
                Nome da operação
                <input
                  value={currentSquadBoard.title || ''}
                  onChange={(event) => updateSquadBoard({ title: event.target.value })}
                  maxLength={80}
                  placeholder="Ex.: Operação Vitória"
                />
              </label>
              <label className="pn-tool-field">
                Jogo
                <select value={boardGameSelectValue} onChange={(event) => selectBoardGame(event.target.value)}>
                  <option value="Fortnite">Fortnite</option>
                  <option value="VALORANT">VALORANT</option>
                  <option value="Outro">Outro jogo</option>
                </select>
              </label>
              {boardGameSelectValue === 'Outro' && (
                <label className="pn-tool-field">
                  Nome do jogo
                  <input
                    value={currentSquadBoard.game || ''}
                    onChange={(event) => updateSquadBoard({ game: event.target.value, mapName: '' })}
                    maxLength={60}
                    placeholder="Ex.: Apex Legends, CS2..."
                  />
                </label>
              )}
              <label className="pn-tool-field">
                Fase da equipe
                <select
                  value={currentSquadBoard.phase || 'planejamento'}
                  onChange={(event) => updateSquadBoard({ phase: event.target.value })}
                >
                  <option value="planejamento">Planejamento</option>
                  <option value="pronta">Equipe pronta</option>
                  <option value="em_partida">Em partida</option>
                  <option value="pausada">Pausada</option>
                </select>
              </label>
              <div className="pn-tools-sidebar-note">
                <Shield size={15} />
                <span>Este rascunho fica salvo neste dispositivo. A sincronização com outros membros será conectada ao Supabase depois.</span>
              </div>
            </aside>

            <main className="chat-area pn-feature-area">
              <div className="chat-header">
                <div>
                  <div className="channel-name"><Crosshair size={19} /><b>Playnory Squad Board</b></div>
                  <small>Organize a equipe, distribua funções e prepare a estratégia.</small>
                </div>
                <span className="pn-feature-status"><span /> RASCUNHO LOCAL</span>
              </div>

              <div className="pn-tool-scroll">
                <div className="pn-tools-content">
                  <section className="pn-tools-hero pn-board-hero">
                    <div>
                      <span className="pn-tool-eyebrow">ANTES DA PARTIDA</span>
                      <h2>{currentSquadBoard.title || 'Nova operação'}</h2>
                      <p>{currentSquadBoard.game || 'Escolha um jogo'} · {activeServerObj?.name || 'Seu espaço de planejamento'}</p>
                    </div>
                    <div className="pn-board-hero-icon"><Crosshair size={32} /></div>
                  </section>

                  <div className="pn-tools-stats">
                    <div className="pn-tool-stat"><Users size={18} /><span><b>{(currentSquadBoard.members || []).length}</b><small>Jogadores</small></span></div>
                    <div className="pn-tool-stat"><CheckCircle2 size={18} /><span><b>{(currentSquadBoard.members || []).filter((member) => member.ready).length}</b><small>Prontos</small></span></div>
                    <div className="pn-tool-stat"><ClipboardList size={18} /><span><b>{(currentSquadBoard.checklist || []).filter((item) => item.done).length}/{(currentSquadBoard.checklist || []).length}</b><small>Objetivos</small></span></div>
                  </div>

                  <div className="pn-tools-grid pn-board-grid">
                    <section className="pn-tool-panel pn-board-team-panel">
                      <div className="pn-tool-panel-heading">
                        <div><span className="pn-tool-eyebrow">COMPOSIÇÃO</span><h3>Equipe e funções</h3></div>
                        <Users size={19} />
                      </div>
                      <form className="pn-board-add-member" onSubmit={addBoardMember}>
                        <input
                          value={boardMemberDraft}
                          onChange={(event) => setBoardMemberDraft(event.target.value)}
                          placeholder="Nome do jogador"
                          maxLength={40}
                          aria-label="Nome do jogador"
                        />
                        <select value={boardRoleDraft} onChange={(event) => setBoardRoleDraft(event.target.value)} aria-label="Função do jogador">
                          <option>IGL</option><option>Fragger</option><option>Suporte</option><option>Scout</option><option>Defesa</option><option>Flex</option>
                        </select>
                        <button type="submit" className="primary" disabled={!boardMemberDraft.trim()}><Plus size={15} /> Adicionar</button>
                      </form>
                      {(currentSquadBoard.members || []).length === 0 ? (
                        <div className="pn-tool-empty"><Users size={23} /><b>Monte sua equipe</b><span>Adicione os jogadores e escolha a função de cada um.</span></div>
                      ) : (
                        <div className="pn-board-roster">
                          {currentSquadBoard.members.map((member) => (
                            <article className="pn-board-player" key={member.id}>
                              <div className="pn-board-player-avatar">{(member.name || '?').slice(0, 1).toUpperCase()}</div>
                              <div className="pn-board-player-copy"><b>{member.name}</b><small>{member.role}</small></div>
                              <button type="button" className={`pn-ready-toggle ${member.ready ? 'is-ready' : ''}`} onClick={() => toggleBoardMemberReady(member.id)} title={member.ready ? 'Marcar como não pronto' : 'Marcar como pronto'}>
                                <Check size={13} /> {member.ready ? 'Pronto' : 'Preparando'}
                              </button>
                              <button type="button" className="pn-tool-icon-button" onClick={() => removeBoardMember(member.id)} title={`Remover ${member.name}`}><X size={15} /></button>
                            </article>
                          ))}
                        </div>
                      )}
                    </section>

                    <section className="pn-tool-panel pn-board-map-panel">
                      <div className="pn-tool-panel-heading">
                        <div><span className="pn-tool-eyebrow">PLANEJAMENTO TÁTICO</span><h3>Grade de estratégia</h3></div>
                        <MapPin size={19} />
                      </div>
                      <p className="pn-tool-help">Escolha o jogo e, quando houver mais de um mapa na rotação, selecione o mapa da partida. Clique na grade sobre o mapa para marcar pousos, rotas, objetivos e perigos.</p>
                      {isValorantBoard && (
                        <label className="pn-board-map-select">Mapa competitivo
                          <select value={currentBoardMapName} onChange={(event) => updateSquadBoard({ mapName: event.target.value })}>
                            {PLAYNORY_VALORANT_COMPETITIVE_MAPS.map((mapName) => (
                              <option key={mapName} value={mapName}>{mapName}</option>
                            ))}
                          </select>
                        </label>
                      )}
                      {isFortniteBoard && (
                        <div className="pn-board-map-version"><b>Barrier Bay</b><span>Fortnite Infinite · Temporada 1 · v44.00</span></div>
                      )}
                      {isValorantBoard && (
                        <div className="pn-board-map-version"><b>{currentBoardMapName}</b><span>VALORANT · rotação competitiva V26 Act 6 · Patch 13.11</span></div>
                      )}
                      <div
                        className={`pn-board-map-stage ${currentBoardMapImage ? 'has-game-map' : 'is-generic-map'}`}
                        style={currentBoardMapImage ? { backgroundImage: `url("${currentBoardMapImage}")` } : undefined}
                        role="group"
                        aria-label={currentBoardMapImage ? `Mapa tático de ${currentBoardMapName}` : 'Grade tática livre'}
                      >
                        <div className="pn-board-map-grid" role="group" aria-label="Grade tática de planejamento">
                          {['A','B','C','D','E'].flatMap((row) => [1,2,3,4,5].map((column) => {
                            const cell = `${row}${column}`;
                            const pins = (currentSquadBoard.markers || []).filter((marker) => marker.cell === cell);
                            return (
                              <button type="button" key={cell} className={`pn-board-map-cell ${boardMarkerCell === cell ? 'selected' : ''} ${pins.length ? 'has-pin' : ''}`} onClick={() => setBoardMarkerCell(cell)} title={pins.map((pin) => pin.label).join(' · ') || `Selecionar ${cell}`}>
                                <small>{cell}</small>
                                {pins.length > 0 && <span>{pins.length > 1 ? pins.length : pins[0].kind === 'rota' ? '↗' : pins[0].kind === 'perigo' ? '!' : '●'}</span>}
                              </button>
                            );
                          }))}
                        </div>
                      </div>
                      {!isFortniteBoard && !isValorantBoard && (
                        <p className="pn-board-map-note">O quadro tático continua disponível para este jogo. O mapa oficial específico ainda não está cadastrado no catálogo do Playnory.</p>
                      )}
                      {isValorantBoard && !currentBoardMapImage && !valorantMapsLoading && (
                        <p className="pn-board-map-note">Não foi possível carregar a imagem oficial do mapa agora. A grade tática continua funcionando; confira sua conexão e tente novamente.</p>
                      )}
                      {isValorantBoard && valorantMapsLoading && !currentBoardMapImage && (
                        <p className="pn-board-map-note">Carregando imagem do mapa do VALORANT...</p>
                      )}
                      <form className="pn-board-marker-form" onSubmit={addBoardMarker}>
                        <div className="pn-board-marker-selected">Ponto selecionado: <b>{boardMarkerCell}</b></div>
                        <input value={boardMarkerDraft} onChange={(event) => setBoardMarkerDraft(event.target.value)} placeholder="Ex.: Ponto de pouso" maxLength={70} aria-label="Descrição do ponto tático" />
                        <div className="pn-board-marker-actions">
                          <select value={boardMarkerKind} onChange={(event) => setBoardMarkerKind(event.target.value)} aria-label="Tipo do ponto">
                            <option value="objetivo">Objetivo</option><option value="rota">Rota</option><option value="perigo">Perigo</option>
                          </select>
                          <button type="submit" className="secondary-button" disabled={!boardMarkerDraft.trim()}><MapPin size={14} /> Marcar ponto</button>
                        </div>
                      </form>
                      {(currentSquadBoard.markers || []).length > 0 && (
                        <div className="pn-board-marker-list">
                          {currentSquadBoard.markers.map((marker) => <div className="pn-board-marker-item" key={marker.id}><span className={`pn-marker-dot ${marker.kind}`}>{marker.cell}</span><span>{marker.label}</span><button type="button" onClick={() => removeBoardMarker(marker.id)} title="Remover marcação"><X size={13} /></button></div>)}
                        </div>
                      )}
                    </section>

                    <section className="pn-tool-panel pn-board-strategy-panel">
                      <div className="pn-tool-panel-heading"><div><span className="pn-tool-eyebrow">COMBINADOS</span><h3>Estratégia da partida</h3></div><Flag size={19} /></div>
                      <textarea value={currentSquadBoard.strategy || ''} onChange={(event) => updateSquadBoard({ strategy: event.target.value })} placeholder="Descreva a estratégia, rota principal, comunicação e plano de contingência..." rows={5} maxLength={3000} />
                      <small className="pn-tool-counter">{(currentSquadBoard.strategy || '').length}/3000</small>
                    </section>

                    <section className="pn-tool-panel pn-board-checklist-panel">
                      <div className="pn-tool-panel-heading"><div><span className="pn-tool-eyebrow">PREPARAÇÃO</span><h3>Checklist da equipe</h3></div><ClipboardList size={19} /></div>
                      <div className="pn-board-checklist">
                        {(currentSquadBoard.checklist || []).map((item) => (
                          <label className={`pn-board-check-item ${item.done ? 'done' : ''}`} key={item.id}>
                            <input type="checkbox" checked={Boolean(item.done)} onChange={() => toggleBoardChecklistItem(item.id)} />
                            <span>{item.label}</span>
                          </label>
                        ))}
                      </div>
                      <form className="pn-board-task-form" onSubmit={addBoardChecklistItem}>
                        <input value={boardChecklistDraft} onChange={(event) => setBoardChecklistDraft(event.target.value)} placeholder="Adicionar objetivo..." maxLength={100} />
                        <button type="submit" className="pn-tool-icon-button" disabled={!boardChecklistDraft.trim()} title="Adicionar objetivo"><Plus size={17} /></button>
                      </form>
                    </section>
                  </div>
                </div>
              </div>
            </main>
          </>
        ) : viewMode === 'replay' ? (
          <>
            <aside className="sidebar pn-tools-sidebar">
              <div className="server-heading">
                <div>
                  <b><Film size={16} style={{ verticalAlign: 'middle', marginRight: 7 }} /> Replay Room</b>
                  <small>{activeServerObj?.name || 'Sala pessoal de análise'}</small>
                </div>
              </div>
              <div className="side-label">SESSÃO DE ANÁLISE</div>
              <label className="pn-tool-field">Nome da revisão
                <input value={currentReplayRoom.title || ''} onChange={(event) => updateReplayRoom({ title: event.target.value })} maxLength={100} placeholder="Ex.: Final da Copa" />
              </label>
              <label className="pn-tool-field">Jogo
                <input value={currentReplayRoom.game || ''} onChange={(event) => updateReplayRoom({ game: event.target.value })} maxLength={60} placeholder="Ex.: Fortnite" />
              </label>
              <div className="pn-tools-sidebar-note"><Clock3 size={15} /><span>As marcações e anotações são salvas neste dispositivo. O arquivo de vídeo local não é enviado.</span></div>
            </aside>

            <main className="chat-area pn-feature-area">
              <div className="chat-header">
                <div><div className="channel-name"><Film size={19} /><b>Playnory Replay Room</b></div><small>Revise jogadas, registre momentos e prepare a próxima estratégia.</small></div>
                <span className="pn-feature-status"><span /> ANÁLISE</span>
              </div>
              <div className="pn-tool-scroll">
                <div className="pn-tools-content pn-replay-content">
                  <section className="pn-tools-hero pn-replay-hero">
                    <div><span className="pn-tool-eyebrow">DEPOIS DA PARTIDA</span><h2>{currentReplayRoom.title || 'Nova revisão'}</h2><p>{currentReplayRoom.game || 'Jogo não definido'} · transforme a gravação em aprendizado.</p></div>
                    <div className="pn-board-hero-icon"><Film size={32} /></div>
                  </section>

                  <section className="pn-tool-panel pn-replay-player-panel">
                    <div className="pn-tool-panel-heading"><div><span className="pn-tool-eyebrow">GRAVAÇÃO</span><h3>Vídeo da partida</h3></div><button type="button" className="secondary-button" onClick={() => replayFileInputRef.current?.click()}><Upload size={15} /> Escolher vídeo</button></div>
                    <input ref={replayFileInputRef} className="pn-visually-hidden" type="file" accept="video/*" onChange={handleReplayFile} />
                    <div className="pn-replay-video-wrap">
                      {(replayLocalVideo?.url || currentReplayRoom.videoUrl) ? (
                        <video ref={replayVideoRef} src={replayLocalVideo?.url || currentReplayRoom.videoUrl} controls preload="metadata" onLoadedMetadata={(event) => { setReplayDuration(Number(event.currentTarget.duration) || 0); setReplayCurrentTime(0); }} onTimeUpdate={(event) => setReplayCurrentTime(Number(event.currentTarget.currentTime) || 0)} onError={() => setNotice('Não foi possível reproduzir este vídeo. Escolha um arquivo compatível ou um link direto para vídeo.')} />
                      ) : (
                        <button type="button" className="pn-replay-dropzone" onClick={() => replayFileInputRef.current?.click()}><span><Upload size={25} /></span><b>Carregue uma gravação para começar</b><small>Selecione um vídeo deste dispositivo ou cole abaixo um link direto para um arquivo de vídeo.</small></button>
                      )}
                    </div>
                    {replayLocalVideo?.name && <div className="pn-replay-local-note"><CheckCircle2 size={14} /> {replayLocalVideo.name} · disponível somente nesta sessão e neste dispositivo</div>}
                    <label className="pn-tool-field pn-replay-url-field">Ou use um link direto para vídeo
                      <input type="url" value={currentReplayRoom.videoUrl || ''} onChange={(event) => { updateReplayRoom({ videoUrl: event.target.value }); setReplayLocalVideo(null); setReplayDuration(0); setReplayCurrentTime(0); }} placeholder="https://exemplo.com/minha-partida.mp4" />
                    </label>
                  </section>

                  <div className="pn-tools-grid pn-replay-grid">
                    <section className="pn-tool-panel pn-replay-mark-form-panel">
                      <div className="pn-tool-panel-heading"><div><span className="pn-tool-eyebrow">ANOTAÇÃO</span><h3>Marcar momento</h3></div><Flag size={19} /></div>
                      <div className="pn-replay-current-time"><Clock3 size={16} /> Momento atual <b>{formatReplayTimestamp(replayCurrentTime)}</b></div>
                      <form className="pn-replay-marker-form" onSubmit={addReplayMarker}>
                        <label className="pn-tool-field">Título do momento<input value={replayMarkerTitle} onChange={(event) => setReplayMarkerTitle(event.target.value)} placeholder="Ex.: Rotação bem executada" maxLength={80} required /></label>
                        <label className="pn-tool-field">Categoria<select value={replayMarkerKind} onChange={(event) => setReplayMarkerKind(event.target.value)}><option value="destaque">Destaque</option><option value="melhorar">Ponto a melhorar</option><option value="estrategia">Estratégia</option><option value="comunicacao">Comunicação</option></select></label>
                        <label className="pn-tool-field">Observação<textarea value={replayMarkerNote} onChange={(event) => setReplayMarkerNote(event.target.value)} placeholder="O que aconteceu nesse momento?" rows={3} maxLength={500} /></label>
                        <button type="submit" className="primary" disabled={!replayMarkerTitle.trim()}><Plus size={15} /> Salvar marcação</button>
                      </form>
                    </section>

                    <section className="pn-tool-panel pn-replay-markers-panel">
                      <div className="pn-tool-panel-heading"><div><span className="pn-tool-eyebrow">LINHA DO TEMPO</span><h3>Momentos importantes</h3></div><span className="pn-replay-count">{(currentReplayRoom.markers || []).length}</span></div>
                      <div className="pn-replay-timeline"><div className="pn-replay-track" />
                        {(currentReplayRoom.markers || []).map((marker) => {
                          const position = replayDuration > 0 ? Math.min(100, Math.max(0, (Number(marker.seconds) / replayDuration) * 100)) : 0;
                          return <button key={marker.id} type="button" className={`pn-replay-tick ${marker.kind || 'destaque'}`} style={{ left: `${position}%` }} onClick={() => jumpToReplayMarker(marker)} title={`${formatReplayTimestamp(marker.seconds)} · ${marker.title}`} />;
                        })}
                      </div>
                      {(currentReplayRoom.markers || []).length === 0 ? (
                        <div className="pn-tool-empty"><Clock3 size={23} /><b>Nenhum momento marcado</b><span>Pause o vídeo em uma jogada importante e registre uma anotação.</span></div>
                      ) : (
                        <div className="pn-replay-marker-list">
                          {currentReplayRoom.markers.map((marker) => (
                            <article className="pn-replay-marker" key={marker.id}>
                              <button type="button" className="pn-replay-marker-time" onClick={() => jumpToReplayMarker(marker)} title="Ir para este momento"><Play size={12} /> {formatReplayTimestamp(marker.seconds)}</button>
                              <div className="pn-replay-marker-copy"><b>{marker.title}</b><small>{marker.kind === 'melhorar' ? 'Ponto a melhorar' : marker.kind === 'estrategia' ? 'Estratégia' : marker.kind === 'comunicacao' ? 'Comunicação' : 'Destaque'}</small>{marker.note && <p>{marker.note}</p>}</div>
                              <button type="button" className="pn-tool-icon-button" onClick={() => removeReplayMarker(marker.id)} title="Remover marcação"><Trash2 size={14} /></button>
                            </article>
                          ))}
                        </div>
                      )}
                    </section>
                  </div>
                  <p className="pn-replay-disclaimer">Nesta primeira versão, as anotações ficam salvas localmente. A sala colaborativa, o envio de gravações e o compartilhamento com a equipe serão conectados ao Supabase em uma etapa seguinte.</p>
                </div>
              </div>
            </main>
          </>
        ) : (
          <>
            <aside className="sidebar">
              <div className="server-heading">
                <div>
                  <b>
                    {activeServerObj?.name || 'As tuas comunidades'}
                  </b>
                  <small>Espaço da comunidade</small>
                </div>

                <div className="server-heading-actions">
                  <button
                    type="button"
                    className="icon-button"
                    onClick={() => {
                      setCommunitySettingsTab('geral');
                      setCommunitySettingsOpen(true);
                    }}
                    disabled={activeServer === 'demo'}
                    title="Configurações da comunidade"
                  >
                    <Settings size={17} />
                  </button>

                  <button
                    type="button"
                    className="icon-button"
                    onClick={() => setNewServer(true)}
                    title="Criar comunidade"
                  >
                    <Plus size={18} />
                  </button>
                </div>
              </div>

              <div className="side-label">COMUNIDADE</div>

              <button
                type="button"
                className={`channel ${communitySection === 'forum' ? 'selected' : ''}`}
                onClick={() => {
                  setCommunitySection('forum');
                  setForumComposerOpen(false);
                  void loadForumPosts(activeServer);
                }}
                disabled={activeServer === 'demo'}
                title="Abrir fórum da comunidade"
              >
                <MessageCircle size={16} />
                Fórum
              </button>

              <div className="side-label">
                CANAIS DE TEXTO
              </div>

              <div className="channel-list">
                {channels
                  .filter((channel) => channel.type !== 'voice')
                  .map((channel) => (
                    <button
                      key={channel.id}
                      className={`channel ${
                        activeChannel === channel.id
                          ? 'selected'
                          : ''
                      }`}
                      onClick={() => {
                        setCommunitySection('chat');
                        setActiveChannel(channel.id);
                        setStageTab('chat');
                      }}
                    >
                      <Hash size={16} />
                      {channel.name}
                    </button>
                  ))}

                {!channels.some((channel) => channel.type !== 'voice') && (
                  <p className="muted tiny">
                    Esta comunidade ainda não tem canais de texto.
                  </p>
                )}
              </div>

              <div className="side-label">
                CANAIS DE VOZ
              </div>

              <button
                className={`channel ${
                  isConnectedInCurrentServer ? 'selected' : ''
                }`}
                onClick={() => {
                  setCommunitySection('chat');
                  setStageTab('call');

                  if (!isConnectedInCurrentServer) {
                    void joinVoice();
                  }
                }}
                disabled={
                  voiceBusy || activeServer === 'demo'
                }
              >
                <Headphones size={16} />

                {voiceBusy
                  ? 'A ligar...'
                  : isConnectedInCurrentServer
                    ? 'Na call'
                    : 'Entrar na call'}

                <span className="soon">
                  {voiceBusy
                    ? 'AGUARDA'
                    : isConnectedInCurrentServer
                      ? 'LIGADO'
                      : activeServer === 'demo'
                        ? 'INDISPONÍVEL'
                        : 'ENTRAR'}
                </span>
              </button>

              {voiceConnected && (
                <div className="voice-panel">
                  <div className="side-label">
                    NA CALL ({voiceServerName || 'Sala'})
                  </div>

                  {voiceParticipants.map((participant) => (
                    <div
                      className="channel"
                      key={participant.identity}
                    >
                      <Headphones size={15} />
                      {participant.name}
                      {participant.isLocal ? ' (tu)' : ''}
                    </div>
                  ))}

                  <div className="voice-status-card">
                    <div className="voice-status-top">
                      <div>
                        <div className="voice-live-label">
                          Call Ligada
                        </div>

                        <small>
                          {voiceServerName || 'Comunidade'} ·{' '}
                          {formatCallDuration(callSeconds)}
                        </small>
                      </div>

                      <button
                        type="button"
                        className="voice-hangup-btn"
                        onClick={leaveVoice}
                        title="Sair da call"
                      >
                        <PhoneOff size={15} />
                      </button>
                    </div>

                    <div className="voice-controls-bar">
                      <button
                        type="button"
                        className={`voice-ctrl-btn ${
                          microphoneEnabled ? 'active' : ''
                        }`}
                        onClick={toggleMicrophone}
                        title={
                          microphoneEnabled
                            ? 'Desativar microfone'
                            : 'Ativar microfone'
                        }
                      >
                        {microphoneEnabled ? (
                          <Mic size={15} />
                        ) : (
                          <MicOff size={15} />
                        )}
                      </button>

                      <button
                        type="button"
                        className={`voice-ctrl-btn ${
                          deafened ? 'active' : ''
                        }`}
                        onClick={toggleDeafen}
                        title={
                          deafened
                            ? 'Ativar áudio'
                            : 'Silenciar áudio'
                        }
                      >
                        {deafened ? (
                          <VolumeX size={15} />
                        ) : (
                          <Volume2 size={15} />
                        )}
                      </button>

                      <button
                        type="button"
                        className={`voice-ctrl-btn ${
                          screenShareEnabled ? 'active' : ''
                        }`}
                        onClick={toggleScreenShare}
                        title={screenShareEnabled ? 'Parar transmissão' : 'Transmitir tela ou jogo'}
                      >
                        <MonitorUp size={15} />
                      </button>
                    </div>
                  </div>
                </div>
              )}

              <div className="side-bottom">
                <Shield size={15} />
                Ligação protegida por autenticação
              </div>
            </aside>

            {communitySection === 'forum' ? (
              <main className="chat-area" style={{ minHeight: 0, overflowY: 'auto', background: 'radial-gradient(ellipse at 55% 0%, #1b1930 0%, #10111a 58%)' }}>
                <div className="chat-header">
                  <div>
                    <div className="channel-name">
                      <MessageCircle size={19} />
                      <b>Fórum da comunidade</b>
                    </div>
                    <small>{activeServerObj?.name || 'Comunidade'} · discussões, dúvidas e enquetes</small>
                  </div>
                  <button
                    type="button"
                    className="primary"
                    style={{ display: 'inline-flex', alignItems: 'center', gap: 8, borderRadius: 9, padding: '10px 13px', fontSize: 11 }}
                    onClick={() => setForumComposerOpen((current) => !current)}
                  >
                    <Plus size={15} />
                    Novo tópico
                  </button>
                </div>

                <div style={{ width: '100%', maxWidth: 1040, margin: '0 auto', padding: '22px clamp(14px, 3vw, 34px) 34px', display: 'grid', gap: 16 }}>
                  <section style={{ padding: 19, borderRadius: 14, border: '1px solid #34314f', background: 'linear-gradient(120deg, #211d3a, #171b2b 72%)' }}>
                    <div style={{ color: '#a996ff', fontSize: 9, fontWeight: 800, letterSpacing: 1.5, marginBottom: 7 }}>ESPAÇO DE CONVERSA</div>
                    <h2 style={{ margin: '0 0 7px', fontSize: 20, color: '#f2efff' }}>O que está acontecendo na comunidade?</h2>
                    <p style={{ margin: 0, color: '#a7abc4', fontSize: 12, lineHeight: 1.6 }}>Crie tópicos para compartilhar ideias, tirar dúvidas e fazer enquetes com os outros membros.</p>
                  </section>

                  {forumComposerOpen && (
                    <form onSubmit={createForumPost} style={{ display: 'grid', gap: 12, padding: 18, borderRadius: 14, border: '1px solid #49406e', background: '#171827' }}>
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
                        <b style={{ fontSize: 14 }}>Criar um tópico</b>
                        <button type="button" className="icon-button" onClick={() => setForumComposerOpen(false)} title="Fechar"><X size={17} /></button>
                      </div>
                      <label style={{ display: 'grid', gap: 6, color: '#c6c8dc', fontSize: 11 }}>
                        Título
                        <input value={forumTitle} onChange={(event) => setForumTitle(event.target.value)} placeholder="Ex.: Qual jogo vocês estão jogando esta semana?" maxLength={120} required style={{ width: '100%', padding: '11px 12px', border: '1px solid #383b59', borderRadius: 9, background: '#0f1120', color: '#fff', outline: 'none' }} />
                      </label>
                      <label style={{ display: 'grid', gap: 6, color: '#c6c8dc', fontSize: 11 }}>
                        Tipo de publicação
                        <select value={forumPostType} onChange={(event) => setForumPostType(event.target.value)} style={{ width: '100%', padding: '11px 12px', border: '1px solid #383b59', borderRadius: 9, background: '#0f1120', color: '#fff' }}>
                          <option value="discussion">Discussão</option>
                          <option value="question">Pergunta</option>
                          <option value="poll">Enquete</option>
                        </select>
                      </label>
                      <label style={{ display: 'grid', gap: 6, color: '#c6c8dc', fontSize: 11 }}>
                        Texto (opcional)
                        <textarea value={forumBody} onChange={(event) => setForumBody(event.target.value)} placeholder="Conte mais detalhes para a comunidade..." maxLength={15000} rows={4} style={{ width: '100%', resize: 'vertical', padding: '11px 12px', border: '1px solid #383b59', borderRadius: 9, background: '#0f1120', color: '#fff', outline: 'none', font: 'inherit', fontSize: 12 }} />
                      </label>
                      {forumPostType === 'poll' && (
                        <div style={{ display: 'grid', gap: 8 }}>
                          <b style={{ fontSize: 11, color: '#c6c8dc' }}>Opções da enquete (mínimo 2, máximo 6)</b>
                          {forumPollOptions.map((option, index) => (
                            <div key={index} style={{ display: 'flex', gap: 8 }}>
                              <input value={option} onChange={(event) => setForumPollOptions((current) => current.map((item, itemIndex) => itemIndex === index ? event.target.value : item))} placeholder={`Opção ${index + 1}`} maxLength={120} style={{ flex: 1, minWidth: 0, padding: '10px 12px', border: '1px solid #383b59', borderRadius: 9, background: '#0f1120', color: '#fff' }} />
                              {forumPollOptions.length > 2 && (
                                <button type="button" className="icon-button" onClick={() => setForumPollOptions((current) => current.filter((_, itemIndex) => itemIndex !== index))} title="Remover opção"><X size={15} /></button>
                              )}
                            </div>
                          ))}
                          <button type="button" className="secondary-button" disabled={forumPollOptions.length >= 6} onClick={() => setForumPollOptions((current) => [...current, ''])} style={{ justifySelf: 'start' }}>+ Adicionar opção</button>
                        </div>
                      )}
                      {forumError && <p className="notice" style={{ margin: 0 }}>{forumError}</p>}
                      <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
                        <button type="button" className="secondary-button" onClick={() => setForumComposerOpen(false)}>Cancelar</button>
                        <button type="submit" className="primary" disabled={forumSaving} style={{ minWidth: 130 }}>{forumSaving ? 'Publicando...' : 'Publicar tópico'}</button>
                      </div>
                    </form>
                  )}

                  <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: 8 }}>
                    {[
                      ['all', 'Todos'],
                      ['discussion', 'Discussões'],
                      ['question', 'Perguntas'],
                      ['poll', 'Enquetes']
                    ].map(([value, label]) => (
                      <button key={value} type="button" onClick={() => setForumFilter(value)} style={{ padding: '8px 12px', borderRadius: 9, border: forumFilter === value ? '1px solid #7865c7' : '1px solid #30344d', background: forumFilter === value ? '#30284e' : '#171a29', color: forumFilter === value ? '#eee9ff' : '#a6abc3', fontSize: 10, fontWeight: 700 }}>
                        {label}
                      </button>
                    ))}
                    <button type="button" className="icon-button" title="Atualizar fórum" onClick={() => void loadForumPosts(activeServer)} style={{ marginLeft: 'auto' }}><LoaderCircle size={16} className={forumLoading ? 'spin' : ''} /></button>
                  </div>

                  {forumError && !forumComposerOpen && <p className="notice" style={{ margin: 0 }}>{forumError}</p>}
                  {forumLoading && <p className="muted" style={{ margin: 0 }}>Carregando publicações...</p>}

                  {forumPosts.filter((post) => forumFilter === 'all' || post.post_type === forumFilter).length === 0 && !forumLoading ? (
                    <div className="empty" style={{ padding: '35px 16px', border: '1px dashed #343752', borderRadius: 14, background: '#131522' }}>
                      <div className="empty-icon"><MessageCircle /></div>
                      <h2>{forumFilter === 'all' ? 'O fórum está começando.' : 'Nenhuma publicação nesta categoria.'}</h2>
                      <p>Seja a primeira pessoa a iniciar uma conversa nesta comunidade.</p>
                      <button type="button" className="primary" onClick={() => setForumComposerOpen(true)} style={{ marginTop: 8 }}>Criar primeiro tópico</button>
                    </div>
                  ) : (
                    forumPosts
                      .filter((post) => forumFilter === 'all' || post.post_type === forumFilter)
                      .map((post) => {
                        const author = forumAuthorProfiles[post.author_id];
                        const authorName = author?.username || (post.author_id === session?.user?.id ? displayName : 'Jogador');
                        const isExpanded = forumExpandedPostId === post.id;
                        const replyDraft = forumReplyDrafts[post.id] || '';
                        const typeLabel = post.post_type === 'poll' ? 'ENQUETE' : post.post_type === 'question' ? 'PERGUNTA' : 'DISCUSSÃO';
                        const totalVotes = post.poll?.totalVotes || 0;

                        return (
                          <article key={post.id} style={{ padding: 17, borderRadius: 14, border: '1px solid #2e334c', background: 'linear-gradient(145deg, #171a29, #131622)' }}>
                            <div style={{ display: 'flex', alignItems: 'center', gap: 9, marginBottom: 11 }}>
                              <Avatar url={author?.avatar_url} name={authorName} size="small" />
                              <div style={{ minWidth: 0, flex: 1 }}>
                                <b style={{ display: 'block', fontSize: 11 }}>{authorName}</b>
                                <time style={{ display: 'block', marginTop: 3, color: '#7f86a5', fontSize: 9 }}>{new Date(post.created_at).toLocaleString('pt-BR', { day: '2-digit', month: 'short', hour: '2-digit', minute: '2-digit' })}</time>
                              </div>
                              <span style={{ padding: '5px 8px', borderRadius: 6, background: post.post_type === 'poll' ? '#253d4c' : post.post_type === 'question' ? '#3a304d' : '#292b42', color: post.post_type === 'poll' ? '#8fdbff' : '#c4b6ff', fontSize: 8, fontWeight: 800, letterSpacing: .8 }}>{typeLabel}</span>
                            </div>
                            <h3 style={{ margin: '0 0 7px', fontSize: 16, lineHeight: 1.35, color: '#f2f1ff', overflowWrap: 'anywhere' }}>{post.title}</h3>
                            {post.body && <p style={{ margin: 0, color: '#b9bfd7', fontSize: 12, lineHeight: 1.65, whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{post.body}</p>}

                            {post.poll && (
                              <div style={{ display: 'grid', gap: 8, marginTop: 15 }}>
                                {post.poll.options.map((option) => {
                                  const percent = totalVotes ? Math.round((option.voteCount / totalVotes) * 100) : 0;
                                  const selected = post.poll.myVote === option.id;
                                  return (
                                    <button key={option.id} type="button" disabled={forumActionBusy} onClick={() => void voteForumPoll(post, option.id)} style={{ position: 'relative', display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12, overflow: 'hidden', padding: '11px 12px', borderRadius: 9, border: selected ? '1px solid #8b75ed' : '1px solid #343852', background: selected ? '#30294f' : '#1a1e30', color: '#e4e6f5', textAlign: 'left', fontSize: 11 }}>
                                      <span style={{ position: 'absolute', inset: 0, width: `${percent}%`, background: '#7260b51c', pointerEvents: 'none' }} />
                                      <span style={{ position: 'relative', display: 'flex', alignItems: 'center', gap: 7 }}><span>{selected ? '✓' : '○'}</span>{option.label}</span>
                                      <span style={{ position: 'relative', color: '#aeb4d1', whiteSpace: 'nowrap' }}>{option.voteCount} · {percent}%</span>
                                    </button>
                                  );
                                })}
                                <small style={{ color: '#858ba8', fontSize: 9 }}>{totalVotes} {totalVotes === 1 ? 'voto' : 'votos'} · Você pode alterar seu voto.</small>
                              </div>
                            )}

                            <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginTop: 15, paddingTop: 11, borderTop: '1px solid #292e45' }}>
                              <button type="button" onClick={() => setForumExpandedPostId(isExpanded ? '' : post.id)} style={{ display: 'inline-flex', alignItems: 'center', gap: 6, padding: 0, border: 0, background: 'transparent', color: '#aeb4d0', fontSize: 10 }}><MessageCircle size={14} /> {post.replies.length} {post.replies.length === 1 ? 'resposta' : 'respostas'}</button>
                              <button type="button" onClick={() => { setForumExpandedPostId(post.id); setForumReplyDrafts((current) => ({ ...current, [post.id]: current[post.id] || '' })); }} style={{ marginLeft: 'auto', padding: 0, border: 0, background: 'transparent', color: '#a997ff', fontSize: 10, fontWeight: 700 }}>{isExpanded ? 'Fechar discussão' : 'Responder'}</button>
                            </div>

                            {isExpanded && (
                              <div style={{ display: 'grid', gap: 12, marginTop: 14 }}>
                                {post.replies.map((reply) => {
                                  const replyAuthor = forumAuthorProfiles[reply.author_id];
                                  const replyName = replyAuthor?.username || (reply.author_id === session?.user?.id ? displayName : 'Jogador');
                                  return (
                                    <div key={reply.id} style={{ display: 'flex', gap: 9, padding: 11, borderRadius: 9, background: '#101321' }}>
                                      <Avatar url={replyAuthor?.avatar_url} name={replyName} size="small" />
                                      <div style={{ minWidth: 0 }}>
                                        <b style={{ fontSize: 10 }}>{replyName}</b>
                                        <p style={{ margin: '4px 0 0', color: '#c0c5db', fontSize: 11, lineHeight: 1.55, whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{reply.content}</p>
                                      </div>
                                    </div>
                                  );
                                })}
                                <form onSubmit={(event) => void createForumReply(event, post.id)} style={{ display: 'flex', gap: 8 }}>
                                  <input value={replyDraft} onChange={(event) => setForumReplyDrafts((current) => ({ ...current, [post.id]: event.target.value }))} placeholder="Escreva uma resposta..." maxLength={10000} style={{ flex: 1, minWidth: 0, padding: '11px 12px', border: '1px solid #343852', borderRadius: 9, background: '#101321', color: '#fff', outline: 'none', fontSize: 11 }} />
                                  <button type="submit" className="send-button" disabled={!replyDraft.trim() || forumActionBusy} title="Enviar resposta"><Send size={15} /></button>
                                </form>
                              </div>
                            )}
                          </article>
                        );
                      })
                  )}
                </div>
              </main>
            ) : (
            <div className="chat-body-shell" data-members-mode={memberListMode.effectiveMode}>
              <div className="chat-thread-column" aria-hidden={mobileMembersDrawerOpen} inert={mobileMembersDrawerOpen ? true : undefined}>
                <main className="chat-area call-stage-main">
              <div className="chat-header">
                <div>
                  <div className="channel-name">
                    {stageTab === 'call' ? (
                      <Headphones size={19} />
                    ) : (
                      <Hash size={19} />
                    )}

                    <b>
                      {stageTab === 'call'
                        ? `Call · ${
                            voiceConnected
                              ? voiceServerName
                              : activeServerObj?.name || 'Sala de voz'
                          }`
                        : activeChannelObj?.name ||
                          'seleciona-um-canal'}
                    </b>
                  </div>

                  <small>
                    {stageTab === 'call'
                      ? voiceConnected
                        ? 'Chamada de voz ativa com grelha de participantes.'
                        : 'Entra na call para falar com a comunidade.'
                      : 'Conversa, partilha e encontra o teu squad.'}
                  </small>
                </div>

                <div className="stage-switch-group">
                  <button
                    type="button"
                    className={`stage-switch-btn ${
                      stageTab === 'call' ? 'active' : ''
                    }`}
                    onClick={() => setStageTab('call')}
                  >
                    <Headphones size={15} />
                    Call
                  </button>

                  <button
                    type="button"
                    className={`stage-switch-btn ${
                      stageTab === 'chat' ? 'active' : ''
                    }`}
                    onClick={() => setStageTab('chat')}
                  >
                    <MessageCircle size={15} />
                    Chat
                  </button>
                  {shouldShowMembersSidebar && (
                    <MemberListModeControls
                      panelId="playnory-members-sidebar-panel"
                      savedMode={memberListMode.savedMode}
                      effectiveMode={memberListMode.effectiveMode}
                      isResponsiveOverride={memberListMode.isResponsiveOverride}
                      isMobileViewport={memberListMode.isMobileViewport}
                      mobileDrawerOpen={memberListMode.mobileDrawerOpen}
                      mobileTriggerRef={memberListMode.mobileTriggerRef}
                      onSelectMode={memberListMode.setSavedMode}
                      onToggleMobileDrawer={memberListMode.toggleMobileDrawer}
                    />
                  )}
                </div>
              </div>

              {stageTab === 'call' ? (
                <div className="call-grid-stage">
                  <div className="call-top-pill">
                    <span>
                      {voiceConnected
                        ? voiceServerName || 'Sala de voz'
                        : activeServerObj?.name || 'Sala de voz'}
                    </span>

                    <span className="call-pill-divider">|</span>

                    <span>
                      {formatCallDuration(callSeconds)}
                    </span>

                    <span className="call-pill-badge">
                      <Users size={13} />
                      {voiceConnected
                        ? voiceParticipants.length
                        : 0}
                    </span>

                    {hasActiveScreenShare && (
                      <span className="call-stream-live-pill">
                        <i /> AO VIVO
                      </span>
                    )}
                  </div>

                  <div
                    className={`call-tiles-grid ${
                      hasActiveScreenShare ? 'has-screen-share' : ''
                    } ${
                      gridParticipants.length === 1
                        ? 'single'
                        : gridParticipants.length === 2
                          ? 'two'
                          : 'multi'
                    }`}
                  >
                    {gridParticipants.map((participant) => (
                      <CallParticipantTile
                        key={participant.identity}
                        participant={participant}
                      />
                    ))}
                  </div>

                  <div className="call-dock-bar">
                    <button
                      type="button"
                      className={`call-dock-btn ${
                        microphoneEnabled ? 'active' : ''
                      }`}
                      onClick={toggleMicrophone}
                      disabled={!voiceConnected}
                      title={
                        microphoneEnabled
                          ? 'Desativar microfone'
                          : 'Ativar microfone'
                      }
                    >
                      {microphoneEnabled ? (
                        <Mic size={18} />
                      ) : (
                        <MicOff size={18} />
                      )}
                    </button>

                    <button
                      type="button"
                      className={`call-dock-btn ${
                        cameraEnabled ? 'active' : ''
                      }`}
                      onClick={toggleCamera}
                      disabled={!voiceConnected}
                      title={
                        cameraEnabled
                          ? 'Desativar câmara'
                          : 'Ativar câmara'
                      }
                    >
                      {cameraEnabled ? (
                        <Video size={18} />
                      ) : (
                        <VideoOff size={18} />
                      )}
                    </button>

                    <button
                      type="button"
                      className={`call-dock-btn ${
                        deafened ? 'active' : ''
                      }`}
                      onClick={toggleDeafen}
                      title={
                        deafened
                          ? 'Ativar áudio'
                          : 'Silenciar áudio'
                      }
                    >
                      {deafened ? (
                        <VolumeX size={18} />
                      ) : (
                        <Volume2 size={18} />
                      )}
                    </button>

                    <button
                      type="button"
                      className={`call-dock-btn ${
                        screenShareEnabled ? 'active' : ''
                      }`}
                      onClick={toggleScreenShare}
                      disabled={!voiceConnected}
                      title={screenShareEnabled ? 'Parar transmissão' : 'Transmitir tela ou jogo'}
                    >
                      <MonitorUp size={18} />
                    </button>

                    <button
                      type="button"
                      className="call-dock-btn"
                      onClick={() =>
                        setNotice(
                          `Participantes na call: ${
                            voiceConnected
                              ? voiceParticipants.length
                              : 0
                          }`
                        )
                      }
                      title="Participantes"
                    >
                      <Users size={18} />
                    </button>

                    <button
                      type="button"
                      className={`call-dock-btn ${
                        handRaised ? 'active' : ''
                      }`}
                      onClick={() =>
                        setHandRaised((prev) => !prev)
                      }
                      title="Levantar mão"
                    >
                      <Hand size={18} />
                    </button>

                    <button
                      type="button"
                      className="call-dock-btn"
                      onClick={() => setStageTab('call')}
                      title="Grelha de participantes"
                    >
                      <LayoutGrid size={18} />
                    </button>

                    <button
                      type="button"
                      className="call-dock-btn"
                      onClick={() =>
                        setNotice(
                          voiceConnected
                            ? `Ligado em ${voiceServerName}`
                            : 'Clica em Entrar na call para ligar ao LiveKit.'
                        )
                      }
                      title="Mais opções"
                    >
                      <MoreVertical size={18} />
                    </button>

                    <button
                      type="button"
                      className="call-dock-btn hangup"
                      onClick={
                        voiceConnected
                          ? leaveVoice
                          : joinVoice
                      }
                      disabled={voiceBusy}
                      title={
                        voiceConnected
                          ? 'Desligar call'
                          : 'Entrar na call'
                      }
                    >
                      <PhoneOff size={18} />
                    </button>
                  </div>
                </div>
              ) : (
                <>
                  <div className="messages" id="messages">
                    {messages.length === 0 ? (
                      <div className="empty">
                        <div className="empty-icon">
                          <MessageCircle />
                        </div>

                        <h2>O início de uma conversa.</h2>

                        <p>
                          Envia a primeira mensagem neste canal.
                        </p>
                      </div>
                    ) : (
                      messages.map((message) => (
                        <article
                          className="message"
                          key={message.id}
                        >
<button
  type="button"
  className="profile-open-trigger"
  onClick={() => openPublicProfile(message.user_id)}
  title={`Ver perfil de ${message.profile?.username || 'Jogador'}`}
  disabled={!message.profile}
>
  <Avatar
    url={message.profile?.avatar_url}
    name={message.profile?.username || 'Jogador'}
  />
</button>

                          <div className="msg-body">
                            <div className="msg-meta">
<button
  type="button"
  className="profile-open-name"
  onClick={() => openPublicProfile(message.user_id)}
  disabled={!message.profile}
>
  {message.profile?.username || 'Jogador'}
</button>
                              <time>
                                {new Date(
                                  message.created_at
                                ).toLocaleTimeString('pt-BR', {
                                  hour: '2-digit',
                                  minute: '2-digit'
                                })}
                              </time>

                              {(message.user_id === session?.user?.id || chatPermissions.deleteOthersMessages) && (
                                <button
                                  type="button"
                                  title="Apagar mensagem"
                                  aria-label="Apagar mensagem"
                                  disabled={messageActionBusyId === message.id}
                                  onClick={() => void deleteChannelMessage(message)}
                                  style={{
                                    marginLeft: 'auto',
                                    display: 'inline-flex',
                                    alignItems: 'center',
                                    justifyContent: 'center',
                                    padding: '4px 6px',
                                    border: '0',
                                    borderRadius: '6px',
                                    background: 'transparent',
                                    color: 'var(--text-muted, #8B92A0)',
                                    cursor: messageActionBusyId === message.id ? 'wait' : 'pointer',
                                    opacity: messageActionBusyId === message.id ? 0.55 : 1
                                  }}
                                >
                                  <Trash2 size={14} />
                                </button>
                              )}
                            </div>

                            <MessageContent message={message} />
                          </div>
                        </article>
                      ))
                    )}
                  </div>

                  <form
                    className="composer"
                    onSubmit={sendMessage}
                  >
                    {emojiPickerFor === 'channel' && (
                      <div
                        className="emoji-picker-popover"
                        aria-label="Selecionar emoji"
                      >
                        {CHAT_EMOJIS.map((emoji) => (
                          <button
                            type="button"
                            key={emoji}
                            onClick={() =>
                              insertChatEmoji('channel', emoji)
                            }
                          >
                            {emoji}
                          </button>
                        ))}
                      </div>
                    )}

                    <input
                      ref={channelMediaInputRef}
                      className="composer-file-input"
                      type="file"
                      accept="image/jpeg,image/png,image/webp,image/gif,video/mp4,video/webm,video/quicktime,video/x-matroska"
                      onChange={(event) => {
                        const file = event.target.files?.[0];

                        if (file) {
                          void sendChatAttachment(
                            file,
                            'channel'
                          );
                        }

                        event.target.value = '';
                      }}
                    />

                    <button
                      type="button"
                      className="composer-tool-button"
                      title="Anexar foto, GIF ou vídeo"
                      aria-label="Anexar foto, GIF ou vídeo"
                      disabled={
                        !activeChannelObj ||
                        chatPermissions.loading ||
                        !chatPermissions.sendMessages ||
                        !chatPermissions.attachMedia ||
                        Boolean(mediaUpload)
                      }
                      onClick={() =>
                        channelMediaInputRef.current?.click()
                      }
                    >
                      <ImageIcon size={18} />
                    </button>

                    <button
                      type="button"
                      className={`composer-tool-button ${
                        emojiPickerFor === 'channel' ? 'active' : ''
                      }`}
                      title="Emojis"
                      aria-label="Abrir emojis"
                      disabled={!activeChannelObj}
                      onClick={() =>
                        setEmojiPickerFor((current) =>
                          current === 'channel' ? '' : 'channel'
                        )
                      }
                    >
                      <Smile size={18} />
                    </button>

                    <input
                      value={draft}
                      onChange={(event) =>
                        setDraft(event.target.value)
                      }
                      placeholder={
                        !activeChannelObj
                          ? 'Escolhe um canal para conversar'
                          : chatPermissions.loading
                            ? 'Verificando permissões...'
                            : !chatPermissions.sendMessages
                              ? 'Seu cargo não permite enviar mensagens neste canal'
                              : `Mensagem em #${activeChannelObj.name}`
                      }
                      disabled={
                        !activeChannelObj ||
                        chatPermissions.loading ||
                        !chatPermissions.sendMessages ||
                        mediaUpload?.target === 'channel'
                      }
                    />

                    <button
                      type="submit"
                      className="send-button"
                      disabled={
                        !activeChannelObj ||
                        chatPermissions.loading ||
                        !chatPermissions.sendMessages ||
                        !draft.trim() ||
                        mediaUpload?.target === 'channel'
                      }
                    >
                      <Send size={17} />
                    </button>
                  </form>

                  {mediaUpload?.target === 'channel' && (
                    <div className="media-upload-status">
                      <span>
                        Enviando {mediaUpload.name}
                      </span>
                    </div>
                  )}
                </>
              )}
                </main>
              </div>
              {shouldShowMembersSidebar &&
                (!memberListMode.isMobileViewport || mobileMembersDrawerOpen) && (
                  <CommunityMembersSidebar
                    panelId="playnory-members-sidebar-panel"
                    mode={memberListMode.effectiveMode}
                    isResponsiveOverride={memberListMode.isResponsiveOverride}
                    isMobileOverlay={mobileMembersDrawerOpen}
                    roster={communityRoster.roster}
                    voiceParticipants={voiceParticipants}
                    currentUserId={session?.user?.id || ''}
                    onOpenPublicProfile={openPublicProfile}
                    onRefresh={() => communityRoster.fetchRoster(activeServer, { force: true, silent: false })}
                    onCloseMobileOverlay={memberListMode.closeMobileDrawer}
                  />
                )}
            </div>
            )}
          </>
        )}
      </div>

      {/* BARRA INFERIOR */}
      <nav className="server-dock">
        <button
          type="button"
          title="Amigos & PV"
          className={`server-icon social-hub-btn ${
            viewMode === 'social' ? 'active' : ''
          }`}
          onClick={() => {
            setViewMode('social');
            loadFriendships(session.user.id);
          }}
        >
          <MessageCircle size={20} />
       
        </button>

        {/* PLAYNORY SQUAD IQ */}
        <button
          type="button"
          title="Playnory Squad IQ"
          aria-label="Abrir Playnory Squad IQ"
          className={`server-icon ${
            viewMode === 'squad' ? 'active' : ''
          }`}
          onClick={() => {
            setViewMode('squad');
            void loadSquadData();
          }}
        >
          <Sparkles size={20} />
        </button>

        <button
          type="button"
          title="Playnory Squad Board"
          aria-label="Abrir Playnory Squad Board"
          className={`server-icon ${viewMode === 'board' ? 'active' : ''}`}
          onClick={() => setViewMode('board')}
        >
          <Crosshair size={20} />
        </button>

        <button
          type="button"
          title="Playnory Replay Room"
          aria-label="Abrir Playnory Replay Room"
          className={`server-icon ${viewMode === 'replay' ? 'active' : ''}`}
          onClick={() => setViewMode('replay')}
        >
          <Film size={20} />
        </button>

        <div className="dock-divider" aria-hidden="true" />


        {servers.map((server, index) => (
          <button
            key={server.id}
            title={server.name}
            className={`server-icon ${
              viewMode === 'community' &&
              activeServer === server.id
                ? 'active'
                : ''
            }`}
            onClick={() => selectServer(server.id)}
          >
            {server.icon && /^https?:\/\//i.test(server.icon) ? (
              <img
                src={server.icon}
                alt=""
                style={{
                  width: '100%',
                  height: '100%',
                  objectFit: 'cover',
                  borderRadius: 'inherit'
                }}
              />
            ) : (
              server.icon ||
              ['\u{1F3AE}', '\u{1F6E1}\uFE0F', '\u26CF\uFE0F', '\u{1F409}'][index % 4]
            )}
          </button>
        ))}

        <button
          className="server-icon add"
          onClick={() => setNewServer(true)}
          title="Criar comunidade"
        >
          <Plus />
        </button>
      </nav>

      {/* CRIAR COMUNIDADE */}
      {newServer && (
        <div className="modal-backdrop" role="presentation">
          <form className="modal" onSubmit={createCommunity}>
            <button
              type="button"
              className="modal-close"
              onClick={() => {
                if (serverIconPreview) {
                  URL.revokeObjectURL(serverIconPreview);
                }

                setNewServer(false);
                setServerIconFile(null);
                setServerIconPreview('');
                setServerIconEmoji('\u{1F3AE}');
              }}
              aria-label="Fechar"
            >
              <X />
            </button>

            <div className="brand-mark">
              <Users />
            </div>

            <h2>Criar comunidade</h2>

            <p className="muted">
              De um nome e escolha a identidade da sua comunidade.
            </p>

            <label>
              Nome da comunidade
              <input
                autoFocus
                required
                minLength={2}
                maxLength={60}
                value={serverName}
                onChange={(event) => setServerName(event.target.value)}
                placeholder="Ex.: Squad BR"
              />
            </label>

            <div
              className="community-icon-preview"
              style={{
                width: 76,
                height: 76,
                margin: '14px auto',
                display: 'grid',
                placeItems: 'center',
                overflow: 'hidden',
                fontSize: 36
              }}
            >
              {serverIconPreview ? (
                <img
                  src={serverIconPreview}
                  alt="Preview do icone"
                  style={{
                    width: '100%',
                    height: '100%',
                    objectFit: 'cover'
                  }}
                />
              ) : (
                serverIconEmoji || '\u{1F3AE}'
              )}
            </div>

            <label>
              Emoji da comunidade
              <input
                type="text"
                value={serverIconEmoji}
                maxLength={8}
                onChange={(event) => {
                  if (serverIconPreview) {
                    URL.revokeObjectURL(serverIconPreview);
                  }

                  setServerIconFile(null);
                  setServerIconPreview('');
                  setServerIconEmoji(event.target.value);
                }}
                placeholder="Ex.: emoji"
              />
            </label>

            <label>
              Ou escolha uma imagem
              <input
                type="file"
                accept="image/png,image/jpeg,image/webp"
                onChange={(event) => {
                  const selectedFile = event.target.files?.[0];

                  if (!selectedFile) return;

                  const allowedTypes = [
                    'image/png',
                    'image/jpeg',
                    'image/webp'
                  ];

                  if (!allowedTypes.includes(selectedFile.type)) {
                    setNotice('Escolha uma imagem PNG, JPG ou WEBP.');
                    event.target.value = '';
                    return;
                  }

                  if (selectedFile.size > 5 * 1024 * 1024) {
                    setNotice('A imagem deve ter no maximo 5 MB.');
                    event.target.value = '';
                    return;
                  }

                  if (serverIconPreview) {
                    URL.revokeObjectURL(serverIconPreview);
                  }

                  setServerIconFile(selectedFile);
                  setServerIconPreview(
                    URL.createObjectURL(selectedFile)
                  );
                }}
              />
            </label>

            <button
              type="submit"
              className="primary full"
              disabled={busy}
            >
              {busy ? 'Criando...' : 'Criar comunidade'}
            </button>
          </form>
        </div>
      )}

      {profileSettingsOpen && (
        <ProfileSettings
          profile={profile}
          session={session}
          appearance={appearance}
          onAppearanceChange={setAppearance}
          onClose={() => setProfileSettingsOpen(false)}
          onSaved={handleProfileSaved}
        />
      )}
      {viewedProfile && (
  <PublicProfileModal
    profile={viewedProfile}
    activity={
      viewedProfile.id === session?.user?.id
        ? playnoryDetectedGame
        : null
    }
    gameIcon={
      viewedProfile.id === session?.user?.id
        ? playnoryGameIcon
        : null
    }
    onClose={() => setViewedProfile(null)}
  />
)}

      {/* CONFIGURAÇÕES REAIS DA COMUNIDADE */}
      {communitySettingsOpen && activeServerObj && (
        <CommunitySettings
          server={activeServerObj}
          channels={channels}
          session={session}
          activeTab={communitySettingsTab}
          setActiveTab={setCommunitySettingsTab}
          onClose={() => setCommunitySettingsOpen(false)}
          onServerUpdated={handleCommunityUpdated}
          onChannelsChanged={async (preferredChannelId) => {
            await loadChannels(activeServer);

            if (preferredChannelId) {
              setActiveChannel(preferredChannelId);
              setStageTab('chat');
            }
          }}
          setNotice={setNotice}
          rosterState={communityRoster}
        />
      )}

      {/* ASSISTENTE */}
      {assistantOpen &&
        !profileSettingsOpen &&
        !communitySettingsOpen &&
        !newServer && (
          <section
            className={`assistant-panel ${mobileMembersDrawerOpen ? 'is-drawer-open' : ''}`}
            aria-label="Assistente Pessoal Gamer"
            aria-hidden={mobileMembersDrawerOpen}
            inert={mobileMembersDrawerOpen ? true : undefined}
          >
            <header className="assistant-panel-header">
              <div className="assistant-brand-icon">
                <Bot size={21} />
              </div>

              <div className="assistant-heading-copy">
                <strong>Assistente Pessoal Gamer</strong>
                <span>
                  <i aria-hidden="true" />
                  Guia da Plataforma Gamer
                </span>
              </div>

              <button
                type="button"
                className="assistant-close-button"
                onClick={() => setAssistantOpen(false)}
                aria-label="Fechar assistente"
                title="Fechar"
              >
                <X size={18} />
              </button>
            </header>

            <div className="assistant-chat-body" aria-live="polite">
              <div className="assistant-intro-note">
                <Sparkles size={14} />
                <span>
                  Personalidade equilibrada · Ajuda para novos jogadores
                </span>
              </div>

              {assistantMessages.map((message) => (
                <div
                  key={message.id}
                  className={`assistant-message-row ${
                    message.role === 'user'
                      ? 'from-user'
                      : 'from-assistant'
                  }`}
                >
                  {message.role === 'assistant' && (
                    <div className="assistant-message-avatar">
                      <Bot size={15} />
                    </div>
                  )}

                  <div className="assistant-message-bubble">
                    {message.content}
                  </div>
                </div>
              ))}

              {assistantMessages.length === 1 && (
                <div className="assistant-quick-prompts">
                  <span>PERGUNTAS FREQUENTES</span>

                  <button
                    type="button"
                    onClick={() =>
                      addAssistantExchange('Como adiciono um amigo?')
                    }
                  >
                    <Users size={14} />
                    Como adiciono um amigo?
                  </button>

                  <button
                    type="button"
                    onClick={() =>
                      addAssistantExchange('Como crio uma comunidade?')
                    }
                  >
                    <Plus size={14} />
                    Como crio uma comunidade?
                  </button>

                  <button
                    type="button"
                    onClick={() =>
                      addAssistantExchange('Como entro em uma call?')
                    }
                  >
                    <Headphones size={14} />
                    Como entro em uma call?
                  </button>

                  <button
                    type="button"
                    onClick={() =>
                      addAssistantExchange('Como compartilho minha tela?')
                    }
                  >
                    <MonitorUp size={14} />
                    Como compartilho minha tela?
                  </button>
                </div>
              )}

              <div ref={assistantEndRef} />
            </div>

            <form
              className="assistant-composer"
              onSubmit={handleAssistantSubmit}
            >
              <input
                value={assistantDraft}
                onChange={(event) =>
                  setAssistantDraft(event.target.value)
                }
                placeholder="Escreva sua dúvida..."
                aria-label="Mensagem para o assistente"
                maxLength={1000}
              />

              <button
                type="submit"
                disabled={!assistantDraft.trim() || assistantLoading}
                aria-label="Enviar mensagem"
                title="Enviar"
              >
                <Send size={17} />
              </button>
            </form>

            <div className="assistant-footnote">
              Versão inicial da interface · Conexão com IA será adicionada depois
            </div>
          </section>
        )}

      {!profileSettingsOpen &&
        !communitySettingsOpen &&
        !newServer && (
          <button
            type="button"
            className={`assistant-fab ${
              assistantOpen ? 'is-open' : ''
            } ${mobileMembersDrawerOpen ? 'is-drawer-open' : ''}`}
            aria-hidden={mobileMembersDrawerOpen}
            inert={mobileMembersDrawerOpen ? true : undefined}
            onClick={() =>
              setAssistantOpen((current) => !current)
            }
            aria-label={
              assistantOpen
                ? 'Fechar Assistente Pessoal Gamer'
                : 'Abrir Assistente Pessoal Gamer'
            }
            aria-expanded={assistantOpen}
            title="Assistente Pessoal Gamer"
          >
            {assistantOpen ? (
              <X size={23} />
            ) : (
              <Bot size={25} />
            )}

            {!assistantOpen && (
              <span className="assistant-fab-sparkle">
                <Sparkles size={11} />
              </span>
            )}
          </button>
        )}

      {screenShareOptionsOpen && (
        <div
          className="pn-stream-backdrop"
          role="presentation"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget && !screenShareBusy) {
              setScreenShareOptionsOpen(false);
            }
          }}
        >
          <section
            className="pn-stream-modal"
            role="dialog"
            aria-modal="true"
            aria-labelledby="pn-stream-title"
          >
            <div className="pn-stream-modal-header">
              <div className="pn-stream-icon">
                <MonitorUp size={23} />
              </div>
              <button
                type="button"
                className="pn-stream-close"
                onClick={() => setScreenShareOptionsOpen(false)}
                disabled={screenShareBusy}
                aria-label="Fechar configurações da transmissão"
              >
                <X size={18} />
              </button>
            </div>

            <div className="pn-stream-heading">
              <span className="pn-stream-eyebrow">PLAYNORY AO VIVO</span>
              <h2 id="pn-stream-title">Transmitir tela ou jogo</h2>
              <p>
                Compartilhe uma janela de jogo ou a tela inteira com as pessoas que estão na sua chamada.
              </p>
            </div>

            <div className="pn-stream-section">
              <div className="pn-stream-section-title">
                <b>Qualidade da transmissão</b>
                <span>Você pode alterar em outra transmissão.</span>
              </div>
              <div className="pn-stream-quality-grid">
                {[
                  { id: '4k120', title: '4K', detail: '120 FPS · Máxima qualidade · Experimental' },
                  { id: '1080p60', title: '1080p', detail: '60 FPS · Alta fluidez' },
                  { id: '1080p30', title: '1080p', detail: '30 FPS · Mais nitidez' },
                  { id: '720p60', title: '720p', detail: '60 FPS · Mais fluidez' },
                  { id: '720p30', title: '720p', detail: '30 FPS · Equilibrado' },
                  { id: '480p30', title: '480p', detail: '30 FPS · Menor consumo' }
                ].map((quality) => (
                  <button
                    type="button"
                    key={quality.id}
                    className={`pn-stream-quality-option ${screenShareQuality === quality.id ? 'selected' : ''}`}
                    aria-pressed={screenShareQuality === quality.id}
                    onClick={() => setScreenShareQuality(quality.id)}
                  >
                    <b>{quality.title}</b>
                    <span>{quality.detail}</span>
                    {screenShareQuality === quality.id && <i>✓</i>}
                  </button>
                ))}
              </div>
            </div>

            <label className="pn-stream-audio-option">
              <span className="pn-stream-audio-icon">
                {screenShareAudioEnabled ? <Volume2 size={19} /> : <VolumeX size={19} />}
              </span>
              <span className="pn-stream-audio-copy">
                <b>Compartilhar áudio do sistema</b>
                <small>Inclui o som do jogo quando o Windows e a janela escolhida permitem.</small>
              </span>
              <input
                type="checkbox"
                checked={screenShareAudioEnabled}
                onChange={(event) => setScreenShareAudioEnabled(event.target.checked)}
              />
            </label>

            <div className="pn-stream-info">
              <Shield size={16} />
              O Windows abrirá a janela de compartilhamento. Escolha a janela do jogo ou a tela que deseja transmitir. Você pode parar a transmissão a qualquer momento.
            </div>

            <div className="pn-stream-modal-actions">
              <button
                type="button"
                className="pn-stream-cancel"
                onClick={() => setScreenShareOptionsOpen(false)}
                disabled={screenShareBusy}
              >
                Cancelar
              </button>
              <button
                type="button"
                className="pn-stream-start"
                onClick={startScreenShare}
                disabled={screenShareBusy || !voiceConnected}
              >
                {screenShareBusy ? <LoaderCircle size={17} className="spin" /> : <MonitorUp size={17} />}
                {screenShareBusy ? 'Iniciando...' : 'Iniciar transmissão'}
              </button>
            </div>
          </section>
        </div>
      )}

      {notice && (
        <button
          className="notice-toast"
          onClick={() => setNotice('')}
        >
          {notice}
          <b>×</b>
        </button>
      )}
    </div>
  );
}

/* =========================================================
   CONFIGURAÇÕES DA COMUNIDADE
========================================================= */

function CommunitySettings({
  server,
  channels,
  session,
  activeTab,
  setActiveTab,
  onClose,
  onServerUpdated,
  onChannelsChanged,
  setNotice,
  rosterState
}) {
  const [serverForm, setServerForm] = useState({
    name: server?.name || '',
    icon: server?.icon || '🎮'
  });
 const [communityIconFile, setCommunityIconFile] = useState(null);
 const [communityIconPreview, setCommunityIconPreview] = useState('');

  const [channelName, setChannelName] = useState('');
  const [channelType, setChannelType] = useState('text');
  const [editingChannelId, setEditingChannelId] = useState('');
  const [editingChannelName, setEditingChannelName] = useState('');

  const [saving, setSaving] = useState(false);
  const [busyMemberId, setBusyMemberId] = useState('');

  const roster = rosterState?.roster || {};
  const members = (roster.members || []).map((member) => ({
    ...member,
    profile: {
      id: member.user_id, username: member.username, avatar_url: member.avatar_url,
      banner_url: member.banner_url, bio: member.bio,
      status_text: member.status_text, favorite_game: member.favorite_game,
    },
  }));
  const communityRoles = Array.isArray(roster.roles) ? roster.roles : [];
  const rosterLoading = roster.status === 'idle' || roster.status === 'loading';
  const membersLoading = rosterLoading;
  const rolesLoading = rosterLoading;
  const roleLoading = rosterLoading;
  const membersError = roster.status === 'error' ? roster.error : '';
  const rosterRolesError = [roster.partialErrors?.roles, roster.partialErrors?.assignments].filter(Boolean).join(' ');
  const roleError = roster.status === 'error' ? roster.error : '';
  const [rolesError, setRolesError] = useState('');

  const [roleEditor, setRoleEditor] = useState({
    id: '', name: '', description: '', color: '#8B5CF6',
    permissions: { ...EMPTY_COMMUNITY_ROLE_PERMISSIONS }
  });
  const [roleSaving, setRoleSaving] = useState(false);
  const [roleDeletingId, setRoleDeletingId] = useState('');

  const currentRosterMember = members.find((member) => member.user_id === session?.user?.id);
  const currentRole = server?.owner_id === session?.user?.id || currentRosterMember?.role === 'owner'
    ? 'owner' : currentRosterMember?.role || 'member';
  const currentPermissions = (currentRosterMember?.customRoles || []).reduce(
    (all, role) => ({ ...all, ...(role.permissions || {}) }), {}
  );
  const isOwner = currentRole === 'owner';
  const isAdmin = currentRole === 'admin';
  const canManageRoles = isOwner || Boolean(currentPermissions.manage_roles);
  const canManageChannels =
    isOwner || isAdmin || Boolean(currentPermissions.manage_channels);
  const canModerateMembers =
    isOwner ||
    isAdmin ||
    Boolean(currentPermissions.manage_members) ||
    Boolean(currentPermissions.kick_members);

  useEffect(() => {
    setServerForm({
      name: server?.name || '',
      icon: server?.icon || '🎮'
    });
  }, [server?.id, server?.name, server?.icon]);

  /* =========================================================
     ATUALIZAR O ROSTER COMPARTILHADO
  ========================================================= */

  async function loadMembers({ silent = true } = {}) {
    if (!server?.id || typeof rosterState?.fetchRoster !== 'function') return null;
    const result = await rosterState.fetchRoster(server.id, { force: true, silent });
    if (result?.status === 'error') setRolesError(result.error || 'Não foi possível atualizar os membros da comunidade.');
    else setRolesError('');
    return result;
  }

  /* =========================================================
     SALVAR NOME E ÍCONE
  ========================================================= */

 async function saveServerSettings(event) {
  event.preventDefault();

  if (!isOwner) {
    setNotice('Somente o proprietário pode editar os dados principais da comunidade.');
    return;
  }

  const cleanName = serverForm.name.trim();

  if (cleanName.length < 2 || cleanName.length > 60) {
    setNotice('O nome deve ter entre 2 e 60 caracteres.');
    return;
  }

  setSaving(true);

  try {
    let cleanIcon = serverForm.icon.trim() || '🎮';

    if (communityIconFile) {
      cleanIcon = await uploadCommunityIcon(
        communityIconFile,
        session.user.id,
        server.id
      );
    }

    const { data, error } = await supabase
      .from('servers')
      .update({
        name: cleanName,
        icon: cleanIcon
      })
      .eq('id', server.id)
      .select('id,name,icon,owner_id')
      .single();

    if (error) throw error;

    setCommunityIconFile(null);
    setCommunityIconPreview('');

    onServerUpdated(data);
    setNotice('Configurações da comunidade salvas!');
  } catch (error) {
    setNotice(error.message || 'Não foi possível salvar as configurações.');
  } finally {
    setSaving(false);
  }
}

  /* =========================================================
     CRIAR CANAL
  ========================================================= */

  async function createChannel(event) {
    event.preventDefault();

    const cleanName = channelName.trim();

    if (!cleanName) return;

    if (!canManageChannels) {
      setNotice('Você não tem permissão para criar canais nesta comunidade.');
      return;
    }

    setSaving(true);

    try {
      const { data, error } = await supabase
        .from('channels')
        .insert({
          server_id: server.id,
          name: cleanName,
          type: channelType
        })
        .select('*')
        .single();

      if (error) throw error;

      setChannelName('');
      setNotice('Canal criado com sucesso!');

      await onChannelsChanged(data.id);
    } catch (error) {
      setNotice(
        error.message ||
        'Não foi possível criar o canal.'
      );
    } finally {
      setSaving(false);
    }
  }

  /* =========================================================
     RENOMEAR CANAL
  ========================================================= */

  async function renameChannel(channelId) {
    const cleanName = editingChannelName.trim();

    if (!cleanName) {
      setNotice('Digite um nome válido para o canal.');
      return;
    }

    if (!canManageChannels) {
      setNotice('Você não tem permissão para editar canais.');
      return;
    }

    setBusyMemberId(channelId);

    try {
      const { error } = await supabase
        .from('channels')
        .update({ name: cleanName })
        .eq('id', channelId)
        .eq('server_id', server.id);

      if (error) throw error;

      setEditingChannelId('');
      setEditingChannelName('');
      setNotice('Nome do canal atualizado!');

      await onChannelsChanged();
    } catch (error) {
      setNotice(
        error.message ||
        'Não foi possível renomear o canal. Verifique as permissões do Supabase.'
      );
    } finally {
      setBusyMemberId('');
    }
  }

  /* =========================================================
     EXCLUIR CANAL
  ========================================================= */

  async function deleteChannel(channel) {
    if (!canManageChannels) {
      setNotice('Você não tem permissão para excluir canais.');
      return;
    }

    const confirmed = window.confirm(
      `Tem certeza de que deseja excluir o canal "${channel.name}"? Esta ação não pode ser desfeita.`
    );

    if (!confirmed) return;

    setBusyMemberId(channel.id);

    try {
      const { error } = await supabase
        .from('channels')
        .delete()
        .eq('id', channel.id)
        .eq('server_id', server.id);

      if (error) throw error;

      setNotice('Canal excluído!');
      await onChannelsChanged();
    } catch (error) {
      setNotice(
        error.message ||
        'Não foi possível excluir o canal. Verifique as permissões do Supabase.'
      );
    } finally {
      setBusyMemberId('');
    }
  }

  /* =========================================================
     ALTERAR CARGO
  ========================================================= */

  async function changeMemberRole(member, nextRole) {
    if (!isOwner) {
      setNotice('Somente o proprietário pode alterar cargos.');
      return;
    }

    if (member.role === 'owner') {
      setNotice('O cargo do proprietário não pode ser alterado por aqui.');
      return;
    }

    setBusyMemberId(member.user_id);

    try {
      const { error } = await supabase
        .from('server_members')
        .update({ role: nextRole })
        .eq('server_id', server.id)
        .eq('user_id', member.user_id);

      if (error) throw error;

      setNotice('Cargo atualizado!');
      await loadMembers();
    } catch (error) {
      setNotice(
        error.message ||
        'Não foi possível alterar o cargo. Verifique as políticas do Supabase.'
      );
    } finally {
      setBusyMemberId('');
    }
  }

  /* =========================================================
     REMOVER MEMBRO
  ========================================================= */

  async function removeMember(member) {
    if (!canModerateMembers) {
      setNotice('Você não tem permissão para remover membros.');
      return;
    }

    if (member.role === 'owner') {
      setNotice('O proprietário não pode ser removido da própria comunidade.');
      return;
    }

    const memberName =
      member.profile?.username || 'este participante';

    const confirmed = window.confirm(
      `Deseja realmente remover ${memberName} da comunidade?`
    );

    if (!confirmed) return;

    setBusyMemberId(member.user_id);

    try {
      const { error } = await supabase
        .from('server_members')
        .delete()
        .eq('server_id', server.id)
        .eq('user_id', member.user_id);

      if (error) throw error;

      setNotice(`${memberName} foi removido da comunidade.`);
      await loadMembers();
    } catch (error) {
      setNotice(
        error.message ||
        'Não foi possível remover o membro. Verifique as políticas do Supabase.'
      );
    } finally {
      setBusyMemberId('');
    }
  }

  function resetRoleEditor() {
    setRoleEditor({
      id: '',
      name: '',
      description: '',
      color: '#8B5CF6',
      permissions: { ...EMPTY_COMMUNITY_ROLE_PERMISSIONS }
    });
  }

  function editCommunityRole(role) {
    setRoleEditor({
      id: role.id,
      name: role.name || '',
      description: role.description || '',
      color: role.color || '#8B5CF6',
      permissions: {
        ...EMPTY_COMMUNITY_ROLE_PERMISSIONS,
        ...(role.permissions || {})
      }
    });
  }

  function toggleRolePermission(permissionKey, checked) {
    setRoleEditor((current) => ({
      ...current,
      permissions: {
        ...current.permissions,
        [permissionKey]: checked
      }
    }));
  }

  async function saveCommunityRole(event) {
    event.preventDefault();

    if (!canManageRoles) {
      setNotice('Você não tem permissão para gerenciar cargos nesta comunidade.');
      return;
    }

    const cleanName = roleEditor.name.trim();
    if (cleanName.length < 2 || cleanName.length > 32) {
      setNotice('O nome do cargo deve ter entre 2 e 32 caracteres.');
      return;
    }

    setRoleSaving(true);
    setRolesError('');

    try {
      const payload = {
        server_id: server.id,
        name: cleanName,
        description: roleEditor.description.trim().slice(0, 120),
        color: roleEditor.color,
        position: roleEditor.id
          ? communityRoles.find((item) => item.id === roleEditor.id)?.position ?? communityRoles.length
          : communityRoles.length + 1,
        permissions: roleEditor.permissions,
        is_system: false
      };

      let query = supabase.from('community_roles');
      if (roleEditor.id) {
        query = query
          .update(payload)
          .eq('id', roleEditor.id)
          .eq('server_id', server.id);
      } else {
        query = query.insert(payload);
      }

      const { error } = await query;
      if (error) throw error;

      setNotice(roleEditor.id ? 'Cargo atualizado com sucesso!' : 'Cargo criado com sucesso!');
      resetRoleEditor();
      await loadMembers();
    } catch (error) {
      setRolesError(
        error.message || 'Não foi possível salvar o cargo. Verifique a migração e as políticas do Supabase.'
      );
    } finally {
      setRoleSaving(false);
    }
  }

  async function deleteCommunityRole(role) {
    if (!canManageRoles || role.is_system) return;

    const confirmed = window.confirm(
      `Excluir o cargo "${role.name}"? As atribuições desse cargo também serão removidas.`
    );
    if (!confirmed) return;

    setRoleDeletingId(role.id);
    setRolesError('');

    try {
      const { error: assignmentsError } = await supabase
        .from('community_member_roles')
        .delete()
        .eq('server_id', server.id)
        .eq('role_id', role.id);

      if (assignmentsError) throw assignmentsError;

      const { error } = await supabase
        .from('community_roles')
        .delete()
        .eq('server_id', server.id)
        .eq('id', role.id);

      if (error) throw error;

      if (roleEditor.id === role.id) resetRoleEditor();
      setNotice(`O cargo "${role.name}" foi excluído.`);
      await loadMembers();
    } catch (error) {
      setRolesError(error.message || 'Não foi possível excluir este cargo.');
    } finally {
      setRoleDeletingId('');
    }
  }

  async function assignCustomRole(member, roleId, shouldAssign) {
    if (!canManageRoles || !member?.user_id || !roleId) return;

    setBusyMemberId(member.user_id);
    setRolesError('');

    try {
      if (shouldAssign) {
        const { error } = await supabase
          .from('community_member_roles')
          .insert({
            server_id: server.id,
            user_id: member.user_id,
            role_id: roleId,
            assigned_by: session.user.id
          });
        if (error && error.code !== '23505') throw error;
      } else {
        const { error } = await supabase
          .from('community_member_roles')
          .delete()
          .eq('server_id', server.id)
          .eq('user_id', member.user_id)
          .eq('role_id', roleId);
        if (error) throw error;
      }

      await loadMembers();
      setNotice(shouldAssign ? 'Cargo atribuído ao membro.' : 'Cargo removido do membro.');
    } catch (error) {
      setRolesError(error.message || 'Não foi possível atualizar os cargos deste membro.');
    } finally {
      setBusyMemberId('');
    }
  }

  function roleLabel(role) {
    if (role === 'owner') return 'Proprietário';
    if (role === 'admin') return 'Administrador';
    if (role === 'moderator') return 'Moderador';
    return 'Membro';
  }

  const textChannels = channels.filter(
    (channel) => channel.type !== 'voice'
  );

  const voiceChannels = channels.filter(
    (channel) => channel.type === 'voice'
  );

  return (
    <div className="community-settings-backdrop">
      <section
        className="community-settings-window"
        role="dialog"
        aria-modal="true"
        aria-label="Configurações da comunidade"
      >
        <aside className="community-settings-sidebar">
          <div className="community-settings-brand">
            <span>CONFIGURAÇÕES</span>
            <h3>{server.name}</h3>
          </div>

          <div className="community-settings-nav">
            <p>COMUNIDADE</p>

            {[
              { id: 'geral', label: 'Visão geral' },
              { id: 'canais', label: 'Canais' },
              { id: 'membros', label: 'Membros' },
              { id: 'cargos', label: 'Cargos e permissões' },
              { id: 'moderacao', label: 'Moderação' }
            ].map((item) => (
              <button
                key={item.id}
                type="button"
                className={activeTab === item.id ? 'active' : ''}
                onClick={() => setActiveTab(item.id)}
              >
                {item.label}
              </button>
            ))}
          </div>

          <button
            className="community-settings-back"
            type="button"
            onClick={onClose}
          >
            ← Voltar para a comunidade
          </button>
        </aside>

        <main className="community-settings-main">
          <header className="community-settings-header">
            <div>
              <span>CONFIGURAÇÕES DA COMUNIDADE</span>

              <h2>
                {activeTab === 'geral' && 'Visão geral'}
                {activeTab === 'canais' && 'Canais'}
                {activeTab === 'membros' && 'Membros'}
                {activeTab === 'cargos' && 'Cargos e permissões'}
                {activeTab === 'moderacao' && 'Moderação'}
              </h2>
            </div>

            <button
              type="button"
              className="community-settings-close"
              onClick={onClose}
              title="Fechar configurações"
            >
              <X size={20} />
            </button>
          </header>

          <div className="community-settings-body">

            {/* VISÃO GERAL */}
            {activeTab === 'geral' && (
              <form
                className="community-settings-form"
                onSubmit={saveServerSettings}
              >
                <div className="community-settings-section-heading">
                  <div>
                    <span>IDENTIDADE</span>
                    <h3>Personalizar comunidade</h3>
                    <p>
                      Altere o nome e o ícone que representam sua comunidade.
                    </p>
                  </div>
                </div>

                <label className="community-settings-field">
                  Nome da comunidade

                  <input
                    type="text"
                    value={serverForm.name}
                    onChange={(event) =>
                      setServerForm((current) => ({
                        ...current,
                        name: event.target.value
                      }))
                    }
                    minLength={2}
                    maxLength={60}
                    disabled={!isOwner}
                    required
                    placeholder="Nome da comunidade"
                  />
                </label>

                <label className="community-settings-field">
                  Ícone da comunidade
<div className="community-icon-editor">

  <div className="community-icon-preview">
    {communityIconPreview ||
    /^https?:\/\//i.test(serverForm.icon || '') ? (
      <img
        src={communityIconPreview || serverForm.icon}
        alt="Ícone da comunidade"
        style={{
          width: '100%',
          height: '100%',
          objectFit: 'cover',
          borderRadius: 'inherit'
        }}
      />
    ) : (
      serverForm.icon || '🎮'
    )}
  </div>

  <input
    type="text"
    value={
      /^https?:\/\//i.test(serverForm.icon || '')
        ? ''
        : serverForm.icon
    }
    onChange={(event) => {
      setCommunityIconFile(null);
      setCommunityIconPreview('');

      setServerForm((current) => ({
        ...current,
        icon: event.target.value
      }));
    }}
    maxLength={8}
    disabled={!isOwner}
    placeholder="Ex.: 🎮"
  />

  <label>
    <ImageIcon size={16} />
    Escolher imagem

    <input
      type="file"
      accept="image/png,image/jpeg,image/webp"
      disabled={!isOwner}
      onChange={(event) => {
        const file = event.target.files?.[0];

        if (!file) return;

        if (
          !['image/png', 'image/jpeg', 'image/webp'].includes(file.type)
        ) {
          setNotice('Escolha uma imagem PNG, JPG ou WEBP.');
          event.target.value = '';
          return;
        }

        if (file.size > 5 * 1024 * 1024) {
          setNotice('A imagem deve ter no máximo 5 MB.');
          event.target.value = '';
          return;
        }

        setCommunityIconFile(file);
        setCommunityIconPreview(URL.createObjectURL(file));
        event.target.value = '';
      }}
    />
  </label>

</div>

<small>
  Escolha um emoji ou envie uma imagem PNG, JPG ou WEBP de até 5 MB.
</small>
                  

        </label>
        {!isOwner && (
                  <p className="community-settings-inline-notice">
                    Somente o proprietário pode alterar o nome e o ícone.
                  </p>
                )}

                <div className="community-settings-actions">
                  <button
                    type="submit"
                    className="community-settings-primary"
                    disabled={saving || !isOwner}
                  >
                    {saving ? (
                      <LoaderCircle size={16} className="spin" />
                    ) : (
                      <Save size={16} />
                    )}
                    Salvar alterações
                  </button>
                </div>
              </form>
            )}

            {/* CANAIS */}
            {activeTab === 'canais' && (
              <div className="community-settings-section">
                <div className="community-settings-section-heading">
                  <div>
                    <span>ORGANIZAÇÃO</span>
                    <h3>Canais da comunidade</h3>
                    <p>
                      Crie, renomeie e organize os canais de texto e voz.
                    </p>
                  </div>
                </div>

                <form
                  className="community-create-channel"
                  onSubmit={createChannel}
                >
                  <label className="community-settings-field">
                    Nome do canal

                    <input
                      type="text"
                      value={channelName}
                      onChange={(event) =>
                        setChannelName(event.target.value)
                      }
                      minLength={2}
                      maxLength={50}
                      required
                      disabled={!canManageChannels || saving}
                      placeholder="Ex.: geral, minecraft, partidas..."
                    />
                  </label>

                  <label className="community-settings-field">
                    Tipo de canal

                    <select
                      value={channelType}
                      onChange={(event) =>
                        setChannelType(event.target.value)
                      }
                      disabled={!canManageChannels || saving}
                    >
                      <option value="text">Texto</option>
                      <option value="voice">Voz</option>
                    </select>
                  </label>

                  <button
                    type="submit"
                    className="community-settings-primary"
                    disabled={
                      saving ||
                      !canManageChannels ||
                      !channelName.trim()
                    }
                  >
                    {saving ? (
                      <LoaderCircle size={16} className="spin" />
                    ) : (
                      <Plus size={16} />
                    )}
                    Criar canal
                  </button>
                </form>

                {!canManageChannels && !roleLoading && (
                  <p className="community-settings-inline-notice">
                    Você precisa ser proprietário ou administrador para gerenciar canais.
                  </p>
                )}

                <div className="community-channel-groups">
                  <div className="community-channel-group">
                    <h4>
                      <Hash size={16} />
                      CANAIS DE TEXTO
                      <span>{textChannels.length}</span>
                    </h4>

                    {textChannels.length === 0 && (
                      <p className="community-settings-empty">
                        Nenhum canal de texto encontrado.
                      </p>
                    )}

                    {textChannels.map((channel) => (
                      <div
                        className="community-manage-channel"
                        key={channel.id}
                      >
                        {editingChannelId === channel.id ? (
                          <>
                            <input
                              value={editingChannelName}
                              onChange={(event) =>
                                setEditingChannelName(event.target.value)
                              }
                              autoFocus
                              maxLength={50}
                            />

                            <button
                              type="button"
                              className="community-small-action confirm"
                              disabled={busyMemberId === channel.id}
                              onClick={() => renameChannel(channel.id)}
                              title="Salvar nome"
                            >
                              <Check size={16} />
                            </button>

                            <button
                              type="button"
                              className="community-small-action"
                              onClick={() => {
                                setEditingChannelId('');
                                setEditingChannelName('');
                              }}
                              title="Cancelar"
                            >
                              <X size={16} />
                            </button>
                          </>
                        ) : (
                          <>
                            <div className="community-channel-name">
                              <Hash size={16} />
                              <span>{channel.name}</span>
                            </div>

                            {canManageChannels && (
                              <div className="community-channel-actions">
                                <button
                                  type="button"
                                  className="community-small-action"
                                  title="Renomear canal"
                                  onClick={() => {
                                    setEditingChannelId(channel.id);
                                    setEditingChannelName(channel.name);
                                  }}
                                >
                                  <Pencil size={15} />
                                </button>

                                <button
                                  type="button"
                                  className="community-small-action danger"
                                  title="Excluir canal"
                                  disabled={busyMemberId === channel.id}
                                  onClick={() => deleteChannel(channel)}
                                >
                                  {busyMemberId === channel.id ? (
                                    <LoaderCircle size={15} className="spin" />
                                  ) : (
                                    <Trash2 size={15} />
                                  )}
                                </button>
                              </div>
                            )}
                          </>
                        )}
                      </div>
                    ))}
                  </div>

                  <div className="community-channel-group">
                    <h4>
                      <Headphones size={16} />
                      CANAIS DE VOZ
                      <span>{voiceChannels.length}</span>
                    </h4>

                    {voiceChannels.length === 0 && (
                      <p className="community-settings-empty">
                        Nenhum canal de voz encontrado.
                      </p>
                    )}

                    {voiceChannels.map((channel) => (
                      <div
                        className="community-manage-channel"
                        key={channel.id}
                      >
                        {editingChannelId === channel.id ? (
                          <>
                            <input
                              value={editingChannelName}
                              onChange={(event) =>
                                setEditingChannelName(event.target.value)
                              }
                              autoFocus
                              maxLength={50}
                            />

                            <button
                              type="button"
                              className="community-small-action confirm"
                              disabled={busyMemberId === channel.id}
                              onClick={() => renameChannel(channel.id)}
                              title="Salvar nome"
                            >
                              <Check size={16} />
                            </button>

                            <button
                              type="button"
                              className="community-small-action"
                              onClick={() => {
                                setEditingChannelId('');
                                setEditingChannelName('');
                              }}
                              title="Cancelar"
                            >
                              <X size={16} />
                            </button>
                          </>
                        ) : (
                          <>
                            <div className="community-channel-name">
                              <Headphones size={16} />
                              <span>{channel.name}</span>
                            </div>

                            {canManageChannels && (
                              <div className="community-channel-actions">
                                <button
                                  type="button"
                                  className="community-small-action"
                                  title="Renomear canal"
                                  onClick={() => {
                                    setEditingChannelId(channel.id);
                                    setEditingChannelName(channel.name);
                                  }}
                                >
                                  <Pencil size={15} />
                                </button>

                                <button
                                  type="button"
                                  className="community-small-action danger"
                                  title="Excluir canal"
                                  disabled={busyMemberId === channel.id}
                                  onClick={() => deleteChannel(channel)}
                                >
                                  {busyMemberId === channel.id ? (
                                    <LoaderCircle size={15} className="spin" />
                                  ) : (
                                    <Trash2 size={15} />
                                  )}
                                </button>
                              </div>
                            )}
                          </>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            )}

            {/* MEMBROS */}
            {activeTab === 'membros' && (
              <div className="community-settings-section">
                <div className="community-settings-section-heading">
                  <div>
                    <span>PARTICIPANTES</span>
                    <h3>Membros da comunidade</h3>
                    <p>
                      Consulte quem faz parte desta comunidade.
                    </p>
                  </div>

                  <button
                    type="button"
                    className="community-settings-secondary"
                    onClick={() => void loadMembers({ silent: false })}
                    disabled={membersLoading}
                  >
                    {membersLoading ? (
                      <LoaderCircle size={15} className="spin" />
                    ) : (
                      <Users size={15} />
                    )}
                    Atualizar
                  </button>
                </div>

                {membersError && (
                  <div className="community-settings-error">
                    <AlertTriangle size={17} />
                    <span>{membersError}</span>
                  </div>
                )}

                {membersLoading ? (
                  <div className="community-settings-loading">
                    <LoaderCircle size={22} className="spin" />
                    Carregando membros...
                  </div>
                ) : members.length === 0 ? (
                  <p className="community-settings-empty">
                    Nenhum membro foi encontrado ou a política de leitura ainda não permite visualizar a lista completa.
                  </p>
                ) : (
                  <div className="community-members-list">
                    {members.map((member) => (
                      <div
                        className="community-member-row"
                        key={member.user_id}
                      >
                        <div className="community-member-info">
                          <Avatar
                            url={member.profile?.avatar_url}
                            name={member.profile?.username || 'Jogador'}
                            size="small"
                          />

                          <div>
                            <strong>
                              {member.profile?.username || 'Jogador'}
                            </strong>
                            <small>
                              {roleLabel(member.role)}
                            </small>
                            {member.customRoles?.length > 0 && (
                              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 5, marginTop: 6 }}>
                                {member.customRoles.map((role) => (
                                  <span
                                    key={role.id}
                                    style={{
                                      display: 'inline-flex',
                                      alignItems: 'center',
                                      border: `1px solid ${role.color || '#8B5CF6'}`,
                                      color: role.color || '#8B5CF6',
                                      borderRadius: 999,
                                      padding: '2px 8px',
                                      fontSize: 11,
                                      fontWeight: 700
                                    }}
                                  >
                                    {role.name}
                                  </span>
                                ))}
                              </div>
                            )}
                          </div>
                        </div>

                        {canManageRoles && communityRoles.length > 0 && member.role !== 'owner' && (
                          <select
                            aria-label={`Atribuir cargo a ${member.profile?.username || 'membro'}`}
                            value=""
                            disabled={busyMemberId === member.user_id}
                            onChange={(event) => {
                              const roleId = event.target.value;
                              if (roleId) assignCustomRole(member, roleId, true);
                              event.target.value = '';
                            }}
                          >
                            <option value="">Adicionar cargo...</option>
                            {communityRoles
                              .filter((role) => !member.customRoles?.some((assigned) => assigned.id === role.id))
                              .map((role) => (
                                <option key={role.id} value={role.id}>{role.name}</option>
                              ))}
                          </select>
                        )}

                        {member.role === 'owner' && (
                          <span className="community-owner-label">
                            <Crown size={13} />
                            DONO
                          </span>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}

            {/* CARGOS E PERMISSÕES */}
            {activeTab === 'cargos' && (
              <div className="community-settings-section">
                <div className="community-settings-section-heading">
                  <div>
                    <span>HIERARQUIA E ACESSO</span>
                    <h3>Cargos da comunidade</h3>
                    <p>
                      Crie cargos personalizados, escolha uma cor e defina exatamente o que cada cargo pode fazer.
                    </p>
                  </div>
                  <button
                    type="button"
                    className="community-settings-secondary"
                    onClick={() => {
                      resetRoleEditor();
                      void loadMembers();
                    }}
                    disabled={rolesLoading || membersLoading}
                  >
                    <Users size={15} />
                    Atualizar
                  </button>
                </div>

                <div className="community-role-explanation">
                  <div className="community-role-example">
                    <Crown size={18} />
                    <div><strong>Proprietário</strong><p>Controle principal e total da comunidade.</p></div>
                  </div>
                  <div className="community-role-example">
                    <Shield size={18} />
                    <div><strong>Administrador</strong><p>Administração geral conforme as permissões do sistema.</p></div>
                  </div>
                  <div className="community-role-example">
                    <Shield size={18} />
                    <div><strong>Moderador</strong><p>Ajuda na organização e na moderação dos membros.</p></div>
                  </div>
                  <div className="community-role-example">
                    <Users size={18} />
                    <div><strong>Membro</strong><p>Participação padrão na comunidade.</p></div>
                  </div>
                </div>

                {!canManageRoles && !roleLoading && (
                  <p className="community-settings-inline-notice">
                    Você pode visualizar os cargos, mas precisa da permissão "Gerenciar cargos" para alterá-los.
                  </p>
                )}

                {(rolesError || rosterRolesError || roleError) && (
                  <div className="community-settings-error" style={{ marginTop: 14 }}>
                    <AlertTriangle size={17} />
                    <span>{rolesError || rosterRolesError || roleError}</span>
                  </div>
                )}

                {rolesLoading ? (
                  <div className="community-settings-loading">
                    <LoaderCircle size={22} className="spin" />
                    Carregando cargos...
                  </div>
                ) : (
                  <div style={{ display: 'grid', gridTemplateColumns: 'minmax(220px, 0.8fr) minmax(280px, 1.2fr)', gap: 18, alignItems: 'start', marginTop: 18 }}>
                    <div>
                      <div className="community-settings-section-heading" style={{ marginBottom: 10 }}>
                        <div><span>LISTA DE CARGOS</span><h3 style={{ fontSize: 16 }}>Cargos existentes</h3></div>
                      </div>

                      <div className="community-members-list">
                        {[
                          { id: 'system-owner', name: 'Proprietário', description: 'Cargo protegido', color: '#EABF54', system: true },
                          { id: 'system-admin', name: 'Administrador', description: 'Cargo do sistema', color: '#A78BFA', system: true },
                          { id: 'system-moderator', name: 'Moderador', description: 'Cargo do sistema', color: '#3987FF', system: true },
                          { id: 'system-member', name: 'Membro', description: 'Cargo padrão', color: '#8B92A0', system: true },
                          ...communityRoles.map((role) => ({ ...role, system: false }))
                        ].map((role) => (
                          <div
                            className="community-member-row"
                            key={role.id}
                            style={{ borderLeft: `3px solid ${role.color || '#8B5CF6'}`, paddingLeft: 12 }}
                          >
                            <div className="community-member-info">
                              <span style={{ width: 10, height: 10, borderRadius: '50%', background: role.color || '#8B5CF6', flex: '0 0 auto' }} />
                              <div>
                                <strong>{role.name}</strong>
                                <small>{role.description || (role.system ? 'Cargo protegido do sistema' : 'Cargo personalizado')}</small>
                              </div>
                            </div>
                            {role.system ? (
                              <span className="community-owner-label">PROTEGIDO</span>
                            ) : (
                              <div style={{ display: 'flex', gap: 6 }}>
                                <button
                                  type="button"
                                  className="community-small-action"
                                  title={`Editar ${role.name}`}
                                  disabled={!canManageRoles}
                                  onClick={() => editCommunityRole(role)}
                                >
                                  <Pencil size={15} />
                                </button>
                                <button
                                  type="button"
                                  className="community-small-action danger"
                                  title={`Excluir ${role.name}`}
                                  disabled={!canManageRoles || roleDeletingId === role.id}
                                  onClick={() => deleteCommunityRole(role)}
                                >
                                  {roleDeletingId === role.id ? <LoaderCircle size={15} className="spin" /> : <Trash2 size={15} />}
                                </button>
                              </div>
                            )}
                          </div>
                        ))}
                      </div>

                      <button
                        type="button"
                        className="community-settings-secondary"
                        style={{ width: '100%', justifyContent: 'center', marginTop: 12 }}
                        disabled={!canManageRoles}
                        onClick={resetRoleEditor}
                      >
                        <Plus size={16} /> Criar novo cargo
                      </button>
                    </div>

                    <form className="community-settings-form" onSubmit={saveCommunityRole}>
                      <div className="community-settings-section-heading">
                        <div>
                          <span>{roleEditor.id ? 'EDITAR CARGO' : 'NOVO CARGO'}</span>
                          <h3 style={{ fontSize: 16 }}>{roleEditor.id ? 'Personalizar cargo' : 'Criar cargo personalizado'}</h3>
                          <p>As permissões escolhidas serão salvas neste cargo.</p>
                        </div>
                      </div>

                      <label className="community-settings-field">
                        Nome do cargo
                        <input
                          value={roleEditor.name}
                          onChange={(event) => setRoleEditor((current) => ({ ...current, name: event.target.value }))}
                          maxLength={32}
                          minLength={2}
                          placeholder="Ex.: Moderador de eventos"
                          disabled={!canManageRoles || roleSaving}
                          required
                        />
                      </label>

                      <label className="community-settings-field">
                        Descrição
                        <input
                          value={roleEditor.description}
                          onChange={(event) => setRoleEditor((current) => ({ ...current, description: event.target.value }))}
                          maxLength={120}
                          placeholder="Explique a função deste cargo"
                          disabled={!canManageRoles || roleSaving}
                        />
                      </label>

                      <label className="community-settings-field">
                        Cor do cargo
                        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                          <input
                            type="color"
                            value={roleEditor.color}
                            onChange={(event) => setRoleEditor((current) => ({ ...current, color: event.target.value }))}
                            disabled={!canManageRoles || roleSaving}
                            style={{ width: 48, height: 38, padding: 3, cursor: 'pointer' }}
                          />
                          <span style={{ color: roleEditor.color, fontWeight: 700 }}>{roleEditor.name || 'Prévia do cargo'}</span>
                        </div>
                      </label>

                      <div style={{ marginTop: 8 }}>
                        <div className="community-settings-section-heading" style={{ marginBottom: 10 }}>
                          <div><span>CONTROLE DE ACESSO</span><h3 style={{ fontSize: 16 }}>Permissões</h3></div>
                        </div>
                        {COMMUNITY_ROLE_PERMISSION_GROUPS.map((group) => (
                          <div key={group.title} style={{ marginBottom: 16 }}>
                            <strong style={{ display: 'block', marginBottom: 8 }}>{group.title}</strong>
                            <div style={{ display: 'grid', gap: 8 }}>
                              {group.items.map((permission) => (
                                <label
                                  key={permission.key}
                                  style={{ display: 'flex', alignItems: 'center', gap: 10, fontSize: 13, cursor: canManageRoles ? 'pointer' : 'default' }}
                                >
                                  <input
                                    type="checkbox"
                                    checked={Boolean(roleEditor.permissions[permission.key])}
                                    onChange={(event) => toggleRolePermission(permission.key, event.target.checked)}
                                    disabled={!canManageRoles || roleSaving}
                                  />
                                  {permission.label}
                                </label>
                              ))}
                            </div>
                          </div>
                        ))}
                      </div>

                      <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end', marginTop: 16 }}>
                        <button
                          type="button"
                          className="community-settings-secondary"
                          onClick={resetRoleEditor}
                          disabled={roleSaving}
                        >
                          Limpar
                        </button>
                        <button
                          type="submit"
                          className="community-settings-secondary"
                          disabled={!canManageRoles || roleSaving}
                        >
                          {roleSaving ? <LoaderCircle size={15} className="spin" /> : <Save size={15} />}
                          {roleEditor.id ? 'Salvar alterações' : 'Criar cargo'}
                        </button>
                      </div>
                    </form>
                  </div>
                )}

                {members.length > 0 && (
                  <div style={{ marginTop: 24 }}>
                    <div className="community-settings-section-heading">
                      <div><span>ATRIBUIÇÃO</span><h3 style={{ fontSize: 16 }}>Cargos por participante</h3><p>Os cargos personalizados podem ser acumulados no mesmo membro.</p></div>
                    </div>
                    <div className="community-members-list">
                      {members.map((member) => (
                        <div className="community-member-row" key={`roles-${member.user_id}`}>
                          <div className="community-member-info">
                            <Avatar url={member.profile?.avatar_url} name={member.profile?.username || 'Jogador'} size="small" />
                            <div>
                              <strong>{member.profile?.username || 'Jogador'}</strong>
                              <small>{roleLabel(member.role)}</small>
                              {member.customRoles?.length > 0 && (
                                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 5, marginTop: 6 }}>
                                  {member.customRoles.map((role) => (
                                    <span key={role.id} style={{ color: role.color || '#8B5CF6', border: `1px solid ${role.color || '#8B5CF6'}`, borderRadius: 999, padding: '2px 8px', fontSize: 11, fontWeight: 700 }}>{role.name}</span>
                                  ))}
                                </div>
                              )}
                            </div>
                          </div>
                          {canManageRoles && member.role !== 'owner' && (
                            <select
                              value=""
                              disabled={busyMemberId === member.user_id || communityRoles.length === 0}
                              onChange={(event) => {
                                const roleId = event.target.value;
                                if (roleId) assignCustomRole(member, roleId, true);
                                event.target.value = '';
                              }}
                            >
                              <option value="">Adicionar cargo...</option>
                              {communityRoles.filter((role) => !member.customRoles?.some((assigned) => assigned.id === role.id)).map((role) => (
                                <option key={role.id} value={role.id}>{role.name}</option>
                              ))}
                            </select>
                          )}
                          {canManageRoles && member.customRoles?.length > 0 && (
                            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 5 }}>
                              {member.customRoles.map((role) => (
                                <button
                                  key={`remove-${member.user_id}-${role.id}`}
                                  type="button"
                                  className="community-small-action danger"
                                  title={`Remover cargo ${role.name}`}
                                  disabled={busyMemberId === member.user_id}
                                  onClick={() => assignCustomRole(member, role.id, false)}
                                >
                                  <X size={13} />
                                </button>
                              ))}
                            </div>
                          )}
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            )}

            {/* MODERAÇÃO */}
            {activeTab === 'moderacao' && (
              <div className="community-settings-section">
                <div className="community-settings-section-heading">
                  <div>
                    <span>SEGURANÇA</span>
                    <h3>Moderação da comunidade</h3>
                    <p>
                      Gerencie a participação de membros na comunidade.
                    </p>
                  </div>
                </div>

                <div className="community-moderation-warning">
                  <Shield size={19} />
                  <div>
                    <strong>Gerenciamento de participantes</strong>
                    <p>
                      Você pode remover membros da comunidade. O sistema de banimentos permanentes será uma etapa separada.
                    </p>
                  </div>
                </div>

                {!canModerateMembers && !roleLoading && (
                  <p className="community-settings-inline-notice">
                    Você precisa ser proprietário ou administrador para moderar participantes.
                  </p>
                )}

                {membersLoading ? (
                  <div className="community-settings-loading">
                    <LoaderCircle size={22} className="spin" />
                    Carregando participantes...
                  </div>
                ) : membersError ? (
                  <div className="community-settings-error">
                    <AlertTriangle size={17} />
                    {membersError}
                  </div>
                ) : (
                  <div className="community-members-list">
                    {members.map((member) => (
                      <div
                        className="community-member-row"
                        key={member.user_id}
                      >
                        <div className="community-member-info">
                          <Avatar
                            url={member.profile?.avatar_url}
                            name={member.profile?.username || 'Jogador'}
                            size="small"
                          />

                          <div>
                            <strong>
                              {member.profile?.username || 'Jogador'}
                            </strong>
                            <small>{roleLabel(member.role)}</small>
                          </div>
                        </div>

                        {member.role !== 'owner' &&
                          member.user_id !== session.user.id &&
                          canModerateMembers && (
                            <button
                              type="button"
                              className="community-remove-member"
                              disabled={busyMemberId === member.user_id}
                              onClick={() => removeMember(member)}
                            >
                              {busyMemberId === member.user_id ? (
                                <LoaderCircle size={15} className="spin" />
                              ) : (
                                <Trash2 size={15} />
                              )}
                              Remover
                            </button>
                          )}
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}

          </div>
        </main>
      </section>
    </div>
  );
}

/* =========================================================
   EXIBIÇÃO DAS MENSAGENS E ANEXOS
========================================================= */

function MessageContent({ message }) {
  const text = message.mediaText ?? message.content ?? '';
  const attachment = message.mediaAttachment;
  const url = message.mediaUrl;

  return (
    <div className="message-rich-content">
      {text && <p>{text}</p>}

      {attachment && (
        <div className="message-attachment">
          {url ? (
            attachment.mimeType?.startsWith('video/') ? (
              <video
                className="message-video"
                src={url}
                controls
                preload="metadata"
              />
            ) : attachment.mimeType?.startsWith('image/') ? (
              <a
                href={url}
                target="_blank"
                rel="noreferrer"
                className="message-image-link"
              >
                <img
                  className="message-image"
                  src={url}
                  alt={attachment.name || 'Mídia enviada'}
                  loading="lazy"
                />
              </a>
            ) : (
              <a href={url} target="_blank" rel="noreferrer">
                Abrir arquivo: {attachment.name || 'anexo'}
              </a>
            )
          ) : (
            <span className="message-media-unavailable">
              Anexo indisponível. Verifique as permissões do bucket chat-media.
            </span>
          )}

          <div className="message-attachment-caption">
            <span>{attachment.name || 'Arquivo enviado'}</span>
            <small>{formatMediaSize(attachment.size)}</small>

            {url && (
              <a
                href={url}
                target="_blank"
                rel="noreferrer"
                download={attachment.name || true}
              >
                Abrir
              </a>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

/* =========================================================
   AVATAR
========================================================= */

function Avatar({
  url,
  name = 'Jogador',
  size = 'normal'
}) {
  return (
    <div
      className={`avatar ${
        size === 'small' ? 'avatar-small' : ''
      }`}
    >
      {url ? (
        <img
          src={url}
          alt={`Foto de ${name}`}
        />
      ) : (
        (name?.trim()?.[0] || 'J').toUpperCase()
      )}
    </div>
  );
}

/* =========================================================
   PARTICIPANTES DA CALL
========================================================= */

function CallParticipantTile({ participant }) {
  const videoContainerRef = useRef(null);

  const activeVideoTrack =
    participant.screenTrack ||
    participant.cameraTrack ||
    null;

  const isSharingScreen =
    Boolean(participant.screenTrack);

  useEffect(() => {
    const container = videoContainerRef.current;

    if (!container || !activeVideoTrack) {
      return undefined;
    }

    const videoElement = activeVideoTrack.attach();

    videoElement.autoplay = true;
    videoElement.playsInline = true;
    videoElement.muted = true;
    videoElement.className = 'call-video';

    videoElement.setAttribute(
      'data-lk-call-video',
      'true'
    );

    container.appendChild(videoElement);

    return () => {
      activeVideoTrack.detach(videoElement);
      videoElement.remove();
    };
  }, [activeVideoTrack]);

  return (
    <div
      className={`call-tile ${
        participant.isSpeaking ? 'speaking' : ''
      } ${isSharingScreen ? 'is-screen-share' : ''}`}
    >
      <div
        ref={videoContainerRef}
        className={`call-tile-media ${
          isSharingScreen ? 'screen-share' : ''
        }`}
      />

      {!activeVideoTrack && (
        <div className="call-tile-avatar">
          <Avatar
            url={participant.avatarUrl}
            name={participant.name}
          />
        </div>
      )}

      {isSharingScreen && (
        <div className="call-share-indicator">
          <MonitorUp size={13} />
          Transmitindo tela
        </div>
      )}

      <div className="call-tile-tag">
        <span
          className={`call-wave ${
            participant.isSpeaking ? 'is-speaking' : ''
          }`}
          aria-hidden="true"
        >
          <i />
          <i />
          <i />
        </span>

        <span>{participant.name}</span>

        {participant.isLocal && (
          <span className="call-you-label">tu</span>
        )}
      </div>
    </div>
  );
}

/* =========================================================
   DEFINIÇÕES DO PERFIL
========================================================= */

function ProfileSettings({
  profile,
  session,
  appearance,
  onAppearanceChange,
  onClose,
  onSaved
}) {
  const [activeSettingsTab, setActiveSettingsTab] = useState('profile');

  const [form, setForm] = useState({
    username:
      profile?.username ||
      session.user.user_metadata?.username ||
      '',
    bio: profile?.bio || '',
    status_text: profile?.status_text || '',
    favorite_game: profile?.favorite_game || ''
  });

  const [avatarFile, setAvatarFile] = useState(null);
  const [bannerFile, setBannerFile] = useState(null);

  const [avatarPreview, setAvatarPreview] = useState(
    profile?.avatar_url || ''
  );

  const [bannerPreview, setBannerPreview] = useState(
    profile?.banner_url || ''
  );

  const [saving, setSaving] = useState(false);
  const [localError, setLocalError] = useState('');

  useEffect(() => {
    if (!avatarFile) return undefined;

    const objectUrl = URL.createObjectURL(avatarFile);
    setAvatarPreview(objectUrl);

    return () => URL.revokeObjectURL(objectUrl);
  }, [avatarFile]);

  useEffect(() => {
    if (!bannerFile) return undefined;

    const objectUrl = URL.createObjectURL(bannerFile);
    setBannerPreview(objectUrl);

    return () => URL.revokeObjectURL(objectUrl);
  }, [bannerFile]);

  const email = session.user.email || '';

  function setField(field, value) {
    setForm((current) => ({
      ...current,
      [field]: value
    }));
  }

  function validateImage(file, type) {
    const maxSize =
      type === 'avatar'
        ? MAX_AVATAR_SIZE
        : MAX_BANNER_SIZE;

    if (!ACCEPTED_IMAGE_TYPES.includes(file.type)) {
      setLocalError('Usa uma imagem JPG, PNG ou WEBP.');
      return false;
    }

    if (file.size > maxSize) {
      setLocalError(
        `A imagem ultrapassou o limite de ${
          type === 'avatar' ? '5 MB' : '8 MB'
        }.`
      );

      return false;
    }

    setLocalError('');
    return true;
  }

  function extensionFor(file) {
    if (file.type === 'image/png') return 'png';
    if (file.type === 'image/webp') return 'webp';

    return 'jpg';
  }

  async function uploadProfileImage(file, kind) {
    const extension = extensionFor(file);

    const filePath =
      `${session.user.id}/${kind}-${Date.now()}.${extension}`;

    const { error: uploadError } = await supabase.storage
      .from('profile-media')
      .upload(filePath, file, {
        cacheControl: '3600',
        contentType: file.type,
        upsert: false
      });

    if (uploadError) throw uploadError;

    const { data } = supabase.storage
      .from('profile-media')
      .getPublicUrl(filePath);

    if (!data?.publicUrl) {
      throw new Error(
        'Não foi possível gerar o endereço público da imagem.'
      );
    }

    return data.publicUrl;
  }

  async function saveProfile(event) {
    event.preventDefault();

    const cleanUsername = form.username.trim();

    if (
      cleanUsername.length < 2 ||
      cleanUsername.length > 24
    ) {
      setLocalError(
        'O nome de jogador deve ter entre 2 e 24 caracteres.'
      );

      return;
    }

    setSaving(true);
    setLocalError('');

    try {
      let avatarUrl = profile?.avatar_url || null;
      let bannerUrl = profile?.banner_url || null;

      if (avatarFile) {
        avatarUrl = await uploadProfileImage(
          avatarFile,
          'avatar'
        );
      }

      if (bannerFile) {
        bannerUrl = await uploadProfileImage(
          bannerFile,
          'banner'
        );
      }

      const updates = {
        username: cleanUsername,
        bio: form.bio.trim(),
        status_text: form.status_text.trim(),
        favorite_game: form.favorite_game.trim(),
        avatar_url: avatarUrl,
        banner_url: bannerUrl
      };

      const { data, error } = await supabase
        .from('profiles')
        .update(updates)
        .eq('id', session.user.id)
        .select('*')
        .single();

      if (error) throw error;

      onSaved(data);
    } catch (error) {
      setLocalError(
        error.message ||
        'Não foi possível salvar seu perfil.'
      );
    } finally {
      setSaving(false);
    }
  }

  return (
    <div
      className="modal-backdrop profile-backdrop"
      role="presentation"
    >
      <form
        className="profile-modal"
        onSubmit={
          activeSettingsTab === 'profile'
            ? saveProfile
            : (event) => event.preventDefault()
        }
      >
        <div className="profile-modal-header">
          <div>
            <div className="eyebrow">
              IDENTIDADE GAMER
            </div>

            <h2>Configurações do perfil</h2>

            <p>
              Personalize seu perfil e a forma como os outros veem você.
            </p>
          </div>

          <button
            type="button"
            className="modal-close"
            onClick={onClose}
            aria-label="Fechar"
          >
            <X />
          </button>
        </div>

        <div className="profile-settings-tabs" role="tablist" aria-label="Configurações">
          <button
            type="button"
            role="tab"
            aria-selected={activeSettingsTab === 'profile'}
            className={activeSettingsTab === 'profile' ? 'active' : ''}
            onClick={() => setActiveSettingsTab('profile')}
          >
            <Settings size={16} />
            Perfil
          </button>

          <button
            type="button"
            role="tab"
            aria-selected={activeSettingsTab === 'appearance'}
            className={activeSettingsTab === 'appearance' ? 'active' : ''}
            onClick={() => setActiveSettingsTab('appearance')}
          >
            <Palette size={16} />
            Aparência
          </button>
        </div>

        {activeSettingsTab === 'appearance' ? (
          <AppearanceSettings
            appearance={appearance}
            onChange={onAppearanceChange}
          />
        ) : (
          <>
          <div
            className="profile-banner-preview"
          style={
            bannerPreview
              ? {
                  backgroundImage:
                    `linear-gradient(90deg,#090b17aa,#090b1740),url("${bannerPreview}")`
                }
              : undefined
          }
        >
          {!bannerPreview && (
            <div className="banner-placeholder">
              <Sparkles size={22} />
              <span>SEU BANNER</span>
            </div>
          )}

          <label className="image-change banner-change">
            <ImageIcon size={15} />
            Alterar banner

            <input
              type="file"
              accept="image/png,image/jpeg,image/webp"
              onChange={(event) => {
                const file = event.target.files?.[0];

                if (file && validateImage(file, 'banner')) {
                  setBannerFile(file);
                }

                event.target.value = '';
              }}
            />
          </label>
        </div>

        <div className="profile-avatar-row">
          <div className="profile-avatar-preview">
            <Avatar
              url={avatarPreview}
              name={form.username}
            />
          </div>

          <div className="profile-avatar-details">
            <b>Foto de perfil</b>
            <span>JPG, PNG ou WEBP · até 5 MB</span>

            <label className="image-change avatar-change">
              <Camera size={15} />
              Escolher foto

              <input
                type="file"
                accept="image/png,image/jpeg,image/webp"
                onChange={(event) => {
                  const file = event.target.files?.[0];

                  if (file && validateImage(file, 'avatar')) {
                    setAvatarFile(file);
                  }

                  event.target.value = '';
                }}
              />
            </label>
          </div>
        </div>

        <div className="profile-form-grid">
          <label className="wide">
            Nome de jogador

            <input
              value={form.username}
              onChange={(event) =>
                setField('username', event.target.value)
              }
              minLength="2"
              maxLength="24"
              required
              placeholder="Seu nick"
            />
          </label>

          <label className="wide">
            Sobre mim

            <textarea
              value={form.bio}
              onChange={(event) =>
                setField('bio', event.target.value)
              }
              maxLength="180"
              rows="3"
              placeholder="Conte um pouco sobre você..."
            />

            <small>{form.bio.length}/180</small>
          </label>

          <label>
            Estado

            <input
              value={form.status_text}
              onChange={(event) =>
                setField('status_text', event.target.value)
              }
              maxLength="70"
              placeholder="Ex.: À procura de squad para jogar"
            />
          </label>

          <label>
            Jogo favorito

            <input
              value={form.favorite_game}
              onChange={(event) =>
                setField('favorite_game', event.target.value)
              }
              maxLength="40"
              placeholder="Ex.: Fortnite"
            />
          </label>

          <label className="wide">
            E-mail da conta

            <input
              value={email}
              readOnly
              className="readonly-field"
            />
          </label>
        </div>

        <div className="profile-modal-footer">
          <div className="profile-feedback">
            {localError ||
              'Suas alterações serão salvas na sua conta.'}
          </div>

          <div className="profile-actions">
            <button
              type="button"
              className="secondary-button"
              onClick={onClose}
              disabled={saving}
            >
              Cancelar
            </button>

            <button
              className="primary save-profile"
              disabled={saving}
            >
              {saving ? (
                <>
                  <LoaderCircle
                    className="spin"
                    size={16}
                  />
                  Salvando...
                </>
              ) : (
                <>
                  <Save size={16} />
                  Guardar perfil
                </>
              )}
            </button>
          </div>
        </div>
          </>
        )}

        {activeSettingsTab === 'appearance' && (
          <div className="profile-modal-footer appearance-footer">
            <div className="profile-feedback">
              As alterações são aplicadas na hora e ficam salvas neste dispositivo.
            </div>
            <div className="profile-actions">
              <button
                type="button"
                className="primary save-profile"
                onClick={onClose}
              >
                Concluir
              </button>
            </div>
          </div>
        )}
      </form>
    </div>
  );
}
function PublicProfileModal({ profile, activity, gameIcon, onClose }) {
  if (!profile) return null;

  const name = profile.username || 'Jogador';

  return (
    <div
      className="modal-backdrop profile-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <section
        className="profile-public-card"
        role="dialog"
        aria-modal="true"
        aria-label={`Perfil de ${name}`}
      >
        <div
          className="profile-public-cover"
          style={
            profile.banner_url
              ? {
                  backgroundImage: `linear-gradient(180deg, transparent, #10121dcc), url("${profile.banner_url}")`
                }
              : {}
          }
        />

        <button
          type="button"
          className="profile-public-close"
          onClick={onClose}
          aria-label="Fechar perfil"
        >
          <X size={18} />
        </button>

        <div className="profile-public-content">
          <div className="profile-public-heading">
            <div className="profile-public-avatar">
              <Avatar url={profile.avatar_url} name={name} />
            </div>

            <div className="profile-public-name">
              <h2>{name}</h2>

              {profile.status_text?.trim() && (
                <p>{profile.status_text}</p>
              )}
            </div>
          </div>

          <div className="profile-public-info">
            <section className="profile-public-bio">
              <span>Sobre mim</span>
              <p>
                {profile.bio?.trim() ||
                  'Este jogador ainda não adicionou uma biografia.'}
              </p>
            </section>

                       <section className="profile-public-game">
              <span>Jogo favorito</span>
              <div>
                <Gamepad2 size={17} />
                <strong>
                  {profile.favorite_game?.trim() || 'Não informado'}
                </strong>
              </div>
            </section>

            {activity?.name && (
              <section className="profile-public-activity">
                <span>Atividade atual</span>
                <div>
                  {gameIcon ? (
  <img
    src={gameIcon}
    alt={`Ícone de ${activity.name}`}
    className="profile-public-game-icon"
  />
) : (
  <Gamepad2 size={17} />
)}
                  <strong>Jogando {activity.name}</strong>
                </div>
              </section>
            )}
          </div>
          <div className="profile-public-footer">
            <span>PLAYNORY</span>

            <button type="button" onClick={onClose}>
              Fechar
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
function AppearanceSettings({ appearance, onChange }) {
  const selectedTheme = PLAYNORY_APPEARANCE_THEMES.find(
    (theme) => theme.id === appearance.preset
  ) || PLAYNORY_APPEARANCE_THEMES[0];

  function chooseTheme(theme) {
    onChange((current) => ({
      ...current,
      preset: theme.id,
      mode: theme.id === 'white' ? 'light' : 'dark',
      customAccent: ''
    }));
  }

  function chooseMode(mode) {
    onChange((current) => ({
      ...current,
      mode,
      preset: mode === 'dark' && current.preset === 'white'
        ? 'purple'
        : current.preset
    }));
  }

  function chooseCustomAccent(color) {
    onChange((current) => ({
      ...current,
      customAccent: color
    }));
  }

  function resetAppearance() {
    onChange({ ...DEFAULT_PLAYNORY_APPEARANCE });
  }

  return (
    <div className="appearance-settings-panel">
      <div className="appearance-section-heading">
        <div>
          <h3>Personalize o Playnory</h3>
          <p>Escolha uma paleta, altere o modo e personalize sua cor de destaque.</p>
        </div>
        <button
          type="button"
          className="appearance-reset"
          onClick={resetAppearance}
        >
          Restaurar padrão
        </button>
      </div>

      <section className="appearance-control-section">
        <div className="appearance-control-title">
          <b>Modo de exibição</b>
          <span>Você pode alternar quando quiser.</span>
        </div>

        <div className="appearance-mode-options">
          <button
            type="button"
            className={appearance.mode === 'dark' ? 'selected' : ''}
            aria-pressed={appearance.mode === 'dark'}
            onClick={() => chooseMode('dark')}
          >
            <Moon size={17} />
            Escuro
          </button>
          <button
            type="button"
            className={appearance.mode === 'light' ? 'selected' : ''}
            aria-pressed={appearance.mode === 'light'}
            onClick={() => chooseMode('light')}
          >
            <Sun size={17} />
            Claro
          </button>
        </div>
      </section>

      <section className="appearance-control-section">
        <div className="appearance-control-title">
          <b>Cor de destaque</b>
          <span>Escolha uma paleta para botões, seleções e detalhes.</span>
        </div>

        <div className="appearance-theme-grid">
          {PLAYNORY_APPEARANCE_THEMES.map((theme) => {
            const active =
              appearance.preset === theme.id && !appearance.customAccent;

            return (
              <button
                type="button"
                key={theme.id}
                className={`appearance-theme-card ${active ? 'selected' : ''}`}
                aria-pressed={active}
                onClick={() => chooseTheme(theme)}
              >
                <span className="appearance-theme-swatches">
                  <i style={{ background: theme.accent }} />
                  <i style={{ background: theme.accent2 }} />
                </span>
                <span className="appearance-theme-name">{theme.name}</span>
                {active && <span className="appearance-theme-check">✓</span>}
              </button>
            );
          })}
        </div>
      </section>

      <section className="appearance-custom-section">
        <div className="appearance-custom-copy">
          <b>Sua própria cor</b>
          <span>Use o seletor para criar uma cor de destaque personalizada.</span>
        </div>
        <label className="appearance-color-picker">
          <input
            type="color"
            aria-label="Escolher cor personalizada"
            value={appearance.customAccent || selectedTheme.accent}
            onChange={(event) => chooseCustomAccent(event.target.value)}
          />
          <span>{appearance.customAccent || selectedTheme.accent}</span>
        </label>
      </section>

      <div className="appearance-preview-note">
        <span className="appearance-preview-dot" />
        Prévia aplicada em tempo real. Nenhuma assinatura é necessária.
      </div>
    </div>
  );
}

/* =========================================================
   TELA DE CONFIGURAÇÃO
========================================================= */

function SetupScreen() {
  return (
    <div className="setup-shell">
      <div className="setup-card">
        <div className="brand-mark">
          <Gamepad2 />
        </div>

        <div className="eyebrow">
          CONFIGURAÇÃO INICIAL
        </div>

        <h1>Vamos ligar o sistema real.</h1>

        <p className="muted">
          A interface está preparada. Para ativar contas, comunidades
          e mensagens partilhadas, liga um projeto Supabase.
        </p>

        <ol>
          <li>
            Cria um projeto gratuito em{' '}
            <a
              href="https://supabase.com/dashboard"
              target="_blank"
              rel="noreferrer"
            >
              supabase.com/dashboard
            </a>.
          </li>

          <li>
            No painel, abre <b>SQL Editor</b> e executa o conteúdo
            dos ficheiros de migração deste projeto.
          </li>

          <li>
            Em <b>Project Settings → API</b>, copia o Project URL
            e a chave pública Publishable.
          </li>

          <li>
            Copia <code>.env.example</code> para <code>.env</code>
            e preenche as duas variáveis.
          </li>

          <li>
            Executa <code>npm install</code> e depois{' '}
            <code>npm run dev</code>.
          </li>
        </ol>

        <div className="setup-warning">
          <Shield size={17} />
          Nunca coloques a chave <b>Secret</b> no navegador.
          Usa apenas a chave pública Publishable.
        </div>

        <p className="muted tiny">
          Depois da ligação, registo, comunidades e mensagens
          poderão funcionar com utilizadores reais.
        </p>
      </div>
    </div>
  );
}
