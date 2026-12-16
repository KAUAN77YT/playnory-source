const fs = require('fs');
const file = 'src/App.jsx';
let text = fs.readFileSync(file, 'utf8');

const start = text.indexOf('async function searchPlayers');
const end = text.indexOf('// Entrar na call do LiveKit');

if (start === -1 || end === -1) {
  console.log('Marcadores nao encontrados:', start, end);
  process.exit(1);
}

const replacement = `async function searchPlayers(event) {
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
        .ilike('username', '%' + term + '%')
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
        (item.user_id === session.user.id && item.friend_id === targetUserId) ||
        (item.friend_id === session.user.id && item.user_id === targetUserId)
    );
  }

  async function sendFriendRequest(targetUserId) {
    if (!session || !targetUserId) return;
    setBusy(true);
    try {
      const { error } = await supabase.from('friendships').insert({
        user_id: session.user.id,
        friend_id: targetUserId,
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
          .eq('id', friendshipId);
        if (error) throw error;
        setNotice('Pedido recusado.');
      } else {
        const { error } = await supabase
          .from('friendships')
          .update({ status: 'accepted' })
          .eq('id', friendshipId);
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
      const { data: existingRows, error: fetchError } = await supabase
        .from('direct_conversations')
        .select('*')
        .or(
          'and(user_one.eq.' + session.user.id + ',user_two.eq.' + friendId + '),and(user_one.eq.' + friendId + ',user_two.eq.' + session.user.id + ')'
        )
        .limit(1);
      if (fetchError) throw fetchError;
      if (existingRows && existingRows.length > 0) {
        setActiveDmConversationId(existingRows[0].id);
        return;
      }
      const [firstId, secondId] = [session.user.id, friendId].sort();
      const { data: created, error: createError } = await supabase
        .from('direct_conversations')
        .insert({
          user_one: firstId,
          user_two: secondId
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
    const { error } = await supabase.from('direct_messages').insert({
      conversation_id: activeDmConversationId,
      sender_id: session.user.id,
      content
    });
    if (error) {
      setDmDraft(content);
      setNotice(error.message);
    }
  }

  function updateVoiceParticipants(room) {
    const local = room.localParticipant;
    const participants = [
      {
        identity: local.identity,
        name: local.name || displayName,
        avatarUrl: profile?.avatar_url || '',
        isSpeaking: local.isSpeaking,
        isLocal: true
      },
      ...Array.from(room.remoteParticipants.values()).map((participant) => ({
        identity: participant.identity,
        name: participant.name || participant.identity,
        avatarUrl: '',
        isSpeaking: participant.isSpeaking,
        isLocal: false
      }))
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
      .querySelectorAll('audio[data-lk-voice-track="true"], video[data-lk-voice-track="true"]')
      .forEach((el) => el.remove());
  }

  `;

text = text.slice(0, start) + replacement + text.slice(end);
fs.writeFileSync(file, text, 'utf8');
console.log('App.jsx corrigido com sucesso!');