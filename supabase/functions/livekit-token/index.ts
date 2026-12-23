import "jsr:@supabase/functions-js/edge-runtime.d.ts";
import { withSupabase } from "jsr:@supabase/server@^1";
import { AccessToken } from "npm:livekit-server-sdk@2.21.0";

const COMMUNITY_ROOM_PATTERN =
  /^community-([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$/i;

interface RequestPayload {
  roomName?: unknown;
}

function jsonError(message: string, status: number): Response {
  return Response.json({ error: message }, { status });
}

export default {
  fetch: withSupabase(
    { auth: "user" },
    async (req, ctx) => {
      if (req.method !== "POST") {
        return jsonError("Método não permitido.", 405);
      }

      const userId = ctx.userClaims.sub;
      if (typeof userId !== "string" || userId.length === 0) {
        return jsonError("Sessão inválida. Entre novamente.", 401);
      }

      let payload: RequestPayload;
      try {
        payload = await req.json();
      } catch {
        return jsonError("Corpo da solicitação inválido.", 400);
      }

      const roomName =
        typeof payload?.roomName === "string"
          ? payload.roomName.trim()
          : "";

      const roomMatch = roomName.match(COMMUNITY_ROOM_PATTERN);
      if (!roomMatch) {
        return jsonError("Comunidade inválida para esta chamada.", 400);
      }

      // O cliente não escolhe identidade nem permissões: ambos são definidos
      // exclusivamente pelo usuário autenticado e por esta função.
      const communityId = roomMatch[1].toLowerCase();

      const { data: membership, error: membershipError } =
        await ctx.supabase
          .from("server_members")
          .select("server_id")
          .eq("server_id", communityId)
          .eq("user_id", userId)
          .maybeSingle();

      if (membershipError) {
        console.error("Falha ao validar membro da chamada:", membershipError);
        return jsonError("Não foi possível validar seu acesso à comunidade.", 500);
      }

      if (!membership) {
        // Não revela se a comunidade existe ou se o usuário não é membro.
        return jsonError("Você não tem permissão para entrar nesta chamada.", 403);
      }

      const apiKey = Deno.env.get("LIVEKIT_API_KEY");
      const apiSecret = Deno.env.get("LIVEKIT_API_SECRET");

      if (!apiKey || !apiSecret) {
        console.error("Credenciais do LiveKit não configuradas no Supabase.");
        return jsonError("O serviço de chamadas está temporariamente indisponível.", 503);
      }

      const { data: profile, error: profileError } = await ctx.supabase
        .from("profiles")
        .select("username")
        .eq("id", userId)
        .maybeSingle();

      if (profileError) {
        console.warn("Não foi possível carregar o nome do participante:", profileError);
      }

      const displayName =
        typeof profile?.username === "string"
          ? profile.username.replace(/[\u0000-\u001f\u007f]/g, "").trim().slice(0, 32)
          : "";

      try {
        const accessToken = new AccessToken(apiKey, apiSecret, {
          identity: userId,
          name: displayName || "Jogador",
          ttl: 10 * 60,
        });

        accessToken.addGrant({
          roomJoin: true,
          room: roomName,
          canPublish: true,
          canSubscribe: true,
        });

        const token = await accessToken.toJwt();
        return Response.json({ token });
      } catch (error) {
        console.error("Falha ao gerar token de chamada:", error);
        return jsonError("Não foi possível preparar o acesso à chamada.", 500);
      }
    },
  ),
};
